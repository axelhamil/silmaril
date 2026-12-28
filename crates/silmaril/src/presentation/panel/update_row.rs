//! One line that says a newer version exists. Installing it is up to the user.

use egui::{Align, Label, Layout, OpenUrl, Ui};

use super::{
    kit::{
        button::{Button, Variant},
        icon::Icon,
        tooltip::WithTooltip,
    },
    state::{Intent, PanelState},
    theme,
};

pub fn show(ui: &mut Ui, state: &PanelState, intents: &mut Vec<Intent>) {
    let Some(version) = state.update.filter(|_| state.settings.check_updates) else {
        return;
    };

    ui.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let close = Button::icon(Icon::X, "Dismiss this version").show(ui);
            if close.tooltip("Hides this line until a later version is out.").clicked() {
                intents.push(Intent::DismissUpdate(version));
            }

            let page = version.page();
            let open = Button::new("Release page", Variant::Outline).small().show(ui);
            if open.tooltip(format!("Opens {page} in your browser.")).clicked() {
                ui.ctx().open_url(OpenUrl::new_tab(page));
            }

            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(Label::new(theme::muted(format!("Silmaril {version} is available"))).truncate());
            });
        });
    });
}
