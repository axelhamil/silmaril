//! The image pipeline: back to the size of the video, the blocks of the chain in the order of the settings, then the
//! final draw.
//!
//! `to_source` (area average) comes first. [`Order`](silmaril_settings::Order) gives the order of the blocks in between,
//! which `plan` turns into passes: edge smoothing, restore, the network with `stability` and `blend`, deband, the upscaler
//! (`upscale`), sharpness (RCAS) and color (`grade`). `present` comes last and does the letterbox, the grain, the
//! vignette, the comparison and the stats in a single draw, along with sharpness when it is the last block. A pass whose
//! setting is neutral is not recorded at all.
//!
//! To add a filter: a variant in [`Block`](silmaril_settings::Block), its condition in `plan`, its `Draw` and its line in
//! `Processing::run`.

mod domain;
mod infrastructure;

pub use domain::picture_rows::PictureRows;
pub use infrastructure::wgpu::download::Download;
pub use infrastructure::wgpu::engine::EngineState;
pub use infrastructure::wgpu::gpu::{Gpu, graphics_cards};
pub use infrastructure::wgpu::renderer::{Renderer, Stats};
pub use infrastructure::wgpu::row_reader::RowReader;
pub use infrastructure::wgpu::timer::{Stage, Timing};
