use silmaril_settings::Settings;

use crate::{application::error::AppResult, domain::session::WindowChoice};

pub trait OverlayLauncher: Send + Sync {
    fn launch(&self, window: &WindowChoice, settings: Settings) -> AppResult<()>;
}
