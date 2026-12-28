use std::{
    ops::ControlFlow,
    path::PathBuf,
    sync::mpsc::{Receiver, Sender},
    time::{Duration, Instant},
};

use silmaril_platform::Event;
use silmaril_render::{Download, EngineState, Gpu, Renderer, Stage};
use silmaril_settings::{Block, Settings, SourceHeight};

use super::{
    fps_meter::FpsMeter, frame_pacer::FramePacer, height_finder::HeightFinder, held_frame::HeldFrame, screen::Screen,
    snapshot,
};
use crate::{
    application::live_session::{Command, LiveSession},
    domain::{
        session::{Phase, SessionStatus, StepTime, StepTimes},
        video_height::VideoHeight,
    },
    infrastructure::{model_folder::ModelFolder, rtx_video_folder::RtxVideoFolder},
};

/// Without another frame for that long, the video is taken for paused.
const LAST_FRAME: Duration = Duration::from_millis(100);
const STATUS_INTERVAL: Duration = Duration::from_millis(250);
/// After a change, the renderer waits for the sliders to rest before it loads another network. A paused video sends no
/// frame meanwhile, so the loop keeps drawing for that long.
const UNREST: Duration = Duration::from_secs(1);

/// What the user brought from NVIDIA, looked at again on request.
#[derive(Clone, Copy)]
pub struct Installed<'a> {
    pub models: &'a ModelFolder,
    pub rtx_video: &'a RtxVideoFolder,
}

impl Installed<'_> {
    fn renderer(self, gpu: &Gpu, settings: Settings, format: wgpu::TextureFormat) -> anyhow::Result<Renderer> {
        let renderer = Renderer::new(gpu, self.models.models(), settings, format)?;
        Ok(renderer.with_rtx_video(gpu, self.rtx_video.package()))
    }
}

/// The window the overlay is on.
pub struct Window {
    pub name: String,
    /// When the system tells.
    pub process: Option<u32>,
}

/// The path of every frame, from the capture to the screen. It answers to the platform events and never waits.
pub struct FrameLoop<'a> {
    gpu: &'a Gpu,
    /// Dropped before the screen: it waits for the build that would still use the device.
    renderer: Renderer,
    screen: Screen,
    settings: Settings,
    /// `None` while the settings give the height themselves.
    finder: Option<HeightFinder>,
    installed: Installed<'a>,

    held: HeldFrame,
    /// When the held frame came, until a picture is made of it.
    came_at: Option<Instant>,
    /// What the screen shows is no longer what it should.
    is_stale: bool,
    rests_at: Instant,
    is_visible: bool,
    pacer: FramePacer,
    meter: FpsMeter,

    live: &'a LiveSession,
    commands: Receiver<Command>,
    window: Window,
    status_due: Instant,
}

impl<'a> FrameLoop<'a> {
    pub fn new(
        gpu: &'a Gpu,
        screen: Screen,
        installed: Installed<'a>,
        settings: Settings,
        live: &'a LiveSession,
        commands: Receiver<Command>,
        window: Window,
    ) -> anyhow::Result<Self> {
        let finder = settings.source_height.is_automatic().then(|| HeightFinder::new(window.process));
        let renderer = installed.renderer(gpu, resolved(&settings, None), screen.format())?;

        Ok(Self {
            gpu,
            screen,
            renderer,
            installed,
            held: HeldFrame::default(),
            came_at: None,
            is_stale: false,
            rests_at: Instant::now(),
            is_visible: true,
            pacer: FramePacer::new(settings.frame_limit),
            meter: FpsMeter::default(),
            settings,
            finder,
            live,
            commands,
            window,
            status_due: Instant::now(),
        })
    }

    pub fn on_event(&mut self, event: Event<'_>) -> anyhow::Result<ControlFlow<()>> {
        if self.obey()?.is_break() {
            return Ok(ControlFlow::Break(()));
        }

        match event {
            Event::Frame(frame) => self.on_frame(frame)?,
            Event::Resized { width, height } => {
                self.screen.resize(width, height);
                self.refresh()?;
            }
            Event::Visible(is_visible) => {
                self.is_visible = is_visible;
                self.status_due = Instant::now();
                self.refresh()?;
            }
            Event::Idle if self.owes_a_picture() && self.pacer.accepts(Instant::now()) => self.refresh()?,
            Event::Idle => {}
        }
        self.follow_height();
        self.report();

        Ok(ControlFlow::Continue(()))
    }

    /// Takes the commands that are there. A slider sends more settings than there are frames: only the last ones count.
    fn obey(&mut self) -> anyhow::Result<ControlFlow<()>> {
        let mut settings = None;
        let mut has_new_models = false;
        let mut pictures = Vec::new();

        for command in self.commands.try_iter() {
            match command {
                Command::Apply(newer) => settings = Some(*newer),
                Command::ReloadModels => has_new_models = true,
                Command::SavePicture { path, done } => pictures.push((path, done)),
                Command::Stop => return Ok(ControlFlow::Break(())),
            }
        }

        if let Some(settings) = settings {
            self.apply(settings);
        }
        if has_new_models {
            self.reload_models()?;
        }
        for (path, done) in pictures {
            self.save_picture(path, done)?;
        }

        Ok(ControlFlow::Continue(()))
    }

    /// Draws the held frame once more, beside the screen.
    fn save_picture(&mut self, path: PathBuf, done: Sender<snapshot::Outcome>) -> anyhow::Result<()> {
        let Some(frame) = self.held.texture().cloned() else {
            let _ = done.send(Err("no picture of the video has come yet".to_owned()));
            return Ok(());
        };

        let canvas = snapshot::canvas(self.gpu, self.screen.size(), self.screen.format());
        self.renderer.render(self.gpu, &frame, &canvas)?;
        match Download::start(self.gpu, &canvas) {
            Ok(picture) => snapshot::save(self.gpu, picture, path, done),
            Err(error) => drop(done.send(Err(error.to_string()))),
        }

        Ok(())
    }

    fn apply(&mut self, settings: Settings) {
        self.pacer.set_limit(settings.frame_limit);
        self.finder = match self.finder.take() {
            _ if !settings.source_height.is_automatic() => None,
            None => Some(HeightFinder::new(self.window.process)),
            finder => finder,
        };
        self.settings = settings;
        self.update_renderer();
    }

    fn update_renderer(&mut self) {
        self.renderer.set_settings(resolved(&self.settings, self.found_height()));
        self.change_picture();
    }

    fn reload_models(&mut self) -> anyhow::Result<()> {
        let settings = resolved(&self.settings, self.found_height());
        self.renderer = self.installed.renderer(self.gpu, settings, self.screen.format())?;
        self.change_picture();

        Ok(())
    }

    fn change_picture(&mut self) {
        self.is_stale = true;
        self.rests_at = Instant::now() + UNREST;
    }

    fn on_frame(&mut self, frame: &wgpu::Texture) -> anyhow::Result<()> {
        self.held.keep(self.gpu, frame);
        self.came_at = Some(Instant::now());
        if !self.is_visible {
            return Ok(());
        }

        self.is_stale = true;
        if self.pacer.accepts(Instant::now()) {
            self.draw(frame)?;
        }

        Ok(())
    }

    /// A frame over the limit is not worth a turn while the video plays: the next one is about to come, and the turn it
    /// takes would make the motion uneven. It is only shown if it was the last.
    fn owes_a_picture(&self) -> bool {
        self.is_stale && self.came_at.is_none_or(|came_at| came_at.elapsed() >= LAST_FRAME)
    }

    /// Shows the held frame again, or nothing at all while the window is hidden.
    fn refresh(&mut self) -> anyhow::Result<()> {
        if !self.is_visible {
            return self.clear();
        }
        if let Some(frame) = self.held.texture().cloned() {
            self.draw(&frame)?;
        }

        Ok(())
    }

    fn clear(&mut self) -> anyhow::Result<()> {
        let (gpu, renderer) = (self.gpu, &self.renderer);
        let is_shown = self.screen.show(gpu, !renderer.is_building_network(), |target| {
            renderer.clear(gpu, target);
            Ok(())
        })?;
        self.is_stale = !is_shown;

        Ok(())
    }

    fn draw(&mut self, frame: &wgpu::Texture) -> anyhow::Result<()> {
        let (gpu, renderer) = (self.gpu, &mut self.renderer);
        let can_configure = !renderer.is_building_network();
        let is_shown = self.screen.show(gpu, can_configure, |target| renderer.render(gpu, frame, target))?;
        let is_settled = Instant::now() >= self.rests_at && !self.renderer.is_loading();
        self.is_stale = !is_shown || !is_settled || self.screen.is_resizing();

        if is_shown && self.came_at.take().is_some() {
            self.meter.count(Instant::now());
        }
        Ok(())
    }

    /// From the held frame: a paused video sends no other, and one is not enough to be sure.
    fn follow_height(&mut self) {
        let Some(finder) = &mut self.finder else { return };
        let has_changed = finder.advance(self.gpu);
        if let Some(picture) = self.held.texture().filter(|_| self.is_visible) {
            finder.sample(self.gpu, picture);
        }

        if has_changed {
            self.update_renderer();
        }
    }

    fn found_height(&self) -> Option<VideoHeight> {
        self.finder.as_ref()?.found()
    }

    fn report(&mut self) {
        let now = Instant::now();
        if now < self.status_due {
            return;
        }
        self.status_due = now + STATUS_INTERVAL;

        let stats = self.renderer.stats();
        let neural = self.renderer.neural_state();
        self.live.publish(SessionStatus {
            phase: if self.is_visible { Phase::Running } else { Phase::Hidden },
            window: self.window.name.clone(),
            fps: self.meter.rate(now),
            neural_ms: stats.neural_ms,
            total_ms: stats.total_ms,
            source: stats.source,
            video_height: self.found_height().map(|height| height.quality),
            output: stats.output,
            is_neural_loading: neural == Some(EngineState::Loading),
            neural_off: neural_off(neural),
            upscaler_off: upscaler_off(self.renderer.upscaler_state()),
            look_off: self.renderer.look_state().and_then(look_off),
            times: step_times(&self.renderer),
        });
    }
}

fn step_times(renderer: &Renderer) -> Option<StepTimes> {
    let timings = renderer.timings();
    if timings.is_empty() {
        return None;
    }

    let spent = |stage| timings.iter().filter(|timing| timing.stage == stage).map(|timing| timing.ms).sum::<f32>();
    let block_time = |block| {
        let is_with_output = block == Block::Sharpness && renderer.sharpens_in_output();
        let time = if is_with_output { StepTime::WithOutput } else { StepTime::Own(spent(Stage::Block(block))) };
        (block, time)
    };

    Some(StepTimes {
        source_ms: spent(Stage::Source),
        blocks: Block::ALL.map(block_time).to_vec(),
        output_ms: spent(Stage::Output),
    })
}

/// Why the neural pass does not run although the settings ask for it.
fn neural_off(state: Option<EngineState>) -> Option<String> {
    match state? {
        EngineState::Running | EngineState::Loading => None,
        EngineState::Unavailable(reason) => Some(reason),
    }
}

/// Why FSR 1 stands in for the upscaler the settings ask for.
fn upscaler_off(state: EngineState) -> Option<String> {
    match state {
        EngineState::Running => None,
        EngineState::Loading => Some("it is loading".to_owned()),
        EngineState::Unavailable(reason) => Some(reason),
    }
}

/// Why the look the settings ask for is not applied.
fn look_off(state: EngineState) -> Option<String> {
    match state {
        EngineState::Running | EngineState::Loading => None,
        EngineState::Unavailable(reason) => Some(reason),
    }
}

/// What the renderer is asked: the loop finds the height of the video in its place.
fn resolved(settings: &Settings, found: Option<VideoHeight>) -> Settings {
    let lines = settings.source_height.lines(found.map(|height| height.lines));
    let source_height = lines.map_or(SourceHeight::Capture, SourceHeight::Lines);

    Settings { source_height, ..settings.clone() }
}
