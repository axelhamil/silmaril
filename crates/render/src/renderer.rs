use std::time::{Duration, Instant};

use silmaril_neural::model::Model;
use silmaril_settings::{Block, Settings, Upscaler, VideoQuality};
use silmaril_vsr::Package;

use crate::anime4k::{Loader, RESTORE};
use crate::engine::EngineState;
use crate::gpu::Gpu;
use crate::grade::{Grading, has_grade};
use crate::layout::{Size, letterbox, source_size, work_size};
use crate::light::Light;
use crate::local::LocalContrast;
use crate::neural::{Key, NeuralStage};
use crate::params::{FrameContext, Params};
use crate::passes::{Draw, Passes};
use crate::plan::Plan;
use crate::processing::Processing;
use crate::recorder::{Recorder, attachment};
use crate::split::Split;
use crate::stability::Stability;
use crate::targets::Targets;
use crate::text::StatsLine;
use crate::timer::{Stage, Timer, Timing};
use crate::upscale::{self, Picture, Upscale};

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
    /// Whether the last frame gave it something to do.
    is_upscaling: bool,
    /// Replaced while they were loading: dropped once they have finished, so that no frame waits.
    retired: Vec<Box<dyn Upscale>>,
    /// Made when it is first used, and dropped once it is turned off.
    restore: Option<Loader>,
    neural: NeuralStage,
    stability: Stability,
    split: Split,
    local: LocalContrast,
    /// Made when a setting first needs it, and dropped with the last one.
    grading: Option<Grading>,
    /// Made when a setting first depends on it.
    light: Option<Light>,
    wanted: Option<Key>,
    timer: Option<Timer>,
    timings: Vec<Timing>,
    stats: Stats,
    in_present: Vec<Block>,
    line: StatsLine,
    frames: u32,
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
            is_upscaling: true,
            retired: Vec::new(),
            restore: None,
            stability: Stability::new(&gpu.device, &passes),
            split: Split::default(),
            local: LocalContrast::default(),
            grading: None,
            light: None,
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

    /// Where the network stands, as of the last rendered frame. `None` when the settings do not ask for it.
    pub fn neural_state(&self) -> Option<EngineState> {
        self.neural.state(self.wanted)
    }

    /// Where the upscaler stands, as of the last frame it enlarged. FSR 1 stands in whenever it does not run.
    pub fn upscaler_state(&self) -> EngineState {
        match self.upscale.state() {
            // Only a frame it works on ends its load.
            EngineState::Loading if !self.is_upscaling => EngineState::Running,
            state => state,
        }
    }

    /// Where the look of the file stands. The picture goes without it until it runs. `None` when none is asked for.
    pub fn look_state(&self) -> Option<EngineState> {
        self.grading.as_ref()?.look_state()
    }

    /// Whether something the settings ask for is still loading: the same frame will look different once it is there.
    pub fn is_loading(&self) -> bool {
        let restore = self.restore.as_ref().map(Loader::state);

        [self.neural_state(), Some(self.upscaler_state()), restore, self.look_state()]
            .contains(&Some(EngineState::Loading))
    }

    /// Whether another thread submits to the device, on a queue of its own.
    pub fn is_building_network(&self) -> bool {
        self.neural.is_building()
    }

    /// Renders `frame` (BGRA or RGBA, not sRGB-typed) into `target`, letterboxed when the ratios differ, and submits.
    /// Resizes its own resources when a size changes.
    ///
    /// The frame limit of the settings is for the caller: every frame given here is drawn.
    pub fn render(&mut self, gpu: &Gpu, frame: &wgpu::Texture, target: &wgpu::Texture) -> anyhow::Result<()> {
        let started = Instant::now();
        let view = frame.create_view(&Default::default());
        let frame_size = (frame.width(), frame.height());
        let rect = letterbox(frame_size, (target.width(), target.height()));
        let source = self.source_size(frame_size);
        let plan = Plan::new(&self.settings, source, rect.size);

        self.collect_timings(gpu)?;
        self.follow_upscaler(gpu);
        self.follow_restore(gpu, &plan);
        self.is_upscaling = plan.size_at(Block::Upscale).is_some_and(|size| self.upscale.has_work(size, plan.output));
        self.wanted = self.wanted_network(&plan);
        self.frames = self.frames.wrapping_add(1);
        self.split.follow(&self.settings.change);
        self.local.follow(&self.settings.local);
        self.follow_grading(gpu);
        let scene = self.follow_light(gpu, &plan);

        let engine = self.neural.advance(&self.passes, self.wanted);
        let stability = match &engine {
            Some(engine) => self.stability.follow(gpu, &self.settings, engine.key),
            None => 0.0,
        };
        let context = FrameContext {
            plan: &plan,
            source,
            work: engine.as_ref().map_or(source, |engine| engine.key.size),
            rect,
            neural_stride: engine.as_ref().map_or(0, |engine| engine.stride),
            stability,
            scene_gain: scene_gain(self.settings.change.dark_scenes, scene),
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
        if let Some(light) = &mut self.light {
            light.record(&mut recorder, &view);
        }
        let mut processing = Processing {
            settings: &self.settings,
            plan: &plan,
            targets: &mut self.targets,
            upscale: self.upscale.as_mut(),
            restore: self.restore.as_mut(),
            stability: &mut self.stability,
            split: &mut self.split,
            local: &mut self.local,
            grading: self.grading.as_ref(),
        };
        let captured = Picture { view: view.clone(), size: frame_size };
        let (picture, neural) = processing.run(&mut recorder, captured, source, engine);

        let target_view = target.create_view(&Default::default());
        recorder.enter(Stage::Output);
        recorder.draw(self.passes.draw(Draw::Present), &picture, &view, &target_view, &[]);
        let cpu = recorder.finish(started);
        if let Some(light) = &mut self.light {
            light.submitted();
        }

        self.targets.trim();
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

    fn follow_grading(&mut self, gpu: &Gpu) {
        if !self.settings.enabled || !has_grade(&self.settings) {
            self.grading = None;
            return;
        }

        let grading = self.grading.get_or_insert_with(|| Grading::new(&gpu.device, &self.passes));
        grading.follow(&gpu.device, &self.settings);
    }

    /// The light of the scene, once known, when a setting depends on it.
    fn follow_light(&mut self, gpu: &Gpu, plan: &Plan) -> Option<f32> {
        if self.settings.change.dark_scenes == 0.0 || plan.size_at(Block::Neural).is_none() {
            self.light = None;
            return None;
        }

        self.light.get_or_insert_with(|| Light::new(&gpu.device, &self.passes)).follow()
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

    fn update_stats(&mut self, source: Size, output: Size, neural: anyhow::Result<Duration>, cpu: Duration) {
        self.stats.source = source;
        self.stats.output = output;
        if self.timer.is_none() {
            self.stats.total_ms = cpu.as_secs_f32() * 1e3;
        }
        match neural {
            Ok(elapsed) => self.stats.neural_ms = elapsed.as_secs_f32() * 1e3,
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

/// How much stronger the network gets in a scene of that light. A scene is dark under 10 %, and lit above 40 %.
fn scene_gain(strength: f32, light: Option<f32>) -> f32 {
    let darkness = light.map_or(0.0, |light| ((0.4 - light) / 0.3).clamp(0.0, 1.0));
    1.0 + strength * darkness
}
