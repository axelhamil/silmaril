//! Where each part of the picture was in the previous one, from the optical flow hardware of the GPU.

use anyhow::Context;
use silmaril_neural::OpticalFlow;
use silmaril_settings::MotionSearch;

use super::engine::wait_for_last_frames;
use super::gpu::Gpu;
use super::passes::{ComputePass, Passes, bind_buffers, buffers_layout, shader};
use super::recorder::Recorder;
use crate::domain::layout::Size;
use crate::infrastructure::interop;

/// What every size shares.
pub(crate) struct MotionPasses {
    show: ComputePass,
    input_layout: wgpu::BindGroupLayout,
    /// Of [`Motion::vectors`].
    pub vectors_layout: wgpu::BindGroupLayout,
}

impl MotionPasses {
    pub fn new(device: &wgpu::Device, passes: &Passes) -> Self {
        let input_layout = buffers_layout(device, wgpu::ShaderStages::COMPUTE, &[false]);
        Self {
            show: passes.create_compute(device, "show_flow", shader!("motion"), &[&input_layout]),
            input_layout,
            vectors_layout: buffers_layout(device, wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE, &[true]),
        }
    }
}

/// The motion of pictures of one size. The buffers belong to the flow, so they are declared, and dropped, before it.
pub(crate) struct Motion {
    search: Option<Search>,
    /// Vectors from now to the previous picture, once [`Self::wait`] returned. See [`OpticalFlow::output`].
    pub vectors: wgpu::BindGroup,
    device: wgpu::Device,
}

struct Search {
    input: wgpu::BindGroup,
    _buffers: (wgpu::Buffer, wgpu::Buffer),
    flow: OpticalFlow,
}

impl Motion {
    pub fn new(gpu: &Gpu, passes: &MotionPasses, size: Size, search: MotionSearch) -> anyhow::Result<Self> {
        let device = &gpu.device;
        if search == MotionSearch::Off {
            let vectors = bind_buffers(device, &passes.vectors_layout, &[&no_motion(device, size)]);
            return Ok(Self { search: None, vectors, device: device.clone() });
        }

        let flow = interop::open_flow(device, size, search)?;
        let (input, output) = interop::import_flow_buffers(device, &flow, size)?;
        let vectors = bind_buffers(device, &passes.vectors_layout, &[&output]);
        let input_group = bind_buffers(device, &passes.input_layout, &[&input]);
        let search = Search { input: input_group, _buffers: (input, output), flow };
        Ok(Self { search: Some(search), vectors, device: device.clone() })
    }

    /// Records what gives a picture to the hardware, for [`Self::start`].
    pub fn show(&self, recorder: &mut Recorder<'_>, passes: &MotionPasses, pictures: &wgpu::BindGroup, size: Size) {
        if let Some(search) = &self.search {
            recorder.compute(&passes.show, &[pictures, &search.input], size);
        }
    }

    /// Starts the search, which runs beside the network and slows nothing down.
    ///
    /// # Safety
    /// The GPU must be done with the commands of [`Self::show`].
    pub unsafe fn start(&mut self) -> anyhow::Result<()> {
        let Some(search) = &mut self.search else { return Ok(()) };
        // SAFETY: `show` is what fills the input, and the caller vouches that it is over.
        unsafe { search.flow.start() }.context("the optical flow did not start")
    }

    pub fn wait(&mut self, recorder: &mut Recorder<'_>) -> anyhow::Result<()> {
        let Some(search) = &mut self.search else { return Ok(()) };
        search.flow.wait()?;
        recorder.see_other_queue();
        Ok(())
    }
}

/// Vectors that all say that nothing moves. wgpu fills a new buffer with zeros.
fn no_motion(device: &wgpu::Device, (width, height): Size) -> wgpu::Buffer {
    let squares = u64::from(width.div_ceil(OpticalFlow::GRID)) * u64::from(height.div_ceil(OpticalFlow::GRID));
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("no motion"),
        size: squares * 4,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    })
}

impl Drop for Motion {
    fn drop(&mut self) {
        wait_for_last_frames(&self.device, "the optical flow");
    }
}
