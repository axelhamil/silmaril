//! Stability over time: what the network changes is averaged along the motion of the picture, or its detail would
//! shimmer. Everything works at the size of the network, wherever the picture comes from.

use silmaril_settings::Neural;

use crate::layout::Size;
use crate::neural::Key;
use crate::passes::{DrawPass, PICTURE, Passes, shader};
use crate::recorder::Recorder;
use crate::targets::{WORKING_FORMAT, create_view};

/// Halvings of the picture the motion is searched on. The last one is searched 4 pixels around, so 128 of the picture.
const LEVELS: usize = 5;

const LIGHT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg16Float;
const KEPT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// At 1 the history would never let the present in.
const LONGEST_MEMORY: f32 = 0.95;

pub(crate) struct Stability {
    measure: DrawPass,
    halve: DrawPass,
    search_wide: DrawPass,
    search: DrawPass,
    judge: DrawPass,
    stabilize: DrawPass,
    keep: DrawPass,
    motion_layout: wgpu::BindGroupLayout,
    past_layout: wgpu::BindGroupLayout,
    history: Option<History>,
}

/// What the network was asked for. Its changes only average with those made alike.
#[derive(Clone, Copy, PartialEq)]
struct Recipe {
    key: Key,
    passes: u32,
    conditioning: [f32; 3],
}

struct History {
    recipe: Recipe,
    is_empty: bool,
    /// Which of each pair is the past. The other one is being written.
    past: usize,
    /// The previous picture given to the network.
    kept: wgpu::TextureView,
    changes: [wgpu::TextureView; 2],
    lights: [Vec<wgpu::TextureView>; 2],
    motions: Vec<wgpu::TextureView>,
    verdict: wgpu::TextureView,
}

impl Stability {
    pub fn new(device: &wgpu::Device, passes: &Passes) -> Self {
        let motion_layout = textures_layout(device, 1);
        let past_layout = textures_layout(device, 3);
        let motion = |label, extra: &[_]| passes.create_draw(device, label, shader!("motion"), LIGHT_FORMAT, extra);

        Self {
            measure: motion("measure", &[]),
            halve: motion("halve", &[]),
            search_wide: passes.create_draw(device, "search_wide", shader!("motion"), WORKING_FORMAT, &[]),
            search: motion("search", &[&motion_layout]),
            judge: motion("judge", &[]),
            stabilize: passes.create_draw(
                device,
                "stabilize",
                shader!("stabilize"),
                WORKING_FORMAT,
                &[&past_layout, passes.readable_field()],
            ),
            keep: passes.create_draw(device, "to_work", shader!("scale"), KEPT_FORMAT, &[]),
            motion_layout,
            past_layout,
            history: None,
        }
    }

    /// Prepares the history of the next frame, and returns how much of it that frame may keep: 0 when it has no past.
    pub fn follow(&mut self, device: &wgpu::Device, neural: &Neural, key: Key) -> f32 {
        if neural.stability == 0.0 {
            self.history = None;
            return 0.0;
        }

        let conditioning = [neural.local_tone, neural.local_structure, neural.skin_structure];
        let recipe = Recipe { key, passes: neural.passes, conditioning };
        match &mut self.history {
            Some(history) if history.recipe == recipe => {}
            Some(history) if history.recipe.key.size == key.size => {
                history.recipe = recipe;
                history.is_empty = true;
            }
            _ => self.history = Some(History::new(device, recipe)),
        }

        let has_past = self.history.as_ref().is_some_and(|history| !history.is_empty);
        if has_past { neural.stability * LONGEST_MEMORY } else { 0.0 }
    }

    /// Returns what the network changes in `picture`, averaged with its past, or `None` when nothing asks for it.
    pub fn record(
        &mut self,
        recorder: &mut Recorder<'_>,
        picture: &wgpu::TextureView,
        field: &wgpu::BindGroup,
    ) -> Option<wgpu::TextureView> {
        let mut history = self.history.take()?;
        self.search_motion(recorder, picture, &history);

        let (past, present) = (&history.changes[history.past], &history.changes[1 - history.past]);
        let past = bind_textures(recorder.device(), &self.past_layout, &[&history.motions[0], past, &history.verdict]);
        recorder.draw(&self.stabilize, picture, &history.kept, present, &[&past, field]);
        recorder.draw(&self.keep, picture, picture, &history.kept, &[]);

        let steady = present.clone();
        history.past = 1 - history.past;
        history.is_empty = false;
        self.history = Some(history);
        Some(steady)
    }

    fn search_motion(&self, recorder: &mut Recorder<'_>, picture: &wgpu::TextureView, history: &History) {
        let (before, now) = (&history.lights[history.past], &history.lights[1 - history.past]);
        recorder.draw(&self.measure, picture, &history.kept, &now[0], &[]);
        for (larger, smaller) in now.iter().zip(&now[1..]) {
            recorder.draw(&self.halve, larger, larger, smaller, &[]);
        }

        let last = LEVELS - 1;
        let motions = &history.motions;
        recorder.draw(&self.search_wide, &now[last], &before[last], &motions[last], &[]);
        for level in (0..last).rev() {
            let coarser = bind_textures(recorder.device(), &self.motion_layout, &[&motions[level + 1]]);
            recorder.draw(&self.search, &now[level], &before[level], &motions[level], &[&coarser]);
        }

        recorder.draw(&self.judge, &now[last], &motions[last], &history.verdict, &[]);
    }
}

impl History {
    fn new(device: &wgpu::Device, recipe: Recipe) -> Self {
        let size = recipe.key.size;
        let change = || create_view(device, size, WORKING_FORMAT);
        let lights = || (1..=LEVELS).map(|level| create_view(device, halved(size, level), LIGHT_FORMAT)).collect();
        let motion = |level| {
            let format = if level == LEVELS { WORKING_FORMAT } else { LIGHT_FORMAT };
            create_view(device, halved(size, level), format)
        };

        Self {
            recipe,
            is_empty: true,
            past: 0,
            kept: create_view(device, size, KEPT_FORMAT),
            changes: [change(), change()],
            lights: [lights(), lights()],
            motions: (1..=LEVELS).map(motion).collect(),
            verdict: create_view(device, (1, 1), LIGHT_FORMAT),
        }
    }
}

fn halved((width, height): Size, times: usize) -> Size {
    (width.div_ceil(1 << times), height.div_ceil(1 << times))
}

fn textures_layout(device: &wgpu::Device, count: u32) -> wgpu::BindGroupLayout {
    let entry = |binding| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: PICTURE,
        count: None,
    };
    let entries: Vec<_> = (0..count).map(entry).collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("history"), entries: &entries })
}

fn bind_textures(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    views: &[&wgpu::TextureView],
) -> wgpu::BindGroup {
    let entry = |(binding, view)| wgpu::BindGroupEntry { binding, resource: wgpu::BindingResource::TextureView(view) };
    let entries: Vec<_> = (0..).zip(views.iter().copied()).map(entry).collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("history"), layout, entries: &entries })
}
