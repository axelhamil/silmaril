//! Vulkan and CUDA share the pictures, the Video Effects library enlarges them.

mod cuda;
mod memory;
mod vfx;

use std::sync::{Arc, Mutex, PoisonError};

use anyhow::Context as _;
use ash::vk;

use self::{
    cuda::{Context, Driver},
    memory::SharedBuffer,
    vfx::{SuperResolution, Vfx},
};
use crate::{Level, Package, PictureBuffer, VulkanDevice};

/// Fields drop in this order: the effect, then its buffers.
pub struct Effect {
    effect: SuperResolution,
    input: SharedBuffer,
    output: SharedBuffer,
    context: Arc<Context>,
}

impl Effect {
    /// # Safety
    /// As [`crate::SuperResolution::new`].
    pub unsafe fn new(
        vulkan: VulkanDevice,
        package: &Package,
        input: (u32, u32),
        output: (u32, u32),
        level: Level,
    ) -> anyhow::Result<Self> {
        let libraries = libraries(package)?;
        // SAFETY: the caller vouches for the handles.
        let context = Context::new(&libraries.cuda, unsafe { gpu_uuid(&vulkan) })?;

        // SAFETY: the same contract.
        let input = unsafe { SharedBuffer::new(vulkan.clone(), context.clone(), input) }?;
        // SAFETY: the same contract.
        let output = unsafe { SharedBuffer::new(vulkan, context.clone(), output) }?;
        // SAFETY: `Context::new` made the context current, and the effect is the first field to drop.
        let effect =
            unsafe { SuperResolution::new(&libraries.vfx, context.clone(), &input, &output, quality_level(level)) }?;

        Ok(Self { effect, input, output, context })
    }

    pub fn input(&self) -> PictureBuffer {
        self.input.picture()
    }

    pub fn output(&self) -> PictureBuffer {
        self.output.picture()
    }

    /// The video memory no program holds, in bytes.
    pub fn free_memory(&self) -> anyhow::Result<u64> {
        self.context.make_current()?;
        self.context.free_memory()
    }

    pub fn run(&mut self) -> anyhow::Result<()> {
        self.effect.run()
    }
}

struct Libraries {
    cuda: Driver,
    vfx: Vfx,
}

/// Loaded once and for good: they start threads and register handlers, and are not made to be unloaded. A failure is
/// not kept, as an installation may fix it.
fn libraries(package: &Package) -> anyhow::Result<&'static Libraries> {
    static LOADED: Mutex<Option<&'static Libraries>> = Mutex::new(None);

    let mut loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(libraries) = *loaded {
        return Ok(libraries);
    }

    let cuda = Driver::load()?;
    let vfx = Vfx::load(package).context("RTX Video does not load")?;
    let libraries: &'static Libraries = Box::leak(Box::new(Libraries { cuda, vfx }));
    *loaded = Some(libraries);
    Ok(libraries)
}

/// The values of `QualityLevel`.
fn quality_level(level: Level) -> u32 {
    match level {
        Level::Low => 1,
        Level::Medium => 2,
        Level::High => 3,
        Level::Ultra => 4,
    }
}

/// # Safety
/// The handles are live.
unsafe fn gpu_uuid(vulkan: &VulkanDevice) -> [u8; vk::UUID_SIZE] {
    let mut identity = vk::PhysicalDeviceIDProperties::default();
    let mut properties = vk::PhysicalDeviceProperties2::default().push_next(&mut identity);
    // SAFETY: vouched by the caller, and wgpu asks for Vulkan 1.1 at least.
    unsafe { vulkan.instance.get_physical_device_properties2(vulkan.physical_device, &mut properties) };
    identity.device_uuid
}
