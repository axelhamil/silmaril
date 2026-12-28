use crate::application::error::AppResult;

/// Whether the first steps were explained already.
pub trait GuideRepository: Send + Sync {
    fn is_done(&self) -> bool;
    fn finish(&self) -> AppResult<()>;
}
