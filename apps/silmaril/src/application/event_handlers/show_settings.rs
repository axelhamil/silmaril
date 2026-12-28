use std::sync::Arc;

use silmaril_kit::publisher::Publisher;
use silmaril_settings::{Settings, SettingsChanged, SettingsPreviewed};

use crate::application::ports::session_control::SessionControl;

/// The running overlay follows the settings, saved or only previewed.
pub struct ShowSettings {
    session: Arc<dyn SessionControl>,
}

impl ShowSettings {
    pub fn new(session: Arc<dyn SessionControl>) -> Self {
        Self { session }
    }

    fn show(&self, settings: Settings) -> anyhow::Result<()> {
        Ok(self.session.apply(settings)?)
    }
}

impl Publisher<SettingsChanged> for ShowSettings {
    fn publish(&self, event: SettingsChanged) -> anyhow::Result<()> {
        self.show(event.settings)
    }
}

impl Publisher<SettingsPreviewed> for ShowSettings {
    fn publish(&self, event: SettingsPreviewed) -> anyhow::Result<()> {
        self.show(event.settings)
    }
}
