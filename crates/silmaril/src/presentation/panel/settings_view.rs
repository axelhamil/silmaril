//! One section per group of settings. The rows come from the list of keys: a new setting shows up by itself.

use std::ops::RangeInclusive;

use egui::{Align, CollapsingHeader, Layout, RichText, Ui, UiBuilder, vec2};
use silmaril_settings::{Choice, Network, Settings};

use super::{
    option_cell::{OptionCell, option_grid},
    state::{Intent, PanelState},
    theme,
    widgets::{AmountSlider, amount_field, chip, quiet_text, reset_button, switch},
};
use crate::domain::setting_key::{Section, SettingKey, Slot};

const LABEL_WIDTH: f32 = 118.0;
const HEIGHTS: [u32; 5] = [480, 720, 1080, 1440, 2160];
const FRAME_LIMITS: [u32; 4] = [24, 30, 60, 120];

pub fn show(ui: &mut Ui, section: Section, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let title = RichText::new(section.title()).font(theme::heading());
    let has_changes = !section.is_default(&state.settings);

    let header = CollapsingHeader::new(title).id_salt(section.title()).default_open(true).show_unindented(ui, |ui| {
        if section == Section::Neural {
            model_row(ui, state, intents);
        }

        let is_usable = section != Section::Neural || !state.imported.is_empty();
        ui.add_enabled_ui(is_usable, |ui| section.keys().for_each(|key| setting(ui, key, state)));
        ui.add_space(8.0);
    });

    if has_changes && section_reset(ui, section, header.header_response.rect) {
        section.reset(&mut state.settings);
    }
}

/// The explanation of a setting, with the command that changes it.
pub fn help(key: SettingKey) -> String {
    format!("{}\n\nsilmaril set {}", key.hint(), key.usage())
}

fn section_reset(ui: &mut Ui, section: Section, header: egui::Rect) -> bool {
    let row = header.with_max_x(ui.max_rect().right());
    let layout = Layout::right_to_left(Align::Center);
    let mut corner = ui.new_child(UiBuilder::new().max_rect(row).layout(layout));

    corner
        .add(egui::Button::new(quiet_text("Reset")).frame(false))
        .on_hover_text(format!("Reset everything in {}", section.title()))
        .clicked()
}

fn setting(ui: &mut Ui, key: SettingKey, state: &mut PanelState) {
    let is_default = key.is_default(&state.settings);
    let unavailable = unavailable_networks(key, &state.imported);

    let wants_reset = match key.slot(&mut state.settings) {
        Slot::Choice(value) => {
            let wants_reset = row(ui, key, is_default, |_| {});
            choice(ui, value, is_default, &unavailable);
            wants_reset
        }
        slot => row(ui, key, is_default, |ui| control(ui, key, slot, is_default)),
    };

    if wants_reset {
        key.reset(&mut state.settings);
    }
}

/// The name on the left, the way back to the default on the right, the control in between.
fn row(ui: &mut Ui, key: SettingKey, is_default: bool, control: impl FnOnce(&mut Ui)) -> bool {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(vec2(LABEL_WIDTH, theme::ROW), Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(LABEL_WIDTH);
            ui.label(key.label()).on_hover_text(help(key));
        });

        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            let wants_reset = reset_button(ui, is_default, key.label());
            ui.with_layout(Layout::left_to_right(Align::Min), control);
            wants_reset
        })
        .inner
    })
    .inner
}

fn control(ui: &mut Ui, key: SettingKey, slot: Slot<'_>, is_default: bool) {
    match slot {
        Slot::Toggle(value) => {
            switch(ui, value, is_default, key.label()).on_hover_text(help(key));
        }
        Slot::Amount(value, range) => amount(ui, key, value, range),
        Slot::Count(value, range) => count(ui, value, range, is_default),
        Slot::Limit(value, _) => limit(ui, key, value, is_default),
        Slot::Choice(_) => {}
    }
}

fn amount(ui: &mut Ui, key: SettingKey, value: &mut f32, range: RangeInclusive<f32>) {
    let default = match key.slot(&mut Settings::default()) {
        Slot::Amount(default, _) => *default,
        _ => 0.0,
    };
    let width = ui.available_width() - theme::VALUE_WIDTH - ui.spacing().item_spacing.x;

    AmountSlider { value, range: range.clone(), default, label: key.label() }
        .show(ui, width.max(60.0))
        .on_hover_text(help(key));
    amount_field(ui, value, &range);
}

fn count(ui: &mut Ui, value: &mut u32, range: RangeInclusive<u32>, is_default: bool) {
    for number in range {
        if chip(ui, &number.to_string(), *value == number, is_default).clicked() {
            *value = number;
        }
    }
}

/// The usual values, and the current one when it is not among them.
fn limit(ui: &mut Ui, key: SettingKey, value: &mut Option<u32>, is_default: bool) {
    let (usual, none, unit) = match key {
        SettingKey::SourceHeight => (HEIGHTS.as_slice(), "As shown", "p"),
        _ => (FRAME_LIMITS.as_slice(), "None", ""),
    };
    let unusual = value.filter(|value| !usual.contains(value));
    let numbers = usual.iter().copied().chain(unusual).map(|number| (Some(number), format!("{number}{unit}")));
    let options = std::iter::once((None, none.to_owned())).chain(numbers);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (option, text) in options {
            if chip(ui, &text, *value == option, is_default).clicked() {
                *value = option;
            }
        }
    });
}

fn choice(ui: &mut Ui, value: &mut dyn Choice, is_default: bool, unavailable: &[&str]) {
    let selected = value.selected().name;
    let options = value.options();
    let cells: Vec<OptionCell<'_>> = options
        .iter()
        .map(|option| OptionCell {
            option,
            is_selected: option.name == selected,
            is_default,
            unavailable: unavailable.contains(&option.name).then_some("Not imported yet"),
        })
        .collect();

    if let Some(index) = option_grid(ui, &cells) {
        value.select(options[index].name);
    }
}

fn unavailable_networks(key: SettingKey, imported: &[Network]) -> Vec<&'static str> {
    if key != SettingKey::Network {
        return Vec::new();
    }

    let is_missing = |name: &&str| !imported.iter().any(|network| network.selected().name == *name);
    Network::default().options().iter().map(|option| option.name).filter(is_missing).collect()
}

fn model_row(ui: &mut Ui, state: &PanelState, intents: &mut Vec<Intent>) {
    if !state.is_neural_supported {
        ui.label(quiet_text("DLSS 5 only runs on Linux with an NVIDIA RTX card. Everything else works here."));
        return;
    }
    if state.is_importing {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(quiet_text("Importing the model"));
        });
        return;
    }

    let is_missing = state.imported.is_empty();
    if is_missing {
        ui.label(quiet_text(
            "DLSS 5 needs NVIDIA's model, which cannot be shipped with Silmaril. Import it once from your own copy of \
             nvngx_dlssnr.dll. Everything else works without it.",
        ));
    }
    let import = ui
        .button(if is_missing { "Import the model" } else { "Import another copy" })
        .on_hover_text("The file is read, never run. Nothing leaves this machine.");
    if import.clicked() {
        intents.push(Intent::ImportModel);
    }
}
