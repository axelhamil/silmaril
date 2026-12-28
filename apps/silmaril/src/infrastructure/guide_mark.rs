use std::path::PathBuf;

use silmaril_kit::atomic_file;

use crate::application::{
    error::{AppError, AppResult},
    ports::guide_repository::GuideRepository,
};

/// An empty file, there once the first steps are known.
pub struct GuideMark {
    path: PathBuf,
}

impl GuideMark {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl GuideRepository for GuideMark {
    fn is_done(&self) -> bool {
        self.path.exists()
    }

    fn finish(&self) -> AppResult<()> {
        atomic_file::write(&self.path, "").map_err(AppError::Storage)
    }
}
