//! The effect as the caller sees it: Vulkan buffers in, NVIDIA's network on CUDA.

use ash::vk;

use super::engine;
use crate::{Level, Package};

/// The device the caller draws with, opened with `VK_KHR_external_memory_fd`.
#[derive(Clone)]
pub struct VulkanDevice {
    pub instance: ash::Instance,
    pub physical_device: vk::PhysicalDevice,
    pub device: ash::Device,
}

/// A picture in a buffer that Vulkan copies from and to: RGBA, 8 bits each, sRGB-encoded, row by row.
#[derive(Clone, Copy, Debug)]
pub struct PictureBuffer {
    pub buffer: vk::Buffer,
    pub bytes: u64,
    /// From the start of a row to the start of the next, a multiple of 256.
    pub row_bytes: u32,
}

/// The effect for one input size, one output size and one level.
pub struct SuperResolution {
    effect: engine::Effect,
}

impl SuperResolution {
    /// Loads the libraries the first time, then the network. Takes a noticeable time: never call it per frame.
    ///
    /// # Safety
    /// The handles of `device` must be live and outlive the effect. Before the drop, the caller's own work on
    /// [`Self::input`] and [`Self::output`] must be complete: the drop frees them.
    pub unsafe fn new(
        device: VulkanDevice,
        package: &Package,
        input: (u32, u32),
        output: (u32, u32),
        level: Level,
    ) -> anyhow::Result<Self> {
        // SAFETY: the same contract.
        let effect = unsafe { engine::Effect::new(device, package, input, output, level) }?;
        Ok(Self { effect })
    }

    /// To fill before [`Self::run`].
    pub fn input(&self) -> PictureBuffer {
        self.effect.input()
    }

    /// To read after [`Self::run`].
    pub fn output(&self) -> PictureBuffer {
        self.effect.output()
    }

    /// Enlarges what the input holds and waits for the result. The caller's work that writes the input must be complete,
    /// and a memory barrier must guard what reads the output.
    pub fn run(&mut self) -> anyhow::Result<()> {
        self.effect.run()
    }
}
