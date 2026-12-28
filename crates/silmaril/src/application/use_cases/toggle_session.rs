use super::{start_session::StartSession, stop_session::StopSession};
use crate::application::error::AppResult;

pub struct ToggleSession {
    start: StartSession,
    stop: StopSession,
}

impl ToggleSession {
    pub fn new(start: StartSession, stop: StopSession) -> Self {
        Self { start, stop }
    }

    /// Whether an overlay ran, and was stopped.
    pub fn execute(&self, window: Option<&str>) -> AppResult<bool> {
        let was_running = self.stop.execute()?;
        if !was_running {
            self.start.execute(window)?;
        }

        Ok(was_running)
    }
}
