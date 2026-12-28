use std::sync::Arc;

use silmaril_settings::Settings;

use crate::application::{error::AppResult, ports::SessionControl};

/// Shows settings on the running overlay without saving them, to follow a slider.
pub struct PreviewSettings {
    session: Arc<dyn SessionControl>,
}

impl PreviewSettings {
    pub fn new(session: Arc<dyn SessionControl>) -> Self {
        Self { session }
    }

    pub fn execute(&self, settings: Settings) -> AppResult<()> {
        self.session.apply(&settings.sanitized())
    }
}
