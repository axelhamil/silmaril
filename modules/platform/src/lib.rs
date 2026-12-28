//! What depends on the operating system: finding a window, capturing it, and showing an overlay that lets input through.

mod domain;
mod infrastructure;

pub use domain::window::{Mechanism, Target, WindowInfo};
pub use infrastructure::contract::{Event, Platform};
pub use infrastructure::{Browser, Session, check, mechanism, windows};
