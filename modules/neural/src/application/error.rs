pub type NeuralResult<T> = Result<T, NeuralError>;

/// What the folder of the model, or who reacts to a fact, could not do.
#[derive(Debug, thiserror::Error)]
pub enum NeuralError {
    #[error("{0:#}")]
    Model(anyhow::Error),
    #[error("{0:#}")]
    Reaction(anyhow::Error),
}
