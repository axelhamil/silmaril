use crate::{
    application::error::AppResult,
    domain::{session::WindowChoice, window::Window},
};

/// How this desktop shows the effect.
pub struct DesktopReport {
    pub name: String,
    /// What the user must know when the effect cannot always follow the video, in full sentences.
    pub limit: Option<String>,
}

pub trait WindowCatalog: Send + Sync {
    fn windows(&self) -> AppResult<Vec<Window>>;
    /// Fails, with the reason, when an overlay would not find the window.
    fn check(&self, window: &WindowChoice) -> AppResult<()>;
    fn desktop(&self) -> AppResult<DesktopReport>;
}
