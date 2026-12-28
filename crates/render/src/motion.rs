//! Where each part of the picture was in the previous one, from the optical flow hardware of the GPU.

use anyhow::Context;
use silmaril_neural::OpticalFlow;

use crate::gpu::{Gpu, interop};
use crate::layout::Size;
use crate::passes::{ComputePass, Passes, bind_buffers, buffers_layout, shader};
use crate::recorder::Recorder;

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
            show: passes.create_compute(device, "show_flow", shader!("motion"), &input_layout),
            input_layout,
            vectors_layout: buffers_layout(device, wgpu::ShaderStages::FRAGMENT, &[true]),
        }
    }
}

/// The motion of pictures of one size. The buffers belong to the flow, so they are declared, and dropped, before it.
pub(crate) struct Motion {
    input: wgpu::BindGroup,
    /// Vectors from now to the previous picture, once [`Self::wait`] returned. See [`OpticalFlow::output`].
    pub vectors: wgpu::BindGroup,
    _buffers: (wgpu::Buffer, wgpu::Buffer),
    flow: OpticalFlow,
    device: wgpu::Device,
}

impl Motion {
    pub fn new(gpu: &Gpu, passes: &MotionPasses, size: Size) -> anyhow::Result<Self> {
        let device = &gpu.device;
        let flow = interop::open_flow(device, size)?;
        let (input, output) = interop::import_flow_buffers(device, &flow, size)?;
        Ok(Self {
            input: bind_buffers(device, &passes.input_layout, &[&input]),
            vectors: bind_buffers(device, &passes.vectors_layout, &[&output]),
            _buffers: (input, output),
            flow,
            device: device.clone(),
        })
    }

    /// Records what gives a picture to the hardware. It must be over before [`Self::start`].
    pub fn show(&self, recorder: &mut Recorder<'_>, passes: &MotionPasses, pictures: &wgpu::BindGroup, size: Size) {
        recorder.compute(&passes.show, &[pictures, &self.input], size);
    }

    /// Starts the search, which runs beside the network and slows nothing down.
    pub fn start(&mut self) -> anyhow::Result<()> {
        // SAFETY: the caller waited for the pass of `show`.
        unsafe { self.flow.start() }.context("the optical flow did not start")
    }

    pub fn wait(&mut self, recorder: &mut Recorder<'_>) -> anyhow::Result<()> {
        self.flow.wait()?;
        recorder.see_other_queue();
        Ok(())
    }
}

impl Drop for Motion {
    fn drop(&mut self) {
        // The last frames may still read the buffers the flow is about to free.
        if let Err(error) = self.device.poll(wgpu::PollType::wait_indefinitely()) {
            log::error!("the GPU did not finish before the optical flow was dropped: {error}");
        }
    }
}
