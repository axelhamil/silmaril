use std::sync::Arc;

use crate::application::{
    error::AppResult,
    package_offer::PackageOffer,
    ports::{SessionControl, VideoPackage},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Installation {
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
    ) -> AppResult<Installation> {
        let offer = self.package.offer()?;
        if self.package.is_installed() {
            return Ok(Installation::AlreadyThere);
        }
        if !agrees(&offer) {
            return Ok(Installation::Declined);
        }

        self.package.install(on_progress)?;
        self.session.reload_models()?;

        Ok(Installation::Done)
    }
}
