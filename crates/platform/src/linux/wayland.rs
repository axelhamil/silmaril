//! Connection to the compositor and everything it tells us.

mod capture;
mod cosmic;
mod overlay;
mod shm;
mod window;

use std::cell::RefCell;
use std::os::fd::BorrowedFd;
use std::ptr::NonNull;
use std::rc::Rc;
use std::time::Duration;

use anyhow::Context;
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, RawDisplayHandle, RawWindowHandle, WaylandDisplayHandle,
    WaylandWindowHandle,
};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use wayland_client::backend::WaylandError;
use wayland_client::globals::{BindError, GlobalList, GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
    wl_buffer::WlBuffer, wl_compositor::WlCompositor, wl_output, wl_region::WlRegion, wl_registry, wl_shm,
    wl_shm_pool::WlShmPool, wl_surface::WlSurface,
};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum, delegate_noop, event_created_child};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1::{self, ExtForeignToplevelHandleV1},
    ext_foreign_toplevel_list_v1::{self, ExtForeignToplevelListV1},
};
use wayland_protocols::ext::image_capture_source::v1::client::{
    ext_foreign_toplevel_image_capture_source_manager_v1::ExtForeignToplevelImageCaptureSourceManagerV1,
    ext_image_capture_source_v1::ExtImageCaptureSourceV1,
};
use wayland_protocols::ext::image_copy_capture::v1::client::{
    ext_image_copy_capture_frame_v1::{self, ExtImageCopyCaptureFrameV1, FailureReason},
    ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1,
    ext_image_copy_capture_session_v1::{self, ExtImageCopyCaptureSessionV1},
};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    wp_fractional_scale_v1::{self, WpFractionalScaleV1},
};
use wayland_protocols::wp::linux_dmabuf::zv1::client::{
    zwp_linux_buffer_params_v1::{self, ZwpLinuxBufferParamsV1},
    zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter};
use wayland_protocols_wlr::foreign_toplevel::v1::client::{
    zwlr_foreign_toplevel_handle_v1::{self, ZwlrForeignToplevelHandleV1},
    zwlr_foreign_toplevel_manager_v1::{self, ZwlrForeignToplevelManagerV1},
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::ZwlrLayerShellV1,
    zwlr_layer_surface_v1::{self, ZwlrLayerSurfaceV1},
};

pub use self::capture::ToplevelSource;
use self::cosmic::CosmicState;
pub use self::cosmic::CosmicWindow;
pub use self::overlay::LayerOverlay;
pub use self::window::PictureWindow;
use self::window::WindowState;
use super::ports::{Display, Found};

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
    pub import: Option<Option<WlBuffer>>,
}

#[derive(Clone, Debug)]
pub struct Toplevel {
    pub handle: ExtForeignToplevelHandleV1,
    pub identifier: String,
    pub app: String,
    pub title: String,
}

pub struct Output {
    pub proxy: wl_output::WlOutput,
    pub name: String,
    pub scale: u32,
}

/// A window as seen by wlr-foreign-toplevel-management, the only generic protocol that tells its state.
pub struct ManagedToplevel {
    pub handle: ZwlrForeignToplevelHandleV1,
    pub app: String,
    pub title: String,
    pub activated: bool,
    pub fullscreen: bool,
    pub minimized: bool,
    pub output: Option<wl_output::WlOutput>,
}

#[derive(Default)]
pub struct LayerState {
    pub configure: Option<(u32, u32, u32)>,
    pub scale_120: Option<u32>,
    pub closed: bool,
}

#[derive(Default)]
pub struct SessionState {
    pub serial: u64,
    pub constraints: Option<Constraints>,
    /// Size of the images.
    pub size: (u32, u32),
    pub stopped: bool,
    incoming: Constraints,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Constraints {
    pub width: u32,
    pub height: u32,
    pub shm: Vec<u32>,
    pub dmabuf: Vec<(u32, Vec<u64>)>,
    /// Graphics card of the compositor.
    pub card: Option<u64>,
}

#[derive(Default)]
pub struct FrameState {
    pub serial: u64,
    pub copied_at: Duration,
    pub outcome: Option<Result<(), WEnum<FailureReason>>>,
}

pub struct Serial(pub u64);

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

    /// Fills the list of the windows that can be captured one by one. False when the compositor has no such thing.
    pub fn list_windows(&mut self) -> bool {
        let list: Result<ExtForeignToplevelListV1, _> = self.bind(1);
        let can_capture = self.offers::<ExtForeignToplevelImageCaptureSourceManagerV1>()
            && self.offers::<ExtImageCopyCaptureManagerV1>();

        list.is_ok() && can_capture && self.roundtrip().is_ok() && self.roundtrip().is_ok()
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
    pub fn windows(&self) -> Vec<Found> {
        self.toplevels.iter().map(Toplevel::found).collect()
    }

    pub fn output(&self, name: &str) -> Option<&Output> {
        self.outputs.iter().find(|output| output.name == name)
    }

    fn managed(&mut self, handle: &ZwlrForeignToplevelHandleV1) -> Option<&mut ManagedToplevel> {
        self.managed.iter_mut().find(|toplevel| toplevel.handle == *handle)
    }
}

impl Toplevel {
    fn found(&self) -> Found {
        Found { id: self.identifier.clone(), app: self.app.clone(), title: self.title.clone() }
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

/// Surface to draw on `window` with.
fn create_surface(
    instance: &wgpu::Instance,
    connection: &Connection,
    window: &WlSurface,
) -> anyhow::Result<wgpu::Surface<'static>> {
    let window = NonNull::new(window.id().as_ptr().cast()).context("the overlay surface is gone")?;
    let target = wgpu::SurfaceTargetUnsafe::RawHandle {
        raw_display_handle: Some(raw_display(connection)?),
        raw_window_handle: RawWindowHandle::Wayland(WaylandWindowHandle::new(window)),
    };

    // SAFETY: both pointers come from live libwayland objects owned by the session, which outlives the surface by
    // contract.
    let surface = unsafe { instance.create_surface_unsafe(target)? };
    Ok(surface)
}

fn raw_display(connection: &Connection) -> anyhow::Result<RawDisplayHandle> {
    let display = NonNull::new(connection.backend().display_ptr().cast()).context("the Wayland display is gone")?;
    Ok(RawDisplayHandle::Wayland(WaylandDisplayHandle::new(display)))
}

#[derive(Debug)]
struct SharedDisplay(Connection);

impl HasDisplayHandle for SharedDisplay {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        let raw = raw_display(&self.0).map_err(|_| HandleError::Unavailable)?;

        // SAFETY: the connection held by `self` keeps the display alive for the lifetime of the handle.
        Ok(unsafe { DisplayHandle::borrow_raw(raw) })
    }
}

impl SessionState {
    pub fn new(serial: u64) -> Self {
        Self { serial, ..Self::default() }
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
delegate_noop!(State: ignore ZwpLinuxDmabufV1);
delegate_noop!(State: ignore WpViewporter);
delegate_noop!(State: ignore WpViewport);
delegate_noop!(State: ignore WpFractionalScaleManagerV1);
delegate_noop!(State: ignore ZwlrLayerShellV1);
delegate_noop!(State: ignore ExtImageCaptureSourceV1);
delegate_noop!(State: ignore ExtForeignToplevelImageCaptureSourceManagerV1);
delegate_noop!(State: ignore ExtImageCopyCaptureManagerV1);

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

impl Dispatch<ExtForeignToplevelListV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ExtForeignToplevelListV1,
        event: ext_foreign_toplevel_list_v1::Event,
        _: &(),
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        if let ext_foreign_toplevel_list_v1::Event::Toplevel { toplevel } = event {
            state.cosmic.listed(&toplevel, queue);
            state.toplevels.push(Toplevel {
                handle: toplevel,
                identifier: String::new(),
                app: String::new(),
                title: String::new(),
            });
        }
    }

    event_created_child!(State, ExtForeignToplevelListV1, [
        ext_foreign_toplevel_list_v1::EVT_TOPLEVEL_OPCODE => (ExtForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ExtForeignToplevelHandleV1, ()> for State {
    fn event(
        state: &mut Self,
        handle: &ExtForeignToplevelHandleV1,
        event: ext_foreign_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use ext_foreign_toplevel_handle_v1::Event;

        let Some(index) = state.toplevels.iter().position(|toplevel| toplevel.handle == *handle) else { return };
        let toplevel = &mut state.toplevels[index];

        match event {
            Event::Identifier { identifier } => toplevel.identifier = identifier,
            Event::AppId { app_id } => toplevel.app = app_id,
            Event::Title { title } => toplevel.title = title,
            Event::Closed => {
                state.toplevels.remove(index);
                state.cosmic.unlisted(handle);
                handle.destroy();
            }
            _ => {}
        }
    }
}

impl Dispatch<ZwlrForeignToplevelManagerV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwlrForeignToplevelManagerV1,
        event: zwlr_foreign_toplevel_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwlr_foreign_toplevel_manager_v1::Event::Toplevel { toplevel } = event {
            state.managed.push(ManagedToplevel {
                handle: toplevel,
                app: String::new(),
                title: String::new(),
                activated: false,
                fullscreen: false,
                minimized: false,
                output: None,
            });
        }
    }

    event_created_child!(State, ZwlrForeignToplevelManagerV1, [
        zwlr_foreign_toplevel_manager_v1::EVT_TOPLEVEL_OPCODE => (ZwlrForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ZwlrForeignToplevelHandleV1, ()> for State {
    fn event(
        state: &mut Self,
        handle: &ZwlrForeignToplevelHandleV1,
        event: zwlr_foreign_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use zwlr_foreign_toplevel_handle_v1::{Event, State as Flag};

        if matches!(event, Event::Closed) {
            state.managed.retain(|toplevel| toplevel.handle != *handle);
            handle.destroy();
            return;
        }
        let Some(toplevel) = state.managed(handle) else { return };

        match event {
            Event::AppId { app_id } => toplevel.app = app_id,
            Event::Title { title } => toplevel.title = title,
            Event::OutputEnter { output } => toplevel.output = Some(output),
            Event::OutputLeave { output } if toplevel.output.as_ref() == Some(&output) => toplevel.output = None,
            Event::State { state: flags } => {
                let has = |flag: Flag| words(&flags).any(|word| word == flag as u32);
                toplevel.activated = has(Flag::Activated);
                toplevel.fullscreen = has(Flag::Fullscreen);
                toplevel.minimized = has(Flag::Minimized);
            }
            _ => {}
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_layer_surface_v1::Event::Configure { serial, width, height } => {
                state.layer.configure = Some((serial, width, height));
            }
            zwlr_layer_surface_v1::Event::Closed => state.layer.closed = true,
            _ => {}
        }
    }
}

impl Dispatch<WpFractionalScaleV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            state.layer.scale_120 = Some(scale);
        }
    }
}

impl Dispatch<ExtImageCopyCaptureSessionV1, Serial> for State {
    fn event(
        state: &mut Self,
        _: &ExtImageCopyCaptureSessionV1,
        event: ext_image_copy_capture_session_v1::Event,
        serial: &Serial,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use ext_image_copy_capture_session_v1::Event;

        let session = &mut state.session;
        if session.serial != serial.0 {
            return;
        }

        match event {
            Event::BufferSize { width, height } => {
                session.incoming.width = width;
                session.incoming.height = height;
            }
            Event::ShmFormat { format } => session.incoming.shm.push(format.into()),
            Event::DmabufDevice { device } => {
                session.incoming.card = device.try_into().ok().map(u64::from_ne_bytes);
            }
            Event::DmabufFormat { format, modifiers } => {
                let modifiers = modifiers.chunks_exact(8).filter_map(|chunk| chunk.try_into().ok());
                session.incoming.dmabuf.push((format, modifiers.map(u64::from_ne_bytes).collect()));
            }
            Event::Done => {
                let constraints = std::mem::take(&mut session.incoming);
                session.size = (constraints.width, constraints.height);
                session.constraints = Some(constraints);
            }
            Event::Stopped => session.stopped = true,
            _ => {}
        }
    }
}

impl Dispatch<ExtImageCopyCaptureFrameV1, Serial> for State {
    fn event(
        state: &mut Self,
        _: &ExtImageCopyCaptureFrameV1,
        event: ext_image_copy_capture_frame_v1::Event,
        serial: &Serial,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        use ext_image_copy_capture_frame_v1::Event;

        let frame = &mut state.frame;
        if frame.serial != serial.0 {
            return;
        }

        match event {
            Event::PresentationTime { tv_sec_hi, tv_sec_lo, tv_nsec } => {
                frame.copied_at = Duration::new((u64::from(tv_sec_hi) << 32) | u64::from(tv_sec_lo), tv_nsec);
            }
            Event::Ready => frame.outcome = Some(Ok(())),
            Event::Failed { reason } => frame.outcome = Some(Err(reason)),
            _ => {}
        }
    }
}

impl Dispatch<ZwpLinuxBufferParamsV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwpLinuxBufferParamsV1,
        event: zwp_linux_buffer_params_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_linux_buffer_params_v1::Event::Created { buffer } => state.import = Some(Some(buffer)),
            zwp_linux_buffer_params_v1::Event::Failed => state.import = Some(None),
            _ => {}
        }
    }

    event_created_child!(State, ZwpLinuxBufferParamsV1, [
        zwp_linux_buffer_params_v1::EVT_CREATED_OPCODE => (WlBuffer, ()),
    ]);
}
