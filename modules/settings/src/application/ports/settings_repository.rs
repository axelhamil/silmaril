use crate::{application::error::SettingsResult, domain::settings::Settings};

pub trait SettingsRepository: Send + Sync {
    /// The saved settings, every value in range. The defaults when nothing was saved.
    fn load(&self) -> SettingsResult<Settings>;
    fn save(&self, settings: &Settings) -> SettingsResult<()>;
}
