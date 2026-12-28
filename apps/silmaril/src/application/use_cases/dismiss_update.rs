use std::sync::Arc;

use crate::{
    application::{error::AppResult, ports::update_record_repository::UpdateRecordRepository},
    domain::update::{record::UpdateRecord, version::Version},
};

/// This release is known: only a later one is announced.
pub struct DismissUpdate {
    records: Arc<dyn UpdateRecordRepository>,
}

impl DismissUpdate {
    pub fn new(records: Arc<dyn UpdateRecordRepository>) -> Self {
        Self { records }
    }

    pub fn execute(&self, version: Version) -> AppResult<()> {
        let record = self.records.load()?;

        self.records.save(&UpdateRecord { dismissed: Some(version), ..record })
    }
}
