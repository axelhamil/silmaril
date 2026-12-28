use std::ops::ControlFlow;

use crate::{Event, Platform, Target, WindowInfo};

pub struct Session;

pub fn windows() -> anyhow::Result<Vec<WindowInfo>> {
    anyhow::bail!("not implemented")
}

impl Platform for Session {
    fn open(_target: &Target) -> anyhow::Result<Self> {
        anyhow::bail!("not implemented")
    }

    fn display(&self) -> Option<Box<dyn wgpu::wgt::WgpuHasDisplayHandle>> {
        None
    }

    fn surface(&self, _instance: &wgpu::Instance) -> anyhow::Result<wgpu::Surface<'static>> {
        anyhow::bail!("not implemented")
    }

    fn size(&self) -> (u32, u32) {
        (0, 0)
    }

    fn run(
        &mut self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _on_event: &mut dyn FnMut(Event<'_>) -> anyhow::Result<ControlFlow<()>>,
    ) -> anyhow::Result<()> {
        anyhow::bail!("not implemented")
    }
}
