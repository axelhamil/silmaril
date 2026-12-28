use silmaril_settings::Settings;

use crate::application::error::AppResult;

pub trait SettingsRepository: Send + Sync {
    /// The saved settings, every value in range. The defaults when nothing was saved.
    fn load(&self) -> AppResult<Settings>;
    fn save(&self, settings: &Settings) -> AppResult<()>;
}
