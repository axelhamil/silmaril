use std::{sync::Arc, time::SystemTime};

use crate::{
    application::{
        error::AppResult,
        ports::{
            release_feed::ReleaseFeed, settings_repository::SettingsRepository,
            update_record_repository::UpdateRecordRepository,
        },
    },
    domain::update::Version,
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
            // Before the request: one that fails, or that the panel does not wait for, counts too.
            record.checked_at = Some(now);
            self.records.save(&record)?;

            match self.releases.latest() {
                Ok(latest) => {
                    record.latest = Some(latest);
                    self.records.save(&record)?;
                }
                Err(error) => log::debug!("{error}"),
            }
        }

        Ok(record.news_for(self.running))
    }
}
