//! The top of the panel: which window, on or off, and what the overlay does.

use egui::{Align, Layout, Ui};

use super::{
    kit::{
        brand::jewel,
        button::{Button, Variant},
        select::Select,
        switch::switch,
        tooltip::WithTooltip,
    },
    settings_view::{self, help},
    state::{Intent, PanelState, is_same, window_text},
    status_card,
    theme::{self, Weight},
};
use crate::domain::setting_key::{SettingKey, Slot};

pub fn show(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    title_row(ui, state, intents);
    window_row(ui, state, intents);
    status_card::show(ui, state);
    view_row(ui, state);
    if state.settings.compare.enabled {
        settings_view::setting(ui, SettingKey::ComparePosition, state);
    }
}

fn title_row(ui: &mut Ui, state: &PanelState, intents: &mut Vec<Intent>) {
    ui.horizontal(|ui| {
        jewel(ui, 20.0);
        ui.label(theme::text("Silmaril", theme::BASE, Weight::Semibold));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| power_button(ui, state, intents));
    });
}

fn power_button(ui: &mut Ui, state: &PanelState, intents: &mut Vec<Intent>) {
    if state.is_active() {
        if Button::new("Stop", Variant::Outline).show(ui).clicked() {
            intents.push(Intent::Stop);
        }
        return;
    }

    let has_window = state.window.is_some();
    let help = if has_window {
        "Enhance the chosen window. The overlay stays when this panel closes."
    } else {
        "Choose a window first."
    };
    let start = ui.add_enabled_ui(has_window, |ui| Button::new("Start", Variant::Default).show(ui).tooltip(help)).inner;
    if start.clicked() {
        intents.push(Intent::Start);
    }
}

fn window_row(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let titles: Vec<String> = state.windows.iter().map(|window| window_text(window).to_owned()).collect();
    let chosen = state.window.as_ref();
    let selected = chosen.and_then(|chosen| state.windows.iter().position(|window| is_same(window, chosen)));
    let select = Select {
        label: "Window",
        placeholder: "No window to enhance",
        empty: "Open a video in a window, then come back here.",
        options: &titles,
        selected,
    };

    let width = ui.available_width();
    let select = select.show(ui, width);
    if select.trigger.clicked() {
        intents.push(Intent::RefreshWindows);
    }
    select.trigger.tooltip("The window to enhance. While the overlay runs, choosing another one moves it there.");

    let Some(index) = select.picked.filter(|index| Some(*index) != selected) else {
        return;
    };
    state.window = state.windows.get(index).cloned();
    if state.session.is_some() {
        intents.push(Intent::Start);
    }
}

fn view_row(ui: &mut Ui, state: &mut PanelState) {
    ui.horizontal(|ui| {
        for key in [SettingKey::CompareEnabled, SettingKey::ShowStats] {
            if let Slot::Toggle(value) = key.slot(&mut state.settings) {
                switch(ui, value, key.label()).tooltip(help(key));
                ui.label(theme::text(key.label(), theme::SM, Weight::Medium)).tooltip(help(key));
                ui.add_space(theme::GAP);
            }
        }
    });
}
