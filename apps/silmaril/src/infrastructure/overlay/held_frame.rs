use silmaril_render::Gpu;

/// A copy of the last captured frame. A paused video sends no new one, yet a changed setting must show at once.
#[derive(Default)]
pub struct HeldFrame {
    texture: Option<wgpu::Texture>,
}

impl HeldFrame {
    pub fn texture(&self) -> Option<&wgpu::Texture> {
        self.texture.as_ref()
    }

    /// Submits the copy. A capture that cannot be copied leaves nothing to hold.
    pub fn keep(&mut self, gpu: &Gpu, frame: &wgpu::Texture) {
        if !frame.usage().contains(wgpu::TextureUsages::COPY_SRC) {
            self.texture = None;
            return;
        }

        let held = self.texture.take().filter(|held| held.size() == frame.size() && held.format() == frame.format());
        let held = held.unwrap_or_else(|| allocate(gpu, frame));

        let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("hold") });
        encoder.copy_texture_to_texture(frame.as_image_copy(), held.as_image_copy(), frame.size());
        gpu.queue.submit([encoder.finish()]);

        self.texture = Some(held);
    }
}

fn allocate(gpu: &Gpu, frame: &wgpu::Texture) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("held frame"),
        size: frame.size(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: frame.format(),
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}
