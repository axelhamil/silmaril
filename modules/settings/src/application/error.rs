use crate::domain::{catalog::key::SettingError, preset::PresetError};

pub type SettingsResult<T> = Result<T, SettingsError>;

/// Rules broken by the request, then what a port or who reacts to a fact could not do.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error(transparent)]
    Setting(#[from] SettingError),
    #[error(transparent)]
    Preset(#[from] PresetError),
    #[error("{0:#}")]
    Storage(anyhow::Error),
    #[error("{0:#}")]
    Reaction(anyhow::Error),
}
