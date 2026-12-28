//! NVIDIA RTX Video Super Resolution: enlarges a picture with the network of NVIDIA's Video Effects library.
//!
//! The crate compiles everywhere and links to nothing of NVIDIA: the libraries are loaded at run time from the
//! [`Package`] the user installed. Off Linux, [`SUPPORTED`] is false and [`SuperResolution::new`] always fails, so
//! callers need no `cfg`. Nothing here downloads or ships a file of that package.

mod domain;
mod infrastructure;

pub use domain::level::Level;
pub use domain::release::{RELEASE, Release};
pub use infrastructure::cuda::{PictureBuffer, SuperResolution, VulkanDevice};
pub use infrastructure::folder::package::Package;

/// Whether this build carries the engine.
pub const SUPPORTED: bool = cfg!(all(target_os = "linux", target_arch = "x86_64"));
