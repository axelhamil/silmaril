//! A window that no window manager handles, kept right above the target and letting every input through.

use std::sync::Arc;

use anyhow::Context;
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{ConfigureWindowAux, ConnectionExt as _, Rectangle, StackMode};

use super::Link;
use super::canvas::Canvas;
use crate::domain::view::{Placement, Rect};
use crate::infrastructure::linux::contracts::Screen;

pub struct StackedOverlay {
    x11: Link,
    canvas: Arc<Canvas>,
    area: Rect,
    /// The last size that was told.
    size: (u32, u32),
}

impl StackedOverlay {
    pub fn new(x11: &Link, placement: Option<Placement>) -> anyhow::Result<Self> {
        let area = placement.and_then(|placement| placement.window).context("the place of the window is unknown")?;
        let canvas = Canvas::new(x11, geometry(area)?)?;
        x11.has_overlay(canvas.window);

        let mut overlay = Self { x11: x11.clone(), canvas, area, size: (area.width, area.height) };
        overlay.restack()?;
        Ok(overlay)
    }

    fn restack(&mut self) -> anyhow::Result<()> {
        let Some(below) = self.x11.stack().must_go_above else { return Ok(()) };

        let above = ConfigureWindowAux::new().sibling(below).stack_mode(StackMode::ABOVE);
        self.x11.connection.configure_window(self.canvas.window, &above)?;
        self.x11.must_go_above(None);
        Ok(())
    }
}

impl Screen for StackedOverlay {
    fn surface(&self, instance: &wgpu::Instance) -> anyhow::Result<wgpu::Surface<'static>> {
        self.canvas.draw_with(instance)
    }

    fn size(&self) -> (u32, u32) {
        self.size
    }

    fn place(&mut self, placement: Option<Placement>) -> anyhow::Result<bool> {
        self.restack()?;
        let Some(area) = placement.and_then(|placement| placement.window).filter(|area| *area != self.area) else {
            return Ok(false);
        };

        let Rectangle { x, y, width, height } = geometry(area)?;
        let place = ConfigureWindowAux::new().x(i32::from(x)).y(i32::from(y));
        let place = place.width(u32::from(width)).height(u32::from(height));
        self.x11.connection.configure_window(self.canvas.window, &place)?;
        self.area = area;
        Ok(false)
    }

    /// Without a compositing manager, nothing on X11 is transparent: a hidden overlay has to go.
    fn show(&mut self, visible: bool) -> anyhow::Result<()> {
        let connection = &self.x11.connection;
        if visible {
            connection.map_window(self.canvas.window)?;
        } else {
            connection.unmap_window(self.canvas.window)?;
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

fn geometry(area: Rect) -> anyhow::Result<Rectangle> {
    Ok(Rectangle {
        x: area.x.try_into()?,
        y: area.y.try_into()?,
        width: area.width.try_into()?,
        height: area.height.try_into()?,
    })
}
