//! One folder per system, behind the same names.

pub mod contract;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
use linux as system;
#[cfg(target_os = "macos")]
use macos as system;

#[cfg(doc)]
use contract::Platform;

use crate::{Mechanism, Target, WindowInfo};

pub use system::{Browser, Session};

pub fn mechanism() -> anyhow::Result<Mechanism> {
    system::mechanism()
}

/// Lists the windows that can be enhanced.
pub fn windows() -> anyhow::Result<Vec<WindowInfo>> {
    system::windows()
}

/// Fails, with the reason, when [`Session::open`] would not find the target.
pub fn check(target: &Target) -> anyhow::Result<()> {
    system::check(target)
}
