//! The settings, step by step, in the order the picture goes through them.

use egui::{Align, Key, Label, Layout, Modifiers, Ui, vec2};
use silmaril_settings::Network;

use super::{
    kit::{
        button::{Button, Variant},
        input::search_input,
        step_card::{StepCard, StepSwitch},
        tooltip::WithTooltip,
    },
    order_view::{self, Movable},
    rtx_video_view, setting_help, setting_row,
    state::{Intent, PanelState},
    theme::{self, Weight},
};
use crate::domain::{
    chain_advice, choice::Choice, cost::Cost, machine::NeuralStanding, session::StepTime, setting_catalog::SettingKey,
    setting_key::Slot, setting_search::search, step::Step,
};

/// Between two settings of the same step.
const ROW_GAP: f32 = 16.0;

pub fn show(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    // One order for the whole frame, whatever moves meanwhile.
    let steps = Step::in_order(state.settings.order);
    title(ui, state, steps.clone());
    search_row(ui, state);

    let query = state.search.trim().to_owned();
    if query.is_empty() {
        let movables: Vec<Movable> =
            steps.filter_map(|step| card(ui, step, &step.keys().collect::<Vec<_>>(), state, intents)).collect();
        order_view::follow(ui, &movables, &mut state.settings.order);
        return;
    }

    let found = search(&query);
    if found.iter().all(|key| key.definition().step == Step::View) {
        nothing_found(ui, &query, state);
    }
    if found.contains(&SettingKey::Order) {
        setting_row::show(ui, SettingKey::Order, state);
        ui.add_space(theme::GAP);
    }
    for step in steps {
        let keys: Vec<SettingKey> = found.iter().copied().filter(|key| key.definition().step == step).collect();
        if !keys.is_empty() {
            card(ui, step, &keys, state, intents);
        }
    }
}

fn title(ui: &mut Ui, state: &mut PanelState, steps: impl Iterator<Item = Step> + Clone) {
    let are_open = steps.clone().all(|step| state.open_steps.contains(&step));

    ui.horizontal(|ui| {
        ui.label(theme::text("Fine tuning", theme::SM, Weight::Semibold));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (label, help) = if are_open {
                ("Close all", "Shows the steps at a glance.")
            } else {
                ("Open all", "Shows every setting of every step.")
            };
            if Button::new(label, Variant::Ghost).small().show(ui).tooltip(help).clicked() {
                state.open_steps = if are_open { [].into() } else { steps.collect() };
            }
            order_view::reset_button(ui, state);
        });
    });
    ui.label(theme::muted(
        "Optional. The picture goes through these steps, from top to bottom. Drag a handle to change the order.",
    ));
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

/// Returns the step when it can be moved.
fn card(
    ui: &mut Ui,
    step: Step,
    keys: &[SettingKey],
    state: &mut PanelState,
    intents: &mut Vec<Intent>,
) -> Option<Movable> {
    let is_searching = !state.search.trim().is_empty();
    let mut settings = state.settings.clone();
    // What prevents DLSS 5 from running, if anything.
    let standing = state.standing();
    let idle = (step == Step::Neural).then(|| idle_words(&standing)).flatten();
    let cost = if idle.is_some() { Cost::None } else { step.cost(&settings) };
    let changed = step.changed(&settings);
    let time = state.session.as_ref().and_then(|session| session.times.as_ref()).map(|times| times.of(step));
    let cost_text = time.filter(|_| cost != Cost::None).map_or_else(|| cost_words(cost).to_owned(), time_words);
    let stands_in = (step == Step::Upscale && state.upscaler_problem().is_some()).then_some("FSR 1 stands in");
    let summary = idle.or(stands_in).map_or_else(|| step.summary(&settings, state.found_height()), str::to_owned);
    let switch = step.switch().and_then(|key| {
        let Slot::Toggle(value) = key.slot(&mut settings) else {
            return None;
        };
        let help = setting_help::of_setting(key, state);
        Some(StepSwitch { value, label: key.definition().label, is_enabled: help.obstacle.is_none(), help })
    });

    let order = state.settings.order;
    let block = step.block().filter(|_| !is_searching);
    let position = Step::in_order(order).position(|other| other == step).unwrap_or_default();
    let card = StepCard {
        number: position + 1,
        title: step.words().title,
        summary: &summary,
        cost: &cost_text,
        changes: (changed > 0).then(|| format!("{changed} changed")),
        is_on: step.is_on(&state.settings) && idle.is_none(),
        is_open: is_searching || state.open_steps.contains(&step),
        is_last: is_searching || step == Step::Output,
        is_in_movable_list: !is_searching,
        grip: block.map(|block| order_view::grip(block, order)),
        warning: step
            .block()
            .filter(|_| idle.is_none())
            .and_then(|block| chain_advice::warning(block, &state.settings, state.found_height())),
        help: setting_help::of_step(step, cost, time),
        switch,
    };
    // The switch works on a copy, given back before the rows change anything.
    let switched = step.switch();
    let before = state.settings.clone();
    let shown = card.show(ui, |ui| body(ui, step, keys, state, intents));
    if let Some(key) = switched.filter(|key| key.value_text(&settings) != key.value_text(&before)) {
        let _ = key.write_text(&mut state.settings, &key.value_text(&settings));
    }

    if shown.is_toggled && !is_searching && !state.open_steps.remove(&step) {
        state.open_steps.insert(step);
    }

    let (block, grip) = block.zip(shown.grip)?;
    Some(Movable { block, place: shown.place, grip })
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

fn time_words(time: StepTime) -> String {
    match time {
        StepTime::Own(ms) => format!("{ms:.1} ms"),
        StepTime::WithOutput => "in Output".to_owned(),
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
        if let Some(problem) = state.upscaler_problem() {
            let text = format!("FSR 1 stands in for {}: {problem}.", state.settings.upscaler.selected().label);
            ui.add(Label::new(theme::text(text, theme::XS, Weight::Medium)).wrap());
        }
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
    let is_searching = !state.search.trim().is_empty();
    let has_changes = step.changed(&state.settings) > 0;
    let help = if has_changes {
        "Puts the default values of this step back. Undo cancels it."
    } else {
        "Every setting of this step already has its default value."
    };

    ui.horizontal(|ui| {
        ui.add_enabled_ui(has_changes, |ui| {
            let label = format!("Reset {}", step.words().title);
            if Button::new(&label, Variant::Outline).small().show(ui).tooltip(help).clicked() {
                step.reset(&mut state.settings);
            }
        });
        if let Some(block) = step.block().filter(|_| !is_searching) {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| order_view::move_buttons(ui, block, state));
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
