//! Images shared with the compositor as dmabufs, which it writes: allocated by our Vulkan device and exported, or lent by
//! the compositor and imported.

use std::os::fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd, IntoRawFd, OwnedFd};

use anyhow::{Context, bail, ensure};
use ash::{ext, khr, vk};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_protocols::wp::linux_dmabuf::zv1::client::{
    zwp_linux_buffer_params_v1::Flags, zwp_linux_dmabuf_v1::ZwpLinuxDmabufV1,
};
use wgpu_hal::api::Vulkan;

use super::wayland::Wayland;

type HalDevice = <Vulkan as wgpu_hal::Api>::Device;

const DMA_BUF: vk::ExternalMemoryHandleTypeFlags = vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT;
const EXTENSIONS: [&std::ffi::CStr; 3] =
    [khr::external_memory_fd::NAME, ext::external_memory_dma_buf::NAME, ext::image_drm_format_modifier::NAME];

pub struct DmabufImage {
    pub buffer: WlBuffer,
    pub texture: wgpu::Texture,
    pub modifier: u64,
    file: OwnedFd,
}

/// Who may touch the image next.
#[derive(Clone, Copy)]
pub enum Transfer {
    /// First use: nothing to keep.
    Initial,
    ToCompositor,
    FromCompositor,
}

/// Where the pixels are in the file.
pub struct Plane {
    pub modifier: u64,
    pub offset: u32,
    pub stride: u32,
}

/// Frees what was created so far when a later step fails.
struct Pending<'a> {
    device: &'a ash::Device,
    image: vk::Image,
    memory: vk::DeviceMemory,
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

/// Waits for the writes a compositor with implicit synchronisation may still have in flight. Free when it uses explicit
/// fences and only announces finished images.
pub fn wait_for_writes(file: BorrowedFd<'_>) -> anyhow::Result<()> {
    let mut fds = [PollFd::from_borrowed_fd(file, PollFlags::IN)];
    let timeout = Timespec { tv_sec: 1, tv_nsec: 0 };

    match poll(&mut fds, Some(&timeout)) {
        Ok(0) => bail!("the compositor never finished writing a captured image"),
        Ok(_) | Err(rustix::io::Errno::INTR) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// The usual description of a captured image.
pub fn descriptor(
    label: &'static str,
    format: wgpu::TextureFormat,
    size: wgpu::Extent3d,
    usage: wgpu::TextureUsages,
) -> wgpu::TextureDescriptor<'static> {
    wgpu::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    }
}

impl Drop for DmabufImage {
    fn drop(&mut self) {
        self.buffer.destroy();
    }
}

/// Command that hands the image over, with its contents, between the compositor and wgpu.
pub fn transfer(
    device: &wgpu::Device,
    texture: &wgpu::Texture,
    transfer: Transfer,
) -> anyhow::Result<wgpu::CommandBuffer> {
    // SAFETY: the raw handles are only used below, while `device` and `texture` are borrowed.
    let hal_device = unsafe { device.as_hal::<Vulkan>() }.context("the device does not run on Vulkan")?;
    // SAFETY: same as above.
    let image = unsafe { texture.as_hal::<Vulkan>().map(|texture| texture.raw_handle()) };
    let image = image.context("the capture texture is gone")?;

    let barrier = barrier(&hal_device, image, transfer);
    let raw = hal_device.raw_device();
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("dmabuf transfer") });

    // SAFETY: the encoder is recording, holds nothing but this barrier, and the image belongs to the same device.
    unsafe {
        encoder.as_hal_mut::<Vulkan, _, _>(|encoder| {
            let Some(encoder) = encoder else { return };
            raw.cmd_pipeline_barrier(
                encoder.raw_handle(),
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::PipelineStageFlags::ALL_COMMANDS,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &[barrier],
            );
        });
    }
    Ok(encoder.finish())
}

fn barrier(device: &HalDevice, image: vk::Image, transfer: Transfer) -> vk::ImageMemoryBarrier<'static> {
    let ours = device.queue_family_index();
    let theirs = if device.enabled_device_extensions().contains(&ext::queue_family_foreign::NAME) {
        vk::QUEUE_FAMILY_FOREIGN_EXT
    } else {
        vk::QUEUE_FAMILY_EXTERNAL
    };

    // `SHADER_READ_ONLY_OPTIMAL` is what wgpu expects of a texture in `TextureUses::RESOURCE`.
    let (old, new) = match transfer {
        Transfer::Initial => (vk::ImageLayout::UNDEFINED, vk::ImageLayout::GENERAL),
        Transfer::ToCompositor => (vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL, vk::ImageLayout::GENERAL),
        Transfer::FromCompositor => (vk::ImageLayout::GENERAL, vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
    };
    let (source, destination) = match transfer {
        Transfer::Initial | Transfer::ToCompositor => (ours, theirs),
        Transfer::FromCompositor => (theirs, ours),
    };

    vk::ImageMemoryBarrier::default()
        .image(image)
        .old_layout(old)
        .new_layout(new)
        .src_queue_family_index(source)
        .dst_queue_family_index(destination)
        .src_access_mask(vk::AccessFlags::MEMORY_WRITE)
        .dst_access_mask(vk::AccessFlags::MEMORY_READ)
        .subresource_range(whole_image())
}

fn whole_image() -> vk::ImageSubresourceRange {
    vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1)
}

fn allocate(
    device: &wgpu::Device,
    descriptor: &wgpu::TextureDescriptor<'_>,
    offered: &[u64],
) -> anyhow::Result<(wgpu::Texture, OwnedFd, Plane)> {
    let hal_device = hal_device(device)?;
    let format = vulkan_format(descriptor.format)?;
    let usable = usable_modifiers(&hal_device, format, vk::ExternalMemoryFeatureFlags::EXPORTABLE);
    let modifiers: Vec<u64> = usable.into_iter().filter(|modifier| offered.contains(modifier)).collect();
    ensure!(!modifiers.is_empty(), "the compositor and the graphics card share no image layout");

    let pending = create_image(&hal_device, format, descriptor.size, &modifiers)?;
    let layout = image_layout(&hal_device, pending.image)?;
    let file = export(&hal_device, pending.memory)?;

    let texture = wrap(device, &hal_device, pending.keep(), descriptor);
    Ok((texture, file, layout))
}

/// Texture on an image lent by the compositor. The file can be closed after that.
pub fn import(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    size: wgpu::Extent3d,
    file: BorrowedFd<'_>,
    plane: &Plane,
) -> anyhow::Result<wgpu::Texture> {
    let hal_device = hal_device(device)?;
    let pending = import_image(&hal_device, vulkan_format(format)?, size, file, plane)?;
    let usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC;

    Ok(wrap(device, &hal_device, pending.keep(), &descriptor("lent image", format, size, usage)))
}

/// Layouts in which an image of the compositor can be read.
pub fn importable_modifiers(device: &wgpu::Device, format: wgpu::TextureFormat) -> anyhow::Result<Vec<u64>> {
    let hal_device = hal_device(device)?;
    Ok(usable_modifiers(&hal_device, vulkan_format(format)?, vk::ExternalMemoryFeatureFlags::IMPORTABLE))
}

/// The consumer may have copied from the texture: wgpu brings it back to the layout [`transfer`] starts from.
pub fn settle(device: &wgpu::Device, texture: &wgpu::Texture) -> wgpu::CommandBuffer {
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("dmabuf settle") });
    let transition = wgpu::TextureTransition { texture, selector: None, state: wgpu::TextureUses::RESOURCE };
    encoder.transition_resources(std::iter::empty(), std::iter::once(transition));
    encoder.finish()
}

/// The Vulkan device under `device`, when it can share images.
fn hal_device(device: &wgpu::Device) -> anyhow::Result<impl std::ops::Deref<Target = HalDevice>> {
    // SAFETY: the raw device is only used to create objects released before it, see `wrap`.
    let hal_device = unsafe { device.as_hal::<Vulkan>() }.context("the device does not run on Vulkan")?;
    for extension in EXTENSIONS {
        ensure!(
            hal_device.enabled_device_extensions().contains(&extension),
            "the Vulkan driver does not offer {}",
            extension.to_string_lossy()
        );
    }
    Ok(hal_device)
}

/// Texture that owns `image` and its memory.
fn wrap(
    device: &wgpu::Device,
    hal_device: &HalDevice,
    (image, memory): (vk::Image, vk::DeviceMemory),
    descriptor: &wgpu::TextureDescriptor<'_>,
) -> wgpu::Texture {
    let owner = hal_device.raw_device().clone();
    let release = move || {
        // SAFETY: wgpu runs this once the texture is no longer used by the device, which it keeps alive until then.
        unsafe {
            owner.destroy_image(image, None);
            owner.free_memory(memory, None);
        }
    };
    let hal_descriptor = wgpu_hal::TextureDescriptor {
        label: descriptor.label,
        size: descriptor.size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: descriptor.format,
        usage: wgpu::TextureUses::RESOURCE | wgpu::TextureUses::COPY_SRC,
        memory_flags: wgpu_hal::MemoryFlags::empty(),
        texture_binding_view_dimension: None,
        view_formats: Vec::new(),
    };

    // SAFETY: the image was created on this device with the size, format and usages of `hal_descriptor`; `release` owns
    // the image and its memory. `Transfer::FromCompositor` puts the image in the state of `RESOURCE` before anything
    // reads it.
    unsafe {
        let external = wgpu_hal::vulkan::TextureMemory::External;
        let texture = hal_device.texture_from_raw(image, &hal_descriptor, Some(Box::new(release)), external);
        device.create_texture_from_hal::<Vulkan>(texture, descriptor, wgpu::TextureUses::RESOURCE, true)
    }
}

/// Tells whether the device runs on the card with this device number, by either of its two DRM nodes. True when the
/// driver does not say.
pub fn is_same_card(device: &wgpu::Device, card: u64) -> bool {
    // SAFETY: the raw handles are only used below, while `device` is borrowed.
    let Some(hal_device) = (unsafe { device.as_hal::<Vulkan>() }) else { return true };
    let mut nodes = vk::PhysicalDeviceDrmPropertiesEXT::default();
    let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut nodes);
    // SAFETY: valid physical device, and a well-formed chain that lives through the call.
    unsafe {
        let instance = hal_device.shared_instance().raw_instance();
        instance.get_physical_device_properties2(hal_device.raw_physical_device(), &mut properties);
    }

    let (major, minor) = (i64::from(rustix::fs::major(card)), i64::from(rustix::fs::minor(card)));
    let is_primary = nodes.has_primary != 0 && (nodes.primary_major, nodes.primary_minor) == (major, minor);
    let is_render = nodes.has_render != 0 && (nodes.render_major, nodes.render_minor) == (major, minor);
    let is_unknown = nodes.has_primary == 0 && nodes.has_render == 0;
    is_primary || is_render || is_unknown
}

fn vulkan_format(format: wgpu::TextureFormat) -> anyhow::Result<vk::Format> {
    Ok(match format {
        wgpu::TextureFormat::Bgra8Unorm => vk::Format::B8G8R8A8_UNORM,
        wgpu::TextureFormat::Rgba8Unorm => vk::Format::R8G8B8A8_UNORM,
        wgpu::TextureFormat::Rgb10a2Unorm => vk::Format::A2B10G10R10_UNORM_PACK32,
        other => bail!("no shared image in {other:?}"),
    })
}

/// Modifiers that the device can sample, and share in the direction of `feature`. Layouts with an auxiliary plane are left out: one
/// plane is one file descriptor, one offset and one stride.
fn usable_modifiers(device: &HalDevice, format: vk::Format, feature: vk::ExternalMemoryFeatureFlags) -> Vec<u64> {
    let instance = device.shared_instance().raw_instance();
    let physical = device.raw_physical_device();

    let mut count = vk::DrmFormatModifierPropertiesListEXT::default();
    let mut properties = vk::FormatProperties2::default().push_next(&mut count);
    // SAFETY: valid physical device, and a well-formed chain that lives through the call.
    unsafe { instance.get_physical_device_format_properties2(physical, format, &mut properties) };

    let mut supported = vec![vk::DrmFormatModifierPropertiesEXT::default(); count.drm_format_modifier_count as usize];
    let mut list = vk::DrmFormatModifierPropertiesListEXT::default().drm_format_modifier_properties(&mut supported);
    let mut properties = vk::FormatProperties2::default().push_next(&mut list);
    // SAFETY: same as above, with an array of the length the driver announced.
    unsafe { instance.get_physical_device_format_properties2(physical, format, &mut properties) };

    let needed = vk::FormatFeatureFlags::SAMPLED_IMAGE | vk::FormatFeatureFlags::TRANSFER_SRC;
    supported
        .iter()
        .filter(|entry| entry.drm_format_modifier_plane_count == 1)
        .filter(|entry| entry.drm_format_modifier_tiling_features.contains(needed))
        .map(|entry| entry.drm_format_modifier)
        .filter(|modifier| can_share(device, format, *modifier, feature))
        .collect()
}

fn can_share(device: &HalDevice, format: vk::Format, modifier: u64, feature: vk::ExternalMemoryFeatureFlags) -> bool {
    let mut modifier_info = vk::PhysicalDeviceImageDrmFormatModifierInfoEXT::default().drm_format_modifier(modifier);
    let mut external_info = vk::PhysicalDeviceExternalImageFormatInfo::default().handle_type(DMA_BUF);
    let info = vk::PhysicalDeviceImageFormatInfo2::default()
        .format(format)
        .ty(vk::ImageType::TYPE_2D)
        .tiling(vk::ImageTiling::DRM_FORMAT_MODIFIER_EXT)
        .usage(usage())
        .push_next(&mut modifier_info)
        .push_next(&mut external_info);

    let mut external = vk::ExternalImageFormatProperties::default();
    let mut properties = vk::ImageFormatProperties2::default().push_next(&mut external);
    // SAFETY: valid physical device, and well-formed chains that live through the call.
    let result = unsafe {
        device.shared_instance().raw_instance().get_physical_device_image_format_properties2(
            device.raw_physical_device(),
            &info,
            &mut properties,
        )
    };

    let features = external.external_memory_properties.external_memory_features;
    result.is_ok() && features.contains(feature)
}

fn usage() -> vk::ImageUsageFlags {
    vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_SRC
}

fn create_image<'a>(
    device: &'a HalDevice,
    format: vk::Format,
    size: wgpu::Extent3d,
    modifiers: &[u64],
) -> anyhow::Result<Pending<'a>> {
    let raw = device.raw_device();
    let mut external = vk::ExternalMemoryImageCreateInfo::default().handle_types(DMA_BUF);
    let mut candidates = vk::ImageDrmFormatModifierListCreateInfoEXT::default().drm_format_modifiers(modifiers);
    let info = image_info(format, size).push_next(&mut external).push_next(&mut candidates);

    // SAFETY: the extensions were checked, and every modifier was reported as supported for this format and usage.
    let image = unsafe { raw.create_image(&info, None)? };
    let mut pending = Pending { device: raw, image, memory: vk::DeviceMemory::null() };

    // SAFETY: `image` was just created on this device.
    let requirements = unsafe { raw.get_image_memory_requirements(image) };
    let mut export = vk::ExportMemoryAllocateInfo::default().handle_types(DMA_BUF);
    let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(image);
    let info = vk::MemoryAllocateInfo::default()
        .allocation_size(requirements.size)
        .memory_type_index(memory_type(device, requirements.memory_type_bits)?)
        .push_next(&mut export)
        .push_next(&mut dedicated);

    // SAFETY: size and memory type come from the requirements of the image it is dedicated to.
    pending.memory = unsafe { raw.allocate_memory(&info, None)? };
    // SAFETY: fresh image and fresh memory made for it.
    unsafe { raw.bind_image_memory(image, pending.memory, 0)? };
    Ok(pending)
}

fn import_image<'a>(
    device: &'a HalDevice,
    format: vk::Format,
    size: wgpu::Extent3d,
    file: BorrowedFd<'_>,
    plane: &Plane,
) -> anyhow::Result<Pending<'a>> {
    let raw = device.raw_device();
    let planes = [vk::SubresourceLayout {
        offset: u64::from(plane.offset),
        row_pitch: u64::from(plane.stride),
        ..vk::SubresourceLayout::default()
    }];
    let mut external = vk::ExternalMemoryImageCreateInfo::default().handle_types(DMA_BUF);
    let mut layout = vk::ImageDrmFormatModifierExplicitCreateInfoEXT::default()
        .drm_format_modifier(plane.modifier)
        .plane_layouts(&planes);
    let info = image_info(format, size).push_next(&mut external).push_next(&mut layout);

    // SAFETY: the extensions were checked, and the modifier is one that was reported as importable.
    let image = unsafe { raw.create_image(&info, None)? };
    let mut pending = Pending { device: raw, image, memory: vk::DeviceMemory::null() };

    let extension = khr::external_memory_fd::Device::new(device.shared_instance().raw_instance(), raw);
    let mut accepted = vk::MemoryFdPropertiesKHR::default();
    // SAFETY: the image was just created on this device, and the descriptor is an open dmabuf.
    let requirements = unsafe {
        extension.get_memory_fd_properties(DMA_BUF, file.as_raw_fd(), &mut accepted)?;
        raw.get_image_memory_requirements(image)
    };

    let kind = memory_type(device, requirements.memory_type_bits & accepted.memory_type_bits)?;
    let ours = file.try_clone_to_owned()?;
    let mut import = vk::ImportMemoryFdInfoKHR::default().handle_type(DMA_BUF).fd(ours.as_raw_fd());
    let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(image);
    let info = vk::MemoryAllocateInfo::default()
        .allocation_size(requirements.size)
        .memory_type_index(kind)
        .push_next(&mut import)
        .push_next(&mut dedicated);

    // SAFETY: size and memory type come from the image and from the file. Vulkan owns the descriptor once this succeeds.
    pending.memory = unsafe { raw.allocate_memory(&info, None)? };
    let _ = ours.into_raw_fd();
    // SAFETY: fresh image and memory imported for it.
    unsafe { raw.bind_image_memory(image, pending.memory, 0)? };
    Ok(pending)
}

fn image_info(format: vk::Format, size: wgpu::Extent3d) -> vk::ImageCreateInfo<'static> {
    vk::ImageCreateInfo::default()
        .image_type(vk::ImageType::TYPE_2D)
        .format(format)
        .extent(vk::Extent3D { width: size.width, height: size.height, depth: 1 })
        .mip_levels(1)
        .array_layers(1)
        .samples(vk::SampleCountFlags::TYPE_1)
        .tiling(vk::ImageTiling::DRM_FORMAT_MODIFIER_EXT)
        .usage(usage())
}

fn memory_type(device: &HalDevice, allowed: u32) -> anyhow::Result<u32> {
    let instance = device.shared_instance().raw_instance();
    // SAFETY: valid physical device of a live instance.
    let properties = unsafe { instance.get_physical_device_memory_properties(device.raw_physical_device()) };

    let types = properties.memory_types_as_slice().iter().zip(0_u32..);
    let mut allowed = types.filter(|(_, index)| allowed & (1 << index) != 0);
    let on_card = allowed.clone().find(|(ty, _)| ty.property_flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL));

    let (_, index) = on_card.or_else(|| allowed.next()).context("no memory for a shared image")?;
    Ok(index)
}

fn image_layout(device: &HalDevice, image: vk::Image) -> anyhow::Result<Plane> {
    let raw = device.raw_device();
    let extension = ext::image_drm_format_modifier::Device::new(device.shared_instance().raw_instance(), raw);
    let mut chosen = vk::ImageDrmFormatModifierPropertiesEXT::default();
    // SAFETY: the extension is enabled and the image uses a DRM modifier.
    unsafe { extension.get_image_drm_format_modifier_properties(image, &mut chosen)? };

    let plane = vk::ImageSubresource::default().aspect_mask(vk::ImageAspectFlags::MEMORY_PLANE_0_EXT);
    // SAFETY: an image with a DRM modifier always has a first memory plane.
    let layout = unsafe { raw.get_image_subresource_layout(image, plane) };

    Ok(Plane {
        modifier: chosen.drm_format_modifier,
        offset: u32::try_from(layout.offset)?,
        stride: u32::try_from(layout.row_pitch)?,
    })
}

fn export(device: &HalDevice, memory: vk::DeviceMemory) -> anyhow::Result<OwnedFd> {
    let extension = khr::external_memory_fd::Device::new(device.shared_instance().raw_instance(), device.raw_device());
    let info = vk::MemoryGetFdInfoKHR::default().memory(memory).handle_type(DMA_BUF);

    // SAFETY: the memory was allocated as exportable to a dmabuf; the returned descriptor is new and ours to close.
    let file = unsafe { OwnedFd::from_raw_fd(extension.get_memory_fd(&info)?) };
    Ok(file)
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

impl Pending<'_> {
    fn keep(self) -> (vk::Image, vk::DeviceMemory) {
        let kept = (self.image, self.memory);
        std::mem::forget(self);
        kept
    }
}

impl Drop for Pending<'_> {
    fn drop(&mut self) {
        // SAFETY: both were created on this device, are unused, and a null memory is allowed.
        unsafe {
            self.device.destroy_image(self.image, None);
            self.device.free_memory(self.memory, None);
        }
    }
}
