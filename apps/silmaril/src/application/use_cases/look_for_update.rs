use std::{sync::Arc, time::SystemTime};

use silmaril_settings::SettingsRepository;

use crate::{
    application::{
        error::AppResult,
        ports::{release_feed::ReleaseFeed, update_record_repository::UpdateRecordRepository},
    },
    domain::update::{record::UpdateRecord, version::Version},
};

/// Finds the release to announce, if there is one, and asks for it once a day at most.
#[derive(Clone)]
pub struct LookForUpdate {
    settings: Arc<dyn SettingsRepository>,
    releases: Arc<dyn ReleaseFeed>,
    records: Arc<dyn UpdateRecordRepository>,
    running: Version,
}

impl LookForUpdate {
    pub fn new(
        settings: Arc<dyn SettingsRepository>,
        releases: Arc<dyn ReleaseFeed>,
        records: Arc<dyn UpdateRecordRepository>,
        running: Version,
    ) -> Self {
        Self { settings, releases, records, running }
    }

    /// Settings that cannot be read may say no: nothing is asked then.
    pub fn execute(&self, now: SystemTime) -> AppResult<Option<Version>> {
        if !self.settings.load()?.check_updates {
            return Ok(None);
        }

        let mut record = self.records.load()?;
        if record.is_check_due(now) {
            self.check(&mut record, now)?;
        }

        Ok(record.news_for(self.running))
    }

    fn check(&self, record: &mut UpdateRecord, now: SystemTime) -> AppResult<()> {
        record.begin_check(now);
        self.records.save(record)?;

        match self.releases.latest() {
            Ok(latest) => {
                record.keep_answer(latest);
                self.records.save(record)
            }
            Err(error) => {
                log::debug!("{error}");
                Ok(())
            }
        }
    }
}
