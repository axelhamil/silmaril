use crate::{application::settings_error::SettingsResult, domain::preset_book::PresetBook};

pub trait PresetRepository: Send + Sync {
    fn load(&self) -> SettingsResult<PresetBook>;
    fn save(&self, book: &PresetBook) -> SettingsResult<()>;
}
