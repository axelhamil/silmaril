use crate::{
    application::error::PlatformResult,
    domain::window::{Mechanism, Target, WindowInfo},
};

/// What this desktop tells of its windows.
pub trait WindowCatalog: Send + Sync {
    /// Those that can be enhanced.
    fn windows(&self) -> PlatformResult<Vec<WindowInfo>>;
    /// Fails, with the reason, when an overlay would not find the target.
    fn check(&self, target: &Target) -> PlatformResult<()>;
    fn mechanism(&self) -> PlatformResult<Mechanism>;
}
