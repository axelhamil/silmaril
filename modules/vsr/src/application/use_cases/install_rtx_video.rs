use std::sync::Arc;

use silmaril_kit::publisher::Publisher;

use crate::{
    application::{
        error::{VsrError, VsrResult},
        ports::video_package::VideoPackage,
    },
    domain::package::{events::RtxVideoInstalled, offer::PackageOffer},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallOutcome {
    Done,
    AlreadyThere,
    /// The user did not agree to the licence: nothing was downloaded.
    Declined,
}

#[derive(Clone)]
pub struct InstallRtxVideo {
    package: Arc<dyn VideoPackage>,
    installs: Arc<dyn Publisher<RtxVideoInstalled>>,
}

impl InstallRtxVideo {
    pub fn new(package: Arc<dyn VideoPackage>, installs: Arc<dyn Publisher<RtxVideoInstalled>>) -> Self {
        Self { package, installs }
    }

    /// Downloads the package once `agrees` says so to its terms, and tells that it is there. `on_progress` hears
    /// how many bytes have arrived.
    pub fn execute(
        &self,
        agrees: impl FnOnce(&PackageOffer) -> bool,
        on_progress: &mut dyn FnMut(u64),
    ) -> VsrResult<InstallOutcome> {
        let offer = self.package.offer()?;
        if self.package.is_installed() {
            return Ok(InstallOutcome::AlreadyThere);
        }
        if !agrees(&offer) {
            return Ok(InstallOutcome::Declined);
        }

        self.package.install(on_progress)?;
        self.installs.publish(RtxVideoInstalled).map_err(VsrError::Reaction)?;

        Ok(InstallOutcome::Done)
    }
}
