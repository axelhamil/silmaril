//! DLSS 5 Neural Rendering on Vulkan, through the vendored OpenDLSS-NR engine.
//!
//! The crate compiles everywhere. Off Linux, [`SUPPORTED`] is false and [`NeuralPass::new`] always fails, so callers
//! need no `cfg`. It never ships, downloads or loads an NVIDIA binary: [`model::import`] only parses the weights out
//! of a file the user owns.

mod device;
#[cfg_attr(target_os = "linux", path = "engine/linux.rs")]
#[cfg_attr(not(target_os = "linux"), path = "engine/unsupported.rs")]
mod engine;
mod flow;
pub mod model;

use std::time::Duration;

use ash::vk;

pub use ash::vk::Buffer as RawBuffer;
pub use device::{DeviceFeatures, Unsupported, check_device, required_extensions};
pub use flow::{FlowHandles, OpticalFlow};

/// Whether this build carries the engine.
pub const SUPPORTED: bool = cfg!(target_os = "linux");

/// The Vulkan device the caller already created, with [`required_extensions`] and [`DeviceFeatures`] enabled.
/// Everything must outlive the pass. The engine only touches the queue given here: with a queue of its own, the others
/// of the device stay free for any thread. All the passes alive at a time must share one instance.
#[derive(Clone, Copy)]
pub struct VulkanHandles {
    pub instance: vk::Instance,
    pub physical_device: vk::PhysicalDevice,
    pub device: vk::Device,
    pub queue_family: u32,
    pub queue_index: u32,
}

/// Conditioning of one frame. The defaults are those of the reference implementation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Conditioning {
    pub local_tone: f32,
    pub local_structure: f32,
    /// Below 0, skin follows `local_structure`.
    pub skin_structure: f32,
    /// One of the looks the network learned, 0 to 2.
    pub style: u8,
}

impl Default for Conditioning {
    fn default() -> Self {
        Self { local_tone: 1.0, local_structure: 1.0, skin_structure: -1.0, style: 0 }
    }
}

/// One network at one resolution.
pub struct NeuralPass {
    pass: engine::Pass,
    gpu_time: Duration,
}

impl NeuralPass {
    /// Loads the weights, uploads them and warms the pipelines up. Takes seconds: never call it per frame.
    ///
    /// # Safety
    /// `handles` must be live, created with the required extensions and features, and outlive the pass. The queue
    /// `handles` names must not be used by another thread during the call, even if it fails, nor while the pass is
    /// dropped. Before the drop, the caller's own work on [`Self::input`] and [`Self::output`] must be complete: the
    /// drop frees them and only waits for the engine's queue.
    pub unsafe fn new(handles: VulkanHandles, model: &model::Model, width: u32, height: u32) -> anyhow::Result<Self> {
        model.check()?;

        // SAFETY: the same contract.
        let pass = unsafe { engine::Pass::new(handles, model, width, height) }?;
        Ok(Self { pass, gpu_time: Duration::ZERO })
    }

    /// Storage buffer to fill before [`Self::run`]: `width * height` RGBA `f32`, sRGB-encoded in 0..=1, row major.
    pub fn input(&self) -> vk::Buffer {
        self.pass.input()
    }

    /// Storage buffer to read after [`Self::run`]: `full_size().0 * full_size().1` RGBA `f32`, row major.
    /// The enhanced colour is `clamp(input.rgb + output.rgb / 4, 0, 1)`; alpha is the temporal blend logit:
    /// `clamp(sigmoid(alpha) * blend_scale, 0, 1)` is the share of the history to mix in.
    pub fn output(&self) -> vk::Buffer {
        self.pass.output()
    }

    /// The most the network lets its history weigh, learned.
    pub fn blend_scale(&self) -> f32 {
        self.pass.blend_scale()
    }

    /// Size of the padded field, whose width is the row stride of [`Self::output`].
    pub fn full_size(&self) -> (u32, u32) {
        self.pass.full_size()
    }

    /// Time the GPU spent on the last [`Self::run`].
    pub fn gpu_time(&self) -> Duration {
        self.gpu_time
    }

    /// Submits the network on the queue and waits for it. A full memory barrier guards both ends, so a compute pass
    /// submitted before may write the input and one submitted after may read the output.
    ///
    /// `history` is a storage buffer of the size and format of [`Self::input`]: the previous result of the network,
    /// moved to where things are now. Its alpha is 0 where there is none.
    ///
    /// # Safety
    /// The queue of the pass must not be used by another thread during the call. `history` must belong to the device of
    /// the pass, and live until the call returns, or until the pass is dropped if it fails.
    pub unsafe fn run(
        &mut self,
        conditioning: &Conditioning,
        seed: u32,
        history: Option<vk::Buffer>,
    ) -> anyhow::Result<()> {
        // SAFETY: the same contract.
        self.gpu_time = unsafe { self.pass.run(conditioning, seed, history) }?;
        Ok(())
    }
}
