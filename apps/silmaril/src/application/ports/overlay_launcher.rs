use silmaril_platform::Target;
use silmaril_settings::Settings;

use crate::application::error::AppResult;

pub trait OverlayLauncher: Send + Sync {
    fn launch(&self, target: &Target, settings: Settings) -> AppResult<()>;
}
