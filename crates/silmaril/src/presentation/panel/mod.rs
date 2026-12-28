//! The control panel. The view draws the state and returns what the user asked for; the controller carries it out.

mod chain_view;
mod controller;
mod guide_view;
mod kit;
mod order_view;
mod presets_view;
mod rtx_video_view;
#[cfg(all(test, feature = "screenshots"))]
mod screenshots;
mod setting_help;
mod setting_row;
mod shortcuts_view;
mod stage_view;
mod state;
mod status_card;
#[cfg(test)]
mod tests;
mod theme;
mod update_row;
mod view;

pub use controller::PanelUseCases;
pub use shortcuts_view::KeyBindings;

use self::controller::PanelController;
use crate::application::signals::Emit;

/// Also the name of the desktop entry, so the system shows its icon.
pub const APP_ID: &str = "silmaril";

/// Opens the window and stays until it closes. `connect` wires the use cases to what the panel is told.
pub fn run(connect: impl FnOnce(Emit) -> anyhow::Result<PanelUseCases>, keys: KeyBindings) -> anyhow::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Silmaril")
            .with_app_id(APP_ID)
            // Otherwise eframe puts the icon of egui in the macOS Dock.
            .with_icon(egui::IconData::default())
            .with_inner_size([440.0, 860.0])
            .with_min_inner_size([360.0, 420.0]),
        ..Default::default()
    };

    eframe::run_native(
        APP_ID,
        options,
        Box::new(|creation| {
            theme::install(&creation.egui_ctx);
            Ok(Box::new(PanelController::new(&creation.egui_ctx, connect, keys)?))
        }),
    )
    .map_err(|error| anyhow::anyhow!("cannot open the panel: {error}"))
}
