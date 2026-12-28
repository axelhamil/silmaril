pub type PlatformResult<T> = Result<T, PlatformError>;

#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error("cannot list the windows: {0:#}")]
    Windows(anyhow::Error),
    #[error("{0:#}")]
    Target(anyhow::Error),
}
