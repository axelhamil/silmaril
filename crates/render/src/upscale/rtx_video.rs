use std::thread::JoinHandle;
use std::time::Instant;

use anyhow::{Context, anyhow};
use silmaril_settings::VideoQuality;
use silmaril_vsr::{Package, SuperResolution, VulkanDevice};

use super::fsr::Fsr;
use super::{Picture, Upscale, UpscalerState};
use crate::gpu::interop;
use crate::layout::Size;
use crate::passes::{DrawPass, Passes, shader};
use crate::recorder::Recorder;
use crate::targets::Targets;

/// What the network takes and gives.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// NVIDIA RTX Video Super Resolution, with FSR 1 in its place while it loads and whenever it cannot run.
pub(super) struct RtxVideo {
    access: Result<(VulkanDevice, Package), String>,
    quality: VideoQuality,
    stage: Stage,
    quantize: DrawPass,
    stand_in: Fsr,
    device: wgpu::Device,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Job {
    from: Size,
    to: Size,
    quality: VideoQuality,
}

enum Stage {
    Idle,
    Loading(Job, JoinHandle<anyhow::Result<SuperResolution>>),
    Ready(Job, Box<Engine>),
    Failed(Job, String),
}

impl RtxVideo {
    pub fn new(device: &wgpu::Device, passes: &Passes, package: Option<&Package>, quality: VideoQuality) -> Self {
        Self {
            access: access(device, package),
            quality,
            stage: Stage::Idle,
            quantize: passes.create_draw(device, "quantize", shader!("quantize"), FORMAT, &[]),
            stand_in: Fsr::new(device, passes),
            device: device.clone(),
        }
    }

    /// Moves towards the effect for `job`, and returns it once it is there.
    fn advance(&mut self, job: Job) -> Option<&mut Engine> {
        self.stage = match std::mem::replace(&mut self.stage, Stage::Idle) {
            Stage::Loading(loading, load) if load.is_finished() => self.collect(loading, load),
            stage => stage,
        };

        let is_settled = match &self.stage {
            Stage::Idle => false,
            Stage::Loading(..) => true,
            Stage::Ready(current, _) | Stage::Failed(current, _) => *current == job,
        };
        if !is_settled {
            // The previous effect goes first, for video memory.
            self.stage = Stage::Idle;
            self.stage = self.load(job);
        }

        match &mut self.stage {
            Stage::Ready(current, engine) if *current == job => Some(engine),
            _ => None,
        }
    }

    fn load(&self, job: Job) -> Stage {
        let Ok((vulkan, package)) = self.access.clone() else { return Stage::Idle };
        let device = self.device.clone();

        let load = move || {
            let started = Instant::now();
            // SAFETY: the handles come from `device`, kept alive by this clone, then by the engine.
            let effect = unsafe { SuperResolution::new(vulkan, &package, job.from, job.to, job.quality) };
            drop(device);
            if effect.is_ok() {
                log::info!("{job:?} loaded in {} ms", started.elapsed().as_millis());
            }
            effect
        };
        match std::thread::Builder::new().name("rtx video load".to_owned()).spawn(load) {
            Ok(load) => Stage::Loading(job, load),
            Err(error) => fail(job, &error.into()),
        }
    }

    fn collect(&self, job: Job, load: JoinHandle<anyhow::Result<SuperResolution>>) -> Stage {
        let effect = load.join().unwrap_or_else(|_| Err(anyhow!("its load crashed")));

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
        let job = Job { from: picture.size, to: wanted, quality: self.quality };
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
        self.quality != VideoQuality::Clean
    }

    fn is_busy(&self) -> bool {
        matches!(&self.stage, Stage::Loading(_, load) if !load.is_finished())
    }

    fn state(&self) -> UpscalerState {
        match (&self.access, &self.stage) {
            (Err(reason), _) | (_, Stage::Failed(_, reason)) => UpscalerState::Unavailable(reason.clone()),
            (_, Stage::Loading(..)) => UpscalerState::Loading,
            _ => UpscalerState::Running,
        }
    }
}

impl Drop for RtxVideo {
    fn drop(&mut self) {
        // A load left alone would outlive the device it was given, or the process itself.
        if let Stage::Loading(_, load) = std::mem::replace(&mut self.stage, Stage::Idle) {
            drop(load.join());
        }
    }
}

fn access(device: &wgpu::Device, package: Option<&Package>) -> Result<(VulkanDevice, Package), String> {
    if !silmaril_vsr::SUPPORTED {
        return Err("RTX Video only runs on Linux with an NVIDIA RTX card".to_owned());
    }
    let package = package.ok_or("RTX Video is not installed. Run: silmaril rtx-video install")?;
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
        // The last frames may still read the buffers the effect is about to free.
        if let Err(error) = self.device.poll(wgpu::PollType::wait_indefinitely()) {
            log::error!("the GPU did not finish before RTX Video was dropped: {error}");
        }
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
