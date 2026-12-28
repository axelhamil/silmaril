//! One row per setting, drawn from its entry in the catalog: a new setting shows up by itself.

use std::ops::RangeInclusive;

use egui::{Label, Response, Ui};
use silmaril_settings::{Curve, Settings, Shortcuts, SourceHeight, Spline};

use super::{
    kit::{
        button::{Button, Variant},
        curve::CurveEditor,
        field::{Field, Room},
        input::{percent_input, text_input, unit_input},
        radio_card::{RadioCard, radio_cards},
        segments::{self, Segments, segments},
        select::Select,
        slider::Slider,
        switch::{self, switch},
    },
    setting_help,
    state::{Intent, PanelState},
    theme::{self, Weight},
};
use crate::domain::{
    choice::Choice,
    no_effect,
    setting_catalog::SettingKey,
    setting_key::{Scale, Slot, Unit, file_name},
    step::found_words,
};

const PERCENT_WIDTH: f32 = 56.0;
const UNIT_WIDTH: f32 = 72.0;

pub fn show(ui: &mut Ui, key: SettingKey, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let mut settings = state.settings.clone();
    let setting = key.definition();
    let slot = key.slot(&mut settings);
    let is_usable = state.machine.blocks(key, &state.settings).is_none();
    let field = Field {
        label: setting.label,
        hint: setting.hint,
        is_changed: !key.is_default(&state.settings),
        help: setting_help::of_setting(key, state),
        room: match slot {
            Slot::Toggle(_) => Room::End(switch::WIDTH as u32),
            Slot::Choice(_) | Slot::Order(_) | Slot::Curve(_) | Slot::File(_) | Slot::Card(_) => Room::Full,
            _ => Room::Half,
        },
        note: no_effect::reason(key, &state.settings, state.session.as_ref()).filter(|_| is_usable),
    };
    let found = state.found_height();

    let wants_reset = ui
        .add_enabled_ui(is_usable, |ui| {
            field.show(ui, |ui| match slot {
                Slot::Toggle(value) => vec![switch(ui, value, setting.label)],
                Slot::Amount(value, range) => amount(ui, key, value, &range, None),
                Slot::Measure(value, range, unit) => amount(ui, key, value, &range, Some(unit)),
                Slot::Count(value, range) => count(ui, key, value, range),
                Slot::Height(value, scale) => height(ui, key, value, scale, found),
                Slot::Limit(value, _, scale) => limit(ui, key, value, scale),
                Slot::Choice(value) => choice(ui, key, value, state),
                Slot::Curve(value) => vec![curve(ui, key, value)],
                Slot::Card(value) => card(ui, key, value, &state.machine.graphics_cards),
                Slot::Keys(value) => vec![keys(ui, value, setting.label)],
                Slot::File(value) => file(ui, value, state, intents),
                Slot::Order(_) => {
                    ui.label(theme::text(key.shown_value(&state.settings), theme::SM, Weight::Regular));
                    Vec::new()
                }
            })
        })
        .inner;

    if wants_reset {
        key.reset(&mut settings);
    }
    state.settings = settings;
}

fn curve(ui: &mut Ui, key: SettingKey, value: &mut Curve) -> Response {
    let mut points = value.points().to_vec();
    let spline = Spline::new(points.clone());
    let editor = CurveEditor {
        points: &mut points,
        drawn: |from| spline.at(from),
        most_points: Curve::MOST_POINTS,
        gap: Curve::SMALLEST_GAP,
        label: key.definition().label,
    };

    let response = editor.show(ui);
    if let Some(changed) = Curve::new(points).filter(|_| response.changed()) {
        *value = changed;
    }
    response
}

/// The name of the file, why it is left out when it is, and the way to another one.
fn file(ui: &mut Ui, value: &mut String, state: &PanelState, intents: &mut Vec<Intent>) -> Vec<Response> {
    if !value.is_empty() {
        ui.add(Label::new(theme::text(file_name(value), theme::SM, Weight::Medium)).truncate());
        if let Some(problem) = state.look_problem() {
            ui.add(Label::new(theme::text(format!("Left out: {problem}."), theme::XS, Weight::Medium)).wrap());
        }
    }

    ui.horizontal(|ui| {
        let choose = Button::new("Choose a file", Variant::Outline).small().show(ui);
        if choose.clicked() {
            intents.push(Intent::ChooseLook);
        }
        if !value.is_empty() && Button::new("Remove", Variant::Ghost).small().show(ui).clicked() {
            value.clear();
        }
        vec![choose]
    })
    .inner
}

/// Those of the machine, and the wanted one when it is not there.
fn card(ui: &mut Ui, key: SettingKey, value: &mut String, cards: &[String]) -> Vec<Response> {
    let wanted = value.to_lowercase();
    let mut names = vec![String::new()];
    names.extend(cards.iter().cloned());
    let is_named = |name: &String| name.to_lowercase() == wanted;
    let holds = |name: &String| !wanted.is_empty() && name.to_lowercase().contains(&wanted);
    let known = names.iter().position(is_named).or_else(|| names.iter().position(holds));
    let selected = known.unwrap_or(names.len());
    if known.is_none() {
        names.push(value.clone());
    }

    let texts: Vec<String> = names
        .iter()
        .enumerate()
        .map(|(index, name)| match name.as_str() {
            "" => "Automatic".to_owned(),
            name if known.is_none() && index == selected => format!("{name}, not on this computer"),
            name => name.to_owned(),
        })
        .collect();
    let pick = pick(ui, key, &texts, Some(selected));
    if let Some(index) = pick.picked.filter(|index| *index != selected) {
        value.clone_from(&names[index]);
    }

    pick.parts
}

/// What could not be a key is not typed.
fn keys(ui: &mut Ui, value: &mut String, label: &str) -> Response {
    let width = ui.available_width();
    let response = text_input(ui, value, "No key", width);
    ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(label));

    value.retain(Shortcuts::can_hold);
    value.truncate(Shortcuts::LONGEST);
    response
}

/// In percent, or with its unit.
fn amount(
    ui: &mut Ui,
    key: SettingKey,
    value: &mut f32,
    range: &RangeInclusive<f32>,
    unit: Option<&Unit>,
) -> Vec<Response> {
    let label = key.definition().label;
    let default = match key.slot(&mut Settings::default()) {
        Slot::Amount(default, _) | Slot::Measure(default, ..) => *default,
        _ => 0.0,
    };

    ui.horizontal(|ui| {
        let field = if unit.is_some() { UNIT_WIDTH } else { PERCENT_WIDTH };
        let width = ui.available_width() - field - ui.spacing().item_spacing.x;
        let slider = Slider { value: &mut *value, range: range.clone(), default, label };

        let slider = slider.show(ui, width);
        let input = match unit {
            Some(unit) => unit_input(ui, value, range, unit.suffix, label, field),
            None => percent_input(ui, value, range, label, field),
        };
        vec![slider, input]
    })
    .inner
}

fn count(ui: &mut Ui, key: SettingKey, value: &mut u32, range: RangeInclusive<u32>) -> Vec<Response> {
    let numbers: Vec<u32> = range.collect();
    let texts: Vec<String> = numbers.iter().map(u32::to_string).collect();
    let selected = numbers.iter().position(|number| number == value);

    let pick = pick(ui, key, &texts, selected);
    if let Some(index) = pick.picked {
        *value = numbers[index];
    }

    pick.parts
}

/// The usual values, and the current one when it is not among them.
fn limit(ui: &mut Ui, key: SettingKey, value: &mut Option<u32>, scale: &Scale) -> Vec<Response> {
    let unusual = value.filter(|value| !scale.usual.contains(value));
    let options: Vec<Option<u32>> =
        std::iter::once(None).chain(scale.usual.iter().copied().chain(unusual).map(Some)).collect();
    let texts: Vec<String> = options.iter().map(|option| scale.shown(*option)).collect();
    let selected = options.iter().position(|option| option == value);

    let pick = pick(ui, key, &texts, selected);
    if let Some(index) = pick.picked {
        *value = options[index];
    }

    pick.parts
}

/// Both ways to follow the video or the window, the usual values, and the current one when it is not among them. What was
/// found is written beside the automatic one.
fn height(ui: &mut Ui, key: SettingKey, value: &mut SourceHeight, scale: &Scale, found: Option<u32>) -> Vec<Response> {
    let usual = scale.usual.iter().copied().map(SourceHeight::Lines);
    let mut options: Vec<SourceHeight> = [SourceHeight::Auto, SourceHeight::Capture].into_iter().chain(usual).collect();
    if !options.contains(value) {
        options.insert(1, *value);
    }

    let text = |option: &SourceHeight| match found {
        Some(lines) if option.is_automatic() && option == value => {
            format!("{}, {}", scale.shown_height(*option), found_words(lines))
        }
        _ => scale.shown_height(*option),
    };
    let texts: Vec<String> = options.iter().map(text).collect();
    let selected = options.iter().position(|option| option == value);

    let pick = pick(ui, key, &texts, selected);
    if let Some(index) = pick.picked {
        *value = options[index];
    }

    pick.parts
}

/// Side by side where they fit, in a list otherwise.
fn pick(ui: &mut Ui, key: SettingKey, texts: &[String], selected: Option<usize>) -> Segments {
    let width = ui.available_width();
    if segments::width(ui, texts) <= width {
        return segments(ui, texts, selected);
    }

    let select = Select { label: key.definition().label, placeholder: "", empty: "", options: texts, selected };
    let select = select.show(ui, width);

    Segments { picked: select.picked, parts: vec![select.trigger] }
}

fn choice(ui: &mut Ui, key: SettingKey, value: &mut dyn Choice, state: &PanelState) -> Vec<Response> {
    let selected = value.selected().name;
    let options = value.options();
    let cards: Vec<RadioCard<'_>> = options
        .iter()
        .map(|option| {
            let obstacle = state.machine.blocks_option(key, option.name, &state.settings);
            RadioCard {
                title: option.label,
                description: obstacle.as_ref().map_or(option.summary, |obstacle| obstacle.short),
                badge: option.recommended.then_some("Recommended"),
                note: Some(format!("Cost: {}", setting_help::option_cost(key, option, &state.settings).to_lowercase())),
                help: setting_help::of_option(key, option, state),
                is_selected: option.name == selected,
                is_enabled: obstacle.is_none(),
            }
        })
        .collect();

    if let Some(index) = radio_cards(ui, &cards) {
        value.select(options[index].name);
    }

    Vec::new()
}
