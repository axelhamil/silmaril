//! What each system implements.

use std::ops::ControlFlow;

#[cfg(doc)]
use crate::Session;
use crate::Target;

pub enum SessionEvent<'a> {
    /// A new frame. The texture is only valid during the call and is never sRGB-typed.
    Frame(&'a wgpu::Texture),
    /// The overlay changed size, in physical pixels.
    Resized { width: u32, height: u32 },
    /// The target got covered or left the screen, or came back. While hidden the overlay must be transparent.
    Visible(bool),
    /// Nothing happened for a while (at most 50 ms): time to look at commands.
    Idle,
}

/// Contract of [`Session`], implemented once per system.
pub trait Platform: Sized {
    /// Finds the target and creates the overlay on its screen. Nothing is captured yet.
    fn open(target: &Target) -> anyhow::Result<Self>;

    /// Display handle to create the [`wgpu::Instance`] with, when the system needs one.
    fn display(&self) -> Option<Box<dyn wgpu::wgt::WgpuHasDisplayHandle>>;

    /// Surface of the overlay, which it keeps alive: the two can go in any order.
    fn surface(&self, instance: &wgpu::Instance) -> anyhow::Result<wgpu::Surface<'static>>;

    /// Size of the overlay, in physical pixels.
    fn size(&self) -> (u32, u32);

    /// Title the target had when it was found, or its application when it has none.
    fn title(&self) -> &str;

    /// Process of the target, when the system tells.
    fn process(&self) -> Option<u32>;

    /// Captures the target until it closes or `on_event` breaks. Frames that arrive while `on_event` runs are dropped,
    /// never queued.
    fn run(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        on_event: &mut dyn FnMut(SessionEvent<'_>) -> anyhow::Result<ControlFlow<()>>,
    ) -> anyhow::Result<()>;
}
