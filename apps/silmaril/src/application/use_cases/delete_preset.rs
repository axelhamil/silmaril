use std::sync::Arc;

use crate::{
    application::{ports::preset_repository::PresetRepository, settings_error::SettingsResult},
    domain::{preset::PresetName, preset_book::PresetBook},
};

pub struct DeletePreset {
    presets: Arc<dyn PresetRepository>,
}

impl DeletePreset {
    pub fn new(presets: Arc<dyn PresetRepository>) -> Self {
        Self { presets }
    }

    pub fn execute(&self, name: &str) -> SettingsResult<PresetBook> {
        let name = PresetName::parse(name)?;
        let mut book = self.presets.load()?;

        book.delete(&name)?;
        self.presets.save(&book)?;

        Ok(book)
    }
}
