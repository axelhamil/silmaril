use std::path::Path;

use silmaril_settings::Settings;

use crate::{application::error::AppResult, domain::session::SessionStatus};

/// The overlay that may be running, in this process or in another one. Nothing running is not a failure.
pub trait SessionControl: Send + Sync {
    fn status(&self) -> AppResult<Option<SessionStatus>>;
    fn apply(&self, settings: &Settings) -> AppResult<()>;
    /// Looks again at what is installed: the networks, and the RTX Video package.
    fn reload_models(&self) -> AppResult<()>;
    /// Writes what the overlay shows into a PNG file that does not exist yet.
    fn save_picture(&self, path: &Path) -> AppResult<()>;
    /// Returns once the overlay is gone, with whether there was one.
    fn stop(&self) -> AppResult<bool>;
}
