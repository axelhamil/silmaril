use std::sync::Arc;

use silmaril_settings::Settings;

use crate::{
    application::{
        error::AppResult, ports::preset_repository::PresetRepository, services::live_settings::LiveSettings,
    },
    domain::{
        preset::{BuiltIn, Neighbor, PresetName},
        preset_book::PresetBook,
    },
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
        let is_built_in = BuiltIn::named(name.as_str()).is_some();
        let book = if is_built_in { self.readable_book() } else { self.presets.load()? };

        self.apply(&name, &book)
    }

    /// Returns the name of the one it went to.
    pub fn go_to(&self, side: Neighbor) -> AppResult<PresetName> {
        let current = self.settings.current()?;
        let book = self.readable_book();
        let neighbor = book.neighbor(&current, side);
        let name = neighbor.map_or_else(|| PresetName::parse(BuiltIn::Natural.words().name), Ok)?;
        self.apply(&name, &book)?;

        Ok(name)
    }

    fn apply(&self, name: &PresetName, book: &PresetBook) -> AppResult<Settings> {
        let current = self.settings.current()?;

        self.settings.replace(book.apply(name, &current)?)
    }

    /// A file that cannot be read only takes the presets of the user away.
    fn readable_book(&self) -> PresetBook {
        self.presets.load().unwrap_or_else(|error| {
            log::warn!("your own presets cannot be read: {error}");
            PresetBook::default()
        })
    }
}
