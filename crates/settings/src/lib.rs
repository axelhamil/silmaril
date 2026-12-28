//! Every setting of the picture, shared by the renderer, the command line and the control panel.

mod chain;
mod choice;

use serde::{Deserialize, Serialize};

pub use chain::{Block, Chain};
pub use choice::{Choice, ChoiceOption};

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
    Low,
    Medium,
    #[default]
    High,
    Ultra,
    /// For a source without compression artifacts, which it does not look for.
    Clean,
}

/// What the network's work scale is a share of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WorkSize {
    /// The source, or about 1080 lines when it has more.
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

/// A missing field takes its default, so an older file always loads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Settings {
    /// False shows the capture untouched.
    pub enabled: bool,
    /// Height the frame is brought down to before anything else: the real height of the video. `None` keeps the capture.
    pub source_height: Option<u32>,
    /// The order of the blocks between the source and the output.
    pub chain: Chain,
    pub upscaler: Upscaler,
    /// Only for [`Upscaler::RtxVideo`].
    pub rtx_video_quality: VideoQuality,
    pub output_size: OutputSize,
    /// Frames per second to process at most. `None` follows the source.
    pub frame_limit: Option<u32>,
    pub neural: Neural,
    pub detail: Detail,
    pub color: Color,
    pub compare: Compare,
    /// Shows the frame rate and the GPU time in a corner.
    pub show_stats: bool,
}

/// The DLSS 5 pass.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Neural {
    pub enabled: bool,
    pub network: Network,
    /// Blend towards the network's picture, 0..=1.
    pub intensity: f32,
    /// How many times the network runs on its own result, 1..=4. Each pass costs as much as the first.
    pub passes: u32,
    pub style: Style,
    pub work_size: WorkSize,
    /// Share of `work_size` the network works at, 0.25..=1. Lower is faster.
    pub work_scale: f32,
    /// Conditioning of the network, -1..=1.
    pub local_tone: f32,
    /// Conditioning of the network, 0..=1.
    pub local_structure: f32,
    /// Conditioning of the network on skin, 0..=1. Below 0, it follows `local_structure`.
    pub skin_structure: f32,
    /// How much of the source's hue and saturation is kept, 0..=1. At 1 the network only changes detail and light.
    pub keep_colors: f32,
    /// How much the network's change is averaged over time, 0..=1, so that detail stops shimmering. 0 skips the passes.
    pub stability: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Detail {
    /// RCAS strength, 0..=1. 0 skips the pass.
    pub sharpness: f32,
    /// Removes compression noise, 0..=1. 0 skips the pass.
    pub denoise: f32,
    /// Firms up the soft lines of animation with a small network of Anime4K. False skips the pass.
    pub restore: bool,
    /// Hides the banding of flat gradients, 0..=1. 0 skips the pass.
    pub deband: f32,
    /// Film grain, 0..=1.
    pub grain: f32,
}

/// Grading of the result. Every value is neutral at 0 and goes from -1 to 1.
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
            source_height: Some(1080),
            chain: Chain::default(),
            upscaler: Upscaler::default(),
            rtx_video_quality: VideoQuality::default(),
            output_size: OutputSize::default(),
            frame_limit: None,
            neural: Neural::default(),
            detail: Detail::default(),
            color: Color::default(),
            compare: Compare::default(),
            show_stats: false,
        }
    }
}

impl Default for Neural {
    fn default() -> Self {
        Self {
            enabled: true,
            network: Network::default(),
            intensity: 0.7,
            passes: 1,
            style: Style::default(),
            work_size: WorkSize::default(),
            work_scale: 1.0,
            local_tone: 1.0,
            local_structure: 1.0,
            skin_structure: -1.0,
            keep_colors: 1.0,
            stability: 0.8,
        }
    }
}

impl Default for Detail {
    fn default() -> Self {
        Self { sharpness: 0.6, denoise: 0.0, restore: false, deband: 0.0, grain: 0.0 }
    }
}

impl Default for Compare {
    fn default() -> Self {
        Self { enabled: false, position: 0.5 }
    }
}

impl Settings {
    /// Brings every value back into its documented range, for what comes from a file or a command. NaN takes the default.
    pub fn sanitized(mut self) -> Self {
        let default = Self::default();
        let fix = |value: &mut f32, min: f32, max: f32, default: f32| {
            *value = if value.is_nan() { default } else { value.clamp(min, max) };
        };

        self.source_height = self.source_height.map(|height| height.clamp(144, 4320));
        self.frame_limit = self.frame_limit.map(|limit| limit.clamp(10, 480));
        self.neural.passes = self.neural.passes.clamp(1, 4);

        fix(&mut self.neural.intensity, 0.0, 1.0, default.neural.intensity);
        fix(&mut self.neural.work_scale, 0.25, 1.0, default.neural.work_scale);
        fix(&mut self.neural.local_tone, -1.0, 1.0, default.neural.local_tone);
        fix(&mut self.neural.local_structure, 0.0, 1.0, default.neural.local_structure);
        fix(&mut self.neural.skin_structure, -1.0, 1.0, default.neural.skin_structure);
        fix(&mut self.neural.keep_colors, 0.0, 1.0, default.neural.keep_colors);
        fix(&mut self.neural.stability, 0.0, 1.0, default.neural.stability);

        fix(&mut self.detail.sharpness, 0.0, 1.0, default.detail.sharpness);
        fix(&mut self.detail.denoise, 0.0, 1.0, 0.0);
        fix(&mut self.detail.deband, 0.0, 1.0, 0.0);
        fix(&mut self.detail.grain, 0.0, 1.0, 0.0);

        fix(&mut self.color.brightness, -1.0, 1.0, 0.0);
        fix(&mut self.color.contrast, -1.0, 1.0, 0.0);
        fix(&mut self.color.saturation, -1.0, 1.0, 0.0);
        fix(&mut self.color.vibrance, -1.0, 1.0, 0.0);
        fix(&mut self.color.warmth, -1.0, 1.0, 0.0);
        fix(&mut self.color.shadows, -1.0, 1.0, 0.0);

        fix(&mut self.compare.position, 0.0, 1.0, 0.5);

        self
    }
}
