//! DLSS 5 Neural Rendering on Vulkan, through the vendored OpenDLSS-NR engine.
//!
//! The crate compiles everywhere. Off Linux, [`SUPPORTED`] is false and [`NeuralPass::new`] always fails, so callers
//! need no `cfg`. It never ships, downloads or loads an NVIDIA binary: [`model::import`] only parses the weights out
//! of a file the user owns.

pub mod model;

use std::ffi::CStr;

use ash::vk;

/// Whether this build carries the engine.
pub const SUPPORTED: bool = cfg!(target_os = "linux");

/// The Vulkan device the caller already created, with [`required_extensions`] and the matching features enabled.
/// Everything must outlive the pass.
#[derive(Clone, Copy)]
pub struct VulkanHandles {
    pub instance: vk::Instance,
    pub physical_device: vk::PhysicalDevice,
    pub device: vk::Device,
    pub queue_family: u32,
    pub queue_index: u32,
}

/// Device extensions the engine needs. A device lacking one cannot run it.
pub fn required_extensions() -> &'static [&'static CStr] {
    &[]
}

/// Conditioning of one frame. The defaults are those of the reference implementation.
#[derive(Clone, Copy, Debug)]
pub struct Conditioning {
    pub local_tone: f32,
    pub local_structure: f32,
    pub skin_structure: f32,
}

impl Default for Conditioning {
    fn default() -> Self {
        Self { local_tone: 1.0, local_structure: 1.0, skin_structure: -1.0 }
    }
}

/// One network at one resolution.
pub struct NeuralPass {
    _private: (),
}

impl NeuralPass {
    /// Loads the weights, uploads them and warms the pipelines up. Takes seconds: never call it per frame.
    ///
    /// # Safety
    /// `handles` must be live, created with the required extensions and features, and outlive the pass.
    pub unsafe fn new(
        _handles: VulkanHandles,
        _model: &model::Model,
        _width: u32,
        _height: u32,
    ) -> anyhow::Result<Self> {
        anyhow::bail!("not implemented")
    }

    /// Storage buffer to fill before [`Self::run`]: `width * height` RGBA `f32`, sRGB-encoded in 0..=1, row major.
    pub fn input(&self) -> vk::Buffer {
        vk::Buffer::null()
    }

    /// Storage buffer to read after [`Self::run`]: `full_size().0 * full_size().1` RGBA `f32`, row major.
    /// The enhanced colour is `clamp(input.rgb + output.rgb / 4, 0, 1)`; alpha is the temporal blend logit.
    pub fn output(&self) -> vk::Buffer {
        vk::Buffer::null()
    }

    /// Size of the padded field, whose width is the row stride of [`Self::output`].
    pub fn full_size(&self) -> (u32, u32) {
        (0, 0)
    }

    /// Submits the network on the queue and waits for it. A full memory barrier guards both ends, so a compute pass
    /// submitted before may write the input and one submitted after may read the output.
    ///
    /// # Safety
    /// The queue must not be used by another thread during the call.
    pub unsafe fn run(&mut self, _conditioning: &Conditioning, _seed: u32) -> anyhow::Result<()> {
        anyhow::bail!("not implemented")
    }
}
