use std::path::PathBuf;

use crate::application::error::AppResult;

/// Where the saved pictures go.
pub trait Album: Send + Sync {
    /// A file that does not exist yet, in a folder that does.
    fn next_place(&self) -> AppResult<PathBuf>;
}
