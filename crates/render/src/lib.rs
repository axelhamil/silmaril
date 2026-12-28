//! The image pipeline: downscale to the source size, optional neural pass, FSR 1 upscale (EASU) and sharpen (RCAS).
//!
//! One frame goes through `to_source` (area average), `denoise`, the network, `stability` and `blend`, `smooth_edges`,
//! `deband`, the upscaler (`upscale`), then `present`, which does the letterbox, RCAS, the grading, the grain, the
//! comparison and the stats in a single draw. A pass whose setting is neutral is not recorded at all.

mod gpu;
mod layout;
mod motion;
mod neural;
mod pacer;
mod params;
mod passes;
mod recorder;
mod renderer;
mod stability;
mod targets;
mod text;
mod timer;
mod upscale;

pub use gpu::Gpu;
pub use neural::NeuralState;
pub use renderer::{Renderer, Stats};
pub use timer::Timing;
pub use upscale::UpscalerState;
