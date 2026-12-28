//! The rules of the application. Nothing here touches a file, a socket, the GPU or the screen.

pub mod frame_budget;
pub mod machine;
pub mod no_effect;
pub mod session;
pub mod update;
pub mod video_height;
pub mod window;

pub use silmaril_settings::{
    chain_advice, choice, cost, fold, history, preset, preset_book, setting_catalog, setting_key, setting_search, step,
    view_mode,
};
