use std::sync::Arc;

use silmaril_settings::Settings;

use crate::{
    application::{error::AppResult, ports::PresetRepository, services::live_settings::LiveSettings},
    domain::preset::{BuiltIn, Neighbor, PresetName},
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
        self.apply(&PresetName::parse(name)?)
    }

    /// Returns the name of the one it went to.
    pub fn go_to(&self, side: Neighbor) -> AppResult<PresetName> {
        let current = self.settings.current()?;
        let neighbor = self.presets.load()?.neighbor(&current, side);
        let name = neighbor.map_or_else(|| PresetName::parse(BuiltIn::Natural.words().name), Ok)?;
        self.apply(&name)?;

        Ok(name)
    }

    fn apply(&self, name: &PresetName) -> AppResult<Settings> {
        let current = self.settings.current()?;
        // A built-in preset needs no file, not even a readable one.
        let settings = match BuiltIn::named(name.as_str()) {
            Some(preset) => preset.applied_to(&current),
            None => self.presets.load()?.apply(name, &current)?,
        };

        self.settings.replace(settings)
    }
}
