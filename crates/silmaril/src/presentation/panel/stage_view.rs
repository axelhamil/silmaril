//! The top of the panel: which window, on or off, and what the screen shows.

use egui::{Align, ComboBox, Layout, RichText, Ui, vec2};

use super::{
    light_bar::light_bar,
    settings_view::help,
    state::{Intent, PanelState, is_same, window_text},
    theme,
    widgets::{primary_button, quiet_text, switch},
};
use crate::domain::{
    session::{Phase, SessionStatus},
    setting_key::{SettingKey, Slot},
};

pub fn show(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    title_row(ui, state, intents);
    ui.add_space(4.0);
    window_row(ui, state, intents);
    ui.add_space(6.0);
    screen(ui, state);
    status_row(ui, state);
    ui.add_space(2.0);
    view_row(ui, state);
}

fn title_row(ui: &mut Ui, state: &PanelState, intents: &mut Vec<Intent>) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Silmaril").font(theme::wordmark()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| power_button(ui, state, intents));
    });
}

fn power_button(ui: &mut Ui, state: &PanelState, intents: &mut Vec<Intent>) {
    if state.is_active() {
        if ui.add(egui::Button::new("Stop").min_size(vec2(76.0, 32.0))).clicked() {
            intents.push(Intent::Stop);
        }
        return;
    }

    let start = primary_button(ui, "Start", state.window.is_some())
        .on_hover_text("Enhance the chosen window. The overlay stays when this panel closes.")
        .on_disabled_hover_text("Choose a window first.");
    if start.clicked() {
        intents.push(Intent::Start);
    }
}

fn window_row(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let selected = state.window.as_ref().map_or("No window to enhance", window_text).to_owned();
    let picker = ComboBox::from_id_salt("window").width(ui.available_width()).truncate().selected_text(selected);

    let picker = picker.show_ui(ui, |ui| window_list(ui, state, intents)).response;
    if picker.clicked() {
        intents.push(Intent::RefreshWindows);
    }
    picker.on_hover_text("The window to enhance. While the overlay runs, choosing another one moves it there.");
}

fn window_list(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    if state.windows.is_empty() {
        ui.label("Open a video in a window, then come back here.");
    }

    for window in &state.windows {
        let is_chosen = state.window.as_ref().is_some_and(|chosen| is_same(chosen, window));
        let row = egui::Button::selectable(is_chosen, window_text(window)).truncate();
        if !ui.add(row).on_hover_text(&window.app).clicked() || is_chosen {
            continue;
        }

        state.window = Some(window.clone());
        if state.session.is_some() {
            intents.push(Intent::Start);
        }
    }
}

fn screen(ui: &mut Ui, state: &mut PanelState) {
    let is_running = state.session.is_some();
    let is_enhanced = is_running && state.settings.enabled;
    let compare = &mut state.settings.compare;
    let split = match (compare.enabled, is_enhanced) {
        (true, _) => compare.position,
        (false, true) => 0.0,
        (false, false) => 1.0,
    };

    let (response, dragged) = light_bar(ui, split, is_running);
    if let Some(position) = dragged {
        compare.enabled = true;
        compare.position = (position * 100.0).round() / 100.0;
    }
    response.on_hover_text("Drag to compare the original, on the left, with the result, on the right.");
}

fn status_row(ui: &mut Ui, state: &PanelState) {
    let Some(session) = &state.session else {
        ui.label(quiet_text(if state.is_launching { "Starting" } else { "Stopped" }));
        return;
    };

    ui.columns_const(|[left, middle, right]| {
        if session.phase == Phase::Running {
            left.label(quiet_text(size(session.source)).color(theme::SILVER));
            right.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                ui.label(quiet_text(size(session.output)).color(theme::GOLD));
            });
        }
        middle.vertical_centered(|ui| {
            ui.label(quiet_text(activity(session))).on_hover_text(costs(session));
        });
    });

    if session.phase == Phase::Hidden {
        ui.label(quiet_text("The overlay waits for its window to be the active one. Move this panel to another screen to see changes live."));
        return;
    }
    if let Some(reason) = &session.neural_off {
        ui.label(quiet_text(format!("DLSS 5 is not running: {reason}.")));
    }
}

fn activity(session: &SessionStatus) -> String {
    match session.phase {
        Phase::Starting => "Starting".to_owned(),
        Phase::Hidden => "Hidden".to_owned(),
        Phase::Running => format!("{:.0} fps, {:.1} ms", session.fps, session.total_ms),
    }
}

fn costs(session: &SessionStatus) -> String {
    format!(
        "GPU time per frame: {:.1} ms in all, of which {:.1} ms for DLSS 5.\nAt 60 fps, a frame lasts 16.7 ms.",
        session.total_ms, session.neural_ms
    )
}

fn size((width, height): (u32, u32)) -> String {
    format!("{width} × {height}")
}

fn view_row(ui: &mut Ui, state: &mut PanelState) {
    ui.horizontal(|ui| {
        for key in [SettingKey::CompareEnabled, SettingKey::ShowStats] {
            let is_default = key.is_default(&state.settings);
            if let Slot::Toggle(value) = key.slot(&mut state.settings) {
                switch(ui, value, is_default, key.label()).on_hover_text(help(key));
                ui.label(key.label()).on_hover_text(help(key));
                ui.add_space(12.0);
            }
        }
    });
}
