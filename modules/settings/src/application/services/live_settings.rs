use std::sync::Arc;

use crate::{
    application::{
        error::SettingsResult,
        ports::{running_overlay::RunningOverlay, settings_repository::SettingsRepository},
    },
    domain::settings::Settings,
};

/// The saved settings and those of the running overlay, changed together.
#[derive(Clone)]
pub struct LiveSettings {
    repository: Arc<dyn SettingsRepository>,
    overlay: Arc<dyn RunningOverlay>,
}

impl LiveSettings {
    pub fn new(repository: Arc<dyn SettingsRepository>, overlay: Arc<dyn RunningOverlay>) -> Self {
        Self { repository, overlay }
    }

    pub fn current(&self) -> SettingsResult<Settings> {
        self.repository.load()
    }

    /// Saves the settings and shows them. Returns those kept, every value in range.
    pub fn replace(&self, settings: Settings) -> SettingsResult<Settings> {
        let settings = settings.sanitized();

        self.repository.save(&settings)?;
        self.overlay.apply(&settings)?;

        Ok(settings)
    }

    /// Shows the settings without saving them, to follow a slider.
    pub fn preview(&self, settings: Settings) -> SettingsResult<()> {
        self.overlay.apply(&settings.sanitized())
    }
}
