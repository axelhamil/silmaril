use std::{
    env,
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
    /// Only its owner can enter this folder.
    pub runtime: PathBuf,
}

impl Paths {
    pub fn locate() -> anyhow::Result<Self> {
        let home = env::home_dir().context("the home folder is unknown")?;

        if cfg!(target_os = "macos") {
            let support = home.join("Library/Application Support").join(APP);
            let runtime = env::temp_dir().join(APP);
            return Ok(Self::new(&support, &support, &support, runtime));
        }

        let runtime = xdg("XDG_RUNTIME_DIR").context("XDG_RUNTIME_DIR is not set: log in through a desktop session")?;
        Ok(Self::new(
            &xdg("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config")).join(APP),
            &xdg("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share")).join(APP),
            &xdg("XDG_STATE_HOME").unwrap_or_else(|| home.join(".local/state")).join(APP),
            runtime.join(APP),
        ))
    }

    pub fn socket(&self) -> PathBuf {
        self.runtime.join("overlay.sock")
    }

    fn new(config: &Path, data: &Path, state: &Path, runtime: PathBuf) -> Self {
        Self {
            settings: config.join("settings.toml"),
            presets: config.join("presets.toml"),
            models: data.join("models"),
            rtx_video: data.join("rtx-video"),
            log: state.join("overlay.log"),
            guide: state.join("guide-done"),
            runtime,
        }
    }
}

/// The specification asks to ignore a relative path.
fn xdg(variable: &str) -> Option<PathBuf> {
    env::var_os(variable).map(PathBuf::from).filter(|path| path.is_absolute())
}
