//! An image of our device that the compositor writes through linux-dmabuf.

use std::os::fd::{AsFd, OwnedFd};

use anyhow::Context;
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::{Connection, Dispatch, QueueHandle, delegate_noop, event_created_child};
use wayland_protocols::wp::linux_dmabuf::zv1::client::{
    zwp_linux_buffer_params_v1::{self, Flags, ZwpLinuxBufferParamsV1},
    zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1,
};

use super::{State, Wayland};
use crate::infrastructure::linux::dmabuf::{Plane, allocate, wait_for_writes};

pub struct DmabufImage {
    pub buffer: WlBuffer,
    pub texture: wgpu::Texture,
    pub modifier: u64,
    file: OwnedFd,
}

impl DmabufImage {
    pub fn new(
        wayland: &mut Wayland,
        device: &wgpu::Device,
        descriptor: &wgpu::TextureDescriptor<'_>,
        fourcc: u32,
        modifiers: &[u64],
    ) -> anyhow::Result<Self> {
        let (texture, file, layout) = allocate(device, descriptor, modifiers)?;
        let buffer = create_buffer(wayland, &file, &layout, fourcc, descriptor.size)?;

        Ok(Self { buffer, texture, modifier: layout.modifier, file })
    }

    pub fn wait_for_writes(&self) -> anyhow::Result<()> {
        wait_for_writes(self.file.as_fd())
    }
}

impl Drop for DmabufImage {
    fn drop(&mut self) {
        self.buffer.destroy();
    }
}

fn create_buffer(
    wayland: &mut Wayland,
    file: &OwnedFd,
    layout: &Plane,
    fourcc: u32,
    size: wgpu::Extent3d,
) -> anyhow::Result<WlBuffer> {
    let dmabuf: ZwpLinuxDmabufV1 = wayland.require(3)?;
    let params = dmabuf.create_params(&wayland.handle, ());
    let (high, low) = ((layout.modifier >> 32) as u32, layout.modifier as u32);
    params.add(file.as_fd(), 0, layout.offset, layout.stride, high, low);

    wayland.state.import = None;
    params.create(size.width.cast_signed(), size.height.cast_signed(), fourcc, Flags::empty());
    while wayland.state.import.is_none() {
        wayland.roundtrip()?;
    }

    params.destroy();
    dmabuf.destroy();
    wayland.state.import.take().flatten().context("the compositor refused the shared image")
}

delegate_noop!(State: ignore ZwpLinuxDmabufV1);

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
