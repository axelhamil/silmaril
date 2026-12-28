use std::{env, sync::Arc};

use silmaril_neural::ModelRepository;
use silmaril_platform::{Mechanism, WindowCatalog};
use silmaril_settings::{Choice, PresetRepository, SettingsRepository};
use silmaril_vsr::VideoPackage;

use crate::application::ports::{gpu_probe::GpuProbe, session_control::SessionControl};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finding {
    Works,
    /// The application runs without it.
    Optional,
    Blocks,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub subject: &'static str,
    pub finding: Finding,
    pub detail: String,
}

/// To put after what is missing.
pub const NOT_IMPORTED: &str = "not imported. Run: silmaril model import <nvngx_dlssnr.dll>";
pub const NOT_INSTALLED: &str = "not installed. Run: silmaril rtx-video install";

/// Says what works on this machine and what is missing. It ends up in public bug reports: no window title.
pub struct Diagnose {
    pub windows: Arc<dyn WindowCatalog>,
    pub gpu: Arc<dyn GpuProbe>,
    pub models: Arc<dyn ModelRepository>,
    pub rtx_video: Arc<dyn VideoPackage>,
    pub settings: Arc<dyn SettingsRepository>,
    pub presets: Arc<dyn PresetRepository>,
    pub session: Arc<dyn SessionControl>,
}

impl Diagnose {
    pub fn execute(&self) -> Vec<Check> {
        let mut checks = vec![version(), self.desktop(), self.windows()];
        checks.extend(self.gpu());
        checks.push(self.model());
        checks.push(self.rtx_video());
        checks.push(self.files());
        checks.push(self.session());

        checks
    }

    fn desktop(&self) -> Check {
        match self.windows.mechanism() {
            Ok(Mechanism { name, limit: None }) => works("Desktop", format!("{name}, the effect follows the window")),
            Ok(Mechanism { name, limit: Some(limit) }) => optional("Desktop", format!("{name}. {limit}")),
            Err(error) => blocks("Desktop", error),
        }
    }

    fn windows(&self) -> Check {
        match self.windows.windows() {
            Ok(windows) => works("Windows", format!("{} can be enhanced", windows.len())),
            Err(error) => blocks("Windows", error),
        }
    }

    fn gpu(&self) -> Vec<Check> {
        let report = match self.gpu.probe(&self.card()) {
            Ok(report) => report,
            Err(error) => return vec![blocks("GPU", error)],
        };

        let neural = match report.neural_unavailable {
            None => works("DLSS 5", "this GPU can run it"),
            Some(reason) => optional("DLSS 5", format!("{reason}. FSR 1 and the other passes still work")),
        };

        vec![works("GPU", format!("{}, driver {}", report.name, report.driver)), neural]
    }

    /// Settings that cannot be read are told by `files`.
    fn card(&self) -> String {
        self.settings.load().map(|settings| settings.graphics_card).unwrap_or_default()
    }

    fn model(&self) -> Check {
        let imported = self.models.imported();
        if imported.is_empty() {
            return optional("Model", NOT_IMPORTED);
        }

        if let Some(error) = imported.iter().find_map(|network| self.models.check(*network).err()) {
            return optional("Model", error);
        }

        let names: Vec<&str> = imported.iter().map(|network| network.selected().label).collect();
        works("Model", format!("{} imported", names.join(" and ")))
    }

    fn rtx_video(&self) -> Check {
        match self.rtx_video.offer() {
            Ok(_) if self.rtx_video.is_installed() => match self.rtx_video.check() {
                Ok(()) => works("RTX Video", "installed"),
                Err(error) => optional("RTX Video", error),
            },
            Ok(_) => optional("RTX Video", NOT_INSTALLED),
            Err(error) => optional("RTX Video", error),
        }
    }

    fn files(&self) -> Check {
        let files = self.settings.load().and_then(|_| self.presets.load());

        match files {
            Ok(book) => works("Settings", format!("readable, {} saved presets", book.user().len())),
            Err(error) => blocks("Settings", error),
        }
    }

    fn session(&self) -> Check {
        match self.session.status() {
            Ok(Some(_)) => works("Overlay", "running"),
            Ok(None) => works("Overlay", "not running"),
            Err(error) => blocks("Overlay", error),
        }
    }
}

fn version() -> Check {
    works("Silmaril", format!("{} on {} {}", env!("CARGO_PKG_VERSION"), env::consts::OS, env::consts::ARCH))
}

fn works(subject: &'static str, detail: impl ToString) -> Check {
    Check { subject, finding: Finding::Works, detail: detail.to_string() }
}

fn optional(subject: &'static str, detail: impl ToString) -> Check {
    Check { subject, finding: Finding::Optional, detail: detail.to_string() }
}

fn blocks(subject: &'static str, detail: impl ToString) -> Check {
    Check { subject, finding: Finding::Blocks, detail: detail.to_string() }
}
