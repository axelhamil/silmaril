//! The settings, step by step, in the order the picture goes through them.

use egui::{Align, Key, Label, Layout, Modifiers, Ui, vec2};
use silmaril_settings::Network;

use super::{
    kit::{
        button::{Button, Variant},
        collapsible::Collapsible,
        input::search_input,
        step_card::{StepCard, StepSwitch},
        tooltip::{Help, WithTooltip},
    },
    order_view::{self, Movable},
    setting_help, setting_row,
    state::{Intent, PanelState},
    theme::{self, Weight},
};
use crate::domain::{
    chain_advice,
    choice::Choice,
    cost::Cost,
    fold::Fold,
    session::StepTime,
    setting_catalog::SettingKey,
    setting_search::search,
    step::{Step, changed_words},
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
        every_step(ui, steps, state, intents);
    } else {
        found_settings(ui, &query, steps, state, intents);
    }
}

fn every_step(ui: &mut Ui, steps: impl Iterator<Item = Step>, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let movables: Vec<Movable> =
        steps.filter_map(|step| card(ui, step, &step.keys().collect::<Vec<_>>(), state, intents)).collect();

    order_view::follow(ui, &movables, &mut state.settings.order);
}

fn found_settings(
    ui: &mut Ui,
    query: &str,
    steps: impl Iterator<Item = Step>,
    state: &mut PanelState,
    intents: &mut Vec<Intent>,
) {
    let found = search(query);
    let found_in =
        |step: Step| -> Vec<SettingKey> { found.iter().copied().filter(|key| key.definition().step == step).collect() };
    if found.iter().all(|key| key.definition().step == Step::View) {
        nothing_found(ui, query, state);
    }

    // These have no card.
    for key in [Step::Order, Step::Shortcuts].into_iter().flat_map(found_in) {
        setting_row::show(ui, key, state, intents);
        ui.add_space(theme::GAP);
    }
    for step in steps {
        let keys = found_in(step);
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

/// What the card of a step says, open or not.
struct CardWords {
    summary: String,
    cost: String,
    changes: Option<String>,
    warning: Option<&'static str>,
    help: Help,
    /// Something prevents the step from running, whatever its settings.
    is_idle: bool,
}

impl CardWords {
    fn of(step: Step, state: &PanelState) -> Self {
        let settings = &state.settings;
        let idle = if step == Step::Neural { state.standing().obstacle() } else { None };
        let is_idle = idle.is_some();
        let cost = if is_idle { Cost::None } else { step.cost(settings) };
        let time = state.session.as_ref().and_then(|session| session.times.as_ref()).map(|times| times.of(step));
        let block = step.block().filter(|_| !is_idle);

        Self {
            summary: idle.map_or_else(|| summary(step, state), str::to_owned),
            cost: cost_words(cost, time),
            changes: changed_words(step.changed(settings)),
            warning: block.and_then(|block| chain_advice::warning(block, settings, state.found_height())),
            help: setting_help::of_step(step, cost, time),
            is_idle,
        }
    }
}

fn summary(step: Step, state: &PanelState) -> String {
    if step == Step::Upscale && state.upscaler_problem().is_some() {
        return "FSR 1 stands in".to_owned();
    }

    step.summary(&state.settings, state.found_height())
}

/// The time once measured, or what to expect.
fn cost_words(cost: Cost, time: Option<StepTime>) -> String {
    match (cost, time) {
        (Cost::None, _) => String::new(),
        (_, Some(StepTime::Own(ms))) => format!("{ms:.1} ms"),
        (_, Some(StepTime::WithOutput)) => "in Output".to_owned(),
        (_, None) => cost.label().to_owned(),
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
    let words = CardWords::of(step, state);
    let order = state.settings.order;
    let position = Step::in_order(order).position(|other| other == step).unwrap_or_default();
    let block = step.block().filter(|_| !is_searching);
    let was_on = step.is_on(&state.settings);
    let mut is_on = was_on;

    let card = StepCard {
        number: position + 1,
        title: step.words().title,
        summary: &words.summary,
        cost: &words.cost,
        changes: words.changes,
        is_on: was_on && !words.is_idle,
        is_open: is_searching || state.open_steps.contains(&step),
        is_last: is_searching || step == Step::Output,
        is_in_movable_list: !is_searching,
        grip: block.map(|block| order_view::grip(block, order)),
        warning: words.warning,
        help: words.help,
        switch: step.switch().map(|key| step_switch(key, &mut is_on, state)),
    };
    let shown = card.show(ui, |ui| body(ui, step, keys, state, intents));

    if is_on != was_on {
        step.turn(&mut state.settings, is_on);
    }
    if shown.is_toggled && !is_searching && !state.open_steps.remove(&step) {
        state.open_steps.insert(step);
    }

    let (block, grip) = block.zip(shown.grip)?;
    Some(Movable { block, place: shown.place, grip })
}

fn step_switch<'a>(key: SettingKey, value: &'a mut bool, state: &PanelState) -> StepSwitch<'a> {
    let help = setting_help::of_setting(key, state);

    StepSwitch { value, label: key.definition().label, is_enabled: help.obstacle.is_none(), help }
}

fn body(ui: &mut Ui, step: Step, keys: &[SettingKey], state: &mut PanelState, intents: &mut Vec<Intent>) {
    ui.label(theme::muted(step.words().detail));
    if step == Step::Neural {
        model(ui, state, intents);
    }
    if let Some(problem) = state.upscaler_problem().filter(|_| step == Step::Upscale) {
        let text = format!("FSR 1 stands in for {}: {problem}.", state.settings.upscaler.selected().label);
        ui.add(Label::new(theme::text(text, theme::XS, Weight::Medium)).wrap());
    }

    let is_searching = !state.search.trim().is_empty();
    // The switch of a step is in its title.
    for key in keys.iter().filter(|key| step.switch() != Some(**key)) {
        if is_searching || key.definition().fold.is_none() {
            ui.add_space(ROW_GAP - theme::GAP);
            setting_row::show(ui, *key, state, intents);
        }
    }
    if !is_searching {
        folds(ui, keys, state, intents);
    }

    ui.add_space(theme::GAP);
    reset_row(ui, step, state);
}

/// What few people need, under one title for each purpose.
fn folds(ui: &mut Ui, keys: &[SettingKey], state: &mut PanelState, intents: &mut Vec<Intent>) {
    for fold in Fold::ALL {
        let keys: Vec<SettingKey> = keys.iter().copied().filter(|key| key.definition().fold == Some(fold)).collect();
        if keys.is_empty() {
            continue;
        }

        let changed = keys.iter().filter(|key| !key.is_default(&state.settings)).count();
        let note = changed_words(changed).unwrap_or_default();
        let fold = Collapsible { title: fold.title(), note: &note, is_open_at_first: false, help: fold.hint() };
        fold.show(ui, |ui| {
            for key in keys {
                setting_row::show(ui, key, state, intents);
                ui.add_space(ROW_GAP - theme::GAP);
            }
        });
    }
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
        .all(|option| state.machine.blocks_option(SettingKey::Network, option.name, &state.settings).is_none());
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
