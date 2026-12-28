//! The top of the panel: which window, on or off, what happens now, and what is looked at.

use egui::{Align, Key, Layout, Modifiers, Ui};

use super::{
    kit::{
        brand::jewel,
        button::{Button, Variant},
        icon::Icon,
        segments::segments,
        select::Select,
        tooltip::{Help, WithTooltip},
    },
    setting_row,
    state::{Intent, PanelState},
    status_card,
    theme::{self, Weight},
    update_row,
};
use crate::domain::{setting_catalog::SettingKey, view_mode::ViewMode};

pub fn show(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    title_row(ui, state, intents);
    update_row::show(ui, state, intents);
    window_row(ui, state, intents);
    status_card::show(ui, state, intents);
    if state.is_active() {
        view_row(ui, state, intents);
    }
}

fn title_row(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    ui.horizontal(|ui| {
        jewel(ui, 20.0);
        ui.label(theme::text("Silmaril", theme::BASE, Weight::Semibold));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            power_button(ui, state, intents);
            undo_button(ui, state);
        });
    });
}

/// Keeps its place when there is nothing to undo.
fn undo_button(ui: &mut Ui, state: &mut PanelState) {
    let last = state.history.last_change(&state.settings);
    let help = match last.as_slice() {
        [] => Help { obstacle: Some("Nothing to undo yet.".to_owned()), .."Takes your last change back.".into() },
        [key] => format!("Takes the last change back: {}. Ctrl Z does the same.", key.definition().label).into(),
        keys => format!("Takes the last change back: {} settings. Ctrl Z does the same.", keys.len()).into(),
    };
    let button = ui.add_enabled_ui(!last.is_empty(), |ui| Button::icon(Icon::Undo, "Undo").show(ui).tooltip(help));

    // A text field undoes its own typing.
    let is_typing = ui.ctx().text_edit_focused();
    let is_typed = !is_typing && ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::Z));
    if button.inner.clicked() || is_typed {
        state.undo();
    }
}

fn power_button(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    if state.is_active() {
        let help = "Removes the effect and gives the graphics card back. Your settings are kept.";
        if Button::new("Stop", Variant::Outline).show(ui).tooltip(help).clicked() {
            intents.push(Intent::Stop);
        }
        return;
    }

    let has_window = state.window.is_some();
    let help = Help {
        obstacle: (!has_window).then(|| "Open a video in a window first.".to_owned()),
        ..Help::from("Enhances the chosen window, and keeps going when this panel closes.")
    };
    let start = ui.add_enabled_ui(has_window, |ui| Button::new("Start", Variant::Default).show(ui).tooltip(help)).inner;
    if start.clicked() {
        // Whoever presses Start wants to see the effect.
        if ViewMode::of(&state.settings) == ViewMode::Original {
            ViewMode::Enhanced.apply(&mut state.settings);
        }
        intents.push(Intent::Start);
    }
}

fn window_row(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let titles: Vec<String> = state.windows.iter().map(|window| window.text().to_owned()).collect();
    let chosen = state.window.as_ref();
    let selected = chosen.and_then(|chosen| state.windows.iter().position(|window| window.is_same(chosen)));
    let select = Select {
        label: "Window",
        placeholder: "No window found",
        empty: "Open a video in a window, then come back here.",
        options: &titles,
        selected,
    };

    let width = ui.available_width();
    let select = select.show(ui, width);
    if select.trigger.clicked() {
        intents.push(Intent::RefreshWindows);
    }
    select.trigger.tooltip(Help {
        title: "Window to enhance".to_owned(),
        text: "Choose the window that plays the video. While the effect runs, choosing another one moves it there."
            .to_owned(),
        ..Help::default()
    });

    let Some(index) = select.picked.filter(|index| Some(*index) != selected) else {
        return;
    };
    state.window = state.windows.get(index).cloned();
    if state.session.is_some() {
        intents.push(Intent::Start);
    }
}

fn view_row(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let current = ViewMode::of(&state.settings);
    let labels = ViewMode::ALL.map(|mode| mode.label().to_owned());

    let segments = segments(ui, &labels, ViewMode::ALL.iter().position(|mode| *mode == current));
    for (part, mode) in segments.parts.into_iter().zip(ViewMode::ALL) {
        part.tooltip(mode.hint());
    }
    if let Some(index) = segments.picked {
        ViewMode::ALL[index].apply(&mut state.settings);
    }

    let help = "Saves what you see over the video, as a PNG file in your Pictures folder.";
    let is_running = state.session.is_some();
    ui.add_enabled_ui(is_running, |ui| {
        if Button::new("Save a picture", Variant::Outline).small().show(ui).tooltip(help).clicked() {
            intents.push(Intent::TakeScreenshot);
        }
    });

    if ViewMode::of(&state.settings) == ViewMode::Split {
        setting_row::show(ui, SettingKey::ComparePosition, state, intents);
    }
}
