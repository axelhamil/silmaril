use std::{
    path::PathBuf,
    time::{Duration, SystemTime},
};

use anyhow::Context;
use serde::{Deserialize, Serialize};
use silmaril_kit::atomic_file;

use crate::{
    application::{
        error::{AppError, AppResult},
        ports::update_record_repository::UpdateRecordRepository,
    },
    domain::update::record::UpdateRecord,
};

#[derive(Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
struct RecordFile {
    /// Seconds since 1970.
    checked_at: Option<u64>,
    latest: Option<String>,
    dismissed: Option<String>,
}

pub struct TomlUpdateRecord {
    path: PathBuf,
}

impl TomlUpdateRecord {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// A damaged file only costs a check: it is replaced rather than reported.
    fn read(&self) -> anyhow::Result<UpdateRecord> {
        let text = atomic_file::read(&self.path)?.unwrap_or_default();
        let file: RecordFile = toml::from_str(&text).unwrap_or_default();
        let version = |text: Option<String>| text.and_then(|text| text.parse().ok());
        let time = |seconds| SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(seconds));

        Ok(UpdateRecord {
            checked_at: file.checked_at.and_then(time),
            latest: version(file.latest),
            dismissed: version(file.dismissed),
        })
    }

    fn write(&self, record: &UpdateRecord) -> anyhow::Result<()> {
        let seconds = |time: SystemTime| time.duration_since(SystemTime::UNIX_EPOCH).map(|time| time.as_secs());
        let file = RecordFile {
            checked_at: record.checked_at.map(seconds).transpose().context("the clock is before 1970")?,
            latest: record.latest.map(|version| version.to_string()),
            dismissed: record.dismissed.map(|version| version.to_string()),
        };

        atomic_file::write(&self.path, &toml::to_string(&file)?)
    }
}

impl UpdateRecordRepository for TomlUpdateRecord {
    fn load(&self) -> AppResult<UpdateRecord> {
        self.read().map_err(AppError::Storage)
    }

    fn save(&self, record: &UpdateRecord) -> AppResult<()> {
        self.write(record).map_err(AppError::Storage)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn a_record_comes_back_and_a_damaged_one_is_an_empty_one() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("new/update.toml");
        let repository = TomlUpdateRecord::new(path.clone());
        assert_eq!(repository.load().expect("nothing yet"), UpdateRecord::default());

        let record = UpdateRecord {
            checked_at: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)),
            latest: "0.3.0".parse().ok(),
            dismissed: "0.2.0".parse().ok(),
        };
        repository.save(&record).expect("saved");
        assert_eq!(repository.load().expect("loaded"), record);

        fs::write(&path, "checked-at = \"yesterday\"").expect("written");
        assert_eq!(repository.load().expect("loaded"), UpdateRecord::default());
    }
}
