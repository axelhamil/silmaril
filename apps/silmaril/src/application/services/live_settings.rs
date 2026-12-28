use std::sync::Arc;

use silmaril_settings::Settings;

use crate::application::{
    error::AppResult,
    ports::{session_control::SessionControl, settings_repository::SettingsRepository},
};

/// The saved settings and those of the running overlay, changed together.
#[derive(Clone)]
pub struct LiveSettings {
    repository: Arc<dyn SettingsRepository>,
    session: Arc<dyn SessionControl>,
}

impl LiveSettings {
    pub fn new(repository: Arc<dyn SettingsRepository>, session: Arc<dyn SessionControl>) -> Self {
        Self { repository, session }
    }

    pub fn current(&self) -> AppResult<Settings> {
        self.repository.load()
    }

    pub fn replace(&self, settings: Settings) -> AppResult<Settings> {
        let settings = settings.sanitized();

        self.repository.save(&settings)?;
        self.session.apply(&settings)?;

        Ok(settings)
    }
}
