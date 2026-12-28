use std::sync::Arc;

use crate::{
    application::{error::SettingsResult, ports::preset_repository::PresetRepository},
    domain::preset::{PresetName, book::PresetBook},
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
