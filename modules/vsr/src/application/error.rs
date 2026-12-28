pub type VsrResult<T> = Result<T, VsrError>;

/// What the folder of the package, or who reacts to a fact, could not do.
#[derive(Debug, thiserror::Error)]
pub enum VsrError {
    #[error("{0:#}")]
    Package(anyhow::Error),
    #[error("{0:#}")]
    Reaction(anyhow::Error),
}
