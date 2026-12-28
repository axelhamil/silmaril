//! What wgpu draws on, and the connection it goes through.

use std::ptr::NonNull;
use std::sync::Arc;

use anyhow::Context;
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle,
    WaylandDisplayHandle, WaylandWindowHandle, WindowHandle,
};
use wayland_client::protocol::{wl_compositor::WlCompositor, wl_surface::WlSurface};
use wayland_client::{Connection, Proxy};

use super::Wayland;

/// A surface that lets every input through. It is shared with what wgpu draws on it, so the last of the two to go
/// destroys it: only [`Drop`] may do that.
#[derive(Debug)]
pub struct Canvas {
    pub(super) surface: WlSurface,
    display: SharedDisplay,
}

impl Canvas {
    pub fn new(wayland: &Wayland, compositor: &WlCompositor) -> Arc<Self> {
        let surface = compositor.create_surface(&wayland.handle, ());
        let nothing = compositor.create_region(&wayland.handle, ());
        surface.set_input_region(Some(&nothing));
        nothing.destroy();

        Arc::new(Self { surface, display: SharedDisplay(wayland.connection.clone()) })
    }

    pub fn draw_with(self: &Arc<Self>, instance: &wgpu::Instance) -> anyhow::Result<wgpu::Surface<'static>> {
        instance.create_surface(self.clone()).context("cannot draw on the overlay")
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        self.surface.destroy();
    }
}

impl HasWindowHandle for Canvas {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let surface = NonNull::new(self.surface.id().as_ptr().cast()).ok_or(HandleError::Unavailable)?;
        let raw = RawWindowHandle::Wayland(WaylandWindowHandle::new(surface));

        // SAFETY: the surface is only destroyed when `self` goes, and the connection held beside it stays open.
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

impl HasDisplayHandle for Canvas {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.display.display_handle()
    }
}

#[derive(Debug)]
pub struct SharedDisplay(pub Connection);

impl HasDisplayHandle for SharedDisplay {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        let display = NonNull::new(self.0.backend().display_ptr().cast()).ok_or(HandleError::Unavailable)?;
        let raw = RawDisplayHandle::Wayland(WaylandDisplayHandle::new(display));

        // SAFETY: the connection held by `self` keeps the display alive for the lifetime of the handle.
        Ok(unsafe { DisplayHandle::borrow_raw(raw) })
    }
}
