use std::time::{Duration, Instant};

use silmaril_neural::model::Model;
use silmaril_settings::{Block, Settings, Upscaler, VideoQuality};
use silmaril_vsr::Package;

use crate::anime4k::{Loader, RESTORE};
use crate::gpu::Gpu;
use crate::layout::{Rect, Size, letterbox, source_size, work_size};
use crate::neural::{Engine, Key, NeuralStage, NeuralState, conditioning};
use crate::pacer::Pacer;
use crate::params::{FrameContext, Params};
use crate::passes::{Draw, Exchange, Passes};
use crate::plan::Plan;
use crate::recorder::{Recorder, attachment};
use crate::stability::Stability;
use crate::targets::{Slot, Targets};
use crate::text::StatsLine;
use crate::timer::{Stage, Timer, Timing};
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
    /// Made when it is first used, and dropped once it is turned off.
    restore: Option<Loader>,
    neural: NeuralStage,
    stability: Stability,
    wanted: Option<Key>,
    timer: Option<Timer>,
    timings: Vec<Timing>,
    stats: Stats,
    in_present: Vec<Block>,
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
            restore: None,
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
            in_present: Vec::new(),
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

    /// Time of each pass and engine of the last frame whose timings came back. Empty when the GPU has no timestamps.
    pub fn timings(&self) -> &[Timing] {
        &self.timings
    }

    /// The blocks the final draw does on its way, which have no time of their own.
    pub fn blocks_in_output(&self) -> &[Block] {
        &self.in_present
    }

    /// Where the neural pass stands, as of the last rendered frame.
    pub fn neural_state(&self) -> NeuralState {
        self.neural.state(self.wanted)
    }

    /// Where the upscaler stands, as of the last frame it enlarged.
    pub fn upscaler_state(&self) -> UpscalerState {
        self.upscale.state()
    }

    /// Whether something the settings ask for is still loading: the same frame will look different once it is there.
    pub fn is_loading(&self) -> bool {
        self.neural_state() == NeuralState::Building
            || self.upscaler_state() == UpscalerState::Loading
            || self.restore.as_ref().is_some_and(|restore| restore.state() == UpscalerState::Loading)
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
        let plan = Plan::new(&self.settings, source, rect.size);
        self.follow_restore(gpu, &plan);
        self.wanted = self.wanted_network(&plan);
        let engine = if is_new { self.neural.advance(&self.passes, self.wanted) } else { None };
        let stability = match &engine {
            Some(engine) => self.stability.follow(gpu, &self.settings.neural, engine.key),
            None => 0.0,
        };
        let context = FrameContext {
            plan: &plan,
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
            restore: self.restore.as_mut(),
            stability: &mut self.stability,
        };
        let (shown, neural) = match held {
            Some(held) => (held, Ok(None)),
            None => processing.run(&mut recorder, &view, frame_size, engine),
        };

        let target_view = target.create_view(&Default::default());
        let reference = shown.original.as_ref().unwrap_or(&view);
        recorder.enter(Stage::Output);
        recorder.draw(self.passes.draw(Draw::Present), &shown.picture, reference, &target_view, &[]);
        let cpu = recorder.finish(started);

        if is_new {
            self.targets.trim();
        }
        self.held = (self.settings.enabled && self.settings.frame_limit.is_some()).then_some(shown);
        self.update_stats(source, plan.output, neural, cpu);
        self.in_present = plan.in_present;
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

    fn follow_restore(&mut self, gpu: &Gpu, plan: &Plan) {
        if plan.size_at(Block::Restore).is_none() {
            self.restore.take_if(|restore| !restore.is_busy());
        } else if self.restore.is_none() {
            self.restore = Some(Loader::new(&gpu.device, &RESTORE));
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
        if self.settings.enabled { source_size(frame, self.settings.source_height.lines(None)) } else { frame }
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

    fn wanted_network(&self, plan: &Plan) -> Option<Key> {
        let neural = &self.settings.neural;
        let picture = plan.size_at(Block::Neural)?;
        Some(Key { network: neural.network, size: work_size(picture, neural.size_limit, neural.work_scale) })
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
    context: &'a FrameContext<'a>,
    targets: &'a mut Targets,
    upscale: &'a mut dyn Upscale,
    restore: Option<&'a mut Loader>,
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
        mut engine: Option<&mut Engine>,
    ) -> (wgpu::TextureView, anyhow::Result<Duration>) {
        let Plan { steps, output, .. } = self.context.plan;
        let source = self.context.source;
        let mut picture = Picture { view: frame.clone(), size: source };
        let mut neural = Ok(Duration::ZERO);

        if source != frame_size {
            picture = self.step(recorder, Draw::ToSource, Slot::Source, source, &picture);
        }
        for (block, _) in steps {
            recorder.enter(Stage::Block(*block));
            picture = match block {
                Block::Denoise => self.filter(recorder, Draw::Denoise, Slot::Denoised, &picture),
                Block::Restore => match self.restore.as_mut().and_then(|loader| loader.network()) {
                    Some(network) => network.record(recorder, &picture),
                    None => picture,
                },
                Block::Neural => match engine.take().map(|engine| self.enhance(recorder, &picture, engine)) {
                    Some(Ok((enhanced, elapsed))) => {
                        neural = Ok(elapsed);
                        enhanced
                    }
                    Some(Err(error)) => {
                        neural = Err(error);
                        picture
                    }
                    None => picture,
                },
                Block::Deband => self.filter(recorder, Draw::Deband, Slot::Debanded, &picture),
                Block::Upscale => self.scale(recorder, picture, *output),
                Block::Sharpness => self.filter(recorder, Draw::Sharpness, Slot::Sharpened, &picture),
                Block::Color => self.filter(recorder, Draw::Color, Slot::Graded, &picture),
            };
        }

        // A held picture has to be ours: the capture reuses its own textures.
        recorder.enter(Stage::Output);
        if self.settings.frame_limit.is_some() && picture.view == *frame {
            picture = self.step(recorder, Draw::ToOutput, Slot::Resized, *output, &picture);
        }
        (picture.view, neural)
    }

    fn scale(&mut self, recorder: &mut Recorder<'_>, mut picture: Picture, output: Size) -> Picture {
        let source = picture.size;
        let is_enlarging = output.0 >= source.0 && output.1 >= source.1 && output != source;
        if is_enlarging || (output == source && self.upscale.cleans_at_same_size()) {
            picture = self.upscale.record(recorder, self.targets, &picture, output);
        }

        if picture.size == output {
            return picture;
        }
        self.step(recorder, Draw::ToOutput, Slot::Resized, output, &picture)
    }

    /// A held result must be compared with the frame it was made from.
    fn keep_original(&mut self, recorder: &mut Recorder<'_>, frame: &wgpu::TextureView) -> Option<wgpu::TextureView> {
        let is_needed = self.settings.compare.enabled && self.settings.frame_limit.is_some();
        is_needed.then(|| {
            let shown = self.targets.get(recorder.device(), Slot::Original, self.context.rect.size);
            recorder.draw(recorder.passes().draw(Draw::ToScreen), frame, frame, &shown, &[]);
            shown
        })
    }

    fn enhance(
        &mut self,
        recorder: &mut Recorder<'_>,
        picture: &Picture,
        engine: &mut Engine,
    ) -> anyhow::Result<(Picture, Duration)> {
        let neural = &self.settings.neural;
        let conditioning = conditioning(neural);
        let work = if engine.key.size == picture.size {
            picture.view.clone()
        } else {
            self.step(recorder, Draw::ToWork, Slot::Work, engine.key.size, picture).view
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
            let run = engine.run(&conditioning)?;
            recorder.add_engine_time("network", run);
            elapsed += run;
            recorder.see_other_queue();
        }

        let blended = self.targets.get(recorder.device(), Slot::Blended, picture.size);
        match self.stability.record(recorder, &work, &engine.readable)? {
            Some(steady) => {
                recorder.draw(recorder.passes().draw(Draw::BlendSteady), &picture.view, &steady, &blended, &[])
            }
            None => {
                recorder.draw(recorder.passes().draw(Draw::Blend), &picture.view, &work, &blended, &[&engine.readable]);
            }
        }
        Ok((Picture { view: blended, size: picture.size }, elapsed))
    }

    /// A pass that keeps the size of the picture.
    fn filter(&mut self, recorder: &mut Recorder<'_>, draw: Draw, slot: Slot, picture: &Picture) -> Picture {
        self.step(recorder, draw, slot, picture.size, picture)
    }

    fn step(&mut self, recorder: &mut Recorder<'_>, draw: Draw, slot: Slot, size: Size, picture: &Picture) -> Picture {
        let view = self.targets.get(recorder.device(), slot, size);
        recorder.draw(recorder.passes().draw(draw), &picture.view, &picture.view, &view, &[]);
        Picture { view, size }
    }
}
