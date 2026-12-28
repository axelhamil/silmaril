//! Every setting of the picture, shared by the renderer, the command line and the control panel.

mod domain;

pub use domain::catalog::{
    self as setting_catalog, choice, fold, key as setting_key, search as setting_search, step, view_mode,
};
pub use domain::change::Change;
pub use domain::curve::{Curve, Spline};
pub use domain::grade::{Curves, Lut, LutInput, Mixer, Primaries, Tone, Wheels};
pub use domain::order::{Block, Order};
pub use domain::preset::{self, book as preset_book};
pub use domain::shortcuts::Shortcuts;
pub use domain::source_height::SourceHeight;
pub use domain::values::{
    Color, Compare, Detail, MotionSearch, Network, Neural, OutputSize, Repeat, Settings, SizeLimit, SourceRange,
    StabilityMethod, Style, Upscaler, VideoQuality,
};
pub use domain::{chain_advice, cost, history};
