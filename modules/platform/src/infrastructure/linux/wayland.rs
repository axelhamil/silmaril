//! Connection to the compositor and everything it tells us.

mod canvas;
mod capture;
mod copy_events;
mod cosmic;
mod dmabuf;
mod overlay;
mod shm;
mod toplevels;
mod window;

use std::cell::RefCell;
use std::os::fd::BorrowedFd;
use std::rc::Rc;
use std::time::Duration;

use anyhow::Context;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use wayland_client::backend::WaylandError;
use wayland_client::globals::{BindError, GlobalList, GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
    wl_buffer::WlBuffer, wl_compositor::WlCompositor, wl_output, wl_region::WlRegion, wl_registry, wl_shm,
    wl_shm_pool::WlShmPool, wl_surface::WlSurface,
};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, delegate_noop};
use wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1;
use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};

use self::canvas::SharedDisplay;
pub use self::capture::ToplevelSource;
use self::copy_events::{FrameState, SessionState};
use self::cosmic::CosmicState;
pub use self::cosmic::CosmicWindow;
pub use self::overlay::LayerOverlay;
use self::overlay::LayerState;
pub use self::toplevels::ManagedToplevel;
use self::toplevels::Toplevel;
pub use self::window::PictureWindow;
use self::window::WindowState;
use super::contracts::Display;

/// Shared by the adapters that live on the same connection. Never borrowed across a call to the session's caller.
pub type Link = Rc<RefCell<Wayland>>;

pub struct Wayland {
    pub state: State,
    pub handle: QueueHandle<State>,
    globals: GlobalList,
    queue: EventQueue<State>,
    pub connection: Connection,
}

#[derive(Default)]
pub struct State {
    pub toplevels: Vec<Toplevel>,
    pub outputs: Vec<Output>,
    pub managed: Vec<ManagedToplevel>,
    pub cosmic: CosmicState,
    pub layer: LayerState,
    window: WindowState,
    pub session: SessionState,
    pub frame: FrameState,
    /// The answer about the last image offered: its buffer, or `None` when it is refused.
    import: Option<Option<WlBuffer>>,
}

pub struct Output {
    pub proxy: wl_output::WlOutput,
    pub name: String,
    pub scale: u32,
}

impl Wayland {
    pub fn connect() -> anyhow::Result<Self> {
        let connection = Connection::connect_to_env().context("no Wayland compositor to connect to")?;
        let (globals, queue) = registry_queue_init(&connection)?;
        let handle = queue.handle();
        let mut wayland = Self { state: State::default(), handle, globals, queue, connection };

        wayland.bind_outputs();
        wayland.roundtrip()?;
        wayland.roundtrip()?;
        Ok(wayland)
    }

    pub fn offers<I: Proxy>(&self) -> bool {
        self.offers_named(I::interface().name)
    }

    pub fn offers_named(&self, interface: &str) -> bool {
        self.globals.contents().with_list(|globals| globals.iter().any(|global| global.interface == interface))
    }

    pub fn roundtrip(&mut self) -> anyhow::Result<()> {
        self.queue.roundtrip(&mut self.state)?;
        Ok(())
    }

    /// Binds a protocol the session cannot work without.
    pub fn require<I>(&self, version: u32) -> anyhow::Result<I>
    where
        I: Proxy + 'static,
        State: Dispatch<I, ()>,
    {
        self.bind(version).with_context(|| format!("this desktop does not offer {}", I::interface().name))
    }

    pub fn bind<I>(&self, version: u32) -> Result<I, BindError>
    where
        I: Proxy + 'static,
        State: Dispatch<I, ()>,
    {
        self.globals.bind(&self.handle, 1..=version, ())
    }

    /// Dispatches what is pending, or waits for something from the compositor or from `others`.
    pub fn wait(&mut self, others: &[BorrowedFd<'_>], timeout: Duration) -> anyhow::Result<()> {
        if self.queue.dispatch_pending(&mut self.state)? > 0 {
            return Ok(());
        }

        self.flush()?;
        let Some(guard) = self.queue.prepare_read() else {
            self.queue.dispatch_pending(&mut self.state)?;
            return Ok(());
        };

        let connection = guard.connection_fd();
        let mut fds = vec![PollFd::from_borrowed_fd(connection, PollFlags::IN)];
        fds.extend(others.iter().map(|fd| PollFd::from_borrowed_fd(*fd, PollFlags::IN)));

        let timeout = Timespec::try_from(timeout)?;
        match poll(&mut fds, Some(&timeout)) {
            Ok(_) | Err(rustix::io::Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }

        let readable = !fds[0].revents().is_empty();
        drop(fds);
        if readable {
            read(guard)?;
        }

        self.queue.dispatch_pending(&mut self.state)?;
        Ok(())
    }

    pub fn flush(&self) -> anyhow::Result<()> {
        match self.connection.flush() {
            Err(WaylandError::Io(error)) if error.kind() == std::io::ErrorKind::WouldBlock => Ok(()),
            result => Ok(result?),
        }
    }

    fn bind_outputs(&self) {
        let interface = wl_output::WlOutput::interface().name;
        let outputs = self.globals.contents().clone_list().into_iter().filter(|global| global.interface == interface);

        for global in outputs {
            bind_output(self.globals.registry(), global.name, global.version, &self.handle);
        }
    }
}

fn read(guard: wayland_client::backend::ReadEventsGuard) -> anyhow::Result<()> {
    match guard.read() {
        Err(WaylandError::Io(error)) if error.kind() == std::io::ErrorKind::WouldBlock => Ok(()),
        Err(error) => Err(error.into()),
        Ok(_) => Ok(()),
    }
}

fn bind_output(registry: &wl_registry::WlRegistry, name: u32, version: u32, handle: &QueueHandle<State>) {
    registry.bind::<wl_output::WlOutput, _, _>(name, version.min(4), handle, name);
}

impl State {
    pub fn output(&self, name: &str) -> Option<&Output> {
        self.outputs.iter().find(|output| output.name == name)
    }
}

impl Display for Link {
    fn handle(&self) -> Box<dyn wgpu::wgt::WgpuHasDisplayHandle> {
        Box::new(SharedDisplay(self.borrow().connection.clone()))
    }

    fn wait(&self, others: &[BorrowedFd<'_>], timeout: Duration) -> anyhow::Result<()> {
        self.borrow_mut().wait(others, timeout)
    }
}

fn to_physical(logical: u32, scale_120: u32) -> u32 {
    (logical * scale_120 + 60) / 120
}

/// Splits a Wayland array of native-endian 32-bit values.
fn words(bytes: &[u8]) -> impl Iterator<Item = u32> {
    bytes.chunks_exact(4).filter_map(|chunk| chunk.try_into().ok()).map(u32::from_ne_bytes)
}

delegate_noop!(State: ignore WlCompositor);
delegate_noop!(State: ignore WlSurface);
delegate_noop!(State: ignore WlRegion);
delegate_noop!(State: ignore wl_shm::WlShm);
delegate_noop!(State: ignore WlShmPool);
delegate_noop!(State: ignore WlBuffer);
delegate_noop!(State: ignore WpViewporter);
delegate_noop!(State: ignore WpViewport);
delegate_noop!(State: ignore WpFractionalScaleManagerV1);

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        match event {
            wl_registry::Event::Global { name, interface, version }
                if interface == wl_output::WlOutput::interface().name =>
            {
                bind_output(registry, name, version, handle);
            }
            wl_registry::Event::GlobalRemove { name } => {
                state.outputs.retain(|output| output.proxy.data::<u32>() != Some(&name));
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_output::WlOutput, u32> for State {
    fn event(
        state: &mut Self,
        proxy: &wl_output::WlOutput,
        event: wl_output::Event,
        _: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if !state.outputs.iter().any(|output| output.proxy == *proxy) {
            state.outputs.push(Output { proxy: proxy.clone(), name: String::new(), scale: 1 });
        }
        let Some(output) = state.outputs.iter_mut().find(|output| output.proxy == *proxy) else { return };

        match event {
            wl_output::Event::Name { name } => output.name = name,
            wl_output::Event::Scale { factor } => output.scale = factor.max(1).unsigned_abs(),
            _ => {}
        }
    }
}
