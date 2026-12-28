use super::settings_error::SettingsError;

pub type AppResult<T> = Result<T, AppError>;

/// Rules broken by the request, then what a port could not do.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error("nothing is running: start the effect first")]
    NothingRuns,
    #[error("{0:#}")]
    Storage(anyhow::Error),
    #[error("{0:#}")]
    Model(anyhow::Error),
    #[error("{0:#}")]
    Package(anyhow::Error),
    #[error("cannot look for a new version: {0:#}")]
    Releases(anyhow::Error),
    #[error("{0:#}")]
    Session(anyhow::Error),
    #[error("cannot list the windows: {0:#}")]
    Windows(anyhow::Error),
    #[error("{0:#}")]
    Gpu(anyhow::Error),
}
