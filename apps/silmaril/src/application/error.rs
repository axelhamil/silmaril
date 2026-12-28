use silmaril_neural::NeuralError;
use silmaril_platform::PlatformError;
use silmaril_settings::SettingsError;
use silmaril_vsr::VsrError;

pub type AppResult<T> = Result<T, AppError>;

/// Rules broken by the request, then what a port could not do.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error(transparent)]
    Platform(#[from] PlatformError),
    #[error(transparent)]
    Neural(#[from] NeuralError),
    #[error(transparent)]
    Vsr(#[from] VsrError),
    #[error("nothing is running: start the effect first")]
    NothingRuns,
    #[error("{0:#}")]
    Storage(anyhow::Error),
    #[error("cannot look for a new version: {0:#}")]
    Releases(anyhow::Error),
    #[error("{0:#}")]
    Session(anyhow::Error),
    #[error("{0:#}")]
    Gpu(anyhow::Error),
}
