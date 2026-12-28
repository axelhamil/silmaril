//! The Vulkan device, opened by hand so that it carries what the neural engine and the import of captured buffers need.

use std::ffi::CStr;

use anyhow::{Context, bail};
use ash::{ext, khr, vk};
use silmaril_neural::{DeviceFeatures, FlowHandles, NeuralPass, OpticalFlow, VulkanHandles};
use silmaril_settings::MotionSearch;
use silmaril_vsr::{PictureBuffer, VulkanDevice};
use wgpu_hal::api::Vulkan;

pub(crate) const BACKENDS: wgpu::Backends = wgpu::Backends::VULKAN;

/// The family wgpu-hal always works on.
const QUEUE_FAMILY: u32 = 0;
/// Queue 0 is wgpu's. The engine gets its own, so that a build on a worker thread never races with a frame.
const NEURAL_QUEUE: u32 = 1;

/// Four `f32` per pixel.
const NEURAL_BYTES: u64 = 16;
/// A BGRA8 pixel, or a vector.
const FLOW_BYTES: u64 = 4;

/// On top of what wgpu-hal enables by itself, which covers the import of dmabufs.
const INTEROP_EXTENSIONS: [&CStr; 2] = [khr::external_semaphore_fd::NAME, ext::queue_family_foreign::NAME];

pub(crate) fn neural_obstacle(adapter: &wgpu::Adapter) -> Option<String> {
    // SAFETY: the guard is only read, and dropped before the adapter.
    let Some(hal) = (unsafe { adapter.as_hal::<Vulkan>() }) else {
        return Some("the GPU is not driven through Vulkan".to_owned());
    };
    let instance = hal.shared_instance().raw_instance();
    let physical_device = hal.raw_physical_device();

    // SAFETY: `physical_device` comes from this live instance, which wgpu creates for Vulkan 1.3.
    if let Err(obstacle) = unsafe { silmaril_neural::check_device(instance, physical_device) } {
        return Some(obstacle.to_string());
    }

    // SAFETY: same handles.
    let families = unsafe { instance.get_physical_device_queue_family_properties(physical_device) };
    let queues = families.get(QUEUE_FAMILY as usize).map_or(0, |family| family.queue_count);
    (queues <= NEURAL_QUEUE).then(|| "the GPU has no second queue to give to the neural pass".to_owned())
}

pub(crate) fn open(
    adapter: &wgpu::Adapter,
    descriptor: &wgpu::DeviceDescriptor<'_>,
    with_neural: bool,
) -> anyhow::Result<(wgpu::Device, wgpu::Queue)> {
    // SAFETY: the guard is dropped at the end of the function, before the adapter.
    let hal = unsafe { adapter.as_hal::<Vulkan>() }.context("the adapter is not a Vulkan one")?;
    let flow_family = flow_family(&hal).filter(|_| with_neural);
    let mut extensions = device_extensions(&hal, descriptor.required_features, with_neural);
    extensions.extend(flow_family.map(|_| OpticalFlow::EXTENSION));
    let raw = create_device(&hal, descriptor.required_features, &extensions, with_neural, flow_family)?;

    // SAFETY: `raw` was created from this adapter with these extensions, wgpu's features and family; wgpu now owns it.
    let opened = unsafe {
        hal.device_from_raw(
            raw,
            None,
            &extensions,
            descriptor.required_features,
            &descriptor.required_limits,
            &descriptor.memory_hints,
            QUEUE_FAMILY,
            0,
        )
    }?;

    // SAFETY: `opened` comes from this adapter, with the features of `descriptor`.
    Ok(unsafe { adapter.create_device_from_hal::<Vulkan>(opened, descriptor) }?)
}

/// The optical flow is only used beside the network.
fn flow_family(hal: &wgpu_hal::vulkan::Adapter) -> Option<u32> {
    // SAFETY: the physical device comes from this live instance, which wgpu creates for Vulkan 1.3.
    unsafe { OpticalFlow::queue_family(hal.shared_instance().raw_instance(), hal.raw_physical_device()) }
}

fn device_extensions(
    hal: &wgpu_hal::vulkan::Adapter,
    features: wgpu::Features,
    with_neural: bool,
) -> Vec<&'static CStr> {
    let capabilities = hal.physical_device_capabilities();
    let interop = INTEROP_EXTENSIONS.into_iter().filter(|name| capabilities.supports_extension(name));
    let neural = silmaril_neural::required_extensions().iter().copied().filter(|_| with_neural);

    let mut extensions = hal.required_device_extensions(features);
    for name in interop.chain(neural) {
        if !extensions.contains(&name) {
            extensions.push(name);
        }
    }
    extensions
}

fn create_device(
    hal: &wgpu_hal::vulkan::Adapter,
    features: wgpu::Features,
    extensions: &[&'static CStr],
    with_neural: bool,
    flow_family: Option<u32>,
) -> anyhow::Result<ash::Device> {
    let names: Vec<_> = extensions.iter().map(|name| name.as_ptr()).collect();
    let priorities: &[f32] = if with_neural { &[1.0, 1.0] } else { &[1.0] };
    let queue = |family, priorities| {
        vk::DeviceQueueCreateInfo::default().queue_family_index(family).queue_priorities(priorities)
    };
    let mut queues = vec![queue(QUEUE_FAMILY, priorities)];
    queues.extend(flow_family.map(|family| queue(family, &[1.0])));

    let mut wgpu_features = hal.physical_device_features(extensions, features);
    let mut neural_features = DeviceFeatures::default();
    let mut flow_features = vk::PhysicalDeviceOpticalFlowFeaturesNV::default().optical_flow(true);
    let info = vk::DeviceCreateInfo::default().queue_create_infos(&queues).enabled_extension_names(&names);
    let mut info = wgpu_features.add_to_device_create(info);
    if flow_family.is_some() {
        info = info.push_next(&mut flow_features);
    }
    if with_neural {
        // SAFETY: every struct of the chain was pushed by wgpu-hal or above, and is still borrowed.
        info = unsafe { neural_features.enable(info) };
    }

    let instance = hal.shared_instance().raw_instance();
    // SAFETY: the physical device belongs to the instance, and what `info` points to outlives the call.
    unsafe { instance.create_device(hal.raw_physical_device(), &info, None) }.context("vkCreateDevice failed")
}

/// Only for a device opened with the neural extensions.
pub(crate) fn neural_handles(device: &wgpu::Device) -> Option<VulkanHandles> {
    // SAFETY: only handles are copied out; whoever uses them keeps the device alive.
    let hal = unsafe { device.as_hal::<Vulkan>() }?;
    Some(VulkanHandles {
        instance: hal.shared_instance().raw_instance().handle(),
        physical_device: hal.raw_physical_device(),
        device: hal.raw_device().handle(),
        queue_family: QUEUE_FAMILY,
        queue_index: NEURAL_QUEUE,
    })
}

/// The input and the output of `pass` as wgpu buffers. They must be dropped before it.
pub(crate) fn import_neural_buffers(
    device: &wgpu::Device,
    pass: &NeuralPass,
    size: (u32, u32),
) -> anyhow::Result<(wgpu::Buffer, wgpu::Buffer)> {
    let input = import_buffer(device, "neural input", pass.input(), size, NEURAL_BYTES)?;
    let output = import_buffer(device, "neural output", pass.output(), pass.full_size(), NEURAL_BYTES)?;
    Ok((input, output))
}

pub(crate) fn raw_buffer(buffer: &wgpu::Buffer) -> Option<vk::Buffer> {
    // SAFETY: only the handle is copied out; whoever uses it keeps the buffer alive.
    let hal = unsafe { buffer.as_hal::<Vulkan>() }?;
    // SAFETY: the same contract.
    Some(unsafe { hal.raw_handle() })
}

/// Whether the device was opened with the optical flow.
pub(crate) fn has_flow(device: &wgpu::Device) -> bool {
    // SAFETY: the extensions are only read, while the device is borrowed.
    let hal = unsafe { device.as_hal::<Vulkan>() };
    hal.is_some_and(|hal| hal.enabled_device_extensions().contains(&OpticalFlow::EXTENSION))
}

/// Only succeeds on a device opened with the neural extensions, on a GPU with the hardware for it.
pub(crate) fn open_flow(device: &wgpu::Device, size: (u32, u32), search: MotionSearch) -> anyhow::Result<OpticalFlow> {
    let level = match search {
        MotionSearch::Off | MotionSearch::Fast => vk::OpticalFlowPerformanceLevelNV::FAST,
        MotionSearch::Balanced => vk::OpticalFlowPerformanceLevelNV::MEDIUM,
        MotionSearch::Precise => vk::OpticalFlowPerformanceLevelNV::SLOW,
    };
    // SAFETY: only handles are copied out; whoever uses them keeps the device alive.
    let hal = unsafe { device.as_hal::<Vulkan>() }.context("the device is not a Vulkan one")?;
    if !hal.enabled_device_extensions().contains(&OpticalFlow::EXTENSION) {
        bail!("the GPU driver has no optical flow");
    }

    let instance = hal.shared_instance().raw_instance().clone();
    let physical_device = hal.raw_physical_device();
    // SAFETY: both handles are live.
    let queue_family = unsafe { OpticalFlow::queue_family(&instance, physical_device) }.context("no optical flow")?;
    let device = hal.raw_device().clone();
    let handles = FlowHandles { instance, physical_device, device, queue_family, caller_family: QUEUE_FAMILY };
    // SAFETY: the device was opened with the extension, its feature and this queue, which only the renderer uses.
    unsafe { OpticalFlow::new(handles, size, level) }
}

/// The input and the output of `flow` as wgpu buffers. They must be dropped before it.
pub(crate) fn import_flow_buffers(
    device: &wgpu::Device,
    flow: &OpticalFlow,
    (width, height): (u32, u32),
) -> anyhow::Result<(wgpu::Buffer, wgpu::Buffer)> {
    let squares = (width.div_ceil(OpticalFlow::GRID), height.div_ceil(OpticalFlow::GRID));
    let input = import_buffer(device, "optical flow input", flow.input(), (width, height), FLOW_BYTES)?;
    let output = import_buffer(device, "optical flow output", flow.output(), squares, FLOW_BYTES)?;
    Ok((input, output))
}

fn import_buffer(
    device: &wgpu::Device,
    label: &str,
    raw: vk::Buffer,
    (width, height): (u32, u32),
    bytes: u64,
) -> anyhow::Result<wgpu::Buffer> {
    if raw == vk::Buffer::null() || width == 0 || height == 0 {
        bail!("the engine has no {label}");
    }
    let descriptor = wgpu::BufferDescriptor {
        label: Some(label),
        size: u64::from(width) * u64::from(height) * bytes,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    };

    // SAFETY: the engine made the buffer on this device, that large and with these usages, and frees it after the wgpu
    // one is dropped.
    Ok(unsafe { wrap_buffer(device, raw, &descriptor) })
}

/// # Safety
/// `raw` must come from `device`, be as large as `descriptor` says, with its usages, and outlive what is returned.
unsafe fn wrap_buffer(device: &wgpu::Device, raw: vk::Buffer, descriptor: &wgpu::BufferDescriptor<'_>) -> wgpu::Buffer {
    // SAFETY: the same contract. The owner of the buffer frees it, hence the empty callback.
    unsafe {
        let hal = wgpu_hal::vulkan::Buffer::from_raw_externally_owned(raw, Box::new(|| {}));
        device.create_buffer_from_hal::<Vulkan>(hal, descriptor)
    }
}

/// A barrier to submit before the commands that read what the engine wrote on its queue. The engine waited on a fence,
/// which made its writes available but not visible here, and wgpu knows nothing about them.
pub(crate) fn see_other_queue(device: &wgpu::Device) -> Option<wgpu::CommandBuffer> {
    // SAFETY: the guard is dropped before the device.
    let hal_device = unsafe { device.as_hal::<Vulkan>() }?;
    let barrier = vk::MemoryBarrier::default()
        .src_access_mask(vk::AccessFlags::MEMORY_WRITE)
        .dst_access_mask(vk::AccessFlags::MEMORY_READ | vk::AccessFlags::MEMORY_WRITE);

    // wgpu refuses to mix raw commands with its own in one encoder.
    let mut encoder = device.create_command_encoder(&Default::default());
    // SAFETY: the command buffer is recording, outside of any render pass, and is neither ended nor destroyed here.
    unsafe {
        encoder.as_hal_mut::<Vulkan, _, _>(|hal_encoder| {
            let Some(hal_encoder) = hal_encoder else { return };
            hal_device.raw_device().cmd_pipeline_barrier(
                hal_encoder.raw_handle(),
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::DependencyFlags::empty(),
                &[barrier],
                &[],
                &[],
            );
        });
    }
    Some(encoder.finish())
}

/// `None` when the device cannot share its memory with another API.
pub(crate) fn vulkan_device(device: &wgpu::Device) -> Option<VulkanDevice> {
    // SAFETY: only handles are copied out; whoever uses them keeps the device alive.
    let hal = unsafe { device.as_hal::<Vulkan>() }?;
    let can_share = hal.enabled_device_extensions().contains(&khr::external_memory_fd::NAME);
    can_share.then(|| VulkanDevice {
        instance: hal.shared_instance().raw_instance().clone(),
        physical_device: hal.raw_physical_device(),
        device: hal.raw_device().clone(),
    })
}

/// The picture as a wgpu buffer, to copy from and to. It must be dropped before its owner.
pub(crate) fn import_picture(device: &wgpu::Device, picture: &PictureBuffer) -> anyhow::Result<wgpu::Buffer> {
    if picture.buffer == vk::Buffer::null() || picture.bytes == 0 {
        bail!("the shared picture is empty");
    }
    let descriptor = wgpu::BufferDescriptor {
        label: Some("shared picture"),
        size: picture.bytes,
        usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    };

    // SAFETY: the buffer was made on this device, that large and for transfers both ways, and its owner frees it after
    // the wgpu one is dropped.
    Ok(unsafe { wrap_buffer(device, picture.buffer, &descriptor) })
}
