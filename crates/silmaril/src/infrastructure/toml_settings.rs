use std::path::PathBuf;

use anyhow::Context;
use silmaril_settings::Settings;

use super::{atomic_file, settings_table};
use crate::application::{
    error::{AppError, AppResult},
    ports::SettingsRepository,
};

pub struct TomlSettings {
    path: PathBuf,
}

impl TomlSettings {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    fn read(&self) -> anyhow::Result<Settings> {
        let Some(text) = atomic_file::read(&self.path)? else {
            return Ok(Settings::default());
        };

        text.parse()
            .map_err(anyhow::Error::from)
            .and_then(settings_table::into_settings)
            .with_context(|| format!("{} is not valid", self.path.display()))
    }

    fn write(&self, settings: &Settings) -> anyhow::Result<()> {
        let table = settings_table::from_settings(settings)?;

        atomic_file::write(&self.path, &toml::to_string(&table)?)
    }
}

impl SettingsRepository for TomlSettings {
    fn load(&self) -> AppResult<Settings> {
        self.read().map_err(AppError::Storage)
    }

    fn save(&self, settings: &Settings) -> AppResult<()> {
        self.write(settings).map_err(AppError::Storage)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use silmaril_settings::{Block, SourceHeight};

    use super::*;

    #[test]
    fn what_is_saved_comes_back() {
        let folder = tempfile::tempdir().expect("a folder");
        let repository = TomlSettings::new(folder.path().join("new/settings.toml"));
        let mut settings =
            Settings { source_height: SourceHeight::Capture, frame_limit: Some(30), ..Settings::default() };
        settings.color.warmth = -0.35;

        repository.save(&settings).expect("saved");

        assert_eq!(repository.load().expect("loaded"), settings);
    }

    #[test]
    fn a_limit_that_is_not_set_is_none_and_the_former_word_is_still_read() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("settings.toml");
        let repository = TomlSettings::new(path.clone());
        let unlimited = Settings { source_height: SourceHeight::Capture, frame_limit: None, ..Settings::default() };

        repository.save(&unlimited).expect("saved");
        let text = fs::read_to_string(&path).expect("read");
        assert!(text.contains("source-height = \"none\"") && text.contains("frame-limit = \"none\""), "{text}");
        assert_eq!(repository.load().expect("loaded"), unlimited);
    }

    #[test]
    fn every_way_to_give_the_height_is_read() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("settings.toml");
        let repository = TomlSettings::new(path.clone());
        let cases = [
            ("", SourceHeight::Auto),
            ("source-height = \"auto\"", SourceHeight::Auto),
            ("source-height = \"auto-1080\"", SourceHeight::AutoFrom(1080)),
            ("source-height = \"none\"", SourceHeight::Capture),
            ("source-height = \"capture\"", SourceHeight::Capture),
            ("source-height = 720", SourceHeight::Lines(720)),
        ];

        for (text, height) in cases {
            fs::write(&path, text).expect("written");
            let settings = repository.load().expect("loaded");
            assert_eq!(settings.source_height, height, "{text}");

            repository.save(&settings).expect("saved");
            assert_eq!(repository.load().expect("loaded"), settings, "{text}");
        }
    }

    #[test]
    fn a_file_written_by_hand_is_completed_and_brought_back_in_range() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("settings.toml");
        fs::write(&path, "[detail]\nsharpness = 12.0\n").expect("written");

        let settings = TomlSettings::new(path).load().expect("loaded");

        let mut expected = Settings::default();
        expected.detail.sharpness = 1.0;
        assert_eq!(settings, expected);
    }

    #[test]
    fn a_file_from_an_older_version_loads_without_what_is_gone() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("settings.toml");
        let text = "chain = [\"upscale\", \"smooth\", \"neural\"]\n[detail]\nedge-smoothing = 0.5\ndeband = 0.25\n";
        fs::write(&path, text).expect("written");
        let repository = TomlSettings::new(path);

        let settings = repository.load().expect("loaded");
        assert_eq!(settings.detail.deband, 0.25);
        assert!(settings.chain.is_before(Block::Upscale, Block::Neural));

        repository.save(&settings).expect("saved");
        assert_eq!(repository.load().expect("loaded"), settings);
    }

    #[test]
    fn a_broken_file_is_reported_with_its_path() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("settings.toml");
        fs::write(&path, "sharpness = = 1").expect("written");

        let error = TomlSettings::new(path).load().expect_err("not TOML").to_string();

        assert!(error.contains("settings.toml is not valid"), "{error}");
    }
}
