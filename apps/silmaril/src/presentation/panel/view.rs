use egui::{CentralPanel, Frame, Id, Margin, Panel, ScrollArea, Ui, UiBuilder};

use super::{
    chain_view, guide_view,
    kit::{alert::alert, separator, tooltip::follow_keyboard},
    presets_view,
    shortcuts_view::{self, KeyBindings},
    stage_view,
    state::{Intent, Notice, PanelState},
    theme,
};

/// From this width on, the settings sit beside the picture instead of under it.
const TWO_COLUMNS: f32 = 860.0;
const SIDE_WIDTH: f32 = 430.0;
/// Beyond that, a value is too far from its name.
const WIDEST_SETTINGS: f32 = 760.0;
/// Under that height, the top would leave too little room for the rest: it scrolls with it.
const FIXED_TOP: f32 = 720.0;
/// What a fixed top leaves at least to the rest. A long message can make it take the whole window.
const ROOM_UNDER_TOP: f32 = 240.0;

pub fn show(ui: &mut Ui, state: &mut PanelState, keys: KeyBindings) -> Vec<Intent> {
    let mut intents = Vec::new();
    follow_keyboard(ui.ctx());
    state.recognize_preset();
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
    let height = ui.available_height();
    let is_top_fixed = height >= FIXED_TOP && height - last_top_height(ui) >= ROOM_UNDER_TOP;
    if is_top_fixed {
        Panel::top("stage").show_separator_line(true).frame(padded(14)).show(ui, |ui| stage(ui, state, intents));
    }

    CentralPanel::default().frame(padded(0)).show(ui, |ui| {
        scrolled(ui, "all", |ui| {
            ui.add_space(theme::GAP);
            if !is_top_fixed {
                stage(ui, state, intents);
            }
            guide_view::show(ui, state, intents);
            presets_view::show(ui, state, intents);
            separator(ui);
            chain_view::show(ui, state, intents);
            separator(ui);
            shortcuts_view::show(ui, keys, state, intents);
        });
    });
}

fn two_columns(ui: &mut Ui, state: &mut PanelState, keys: KeyBindings, intents: &mut Vec<Intent>) {
    Panel::left("side").frame(padded(14)).exact_size(SIDE_WIDTH).resizable(false).show(ui, |ui| {
        scrolled(ui, "side", |ui| {
            stage(ui, state, intents);
            guide_view::show(ui, state, intents);
            presets_view::show(ui, state, intents);
            separator(ui);
            shortcuts_view::show(ui, keys, state, intents);
        });
    });

    CentralPanel::default().frame(padded(14)).show(ui, |ui| {
        scrolled(ui, "settings", |ui| {
            ui.set_max_width(ui.available_width().min(WIDEST_SETTINGS));
            chain_view::show(ui, state, intents);
        });
    });
}

fn stage(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let place = ui.scope(|ui| {
        stage_view::show(ui, state, intents);
        notice(ui, state);
    });
    let height = place.response.rect.height();

    if height != last_top_height(ui) {
        ui.data_mut(|data| data.insert_temp(top_height_id(), height));
        ui.ctx().request_repaint();
    }
}

fn last_top_height(ui: &Ui) -> f32 {
    ui.data(|data| data.get_temp(top_height_id())).unwrap_or_default()
}

fn top_height_id() -> Id {
    Id::unique("height of the top")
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
