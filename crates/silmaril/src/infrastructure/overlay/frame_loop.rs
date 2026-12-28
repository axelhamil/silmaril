use std::{
    ops::ControlFlow,
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};

use silmaril_platform::Event;
use silmaril_render::{Gpu, NeuralState, Renderer, Stage, UpscalerState};
use silmaril_settings::{Block, Settings};

use super::{fps_meter::FpsMeter, frame_pacer::FramePacer, held_frame::HeldFrame, screen::Screen};
use crate::{
    application::live_session::{Command, LiveSession},
    domain::session::{Phase, SessionStatus, StepTime, StepTimes},
    infrastructure::{model_folder::ModelFolder, rtx_video_folder::RtxVideoFolder},
};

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
    fn renderer(self, gpu: &Gpu, settings: &Settings, format: wgpu::TextureFormat) -> anyhow::Result<Renderer> {
        let renderer = Renderer::new(gpu, self.models.models(), without_limit(settings), format)?;
        Ok(renderer.with_rtx_video(gpu, self.rtx_video.package()))
    }
}

/// The path of every frame, from the capture to the screen. It answers to the platform events and never waits.
pub struct FrameLoop<'a> {
    gpu: &'a Gpu,
    screen: Screen,
    renderer: Renderer,
    settings: Settings,
    installed: Installed<'a>,

    held: HeldFrame,
    /// What the screen shows is no longer what it should.
    is_stale: bool,
    rests_at: Instant,
    is_visible: bool,
    pacer: FramePacer,
    meter: FpsMeter,

    live: &'a LiveSession,
    commands: Receiver<Command>,
    window: String,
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
        window: String,
    ) -> anyhow::Result<Self> {
        let renderer = installed.renderer(gpu, &settings, screen.format())?;

        Ok(Self {
            gpu,
            screen,
            renderer,
            installed,
            held: HeldFrame::default(),
            is_stale: false,
            rests_at: Instant::now(),
            is_visible: true,
            pacer: FramePacer::new(settings.frame_limit),
            meter: FpsMeter::default(),
            settings,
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
                self.screen.resize(self.gpu, width, height);
                self.refresh()?;
            }
            Event::Visible(is_visible) => {
                self.is_visible = is_visible;
                self.status_due = Instant::now();
                self.refresh()?;
            }
            Event::Idle if self.is_stale && self.pacer.accepts(Instant::now()) => self.refresh()?,
            Event::Idle => {}
        }
        self.report();

        Ok(ControlFlow::Continue(()))
    }

    /// Takes the commands that are there. A slider sends more settings than there are frames: only the last ones count.
    fn obey(&mut self) -> anyhow::Result<ControlFlow<()>> {
        let mut settings = None;
        let mut has_new_models = false;

        for command in self.commands.try_iter() {
            match command {
                Command::Apply(newer) => settings = Some(newer),
                Command::ReloadModels => has_new_models = true,
                Command::Stop => return Ok(ControlFlow::Break(())),
            }
        }

        if let Some(settings) = settings {
            self.apply(settings);
        }
        if has_new_models {
            self.reload_models()?;
        }

        Ok(ControlFlow::Continue(()))
    }

    fn apply(&mut self, settings: Settings) {
        self.pacer.set_limit(settings.frame_limit);
        self.renderer.set_settings(without_limit(&settings));
        self.settings = settings;
        self.change_picture();
    }

    fn reload_models(&mut self) -> anyhow::Result<()> {
        self.renderer = self.installed.renderer(self.gpu, &self.settings, self.screen.format())?;
        self.change_picture();

        Ok(())
    }

    fn change_picture(&mut self) {
        self.is_stale = true;
        self.rests_at = Instant::now() + UNREST;
    }

    fn on_frame(&mut self, frame: &wgpu::Texture) -> anyhow::Result<()> {
        self.held.keep(self.gpu, frame);
        if !self.is_visible {
            return Ok(());
        }

        let now = Instant::now();
        self.is_stale = true;
        if self.pacer.accepts(now) && self.draw(frame)? {
            self.meter.count(now);
        }

        Ok(())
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
        let is_shown = self.screen.show(gpu, |target| {
            renderer.clear(gpu, target);
            Ok(())
        })?;
        self.is_stale = !is_shown;

        Ok(())
    }

    fn draw(&mut self, frame: &wgpu::Texture) -> anyhow::Result<bool> {
        let (gpu, renderer) = (self.gpu, &mut self.renderer);
        let is_shown = self.screen.show(gpu, |target| renderer.render(gpu, frame, target))?;
        let is_loading = self.renderer.neural_state() == NeuralState::Building
            || self.renderer.upscaler_state() == UpscalerState::Loading;
        let is_settled = Instant::now() >= self.rests_at && !is_loading;
        self.is_stale = !is_shown || !is_settled;

        Ok(is_shown)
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
            window: self.window.clone(),
            fps: self.meter.rate(now),
            neural_ms: stats.neural_ms,
            total_ms: stats.total_ms,
            source: stats.source,
            output: stats.output,
            is_neural_loading: neural == NeuralState::Building,
            neural_off: neural_off(neural),
            upscaler_off: upscaler_off(self.renderer.upscaler_state()),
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
        let is_with_output = renderer.blocks_in_output().contains(&block);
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
fn neural_off(state: NeuralState) -> Option<String> {
    match state {
        NeuralState::Off | NeuralState::Running | NeuralState::Building => None,
        NeuralState::Unavailable(reason) => Some(reason),
    }
}

/// Why FSR 1 stands in for the upscaler the settings ask for.
fn upscaler_off(state: UpscalerState) -> Option<String> {
    match state {
        UpscalerState::Running => None,
        UpscalerState::Loading => Some("it is loading".to_owned()),
        UpscalerState::Unavailable(reason) => Some(reason),
    }
}

/// The loop applies the limit itself: a frame over it is not even drawn, where the renderer would draw the last one
/// again.
fn without_limit(settings: &Settings) -> Settings {
    Settings { frame_limit: None, ..settings.clone() }
}
