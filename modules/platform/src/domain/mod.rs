//! The rules. Nothing here touches the desktop.

#[cfg(target_os = "macos")]
pub mod stack;
#[cfg(any(target_os = "linux", test))]
pub mod video_buffer;
