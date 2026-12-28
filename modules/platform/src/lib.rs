//! What depends on the operating system: finding a window, capturing it, and showing an overlay that lets input through.

mod application;
mod domain;
mod infrastructure;

pub use application::{
    error::{PlatformError, PlatformResult},
    ports::window_catalog::WindowCatalog,
    use_cases::list_windows::ListWindows,
};
pub use domain::window::{Mechanism, Target, WindowInfo};
pub use infrastructure::{
    Browser, Session,
    contract::{Platform, SessionEvent},
    system_windows::SystemWindows,
};
