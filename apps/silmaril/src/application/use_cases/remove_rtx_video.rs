use std::sync::Arc;

use crate::application::{
    error::AppResult,
    ports::{session_control::SessionControl, video_package::VideoPackage},
};

pub struct RemoveRtxVideo {
    package: Arc<dyn VideoPackage>,
    session: Arc<dyn SessionControl>,
}

impl RemoveRtxVideo {
    pub fn new(package: Arc<dyn VideoPackage>, session: Arc<dyn SessionControl>) -> Self {
        Self { package, session }
    }

    /// Returns whether there was a package. The running overlay goes on with FSR 1.
    pub fn execute(&self) -> AppResult<bool> {
        let was_there = self.package.remove()?;
        self.session.reload_models()?;

        Ok(was_there)
    }
}
