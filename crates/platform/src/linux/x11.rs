//! Connection to an X server and what it tells us.

mod capture;
mod overlay;

use std::cell::Cell;
use std::os::fd::{AsFd, BorrowedFd};
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, ensure};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, RawDisplayHandle, RawWindowHandle, XcbDisplayHandle, XcbWindowHandle,
};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use x11rb::connection::{Connection as _, RequestConnection as _};
use x11rb::protocol::xproto::{Atom, ChangeWindowAttributesAux, ConnectionExt as _, EventMask, Screen, Window};
use x11rb::protocol::{Event, composite, damage, shape};
use x11rb::xcb_ffi::XCBConnection;

pub use self::capture::WindowSource;
pub use self::overlay::StackedOverlay;
use super::ports::Display;

x11rb::atom_manager! {
    pub Atoms: AtomsCookie {
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        _NET_CLIENT_LIST_STACKING,
        _NET_WM_NAME,
        _NET_WM_PID,
        UTF8_STRING,
    }
}

/// Shared by the adapters that live on the same connection.
pub type Link = Rc<X11>;

pub struct X11 {
    pub connection: Arc<XCBConnection>,
    pub root: Window,
    pub atoms: Atoms,
    screen: Screen,
    /// A window was moved, raised, shown or hidden.
    desk_changed: Cell<bool>,
    /// The followed window was drawn.
    drawn: Cell<bool>,
    /// Until it is gone.
    followed: Cell<Option<Window>>,
    stack: Cell<Stack>,
}

/// Where the overlay belongs among the windows of the screen.
#[derive(Clone, Copy, Default)]
pub struct Stack {
    /// Known once it exists.
    pub overlay: Option<Window>,
    /// The window right under it, when it is not there yet.
    pub must_go_above: Option<Window>,
}

impl X11 {
    pub fn connect() -> anyhow::Result<Self> {
        let (connection, screen) = XCBConnection::connect(None).context("cannot reach the X server")?;
        let screen = connection.setup().roots.get(screen).context("the X server has no screen")?.clone();

        for extension in [composite::X11_EXTENSION_NAME, damage::X11_EXTENSION_NAME, shape::X11_EXTENSION_NAME] {
            ensure!(
                connection.extension_information(extension)?.is_some(),
                "the X server does not have the {extension} extension"
            );
        }
        composite::query_version(&connection, 0, 4)?.reply()?;
        damage::query_version(&connection, 1, 1)?.reply()?;

        let atoms = Atoms::new(&connection)?.reply()?;
        let events = ChangeWindowAttributesAux::new().event_mask(EventMask::SUBSTRUCTURE_NOTIFY);
        connection.change_window_attributes(screen.root, &events)?.check()?;

        Ok(Self {
            connection: Arc::new(connection),
            root: screen.root,
            atoms,
            screen,
            desk_changed: Cell::new(false),
            drawn: Cell::new(false),
            followed: Cell::new(None),
            stack: Cell::default(),
        })
    }

    pub fn take_desk_changed(&self) -> bool {
        self.desk_changed.take()
    }

    pub fn stack(&self) -> Stack {
        self.stack.get()
    }

    pub fn must_go_above(&self, window: Option<Window>) {
        self.stack.set(Stack { must_go_above: window, ..self.stack.get() });
    }

    /// The numbers in a property, none when the window does not have it or is gone.
    pub fn numbers(&self, window: Window, property: Atom) -> anyhow::Result<Vec<u32>> {
        let any = x11rb::NONE;
        let reply = self.connection.get_property(false, window, property, any, 0, u32::MAX / 4)?.reply();
        Ok(reply.ok().and_then(|reply| Some(reply.value32()?.collect())).unwrap_or_default())
    }

    /// Handles what has arrived. Tells whether there was anything.
    fn read_events(&self) -> anyhow::Result<bool> {
        let mut found = false;
        while let Some(event) = self.connection.poll_for_event()? {
            found = true;
            match event {
                Event::DamageNotify(_) => self.drawn.set(true),
                Event::DestroyNotify(event) => {
                    self.followed.set(self.followed.get().filter(|followed| *followed != event.window));
                    self.desk_changed.set(true);
                }
                Event::Error(error) => log::debug!("the X server refused a request: {error:?}"),
                _ => self.desk_changed.set(true),
            }
        }
        Ok(found)
    }

    fn raw_display(&self) -> RawDisplayHandle {
        raw_display(&self.connection)
    }
}

impl Display for Link {
    fn handle(&self) -> Box<dyn wgpu::wgt::WgpuHasDisplayHandle> {
        Box::new(SharedDisplay(self.connection.clone()))
    }

    fn wait(&self, others: &[BorrowedFd<'_>], timeout: Duration) -> anyhow::Result<()> {
        self.connection.flush()?;
        if self.read_events()? {
            return Ok(());
        }

        let ours = self.connection.as_fd();
        let mut fds: Vec<_> =
            others.iter().chain([&ours]).map(|fd| PollFd::from_borrowed_fd(*fd, PollFlags::IN)).collect();
        match poll(&mut fds, Some(&Timespec::try_from(timeout)?)) {
            Ok(_) | Err(rustix::io::Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
        self.read_events()?;
        Ok(())
    }
}

fn raw_display(connection: &XCBConnection) -> RawDisplayHandle {
    RawDisplayHandle::Xcb(XcbDisplayHandle::new(NonNull::new(connection.get_raw_xcb_connection()), 0))
}

struct SharedDisplay(Arc<XCBConnection>);

impl std::fmt::Debug for SharedDisplay {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("X11")
    }
}

impl HasDisplayHandle for SharedDisplay {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        // SAFETY: `self` keeps the connection open for the lifetime of the handle.
        Ok(unsafe { DisplayHandle::borrow_raw(raw_display(&self.0)) })
    }
}
