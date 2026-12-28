use crate::{application::error::SettingsResult, domain::preset::book::PresetBook};

pub trait PresetRepository: Send + Sync {
    fn load(&self) -> SettingsResult<PresetBook>;
    fn save(&self, book: &PresetBook) -> SettingsResult<()>;
}
