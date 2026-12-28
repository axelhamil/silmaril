use std::sync::Arc;

use silmaril_kit::publisher::Publisher;

use crate::{
    application::{
        error::{SettingsError, SettingsResult},
        ports::settings_repository::SettingsRepository,
    },
    domain::settings::{
        Settings,
        events::{SettingsChanged, SettingsPreviewed},
    },
};

/// The saved settings. The one way to change them, so that no change goes untold.
#[derive(Clone)]
pub struct LiveSettings {
    repository: Arc<dyn SettingsRepository>,
    changes: Arc<dyn Publisher<SettingsChanged>>,
    previews: Arc<dyn Publisher<SettingsPreviewed>>,
}

impl LiveSettings {
    pub fn new(
        repository: Arc<dyn SettingsRepository>,
        changes: Arc<dyn Publisher<SettingsChanged>>,
        previews: Arc<dyn Publisher<SettingsPreviewed>>,
    ) -> Self {
        Self { repository, changes, previews }
    }

    pub fn current(&self) -> SettingsResult<Settings> {
        self.repository.load()
    }

    /// Saves the settings and says so. Returns those kept, every value in range.
    pub fn replace(&self, settings: Settings) -> SettingsResult<Settings> {
        let settings = settings.sanitized();

        self.repository.save(&settings)?;
        self.changes.publish(SettingsChanged { settings: settings.clone() }).map_err(SettingsError::Reaction)?;

        Ok(settings)
    }

    /// Lets the settings be seen without saving them, to follow a slider.
    pub fn preview(&self, settings: Settings) -> SettingsResult<()> {
        self.previews.publish(SettingsPreviewed { settings: settings.sanitized() }).map_err(SettingsError::Reaction)
    }
}
