//! Ports in memory.

use std::sync::{Arc, Mutex, MutexGuard};

use silmaril_kit::publisher::Publisher;

use crate::{
    application::{
        error::SettingsResult,
        ports::{preset_repository::PresetRepository, settings_repository::SettingsRepository},
        services::live_settings::LiveSettings,
    },
    domain::{
        preset::book::PresetBook,
        settings::{
            Settings,
            events::{SettingsChanged, SettingsPreviewed},
        },
    },
};

/// The files, and the last fact of each kind.
#[derive(Default)]
pub struct World {
    saved: Mutex<Settings>,
    presets: Mutex<PresetBook>,
    changed: Mutex<Option<SettingsChanged>>,
    previewed: Mutex<Option<SettingsPreviewed>>,
}

impl World {
    pub fn saved(&self) -> Settings {
        lock(&self.saved).clone()
    }

    pub fn changed(&self) -> Option<Settings> {
        lock(&self.changed).clone().map(|event| event.settings)
    }

    pub fn previewed(&self) -> Option<Settings> {
        lock(&self.previewed).clone().map(|event| event.settings)
    }

    pub fn live_settings(self: &Arc<Self>) -> LiveSettings {
        LiveSettings::new(self.clone(), self.clone(), self.clone())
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

impl Publisher<SettingsChanged> for World {
    fn publish(&self, event: SettingsChanged) -> anyhow::Result<()> {
        *lock(&self.changed) = Some(event);
        Ok(())
    }
}

impl Publisher<SettingsPreviewed> for World {
    fn publish(&self, event: SettingsPreviewed) -> anyhow::Result<()> {
        *lock(&self.previewed) = Some(event);
        Ok(())
    }
}
