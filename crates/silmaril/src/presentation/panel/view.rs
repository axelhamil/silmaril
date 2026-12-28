use egui::{CentralPanel, Frame, Margin, Panel, RichText, ScrollArea, Ui, UiBuilder, vec2};

use super::{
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

    if ui.available_width() >= TWO_COLUMNS {
        two_columns(ui, state, keys, &mut intents);
    } else {
        one_column(ui, state, keys, &mut intents);
    }

    intents
}

fn one_column(ui: &mut Ui, state: &mut PanelState, keys: KeyBindings, intents: &mut Vec<Intent>) {
    Panel::top("stage").frame(padded(14)).show(ui, |ui| {
        stage_view::show(ui, state, intents);
        notice(ui, state);
    });

    CentralPanel::default().frame(padded(0)).show(ui, |ui| {
        scrolled(ui, "all", |ui| {
            presets_view::show(ui, state, intents);
            sections(ui, state, intents);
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
    let (text, color) = match &state.notice {
        None => return,
        Some(Notice::Info(text)) => (text.clone(), theme::SILVER),
        Some(Notice::Problem(text)) => (text.clone(), theme::ROSE),
    };

    Frame::new().fill(theme::WELL).inner_margin(Margin::symmetric(10, 6)).corner_radius(4).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            let width = ui.available_width() - 70.0;
            ui.allocate_ui(vec2(width, 0.0), |ui| {
                ui.set_width(width);
                ui.label(RichText::new(text).color(color));
            });
            if ui.button("Close").clicked() {
                state.notice = None;
            }
        });
    });
}

fn padded(vertical: i8) -> Frame {
    Frame::new().fill(theme::NIGHT).inner_margin(Margin::symmetric(theme::MARGIN as i8, vertical))
}
