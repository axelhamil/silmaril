use std::sync::Arc;

use silmaril_kit::publisher::Publisher;

use crate::{
    application::{
        error::{VsrError, VsrResult},
        ports::video_package::VideoPackage,
    },
    domain::package::events::RtxVideoRemoved,
};

pub struct RemoveRtxVideo {
    package: Arc<dyn VideoPackage>,
    removals: Arc<dyn Publisher<RtxVideoRemoved>>,
}

impl RemoveRtxVideo {
    pub fn new(package: Arc<dyn VideoPackage>, removals: Arc<dyn Publisher<RtxVideoRemoved>>) -> Self {
        Self { package, removals }
    }

    /// Returns whether there was a package.
    pub fn execute(&self) -> VsrResult<bool> {
        let was_there = self.package.remove()?;
        self.removals.publish(RtxVideoRemoved).map_err(VsrError::Reaction)?;

        Ok(was_there)
    }
}
