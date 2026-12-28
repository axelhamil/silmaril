use bytemuck::{Pod, Zeroable};
use silmaril_settings::{Block, Change, Settings, SourceRange};

use crate::layout::{Rect, Size};
use crate::plan::Plan;
use crate::text::Glyphs;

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
    denoise: f32,
    deband: f32,
    grain: f32,
    intensity: f32,
    keep_colors: f32,
    split: f32,
    brightness: f32,
    contrast: f32,
    saturation: f32,
    vibrance: f32,
    warmth: f32,
    shadows: f32,
    sharpened: u32,
    graded: u32,
    seed: u32,
    divider: f32,
    linear_target: u32,
    neural_stride: u32,
    text_scale: f32,
    text_length: f32,
    stability: f32,
    low_light: f32,
    color_noise: f32,
    shaped: u32,
    lighten: f32,
    darken: f32,
    lightness: f32,
    chroma: f32,
    hue: f32,
    neutral_tint: f32,
    in_shadows: f32,
    in_midtones: f32,
    in_highlights: f32,
    broad: f32,
    medium: f32,
    fine: f32,
    radius: f32,
    max_lighten: f32,
    max_darken: f32,
    max_color: f32,
    compression: f32,
    dark_halo: f32,
    bright_halo: f32,
    automatic: f32,
    limited: u32,
    edge_smoothing: f32,
    edge_threshold: f32,
    sharpness_limit: f32,
    deband_range: f32,
    grain_size: f32,
    grain_color: f32,
    vignette: f32,
    local_texture: f32,
    clarity: f32,
    dehaze: f32,
    _unused: [f32; 2],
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
    /// Factor of the intensity, which follows the light of the scene.
    pub scene_gain: f32,
    pub seed: u32,
    pub linear_target: bool,
}

impl Params {
    pub fn new(settings: &Settings, context: &FrameContext<'_>) -> Self {
        let Settings { neural, change, detail, color, local, compare, .. } = settings;
        let width = context.rect.size.0 as f32;
        let is_comparing = settings.enabled && compare.enabled;

        Self {
            source_size: as_floats(context.source),
            work_size: as_floats(context.work),
            output_size: as_floats(context.plan.output),
            rect_origin: as_floats(context.rect.origin),
            rect_size: as_floats(context.rect.size),
            sharpness: detail.sharpness,
            denoise: detail.denoise,
            deband: detail.deband,
            grain: detail.grain,
            intensity: neural.intensity * context.scene_gain,
            keep_colors: neural.keep_colors,
            split: match (settings.enabled, compare.enabled) {
                (false, _) => width,
                (true, true) => (width * compare.position).round(),
                (true, false) => 0.0,
            },
            brightness: color.brightness,
            contrast: color.contrast,
            saturation: color.saturation,
            vibrance: color.vibrance,
            warmth: color.warmth,
            shadows: color.shadows,
            sharpened: u32::from(context.plan.is_in_present(Block::Sharpness)),
            graded: u32::from(context.plan.is_in_present(Block::Color)),
            seed: context.seed,
            divider: if is_comparing { (width / 1920.0).max(1.0) } else { 0.0 },
            linear_target: u32::from(context.linear_target),
            neural_stride: context.neural_stride,
            text_scale: 0.0,
            text_length: 0.0,
            stability: context.stability,
            low_light: detail.low_light,
            color_noise: detail.color_noise,
            shaped: u32::from(is_shaped(change)),
            lighten: change.lighten,
            darken: change.darken,
            lightness: change.lightness,
            chroma: change.chroma,
            hue: change.hue,
            neutral_tint: change.neutral_tint,
            in_shadows: change.in_shadows,
            in_midtones: change.in_midtones,
            in_highlights: change.in_highlights,
            broad: change.broad,
            medium: change.medium,
            fine: change.fine,
            radius: change.radius,
            max_lighten: change.max_lighten,
            max_darken: change.max_darken,
            max_color: change.max_color,
            compression: change.compression,
            dark_halo: change.dark_halo,
            bright_halo: change.bright_halo,
            automatic: change.automatic,
            limited: u32::from(settings.source_range == SourceRange::Limited),
            edge_smoothing: detail.edge_smoothing,
            edge_threshold: detail.edge_threshold,
            sharpness_limit: detail.sharpness_limit,
            deband_range: detail.deband_range,
            grain_size: detail.grain_size,
            grain_color: detail.grain_color,
            vignette: detail.vignette,
            local_texture: local.fine_contrast,
            clarity: local.clarity,
            dehaze: local.dehaze,
            _unused: [0.0; 2],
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

fn as_floats((width, height): Size) -> [f32; 2] {
    [width as f32, height as f32]
}

/// Whether the change of the network is more than put back as it is. Its parts by size have passes of their own.
fn is_shaped(change: &Change) -> bool {
    let Change { broad, medium, fine, radius, dark_scenes, .. } = Change::default();
    *change != Change::default()
        && Change { broad, medium, fine, radius, dark_scenes, ..change.clone() } != Change::default()
}
