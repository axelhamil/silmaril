use std::sync::Arc;

use crate::{
    application::{error::SettingsResult, ports::preset_repository::PresetRepository},
    domain::{
        preset::{PresetName, book::PresetBook},
        settings::Settings,
    },
};

pub struct SavePreset {
    presets: Arc<dyn PresetRepository>,
}

impl SavePreset {
    pub fn new(presets: Arc<dyn PresetRepository>) -> Self {
        Self { presets }
    }

    pub fn execute(&self, name: &str, settings: Settings) -> SettingsResult<PresetBook> {
        let name = PresetName::parse(name)?;
        let mut book = self.presets.load()?;

        book.save(name, settings.sanitized())?;
        self.presets.save(&book)?;

        Ok(book)
    }
}
