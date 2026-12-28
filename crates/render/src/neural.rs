//! Life of the network: built on a worker thread, replaced when the settings ask for another one, skipped meanwhile.

use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::{Context, anyhow};
use silmaril_neural::model::{Model, Network};
use silmaril_neural::{Conditioning, NeuralPass, VulkanHandles};
use silmaril_settings::{Neural, Style};

use crate::gpu::{Gpu, interop};
use crate::layout::Size;
use crate::passes::Passes;

/// A slider being dragged asks for a new size at every step: only the one it stops on is worth seconds of build.
const SETTLE: Duration = Duration::from_millis(300);

/// Fixed, or the grain the network draws would boil from one frame to the next.
const SEED: u32 = 0;

/// Where the neural pass stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NeuralState {
    /// The settings do not ask for it.
    Off,
    /// Being built; frames are rendered without it.
    Building,
    Running,
    /// It cannot run, and why.
    Unavailable(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Key {
    pub network: Network,
    pub size: Size,
}

pub(crate) fn conditioning(settings: &Neural) -> Conditioning {
    Conditioning {
        local_tone: settings.local_tone,
        local_structure: settings.local_structure,
        skin_structure: settings.skin_structure,
        style: match settings.style {
            Style::Standard => 0,
            Style::Bold => 1,
            Style::Cool => 2,
        },
    }
}

type Build = JoinHandle<anyhow::Result<NeuralPass>>;

pub(crate) struct NeuralStage {
    models: Vec<Model>,
    access: Result<VulkanHandles, String>,
    engine: Option<Engine>,
    build: Option<(Key, Build)>,
    failure: Option<(Key, String)>,
    pending: Option<(Key, Instant)>,
    device: wgpu::Device,
}

impl NeuralStage {
    pub fn new(gpu: &Gpu, models: Vec<Model>) -> Self {
        let access = match &gpu.neural_unavailable {
            Some(reason) => Err(reason.clone()),
            None => {
                interop::neural_handles(&gpu.device).ok_or_else(|| "the GPU is not driven through Vulkan".to_owned())
            }
        };
        Self { models, access, engine: None, build: None, failure: None, pending: None, device: gpu.device.clone() }
    }

    /// Moves towards the network the settings ask for, and returns the one to run on this frame. While a slider moves,
    /// that is still the previous one: it works at its own size, whatever the source.
    pub fn advance(&mut self, passes: &Passes, wanted: Option<Key>) -> Option<&mut Engine> {
        self.collect_build(passes, wanted);
        let wanted = wanted?;
        if self.should_build(wanted) {
            self.start_build(wanted);
        }
        self.engine.as_mut()
    }

    pub fn state(&self, wanted: Option<Key>) -> NeuralState {
        let Some(wanted) = wanted else { return NeuralState::Off };
        if let Err(reason) = &self.access {
            return NeuralState::Unavailable(reason.clone());
        }
        match (&self.engine, &self.failure) {
            (Some(_), _) => NeuralState::Running,
            (None, Some((key, reason))) if *key == wanted => NeuralState::Unavailable(reason.clone()),
            _ => NeuralState::Building,
        }
    }

    /// Stops running a network that failed on a frame.
    pub fn give_up(&mut self, error: &anyhow::Error) {
        log::error!("the neural pass failed: {error:#}");
        if let Some(engine) = self.engine.take() {
            self.failure = Some((engine.key, format!("{error:#}")));
        }
    }

    fn should_build(&mut self, wanted: Key) -> bool {
        let is_current = self.engine.as_ref().is_some_and(|engine| engine.key == wanted);
        let has_failed = self.failure.as_ref().is_some_and(|(key, _)| *key == wanted);
        if is_current || has_failed || self.build.is_some() || self.access.is_err() {
            self.pending = None;
            return false;
        }

        match self.pending {
            Some((key, since)) if key == wanted => since.elapsed() >= SETTLE,
            _ => {
                self.pending = Some((wanted, Instant::now()));
                self.engine.is_none()
            }
        }
    }

    /// The previous network goes first: two of them would not fit in the memory of every card.
    fn start_build(&mut self, key: Key) {
        self.pending = None;
        self.failure = None;
        self.engine = None;

        match self.spawn_build(key) {
            Ok(build) => self.build = Some((key, build)),
            Err(error) => self.fail(key, &error),
        }
    }

    fn spawn_build(&self, key: Key) -> anyhow::Result<Build> {
        let handles = self.access.clone().map_err(|reason| anyhow!(reason))?;
        let model = self
            .models
            .iter()
            .find(|model| model.network == key.network)
            .with_context(|| format!("the {:?} network is not imported", key.network))?
            .clone();
        let device = self.device.clone();

        let build = move || {
            let started = Instant::now();
            // SAFETY: the handles come from `device`, opened with the features of the engine and kept alive by this
            // clone, then by the stage. Its queue is reserved to the engine and only one pass exists at a time.
            let pass = unsafe { NeuralPass::new(handles, &model, key.size.0, key.size.1) };
            drop(device);
            log::info!("{key:?} built in {:.1} s", started.elapsed().as_secs_f32());
            pass
        };
        Ok(std::thread::Builder::new().name("neural build".to_owned()).spawn(build)?)
    }

    fn collect_build(&mut self, passes: &Passes, wanted: Option<Key>) {
        let Some((key, build)) = self.build.take_if(|(_, build)| build.is_finished()) else { return };
        let pass = build.join().unwrap_or_else(|_| Err(anyhow!("the build of the network crashed")));
        let is_stale = wanted.is_some_and(|wanted| wanted != key);

        match pass.and_then(|pass| Engine::new(&self.device, passes, pass, key)) {
            Ok(engine) if !is_stale => self.engine = Some(engine),
            Ok(_) => {}
            Err(error) => self.fail(key, &error),
        }
    }

    fn fail(&mut self, key: Key, error: &anyhow::Error) {
        log::error!("no neural pass for {key:?}: {error:#}");
        self.failure = Some((key, format!("{error:#}")));
    }
}

impl Drop for NeuralStage {
    fn drop(&mut self) {
        if let Some((_, build)) = self.build.take() {
            drop(build.join());
        }
    }
}

/// A network ready to run and its buffers, as seen by wgpu. The buffers belong to the pass, so they are declared, and
/// dropped, before it.
pub(crate) struct Engine {
    pub key: Key,
    pub stride: u32,
    pub writable: wgpu::BindGroup,
    pub readable: wgpu::BindGroup,
    _buffers: (wgpu::Buffer, wgpu::Buffer),
    pass: NeuralPass,
    device: wgpu::Device,
}

impl Engine {
    fn new(device: &wgpu::Device, passes: &Passes, pass: NeuralPass, key: Key) -> anyhow::Result<Self> {
        let (input, output) = interop::import_neural_buffers(device, &pass, key.size)?;
        let (writable, readable) = passes.bind_field(device, &input, &output);
        let stride = pass.full_size().0;
        Ok(Self { key, stride, writable, readable, _buffers: (input, output), pass, device: device.clone() })
    }

    /// Runs the network on what the input holds, waits for it and returns its GPU time. The frame work writing that input must be over.
    pub fn run(&mut self, conditioning: &Conditioning) -> anyhow::Result<Duration> {
        // SAFETY: the engine has its own queue, and no build is running on it while an engine exists.
        unsafe { self.pass.run(conditioning, SEED) }?;
        Ok(self.pass.gpu_time())
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        // The last frames may still read the buffers the pass is about to free.
        if let Err(error) = self.device.poll(wgpu::PollType::wait_indefinitely()) {
            log::error!("the GPU did not finish before the network was dropped: {error}");
        }
    }
}
