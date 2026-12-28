use bytemuck::{Pod, Zeroable};
use silmaril_settings::{Settings, SourceRange};

use super::text::Glyphs;
use crate::domain::layout::{Rect, Size};
use crate::domain::plan::Plan;

/// Mirrors `Params` in `shaders/common.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct Params {
    source_size: [f32; 2],
    work_size: [f32; 2],
    output_size: [f32; 2],
    rect_origin: [f32; 2],
    rect_size: [f32; 2],
    sharpness: f32,
    deband: f32,
    grain: f32,
    intensity: f32,
    keep_colors: f32,
    split: f32,
    sharpened: u32,
    seed: u32,
    divider: f32,
    linear_target: u32,
    neural_stride: u32,
    text_scale: f32,
    text_length: f32,
    stability: f32,
    blend_scale: f32,
    stability_tolerance: f32,
    lighten: f32,
    darken: f32,
    chroma: f32,
    limited: u32,
    edge_smoothing: f32,
    edge_threshold: f32,
    deband_range: f32,
    grain_size: f32,
    grain_color: f32,
    vignette: f32,
    text: Glyphs,
}

/// What a frame is rendered with, besides the settings.
pub(crate) struct FrameContext<'a> {
    pub plan: &'a Plan,
    pub source: Size,
    pub work: Size,
    pub rect: Rect,
    pub neural_stride: u32,
    /// How much of the past the network's change may keep. 0 when there is none.
    pub stability: f32,
    pub blend_scale: f32,
    pub seed: u32,
    pub linear_target: bool,
}

impl Params {
    pub fn new(settings: &Settings, context: &FrameContext<'_>) -> Self {
        let Settings { neural, change, detail, compare, .. } = settings;
        let width = context.rect.size.0 as f32;
        let is_comparing = settings.enabled && compare.enabled;

        Self {
            source_size: as_floats(context.source),
            work_size: as_floats(context.work),
            output_size: as_floats(context.plan.output),
            rect_origin: as_floats(context.rect.origin),
            rect_size: as_floats(context.rect.size),
            sharpness: detail.sharpness_strength(),
            deband: detail.deband,
            grain: detail.grain,
            intensity: neural.intensity,
            keep_colors: neural.keep_colors,
            split: match (settings.enabled, compare.enabled) {
                (false, _) => width,
                (true, true) => (width * compare.position).round(),
                (true, false) => 0.0,
            },
            sharpened: u32::from(context.plan.sharpens_in_present),
            seed: context.seed,
            divider: if is_comparing { (width / 1920.0).max(1.0) } else { 0.0 },
            linear_target: u32::from(context.linear_target),
            neural_stride: context.neural_stride,
            text_scale: 0.0,
            text_length: 0.0,
            stability: context.stability,
            blend_scale: context.blend_scale,
            stability_tolerance: clipping(neural.stability_tolerance),
            lighten: change.lighten,
            darken: change.darken,
            chroma: change.chroma,
            limited: u32::from(settings.source_range == SourceRange::Limited),
            edge_smoothing: detail.edge_smoothing,
            edge_threshold: detail.edge_threshold,
            deband_range: detail.deband_range,
            grain_size: detail.grain_size,
            grain_color: detail.grain_color,
            vignette: detail.vignette,
            text: Glyphs::zeroed(),
        }
    }

    /// Writes `text` in the top left corner, sized for a target `target_height` high.
    pub fn with_text(mut self, (text, length): (Glyphs, usize), target_height: u32) -> Self {
        self.text = text;
        self.text_length = length as f32;
        self.text_scale = (target_height as f32 / 540.0).round().max(1.0);
        self
    }
}

/// The width of the clipping of `shaders/taa.wgsl`, in standard deviations. Intel goes from 0.75 to 2 for the edges of
/// a game; what the network changes moves more than that from one frame to the next.
fn clipping(tolerance: f32) -> f32 {
    0.75 + 4.5 * tolerance
}

fn as_floats((width, height): Size) -> [f32; 2] {
    [width as f32, height as f32]
}
