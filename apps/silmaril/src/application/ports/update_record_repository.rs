use crate::{application::error::AppResult, domain::update::record::UpdateRecord};

pub trait UpdateRecordRepository: Send + Sync {
    /// An empty record when nothing was saved.
    fn load(&self) -> AppResult<UpdateRecord>;
    fn save(&self, record: &UpdateRecord) -> AppResult<()>;
}
