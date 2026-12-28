//! Finer grading than [`crate::Color`]. Every group is neutral by default.

pub mod curve;

use serde::{Deserialize, Serialize};

use crate::domain::{grade::curve::Curve, settings::amounts::amounts};

amounts! {
    /// Light, tint and the parts of the tone curve.
    Tone {
        /// In stops.
        exposure, EXPOSURE: 0.0 in -5.0..=5.0;
        highlights, HIGHLIGHTS: 0.0 in -1.0..=1.0;
        /// The very lightest areas.
        whites, WHITES: 0.0 in -1.0..=1.0;
        /// The very darkest areas.
        blacks, BLACKS: 0.0 in -1.0..=1.0;
        /// What is this dark or darker becomes black.
        black_point, BLACK_POINT: 0.0 in 0.0..=0.45;
        /// What is this close to white, or closer, becomes white.
        white_point, WHITE_POINT: 0.0 in 0.0..=0.45;
        /// Green below 0, magenta above.
        tint, TINT: 0.0 in -2.0..=2.0;
        /// Turns every hue, in degrees.
        hue, HUE: 0.0 in -180.0..=180.0;
    }
}

amounts! {
    /// 8 ranges of hue, each with its own hue, saturation and light.
    Mixer {
        red_hue, RED_HUE: 0.0 in -1.0..=1.0;
        orange_hue, ORANGE_HUE: 0.0 in -1.0..=1.0;
        yellow_hue, YELLOW_HUE: 0.0 in -1.0..=1.0;
        green_hue, GREEN_HUE: 0.0 in -1.0..=1.0;
        aqua_hue, AQUA_HUE: 0.0 in -1.0..=1.0;
        blue_hue, BLUE_HUE: 0.0 in -1.0..=1.0;
        purple_hue, PURPLE_HUE: 0.0 in -1.0..=1.0;
        magenta_hue, MAGENTA_HUE: 0.0 in -1.0..=1.0;
        red_saturation, RED_SATURATION: 0.0 in -1.0..=1.0;
        orange_saturation, ORANGE_SATURATION: 0.0 in -1.0..=1.0;
        yellow_saturation, YELLOW_SATURATION: 0.0 in -1.0..=1.0;
        green_saturation, GREEN_SATURATION: 0.0 in -1.0..=1.0;
        aqua_saturation, AQUA_SATURATION: 0.0 in -1.0..=1.0;
        blue_saturation, BLUE_SATURATION: 0.0 in -1.0..=1.0;
        purple_saturation, PURPLE_SATURATION: 0.0 in -1.0..=1.0;
        magenta_saturation, MAGENTA_SATURATION: 0.0 in -1.0..=1.0;
        red_light, RED_LIGHT: 0.0 in -1.0..=1.0;
        orange_light, ORANGE_LIGHT: 0.0 in -1.0..=1.0;
        yellow_light, YELLOW_LIGHT: 0.0 in -1.0..=1.0;
        green_light, GREEN_LIGHT: 0.0 in -1.0..=1.0;
        aqua_light, AQUA_LIGHT: 0.0 in -1.0..=1.0;
        blue_light, BLUE_LIGHT: 0.0 in -1.0..=1.0;
        purple_light, PURPLE_LIGHT: 0.0 in -1.0..=1.0;
        magenta_light, MAGENTA_LIGHT: 0.0 in -1.0..=1.0;
    }
}

amounts! {
    /// A color and a light for the shadows, the mid tones, the highlights and everything.
    Wheels {
        /// In degrees.
        shadows_hue, SHADOWS_HUE: 0.0 in 0.0..=360.0;
        shadows_saturation, SHADOWS_SATURATION: 0.0 in 0.0..=1.0;
        shadows_light, SHADOWS_LIGHT: 0.0 in -1.0..=1.0;
        /// In degrees.
        midtones_hue, MIDTONES_HUE: 0.0 in 0.0..=360.0;
        midtones_saturation, MIDTONES_SATURATION: 0.0 in 0.0..=1.0;
        midtones_light, MIDTONES_LIGHT: 0.0 in -1.0..=1.0;
        /// In degrees.
        highlights_hue, HIGHLIGHTS_HUE: 0.0 in 0.0..=360.0;
        highlights_saturation, HIGHLIGHTS_SATURATION: 0.0 in 0.0..=1.0;
        highlights_light, HIGHLIGHTS_LIGHT: 0.0 in -1.0..=1.0;
        /// In degrees.
        global_hue, GLOBAL_HUE: 0.0 in 0.0..=360.0;
        global_saturation, GLOBAL_SATURATION: 0.0 in 0.0..=1.0;
        global_light, GLOBAL_LIGHT: 0.0 in -1.0..=1.0;
    }
}

amounts! {
    /// What red, green and blue mean, for the whole picture.
    Primaries {
        red_hue, RED_HUE: 0.0 in -1.0..=1.0;
        red_saturation, RED_SATURATION: 0.0 in -1.0..=1.0;
        green_hue, GREEN_HUE: 0.0 in -1.0..=1.0;
        green_saturation, GREEN_SATURATION: 0.0 in -1.0..=1.0;
        blue_hue, BLUE_HUE: 0.0 in -1.0..=1.0;
        blue_saturation, BLUE_SATURATION: 0.0 in -1.0..=1.0;
    }
}

/// Free curves. `luma` moves the light alone, `all` the 3 colors together, which also changes the saturation.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Curves {
    pub all: Curve,
    pub luma: Curve,
    pub red: Curve,
    pub green: Curve,
    pub blue: Curve,
}

/// How a LUT file expects the picture to be written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LutInput {
    #[default]
    Srgb,
    /// The logarithmic curve of film scans.
    Cineon,
    /// The curve of HDR video, with white at 203 nits.
    Pq,
}

/// A look from a `.cube` file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Lut {
    /// Its full path. Empty for none.
    pub file: String,
    pub strength: f32,
    pub input: LutInput,
}

impl Default for Lut {
    fn default() -> Self {
        Self { file: String::new(), strength: 1.0, input: LutInput::default() }
    }
}

impl Lut {
    pub const STRENGTH: std::ops::RangeInclusive<f32> = 0.0..=1.0;

    pub(crate) fn sanitize(&mut self) {
        crate::domain::settings::fix(&mut self.strength, Self::STRENGTH, 1.0);
    }
}
