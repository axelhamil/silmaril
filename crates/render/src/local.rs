//! Texture, clarity and dehaze: contrast against what is around, for the color block.

use silmaril_settings::Local;

use crate::layout::Size;
use crate::passes::{DrawPass, Passes, bind_picture, picture_layout, shader};
use crate::recorder::Recorder;
use crate::targets::{WORKING_FORMAT, create_view};

/// How many times smaller the picture the filter works on is, `REDUCTION` in the shader.
const REDUCTION: u32 = 4;

pub(crate) fn has_local(local: &Local) -> bool {
    *local != Local::default()
}

/// Made when it is first used, and its pictures with each size.
#[derive(Default)]
pub(crate) struct LocalContrast {
    passes: Option<LocalPasses>,
    drawn: Option<(Size, Drawn)>,
}

struct LocalPasses {
    reduce: DrawPass,
    wide: Smoothing,
    narrow: Smoothing,
    apply: DrawPass,
    narrow_layout: wgpu::BindGroupLayout,
}

/// Fits a line to the light around each pixel, then smooths the lines.
struct Smoothing {
    across: DrawPass,
    fit: DrawPass,
    down: DrawPass,
}

struct Drawn {
    reduced: wgpu::TextureView,
    wide: [wgpu::TextureView; 2],
    narrow: [wgpu::TextureView; 2],
    result: wgpu::TextureView,
}

impl LocalContrast {
    /// Returns `picture`, of `size`, with the contrast the settings ask for.
    pub fn record(
        &mut self,
        recorder: &mut Recorder<'_>,
        picture: &wgpu::TextureView,
        size: Size,
    ) -> wgpu::TextureView {
        let device = recorder.device();
        let shared = recorder.passes();
        let passes = self.passes.get_or_insert_with(|| LocalPasses::new(device, shared));
        if self.drawn.as_ref().is_none_or(|(drawn, _)| *drawn != size) {
            self.drawn = None;
        }
        let (_, drawn) = self.drawn.get_or_insert_with(|| (size, Drawn::new(device, size)));

        recorder.draw(&passes.reduce, picture, picture, &drawn.reduced, &[]);
        passes.wide.record(recorder, &drawn.reduced, &drawn.wide);
        passes.narrow.record(recorder, &drawn.reduced, &drawn.narrow);

        let narrow = bind_picture(device, &passes.narrow_layout, &drawn.narrow[1]);
        recorder.draw(&passes.apply, picture, &drawn.wide[1], &drawn.result, &[&narrow]);
        drawn.result.clone()
    }

    /// Frees the pictures of a filter that is no longer wanted.
    pub fn follow(&mut self, local: &Local) {
        if !has_local(local) {
            self.drawn = None;
        }
    }
}

impl Smoothing {
    /// The result is the second of `drawn`.
    fn record(&self, recorder: &mut Recorder<'_>, reduced: &wgpu::TextureView, drawn: &[wgpu::TextureView; 2]) {
        let [first, second] = drawn;
        for (pass, from, to) in [
            (&self.across, reduced, first),
            (&self.fit, first, second),
            (&self.across, second, first),
            (&self.down, first, second),
        ] {
            recorder.draw(pass, from, from, to, &[]);
        }
    }
}

impl LocalPasses {
    fn new(device: &wgpu::Device, passes: &Passes) -> Self {
        let narrow_layout = picture_layout(device);
        let filter = |label, extra: &[_]| passes.create_draw(device, label, shader!("local"), WORKING_FORMAT, extra);
        let smoothing = |[across, fit, down]: [&'static str; 3]| Smoothing {
            across: filter(across, &[]),
            fit: filter(fit, &[]),
            down: filter(down, &[]),
        };
        Self {
            reduce: filter("reduce_light", &[]),
            wide: smoothing(["wide_across", "wide_fit", "wide_down"]),
            narrow: smoothing(["narrow_across", "narrow_fit", "narrow_down"]),
            apply: filter("local_contrast", &[&narrow_layout]),
            narrow_layout,
        }
    }
}

impl Drawn {
    fn new(device: &wgpu::Device, size: Size) -> Self {
        let small = (size.0.div_ceil(REDUCTION), size.1.div_ceil(REDUCTION));
        let pair = || [(); 2].map(|()| create_view(device, small, WORKING_FORMAT));
        Self {
            reduced: create_view(device, small, WORKING_FORMAT),
            wide: pair(),
            narrow: pair(),
            result: create_view(device, size, WORKING_FORMAT),
        }
    }
}
