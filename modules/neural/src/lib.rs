//! DLSS 5 Neural Rendering on Vulkan, through the vendored OpenDLSS-NR engine.
//!
//! The crate compiles everywhere. Off Linux, [`SUPPORTED`] is false and [`NeuralPass::new`] always fails, so callers
//! need no `cfg`. It never ships, downloads or loads an NVIDIA binary: [`model::import`] only parses the weights out
//! of a file the user owns.

mod application;
mod domain;
mod infrastructure;

pub use application::{
    error::{NeuralError, NeuralResult},
    ports::model_repository::ModelRepository,
    use_cases::import_model::ImportModel,
};
pub use ash::vk::Buffer as RawBuffer;
pub use domain::{conditioning::Conditioning, model::events::ModelImported};
pub use infrastructure::{
    engine::pass::NeuralPass,
    folder::{self as model, model_folder::ModelFolder},
    vulkan::{
        device::{DeviceFeatures, Unsupported, check_device, required_extensions},
        flow::{FlowHandles, OpticalFlow},
        handles::VulkanHandles,
    },
};

/// Whether this build carries the engine.
pub const SUPPORTED: bool = cfg!(target_os = "linux");
