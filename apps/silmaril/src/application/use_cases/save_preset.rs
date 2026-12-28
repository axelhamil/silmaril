use std::sync::Arc;

use silmaril_settings::Settings;

use crate::{
    application::{error::AppResult, ports::preset_repository::PresetRepository},
    domain::{preset::PresetName, preset_book::PresetBook},
};

pub struct SavePreset {
    presets: Arc<dyn PresetRepository>,
}

impl SavePreset {
    pub fn new(presets: Arc<dyn PresetRepository>) -> Self {
        Self { presets }
    }

    pub fn execute(&self, name: &str, settings: Settings) -> AppResult<PresetBook> {
        let name = PresetName::parse(name)?;
        let mut book = self.presets.load()?;

        book.save(name, settings.sanitized())?;
        self.presets.save(&book)?;

        Ok(book)
    }
}
