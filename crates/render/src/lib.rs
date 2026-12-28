//! The image pipeline: back to the size of the video, the blocks of the chain in the order of the settings, then the
//! final draw.
//!
//! `to_source` (area average) comes first. [`Order`](silmaril_settings::Order) gives the order of the blocks in between,
//! which `plan` turns into passes: denoise, the network with `stability`, `split` and `blend`, deband, the upscaler (`upscale`),
//! sharpness (RCAS) and grading. `present` comes last and does the letterbox, the grain, the comparison and the stats in
//! a single draw, along with sharpness and grading when they are the last blocks. A pass whose setting is neutral is
//! not recorded at all.
//!
//! To add a filter: a variant in [`Block`](silmaril_settings::Block), its condition in `plan`, its `Draw` and its line in
//! `Processing::run`.

mod anime4k;
mod download;
mod engine;
mod gpu;
mod grade;
mod layout;
mod light;
mod local;
mod motion;
mod neural;
mod params;
mod passes;
mod picture_rows;
mod plan;
mod processing;
mod recorder;
mod renderer;
mod row_reader;
mod settling;
mod split;
mod stability;
mod targets;
mod text;
mod timer;
mod upscale;

pub use download::Download;
pub use engine::EngineState;
pub use gpu::{Gpu, graphics_cards};
pub use picture_rows::PictureRows;
pub use renderer::{Renderer, Stats};
pub use row_reader::RowReader;
pub use timer::{Stage, Timing};
