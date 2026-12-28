use silmaril_settings::Settings;

use crate::application::{error::AppResult, services::live_settings::LiveSettings};

pub struct SaveSettings {
    settings: LiveSettings,
}

impl SaveSettings {
    pub fn new(settings: LiveSettings) -> Self {
        Self { settings }
    }

    pub fn execute(&self, settings: Settings) -> AppResult<Settings> {
        self.settings.replace(settings)
    }
}
