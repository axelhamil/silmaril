use super::system;
use crate::{
    application::{
        error::{PlatformError, PlatformResult},
        ports::window_catalog::WindowCatalog,
    },
    domain::window::{Mechanism, Target, WindowInfo},
};

/// The windows of the desktop this process runs on.
pub struct SystemWindows;

impl WindowCatalog for SystemWindows {
    fn windows(&self) -> PlatformResult<Vec<WindowInfo>> {
        system::windows().map_err(PlatformError::Windows)
    }

    fn check(&self, target: &Target) -> PlatformResult<()> {
        system::check(target).map_err(PlatformError::Target)
    }

    fn mechanism(&self) -> PlatformResult<Mechanism> {
        system::mechanism().map_err(PlatformError::Windows)
    }
}
