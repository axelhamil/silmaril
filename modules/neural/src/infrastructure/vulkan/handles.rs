//! What the engine borrows from the caller's device.

use ash::vk;

#[cfg(doc)]
use super::device::{DeviceFeatures, required_extensions};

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
