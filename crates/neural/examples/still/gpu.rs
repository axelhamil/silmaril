//! A bare Vulkan device set up for the engine, with copies in and out of its buffers.

use anyhow::{Context, anyhow};
use ash::vk;
use silmaril_neural::{DeviceFeatures, VulkanHandles, check_device, required_extensions};

pub struct Gpu {
    device: ash::Device,
    instance: ash::Instance,
    physical_device: vk::PhysicalDevice,
    pool: vk::CommandPool,
    _entry: ash::Entry,
}

struct Staging {
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
}

impl Gpu {
    /// Opens a device with `queues` queues. The copies use the first one.
    pub fn new(queues: u32) -> anyhow::Result<Self> {
        // SAFETY: the loader is a trusted system library.
        let entry = unsafe { ash::Entry::load() }?;
        let application = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        let info = vk::InstanceCreateInfo::default().application_info(&application);
        // SAFETY: everything `info` points to is live.
        let instance = unsafe { entry.create_instance(&info, None) }?;

        let physical_device = supported_device(&instance)?;
        let device = create_device(&instance, physical_device, queues)?;
        let info =
            vk::CommandPoolCreateInfo::default().flags(vk::CommandPoolCreateFlags::TRANSIENT).queue_family_index(0);
        // SAFETY: the device has a queue of family 0.
        let pool = unsafe { device.create_command_pool(&info, None) }?;

        Ok(Self { device, instance, physical_device, pool, _entry: entry })
    }

    pub fn handles(&self, queue_index: u32) -> VulkanHandles {
        VulkanHandles {
            instance: self.instance.handle(),
            physical_device: self.physical_device,
            device: self.device.handle(),
            queue_family: 0,
            queue_index,
        }
    }

    pub fn upload(&self, target: vk::Buffer, values: &[f32]) -> anyhow::Result<()> {
        let staging = self.staging(size_of_val(values))?;
        // SAFETY: the staging buffer is mapped alone, and is as large as `values`.
        unsafe {
            let mapped = self.map(&staging)?;
            mapped.copy_from_nonoverlapping(values.as_ptr(), values.len());
            self.device.unmap_memory(staging.memory);
        }

        let copied = self.copy(staging.buffer, target, size_of_val(values));
        self.free(staging);
        copied
    }

    pub fn download(&self, source: vk::Buffer, count: usize) -> anyhow::Result<Vec<f32>> {
        let size = count * size_of::<f32>();
        let staging = self.staging(size)?;
        self.copy(source, staging.buffer, size)?;

        let mut values = vec![0.0; count];
        // SAFETY: the copy is complete, and the staging buffer is as large as `values`.
        unsafe {
            let mapped = self.map(&staging)?;
            mapped.copy_to_nonoverlapping(values.as_mut_ptr(), count);
            self.device.unmap_memory(staging.memory);
        }

        self.free(staging);
        Ok(values)
    }

    fn staging(&self, size: usize) -> anyhow::Result<Staging> {
        let usage = vk::BufferUsageFlags::TRANSFER_SRC | vk::BufferUsageFlags::TRANSFER_DST;
        let info = vk::BufferCreateInfo::default().size(size as u64).usage(usage);

        // SAFETY: the memory is allocated for this buffer, from a type it accepts.
        unsafe {
            let buffer = self.device.create_buffer(&info, None)?;
            let requirements = self.device.get_buffer_memory_requirements(buffer);
            let info = vk::MemoryAllocateInfo::default()
                .allocation_size(requirements.size)
                .memory_type_index(self.host_memory(requirements.memory_type_bits)?);
            let memory = self.device.allocate_memory(&info, None)?;
            self.device.bind_buffer_memory(buffer, memory, 0)?;
            Ok(Staging { buffer, memory })
        }
    }

    fn host_memory(&self, accepted: u32) -> anyhow::Result<u32> {
        let wanted = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
        // SAFETY: the physical device belongs to the instance.
        let memory = unsafe { self.instance.get_physical_device_memory_properties(self.physical_device) };

        (0..memory.memory_type_count)
            .find(|&index| {
                accepted & (1 << index) != 0 && memory.memory_types[index as usize].property_flags.contains(wanted)
            })
            .context("no host visible memory")
    }

    /// # Safety
    /// The buffer must not be mapped already.
    unsafe fn map(&self, staging: &Staging) -> anyhow::Result<*mut f32> {
        // SAFETY: the memory is host visible, and unmapped says the caller.
        let mapped = unsafe { self.device.map_memory(staging.memory, 0, vk::WHOLE_SIZE, vk::MemoryMapFlags::empty()) }?;
        Ok(mapped.cast())
    }

    fn copy(&self, source: vk::Buffer, target: vk::Buffer, size: usize) -> anyhow::Result<()> {
        let allocation = vk::CommandBufferAllocateInfo::default().command_pool(self.pool).command_buffer_count(1);
        let begin = vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        let region = [vk::BufferCopy::default().size(size as u64)];

        // SAFETY: both buffers hold `size` bytes, and the queue is idle before and after.
        unsafe {
            let commands = self.device.allocate_command_buffers(&allocation)?;
            self.device.begin_command_buffer(commands[0], &begin)?;
            self.device.cmd_copy_buffer(commands[0], source, target, &region);
            self.device.end_command_buffer(commands[0])?;

            let queue = self.device.get_device_queue(0, 0);
            let submission = [vk::SubmitInfo::default().command_buffers(&commands)];
            self.device.queue_submit(queue, &submission, vk::Fence::null())?;
            self.device.queue_wait_idle(queue)?;
            self.device.free_command_buffers(self.pool, &commands);
        }
        Ok(())
    }

    fn free(&self, staging: Staging) {
        // SAFETY: the copies that used it are complete.
        unsafe {
            self.device.destroy_buffer(staging.buffer, None);
            self.device.free_memory(staging.memory, None);
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        // SAFETY: nothing created from them is left, and the queue is idle.
        unsafe {
            self.device.destroy_command_pool(self.pool, None);
            self.device.destroy_device(None);
            self.instance.destroy_instance(None);
        }
    }
}

fn supported_device(instance: &ash::Instance) -> anyhow::Result<vk::PhysicalDevice> {
    let mut reason = anyhow!("no Vulkan device");
    // SAFETY: the instance is live.
    for device in unsafe { instance.enumerate_physical_devices() }? {
        // SAFETY: the device was just listed by this instance.
        match unsafe { check_device(instance, device) } {
            Ok(()) => return Ok(device),
            Err(unsupported) => reason = unsupported.into(),
        }
    }

    Err(reason)
}

fn create_device(
    instance: &ash::Instance,
    physical_device: vk::PhysicalDevice,
    queues: u32,
) -> anyhow::Result<ash::Device> {
    let priorities = vec![1.0; queues as usize];
    let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(0).queue_priorities(&priorities)];
    let extensions: Vec<_> = required_extensions().iter().map(|name| name.as_ptr()).collect();
    let info = vk::DeviceCreateInfo::default().queue_create_infos(&queues).enabled_extension_names(&extensions);

    let mut features = DeviceFeatures::default();
    // SAFETY: nothing is chained yet, and `features` outlives the call that creates the device.
    unsafe {
        let info = features.enable(info);
        Ok(instance.create_device(physical_device, &info, None)?)
    }
}
