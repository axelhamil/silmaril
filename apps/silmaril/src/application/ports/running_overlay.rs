use silmaril_settings::Settings;

use crate::application::settings_error::SettingsResult;

/// The overlay that shows the settings. Nothing running is not a failure.
pub trait RunningOverlay: Send + Sync {
    fn apply(&self, settings: &Settings) -> SettingsResult<()>;
}
