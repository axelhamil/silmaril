use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

use super::download::stride;
use super::gpu::Gpu;
use crate::domain::layout::Size;
use crate::domain::picture_rows::{PictureRows, ROWS};

const IDLE: u8 = 0;
const MAPPING: u8 = 1;
const MAPPED: u8 = 2;

/// Brings rows of a texture back to the processor, one picture at a time and without ever waiting for the GPU.
#[derive(Default)]
pub struct RowReader {
    pending: Option<Pending>,
}

struct Pending {
    buffer: wgpu::Buffer,
    state: Arc<AtomicU8>,
    size: Size,
    format: wgpu::TextureFormat,
    stride: u32,
}

impl RowReader {
    /// Asks for rows of `picture`. Nothing happens while others are on their way, or when the format is not known.
    pub fn request(&mut self, gpu: &Gpu, picture: &wgpu::Texture) {
        if self.pending.is_some() || luma_of(picture.format()).is_none() {
            return;
        }

        let size = (picture.width(), picture.height());
        let stride = stride(size.0);
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("picture rows"),
            size: u64::from(stride) * u64::from(ROWS),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("rows") });
        for (index, y) in PictureRows::positions(size.1).enumerate() {
            let mut from = picture.as_image_copy();
            from.origin.y = y;
            let layout = wgpu::TexelCopyBufferLayout {
                offset: u64::from(stride) * index as u64,
                bytes_per_row: Some(stride),
                rows_per_image: None,
            };
            let row = wgpu::Extent3d { width: size.0, height: 1, depth_or_array_layers: 1 };
            encoder.copy_texture_to_buffer(from, wgpu::TexelCopyBufferInfo { buffer: &buffer, layout }, row);
        }
        gpu.queue.submit([encoder.finish()]);

        let state = Arc::new(AtomicU8::new(MAPPING));
        let mapped = state.clone();
        buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            mapped.store(if result.is_ok() { MAPPED } else { IDLE }, Ordering::Release);
        });
        self.pending = Some(Pending { buffer, state, size, format: picture.format(), stride });
    }

    /// The rows asked for, once they are there.
    pub fn take(&mut self, gpu: &Gpu) -> Option<PictureRows> {
        self.pending.as_ref()?;
        // Another submission may never come to drive the callback of a paused video.
        let _ = gpu.device.poll(wgpu::PollType::Poll);

        let pending = self.pending.take_if(|pending| pending.state.load(Ordering::Acquire) != MAPPING)?;
        pending.read()
    }
}

impl Pending {
    fn read(self) -> Option<PictureRows> {
        let luma = luma_of(self.format)?;
        let bytes = self.buffer.get_mapped_range(..).ok()?;
        let rows = bytes.chunks_exact(self.stride as usize).map(|row| {
            let pixels = row.chunks_exact(4).take(self.size.0 as usize);
            pixels.map(|pixel| luma([pixel[0], pixel[1], pixel[2], pixel[3]])).collect()
        });

        Some(PictureRows::new(self.size, rows.collect()))
    }
}

/// Reads the brightness of a pixel. Red and blue weigh the same: their order does not matter.
fn luma_of(format: wgpu::TextureFormat) -> Option<fn([u8; 4]) -> f32> {
    match format.remove_srgb_suffix() {
        wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm => {
            Some(|[a, g, b, _]| luma(f32::from(a), f32::from(g), f32::from(b)))
        }
        wgpu::TextureFormat::Rgb10a2Unorm => Some(|bytes| {
            let pixel = u32::from_le_bytes(bytes);
            let channel = |shift: u32| (pixel >> shift & 1023) as f32 * (255.0 / 1023.0);
            luma(channel(0), channel(10), channel(20))
        }),
        _ => None,
    }
}

fn luma(a: f32, green: f32, b: f32) -> f32 {
    0.25 * a + 0.5 * green + 0.25 * b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_brightness_does_not_depend_on_the_order_of_the_channels() {
        let read = |format, bytes| luma_of(format).map(|luma| luma(bytes));

        assert_eq!(read(wgpu::TextureFormat::Bgra8Unorm, [0, 200, 100, 255]), Some(125.0));
        assert_eq!(read(wgpu::TextureFormat::Rgba8Unorm, [100, 200, 0, 255]), Some(125.0));
        assert_eq!(read(wgpu::TextureFormat::Rgb10a2Unorm, u32::MAX.to_le_bytes()), Some(255.0));
        assert_eq!(read(wgpu::TextureFormat::Rgba16Float, [0; 4]), None);
    }
}
