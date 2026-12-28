//! Tells a new shot from the rest of the one before, whose past is worth nothing to it.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::ensure;

use super::passes::{ComputePass, Passes, bind_buffers, buffers_layout, shader};
use super::recorder::Recorder;
use crate::domain::layout::Size;

/// The points where the two pictures are compared, about as many as in PySceneDetect, which works 256 pixels wide.
const POINTS: Size = (256, 144);
/// The default threshold of PySceneDetect, on the mean of 3 differences of 8 bits.
const THRESHOLD: u32 = 27;

const BYTES: u64 = size_of::<u32>() as u64;

pub(crate) struct CutDetector {
    compare: ComputePass,
    sum: wgpu::Buffer,
    group: wgpu::BindGroup,
    readback: wgpu::Buffer,
}

impl CutDetector {
    pub fn new(device: &wgpu::Device, passes: &Passes) -> Self {
        let layout = buffers_layout(device, wgpu::ShaderStages::COMPUTE, &[false]);
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("cut"),
                size: BYTES,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let sum = buffer(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);

        Self {
            compare: passes.create_compute(device, "compare", shader!("cut"), &[&layout]),
            group: bind_buffers(device, &layout, &[&sum]),
            sum,
            readback: buffer(wgpu::BufferUsages::MAP_READ),
        }
    }

    /// Records the comparison of a picture with the previous one, bound together. The caller then waits for it and calls
    /// [`Self::is_cut`].
    pub fn record(&self, recorder: &mut Recorder<'_>, pictures: &wgpu::BindGroup) {
        recorder.encoder().clear_buffer(&self.sum, 0, None);
        recorder.compute(&self.compare, &[pictures, &self.group], POINTS);
        recorder.encoder().copy_buffer_to_buffer(&self.sum, 0, &self.readback, 0, BYTES);
    }

    pub fn is_cut(&self, device: &wgpu::Device) -> anyhow::Result<bool> {
        let is_mapped = Arc::new(AtomicBool::new(false));
        let flag = is_mapped.clone();
        self.readback.map_async(wgpu::MapMode::Read, .., move |result| {
            flag.store(result.is_ok(), Ordering::Release);
        });
        device.poll(wgpu::PollType::wait_indefinitely())?;
        ensure!(is_mapped.load(Ordering::Acquire), "the comparison of two pictures did not come back");

        let sum = self.readback.get_mapped_range(..)?.iter().rev().fold(0, |sum, byte| sum << 8 | u32::from(*byte));
        self.readback.unmap();
        Ok(sum >= THRESHOLD * 3 * POINTS.0 * POINTS.1)
    }
}
