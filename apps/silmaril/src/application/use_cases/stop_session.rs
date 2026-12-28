use std::sync::Arc;

use crate::application::{error::AppResult, ports::SessionControl};

#[derive(Clone)]
pub struct StopSession {
    session: Arc<dyn SessionControl>,
}

impl StopSession {
    pub fn new(session: Arc<dyn SessionControl>) -> Self {
        Self { session }
    }

    /// Whether an overlay was running.
    pub fn execute(&self) -> AppResult<bool> {
        self.session.stop()
    }
}
