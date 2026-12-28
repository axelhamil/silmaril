use std::path::PathBuf;

use anyhow::Context;
use serde::{Deserialize, Serialize};
use silmaril_kit::atomic_file;
use toml::Table;

use crate::{
    application::{
        error::{SettingsError, SettingsResult},
        ports::preset_repository::PresetRepository,
    },
    domain::preset::{Preset, PresetName, book::PresetBook},
    infrastructure::toml::table,
};

#[derive(Default, Serialize, Deserialize)]
struct PresetFile {
    #[serde(default, rename = "preset")]
    presets: Vec<PresetEntry>,
}

#[derive(Serialize, Deserialize)]
struct PresetEntry {
    name: String,
    #[serde(default)]
    settings: Table,
}

pub struct TomlPresets {
    path: PathBuf,
}

impl TomlPresets {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    fn read(&self) -> anyhow::Result<PresetBook> {
        let Some(text) = atomic_file::read(&self.path)? else {
            return Ok(PresetBook::default());
        };

        to_book(&text).with_context(|| format!("{} is not valid", self.path.display()))
    }

    fn write(&self, book: &PresetBook) -> anyhow::Result<()> {
        let presets = book.user().iter().map(to_entry).collect::<anyhow::Result<_>>()?;

        atomic_file::write(&self.path, &toml::to_string(&PresetFile { presets })?)
    }
}

impl PresetRepository for TomlPresets {
    fn load(&self) -> SettingsResult<PresetBook> {
        self.read().map_err(SettingsError::Storage)
    }

    fn save(&self, book: &PresetBook) -> SettingsResult<()> {
        self.write(book).map_err(SettingsError::Storage)
    }
}

fn to_book(text: &str) -> anyhow::Result<PresetBook> {
    let file: PresetFile = toml::from_str(text)?;
    let presets = file.presets.into_iter().map(to_preset).collect::<anyhow::Result<_>>()?;

    Ok(PresetBook::from_stored(presets)?)
}

fn to_preset(entry: PresetEntry) -> anyhow::Result<Preset> {
    Ok(Preset { name: PresetName::parse(&entry.name)?, settings: table::into_settings(entry.settings)? })
}

fn to_entry(preset: &Preset) -> anyhow::Result<PresetEntry> {
    let settings = table::from_settings(&preset.settings)?;

    Ok(PresetEntry { name: preset.name.as_str().to_owned(), settings })
}

#[cfg(test)]
mod tests {
    use std::{fs, sync::Arc};

    use super::*;
    use crate::{
        application::use_cases::{
            apply_preset::{ApplyPreset, PresetPick},
            delete_preset::DeletePreset,
            doubles::World,
            rename_preset::RenamePreset,
            save_preset::SavePreset,
        },
        domain::settings::{Settings, source_height::SourceHeight},
    };

    #[test]
    fn presets_come_back_in_order_with_their_settings() {
        let folder = tempfile::tempdir().expect("a folder");
        let repository = TomlPresets::new(folder.path().join("presets.toml"));
        let mut book = PresetBook::default();
        for (name, height) in [("Été \"90\"", SourceHeight::Capture), ("Streams", SourceHeight::Lines(720))] {
            let name = PresetName::parse(name).expect("a valid name");
            book.save(name, Settings { source_height: height, ..Settings::default() }).expect("a free name");
        }

        repository.save(&book).expect("saved");

        assert_eq!(repository.load().expect("loaded"), book);
    }

    #[test]
    fn a_preset_whose_name_became_built_in_is_kept_under_another() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("presets.toml");
        let own = "[[preset]]\nname = \"Youtube\"\n[preset.settings.detail]\ngrain = 0.5\n";
        fs::write(&path, format!("{own}[[preset]]\nname = \"youtube (mine)\"\n")).expect("written");

        let book = TomlPresets::new(path).load().expect("loaded");

        let names: Vec<&str> = book.user().iter().map(|preset| preset.name.as_str()).collect();
        assert_eq!(names, ["Youtube (mine 2)", "youtube (mine)"]);
        assert_eq!(book.user()[0].settings.detail.grain, 0.5);
    }

    /// The panel keeps a book in memory, but only gives names to these use cases.
    #[test]
    fn no_change_of_the_presets_replaces_a_refused_file() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("presets.toml");
        let refused = "[[preset]]\nname = \"Evening\"\n[preset.settings]\nframe-limit = \"many\"\n";
        fs::write(&path, refused).expect("written");
        let presets = Arc::new(TomlPresets::new(path.clone()));

        assert!(SavePreset::new(presets.clone()).execute("Night", Settings::default()).is_err());
        assert!(RenamePreset::new(presets.clone()).execute("Evening", "Night").is_err());
        assert!(DeletePreset::new(presets).execute("Evening").is_err());

        assert_eq!(fs::read_to_string(&path).expect("read"), refused);
    }

    #[test]
    fn a_refused_file_only_takes_the_presets_of_the_user_away() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("presets.toml");
        fs::write(&path, "broken = [").expect("written");
        let world = Arc::new(World::default());
        let apply = ApplyPreset::new(Arc::new(TomlPresets::new(path)), world.live_settings());

        apply.execute(PresetPick::Named("Cinema")).expect("it is not in the file");
        assert_ne!(world.saved(), Settings::default());

        let error = apply.execute(PresetPick::Named("Evening")).expect_err("it may be in the file").to_string();
        assert!(error.contains("presets.toml"), "{error}");
    }
}
