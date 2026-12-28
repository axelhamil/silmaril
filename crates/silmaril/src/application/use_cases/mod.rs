pub mod apply_preset;
pub mod delete_preset;
pub mod diagnose;
pub mod dismiss_update;
pub mod finish_guide;
pub mod import_model;
pub mod install_rtx_video;
pub mod list_windows;
pub mod look_for_update;
pub mod preview_settings;
pub mod remove_rtx_video;
pub mod rename_preset;
pub mod save_preset;
pub mod save_settings;
pub mod start_session;
pub mod stop_session;
pub mod take_screenshot;
pub mod toggle_compare;
pub mod toggle_session;
pub mod update_setting;

#[cfg(test)]
pub mod doubles;
#[cfg(test)]
mod tests;
