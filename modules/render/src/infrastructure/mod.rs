#[cfg(target_os = "linux")]
#[path = "vulkan/linux.rs"]
pub mod interop;

#[cfg(not(target_os = "linux"))]
#[path = "vulkan/fallback.rs"]
pub mod interop;

pub mod wgpu;
