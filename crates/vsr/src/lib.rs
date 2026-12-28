//! NVIDIA RTX Video Super Resolution: enlarges a picture with the network of NVIDIA's Video Effects library.
//!
//! The crate compiles everywhere and links to nothing of NVIDIA: the libraries are loaded at run time from the
//! [`Package`] the user installed. Off Linux, [`SUPPORTED`] is false and [`SuperResolution::new`] always fails, so
//! callers need no `cfg`. Nothing here downloads or ships a file of that package.

#[cfg_attr(all(target_os = "linux", target_arch = "x86_64"), path = "engine/linux/mod.rs")]
#[cfg_attr(not(all(target_os = "linux", target_arch = "x86_64")), path = "engine/unsupported.rs")]
mod engine;
mod memory;
mod package;

use ash::vk;

pub use package::{Package, RELEASE, Release};

/// Whether this build carries the engine.
pub const SUPPORTED: bool = cfg!(all(target_os = "linux", target_arch = "x86_64"));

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

/// Which network of the effect runs, from the lightest to the heaviest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Low,
    Medium,
    High,
    Ultra,
}

/// The effect with its network, before it has the memory it works in.
pub struct LoadedEffect {
    effect: engine::Effect,
    needed: u64,
}

/// The effect for one input size, one output size and one level, with all the memory it will ever take.
pub struct SuperResolution {
    effect: engine::Effect,
}

impl LoadedEffect {
    /// Loads the libraries the first time, then the network. Takes a noticeable time: never call it per frame.
    ///
    /// # Safety
    /// The handles of `device` must be live and outlive the effect. Before the drop, the caller's own work on
    /// [`SuperResolution::input`] and [`SuperResolution::output`] must be complete: the drop frees them.
    pub unsafe fn new(
        device: VulkanDevice,
        package: &Package,
        input: (u32, u32),
        output: (u32, u32),
        level: Level,
    ) -> anyhow::Result<Self> {
        // SAFETY: the same contract.
        let effect = unsafe { engine::Effect::new(device, package, input, output, level) }?;
        Ok(Self { effect, needed: memory::needed(input, output, level) })
    }

    /// Takes the working memory, or refuses when the card has too little left. Nothing else in the process may take
    /// video memory meanwhile: between the check and the use, it would take the place that was found.
    ///
    /// NVIDIA's library takes that memory on its first run and keeps it: no later run takes any. When some is missing it
    /// says nothing and computes at addresses that lead nowhere, which kills every CUDA context of the process.
    pub fn prepare(mut self) -> anyhow::Result<SuperResolution> {
        memory::check(self.effect.free_memory()?, self.needed)?;
        self.effect.run()?;
        Ok(SuperResolution { effect: self.effect })
    }
}

impl SuperResolution {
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
