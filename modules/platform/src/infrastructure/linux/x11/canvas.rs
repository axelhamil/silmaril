//! What wgpu draws on, and the connection it goes through.

use std::num::NonZeroU32;
use std::ptr::NonNull;
use std::sync::Arc;

use anyhow::Context;
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle, WindowHandle,
    XcbDisplayHandle, XcbWindowHandle,
};
use x11rb::connection::Connection as _;
use x11rb::protocol::shape::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{
    AtomEnum, ClipOrdering, ConnectionExt as _, CreateWindowAux, PropMode, Rectangle, Window, WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;
use x11rb::xcb_ffi::XCBConnection;

use super::X11;

/// A window that no window manager handles and that lets every input through. It is shared with what wgpu draws on it,
/// so the last of the two to go destroys it: only [`Drop`] may do that.
#[derive(Debug)]
pub struct Canvas {
    pub window: Window,
    display: SharedDisplay,
}

impl Canvas {
    pub fn new(x11: &X11, area: Rectangle) -> anyhow::Result<Arc<Self>> {
        let connection = &x11.connection;
        let window = connection.generate_id()?;
        let (depth, visual) = (x11.screen.root_depth, x11.screen.root_visual);
        let Rectangle { x, y, width, height } = area;
        let kind = WindowClass::INPUT_OUTPUT;
        // Without a background, the target stays on show until the first image.
        let options = CreateWindowAux::new().override_redirect(1);

        connection.create_window(depth, window, x11.root, x, y, width, height, 0, kind, visual, &options)?.check()?;
        let canvas = Self { window, display: SharedDisplay(connection.clone()) };

        let name = b"silmaril\0silmaril\0";
        connection.change_property8(PropMode::REPLACE, window, AtomEnum::WM_CLASS, AtomEnum::STRING, name)?;
        connection
            .shape_rectangles(shape::SO::SET, shape::SK::INPUT, ClipOrdering::UNSORTED, window, 0, 0, &[])?
            .check()?;
        Ok(Arc::new(canvas))
    }

    pub fn draw_with(self: &Arc<Self>, instance: &wgpu::Instance) -> anyhow::Result<wgpu::Surface<'static>> {
        instance.create_surface(self.clone()).context("cannot draw on the overlay")
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        let connection = &self.display.0;
        let destroyed = connection.destroy_window(self.window).map(drop);
        if destroyed.and_then(|()| connection.flush()).is_err() {
            log::debug!("the X server was already gone");
        }
    }
}

impl HasWindowHandle for Canvas {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let window = NonZeroU32::new(self.window).ok_or(HandleError::Unavailable)?;
        let raw = RawWindowHandle::Xcb(XcbWindowHandle::new(window));

        // SAFETY: the window is only destroyed when `self` goes, and the connection held beside it stays open.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

impl HasDisplayHandle for Canvas {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.display.display_handle()
    }
}

pub struct SharedDisplay(pub Arc<XCBConnection>);

impl std::fmt::Debug for SharedDisplay {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("X11")
    }
}

impl HasDisplayHandle for SharedDisplay {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        let connection = NonNull::new(self.0.get_raw_xcb_connection());
        let raw = RawDisplayHandle::Xcb(XcbDisplayHandle::new(connection, 0));

        // SAFETY: `self` keeps the connection open for the lifetime of the handle.
        Ok(unsafe { DisplayHandle::borrow_raw(raw) })
    }
}
