//! Ports in memory.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use silmaril_settings::{Network, Settings};

use super::start_session::StartSession;
use crate::{
    application::{
        error::{AppError, AppResult},
        package_offer::PackageOffer,
        ports::{
            album::Album,
            gpu_probe::{GpuProbe, GpuReport},
            model_repository::ModelRepository,
            overlay_launcher::OverlayLauncher,
            preset_repository::PresetRepository,
            release_feed::ReleaseFeed,
            running_overlay::RunningOverlay,
            session_control::SessionControl,
            settings_repository::SettingsRepository,
            update_record_repository::UpdateRecordRepository,
            video_package::VideoPackage,
            window_catalog::{DesktopReport, WindowCatalog},
        },
        services::live_settings::LiveSettings,
        settings_error::SettingsResult,
    },
    domain::{
        preset_book::PresetBook,
        session::{SessionStatus, WindowChoice},
        update::{UpdateRecord, Version},
        window::Window,
    },
};

/// The whole outside world: the files, and the overlay with what it was told.
#[derive(Default)]
pub struct World {
    pub settings: Mutex<Settings>,
    pub presets: Mutex<PresetBook>,
    pub models: Mutex<Vec<Network>>,
    pub has_rtx_video: Mutex<bool>,
    pub overlay: Mutex<Option<Overlay>>,
    pub pictures: Mutex<Vec<PathBuf>>,
    pub windows: Vec<Window>,
    /// The latest release, `None` when the network fails.
    pub release: Mutex<Option<&'static str>>,
    /// How many times it was asked for.
    pub release_requests: Mutex<u32>,
    pub update_record: Mutex<UpdateRecord>,
    /// What is wrong with the files of the networks and of RTX Video.
    pub damage: Option<&'static str>,
    pub gpu_error: Option<&'static str>,
    pub desktop_limit: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Overlay {
    pub window: WindowChoice,
    pub settings: Settings,
    pub models: Vec<Network>,
    pub has_rtx_video: bool,
}

impl World {
    pub fn with_overlay_on(self, window: &str) -> Self {
        let overlay = Overlay {
            window: WindowChoice::Matching(window.to_owned()),
            settings: Settings::default(),
            models: Vec::new(),
            has_rtx_video: false,
        };
        *lock(&self.overlay) = Some(overlay);
        self
    }

    pub fn saved(&self) -> Settings {
        lock(&self.settings).clone()
    }

    pub fn shown(&self) -> Option<Settings> {
        lock(&self.overlay).as_ref().map(|overlay| overlay.settings.clone())
    }

    pub fn overlay(&self) -> Option<Overlay> {
        lock(&self.overlay).clone()
    }

    pub fn pictures(&self) -> Vec<PathBuf> {
        lock(&self.pictures).clone()
    }

    pub fn publish(&self, release: Option<&'static str>) {
        *lock(&self.release) = release;
    }

    pub fn release_requests(&self) -> u32 {
        *lock(&self.release_requests)
    }

    pub fn live_settings(self: &Arc<Self>) -> LiveSettings {
        LiveSettings::new(self.clone(), self.clone())
    }

    pub fn start(self: &Arc<Self>) -> StartSession {
        StartSession::new(self.clone(), self.clone(), self.clone(), self.clone())
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().expect("no test panics while holding the lock")
}

impl SettingsRepository for World {
    fn load(&self) -> SettingsResult<Settings> {
        Ok(self.saved())
    }

    fn save(&self, settings: &Settings) -> SettingsResult<()> {
        *lock(&self.settings) = settings.clone();
        Ok(())
    }
}

impl PresetRepository for World {
    fn load(&self) -> SettingsResult<PresetBook> {
        Ok(lock(&self.presets).clone())
    }

    fn save(&self, book: &PresetBook) -> SettingsResult<()> {
        *lock(&self.presets) = book.clone();
        Ok(())
    }
}

impl ModelRepository for World {
    fn import(&self, _dll: &Path) -> AppResult<Vec<Network>> {
        *lock(&self.models) = vec![Network::Small, Network::Full];
        Ok(self.imported())
    }

    fn imported(&self) -> Vec<Network> {
        lock(&self.models).clone()
    }

    fn check(&self, _network: Network) -> AppResult<()> {
        self.damage.map_or(Ok(()), |damage| Err(AppError::Model(anyhow::anyhow!(damage))))
    }
}

impl VideoPackage for World {
    fn offer(&self) -> AppResult<PackageOffer> {
        Ok(PackageOffer { version: "1", url: "url", license_urls: &["terms"], download_bytes: 2, disk_bytes: 3 })
    }

    fn is_installed(&self) -> bool {
        *lock(&self.has_rtx_video)
    }

    fn check(&self) -> AppResult<()> {
        self.damage.map_or(Ok(()), |damage| Err(AppError::Package(anyhow::anyhow!(damage))))
    }

    fn install(&self, on_progress: &mut dyn FnMut(u64)) -> AppResult<()> {
        on_progress(2);
        *lock(&self.has_rtx_video) = true;
        Ok(())
    }

    fn remove(&self) -> AppResult<bool> {
        Ok(std::mem::take(&mut *lock(&self.has_rtx_video)))
    }
}

impl RunningOverlay for World {
    fn apply(&self, settings: &Settings) -> SettingsResult<()> {
        if let Some(overlay) = lock(&self.overlay).as_mut() {
            overlay.settings = settings.clone();
        }
        Ok(())
    }
}

impl SessionControl for World {
    fn status(&self) -> AppResult<Option<SessionStatus>> {
        Ok(lock(&self.overlay).as_ref().map(|_| SessionStatus::default()))
    }

    fn reload_models(&self) -> AppResult<()> {
        if let Some(overlay) = lock(&self.overlay).as_mut() {
            overlay.models = self.imported();
            overlay.has_rtx_video = self.is_installed();
        }
        Ok(())
    }

    fn save_picture(&self, path: &Path) -> AppResult<()> {
        lock(&self.pictures).push(path.to_owned());
        Ok(())
    }

    fn stop(&self) -> AppResult<bool> {
        Ok(lock(&self.overlay).take().is_some())
    }
}

impl OverlayLauncher for World {
    fn launch(&self, window: &WindowChoice, settings: Settings) -> AppResult<()> {
        let mut overlay = lock(&self.overlay);
        if overlay.is_some() {
            return Err(AppError::Session(anyhow::anyhow!("an overlay already runs")));
        }

        *overlay =
            Some(Overlay { window: window.clone(), settings, models: Vec::new(), has_rtx_video: self.is_installed() });
        Ok(())
    }
}

impl WindowCatalog for World {
    fn windows(&self) -> AppResult<Vec<Window>> {
        Ok(self.windows.clone())
    }

    fn check(&self, window: &WindowChoice) -> AppResult<()> {
        let is_there = match window {
            WindowChoice::Focused => true,
            WindowChoice::Matching(text) => self.windows.iter().any(|window| window.title.contains(text)),
        };

        if is_there { Ok(()) } else { Err(AppError::Session(anyhow::anyhow!("no such window"))) }
    }

    fn desktop(&self) -> AppResult<DesktopReport> {
        Ok(DesktopReport { name: "Test desktop".to_owned(), limit: self.desktop_limit.map(str::to_owned) })
    }
}

impl ReleaseFeed for World {
    fn latest(&self) -> AppResult<Version> {
        *lock(&self.release_requests) += 1;
        let release = lock(&self.release).and_then(|release| release.parse().ok());
        release.ok_or_else(|| AppError::Releases(anyhow::anyhow!("no network")))
    }
}

impl UpdateRecordRepository for World {
    fn load(&self) -> AppResult<UpdateRecord> {
        Ok(lock(&self.update_record).clone())
    }

    fn save(&self, record: &UpdateRecord) -> AppResult<()> {
        *lock(&self.update_record) = record.clone();
        Ok(())
    }
}

impl Album for World {
    fn next_place(&self) -> AppResult<PathBuf> {
        Ok(PathBuf::from("/album/next.png"))
    }
}

impl GpuProbe for World {
    fn cards(&self) -> Vec<String> {
        Vec::new()
    }

    fn probe(&self, _card: &str) -> AppResult<GpuReport> {
        match self.gpu_error {
            Some(error) => Err(AppError::Gpu(anyhow::anyhow!(error))),
            None => Ok(GpuReport {
                name: "Test GPU".to_owned(),
                neural_unavailable: Some("no engine".to_owned()),
                has_optical_flow: false,
            }),
        }
    }
}
