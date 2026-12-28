use std::sync::Arc;

use silmaril_settings::Settings;

use crate::{
    application::{
        ports::preset_repository::PresetRepository, services::live_settings::LiveSettings,
        settings_error::SettingsResult,
    },
    domain::{
        preset::{BuiltIn, Neighbor, PresetName},
        preset_book::PresetBook,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetPick<'a> {
    Named(&'a str),
    Next,
    Previous,
}

impl<'a> PresetPick<'a> {
    pub fn from_text(text: &'a str) -> Self {
        match Neighbor::named(text) {
            Some(Neighbor::Next) => Self::Next,
            Some(Neighbor::Previous) => Self::Previous,
            None => Self::Named(text),
        }
    }
}

pub struct ApplyPreset {
    presets: Arc<dyn PresetRepository>,
    settings: LiveSettings,
}

impl ApplyPreset {
    pub fn new(presets: Arc<dyn PresetRepository>, settings: LiveSettings) -> Self {
        Self { presets, settings }
    }

    /// Returns the name of the preset, and the settings it gives.
    pub fn execute(&self, pick: PresetPick) -> SettingsResult<(PresetName, Settings)> {
        match pick {
            PresetPick::Named(name) => self.go_to(name),
            PresetPick::Next => self.go_beside(Neighbor::Next),
            PresetPick::Previous => self.go_beside(Neighbor::Previous),
        }
    }

    fn go_to(&self, name: &str) -> SettingsResult<(PresetName, Settings)> {
        let name = PresetName::parse(name)?;
        let is_built_in = BuiltIn::named(name.as_str()).is_some();
        let book = if is_built_in { self.readable_book() } else { self.presets.load()? };

        self.apply(name, &book, &self.settings.current()?)
    }

    fn go_beside(&self, side: Neighbor) -> SettingsResult<(PresetName, Settings)> {
        let current = self.settings.current()?;
        let book = self.readable_book();
        let neighbor = book.neighbor(&current, side);
        let name = neighbor.map_or_else(|| PresetName::parse(BuiltIn::Natural.words().name), Ok)?;

        self.apply(name, &book, &current)
    }

    fn apply(&self, name: PresetName, book: &PresetBook, current: &Settings) -> SettingsResult<(PresetName, Settings)> {
        let settings = self.settings.replace(book.apply(&name, current)?)?;

        Ok((name, settings))
    }

    /// A file that cannot be read only takes the presets of the user away.
    fn readable_book(&self) -> PresetBook {
        self.presets.load().unwrap_or_else(|error| {
            log::warn!("your own presets cannot be read: {error}");
            PresetBook::default()
        })
    }
}
