use std::sync::Arc;

use crate::{
    application::{error::SettingsResult, ports::preset_repository::PresetRepository},
    domain::preset::{PresetName, book::PresetBook},
};

pub struct RenamePreset {
    presets: Arc<dyn PresetRepository>,
}

impl RenamePreset {
    pub fn new(presets: Arc<dyn PresetRepository>) -> Self {
        Self { presets }
    }

    pub fn execute(&self, from: &str, to: &str) -> SettingsResult<PresetBook> {
        let from = PresetName::parse(from)?;
        let to = PresetName::parse(to)?;
        let mut book = self.presets.load()?;

        book.rename(&from, to)?;
        self.presets.save(&book)?;

        Ok(book)
    }
}
