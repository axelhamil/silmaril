//! DLSS 5 Neural Rendering on Vulkan, through the vendored OpenDLSS-NR engine.
//!
//! The crate compiles everywhere. Off Linux, [`SUPPORTED`] is false and [`NeuralPass::new`] always fails, so callers
//! need no `cfg`. It never ships, downloads or loads an NVIDIA binary: [`model::import`] only parses the weights out
//! of a file the user owns.

mod domain;
mod infrastructure;

pub use domain::conditioning::Conditioning;
pub use infrastructure::engine::pass::NeuralPass;
pub use infrastructure::folder as model;
pub use infrastructure::vulkan::device::{DeviceFeatures, Unsupported, check_device, required_extensions};
pub use infrastructure::vulkan::flow::{FlowHandles, OpticalFlow};
pub use infrastructure::vulkan::handles::VulkanHandles;

/// Whether this build carries the engine.
pub const SUPPORTED: bool = cfg!(target_os = "linux");
