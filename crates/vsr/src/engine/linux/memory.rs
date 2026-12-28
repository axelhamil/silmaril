//! A picture both Vulkan and CUDA see, so that it never leaves the GPU.

use std::{
    os::fd::{FromRawFd, OwnedFd},
    ptr,
    sync::Arc,
};

use anyhow::Context as _;
use ash::{khr, vk};

use super::cuda::{Context, DevicePointer, ExternalMemory};
use crate::{PictureBuffer, VulkanDevice};

const HANDLE_TYPE: vk::ExternalMemoryHandleTypeFlags = vk::ExternalMemoryHandleTypeFlags::OPAQUE_FD;
/// Copies between a texture and a buffer need rows of a multiple of it.
const ROW_ALIGNMENT: u32 = 256;

pub struct SharedBuffer {
    size: (u32, u32),
    row_bytes: u32,
    pointer: DevicePointer,
    imported: ExternalMemory,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    vulkan: VulkanDevice,
    context: Arc<Context>,
}

// SAFETY: plain handles, used through exclusive references or read.
unsafe impl Send for SharedBuffer {}

impl SharedBuffer {
    /// # Safety
    /// The device of `vulkan` is live and outlives the buffer.
    pub unsafe fn new(vulkan: VulkanDevice, context: Arc<Context>, size: (u32, u32)) -> anyhow::Result<Self> {
        let row_bytes = (size.0 * 4).next_multiple_of(ROW_ALIGNMENT);
        let mut shared = Self {
            size,
            row_bytes,
            pointer: 0,
            imported: ptr::null_mut(),
            buffer: vk::Buffer::null(),
            memory: vk::DeviceMemory::null(),
            vulkan,
            context,
        };
        // SAFETY: the same contract. What fails halfway is released by the drop.
        unsafe { shared.allocate() }.context("no memory to share with CUDA")?;
        Ok(shared)
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    pub fn row_bytes(&self) -> u32 {
        self.row_bytes
    }

    pub fn pointer(&self) -> DevicePointer {
        self.pointer
    }

    pub fn picture(&self) -> PictureBuffer {
        PictureBuffer { buffer: self.buffer, bytes: self.bytes(), row_bytes: self.row_bytes }
    }

    fn bytes(&self) -> u64 {
        u64::from(self.row_bytes) * u64::from(self.size.1)
    }

    /// # Safety
    /// The device is live, and nothing is allocated yet.
    unsafe fn allocate(&mut self) -> anyhow::Result<()> {
        let VulkanDevice { instance, physical_device, device } = &self.vulkan;
        let mut external = vk::ExternalMemoryBufferCreateInfo::default().handle_types(HANDLE_TYPE);
        let info = vk::BufferCreateInfo::default()
            .size(self.bytes())
            .usage(vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST)
            .push_next(&mut external);

        // SAFETY: live handles, and structures that outlive each call.
        let (fd, allocated) = unsafe {
            self.buffer = device.create_buffer(&info, None)?;
            let needs = device.get_buffer_memory_requirements(self.buffer);
            let properties = instance.get_physical_device_memory_properties(*physical_device);
            let kind = gpu_memory(&properties, needs.memory_type_bits).context("no memory of the GPU fits")?;

            let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().buffer(self.buffer);
            let mut export = vk::ExportMemoryAllocateInfo::default().handle_types(HANDLE_TYPE);
            let info = vk::MemoryAllocateInfo::default()
                .allocation_size(needs.size)
                .memory_type_index(kind)
                .push_next(&mut dedicated)
                .push_next(&mut export);
            self.memory = device.allocate_memory(&info, None)?;
            device.bind_buffer_memory(self.buffer, self.memory, 0)?;

            let info = vk::MemoryGetFdInfoKHR::default().memory(self.memory).handle_type(HANDLE_TYPE);
            let fd = khr::external_memory_fd::Device::new(instance, device).get_memory_fd(&info)?;
            (OwnedFd::from_raw_fd(fd), needs.size)
        };

        let import = self.context.import(fd, allocated, self.bytes())?;
        (self.imported, self.pointer) = import.keep();
        Ok(())
    }
}

impl Drop for SharedBuffer {
    fn drop(&mut self) {
        let _ = self.context.make_current();
        // SAFETY: the effect that used them is gone, and so is the work of Vulkan, by the contract of the crate. Null
        // handles are ignored.
        unsafe {
            self.context.release(self.imported, self.pointer);
            self.vulkan.device.destroy_buffer(self.buffer, None);
            self.vulkan.device.free_memory(self.memory, None);
        }
    }
}

fn gpu_memory(properties: &vk::PhysicalDeviceMemoryProperties, accepted: u32) -> Option<u32> {
    let kinds = (0..).zip(properties.memory_types_as_slice());
    let mut fitting = kinds.filter(|(index, _)| accepted & (1 << index) != 0);

    fitting
        .find(|(_, kind)| kind.property_flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL))
        .map(|(index, _)| index)
}
