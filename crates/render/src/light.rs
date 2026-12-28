//! The average light of the video, followed slowly, for what depends on how dark a scene is.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Instant;

use crate::passes::{DrawPass, Passes, shader};
use crate::recorder::Recorder;

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
/// How long it takes to go about two thirds of the way to the light of a new scene.
const PACE_SECONDS: f32 = 0.5;

const MAPPING: u8 = 0;
const MAPPED: u8 = 1;
const FAILED: u8 = 2;

/// Reads one frame at a time and never waits for the GPU: the light it knows is a few frames old.
pub(crate) struct Light {
    pass: DrawPass,
    pixel: wgpu::Texture,
    buffer: wgpu::Buffer,
    pending: Option<Arc<AtomicU8>>,
    /// Copied by the frame being recorded, and not submitted yet.
    is_copied: bool,
    followed: Option<Followed>,
}

struct Followed {
    light: f32,
    target: f32,
    since: Instant,
}

impl Light {
    pub fn new(device: &wgpu::Device, passes: &Passes) -> Self {
        Self {
            pass: passes.create_draw(device, "average_light", shader!("light"), FORMAT, &[]),
            pixel: device.create_texture(&wgpu::TextureDescriptor {
                label: Some("average light"),
                size: wgpu::Extent3d::default(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            }),
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("average light"),
                size: u64::from(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            }),
            pending: None,
            is_copied: false,
            followed: None,
        }
    }

    /// From 0 to 1, on the scale of the picture. `None` until a first frame was read.
    pub fn follow(&mut self) -> Option<f32> {
        if let Some(light) = self.collect() {
            let followed =
                self.followed.get_or_insert_with(|| Followed { light, target: light, since: Instant::now() });
            followed.target = light;
        }

        let followed = self.followed.as_mut()?;
        let elapsed = followed.since.elapsed().as_secs_f32();
        followed.since = Instant::now();
        followed.light += (followed.target - followed.light) * (1.0 - (-elapsed / PACE_SECONDS).exp());
        Some(followed.light)
    }

    /// Reads the light of `frame`, unless another one is still on its way.
    pub fn record(&mut self, recorder: &mut Recorder<'_>, frame: &wgpu::TextureView) {
        if self.pending.is_some() {
            return;
        }

        let pixel = self.pixel.create_view(&Default::default());
        recorder.draw(&self.pass, frame, frame, &pixel, &[]);
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT),
            rows_per_image: None,
        };
        let to = wgpu::TexelCopyBufferInfo { buffer: &self.buffer, layout };
        recorder.encoder().copy_texture_to_buffer(self.pixel.as_image_copy(), to, wgpu::Extent3d::default());
        self.is_copied = true;
    }

    /// Once the frame given to [`Self::record`] is submitted.
    pub fn submitted(&mut self) {
        if !std::mem::take(&mut self.is_copied) {
            return;
        }

        let state = Arc::new(AtomicU8::new(MAPPING));
        self.pending = Some(state.clone());
        self.buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            state.store(if result.is_ok() { MAPPED } else { FAILED }, Ordering::Release);
        });
    }

    fn collect(&mut self) -> Option<f32> {
        let state = self.pending.as_ref()?.load(Ordering::Acquire);
        if state == MAPPING {
            return None;
        }

        self.pending = None;
        let light = (state == MAPPED).then(|| self.read()).flatten();
        if state == MAPPED {
            self.buffer.unmap();
        }
        light
    }

    fn read(&self) -> Option<f32> {
        let bytes = self.buffer.get_mapped_range(..4).ok()?;
        let light: f32 = bytemuck::pod_read_unaligned(&bytes);
        light.is_finite().then(|| light.clamp(0.0, 1.0))
    }
}
