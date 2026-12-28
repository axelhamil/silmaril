use crate::application::{services::live_settings::LiveSettings, settings_error::SettingsResult};

pub struct ToggleCompare {
    settings: LiveSettings,
}

impl ToggleCompare {
    pub fn new(settings: LiveSettings) -> Self {
        Self { settings }
    }

    /// Whether the comparison is now shown.
    pub fn execute(&self) -> SettingsResult<bool> {
        let mut settings = self.settings.current()?;
        settings.compare.enabled = !settings.compare.enabled;

        let settings = self.settings.replace(settings)?;

        Ok(settings.compare.enabled)
    }
}
