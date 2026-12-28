use std::sync::Arc;

use silmaril_settings::Settings;

use crate::{
    application::{error::AppResult, ports::PresetRepository, services::live_settings::LiveSettings},
    domain::{preset::PresetName, preset_book::PresetBook},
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

        let settings = self.book_for(&name)?.apply(&name, &current)?;

        self.settings.replace(settings)
    }

    /// A file that cannot be read only takes the presets of the user away.
    fn book_for(&self, name: &PresetName) -> AppResult<PresetBook> {
        match self.presets.load() {
            Err(error) if PresetBook::is_built_in(name) => {
                log::warn!("your own presets cannot be read: {error}");
                Ok(PresetBook::default())
            }
            loaded => loaded,
        }
    }
}
