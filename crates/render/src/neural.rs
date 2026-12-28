//! Life of the network: built on a worker thread, replaced when the settings ask for another one, skipped meanwhile.

use std::time::{Duration, Instant};

use anyhow::{Context, anyhow};
use silmaril_neural::model::{Model, Network};
use silmaril_neural::{Conditioning, NeuralPass, VulkanHandles};
use silmaril_settings::{Settings, Style};

use crate::engine::{BackgroundLoad, EngineState, take_video_memory, wait_for_last_frames};
use crate::gpu::{Gpu, interop};
use crate::layout::Size;
use crate::passes::Passes;
use crate::recorder::Recorder;
use crate::settling::Settling;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Key {
    pub network: Network,
    pub size: Size,
}

/// What the first pass of the network is asked for, then the others.
pub(crate) fn conditionings(settings: &Settings) -> [Conditioning; 2] {
    let Settings { neural, repeat, .. } = settings;
    let first = conditioning(neural.style, [neural.light, neural.texture, neural.skin_texture]);
    let own = conditioning(repeat.style, [repeat.light, repeat.texture, repeat.skin_texture]);

    [first, if repeat.custom { own } else { first }]
}

fn conditioning(style: Style, [local_tone, local_structure, skin_structure]: [f32; 3]) -> Conditioning {
    let style = match style {
        Style::Standard => 0,
        Style::Bold => 1,
        Style::Cool => 2,
    };
    Conditioning { local_tone, local_structure, skin_structure, style }
}

pub(crate) struct NeuralStage {
    models: Vec<Model>,
    access: Result<VulkanHandles, String>,
    engine: Option<Engine>,
    build: Option<(Key, BackgroundLoad<NeuralPass>)>,
    failure: Option<(Key, String)>,
    settling: Settling<Key>,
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
        Self {
            models,
            access,
            engine: None,
            build: None,
            failure: None,
            settling: Settling::default(),
            device: gpu.device.clone(),
        }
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

    /// `None` when the settings do not ask for it.
    pub fn state(&self, wanted: Option<Key>) -> Option<EngineState> {
        let wanted = wanted?;
        if let Err(reason) = &self.access {
            return Some(EngineState::Unavailable(reason.clone()));
        }

        Some(match (&self.engine, &self.failure) {
            (Some(_), _) => EngineState::Running,
            (None, Some((key, reason))) if *key == wanted => EngineState::Unavailable(reason.clone()),
            _ => EngineState::Loading,
        })
    }

    pub fn is_building(&self) -> bool {
        self.build.as_ref().is_some_and(|(_, build)| build.is_busy())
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
            self.settling.stop();
            return false;
        }

        self.settling.has_settled(wanted, Instant::now()) || self.engine.is_none()
    }

    /// The previous network goes first: two of them would not fit in the memory of every card.
    fn start_build(&mut self, key: Key) {
        self.settling.stop();
        self.failure = None;
        self.engine = None;

        match self.spawn_build(key) {
            Ok(build) => self.build = Some((key, build)),
            Err(error) => self.fail(key, &error),
        }
    }

    fn spawn_build(&self, key: Key) -> anyhow::Result<BackgroundLoad<NeuralPass>> {
        let handles = self.access.clone().map_err(|reason| anyhow!(reason))?;
        let model = self
            .models
            .iter()
            .find(|model| model.network == key.network)
            .with_context(|| format!("the {:?} network is not imported", key.network))?
            .clone();
        let device = self.device.clone();

        let build = move || {
            let _alone = take_video_memory();
            let started = Instant::now();
            // SAFETY: the handles come from `device`, opened with the features of the engine and kept alive by this
            // clone, then by the stage. Its queue is reserved to the engine and only one pass exists at a time.
            let pass = unsafe { NeuralPass::new(handles, &model, key.size.0, key.size.1) };
            drop(device);
            log::info!("{key:?} built in {:.1} s", started.elapsed().as_secs_f32());
            pass
        };
        BackgroundLoad::start("neural build", build)
    }

    fn collect_build(&mut self, passes: &Passes, wanted: Option<Key>) {
        let Some((key, build)) = &mut self.build else { return };
        let key = *key;
        let Some(pass) = build.take() else { return };
        self.build = None;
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

/// A network ready to run and its buffers, as seen by wgpu. The buffers belong to the pass, so they are declared, and
/// dropped, before it.
pub(crate) struct Engine {
    pub key: Key,
    pub stride: u32,
    pub writable: wgpu::BindGroup,
    pub readable: wgpu::BindGroup,
    /// Where the network reads its previous result, moved to where things are now.
    pub history: wgpu::Buffer,
    /// Whether it holds one.
    pub has_history: bool,
    /// See [`NeuralPass::blend_scale`].
    pub blend_scale: f32,
    _buffers: (wgpu::Buffer, wgpu::Buffer),
    pass: NeuralPass,
    device: wgpu::Device,
}

impl Engine {
    fn new(device: &wgpu::Device, passes: &Passes, pass: NeuralPass, key: Key) -> anyhow::Result<Self> {
        let [input, history, output] = interop::import_neural_buffers(device, &pass, key.size)?;
        let (writable, readable) = passes.bind_field(device, &input, &output);
        let stride = pass.full_size().0;
        Ok(Self {
            key,
            stride,
            writable,
            readable,
            history,
            has_history: false,
            blend_scale: pass.blend_scale(),
            _buffers: (input, output),
            pass,
            device: device.clone(),
        })
    }

    /// Takes its previous result away from the network.
    pub fn forget(&mut self, recorder: &mut Recorder<'_>) -> anyhow::Result<()> {
        if !std::mem::take(&mut self.has_history) {
            return Ok(());
        }
        recorder.encoder().clear_buffer(&self.history, 0, None);
        recorder.submit_and_wait()
    }

    /// Runs the network on what the input holds, waits for it and returns its GPU time. The commands that write that
    /// input must be over.
    pub fn run(&mut self, conditioning: &Conditioning, seed: u32) -> anyhow::Result<Duration> {
        // SAFETY: the engine has its own queue, and no build is running on it while an engine exists.
        unsafe { self.pass.run(conditioning, seed) }?;
        Ok(self.pass.gpu_time())
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        wait_for_last_frames(&self.device, "the network");
    }
}
