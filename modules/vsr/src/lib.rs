//! NVIDIA RTX Video Super Resolution: enlarges a picture with the network of NVIDIA's Video Effects library.
//!
//! The crate compiles everywhere and links to nothing of NVIDIA: the libraries are loaded at run time from the
//! [`Package`] the user installed. Off Linux, [`SUPPORTED`] is false and [`LoadedEffect::new`] always fails, so
//! callers need no `cfg`. Nothing here ships a file of that package, and [`InstallRtxVideo`] downloads it from NVIDIA only
//! once the user agreed to its licence.

mod application;
mod domain;
mod infrastructure;

pub use application::{
    error::{VsrError, VsrResult},
    ports::video_package::VideoPackage,
    use_cases::{
        install_rtx_video::{InstallOutcome, InstallRtxVideo},
        remove_rtx_video::RemoveRtxVideo,
    },
};
pub use domain::{
    level::Level,
    package::{
        events::{RtxVideoInstalled, RtxVideoRemoved},
        offer::{LICENSE_NOTICE, PackageOffer, megabytes},
    },
};
pub use infrastructure::{
    cuda::{LoadedEffect, PictureBuffer, SuperResolution, VulkanDevice},
    folder::{package::Package, package_folder::PackageFolder},
};

/// Whether this build carries the engine.
pub const SUPPORTED: bool = cfg!(all(target_os = "linux", target_arch = "x86_64"));
