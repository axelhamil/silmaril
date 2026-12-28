use std::{
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::Context;

const APP: &str = "silmaril";

/// Where the application keeps its files on this system.
#[derive(Debug, Clone)]
pub struct Paths {
    pub settings: PathBuf,
    pub presets: PathBuf,
    pub models: PathBuf,
    pub rtx_video: PathBuf,
    pub log: PathBuf,
    pub guide: PathBuf,
    /// When a new version was last looked for, and which one was dismissed.
    pub update: PathBuf,
    /// Where the pictures of the overlay go.
    pub pictures: PathBuf,
    /// Only its owner can enter this folder.
    pub runtime: PathBuf,
}

impl Paths {
    pub fn locate() -> anyhow::Result<Self> {
        let home = env::home_dir().context("the home folder is unknown")?;

        if cfg!(target_os = "macos") {
            let support = home.join("Library/Application Support").join(APP);
            let runtime = env::temp_dir().join(APP);
            return Ok(Self::new(&support, &support, &support, home.join("Pictures"), runtime));
        }

        let runtime = xdg("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR is not set: log in through a desktop session")?;
        Ok(Self::new(
            &xdg("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config")).join(APP),
            &xdg("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share")).join(APP),
            &xdg("XDG_STATE_HOME").unwrap_or_else(|| home.join(".local/state")).join(APP),
            pictures(&home),
            runtime.join(APP),
        ))
    }

    pub fn socket(&self) -> PathBuf {
        self.runtime.join("overlay.sock")
    }

    fn new(config: &Path, data: &Path, state: &Path, pictures: PathBuf, runtime: PathBuf) -> Self {
        Self {
            settings: config.join("settings.toml"),
            presets: config.join("presets.toml"),
            models: data.join("models"),
            rtx_video: data.join("rtx-video"),
            log: state.join("overlay.log"),
            guide: state.join("guide-done"),
            update: state.join("update.toml"),
            pictures: pictures.join("Silmaril"),
            runtime,
        }
    }
}

/// The folder of the desktop, whose name follows its language.
fn pictures(home: &Path) -> PathBuf {
    let config = xdg("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
    let folders = fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();

    named_pictures(&folders, home).unwrap_or_else(|| home.join("Pictures"))
}

/// Its lines are those of a shell: `XDG_PICTURES_DIR="$HOME/Images"`.
fn named_pictures(folders: &str, home: &Path) -> Option<PathBuf> {
    let value = folders.lines().find_map(|line| line.trim().strip_prefix("XDG_PICTURES_DIR="))?.trim_matches('"');
    let path = match value.strip_prefix("$HOME/") {
        Some(inside) => home.join(inside),
        None => PathBuf::from(value),
    };

    path.is_absolute().then_some(path)
}

/// The specification asks to ignore a relative path.
fn xdg(variable: &str) -> Option<PathBuf> {
    env::var_os(variable).map(PathBuf::from).filter(|path| path.is_absolute())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_of_pictures_is_the_one_of_the_desktop() {
        let home = Path::new("/home/someone");
        let named = |text| named_pictures(text, home);

        assert_eq!(named("# folders\nXDG_PICTURES_DIR=\"$HOME/Images\"\n"), Some(home.join("Images")));
        assert_eq!(named("XDG_PICTURES_DIR=\"/data/pictures\""), Some(PathBuf::from("/data/pictures")));
        assert_eq!(named("XDG_MUSIC_DIR=\"$HOME/Music\""), None);
    }
}
