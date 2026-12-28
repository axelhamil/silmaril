use std::time::Instant;

use anyhow::Context;
use silmaril_settings::VideoQuality;
use silmaril_vsr::{Level, LoadedEffect, Package, SuperResolution, VulkanDevice};

use super::fsr::Fsr;
use super::{Picture, Upscale};
use crate::domain::layout::Size;
use crate::domain::settling::Settling;
use crate::infrastructure::interop;
use crate::infrastructure::wgpu::engine::{BackgroundLoad, EngineState, take_video_memory, wait_for_last_frames};
use crate::infrastructure::wgpu::passes::{DrawPass, Passes, shader};
use crate::infrastructure::wgpu::recorder::Recorder;
use crate::infrastructure::wgpu::targets::Targets;

/// What the network takes and gives.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Of the short side, for a picture that is not enlarged.
const MOST_LINES_CLEANED_AT_HIGH: u32 = 1440;

/// NVIDIA RTX Video Super Resolution, with FSR 1 in its place while it loads and whenever it cannot run.
pub(super) struct RtxVideo {
    access: Result<(VulkanDevice, Package), String>,
    quality: VideoQuality,
    stage: Stage,
    settling: Settling<Job>,
    quantize: DrawPass,
    stand_in: Fsr,
    device: wgpu::Device,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Job {
    from: Size,
    to: Size,
    level: Level,
}

enum Stage {
    Idle,
    Loading(Job, BackgroundLoad<SuperResolution>),
    Ready(Job, Box<Engine>),
    Failed(Job, String),
}

impl RtxVideo {
    pub fn new(device: &wgpu::Device, passes: &Passes, package: Option<&Package>, quality: VideoQuality) -> Self {
        Self {
            access: access(device, package),
            quality,
            stage: Stage::Idle,
            settling: Settling::default(),
            quantize: passes.create_draw(device, "quantize", shader!("quantize"), FORMAT, &[]),
            stand_in: Fsr::new(device, passes),
            device: device.clone(),
        }
    }

    /// Moves towards the effect for `job`, and returns it once it is there.
    fn advance(&mut self, job: Job) -> Option<&mut Engine> {
        if let Stage::Loading(loading, load) = &mut self.stage
            && let Some(effect) = load.take()
        {
            let loading = *loading;
            self.stage = self.finish(loading, effect);
        }
        if self.should_load(job) {
            self.settling.stop();
            // The previous effect goes first, for video memory.
            self.stage = Stage::Idle;
            self.stage = self.load(job);
        }

        match &mut self.stage {
            Stage::Ready(current, engine) if *current == job => Some(engine),
            _ => None,
        }
    }

    /// The first load does not wait, the next ones do: each keeps a few file descriptors for ever, and a window being
    /// resized would chain them.
    fn should_load(&mut self, job: Job) -> bool {
        match &self.stage {
            Stage::Idle => true,
            Stage::Ready(current, _) | Stage::Failed(current, _) if *current != job => {
                self.settling.has_settled(job, Instant::now())
            }
            _ => {
                self.settling.stop();
                false
            }
        }
    }

    fn load(&self, job: Job) -> Stage {
        let Ok((vulkan, package)) = self.access.clone() else { return Stage::Idle };
        let device = self.device.clone();

        let load = move || {
            let started = Instant::now();
            // SAFETY: the handles come from `device`, kept alive by this clone, then by the engine.
            let loaded = unsafe { LoadedEffect::new(vulkan, &package, job.from, job.to, job.level) };
            let effect = loaded.and_then(|loaded| {
                let _alone = take_video_memory();
                loaded.prepare()
            });
            drop(device);
            if effect.is_ok() {
                log::info!("{job:?} loaded in {} ms", started.elapsed().as_millis());
            }
            effect
        };
        match BackgroundLoad::start("rtx video load", load) {
            Ok(load) => Stage::Loading(job, load),
            Err(error) => fail(job, &error),
        }
    }

    fn finish(&self, job: Job, effect: anyhow::Result<SuperResolution>) -> Stage {
        match effect.and_then(|effect| Engine::new(&self.device, effect, job)) {
            Ok(engine) => Stage::Ready(job, Box::new(engine)),
            Err(error) => fail(job, &error),
        }
    }
}

impl Upscale for RtxVideo {
    fn record(
        &mut self,
        recorder: &mut Recorder<'_>,
        targets: &mut Targets,
        picture: &Picture,
        wanted: Size,
    ) -> Picture {
        let level = level(self.quality, picture.size, wanted);
        let job = Job { from: picture.size, to: wanted, level };
        let quantize = self.quantize.clone();

        if let Some(engine) = self.advance(job) {
            match engine.enlarge(recorder, &quantize, picture) {
                Ok(enlarged) => return enlarged,
                Err(error) => self.stage = fail(job, &error),
            }
        }
        if picture.size == wanted {
            return Picture { view: picture.view.clone(), size: wanted };
        }
        self.stand_in.record(recorder, targets, picture, wanted)
    }

    fn cleans_at_same_size(&self) -> bool {
        true
    }

    fn is_busy(&self) -> bool {
        matches!(&self.stage, Stage::Loading(_, load) if load.is_busy())
    }

    fn state(&self) -> EngineState {
        match (&self.access, &self.stage) {
            (Err(reason), _) => EngineState::Unavailable(reason.clone()),
            _ if self.settling.is_waiting() => EngineState::Loading,
            (_, Stage::Failed(_, reason)) => EngineState::Unavailable(reason.clone()),
            (_, Stage::Loading(..)) => EngineState::Loading,
            _ => EngineState::Running,
        }
    }
}

/// Only [`VideoQuality::Auto`] depends on the sizes: a large picture that is only cleaned gets a lighter level.
fn level(quality: VideoQuality, from: Size, to: Size) -> Level {
    match quality {
        VideoQuality::Auto if from == to && from.0.min(from.1) > MOST_LINES_CLEANED_AT_HIGH => Level::Medium,
        VideoQuality::Auto | VideoQuality::High => Level::High,
        VideoQuality::Low => Level::Low,
        VideoQuality::Medium => Level::Medium,
        VideoQuality::Ultra => Level::Ultra,
    }
}

fn access(device: &wgpu::Device, package: Option<&Package>) -> Result<(VulkanDevice, Package), String> {
    if !silmaril_vsr::SUPPORTED {
        return Err("RTX Video only runs on Linux with an NVIDIA RTX card".to_owned());
    }
    let package = package.ok_or("its package is not installed")?;
    let vulkan = interop::vulkan_device(device).ok_or("the GPU cannot share its memory with RTX Video")?;

    Ok((vulkan, package.clone()))
}

fn fail(job: Job, error: &anyhow::Error) -> Stage {
    log::error!("no RTX Video for {job:?}: {error:#}");
    Stage::Failed(job, format!("{error:#}"))
}

/// The effect ready to run, with its pictures as wgpu sees them. The buffers belong to the effect, so they are declared,
/// and dropped, before it.
struct Engine {
    size: Size,
    input: SharedPicture,
    output: SharedPicture,
    effect: SuperResolution,
    device: wgpu::Device,
}

/// A buffer shared with the effect, and the texture the other passes draw to or read.
struct SharedPicture {
    buffer: wgpu::Buffer,
    row_bytes: u32,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl Engine {
    fn new(device: &wgpu::Device, effect: SuperResolution, job: Job) -> anyhow::Result<Self> {
        let share = |picture, size, usage| SharedPicture::new(device, picture, size, usage);
        let input =
            share(effect.input(), job.from, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC)?;
        let output =
            share(effect.output(), job.to, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST)?;

        Ok(Self { size: job.to, input, output, effect, device: device.clone() })
    }

    /// The effect runs outside of wgpu, which knows nothing about it: hence the wait before and the barrier after.
    fn enlarge(
        &mut self,
        recorder: &mut Recorder<'_>,
        quantize: &DrawPass,
        picture: &Picture,
    ) -> anyhow::Result<Picture> {
        let Self { input, output, .. } = self;
        recorder.draw(quantize, &picture.view, &picture.view, &input.view, &[]);
        recorder.encoder().copy_texture_to_buffer(
            input.texture.as_image_copy(),
            input.as_buffer_copy(),
            input.texture.size(),
        );
        recorder.submit_and_wait()?;

        let started = Instant::now();
        self.effect.run()?;
        recorder.add_engine_time("rtx_video", started.elapsed());

        recorder.see_other_queue();
        recorder.encoder().copy_buffer_to_texture(
            output.as_buffer_copy(),
            output.texture.as_image_copy(),
            output.texture.size(),
        );
        Ok(Picture { view: output.view.clone(), size: self.size })
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        wait_for_last_frames(&self.device, "RTX Video");
    }
}

impl SharedPicture {
    fn new(
        device: &wgpu::Device,
        shared: silmaril_vsr::PictureBuffer,
        (width, height): Size,
        usage: wgpu::TextureUsages,
    ) -> anyhow::Result<Self> {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("rtx video"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let buffer = interop::import_picture(device, &shared).context("wgpu cannot take the shared picture")?;
        let view = texture.create_view(&Default::default());

        Ok(Self { buffer, row_bytes: shared.row_bytes, texture, view })
    }

    fn as_buffer_copy(&self) -> wgpu::TexelCopyBufferInfo<'_> {
        wgpu::TexelCopyBufferInfo {
            buffer: &self.buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.row_bytes),
                rows_per_image: None,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL_HD: Size = (1920, 1080);
    const QUAD_HD: Size = (2560, 1440);
    const ULTRA_HD: Size = (3840, 2160);

    #[test]
    fn the_automatic_level_goes_down_only_to_clean_a_picture_above_1440_lines() {
        let automatic = |from, to| level(VideoQuality::Auto, from, to);

        assert_eq!(automatic(ULTRA_HD, ULTRA_HD), Level::Medium);
        assert_eq!(automatic((2160, 3840), (2160, 3840)), Level::Medium);

        assert_eq!(automatic(FULL_HD, ULTRA_HD), Level::High);
        assert_eq!(automatic(QUAD_HD, ULTRA_HD), Level::High);
        assert_eq!(automatic(QUAD_HD, QUAD_HD), Level::High);
        assert_eq!(automatic((3440, 1440), (3440, 1440)), Level::High);
    }

    #[test]
    fn a_level_that_is_asked_for_is_obeyed() {
        for (asked, expected) in [
            (VideoQuality::Low, Level::Low),
            (VideoQuality::Medium, Level::Medium),
            (VideoQuality::High, Level::High),
            (VideoQuality::Ultra, Level::Ultra),
        ] {
            assert_eq!(level(asked, ULTRA_HD, ULTRA_HD), expected);
            assert_eq!(level(asked, FULL_HD, ULTRA_HD), expected);
        }
    }
}
