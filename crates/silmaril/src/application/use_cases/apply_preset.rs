use std::sync::Arc;

use silmaril_settings::Settings;

use crate::{
    application::{error::AppResult, ports::PresetRepository, services::live_settings::LiveSettings},
    domain::preset::PresetName,
};

pub struct ApplyPreset {
    presets: Arc<dyn PresetRepository>,
    settings: LiveSettings,
}

impl ApplyPreset {
    pub fn new(presets: Arc<dyn PresetRepository>, settings: LiveSettings) -> Self {
        Self { presets, settings }
    }

    pub fn execute(&self, name: &str) -> AppResult<Settings> {
        let name = PresetName::parse(name)?;
        let current = self.settings.current()?;

        let settings = self.presets.load()?.apply(&name, &current)?;

        self.settings.replace(settings)
    }
}
