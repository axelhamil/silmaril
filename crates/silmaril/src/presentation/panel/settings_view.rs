//! One section per group of settings. The rows come from the list of keys: a new setting shows up by itself.

use std::ops::RangeInclusive;

use egui::{Align, Layout, Ui, vec2};
use silmaril_settings::{Choice, Network, Settings};

use super::{
    kit::{
        button::{Button, Variant},
        collapsible::Collapsible,
        icon::Icon,
        input::percent_input,
        radio_card::{RadioCard, radio_cards},
        segments::{self, segments},
        select::Select,
        slider::Slider,
        switch::{self, switch},
        tooltip::WithTooltip,
    },
    state::{Intent, PanelState},
    theme::{self, Weight, height},
};
use crate::domain::setting_key::{Section, SettingKey, Slot};

/// Room for the longest name of a slider and its reset button.
const LABEL_WIDTH: f32 = 140.0;
/// Added around the fields that take several lines.
const FIELD_GAP: f32 = 6.0;
const PERCENT_WIDTH: f32 = 52.0;
const HEIGHTS: [u32; 5] = [480, 720, 1080, 1440, 2160];
const FRAME_LIMITS: [u32; 4] = [24, 30, 60, 120];

pub fn show(ui: &mut Ui, section: Section, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let has_changes = !section.is_default(&state.settings);
    let is_usable = section != Section::Neural || !state.imported.is_empty();

    let wants_reset = Collapsible { title: section.title(), is_open_at_first: true }.show(
        ui,
        |ui| has_changes && section_reset(ui, section),
        |ui| {
            if section == Section::Neural {
                model_row(ui, state, intents);
            }
            ui.add_enabled_ui(is_usable, |ui| section.keys().for_each(|key| setting(ui, key, state)));
        },
    );

    if wants_reset {
        section.reset(&mut state.settings);
    }
}

/// The explanation of a setting, with the command that changes it.
pub fn help(key: SettingKey) -> String {
    format!("{}\n\nsilmaril set {}", key.hint(), key.usage())
}

pub fn setting(ui: &mut Ui, key: SettingKey, state: &mut PanelState) {
    let is_default = key.is_default(&state.settings);
    let unavailable = unavailable_networks(key, &state.imported);

    let wants_reset = match key.slot(&mut state.settings) {
        Slot::Toggle(value) => toggle(ui, key, value, is_default),
        Slot::Amount(value, range) => amount(ui, key, value, &range, is_default),
        Slot::Count(value, range) => count(ui, key, value, range, is_default),
        Slot::Limit(value, _) => limit(ui, key, value, is_default),
        Slot::Choice(value) => choice(ui, key, value, &unavailable, is_default),
    };

    if wants_reset {
        key.reset(&mut state.settings);
    }
}

fn section_reset(ui: &mut Ui, section: Section) -> bool {
    let help = format!("Reset everything in {}", section.title());

    Button::new("Reset", Variant::Ghost).small().show(ui).tooltip(help).clicked()
}

/// The name of the setting, followed by the way back to its default value once it has changed.
fn name(ui: &mut Ui, key: SettingKey, is_default: bool) -> bool {
    ui.label(theme::text(key.label(), theme::SM, Weight::Medium)).tooltip(help(key));
    if is_default {
        return false;
    }

    let reset = format!("Reset {}", key.label());
    Button::icon(Icon::RotateCcw, &reset).show(ui).tooltip(&reset).clicked()
}

/// The name on the left, the control beside it.
fn row(ui: &mut Ui, key: SettingKey, is_default: bool, control: impl FnOnce(&mut Ui)) -> bool {
    ui.horizontal(|ui| {
        let layout = Layout::left_to_right(Align::Center);
        let wants_reset = ui
            .allocate_ui_with_layout(vec2(LABEL_WIDTH, height::DEFAULT), layout, |ui| {
                ui.set_min_size(vec2(LABEL_WIDTH, height::DEFAULT));
                ui.spacing_mut().item_spacing.x = 2.0;
                name(ui, key, is_default)
            })
            .inner;
        control(ui);

        wants_reset
    })
    .inner
}

/// The name with its explanation under it.
fn described(ui: &mut Ui, key: SettingKey, is_default: bool) -> bool {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let wants_reset = ui
            .horizontal(|ui| {
                ui.set_min_height(height::SM);
                name(ui, key, is_default)
            })
            .inner;
        ui.label(theme::muted(key.hint()));

        wants_reset
    })
    .inner
}

fn toggle(ui: &mut Ui, key: SettingKey, value: &mut bool, is_default: bool) -> bool {
    let width = ui.available_width() - switch::WIDTH - 2.0 * theme::GAP;

    let wants_reset = ui
        .horizontal_top(|ui| {
            let wants_reset = ui
                .allocate_ui(vec2(width, 0.0), |ui| {
                    ui.set_width(width);
                    described(ui, key, is_default)
                })
                .inner;
            ui.add_space(theme::GAP);
            switch(ui, value, key.label()).tooltip(help(key));

            wants_reset
        })
        .inner;
    ui.add_space(FIELD_GAP);

    wants_reset
}

fn amount(ui: &mut Ui, key: SettingKey, value: &mut f32, range: &RangeInclusive<f32>, is_default: bool) -> bool {
    let default = match key.slot(&mut Settings::default()) {
        Slot::Amount(default, _) => *default,
        _ => 0.0,
    };

    row(ui, key, is_default, |ui| {
        let width = ui.available_width() - PERCENT_WIDTH - ui.spacing().item_spacing.x;
        let slider = Slider { value: &mut *value, range: range.clone(), default, label: key.label() };

        slider.show(ui, width.max(60.0)).tooltip(help(key));
        percent_input(ui, value, range, PERCENT_WIDTH);
    })
}

fn count(ui: &mut Ui, key: SettingKey, value: &mut u32, range: RangeInclusive<u32>, is_default: bool) -> bool {
    let numbers: Vec<u32> = range.collect();
    let texts: Vec<String> = numbers.iter().map(u32::to_string).collect();

    row(ui, key, is_default, |ui| {
        let selected = numbers.iter().position(|number| number == value);
        if let Some(index) = pick(ui, key, &texts, selected) {
            *value = numbers[index];
        }
    })
}

/// The usual values, and the current one when it is not among them.
fn limit(ui: &mut Ui, key: SettingKey, value: &mut Option<u32>, is_default: bool) -> bool {
    let (usual, none, unit) = match key {
        SettingKey::SourceHeight => (HEIGHTS.as_slice(), "As shown", "p"),
        _ => (FRAME_LIMITS.as_slice(), "None", ""),
    };
    let unusual = value.filter(|value| !usual.contains(value));
    let numbers = usual.iter().copied().chain(unusual).map(|number| (Some(number), format!("{number}{unit}")));
    let (options, texts): (Vec<Option<u32>>, Vec<String>) =
        std::iter::once((None, none.to_owned())).chain(numbers).unzip();

    row(ui, key, is_default, |ui| {
        let selected = options.iter().position(|option| option == value);
        if let Some(index) = pick(ui, key, &texts, selected) {
            *value = options[index];
        }
    })
}

/// Side by side where they fit, in a list otherwise.
fn pick(ui: &mut Ui, key: SettingKey, texts: &[String], selected: Option<usize>) -> Option<usize> {
    let width = ui.available_width();
    if segments::width(ui, texts) <= width {
        return segments(ui, texts, selected);
    }

    let select = Select { label: key.label(), placeholder: "", empty: "", options: texts, selected };
    let select = select.show(ui, width);
    select.trigger.tooltip(help(key));

    select.picked
}

fn choice(ui: &mut Ui, key: SettingKey, value: &mut dyn Choice, unavailable: &[&str], is_default: bool) -> bool {
    ui.add_space(FIELD_GAP);
    let wants_reset = described(ui, key, is_default);

    let selected = value.selected().name;
    let options = value.options();
    let cards: Vec<RadioCard<'_>> = options
        .iter()
        .map(|option| {
            let is_enabled = !unavailable.contains(&option.name);
            RadioCard {
                title: option.label,
                description: if is_enabled { option.summary } else { "Not imported yet" },
                badge: option.recommended.then_some("Recommended"),
                tooltip: option.detail,
                is_selected: option.name == selected,
                is_enabled,
            }
        })
        .collect();

    if let Some(index) = radio_cards(ui, &cards) {
        value.select(options[index].name);
    }
    ui.add_space(FIELD_GAP);

    wants_reset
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
        ui.label(theme::muted("DLSS 5 only runs on Linux with an NVIDIA RTX card. Everything else works here."));
        return;
    }
    if state.is_importing {
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().size(16.0));
            ui.label(theme::muted("Importing the model"));
        });
        return;
    }

    let is_missing = state.imported.is_empty();
    if is_missing {
        ui.label(theme::muted(
            "DLSS 5 needs NVIDIA's model, which cannot be shipped with Silmaril. Import it once from your own copy of \
             nvngx_dlssnr.dll. Everything else works without it.",
        ));
    }
    let import = Button::new(if is_missing { "Import the model" } else { "Import another copy" }, Variant::Outline)
        .small()
        .show(ui)
        .tooltip("The file is read, never run. Nothing leaves this machine.");
    if import.clicked() {
        intents.push(Intent::ImportModel);
    }
}
