use std::sync::Arc;

use crate::{
    application::{
        error::AppResult,
        ports::{
            overlay_launcher::OverlayLauncher, session_control::SessionControl,
            settings_repository::SettingsRepository, window_catalog::WindowCatalog,
        },
    },
    domain::session::WindowChoice,
};

/// One overlay at a time: the one that runs makes way for the new one, once that one is known to have a window.
#[derive(Clone)]
pub struct StartSession {
    session: Arc<dyn SessionControl>,
    settings: Arc<dyn SettingsRepository>,
    windows: Arc<dyn WindowCatalog>,
    launcher: Arc<dyn OverlayLauncher>,
}

impl StartSession {
    pub fn new(
        session: Arc<dyn SessionControl>,
        settings: Arc<dyn SettingsRepository>,
        windows: Arc<dyn WindowCatalog>,
        launcher: Arc<dyn OverlayLauncher>,
    ) -> Self {
        Self { session, settings, windows, launcher }
    }

    pub fn execute(&self, window: Option<&str>) -> AppResult<()> {
        let window = WindowChoice::from_text(window);
        let settings = self.settings.load()?;
        self.windows.check(&window)?;

        self.session.stop()?;

        self.launcher.launch(&window, settings)
    }
}
