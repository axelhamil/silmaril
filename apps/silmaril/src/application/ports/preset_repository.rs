use crate::{application::error::AppResult, domain::preset_book::PresetBook};

pub trait PresetRepository: Send + Sync {
    fn load(&self) -> AppResult<PresetBook>;
    fn save(&self, book: &PresetBook) -> AppResult<()>;
}
