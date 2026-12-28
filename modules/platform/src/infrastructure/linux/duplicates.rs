//! Tells whether two captured images differ. Compositors copy the window whenever the screen is redrawn, and showing
//! the overlay redraws the screen: without this check a paused video would be processed for ever.

use anyhow::Context;

pub struct Comparison {
    pipeline: wgpu::ComputePipeline,
    changed: wgpu::Buffer,
    readback: wgpu::Buffer,
}

impl Comparison {
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("duplicates.wgsl"));
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("duplicates"),
            layout: None,
            module: &shader,
            entry_point: Some("compare"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });

        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("duplicates"),
                size: 4,
                usage,
                mapped_at_creation: false,
            })
        };
        let changed = buffer(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST);
        let readback = buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST);

        Self { pipeline, changed, readback }
    }

    pub fn encode(
        &self,
        device: &wgpu::Device,
        previous: &wgpu::Texture,
        current: &wgpu::Texture,
    ) -> wgpu::CommandBuffer {
        let views = [previous, current].map(|texture| texture.create_view(&wgpu::TextureViewDescriptor::default()));
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("duplicates"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&views[0]) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&views[1]) },
                wgpu::BindGroupEntry { binding: 2, resource: self.changed.as_entire_binding() },
            ],
        });

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("duplicates") });
        encoder.clear_buffer(&self.changed, 0, None);
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            pass.dispatch_workgroups(current.width().div_ceil(8), current.height().div_ceil(8), 1);
        }
        encoder.copy_buffer_to_buffer(&self.changed, 0, &self.readback, 0, 4);
        encoder.finish()
    }

    /// Waits for the submission of [`Self::encode`] and reads its answer.
    pub fn differs(&self, device: &wgpu::Device, submission: wgpu::SubmissionIndex) -> anyhow::Result<bool> {
        let (sender, receiver) = std::sync::mpsc::channel();
        self.readback.map_async(wgpu::MapMode::Read, .., move |result| {
            let _ = sender.send(result);
        });
        device.poll(wgpu::PollType::Wait { submission_index: Some(submission), timeout: None })?;
        receiver.try_recv().context("the comparison of two images did not finish")??;

        let differs = self.readback.get_mapped_range(..)?.iter().any(|byte| *byte != 0);
        self.readback.unmap();
        Ok(differs)
    }
}
