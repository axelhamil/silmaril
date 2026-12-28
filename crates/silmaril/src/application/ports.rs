use std::path::{Path, PathBuf};

use silmaril_settings::{Network, Settings};

use super::{error::AppResult, package_offer::PackageOffer};
use crate::domain::{
    preset_book::PresetBook,
    session::{SessionStatus, WindowChoice},
    update::{UpdateRecord, Version},
    window::Window,
};

pub trait SettingsRepository: Send + Sync {
    /// The saved settings, every value in range. The defaults when nothing was saved.
    fn load(&self) -> AppResult<Settings>;
    fn save(&self, settings: &Settings) -> AppResult<()>;
}

pub trait PresetRepository: Send + Sync {
    fn load(&self) -> AppResult<PresetBook>;
    fn save(&self, book: &PresetBook) -> AppResult<()>;
}

pub trait ModelRepository: Send + Sync {
    /// Reads the networks out of an NVIDIA DLL and stores them. Takes seconds.
    fn import(&self, dll: &Path) -> AppResult<Vec<Network>>;
    fn imported(&self) -> Vec<Network>;
    /// Fails, with what to do, when the overlay would refuse the files of an imported network. Quick.
    fn check(&self, network: Network) -> AppResult<()>;
}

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

/// The overlay that may be running, in this process or in another one. Nothing running is not a failure.
pub trait SessionControl: Send + Sync {
    fn status(&self) -> AppResult<Option<SessionStatus>>;
    fn apply(&self, settings: &Settings) -> AppResult<()>;
    /// Looks again at what is installed: the networks, and the RTX Video package.
    fn reload_models(&self) -> AppResult<()>;
    /// Writes what the overlay shows into a PNG file that does not exist yet.
    fn save_picture(&self, path: &Path) -> AppResult<()>;
    /// Returns once the overlay is gone, with whether there was one.
    fn stop(&self) -> AppResult<bool>;
}

pub trait OverlayLauncher: Send + Sync {
    fn launch(&self, window: &WindowChoice, settings: Settings) -> AppResult<()>;
}

pub trait WindowCatalog: Send + Sync {
    fn windows(&self) -> AppResult<Vec<Window>>;
    /// Fails, with the reason, when an overlay would not find the window.
    fn check(&self, window: &WindowChoice) -> AppResult<()>;
    fn desktop(&self) -> AppResult<DesktopReport>;
}

/// Where the saved pictures go.
pub trait Album: Send + Sync {
    /// A file that does not exist yet, in a folder that does.
    fn next_place(&self) -> AppResult<PathBuf>;
}

/// Whether the first steps were explained already.
pub trait GuideRepository: Send + Sync {
    fn is_done(&self) -> bool;
    fn finish(&self) -> AppResult<()>;
}

/// Where the releases of Silmaril are published.
pub trait ReleaseFeed: Send + Sync {
    /// The latest release meant for everyone. Fails when there is none. Goes on the network, for seconds at most.
    fn latest(&self) -> AppResult<Version>;
}

pub trait UpdateRecordRepository: Send + Sync {
    /// An empty record when nothing was saved.
    fn load(&self) -> AppResult<UpdateRecord>;
    fn save(&self, record: &UpdateRecord) -> AppResult<()>;
}

/// How this desktop shows the effect.
pub struct DesktopReport {
    pub name: String,
    /// What the user must know when the effect cannot always follow the video, in full sentences.
    pub limit: Option<String>,
}

pub struct GpuReport {
    pub name: String,
    pub neural_unavailable: Option<String>,
    pub has_optical_flow: bool,
}

pub trait GpuProbe: Send + Sync {
    /// The names of those that can be chosen.
    fn cards(&self) -> Vec<String>;
    /// The one named `card`, or the fastest when it is empty.
    fn probe(&self, card: &str) -> AppResult<GpuReport>;
}
