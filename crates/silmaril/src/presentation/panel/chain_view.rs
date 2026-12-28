//! The settings, step by step, in the order the picture goes through them.

use egui::{Align, Key, Layout, Modifiers, Ui, vec2};
use silmaril_settings::{Choice, Network};

use super::{
    kit::{
        button::{Button, Variant},
        input::search_input,
        step_card::{StepCard, StepSwitch},
        tooltip::WithTooltip,
    },
    rtx_video_view, setting_help, setting_row,
    state::{Intent, PanelState},
    theme::{self, Weight},
};
use crate::domain::{
    cost::Cost, machine::NeuralStanding, setting_catalog::SettingKey, setting_key::Slot, setting_search::search,
    step::Step,
};

/// Between two settings of the same step.
const ROW_GAP: f32 = 16.0;

pub fn show(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    title(ui, state);
    search_row(ui, state);

    let query = state.search.trim().to_owned();
    if query.is_empty() {
        for step in Step::CHAIN {
            card(ui, step, &step.keys().collect::<Vec<_>>(), state, intents);
        }
        return;
    }

    let found = search(&query);
    if found.iter().all(|key| key.definition().step == Step::View) {
        nothing_found(ui, &query, state);
    }
    for step in Step::CHAIN {
        let keys: Vec<SettingKey> = found.iter().copied().filter(|key| key.definition().step == step).collect();
        if !keys.is_empty() {
            card(ui, step, &keys, state, intents);
        }
    }
}

fn title(ui: &mut Ui, state: &mut PanelState) {
    let are_open = state.open_steps.len() == Step::CHAIN.len();

    ui.horizontal(|ui| {
        ui.label(theme::text("Fine tuning", theme::SM, Weight::Semibold));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (label, help) = if are_open {
                ("Close all", "Shows the seven steps at a glance.")
            } else {
                ("Open all", "Shows every setting of every step.")
            };
            if Button::new(label, Variant::Ghost).small().show(ui).tooltip(help).clicked() {
                state.open_steps = if are_open { [].into() } else { Step::CHAIN.into() };
            }
        });
    });
    ui.label(theme::muted("Optional. The picture goes through these steps, from top to bottom."));
}

fn search_row(ui: &mut Ui, state: &mut PanelState) {
    ui.horizontal(|ui| {
        let clear = Button::new("Clear", Variant::Ghost);
        let has_text = !state.search.is_empty();
        let width = if has_text { ui.available_width() - clear.width(ui) - theme::GAP } else { ui.available_width() };

        let field = search_input(ui, &mut state.search, "Search: noise, skin, blue...", width);
        if ui.input_mut(|input| input.consume_key(Modifiers::COMMAND, Key::F)) {
            field.request_focus();
        }
        // Once something is typed, the tooltip would hide what was found.
        if !has_text {
            field.tooltip("Finds a setting by its name, or by what you see on the screen. Ctrl F comes back here.");
        } else if clear.show(ui).tooltip("Shows every step again.").clicked() {
            state.search.clear();
        }
    });
}

fn nothing_found(ui: &mut Ui, query: &str, state: &mut PanelState) {
    ui.add_space(theme::GAP);
    ui.label(theme::text(format!("No setting matches \"{query}\"."), theme::SM, Weight::Medium));
    ui.label(theme::muted("Try what you see: stripes, noise, dark, blurry, skin."));
    if Button::new("Show every step", Variant::Outline).small().show(ui).tooltip("Clears the search.").clicked() {
        state.search.clear();
    }
}

fn card(ui: &mut Ui, step: Step, keys: &[SettingKey], state: &mut PanelState, intents: &mut Vec<Intent>) {
    let is_searching = !state.search.trim().is_empty();
    let mut settings = state.settings.clone();
    // What prevents DLSS 5 from running, if anything.
    let standing = state.standing();
    let idle = (step == Step::Neural).then(|| idle_words(&standing)).flatten();
    let cost = if idle.is_some() { Cost::None } else { step.cost(&settings) };
    let changed = step.changed(&settings);
    let measured =
        state.session.as_ref().map(|session| session.neural_ms).filter(|ms| step == Step::Neural && *ms > 0.0);
    let cost_text = measured.map_or_else(|| cost_words(cost).to_owned(), |ms| format!("{ms:.1} ms"));
    let stands_in = (step == Step::Upscale && state.rtx_video_problem().is_some()).then_some("FSR 1 stands in");
    let summary = idle.or(stands_in).map_or_else(|| step.summary(&settings), str::to_owned);
    let switch = step.switch().and_then(|key| {
        let Slot::Toggle(value) = key.slot(&mut settings) else {
            return None;
        };
        let help = setting_help::of_setting(key, state);
        Some(StepSwitch { value, label: key.definition().label, is_enabled: help.obstacle.is_none(), help })
    });

    let position = Step::CHAIN.iter().position(|other| *other == step).unwrap_or_default();
    let card = StepCard {
        number: position + 1,
        title: step.words().title,
        summary: &summary,
        cost: &cost_text,
        changes: (changed > 0).then(|| format!("{changed} changed")),
        is_on: step.is_on(&state.settings) && idle.is_none(),
        is_open: is_searching || state.open_steps.contains(&step),
        is_last: is_searching || position + 1 == Step::CHAIN.len(),
        help: setting_help::of_step(step, cost),
        switch,
    };
    // The switch works on a copy, given back before the rows change anything.
    let switched = step.switch();
    let before = state.settings.clone();
    let is_toggled = card.show(ui, |ui| body(ui, step, keys, state, intents));
    if let Some(key) = switched.filter(|key| key.value_text(&settings) != key.value_text(&before)) {
        let _ = key.write_text(&mut state.settings, &key.value_text(&settings));
    }

    if is_toggled && !is_searching && !state.open_steps.remove(&step) {
        state.open_steps.insert(step);
    }
}

fn idle_words(standing: &NeuralStanding) -> Option<&'static str> {
    match standing {
        NeuralStanding::Unsupported(_) => Some("Not on this computer"),
        NeuralStanding::NoModel => Some("Import the model first"),
        NeuralStanding::MissingNetwork(_) => Some("This network is not in your model"),
        NeuralStanding::Stopped(_) => Some("Stopped"),
        _ => None,
    }
}

fn cost_words(cost: Cost) -> &'static str {
    if cost == Cost::None { "" } else { cost.label() }
}

fn body(ui: &mut Ui, step: Step, keys: &[SettingKey], state: &mut PanelState, intents: &mut Vec<Intent>) {
    ui.label(theme::muted(step.words().detail));
    if step == Step::Neural {
        model(ui, state, intents);
    }
    if step == Step::Upscale {
        rtx_video_view::show(ui, state, intents);
    }

    // The switch of a step is in its title.
    for key in keys.iter().filter(|key| step.switch() != Some(**key)) {
        ui.add_space(ROW_GAP - theme::GAP);
        setting_row::show(ui, *key, state);
    }

    ui.add_space(theme::GAP);
    reset_row(ui, step, state);
}

fn reset_row(ui: &mut Ui, step: Step, state: &mut PanelState) {
    let has_changes = step.changed(&state.settings) > 0;
    let help = if has_changes {
        "Puts the default values of this step back. Undo cancels it."
    } else {
        "Every setting of this step already has its default value."
    };

    ui.add_enabled_ui(has_changes, |ui| {
        let label = format!("Reset {}", step.words().title);
        if Button::new(&label, Variant::Outline).small().show(ui).tooltip(help).clicked() {
            step.reset(&mut state.settings);
        }
    });
}

/// What the network needs before its settings mean anything.
fn model(ui: &mut Ui, state: &PanelState, intents: &mut Vec<Intent>) {
    if let Some(obstacle) = state.machine.blocks(SettingKey::Intensity, &state.settings) {
        ui.label(theme::text(obstacle, theme::XS, Weight::Medium));
    }
    if state.machine.neural_obstacle.is_some() {
        return;
    }

    let is_complete = Network::default()
        .options()
        .iter()
        .all(|option| state.machine.blocks_option(SettingKey::Network, option.name).is_none());
    let label = if state.machine.imported.is_empty() { "Import the model" } else { "Import another copy" };
    if !is_complete {
        import_button(ui, label, state, intents);
    }
}

pub fn import_button(ui: &mut Ui, label: &str, state: &PanelState, intents: &mut Vec<Intent>) {
    let help = if state.is_importing {
        "The model is being read. It takes a few seconds."
    } else {
        "Choose your copy of nvngx_dlssnr.dll, the NVIDIA file that holds the network. It is only read, never run, and \
         nothing leaves this computer."
    };
    let label = if state.is_importing { "Importing..." } else { label };

    ui.add_enabled_ui(!state.is_importing, |ui| {
        ui.set_min_size(vec2(0.0, theme::height::SM));
        if Button::new(label, Variant::Outline).small().show(ui).tooltip(help).clicked() {
            intents.push(Intent::ImportModel);
        }
    });
}
