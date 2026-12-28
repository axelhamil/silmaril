use std::time::{Duration, Instant};

use silmaril_neural::model::Model;
use silmaril_settings::{Neural, Settings, Upscaler, VideoQuality};
use silmaril_vsr::Package;

use crate::gpu::Gpu;
use crate::layout::{Rect, Size, letterbox, source_size, work_size};
use crate::neural::{Engine, Key, NeuralStage, NeuralState, conditioning};
use crate::pacer::Pacer;
use crate::params::{FrameContext, Params};
use crate::passes::{Draw, Exchange, Passes};
use crate::recorder::{Recorder, attachment};
use crate::stability::Stability;
use crate::targets::{Slot, Targets};
use crate::text::StatsLine;
use crate::timer::{Timer, Timing};
use crate::upscale::{self, Picture, Upscale, UpscalerState};

/// What the last rendered frame cost.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stats {
    pub source: (u32, u32),
    pub output: (u32, u32),
    /// GPU time of the neural pass, in milliseconds. 0 when it did not run.
    pub neural_ms: f32,
    /// Time from the call to the end of the GPU work, in milliseconds.
    pub total_ms: f32,
}

/// Renders frames on a surface or into a texture.
pub struct Renderer {
    settings: Settings,
    format: wgpu::TextureFormat,
    passes: Passes,
    targets: Targets,
    upscaler: (Upscaler, VideoQuality),
    rtx_video: Option<Package>,
    upscale: Box<dyn Upscale>,
    /// Replaced while they were loading: dropped once they have finished, so that no frame waits.
    retired: Vec<Box<dyn Upscale>>,
    neural: NeuralStage,
    stability: Stability,
    wanted: Option<Key>,
    timer: Option<Timer>,
    timings: Vec<Timing>,
    stats: Stats,
    line: StatsLine,
    pacer: Pacer,
    held: Option<Held>,
    frames: u32,
}

/// The last processed picture, shown again when the frame limit skips one.
struct Held {
    frame: Size,
    rect: Rect,
    picture: wgpu::TextureView,
    original: Option<wgpu::TextureView>,
}

impl Renderer {
    /// `models` holds the imported networks; without the one the settings ask for, the neural pass is skipped.
    /// `format` is the format of the targets given to [`Self::render`].
    pub fn new(gpu: &Gpu, models: Vec<Model>, settings: Settings, format: wgpu::TextureFormat) -> anyhow::Result<Self> {
        let passes = Passes::new(&gpu.device, format);
        Ok(Self {
            upscaler: (settings.upscaler, settings.rtx_video_quality),
            rtx_video: None,
            upscale: upscale::create(&settings, None, &gpu.device, &passes),
            retired: Vec::new(),
            stability: Stability::new(&gpu.device, &passes),
            settings: settings.sanitized(),
            format,
            passes,
            targets: Targets::default(),
            neural: NeuralStage::new(gpu, models),
            wanted: None,
            timer: Timer::new(&gpu.device, &gpu.queue),
            timings: Vec::new(),
            stats: Stats::default(),
            line: StatsLine::new(),
            pacer: Pacer::default(),
            held: None,
            frames: 0,
        })
    }

    /// Gives RTX Video the package the user installed. Without it, FSR 1 stands in.
    pub fn with_rtx_video(mut self, gpu: &Gpu, package: Option<Package>) -> Self {
        self.rtx_video = package;
        self.create_upscaler(gpu);
        self
    }

    /// Applies new settings from the next frame on. Cheap enough to follow a slider, except for a change of network or
    /// of size, which rebuilds the neural pass.
    pub fn set_settings(&mut self, settings: Settings) {
        self.settings = settings.sanitized();
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// GPU time of each pass of the last frame whose timings came back, the network apart. Empty when the GPU has no
    /// timestamps.
    pub fn timings(&self) -> &[Timing] {
        &self.timings
    }

    /// Where the neural pass stands, as of the last rendered frame.
    pub fn neural_state(&self) -> NeuralState {
        self.neural.state(self.wanted)
    }

    /// Where the upscaler stands, as of the last frame it enlarged.
    pub fn upscaler_state(&self) -> UpscalerState {
        self.upscale.state()
    }

    /// Renders `frame` (BGRA or RGBA, not sRGB-typed) into `target`, letterboxed when the ratios differ, and submits.
    /// Resizes its own resources when a size changes.
    ///
    /// Beyond the frame limit of the settings, the last processed picture is drawn again and `frame` is ignored.
    pub fn render(&mut self, gpu: &Gpu, frame: &wgpu::Texture, target: &wgpu::Texture) -> anyhow::Result<()> {
        let started = Instant::now();
        self.collect_timings(gpu)?;
        self.follow_upscaler(gpu);
        self.frames = self.frames.wrapping_add(1);

        let frame_size = (frame.width(), frame.height());
        let rect = letterbox(frame_size, (target.width(), target.height()));
        let view = frame.create_view(&Default::default());
        let held = self.take_held(frame_size, rect, started);
        let is_new = held.is_none();

        let source = self.source_size(frame_size);
        self.wanted = self.wanted_network(source);
        let engine = if is_new { self.neural.advance(&self.passes, self.wanted) } else { None };
        let stability = match &engine {
            Some(engine) => self.stability.follow(gpu, &self.settings.neural, engine.key),
            None => 0.0,
        };
        let context = FrameContext {
            source,
            work: engine.as_ref().map_or(source, |engine| engine.key.size),
            rect,
            neural_stride: engine.as_ref().map_or(0, |engine| engine.stride),
            stability,
            seed: self.frames,
            linear_target: self.format.has_srgb_suffix(),
        };
        let mut params = Params::new(&self.settings, &context);
        if self.settings.show_stats {
            self.line.count_frame(&self.stats);
            params = params.with_text(self.line.glyphs(), target.height());
        }
        self.passes.write_params(&gpu.queue, &params);

        let mut recorder = Recorder::new(gpu, &self.passes, self.timer.as_mut());
        let mut processing = Processing {
            settings: &self.settings,
            context: &context,
            targets: &mut self.targets,
            upscale: self.upscale.as_mut(),
            stability: &mut self.stability,
        };
        let (shown, neural) = match held {
            Some(held) => (held, Ok(None)),
            None => processing.run(&mut recorder, &view, frame_size, engine),
        };

        let target_view = target.create_view(&Default::default());
        let reference = shown.original.as_ref().unwrap_or(&view);
        recorder.draw(self.passes.draw(Draw::Present), &shown.picture, reference, &target_view, &[]);
        let cpu = recorder.finish(started);

        if is_new {
            self.targets.trim();
        }
        self.held = (self.settings.enabled && self.settings.frame_limit.is_some()).then_some(shown);
        self.update_stats(source, rect.size, neural, cpu);
        Ok(())
    }

    /// Clears `target` to transparent and submits: the overlay lets what is under it show.
    pub fn clear(&self, gpu: &Gpu, target: &wgpu::Texture) {
        let view = target.create_view(&Default::default());
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("clear"),
            color_attachments: &[Some(attachment(&view, wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)))],
            ..Default::default()
        }));
        gpu.queue.submit([encoder.finish()]);
    }

    /// The picture to show again when the frame limit skips this frame.
    fn take_held(&mut self, frame: Size, rect: Rect, now: Instant) -> Option<Held> {
        let is_due = self.pacer.accepts(self.settings.frame_limit, now);
        let held = self.held.take().filter(|held| held.frame == frame && held.rect == rect);
        held.filter(|_| self.settings.enabled && !is_due)
    }

    fn follow_upscaler(&mut self, gpu: &Gpu) {
        self.retired.retain(|upscale| upscale.is_busy());
        if self.upscaler != (self.settings.upscaler, self.settings.rtx_video_quality) {
            self.create_upscaler(gpu);
        }
    }

    fn create_upscaler(&mut self, gpu: &Gpu) {
        self.upscaler = (self.settings.upscaler, self.settings.rtx_video_quality);
        let next = upscale::create(&self.settings, self.rtx_video.as_ref(), &gpu.device, &self.passes);
        let previous = std::mem::replace(&mut self.upscale, next);
        if previous.is_busy() {
            self.retired.push(previous);
        }
    }

    fn source_size(&self, frame: Size) -> Size {
        if self.settings.enabled { source_size(frame, self.settings.source_height) } else { frame }
    }

    /// `neural` is `None` for a frame that only repeats the previous one.
    fn update_stats(&mut self, source: Size, output: Size, neural: anyhow::Result<Option<Duration>>, cpu: Duration) {
        self.stats.source = source;
        self.stats.output = output;
        if self.timer.is_none() {
            self.stats.total_ms = cpu.as_secs_f32() * 1e3;
        }
        match neural {
            Ok(Some(elapsed)) => self.stats.neural_ms = elapsed.as_secs_f32() * 1e3,
            Ok(None) => {}
            Err(error) => {
                self.stats.neural_ms = 0.0;
                self.neural.give_up(&error);
            }
        }
    }

    fn wanted_network(&self, source: Size) -> Option<Key> {
        let Neural { enabled, network, intensity, work_size: limit, work_scale, .. } = self.settings.neural;
        let is_visible = self.settings.enabled && enabled && intensity > 0.0;
        is_visible.then(|| Key { network, size: work_size(source, limit, work_scale) })
    }

    fn collect_timings(&mut self, gpu: &Gpu) -> anyhow::Result<()> {
        gpu.device.poll(wgpu::PollType::Poll)?;
        let latest = self.timer.as_mut().and_then(|timer| timer.collect().pop());
        if let Some(latest) = latest {
            self.stats.total_ms = latest.total_ms;
            self.timings = latest.passes;
        }
        Ok(())
    }
}

/// Everything between the captured frame and the picture ready to present.
struct Processing<'a> {
    settings: &'a Settings,
    context: &'a FrameContext,
    targets: &'a mut Targets,
    upscale: &'a mut dyn Upscale,
    stability: &'a mut Stability,
}

impl Processing<'_> {
    /// Returns what to present, and the GPU time of the network. When it fails, the picture is the one without it.
    fn run(
        &mut self,
        recorder: &mut Recorder<'_>,
        frame: &wgpu::TextureView,
        frame_size: Size,
        engine: Option<&mut Engine>,
    ) -> (Held, anyhow::Result<Option<Duration>>) {
        let rect = self.context.rect;
        if !self.settings.enabled {
            return (
                Held { frame: frame_size, rect, picture: frame.clone(), original: None },
                Ok(Some(Duration::ZERO)),
            );
        }

        let (picture, neural) = self.process(recorder, frame, frame_size, engine);
        let original = self.keep_original(recorder, frame);
        (Held { frame: frame_size, rect, picture, original }, neural.map(Some))
    }

    fn process(
        &mut self,
        recorder: &mut Recorder<'_>,
        frame: &wgpu::TextureView,
        frame_size: Size,
        engine: Option<&mut Engine>,
    ) -> (wgpu::TextureView, anyhow::Result<Duration>) {
        let source = self.context.source;
        let detail = &self.settings.detail;
        let mut picture = frame.clone();

        if source != frame_size {
            picture = self.step(recorder, Draw::ToSource, Slot::Source, source, &picture);
        }
        if detail.denoise > 0.0 {
            picture = self.step(recorder, Draw::Denoise, Slot::Denoised, source, &picture);
        }

        let outcome = match engine {
            Some(engine) => self.enhance(recorder, &picture, engine),
            None => Ok((picture.clone(), Duration::ZERO)),
        };
        let neural = outcome.map(|(enhanced, elapsed)| {
            picture = enhanced;
            elapsed
        });

        if detail.edge_smoothing > 0.0 {
            picture = self.step(recorder, Draw::SmoothEdges, Slot::Smoothed, source, &picture);
        }
        if detail.deband > 0.0 {
            picture = self.step(recorder, Draw::Deband, Slot::Debanded, source, &picture);
        }
        (self.scale(recorder, picture, frame), neural)
    }

    /// A held picture has to be ours: the capture reuses its own textures.
    fn scale(
        &mut self,
        recorder: &mut Recorder<'_>,
        view: wgpu::TextureView,
        frame: &wgpu::TextureView,
    ) -> wgpu::TextureView {
        let (source, output) = (self.context.source, self.context.rect.size);
        let mut picture = Picture { view, size: source };

        let is_enlarging = output.0 >= source.0 && output.1 >= source.1 && output != source;
        if is_enlarging || (output == source && self.upscale.cleans_at_same_size()) {
            picture = self.upscale.record(recorder, self.targets, &picture, output);
        }

        let must_copy = self.settings.frame_limit.is_some() && picture.view == *frame;
        if picture.size == output && !must_copy {
            return picture.view;
        }
        self.step(recorder, Draw::ToScreen, Slot::Screen, output, &picture.view)
    }

    /// A held result must be compared with the frame it was made from.
    fn keep_original(&mut self, recorder: &mut Recorder<'_>, frame: &wgpu::TextureView) -> Option<wgpu::TextureView> {
        let is_needed = self.settings.compare.enabled && self.settings.frame_limit.is_some();
        is_needed.then(|| self.step(recorder, Draw::ToScreen, Slot::Original, self.context.rect.size, frame))
    }

    fn enhance(
        &mut self,
        recorder: &mut Recorder<'_>,
        picture: &wgpu::TextureView,
        engine: &mut Engine,
    ) -> anyhow::Result<(wgpu::TextureView, Duration)> {
        let neural = &self.settings.neural;
        let conditioning = conditioning(neural);
        let work = if engine.key.size == self.context.source {
            picture.clone()
        } else {
            self.step(recorder, Draw::ToWork, Slot::Work, engine.key.size, picture)
        };

        let pictures = recorder.passes().bind_pictures(recorder.device(), &work, &work);
        let mut elapsed = Duration::ZERO;
        for pass in 0..neural.passes {
            let is_first = pass == 0;
            let exchange = if is_first { Exchange::Fill } else { Exchange::FeedBack };
            recorder.compute(recorder.passes().exchange(exchange), &[&pictures, &engine.writable], engine.key.size);
            if is_first {
                self.stability.show(recorder, &pictures);
            }
            recorder.submit_and_wait()?;

            if is_first {
                self.stability.start()?;
            }
            elapsed += engine.run(&conditioning)?;
            recorder.see_other_queue();
        }

        let blended = self.targets.get(recorder.device(), Slot::Blended, self.context.source);
        match self.stability.record(recorder, &work, &engine.readable)? {
            Some(steady) => recorder.draw(recorder.passes().draw(Draw::BlendSteady), picture, &steady, &blended, &[]),
            None => {
                recorder.draw(recorder.passes().draw(Draw::Blend), picture, &work, &blended, &[&engine.readable]);
            }
        }
        Ok((blended, elapsed))
    }

    fn step(
        &mut self,
        recorder: &mut Recorder<'_>,
        draw: Draw,
        slot: Slot,
        size: Size,
        picture: &wgpu::TextureView,
    ) -> wgpu::TextureView {
        let output = self.targets.get(recorder.device(), slot, size);
        recorder.draw(recorder.passes().draw(draw), picture, picture, &output, &[]);
        output
    }
}
