use crate::domain::{catalog::key::SettingError, preset::PresetError};

pub type SettingsResult<T> = Result<T, SettingsError>;

/// Rules broken by the request, then what a port could not do.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error(transparent)]
    Setting(#[from] SettingError),
    #[error(transparent)]
    Preset(#[from] PresetError),
    #[error("{0:#}")]
    Storage(anyhow::Error),
    #[error("{0:#}")]
    Overlay(anyhow::Error),
}
