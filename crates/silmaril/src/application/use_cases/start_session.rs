use std::sync::Arc;

use crate::{
    application::{
        error::AppResult,
        ports::{OverlayLauncher, SessionControl, SettingsRepository},
    },
    domain::session::WindowChoice,
};

/// One overlay at a time: the one that runs makes way for the new one.
#[derive(Clone)]
pub struct StartSession {
    session: Arc<dyn SessionControl>,
    settings: Arc<dyn SettingsRepository>,
    launcher: Arc<dyn OverlayLauncher>,
}

impl StartSession {
    pub fn new(
        session: Arc<dyn SessionControl>,
        settings: Arc<dyn SettingsRepository>,
        launcher: Arc<dyn OverlayLauncher>,
    ) -> Self {
        Self { session, settings, launcher }
    }

    pub fn execute(&self, window: Option<&str>) -> AppResult<()> {
        let window = WindowChoice::from_text(window);
        let settings = self.settings.load()?;

        self.session.stop()?;

        self.launcher.launch(&window, settings)
    }
}
