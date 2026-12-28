//! Stability over time, or the detail the network adds would shimmer: either the network follows its own past, or what
//! it changes goes through temporal antialiasing, along the motion of the picture. Everything works at the size of the
//! network, wherever the picture comes from.

use silmaril_neural::Conditioning;
use silmaril_settings::{MotionSearch, Neural, Settings, StabilityMethod};

use super::cut::CutDetector;
use super::gpu::Gpu;
use super::motion::{Motion, MotionPasses};
use super::neural::{Engine, Key, conditionings};
use super::passes::{
    ComputePass, DrawPass, Passes, bind_buffers, bind_picture, buffers_layout, picture_layout, shader,
};
use super::recorder::Recorder;
use super::targets::{WORKING_FORMAT, create_view};
use crate::domain::layout::Size;

const KEPT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// At 1 the history would never let the present in.
const LONGEST_MEMORY: f32 = 0.95;

pub(crate) struct Stability {
    motion: MotionPasses,
    cut: CutDetector,
    recall: ComputePass,
    remember: DrawPass,
    difference: DrawPass,
    taa: DrawPass,
    keep: DrawPass,
    recalled_layout: wgpu::BindGroupLayout,
    history_layout: wgpu::BindGroupLayout,
    past_layout: wgpu::BindGroupLayout,
    history: Option<History>,
    /// The size at which the GPU could not find the motion, not to try again at every frame.
    refused: Option<(Size, MotionSearch)>,
}

/// What the network was asked for. Its results only mix with those made alike.
#[derive(Clone, Copy, PartialEq)]
struct Recipe {
    key: Key,
    passes: u32,
    method: StabilityMethod,
    search: MotionSearch,
    /// Of the first pass, then of the others.
    conditionings: [Conditioning; 2],
}

struct History {
    recipe: Recipe,
    /// Frames of the shot it holds.
    age: u32,
    /// The previous picture given to the network.
    kept: wgpu::TextureView,
    past: Past,
    motion: Motion,
}

enum Past {
    /// The previous result of the network, the same moved to where things are now for the network to read, and what it
    /// changed.
    Network { result: wgpu::TextureView, recalled: wgpu::Buffer, change: wgpu::TextureView },
    /// What the network changed so far, and the one being written.
    Taa { last: wgpu::TextureView, next: wgpu::TextureView },
}

impl Stability {
    pub fn new(device: &wgpu::Device, passes: &Passes) -> Self {
        let motion = MotionPasses::new(device, passes);
        let past_layout = picture_layout(device);
        let recalled_layout = buffers_layout(device, wgpu::ShaderStages::COMPUTE, &[false]);
        let history_layout = buffers_layout(device, wgpu::ShaderStages::FRAGMENT, &[true]);
        let recalling = [&motion.vectors_layout, &recalled_layout];
        let remembering = [passes.readable_field(), &history_layout];
        let resolving = [&past_layout, passes.readable_field(), &motion.vectors_layout];
        let taa = concat!(include_str!("shaders/motion_vectors.wgsl"), shader!("taa"));
        let network = concat!(include_str!("shaders/motion_vectors.wgsl"), shader!("network_history"));

        Self {
            cut: CutDetector::new(device, passes),
            recall: passes.create_compute(device, "recall", network, &recalling),
            remember: passes.create_draw(device, "remember", network, WORKING_FORMAT, &remembering),
            difference: passes.create_draw(device, "difference", network, WORKING_FORMAT, &[]),
            taa: passes.create_draw(device, "taa", taa, WORKING_FORMAT, &resolving),
            keep: passes.create_draw(device, "to_work", shader!("scale"), KEPT_FORMAT, &[]),
            motion,
            recalled_layout,
            history_layout,
            past_layout,
            history: None,
            refused: None,
        }
    }

    /// Prepares the history of the next frame, and returns how much of it the antialiasing may keep: 0 when it has no
    /// past. `running` is the network of that frame: without one, what comes later does not follow what was seen before.
    pub fn follow(&mut self, gpu: &Gpu, settings: &Settings, running: Option<Key>) -> f32 {
        let neural = &settings.neural;
        let Some(key) = running.filter(|_| is_wanted(neural)) else {
            self.history = None;
            return 0.0;
        };

        let recipe = Recipe {
            key,
            passes: neural.passes,
            method: neural.stability_method,
            search: neural.motion_search,
            conditionings: conditionings(settings),
        };
        match &mut self.history {
            Some(history) if history.recipe == recipe => {}
            Some(history) if history.recipe.shares_textures(&recipe) => {
                history.recipe = recipe;
                history.age = 0;
            }
            _ => self.history = self.open(gpu, recipe),
        }

        let has_past = self.history.as_ref().is_some_and(|history| history.age > 0);
        if has_past { neural.stability * LONGEST_MEMORY } else { 0.0 }
    }

    /// Records what the search of the motion and of a cut read, for [`Self::start`].
    pub fn show(&self, recorder: &mut Recorder<'_>, picture: &wgpu::TextureView) {
        let Some(history) = &self.history else { return };

        let pictures = recorder.passes().bind_pictures(recorder.device(), picture, &history.kept);
        history.motion.show(recorder, &self.motion, &pictures, history.recipe.key.size);
        if history.age > 0 {
            self.cut.record(recorder, &pictures);
        }
    }

    /// Starts the search of the motion, to be called before the network runs: they work at the same time. A network
    /// that follows its own past waits for it, to be given its previous result where things are now.
    ///
    /// # Safety
    /// The GPU must be done with the commands of [`Self::show`].
    pub unsafe fn start(&mut self, recorder: &mut Recorder<'_>) -> anyhow::Result<()> {
        let Some(history) = &mut self.history else { return Ok(()) };
        // SAFETY: the same contract.
        unsafe { history.motion.start() }?;
        if history.age > 0 && self.cut.is_cut(recorder.device())? {
            history.empty(recorder.device());
        }
        let Past::Network { result, recalled, .. } = &history.past else { return Ok(()) };

        history.motion.wait(recorder)?;
        if history.age == 0 {
            return Ok(());
        }

        let pictures = recorder.passes().bind_pictures(recorder.device(), result, result);
        let recalled = bind_buffers(recorder.device(), &self.recalled_layout, &[recalled]);
        recorder.compute(&self.recall, &[&pictures, &history.motion.vectors, &recalled], history.recipe.key.size);
        recorder.submit_and_wait()
    }

    /// The seed of the noise the network draws its detail from. Fixed, or that grain would boil from one frame to the
    /// next; but with its own past the network expects another one each time, counted from the start of the shot.
    pub fn seed(&self) -> u32 {
        self.history.as_ref().filter(|history| history.follows_network()).map_or(0, |history| history.age)
    }

    /// What the network reads of its past, once [`Self::start`] is over. `None` when it has none.
    pub fn recalled(&self) -> Option<&wgpu::Buffer> {
        match self.history.as_ref().filter(|history| history.age > 0)?.past {
            Past::Network { ref recalled, .. } => Some(recalled),
            Past::Taa { .. } => None,
        }
    }

    /// Returns what the network changes in `picture`, steadied by its past, or `None` when nothing asks for it.
    pub fn record(
        &mut self,
        recorder: &mut Recorder<'_>,
        picture: &wgpu::TextureView,
        engine: &Engine,
    ) -> anyhow::Result<Option<wgpu::TextureView>> {
        let Some(history) = &mut self.history else {
            return Ok(None);
        };
        let device = recorder.device();

        let steady = match &mut history.past {
            Past::Network { result, recalled, change } => {
                if history.age == 0 {
                    recorder.encoder().clear_buffer(recalled, 0, None);
                }
                let before = bind_buffers(device, &self.history_layout, &[recalled]);
                recorder.draw(&self.remember, picture, picture, result, &[&engine.readable, &before]);
                recorder.draw(&self.difference, result, picture, change, &[]);
                change.clone()
            }
            Past::Taa { last, next } => {
                history.motion.wait(recorder)?;
                let before = bind_picture(device, &self.past_layout, last);
                let groups = [&before, &engine.readable, &history.motion.vectors];
                recorder.draw(&self.taa, picture, &history.kept, next, &groups);
                std::mem::swap(last, next);
                last.clone()
            }
        };
        recorder.draw(&self.keep, picture, picture, &history.kept, &[]);
        history.age += 1;
        Ok(Some(steady))
    }

    /// Without the motion there is no history, and the picture is shown as the network made it.
    fn open(&mut self, gpu: &Gpu, recipe: Recipe) -> Option<History> {
        let size = recipe.key.size;
        let wanted = (size, recipe.search);
        if self.refused == Some(wanted) {
            return None;
        }

        let motion = Motion::new(gpu, &self.motion, size, recipe.search);
        self.refused = motion.is_err().then_some(wanted);
        motion
            .inspect_err(|error| log::warn!("no stability at {size:?}: {error:#}"))
            .ok()
            .map(|motion| History::new(&gpu.device, recipe, motion))
    }
}

/// Of the size and format of the input of the network.
fn create_recalled(device: &wgpu::Device, (width, height): Size) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("recalled"),
        size: u64::from(width) * u64::from(height) * size_of::<[f32; 4]>() as u64,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// The runtime of NVIDIA runs its network once per frame: nothing says what its past would be for a second pass.
fn is_wanted(neural: &Neural) -> bool {
    match neural.stability_method {
        StabilityMethod::Nvidia => neural.passes == 1,
        StabilityMethod::Taa => neural.stability > 0.0,
        StabilityMethod::Off => false,
    }
}

impl Recipe {
    fn shares_textures(&self, other: &Self) -> bool {
        self.key.size == other.key.size && self.method == other.method && self.search == other.search
    }
}

impl History {
    fn new(device: &wgpu::Device, recipe: Recipe, motion: Motion) -> Self {
        let size = recipe.key.size;
        let picture = || create_view(device, size, WORKING_FORMAT);
        let past = if recipe.method == StabilityMethod::Nvidia {
            let recalled = create_recalled(device, size);
            Past::Network { result: picture(), recalled, change: picture() }
        } else {
            Past::Taa { last: picture(), next: picture() }
        };
        Self { recipe, age: 0, kept: create_view(device, size, KEPT_FORMAT), past, motion }
    }

    /// After a cut. A new texture is black and transparent, which is how the antialiasing knows it has no past.
    fn empty(&mut self, device: &wgpu::Device) {
        self.age = 0;
        if let Past::Taa { last, .. } = &mut self.past {
            *last = create_view(device, self.recipe.key.size, WORKING_FORMAT);
        }
    }

    fn follows_network(&self) -> bool {
        matches!(self.past, Past::Network { .. })
    }
}
