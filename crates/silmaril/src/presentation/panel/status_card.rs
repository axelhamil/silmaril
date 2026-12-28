//! What happens right now: the state in one sentence, DLSS 5, and the time of a frame against what it may take.

use egui::{Align, CornerRadius, CursorIcon, Frame, Label, Layout, Margin, Sense, Stroke, Ui};

use super::{
    chain_view::import_button,
    kit::{
        badge::{self, badge},
        button::{Button, Variant},
        meter::meter,
        tooltip::{Help, WithTooltip, explained},
    },
    state::{Intent, PanelState},
    theme::{self, Weight, color, height, radius},
};
use crate::domain::{
    choice::Choice,
    frame_budget::{FrameBudget, Pace},
    machine::NeuralStanding,
    session::{Phase, SessionStatus},
    setting_catalog::SettingKey,
    view_mode::ViewMode,
};

/// Under that width, some messages take two lines: the height is kept for all, so that nothing moves.
const ONE_LINE: f32 = 460.0;
const NEURAL_HELP: &str = "The neural network from NVIDIA that rebuilds detail and light. It is the strongest step, \
                           and the others work without it.";

pub fn show(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let frame = Frame::new()
        .fill(color::CARD)
        .stroke(Stroke::new(1.0, color::BORDER))
        .corner_radius(CornerRadius::same(radius::XL))
        .inner_margin(Margin::same(11));

    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        headline(ui, state, intents);
        neural_row(ui, state, intents);
        if state.is_active() {
            budget(ui, state);
        }
    });
}

fn headline(ui: &mut Ui, state: &PanelState, intents: &mut Vec<Intent>) {
    let (name, variant, help) = match state.session.as_ref().map(|session| session.phase) {
        Some(Phase::Running) => ("On", badge::Variant::Default, "The effect is over the video."),
        Some(Phase::Hidden) => ("Waiting", badge::Variant::Secondary, "The effect waits for the video to come back."),
        Some(Phase::Starting) => ("Starting", badge::Variant::Secondary, "The effect is about to appear."),
        None if state.is_launching => ("Starting", badge::Variant::Secondary, "The effect is about to appear."),
        None => ("Off", badge::Variant::Secondary, "Nothing is changed on your screen."),
    };

    ui.horizontal_top(|ui| {
        badge(ui, name, variant).tooltip(help);
        ui.vertical(|ui| {
            if ui.available_width() < ONE_LINE {
                ui.set_min_height(2.0 * theme::XS.line + 2.0);
            }
            ui.add_space(2.0);
            ui.add(Label::new(theme::text(message(state), theme::XS, Weight::Regular)).wrap());
        });
    });
    if state.windows.is_empty() && !state.is_active() {
        let look = Button::new("Look again", Variant::Outline).small().show(ui);
        if look.tooltip("Searches for open windows again.").clicked() {
            intents.push(Intent::RefreshWindows);
        }
    }
}

fn message(state: &PanelState) -> String {
    let Some(session) = &state.session else {
        let text = match (state.is_launching, state.window.is_some()) {
            (true, _) => "Preparing the effect. It takes a few seconds.",
            (false, true) if let Some(limit) = &state.desktop_limit => limit,
            (false, true) => "Press Start to enhance this window. You can change everything while it runs.",
            (false, false) => "No video window found. Open a video in your browser, then come back here.",
        };
        return text.to_owned();
    };

    match (session.phase, ViewMode::of(&state.settings)) {
        (Phase::Starting, _) => "Preparing the effect. It takes a few seconds.".to_owned(),
        (Phase::Hidden, _) => "The video is covered or not on the screen. The effect comes back with it.".to_owned(),
        (Phase::Running, ViewMode::Original) => "You are looking at the original video.".to_owned(),
        (Phase::Running, ViewMode::Split) => "Original on the left, result on the right.".to_owned(),
        (Phase::Running, ViewMode::Enhanced) if state.upscaler_problem().is_some() => {
            let chosen = state.settings.upscaler.selected().label;
            format!("The video is enhanced, with FSR 1 in the place of {chosen}. The Upscale step says why.")
        }
        (Phase::Running, ViewMode::Enhanced) => {
            format!("The video is enhanced, from {} to {}.", size(session.source), size(session.output))
        }
    }
}

enum Action {
    None,
    Import,
    TurnOn,
    Use(silmaril_settings::Network),
    TryAgain,
}

fn neural_row(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let (text, action) = match state.standing() {
        NeuralStanding::Unsupported(_) => ("Not on this computer. The other steps work.".to_owned(), Action::None),
        NeuralStanding::NoModel => ("Needs a file from NVIDIA. Optional.".to_owned(), Action::Import),
        NeuralStanding::SwitchedOff => ("Off. The other steps go on.".to_owned(), Action::TurnOn),
        NeuralStanding::MissingNetwork(other) => {
            let wanted = state.settings.neural.network.selected().label;
            (format!("The {wanted} network is not in your model."), Action::Use(other))
        }
        NeuralStanding::Stopped(reason) => (format!("Stopped: {reason}."), Action::TryAgain),
        NeuralStanding::Loading => ("Loading the network. The other steps already work.".to_owned(), Action::None),
        NeuralStanding::Running => ("Running.".to_owned(), Action::None),
        NeuralStanding::Ready => ("Ready.".to_owned(), Action::None),
    };
    let help = Help {
        title: "DLSS 5".to_owned(),
        obstacle: state.machine.blocks(SettingKey::NeuralEnabled, &state.settings),
        text: NEURAL_HELP.to_owned(),
        facts: Vec::new(),
    };

    ui.horizontal(|ui| {
        ui.set_min_height(height::SM);
        explained(ui, theme::text("DLSS 5", theme::XS, Weight::Semibold), help);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            action_button(ui, action, state, intents);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(Label::new(theme::muted(text)).wrap());
            });
        });
    });
}

fn action_button(ui: &mut Ui, action: Action, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let button = |ui: &mut Ui, label: &str, help: &str| {
        Button::new(label, Variant::Outline).small().show(ui).tooltip(help).clicked()
    };

    match action {
        Action::None => {}
        Action::Import => import_button(ui, "Import", state, intents),
        Action::TurnOn => {
            if button(ui, "Turn on", "Turns DLSS 5 on, with the settings it had.") {
                state.settings.neural.enabled = true;
            }
        }
        Action::Use(network) => {
            let label = format!("Use {}", network.selected().label);
            if button(ui, &label, "Takes the network your model holds.") {
                state.settings.neural.network = network;
            }
        }
        Action::TryAgain => {
            if button(ui, "Try again", "Starts the effect again. If it stops again, lower the Work scale.") {
                intents.push(Intent::Start);
            }
        }
    }
}

fn budget(ui: &mut Ui, state: &PanelState) {
    let idle = SessionStatus::default();
    let session = state.session.as_ref().filter(|session| session.phase == Phase::Running);
    let budget = FrameBudget::new(session.unwrap_or(&idle), state.settings.frame_limit);
    let fps = session.map_or(0.0, |session| session.fps);

    ui.spacing_mut().item_spacing.y = 6.0;
    let figures = ui.horizontal(|ui| {
        let time = format!("{:.1} of {:.1} ms per frame", budget.spent_ms(), budget.allowed_ms);
        let time = Label::new(theme::text(time, theme::XS, Weight::Mono)).sense(Sense::hover());
        let time = ui.add(time).on_hover_cursor(CursorIcon::Help);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            explained(ui, theme::text(format!("{fps:.0} fps"), theme::XS, Weight::Mono), rate_help());
        });

        time
    });
    let bar = meter(ui, budget.neural_ms / budget.allowed_ms, budget.other_ms / budget.allowed_ms);
    let place = figures.inner.rect.union(bar.rect);
    for part in [figures.inner, bar] {
        part.tooltip_clear_of(place, time_help(&budget));
    }

    let pace = match session {
        None => "The figures come with the first frames.".to_owned(),
        Some(_) if fps < 1.0 => "No new frame: the video is paused.".to_owned(),
        Some(_) => pace(&budget),
    };
    ui.label(theme::muted(pace));
}

fn pace(budget: &FrameBudget) -> String {
    let rate = budget.rate;

    match budget.pace() {
        Pace::Comfortable => format!("Your graphics card keeps up with {rate} fps."),
        Pace::Tight => format!("Close to the limit for {rate} fps."),
        Pace::Over => format!("Too slow for {rate} fps. Try the Performance preset."),
    }
}

fn time_help(budget: &FrameBudget) -> Help {
    Help {
        title: "Time per frame".to_owned(),
        obstacle: None,
        text: format!(
            "What the graphics card needs to enhance one frame, against the time before the next one: {:.1} ms at {} \
             frames per second. Over it, frames are skipped and motion is less smooth.",
            budget.allowed_ms, budget.rate
        ),
        facts: vec![
            ("DLSS 5", format!("{:.1} ms, the bright part of the bar.", budget.neural_ms)),
            ("Other steps", format!("{:.1} ms, the dim part.", budget.other_ms)),
            ("Free", format!("{:.1} ms.", budget.free_ms())),
            ("Too slow?", "Lower the Work scale of DLSS 5, take the Small network, or set a frame limit.".to_owned()),
        ],
    }
}

fn rate_help() -> Help {
    Help {
        title: "Frame rate".to_owned(),
        text: "Frames enhanced each second. It follows the video: a film has 24, most streams 60, and a paused video \
               none."
            .to_owned(),
        ..Help::default()
    }
}

fn size((width, height): (u32, u32)) -> String {
    format!("{width} × {height}")
}
