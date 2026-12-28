use crate::{application::error::AppResult, application::package_offer::PackageOffer};

/// NVIDIA's package for RTX Video, which only the user can install.
pub trait VideoPackage: Send + Sync {
    /// Fails where RTX Video cannot run.
    fn offer(&self) -> AppResult<PackageOffer>;
    fn is_installed(&self) -> bool;
    /// Fails, with what to do, when the overlay would refuse the files of the installed package. Quick.
    fn check(&self) -> AppResult<()>;
    /// Downloads it from NVIDIA and checks it. A failure leaves nothing behind.
    fn install(&self, on_progress: &mut dyn FnMut(u64)) -> AppResult<()>;
    /// Returns whether there was one.
    fn remove(&self) -> AppResult<bool>;
}
