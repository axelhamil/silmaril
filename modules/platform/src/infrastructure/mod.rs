//! One folder per system, behind the same names.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
pub use linux::{Browser, Session, check, mechanism, windows};
#[cfg(target_os = "macos")]
pub use macos::{Browser, Session, check, mechanism, windows};
