//! Every setting of the picture, shared by the renderer, the command line and the control panel.

mod amounts;
mod change;
mod curve;
mod grade;
mod order;
mod shortcuts;
mod source_height;

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};

pub use change::Change;
pub use curve::{Curve, Spline};
pub use grade::{Curves, Lut, LutInput, Mixer, Primaries, Tone, Wheels};
pub use order::{Block, Order};
pub use shortcuts::Shortcuts;
pub use source_height::SourceHeight;

/// The look the network was taught to give.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Style {
    #[default]
    Standard,
    /// More contrast, warmer.
    Bold,
    /// Darker, cooler.
    Cool,
}

/// Which of the two DLSS 5 networks to run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Network {
    /// 31 blocks, about 1.7 times faster. The default of NVIDIA's runtime.
    #[default]
    Small,
    /// 71 blocks, a stronger effect.
    Full,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Upscaler {
    /// FSR 1 EASU.
    Fsr,
    /// Anime4K, a small network taught on animation. FSR 1 stands in when it cannot run.
    #[serde(rename = "anime4k")]
    Anime4k,
    /// Plain bilinear, to compare.
    Bilinear,
    /// NVIDIA RTX Video Super Resolution, from the package the user installed. FSR 1 stands in when it cannot run.
    #[default]
    RtxVideo,
}

/// Which network of RTX Video runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VideoQuality {
    /// The renderer picks a level for the sizes of the picture.
    #[default]
    Auto,
    Low,
    Medium,
    High,
    Ultra,
}

/// How the motion of the picture is searched, for what the network changes to follow it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MotionSearch {
    /// No search: only what does not move is averaged.
    Off,
    Fast,
    #[default]
    Balanced,
    Precise,
}

/// What the network's work scale is a share of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SizeLimit {
    /// The source, or [`Self::AUTO_LINES`] when it has more.
    #[default]
    Auto,
    /// The source, however large.
    Source,
}

/// How many lines the picture is enlarged to at most. The screen stretches it the rest of the way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutputSize {
    /// The size it is shown at.
    #[default]
    #[serde(rename = "screen")]
    Screen,
    #[serde(rename = "2160")]
    Lines2160,
    #[serde(rename = "1440")]
    Lines1440,
    #[serde(rename = "1080")]
    Lines1080,
}

impl SizeLimit {
    /// What [`Self::Auto`] brings the source down to: what a fast GPU holds at 60 frames per second.
    pub const AUTO_LINES: u32 = 1080;
}

impl OutputSize {
    pub fn lines(self) -> Option<u32> {
        match self {
            Self::Screen => None,
            Self::Lines2160 => Some(2160),
            Self::Lines1440 => Some(1440),
            Self::Lines1080 => Some(1080),
        }
    }
}

/// How the detail of DLSS 5 is kept from shimmering.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StabilityMethod {
    /// The network sees its own previous result, as in the runtime of NVIDIA. Only with 1 pass.
    Nvidia,
    /// Temporal antialiasing of what the network changed, by [`Neural::stability`].
    #[default]
    Taa,
    Off,
}

/// The range of levels the video was written with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SourceRange {
    /// Black at 0 and white at 255, as a window is drawn.
    #[default]
    Full,
    /// Black at 16 and white at 235, which some players forget to stretch.
    Limited,
}

/// A missing field takes its default, so a file only needs to hold what differs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Settings {
    /// False shows the capture untouched.
    pub enabled: bool,
    pub source_height: SourceHeight,
    pub source_range: SourceRange,
    /// The order of the blocks between the source and the output.
    pub order: Order,
    pub upscaler: Upscaler,
    /// Only for [`Upscaler::RtxVideo`].
    pub rtx_video_quality: VideoQuality,
    pub output_size: OutputSize,
    /// Frames per second to process at most. `None` follows the source.
    pub frame_limit: Option<u32>,
    pub neural: Neural,
    pub repeat: Repeat,
    pub change: Change,
    pub detail: Detail,
    pub color: Color,
    pub tone: Tone,
    pub curves: Curves,
    pub mixer: Mixer,
    pub wheels: Wheels,
    pub primaries: Primaries,
    pub lut: Lut,
    pub compare: Compare,
    /// Shows the frame rate and the GPU time in a corner.
    pub show_stats: bool,
    /// Part of the name of the graphics card to work on. Empty for the fastest one.
    pub graphics_card: String,
    /// Whether the panel asks GitHub, once a day at most, for a newer release.
    pub check_updates: bool,
    pub shortcuts: Shortcuts,
}

/// The DLSS 5 pass.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Neural {
    pub enabled: bool,
    pub network: Network,
    /// Blend towards the network's picture. Above 1, what it changed is multiplied.
    pub intensity: f32,
    /// How many times the network runs on its own result. Each pass costs as much as the first.
    pub passes: u32,
    pub style: Style,
    pub size_limit: SizeLimit,
    /// Share of `size_limit` the network works at. Lower is faster.
    pub work_scale: f32,
    /// Conditioning of the network.
    pub light: f32,
    /// Conditioning of the network.
    pub texture: f32,
    /// Conditioning of the network on skin. Below 0, it follows `texture`.
    pub skin_texture: f32,
    /// How much of the source's hue and saturation is kept. At 1 the network only changes detail and light.
    pub keep_colors: f32,
    pub stability_method: StabilityMethod,
    /// How much of the past [`StabilityMethod::Taa`] keeps. 0 skips its passes.
    pub stability: f32,
    /// How far from the present [`StabilityMethod::Taa`] lets the past be.
    pub stability_tolerance: f32,
    /// Only with `stability`.
    pub motion: MotionSearch,
}

/// What the passes of the network after the first one are asked for, when `custom` is on. Otherwise, the same as it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Repeat {
    pub custom: bool,
    pub pass_style: Style,
    pub pass_light: f32,
    pub pass_texture: f32,
    pub pass_skin_texture: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Detail {
    /// 0..=2, each part of it as visible as the others. 0 skips the pass. See [`Self::sharpness_strength`].
    pub sharpness: f32,
    /// Smooths the stairs of slanted edges, 0..=1.
    pub edge_smoothing: f32,
    /// How contrasted an edge must be to be smoothed.
    pub edge_threshold: f32,
    /// Firms up the soft lines of animation with a small network of Anime4K. False skips the pass.
    pub restore: bool,
    /// Hides the banding of flat gradients, 0..=2. 0 skips the pass.
    pub deband: f32,
    /// How far around the bands are looked for, against the usual reach.
    pub deband_range: f32,
    /// Film grain, 0..=2.
    pub grain: f32,
    /// Size of the grain, against the usual one.
    pub grain_size: f32,
    /// 0 for a grain of light alone, 1 for one of color.
    pub grain_color: f32,
    /// Darkens the corners, or lightens them below 0.
    pub vignette: f32,
}

/// Grading of the result. Every value is neutral at 0.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Color {
    pub brightness: f32,
    pub contrast: f32,
    pub saturation: f32,
    /// Saturation of the dull colours only.
    pub vibrance: f32,
    pub warmth: f32,
    /// Lifts the shadows, or crushes them.
    pub shadows: f32,
}

/// The original on the left, the result on the right.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Compare {
    pub enabled: bool,
    /// Position of the split, 0..=1.
    pub position: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            source_height: SourceHeight::default(),
            source_range: SourceRange::default(),
            order: Order::default(),
            upscaler: Upscaler::default(),
            rtx_video_quality: VideoQuality::default(),
            output_size: OutputSize::default(),
            frame_limit: None,
            neural: Neural::default(),
            repeat: Repeat::default(),
            change: Change::default(),
            detail: Detail::default(),
            color: Color::default(),
            tone: Tone::default(),
            curves: Curves::default(),
            mixer: Mixer::default(),
            wheels: Wheels::default(),
            primaries: Primaries::default(),
            lut: Lut::default(),
            compare: Compare::default(),
            show_stats: false,
            graphics_card: String::new(),
            check_updates: true,
            shortcuts: Shortcuts::default(),
        }
    }
}

impl Default for Neural {
    fn default() -> Self {
        Self {
            enabled: true,
            network: Network::default(),
            intensity: 0.85,
            passes: 1,
            style: Style::default(),
            size_limit: SizeLimit::default(),
            work_scale: 1.0,
            light: 1.0,
            texture: 1.0,
            skin_texture: -1.0,
            keep_colors: 1.0,
            stability_method: StabilityMethod::default(),
            stability: 0.9,
            stability_tolerance: 0.5,
            motion: MotionSearch::default(),
        }
    }
}

impl Default for Repeat {
    fn default() -> Self {
        let Neural { style, light, texture, skin_texture, .. } = Neural::default();
        Self {
            custom: false,
            pass_style: style,
            pass_light: light,
            pass_texture: texture,
            pass_skin_texture: skin_texture,
        }
    }
}

impl Default for Detail {
    fn default() -> Self {
        Self {
            sharpness: 0.35,
            edge_smoothing: 0.0,
            edge_threshold: 0.12,
            deband_range: 1.0,
            grain_size: 1.0,
            grain_color: 0.0,
            vignette: 0.0,
            restore: true,
            deband: 0.0,
            grain: 0.0,
        }
    }
}

impl Default for Compare {
    fn default() -> Self {
        Self { enabled: false, position: 0.5 }
    }
}

impl Neural {
    pub const INTENSITY: RangeInclusive<f32> = 0.0..=5.0;
    pub const PASSES: RangeInclusive<u32> = 1..=6;
    pub const WORK_SCALE: RangeInclusive<f32> = 0.1..=1.0;
    pub const LIGHT: RangeInclusive<f32> = -1.0..=2.0;
    pub const TEXTURE: RangeInclusive<f32> = 0.0..=2.0;
    pub const SKIN_TEXTURE: RangeInclusive<f32> = -1.0..=2.5;
    pub const KEEP_COLORS: RangeInclusive<f32> = 0.0..=1.0;
    pub const STABILITY: RangeInclusive<f32> = 0.0..=1.0;
    pub const STABILITY_TOLERANCE: RangeInclusive<f32> = 0.0..=1.0;
}

impl Detail {
    /// How much less RCAS shows at half its strength than half of what it shows at full strength: its result is
    /// `strength / (1 - BEND * strength)`, measured on films and streams enlarged from 1080 to 2160 lines.
    const BEND: f32 = 2.0 / 3.0;

    /// The strength RCAS is given. Its own scale hardly shows anything on its first half.
    pub fn sharpness_strength(&self) -> f32 {
        let shown = self.sharpness;
        if shown >= 1.0 { shown } else { shown / (1.0 - Self::BEND + Self::BEND * shown) }
    }

    /// Of every amount.
    pub const AMOUNT: RangeInclusive<f32> = 0.0..=2.0;
    pub const SHARE: RangeInclusive<f32> = 0.0..=1.0;
    pub const EDGE_THRESHOLD: RangeInclusive<f32> = 0.02..=0.3;
    pub const DEBAND_RANGE: RangeInclusive<f32> = 0.25..=4.0;
    pub const GRAIN_SIZE: RangeInclusive<f32> = 0.5..=4.0;
    pub const VIGNETTE: RangeInclusive<f32> = -1.0..=1.0;
}

impl Color {
    /// Of most amounts.
    pub const AMOUNT: RangeInclusive<f32> = -1.0..=2.0;
    pub const BRIGHTNESS: RangeInclusive<f32> = -2.0..=2.0;
    /// Past 1 the curve would turn back, and dark areas would get lighter than those around them.
    pub const CONTRAST: RangeInclusive<f32> = -1.0..=1.0;
    pub const WARMTH: RangeInclusive<f32> = -2.0..=2.0;
    pub const SHADOWS: RangeInclusive<f32> = -1.0..=1.0;
}

impl Compare {
    pub const POSITION: RangeInclusive<f32> = 0.0..=1.0;
}

impl Settings {
    pub const FRAME_LIMIT: RangeInclusive<u32> = 10..=480;

    /// Brings every value back into its documented range, for what comes from a file or a command. NaN takes the default.
    pub fn sanitized(mut self) -> Self {
        let default = Self::default();

        self.source_height = self.source_height.sanitized();
        self.frame_limit =
            self.frame_limit.map(|limit| limit.clamp(*Self::FRAME_LIMIT.start(), *Self::FRAME_LIMIT.end()));
        fix(&mut self.compare.position, Compare::POSITION, default.compare.position);
        self.neural.sanitize(&default.neural);
        self.repeat.sanitize(&default.repeat);
        self.change.sanitize();
        self.detail.sanitize(&default.detail);
        self.color.sanitize(&default.color);
        self.tone.sanitize();
        self.mixer.sanitize();
        self.wheels.sanitize();
        self.primaries.sanitize();
        self.lut.sanitize();
        self.shortcuts.sanitize();

        self
    }
}

impl Neural {
    fn sanitize(&mut self, default: &Self) {
        self.passes = self.passes.clamp(*Self::PASSES.start(), *Self::PASSES.end());
        fix(&mut self.intensity, Self::INTENSITY, default.intensity);
        fix(&mut self.work_scale, Self::WORK_SCALE, default.work_scale);
        fix(&mut self.light, Self::LIGHT, default.light);
        fix(&mut self.texture, Self::TEXTURE, default.texture);
        fix(&mut self.skin_texture, Self::SKIN_TEXTURE, default.skin_texture);
        fix(&mut self.keep_colors, Self::KEEP_COLORS, default.keep_colors);
        fix(&mut self.stability, Self::STABILITY, default.stability);
        fix(&mut self.stability_tolerance, Self::STABILITY_TOLERANCE, default.stability_tolerance);
    }
}

impl Repeat {
    fn sanitize(&mut self, default: &Self) {
        fix(&mut self.pass_light, Neural::LIGHT, default.pass_light);
        fix(&mut self.pass_texture, Neural::TEXTURE, default.pass_texture);
        fix(&mut self.pass_skin_texture, Neural::SKIN_TEXTURE, default.pass_skin_texture);
    }
}

impl Detail {
    fn sanitize(&mut self, default: &Self) {
        fix(&mut self.sharpness, Self::AMOUNT, default.sharpness);
        fix(&mut self.deband, Self::AMOUNT, default.deband);
        fix(&mut self.edge_smoothing, Self::SHARE, default.edge_smoothing);
        fix(&mut self.edge_threshold, Self::EDGE_THRESHOLD, default.edge_threshold);
        fix(&mut self.deband_range, Self::DEBAND_RANGE, default.deband_range);
        fix(&mut self.grain_size, Self::GRAIN_SIZE, default.grain_size);
        fix(&mut self.grain_color, Self::SHARE, default.grain_color);
        fix(&mut self.vignette, Self::VIGNETTE, default.vignette);
        fix(&mut self.grain, Self::AMOUNT, default.grain);
    }
}

impl Color {
    fn sanitize(&mut self, default: &Self) {
        fix(&mut self.brightness, Self::BRIGHTNESS, default.brightness);
        fix(&mut self.contrast, Self::CONTRAST, default.contrast);
        fix(&mut self.saturation, Self::AMOUNT, default.saturation);
        fix(&mut self.vibrance, Self::AMOUNT, default.vibrance);
        fix(&mut self.warmth, Self::WARMTH, default.warmth);
        fix(&mut self.shadows, Self::SHADOWS, default.shadows);
    }
}

fn fix(value: &mut f32, range: RangeInclusive<f32>, default: f32) {
    *value = if value.is_nan() { default } else { value.clamp(*range.start(), *range.end()) };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What RCAS shows at a strength is measured: see `Detail::BEND`.
    #[test]
    fn each_part_of_the_sharpness_shows_as_much_as_the_others() {
        let shown = |strength: f32| strength * (1.0 - Detail::BEND) / (1.0 - Detail::BEND * strength);

        for sharpness in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let strength = Detail { sharpness, ..Detail::default() }.sharpness_strength();
            assert!((shown(strength) - sharpness).abs() < 1e-6, "{sharpness}");
        }
        assert_eq!(Detail { sharpness: 1.7, ..Detail::default() }.sharpness_strength(), 1.7);
    }
}
