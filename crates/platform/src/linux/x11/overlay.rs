//! A window that no window manager handles, kept right above the target and letting every input through.

use std::num::NonZeroU32;

use anyhow::Context;
use x11rb::connection::Connection as _;
use x11rb::protocol::shape::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{
    AtomEnum, ClipOrdering, ConfigureWindowAux, ConnectionExt as _, CreateWindowAux, PropMode, StackMode, Window,
    WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

use super::{Link, RawWindowHandle, XcbWindowHandle};
use crate::linux::ports::{Placement, Rect, Screen};

pub struct StackedOverlay {
    x11: Link,
    window: Window,
    area: Rect,
    /// The last size that was told.
    size: (u32, u32),
}

impl StackedOverlay {
    pub fn new(x11: &Link, placement: Option<Placement>) -> anyhow::Result<Self> {
        let area = placement.and_then(|placement| placement.window).context("the place of the window is unknown")?;
        let connection = &x11.connection;
        let window = connection.generate_id()?;
        let (x, y, width, height) = geometry(area)?;

        // Without a background, the target stays on show until the first image.
        let options = CreateWindowAux::new().override_redirect(1);
        let (depth, visual) = (x11.screen.root_depth, x11.screen.root_visual);
        connection
            .create_window(
                depth,
                window,
                x11.root,
                x,
                y,
                width,
                height,
                0,
                WindowClass::INPUT_OUTPUT,
                visual,
                &options,
            )?
            .check()?;
        connection.change_property8(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_CLASS,
            AtomEnum::STRING,
            b"silmaril\0silmaril\0",
        )?;
        let everything = (shape::SO::SET, shape::SK::INPUT, ClipOrdering::UNSORTED);
        connection.shape_rectangles(everything.0, everything.1, everything.2, window, 0, 0, &[])?.check()?;

        x11.stack.set(super::Stack { overlay: Some(window), ..x11.stack.get() });
        let mut overlay = Self { x11: x11.clone(), window, area, size: (area.width, area.height) };
        overlay.restack()?;
        Ok(overlay)
    }

    fn restack(&mut self) -> anyhow::Result<()> {
        let Some(below) = self.x11.stack().must_go_above else { return Ok(()) };

        let above = ConfigureWindowAux::new().sibling(below).stack_mode(StackMode::ABOVE);
        self.x11.connection.configure_window(self.window, &above)?;
        self.x11.must_go_above(None);
        Ok(())
    }
}

impl Screen for StackedOverlay {
    fn surface(&self, instance: &wgpu::Instance) -> anyhow::Result<wgpu::Surface<'static>> {
        let window = NonZeroU32::new(self.window).context("the overlay window is gone")?;
        let target = wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle: Some(self.x11.raw_display()),
            raw_window_handle: RawWindowHandle::Xcb(XcbWindowHandle::new(window)),
        };

        // SAFETY: the connection and the window belong to the session, which outlives the surface by contract.
        Ok(unsafe { instance.create_surface_unsafe(target)? })
    }

    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn place(&mut self, placement: Option<Placement>) -> anyhow::Result<bool> {
        self.restack()?;
        let Some(area) = placement.and_then(|placement| placement.window).filter(|area| *area != self.area) else {
            return Ok(false);
        };

        let (x, y, width, height) = geometry(area)?;
        let place = ConfigureWindowAux::new().x(i32::from(x)).y(i32::from(y));
        let place = place.width(u32::from(width)).height(u32::from(height));
        self.x11.connection.configure_window(self.window, &place)?;
        self.area = area;
        Ok(false)
    }

    /// Without a compositing manager, nothing on X11 is transparent: a hidden overlay has to go.
    fn show(&mut self, visible: bool) -> anyhow::Result<()> {
        let connection = &self.x11.connection;
        if visible {
            connection.map_window(self.window)?;
        } else {
            connection.unmap_window(self.window)?;
        }
        connection.flush()?;
        Ok(())
    }

    fn update(&mut self) -> Option<(u32, u32)> {
        let size = (self.area.width, self.area.height);
        let has_changed = std::mem::replace(&mut self.size, size) != size;
        has_changed.then_some(size)
    }
}

impl Drop for StackedOverlay {
    fn drop(&mut self) {
        let destroyed = self.x11.connection.destroy_window(self.window).map(drop);
        if destroyed.and_then(|()| self.x11.connection.flush()).is_err() {
            log::debug!("the X server was already gone");
        }
    }
}

fn geometry(area: Rect) -> anyhow::Result<(i16, i16, u16, u16)> {
    Ok((area.x.try_into()?, area.y.try_into()?, area.width.try_into()?, area.height.try_into()?))
}
