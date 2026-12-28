//! The change of the network by size: fine detail, relief and the light of large areas, each with its own strength.

use silmaril_settings::Change;

use crate::layout::Size;
use crate::passes::{DrawPass, Passes, bind_picture, picture_layout, shader};
use crate::recorder::Recorder;
use crate::targets::{WORKING_FORMAT, create_view};

/// How many times smaller the picture of large areas is, `REDUCTION` in the shader.
const REDUCTION: u32 = 8;

/// Whether the parts of the change have strengths that differ from the network's.
pub(crate) fn is_split(change: &Change) -> bool {
    [change.fine, change.medium, change.broad] != [1.0; 3]
}

/// Made when it is first used, and its pictures with each size.
#[derive(Default)]
pub(crate) struct Split {
    passes: Option<SplitPasses>,
    drawn: Option<(Size, Drawn)>,
}

struct SplitPasses {
    fine: [DrawPass; 2],
    reduce: DrawPass,
    broad: [DrawPass; 2],
    join: DrawPass,
    broad_layout: wgpu::BindGroupLayout,
}

/// Each pair is what a blur writes across, then down.
struct Drawn {
    fine: [wgpu::TextureView; 2],
    broad: [wgpu::TextureView; 2],
    joined: wgpu::TextureView,
}

impl Split {
    /// Returns `change`, of `size`, once its parts have the strengths of the settings.
    pub fn record(&mut self, recorder: &mut Recorder<'_>, change: &wgpu::TextureView, size: Size) -> wgpu::TextureView {
        let device = recorder.device();
        let shared = recorder.passes();
        let passes = self.passes.get_or_insert_with(|| SplitPasses::new(device, shared));
        if self.drawn.as_ref().is_none_or(|(drawn, _)| *drawn != size) {
            self.drawn = None;
        }
        let (_, drawn) = self.drawn.get_or_insert_with(|| (size, Drawn::new(device, size)));

        let mut filter = |pass: &DrawPass, from: &wgpu::TextureView, to: &wgpu::TextureView| {
            recorder.draw(pass, from, from, to, &[]);
        };
        filter(&passes.fine[0], change, &drawn.fine[0]);
        filter(&passes.fine[1], &drawn.fine[0], &drawn.fine[1]);
        filter(&passes.reduce, change, &drawn.broad[1]);
        filter(&passes.broad[0], &drawn.broad[1], &drawn.broad[0]);
        filter(&passes.broad[1], &drawn.broad[0], &drawn.broad[1]);

        let broad = bind_picture(device, &passes.broad_layout, &drawn.broad[1]);
        recorder.draw(&passes.join, change, &drawn.fine[1], &drawn.joined, &[&broad]);
        drawn.joined.clone()
    }

    /// Frees the pictures of a split that is no longer wanted.
    pub fn follow(&mut self, change: &Change) {
        if !is_split(change) {
            self.drawn = None;
        }
    }
}

impl SplitPasses {
    fn new(device: &wgpu::Device, passes: &Passes) -> Self {
        let broad_layout = picture_layout(device);
        let filter = |label, extra: &[_]| passes.create_draw(device, label, shader!("split"), WORKING_FORMAT, extra);
        Self {
            fine: [filter("fine_across", &[]), filter("fine_down", &[])],
            reduce: filter("reduce", &[]),
            broad: [filter("broad_across", &[]), filter("broad_down", &[])],
            join: filter("join", &[&broad_layout]),
            broad_layout,
        }
    }
}

impl Drawn {
    fn new(device: &wgpu::Device, size: Size) -> Self {
        let small = (size.0.div_ceil(REDUCTION), size.1.div_ceil(REDUCTION));
        let pair = |size| [(); 2].map(|()| create_view(device, size, WORKING_FORMAT));
        Self { fine: pair(size), broad: pair(small), joined: create_view(device, size, WORKING_FORMAT) }
    }
}
