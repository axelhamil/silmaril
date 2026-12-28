use std::sync::Arc;

use crate::application::{
    error::AppResult,
    package_offer::PackageOffer,
    ports::{session_control::SessionControl, video_package::VideoPackage},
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
    session: Arc<dyn SessionControl>,
}

impl InstallRtxVideo {
    pub fn new(package: Arc<dyn VideoPackage>, session: Arc<dyn SessionControl>) -> Self {
        Self { package, session }
    }

    /// Downloads the package once `agrees` says so to its terms, and hands it to the running overlay. `on_progress`
    /// hears how many bytes have arrived.
    pub fn execute(
        &self,
        agrees: impl FnOnce(&PackageOffer) -> bool,
        on_progress: &mut dyn FnMut(u64),
    ) -> AppResult<InstallOutcome> {
        let offer = self.package.offer()?;
        if self.package.is_installed() {
            return Ok(InstallOutcome::AlreadyThere);
        }
        if !agrees(&offer) {
            return Ok(InstallOutcome::Declined);
        }

        self.package.install(on_progress)?;
        self.session.reload_models()?;

        Ok(InstallOutcome::Done)
    }
}
