use std::sync::Arc;

use crate::{
    application::{error::AppResult, ports::update_record_repository::UpdateRecordRepository},
    domain::update::version::Version,
};

pub struct DismissUpdate {
    records: Arc<dyn UpdateRecordRepository>,
}

impl DismissUpdate {
    pub fn new(records: Arc<dyn UpdateRecordRepository>) -> Self {
        Self { records }
    }

    pub fn execute(&self, version: Version) -> AppResult<()> {
        let mut record = self.records.load()?;
        record.dismiss(version);

        self.records.save(&record)
    }
}
