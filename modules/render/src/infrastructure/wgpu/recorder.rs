use std::time::{Duration, Instant};

use super::gpu::Gpu;
use super::passes::{ComputePass, DrawPass, Passes};
use super::timer::{Stage, Timer};
use crate::domain::layout::Size;
use crate::infrastructure::interop;

/// Records the passes of one frame, over several submissions when the network runs in the middle.
pub(crate) struct Recorder<'a> {
    gpu: &'a Gpu,
    passes: &'a Passes,
    timer: Option<&'a mut Timer>,
    encoder: wgpu::CommandEncoder,
    /// To submit before what `encoder` records.
    barrier: Option<wgpu::CommandBuffer>,
}

impl<'a> Recorder<'a> {
    pub fn new(gpu: &'a Gpu, passes: &'a Passes, mut timer: Option<&'a mut Timer>) -> Self {
        if let Some(timer) = &mut timer {
            timer.begin_frame();
        }
        Self { gpu, passes, timer, encoder: gpu.device.create_command_encoder(&Default::default()), barrier: None }
    }

    pub fn passes(&self) -> &'a Passes {
        self.passes
    }

    pub fn device(&self) -> &'a wgpu::Device {
        &self.gpu.device
    }

    pub fn draw(
        &mut self,
        pass: &DrawPass,
        picture: &wgpu::TextureView,
        reference: &wgpu::TextureView,
        output: &wgpu::TextureView,
        extra: &[&wgpu::BindGroup],
    ) {
        let pictures = self.passes.bind_pictures(&self.gpu.device, picture, reference);
        let groups: Vec<_> = std::iter::once(&pictures).chain(extra.iter().copied()).collect();
        self.draw_all(pass, &groups, std::slice::from_ref(output));
    }

    /// A pass that binds its own groups and writes every picture of `outputs`, all of one size.
    pub fn draw_all(&mut self, pass: &DrawPass, groups: &[&wgpu::BindGroup], outputs: &[wgpu::TextureView]) {
        let DrawPass { label, pipeline } = pass;
        // Every pixel is written.
        let attachments: Vec<_> =
            outputs.iter().map(|output| Some(attachment(output, wgpu::LoadOp::Clear(wgpu::Color::BLACK)))).collect();
        let queries = self.timer.as_mut().and_then(|timer| timer.next_pass(label));
        let mut pass = self.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &attachments,
            timestamp_writes: queries.map(|(query_set, begin, end)| wgpu::RenderPassTimestampWrites {
                query_set,
                beginning_of_pass_write_index: Some(begin),
                end_of_pass_write_index: Some(end),
            }),
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        for (index, group) in (0..).zip(groups) {
            pass.set_bind_group(index, *group, &[]);
        }
        pass.draw(0..3, 0..1);
    }

    /// One dispatch covering a picture of `size` by blocks of 8x8.
    pub fn compute(&mut self, pass: &ComputePass, groups: &[&wgpu::BindGroup], size: Size) {
        let ComputePass { label, pipeline } = pass;
        let queries = self.timer.as_mut().and_then(|timer| timer.next_pass(label));
        let mut pass = self.encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some(label),
            timestamp_writes: queries.map(|(query_set, begin, end)| wgpu::ComputePassTimestampWrites {
                query_set,
                beginning_of_pass_write_index: Some(begin),
                end_of_pass_write_index: Some(end),
            }),
        });
        pass.set_pipeline(pipeline);
        for (index, group) in (0..).zip(groups) {
            pass.set_bind_group(index, *group, &[]);
        }
        pass.dispatch_workgroups(size.0.div_ceil(8), size.1.div_ceil(8), 1);
    }

    /// What is recorded next belongs to `stage`.
    pub fn enter(&mut self, stage: Stage) {
        if let Some(timer) = &mut self.timer {
            timer.enter(stage);
        }
    }

    pub fn add_engine_time(&mut self, label: &'static str, elapsed: Duration) {
        if let Some(timer) = &mut self.timer {
            timer.add_engine(label, elapsed);
        }
    }

    /// For the copies, which are not passes.
    pub fn encoder(&mut self) -> &mut wgpu::CommandEncoder {
        &mut self.encoder
    }

    /// The engine submits by itself, on another queue: what it reads has to be written before.
    pub fn submit_and_wait(&mut self) -> anyhow::Result<()> {
        let next = self.gpu.device.create_command_encoder(&Default::default());
        let recorded = std::mem::replace(&mut self.encoder, next);
        let index = self.gpu.queue.submit(self.barrier.take().into_iter().chain([recorded.finish()]));
        self.gpu.device.poll(wgpu::PollType::Wait { submission_index: index, timeout: None })?;

        if let Some(timer) = &mut self.timer {
            timer.mark_waited();
        }
        Ok(())
    }

    pub fn see_other_queue(&mut self) {
        self.barrier = interop::see_other_queue(&self.gpu.device);
    }

    /// Submits, and returns the time spent since `started`.
    pub fn finish(mut self, started: Instant) -> Duration {
        if let Some(timer) = &mut self.timer {
            timer.resolve(&mut self.encoder);
        }
        self.gpu.queue.submit(self.barrier.into_iter().chain([self.encoder.finish()]));

        let cpu = started.elapsed();
        if let Some(timer) = self.timer {
            timer.end_frame(cpu);
        }
        cpu
    }
}

pub(crate) fn attachment(
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPassColorAttachment<'_> {
    wgpu::RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
    }
}
