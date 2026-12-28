use std::sync::Arc;

use crate::application::{error::AppResult, ports::guide_repository::GuideRepository};

/// The first steps are known: they are not explained again.
pub struct FinishGuide {
    guide: Arc<dyn GuideRepository>,
}

impl FinishGuide {
    pub fn new(guide: Arc<dyn GuideRepository>) -> Self {
        Self { guide }
    }

    pub fn execute(&self) -> AppResult<()> {
        self.guide.finish()
    }
}
