use crate::{application::error::SettingsResult, domain::settings::Settings};

/// The overlay that shows the settings. Nothing running is not a failure.
pub trait RunningOverlay: Send + Sync {
    fn apply(&self, settings: &Settings) -> SettingsResult<()>;
}
