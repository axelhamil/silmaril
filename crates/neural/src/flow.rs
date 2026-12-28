//! Motion between two pictures, found by the optical flow hardware of the GPU through `VK_NV_optical_flow`.

use std::{ffi::CStr, slice};

use anyhow::{Context, bail, ensure};
use ash::{nv, vk};

/// What the hardware reads. Every device with the extension takes it.
const PICTURE_FORMAT: vk::Format = vk::Format::B8G8R8A8_UNORM;
/// Two signed fixed point numbers with 5 bits after the point.
const VECTOR_FORMAT: vk::Format = vk::Format::R16G16_S10_5_NV;
/// Of both formats.
const BYTES: u64 = 4;
const TIMEOUT_NS: u64 = 1_000_000_000;

const COLOR: vk::ImageSubresourceRange = vk::ImageSubresourceRange {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    base_mip_level: 0,
    level_count: 1,
    base_array_layer: 0,
    layer_count: 1,
};

/// The Vulkan device to work on, opened with [`OpticalFlow::EXTENSION`], its feature, and a queue of its family.
#[derive(Clone)]
pub struct FlowHandles {
    pub instance: ash::Instance,
    pub physical_device: vk::PhysicalDevice,
    pub device: ash::Device,
    /// What [`OpticalFlow::queue_family`] gave. The flow works on its queue 0.
    pub queue_family: u32,
    /// The family of whoever fills the input and reads the output.
    pub caller_family: u32,
}

/// The motion of a stream of pictures of one size.
pub struct OpticalFlow {
    handles: FlowHandles,
    api: nv::optical_flow::Device,
    size: (u32, u32),
    session: vk::OpticalFlowSessionNV,
    input: Buffer,
    output: Buffer,
    pictures: [Image; 2],
    vectors: Image,
    queue: vk::Queue,
    pool: vk::CommandPool,
    commands: vk::CommandBuffer,
    fence: vk::Fence,
    /// Which picture is the previous one.
    past: usize,
    is_running: bool,
}

#[derive(Default)]
struct Buffer {
    raw: vk::Buffer,
    memory: vk::DeviceMemory,
}

#[derive(Default)]
struct Image {
    raw: vk::Image,
    view: vk::ImageView,
    memory: vk::DeviceMemory,
}

impl OpticalFlow {
    pub const EXTENSION: &'static CStr = nv::optical_flow::NAME;

    /// Side of the square of pixels that share a vector. On video, 1 costs 6 times more and finds nothing better.
    pub const GRID: u32 = 4;

    /// The family that drives the optical flow hardware, or `None` when the device cannot do what is needed here.
    ///
    /// # Safety
    /// `physical_device` must belong to `instance`, created for Vulkan 1.1 or later.
    pub unsafe fn queue_family(instance: &ash::Instance, physical_device: vk::PhysicalDevice) -> Option<u32> {
        // SAFETY: guaranteed by the caller.
        let extensions = unsafe { instance.enumerate_device_extension_properties(physical_device) }.ok()?;
        let has_extension = extensions.iter().any(|found| found.extension_name_as_c_str() == Ok(Self::EXTENSION));
        if !crate::SUPPORTED || !has_extension {
            return None;
        }

        let mut flow = vk::PhysicalDeviceOpticalFlowPropertiesNV::default();
        let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut flow);
        // SAFETY: guaranteed by the caller.
        let families = unsafe {
            instance.get_physical_device_properties2(physical_device, &mut properties);
            instance.get_physical_device_queue_family_properties(physical_device)
        };
        if !flow.supported_output_grid_sizes.contains(vk::OpticalFlowGridSizeFlagsNV::TYPE_4X4) {
            return None;
        }

        let index = families.iter().position(|family| family.queue_flags.contains(vk::QueueFlags::OPTICAL_FLOW_NV))?;
        u32::try_from(index).ok()
    }

    /// # Safety
    /// `handles` must be live and outlive the flow. No other thread may use its queue during any call, the drop
    /// included. Before the drop, the caller's own work on [`Self::input`] and [`Self::output`] must be over.
    pub unsafe fn new(
        handles: FlowHandles,
        (width, height): (u32, u32),
        level: vk::OpticalFlowPerformanceLevelNV,
    ) -> anyhow::Result<Self> {
        // SAFETY: guaranteed by the caller.
        let queue = unsafe { handles.device.get_device_queue(handles.queue_family, 0) };
        let mut flow = Self {
            api: nv::optical_flow::Device::new(&handles.instance, &handles.device),
            handles,
            size: (width, height),
            session: vk::OpticalFlowSessionNV::null(),
            input: Buffer::default(),
            output: Buffer::default(),
            pictures: Default::default(),
            vectors: Image::default(),
            queue,
            pool: vk::CommandPool::null(),
            commands: vk::CommandBuffer::null(),
            fence: vk::Fence::null(),
            past: 0,
            is_running: false,
        };

        // A failure half way drops `flow`, which frees what was made.
        // SAFETY: guaranteed by the caller.
        unsafe { flow.prepare(level) }.context("the optical flow hardware did not start")?;
        Ok(flow)
    }

    /// Storage buffer to fill before [`Self::start`]: one BGRA8 pixel per `u32`, row major.
    pub fn input(&self) -> vk::Buffer {
        self.input.raw
    }

    /// Storage buffer to read after [`Self::wait`]: for each square of [`Self::GRID`] pixels, those cut by the edges
    /// included, where it was in the previous picture, relative to where it is. Two `i16`, x then y, in 1/32 of a
    /// pixel, row major.
    pub fn output(&self) -> vk::Buffer {
        self.output.raw
    }

    /// Compares the input with that of the previous call. The first result means nothing. Returns at once: the hardware
    /// is apart from the rest of the GPU, which can do something else until [`Self::wait`].
    ///
    /// # Safety
    /// The work that fills the input must be over.
    pub unsafe fn start(&mut self) -> anyhow::Result<()> {
        // Its result was not wanted after all.
        if self.is_running {
            self.wait()?;
        }
        self.past = 1 - self.past;

        // SAFETY: nothing of ours runs, and the caller vouches for the input.
        unsafe {
            self.bind(vk::OpticalFlowSessionBindingPointNV::INPUT, &self.pictures[1 - self.past])?;
            self.bind(vk::OpticalFlowSessionBindingPointNV::REFERENCE, &self.pictures[self.past])?;
            self.record(|flow| flow.record_flow())?;
            self.submit()
        }
    }

    /// Waits for the flow started last. Its writes are then available, but another queue needs a barrier to see them.
    pub fn wait(&mut self) -> anyhow::Result<()> {
        ensure!(self.is_running, "no flow was started");
        let device = &self.handles.device;

        // SAFETY: the fence belongs to the submission under way, just waited for.
        unsafe {
            device.wait_for_fences(&[self.fence], true, TIMEOUT_NS).context("the optical flow never ended")?;
            self.is_running = false;
            device.reset_fences(&[self.fence])?;
        }
        Ok(())
    }

    /// # Safety
    /// As [`Self::new`].
    unsafe fn prepare(&mut self, level: vk::OpticalFlowPerformanceLevelNV) -> anyhow::Result<()> {
        let (width, height) = self.size;
        let (sources, target) = (vk::OpticalFlowUsageFlagsNV::INPUT, vk::OpticalFlowUsageFlagsNV::OUTPUT);

        // SAFETY: guaranteed by the caller.
        unsafe {
            self.input = self.create_buffer(vk::BufferUsageFlags::TRANSFER_SRC)?;
            self.output = self.create_buffer(vk::BufferUsageFlags::TRANSFER_DST)?;
            for index in 0..self.pictures.len() {
                self.pictures[index] =
                    self.create_image(PICTURE_FORMAT, self.extent(), sources, vk::ImageUsageFlags::TRANSFER_DST)?;
            }
            self.vectors =
                self.create_image(VECTOR_FORMAT, self.vectors_extent(), target, vk::ImageUsageFlags::TRANSFER_SRC)?;

            let session = vk::OpticalFlowSessionCreateInfoNV::default()
                .width(width)
                .height(height)
                .image_format(PICTURE_FORMAT)
                .flow_vector_format(VECTOR_FORMAT)
                .output_grid_size(vk::OpticalFlowGridSizeFlagsNV::TYPE_4X4)
                .performance_level(level);
            self.session = self.create_session(&session)?;
            self.bind(vk::OpticalFlowSessionBindingPointNV::FLOW_VECTOR, &self.vectors)?;

            self.create_commands()?;
            self.record(|flow| flow.record_layouts())?;
            self.submit()?;
        }
        self.wait()?;
        Ok(())
    }

    /// # Safety
    /// As [`Self::new`].
    unsafe fn create_session(
        &self,
        info: &vk::OpticalFlowSessionCreateInfoNV<'_>,
    ) -> Result<vk::OpticalFlowSessionNV, vk::Result> {
        let mut session = vk::OpticalFlowSessionNV::null();
        // SAFETY: guaranteed by the caller, and both pointers are live.
        unsafe {
            (self.api.fp().create_optical_flow_session_nv)(
                self.handles.device.handle(),
                info,
                std::ptr::null(),
                &mut session,
            )
        }
        .result_with_success(session)
    }

    /// # Safety
    /// As [`Self::new`], and the session must be idle.
    unsafe fn bind(&self, point: vk::OpticalFlowSessionBindingPointNV, image: &Image) -> Result<(), vk::Result> {
        // SAFETY: guaranteed by the caller.
        unsafe {
            (self.api.fp().bind_optical_flow_session_image_nv)(
                self.handles.device.handle(),
                self.session,
                point,
                image.view,
                vk::ImageLayout::GENERAL,
            )
        }
        .result()
    }

    /// # Safety
    /// As [`Self::new`].
    unsafe fn create_commands(&mut self) -> Result<(), vk::Result> {
        let device = &self.handles.device;
        let pool = vk::CommandPoolCreateInfo::default()
            .queue_family_index(self.handles.queue_family)
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER);

        // SAFETY: guaranteed by the caller.
        unsafe {
            self.pool = device.create_command_pool(&pool, None)?;
            let buffers = vk::CommandBufferAllocateInfo::default().command_pool(self.pool).command_buffer_count(1);
            self.commands = device.allocate_command_buffers(&buffers)?[0];
            self.fence = device.create_fence(&vk::FenceCreateInfo::default(), None)?;
        }
        Ok(())
    }

    /// # Safety
    /// As [`Self::new`], and nothing of ours may be running.
    unsafe fn record(&self, body: impl FnOnce(&Self)) -> Result<(), vk::Result> {
        let (device, commands) = (&self.handles.device, self.commands);
        let once = vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);

        // SAFETY: guaranteed by the caller.
        unsafe {
            device.begin_command_buffer(commands, &once)?;
            body(self);
            device.end_command_buffer(commands)
        }
    }

    /// The previous picture is empty at first, so that a first result, meaningless as it is, reads known pixels.
    fn record_layouts(&self) {
        let (device, commands) = (&self.handles.device, self.commands);
        let images = [&self.pictures[0], &self.pictures[1], &self.vectors];
        let barriers = images.map(|image| {
            vk::ImageMemoryBarrier2::default()
                .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                .dst_access_mask(vk::AccessFlags2::MEMORY_WRITE)
                .old_layout(vk::ImageLayout::UNDEFINED)
                .new_layout(vk::ImageLayout::GENERAL)
                .image(image.raw)
                .subresource_range(COLOR)
        });

        // SAFETY: the command buffer is recording, and the buffers and images were made for these copies.
        unsafe {
            device.cmd_pipeline_barrier2(commands, &vk::DependencyInfo::default().image_memory_barriers(&barriers));
            device.cmd_fill_buffer(commands, self.input.raw, 0, vk::WHOLE_SIZE, 0);
            self.barrier();
            for picture in &self.pictures {
                self.copy_input(picture);
            }
        }
    }

    fn record_flow(&self) {
        let device = &self.handles.device;
        // The hints the hardware keeps from one search to the next outlive a cut, and make the same video come out
        // different each time. On faces they find nothing better.
        let alone = vk::OpticalFlowExecuteFlagsNV::DISABLE_TEMPORAL_HINTS;
        let whole = vk::OpticalFlowExecuteInfoNV::default().flags(alone);

        // SAFETY: the command buffer is recording, and the session has all its images, in the general layout.
        unsafe {
            self.barrier();
            self.copy_input(&self.pictures[1 - self.past]);
            self.barrier();
            (self.api.fp().cmd_optical_flow_execute_nv)(self.commands, self.session, &whole);
            self.barrier();
            device.cmd_copy_image_to_buffer(
                self.commands,
                self.vectors.raw,
                vk::ImageLayout::GENERAL,
                self.output.raw,
                &[self.whole().image_extent(self.vectors_extent())],
            );
            self.barrier();
        }
    }

    /// # Safety
    /// The command buffer must be recording.
    unsafe fn copy_input(&self, picture: &Image) {
        // SAFETY: guaranteed by the caller, and the buffer holds exactly one picture.
        unsafe {
            self.handles.device.cmd_copy_buffer_to_image(
                self.commands,
                self.input.raw,
                picture.raw,
                vk::ImageLayout::GENERAL,
                &[self.whole()],
            );
        }
    }

    /// # Safety
    /// The command buffer must be recording.
    unsafe fn barrier(&self) {
        let all = [vk::MemoryBarrier2::default()
            .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .src_access_mask(vk::AccessFlags2::MEMORY_WRITE)
            .dst_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
            .dst_access_mask(vk::AccessFlags2::MEMORY_READ | vk::AccessFlags2::MEMORY_WRITE)];
        // SAFETY: guaranteed by the caller.
        unsafe {
            self.handles
                .device
                .cmd_pipeline_barrier2(self.commands, &vk::DependencyInfo::default().memory_barriers(&all));
        }
    }

    fn whole(&self) -> vk::BufferImageCopy {
        let layers = vk::ImageSubresourceLayers::default().aspect_mask(vk::ImageAspectFlags::COLOR).layer_count(1);
        vk::BufferImageCopy::default().image_subresource(layers).image_extent(self.extent())
    }

    fn extent(&self) -> vk::Extent3D {
        vk::Extent3D { width: self.size.0, height: self.size.1, depth: 1 }
    }

    fn vectors_extent(&self) -> vk::Extent3D {
        vk::Extent3D { width: self.size.0.div_ceil(Self::GRID), height: self.size.1.div_ceil(Self::GRID), depth: 1 }
    }

    /// # Safety
    /// As [`Self::new`], with recorded commands.
    unsafe fn submit(&mut self) -> anyhow::Result<()> {
        let commands = [self.commands];
        let submission = vk::SubmitInfo::default().command_buffers(&commands);
        // SAFETY: the queue is ours, and the fence is not in use.
        unsafe { self.handles.device.queue_submit(self.queue, slice::from_ref(&submission), self.fence) }?;
        self.is_running = true;
        Ok(())
    }

    /// Shared by our family and the caller's, so that no ownership has to be handed over.
    ///
    /// # Safety
    /// As [`Self::new`].
    unsafe fn create_buffer(&self, usage: vk::BufferUsageFlags) -> anyhow::Result<Buffer> {
        let device = &self.handles.device;
        let families = [self.handles.caller_family, self.handles.queue_family];
        let info = vk::BufferCreateInfo::default()
            .size(u64::from(self.size.0) * u64::from(self.size.1) * BYTES)
            .usage(usage | vk::BufferUsageFlags::STORAGE_BUFFER | vk::BufferUsageFlags::TRANSFER_DST)
            .sharing_mode(vk::SharingMode::CONCURRENT)
            .queue_family_indices(&families);

        // SAFETY: guaranteed by the caller. What was made is freed when the rest fails.
        unsafe {
            let raw = device.create_buffer(&info, None)?;
            let bound = self.allocate(device.get_buffer_memory_requirements(raw)).and_then(|memory| {
                let bound = device.bind_buffer_memory(raw, memory, 0);
                bound.inspect_err(|_| device.free_memory(memory, None))?;
                Ok(Buffer { raw, memory })
            });
            bound.inspect_err(|_| device.destroy_buffer(raw, None))
        }
    }

    /// # Safety
    /// As [`Self::new`].
    unsafe fn create_image(
        &self,
        format: vk::Format,
        extent: vk::Extent3D,
        role: vk::OpticalFlowUsageFlagsNV,
        usage: vk::ImageUsageFlags,
    ) -> anyhow::Result<Image> {
        let device = &self.handles.device;
        let mut role = vk::OpticalFlowImageFormatInfoNV::default().usage(role);
        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(extent)
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            // An image that can only be copied may not have a view.
            .usage(usage | vk::ImageUsageFlags::SAMPLED)
            .push_next(&mut role);

        // SAFETY: guaranteed by the caller. What was made is freed when the rest fails.
        unsafe {
            let raw = device.create_image(&info, None)?;
            let memory = self
                .allocate(device.get_image_memory_requirements(raw))
                .inspect_err(|_| device.destroy_image(raw, None))?;
            let view = vk::ImageViewCreateInfo::default()
                .image(raw)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(format)
                .subresource_range(COLOR);
            let view = device.bind_image_memory(raw, memory, 0).and_then(|()| device.create_image_view(&view, None));
            let view = view.inspect_err(|_| {
                device.destroy_image(raw, None);
                device.free_memory(memory, None);
            })?;
            Ok(Image { raw, view, memory })
        }
    }

    /// # Safety
    /// As [`Self::new`].
    unsafe fn allocate(&self, needs: vk::MemoryRequirements) -> anyhow::Result<vk::DeviceMemory> {
        let FlowHandles { instance, physical_device, device, .. } = &self.handles;
        // SAFETY: guaranteed by the caller.
        let memory = unsafe { instance.get_physical_device_memory_properties(*physical_device) };
        let suitable = memory.memory_types_as_slice().iter().enumerate().find(|(index, kind)| {
            needs.memory_type_bits & (1 << index) != 0
                && kind.property_flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
        });
        let Some((index, _)) = suitable else { bail!("no video memory for the optical flow") };

        let info =
            vk::MemoryAllocateInfo::default().allocation_size(needs.size).memory_type_index(u32::try_from(index)?);
        // SAFETY: guaranteed by the caller.
        Ok(unsafe { device.allocate_memory(&info, None) }?)
    }
}

impl Drop for OpticalFlow {
    fn drop(&mut self) {
        let device = &self.handles.device;
        // SAFETY: everything is ours and idle once the queue is, and Vulkan ignores what was never made.
        unsafe {
            if let Err(error) = device.queue_wait_idle(self.queue) {
                log::error!("the optical flow did not stop: {error}");
            }
            (self.api.fp().destroy_optical_flow_session_nv)(device.handle(), self.session, std::ptr::null());
            for image in [&self.pictures[0], &self.pictures[1], &self.vectors] {
                device.destroy_image_view(image.view, None);
                device.destroy_image(image.raw, None);
                device.free_memory(image.memory, None);
            }
            for buffer in [&self.input, &self.output] {
                device.destroy_buffer(buffer.raw, None);
                device.free_memory(buffer.memory, None);
            }
            device.destroy_fence(self.fence, None);
            device.destroy_command_pool(self.pool, None);
        }
    }
}
