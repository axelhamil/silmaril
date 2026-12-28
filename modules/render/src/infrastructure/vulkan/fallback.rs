//! Platforms without the neural engine.

use anyhow::bail;
use silmaril_neural::{NeuralPass, OpticalFlow, RawBuffer, VulkanHandles};
use silmaril_settings::MotionSearch;
use silmaril_vsr::{PictureBuffer, VulkanDevice};

pub(crate) const BACKENDS: wgpu::Backends = wgpu::Backends::PRIMARY;

pub(crate) fn neural_obstacle(_adapter: &wgpu::Adapter) -> Option<String> {
    Some("the neural pass needs Linux and an NVIDIA RTX card".to_owned())
}

pub(crate) fn open(
    adapter: &wgpu::Adapter,
    descriptor: &wgpu::DeviceDescriptor<'_>,
    _with_neural: bool,
) -> anyhow::Result<(wgpu::Device, wgpu::Queue)> {
    Ok(pollster::block_on(adapter.request_device(descriptor))?)
}

pub(crate) fn neural_handles(_device: &wgpu::Device) -> Option<VulkanHandles> {
    None
}

pub(crate) fn import_neural_buffers(
    _device: &wgpu::Device,
    _pass: &NeuralPass,
    _size: (u32, u32),
) -> anyhow::Result<(wgpu::Buffer, wgpu::Buffer)> {
    bail!("the neural pass is not supported on this platform")
}

pub(crate) fn raw_buffer(_buffer: &wgpu::Buffer) -> Option<RawBuffer> {
    None
}

pub(crate) fn has_flow(_device: &wgpu::Device) -> bool {
    false
}

pub(crate) fn open_flow(
    _device: &wgpu::Device,
    _size: (u32, u32),
    _search: MotionSearch,
) -> anyhow::Result<OpticalFlow> {
    bail!("the optical flow is not supported on this platform")
}

pub(crate) fn import_flow_buffers(
    _device: &wgpu::Device,
    _flow: &OpticalFlow,
    _size: (u32, u32),
) -> anyhow::Result<(wgpu::Buffer, wgpu::Buffer)> {
    bail!("the optical flow is not supported on this platform")
}

pub(crate) fn see_other_queue(_device: &wgpu::Device) -> Option<wgpu::CommandBuffer> {
    None
}

pub(crate) fn vulkan_device(_device: &wgpu::Device) -> Option<VulkanDevice> {
    None
}

pub(crate) fn import_picture(_device: &wgpu::Device, _picture: &PictureBuffer) -> anyhow::Result<wgpu::Buffer> {
    bail!("RTX Video is not supported on this platform")
}
