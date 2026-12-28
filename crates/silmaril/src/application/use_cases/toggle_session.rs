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

    pub fn execute(&self, window: Option<&str>) -> AppResult<()> {
        let was_running = self.stop.execute()?;
        if was_running {
            return Ok(());
        }

        self.start.execute(window)
    }
}
