//! Stability over time: what the network changes is averaged along the motion of the picture, or its detail would
//! shimmer. Everything works at the size of the network, wherever the picture comes from.

use silmaril_neural::Conditioning;
use silmaril_settings::Neural;

use crate::gpu::Gpu;
use crate::layout::Size;
use crate::motion::{Motion, MotionPasses};
use crate::neural::{Key, conditioning};
use crate::passes::{DrawPass, PICTURE, Passes, shader};
use crate::recorder::Recorder;
use crate::targets::{WORKING_FORMAT, create_view};

const KEPT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// At 1 the history would never let the present in.
const LONGEST_MEMORY: f32 = 0.95;

pub(crate) struct Stability {
    motion: MotionPasses,
    stabilize: DrawPass,
    keep: DrawPass,
    past_layout: wgpu::BindGroupLayout,
    history: Option<History>,
    /// The size at which the GPU could not find the motion, not to try again at every frame.
    refused: Option<Size>,
}

/// What the network was asked for. Its changes only average with those made alike.
#[derive(Clone, Copy, PartialEq)]
struct Recipe {
    key: Key,
    passes: u32,
    conditioning: Conditioning,
}

struct History {
    recipe: Recipe,
    is_empty: bool,
    /// Which of `changes` is the past. The other one is being written.
    past: usize,
    /// The previous picture given to the network.
    kept: wgpu::TextureView,
    changes: [wgpu::TextureView; 2],
    motion: Motion,
}

impl Stability {
    pub fn new(device: &wgpu::Device, passes: &Passes) -> Self {
        let motion = MotionPasses::new(device, passes);
        let past_layout = past_layout(device);
        let groups = [&past_layout, passes.readable_field(), &motion.vectors_layout];

        Self {
            stabilize: passes.create_draw(device, "stabilize", shader!("stabilize"), WORKING_FORMAT, &groups),
            keep: passes.create_draw(device, "to_work", shader!("scale"), KEPT_FORMAT, &[]),
            motion,
            past_layout,
            history: None,
            refused: None,
        }
    }

    /// Prepares the history of the next frame, and returns how much of it that frame may keep: 0 when it has no past.
    pub fn follow(&mut self, gpu: &Gpu, neural: &Neural, key: Key) -> f32 {
        if neural.stability == 0.0 {
            self.history = None;
            return 0.0;
        }

        let recipe = Recipe { key, passes: neural.passes, conditioning: conditioning(neural) };
        match &mut self.history {
            Some(history) if history.recipe == recipe => {}
            Some(history) if history.recipe.key.size == key.size => {
                history.recipe = recipe;
                history.is_empty = true;
            }
            _ => self.history = self.open(gpu, recipe),
        }

        let has_past = self.history.as_ref().is_some_and(|history| !history.is_empty);
        if has_past { neural.stability * LONGEST_MEMORY } else { 0.0 }
    }

    /// Records what the search of the motion reads. The caller then waits for it and calls [`Self::start`].
    pub fn show(&self, recorder: &mut Recorder<'_>, pictures: &wgpu::BindGroup) {
        if let Some(history) = &self.history {
            history.motion.show(recorder, &self.motion, pictures, history.recipe.key.size);
        }
    }

    /// Starts the search of the motion, to be called before the network runs: they work at the same time.
    pub fn start(&mut self) -> anyhow::Result<()> {
        self.history.as_mut().map_or(Ok(()), |history| history.motion.start())
    }

    /// Returns what the network changes in `picture`, averaged with its past, or `None` when nothing asks for it.
    pub fn record(
        &mut self,
        recorder: &mut Recorder<'_>,
        picture: &wgpu::TextureView,
        field: &wgpu::BindGroup,
    ) -> anyhow::Result<Option<wgpu::TextureView>> {
        let Some(history) = &mut self.history else { return Ok(None) };
        history.motion.wait(recorder)?;

        let (past, present) = (&history.changes[history.past], &history.changes[1 - history.past]);
        let past = bind_past(recorder.device(), &self.past_layout, past);
        let groups = [&past, field, &history.motion.vectors];
        recorder.draw(&self.stabilize, picture, &history.kept, present, &groups);
        recorder.draw(&self.keep, picture, picture, &history.kept, &[]);

        let steady = present.clone();
        history.past = 1 - history.past;
        history.is_empty = false;
        Ok(Some(steady))
    }

    /// Without the motion there is no history, and the picture is shown as the network made it.
    fn open(&mut self, gpu: &Gpu, recipe: Recipe) -> Option<History> {
        let size = recipe.key.size;
        if self.refused == Some(size) {
            return None;
        }

        let motion = Motion::new(gpu, &self.motion, size);
        self.refused = motion.is_err().then_some(size);
        motion
            .inspect_err(|error| log::warn!("no stability at {size:?}: {error:#}"))
            .ok()
            .map(|motion| History::new(&gpu.device, recipe, motion))
    }
}

impl History {
    fn new(device: &wgpu::Device, recipe: Recipe, motion: Motion) -> Self {
        let size = recipe.key.size;
        let change = || create_view(device, size, WORKING_FORMAT);
        Self {
            recipe,
            is_empty: true,
            past: 0,
            kept: create_view(device, size, KEPT_FORMAT),
            changes: [change(), change()],
            motion,
        }
    }
}

fn past_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("past"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: PICTURE,
            count: None,
        }],
    })
}

fn bind_past(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, past: &wgpu::TextureView) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("past"),
        layout,
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(past) }],
    })
}
