use crate::{
    application::{services::live_settings::LiveSettings, settings_error::SettingsResult},
    domain::setting_catalog::SettingKey,
};

pub struct UpdateSetting {
    settings: LiveSettings,
}

pub struct UpdatedSetting {
    pub key: SettingKey,
    /// The value kept, which differs from the one asked for when that one was out of range.
    pub value: String,
}

impl UpdateSetting {
    pub fn new(settings: LiveSettings) -> Self {
        Self { settings }
    }

    pub fn execute(&self, key: &str, value: &str) -> SettingsResult<UpdatedSetting> {
        let key = SettingKey::parse(key)?;
        let mut settings = self.settings.current()?;

        key.write_text(&mut settings, value)?;
        let settings = self.settings.replace(settings)?;

        Ok(UpdatedSetting { key, value: key.value_text(&settings) })
    }
}
