//! Ports in memory.

use std::sync::{Arc, Mutex, MutexGuard};

use crate::{
    application::{
        error::SettingsResult,
        ports::{
            preset_repository::PresetRepository, running_overlay::RunningOverlay,
            settings_repository::SettingsRepository,
        },
        services::live_settings::LiveSettings,
    },
    domain::{preset::book::PresetBook, settings::Settings},
};

/// The files, and what the overlay was told to show when one runs.
#[derive(Default)]
pub struct World {
    saved: Mutex<Settings>,
    presets: Mutex<PresetBook>,
    shown: Mutex<Option<Settings>>,
}

impl World {
    pub fn with_an_overlay() -> Self {
        Self { shown: Mutex::new(Some(Settings::default())), ..Self::default() }
    }

    pub fn saved(&self) -> Settings {
        lock(&self.saved).clone()
    }

    pub fn shown(&self) -> Option<Settings> {
        lock(&self.shown).clone()
    }

    pub fn live_settings(self: &Arc<Self>) -> LiveSettings {
        LiveSettings::new(self.clone(), self.clone())
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().expect("no test panics while holding the lock")
}

impl SettingsRepository for World {
    fn load(&self) -> SettingsResult<Settings> {
        Ok(self.saved())
    }

    fn save(&self, settings: &Settings) -> SettingsResult<()> {
        *lock(&self.saved) = settings.clone();
        Ok(())
    }
}

impl PresetRepository for World {
    fn load(&self) -> SettingsResult<PresetBook> {
        Ok(lock(&self.presets).clone())
    }

    fn save(&self, book: &PresetBook) -> SettingsResult<()> {
        *lock(&self.presets) = book.clone();
        Ok(())
    }
}

impl RunningOverlay for World {
    fn apply(&self, settings: &Settings) -> SettingsResult<()> {
        if let Some(shown) = lock(&self.shown).as_mut() {
            *shown = settings.clone();
        }
        Ok(())
    }
}
