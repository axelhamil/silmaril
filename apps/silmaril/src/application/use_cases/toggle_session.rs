use std::sync::Arc;

use super::start_session::StartSession;
use crate::application::{error::AppResult, ports::session_control::SessionControl};

pub struct ToggleSession {
    start: StartSession,
    session: Arc<dyn SessionControl>,
}

impl ToggleSession {
    pub fn new(start: StartSession, session: Arc<dyn SessionControl>) -> Self {
        Self { start, session }
    }

    /// Whether an overlay ran, and was stopped.
    pub fn execute(&self, window: Option<&str>) -> AppResult<bool> {
        let was_running = self.session.stop()?;
        if !was_running {
            self.start.execute(window)?;
        }

        Ok(was_running)
    }
}
