use anyhow::{Context, bail};

use super::gpu::Gpu;

/// A picture on its way back from the GPU.
pub struct Download {
    buffer: wgpu::Buffer,
    size: (u32, u32),
    /// Where red, green and blue are in a pixel.
    channels: [usize; 3],
}

impl Download {
    /// Submits the copy and does not wait for it. The texture must be a copy source.
    pub fn start(gpu: &Gpu, texture: &wgpu::Texture) -> anyhow::Result<Self> {
        let channels = match texture.format().remove_srgb_suffix() {
            wgpu::TextureFormat::Rgba8Unorm => [0, 1, 2],
            wgpu::TextureFormat::Bgra8Unorm => [2, 1, 0],
            format => bail!("a picture in {format:?} cannot be saved"),
        };
        let size = (texture.width(), texture.height());
        let stride = stride(size.0);
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("download"),
            size: u64::from(stride) * u64::from(size.1),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder =
            gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("download") });
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None };
        let copy = wgpu::TexelCopyBufferInfo { buffer: &buffer, layout };
        encoder.copy_texture_to_buffer(texture.as_image_copy(), copy, texture.size());
        gpu.queue.submit([encoder.finish()]);

        Ok(Self { buffer, size, channels })
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    /// Waits for the GPU and returns the picture as RGB, 8 bits per channel, row major. From any thread, once.
    pub fn wait(&self, device: &wgpu::Device) -> anyhow::Result<Vec<u8>> {
        self.buffer.map_async(wgpu::MapMode::Read, .., |_| {});
        device.poll(wgpu::PollType::wait_indefinitely())?;
        let bytes = self.buffer.get_mapped_range(..).context("the picture did not come back")?;

        let rows = bytes.chunks_exact(stride(self.size.0) as usize).map(|row| &row[..self.size.0 as usize * 4]);
        let pixels = rows.flat_map(|row| row.chunks_exact(4));
        Ok(pixels.flat_map(|pixel| self.channels.map(|channel| pixel[channel])).collect())
    }
}

/// From the start of a row to the start of the next in a buffer that a texture of 4 bytes per pixel is copied to.
pub(crate) fn stride(width: u32) -> u32 {
    (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
}
