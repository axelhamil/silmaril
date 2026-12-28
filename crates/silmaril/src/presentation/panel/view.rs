use egui::{CentralPanel, Frame, Margin, Panel, ScrollArea, Ui, UiBuilder};

use super::{
    kit::{alert::alert, separator},
    presets_view, settings_view,
    shortcuts_view::{self, KeyBindings},
    stage_view,
    state::{Intent, Notice, PanelState},
    theme,
};
use crate::domain::setting_key::Section;

/// From this width on, the settings sit beside the picture instead of under it.
const TWO_COLUMNS: f32 = 860.0;
const SIDE_WIDTH: f32 = 430.0;
/// Beyond that, a value is too far from its name.
const WIDEST_SETTINGS: f32 = 760.0;

pub fn show(ui: &mut Ui, state: &mut PanelState, keys: KeyBindings) -> Vec<Intent> {
    let mut intents = Vec::new();
    // Under the lines between the panels, which egui draws on the bare window.
    ui.painter().rect_filled(ui.max_rect(), 0, theme::color::BACKGROUND);

    if ui.available_width() >= TWO_COLUMNS {
        two_columns(ui, state, keys, &mut intents);
    } else {
        one_column(ui, state, keys, &mut intents);
    }

    intents
}

fn one_column(ui: &mut Ui, state: &mut PanelState, keys: KeyBindings, intents: &mut Vec<Intent>) {
    Panel::top("stage").show_separator_line(true).frame(padded(14)).show(ui, |ui| {
        stage_view::show(ui, state, intents);
        notice(ui, state);
    });

    CentralPanel::default().frame(padded(0)).show(ui, |ui| {
        scrolled(ui, "all", |ui| {
            presets_view::show(ui, state, intents);
            separator(ui);
            sections(ui, state, intents);
            separator(ui);
            shortcuts_view::show(ui, keys);
        });
    });
}

fn two_columns(ui: &mut Ui, state: &mut PanelState, keys: KeyBindings, intents: &mut Vec<Intent>) {
    Panel::left("side").frame(padded(14)).exact_size(SIDE_WIDTH).resizable(false).show(ui, |ui| {
        stage_view::show(ui, state, intents);
        notice(ui, state);
        ui.add_space(8.0);
        scrolled(ui, "side", |ui| {
            presets_view::show(ui, state, intents);
            separator(ui);
            shortcuts_view::show(ui, keys);
        });
    });

    CentralPanel::default().frame(padded(14)).show(ui, |ui| {
        scrolled(ui, "settings", |ui| {
            ui.set_max_width(ui.available_width().min(WIDEST_SETTINGS));
            sections(ui, state, intents);
        });
    });
}

fn sections(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    for section in [Section::Video, Section::Neural, Section::Detail, Section::Color] {
        if section != Section::Video {
            separator(ui);
        }
        settings_view::show(ui, section, state, intents);
    }
}

/// The scroll bar goes in the margin of the panel, beside the content instead of over it.
fn scrolled(ui: &mut Ui, name: &str, content: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    let mut area = ui.available_rect_before_wrap();
    area.max.x += theme::MARGIN;

    let mut ui = ui.new_child(UiBuilder::new().max_rect(area));
    ScrollArea::vertical().id_salt(name).auto_shrink(false).show(&mut ui, |ui| {
        ui.set_max_width(width);
        content(ui);
        ui.add_space(theme::MARGIN);
    });
}

fn notice(ui: &mut Ui, state: &mut PanelState) {
    let is_dismissed = match &state.notice {
        None => false,
        Some(Notice::Info(text)) => alert(ui, text, false),
        Some(Notice::Problem(text)) => alert(ui, text, true),
    };

    if is_dismissed {
        state.notice = None;
    }
}

fn padded(vertical: i8) -> Frame {
    Frame::new().fill(theme::color::BACKGROUND).inner_margin(Margin::symmetric(theme::MARGIN as i8, vertical))
}
