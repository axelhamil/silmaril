//! What happens right now: the state in one sentence, the parts that come from NVIDIA, and the time of a frame against what it may take.

use egui::{Align, CornerRadius, CursorIcon, Frame, Label, Layout, Margin, Sense, Stroke, Ui};

use silmaril_settings::Upscaler;

use super::{
    chain_view::import_button,
    kit::{
        badge::{self, badge},
        button::{Button, Variant},
        meter::meter,
        tooltip::{Help, WithTooltip, explained},
    },
    rtx_video_view,
    state::{Installation, Intent, PanelState},
    theme::{self, Weight, color, height, radius},
};
use crate::domain::{
    choice::Choice,
    frame_budget::{FrameBudget, Pace},
    machine::{NeuralStanding, RtxVideoPackage},
    session::{Phase, SessionStatus},
    setting_catalog::SettingKey,
    view_mode::ViewMode,
};

/// Under that width, some messages take two lines: the height is kept for all, so that nothing moves.
const ONE_LINE: f32 = 460.0;
const NEURAL_HELP: &str = "The neural network from NVIDIA that rebuilds detail and light. It is the strongest step, \
                           and the others work without it.";

const NEURAL_ADVICE: &str = "Starts the effect again. If it stops again, lower the Work scale.";
const RTX_VIDEO_ADVICE: &str =
    "Starts the effect again. If memory is missing, first close what fills the graphics card.";

const RTX_VIDEO_HELP: &str = "The upscaler from NVIDIA, that also cleans the marks of compression. Without it, FSR 1 \
                              takes its place.";

pub fn show(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let frame = Frame::new()
        .fill(color::CARD)
        .stroke(Stroke::new(1.0, color::BORDER))
        .corner_radius(CornerRadius::same(radius::XL))
        .inner_margin(Margin::same(11));

    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        headline(ui, state, intents);
        ui.spacing_mut().item_spacing.y = 2.0;
        component_row(ui, neural(state), state, intents);
        component_row(ui, rtx_video(state), state, intents);
        ui.spacing_mut().item_spacing.y = theme::GAP;
        rtx_video_view::show(ui, state, intents);
        if state.is_active() {
            budget(ui, state);
        }
    });
}

/// An effect that was just asked for is starting, before it says so itself.
fn phase(state: &PanelState) -> Option<Phase> {
    let launching = state.is_launching.then_some(Phase::Starting);

    state.session.as_ref().map(|session| session.phase).or(launching)
}

fn headline(ui: &mut Ui, state: &PanelState, intents: &mut Vec<Intent>) {
    let (name, variant, help) = match phase(state) {
        Some(Phase::Running) => ("On", badge::Variant::Default, "The effect is over the video."),
        Some(Phase::Hidden) => ("Waiting", badge::Variant::Secondary, "The effect waits for the video to come back."),
        Some(Phase::Starting) => ("Starting", badge::Variant::Secondary, "The effect is about to appear."),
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
    match phase(state) {
        None => invitation(state).to_owned(),
        Some(Phase::Starting) => "Preparing the effect. It takes a few seconds.".to_owned(),
        Some(Phase::Hidden) => "The video is covered or not on the screen. The effect comes back with it.".to_owned(),
        Some(Phase::Running) => what_is_seen(state),
    }
}

fn invitation(state: &PanelState) -> &str {
    if state.window.is_none() {
        return "No video window found. Open a video in your browser, then come back here.";
    }

    let ready = "Press Start to enhance this window. You can change everything while it runs.";
    state.desktop_limit.as_deref().unwrap_or(ready)
}

fn what_is_seen(state: &PanelState) -> String {
    match ViewMode::of(&state.settings) {
        ViewMode::Original => "You are looking at the original video.".to_owned(),
        ViewMode::Split => "Original on the left, result on the right.".to_owned(),
        ViewMode::Enhanced if state.upscaler_problem().is_some() => {
            let chosen = state.settings.upscaler.selected().label;
            format!("The video is enhanced, with FSR 1 in the place of {chosen}. The Upscale step says why.")
        }
        ViewMode::Enhanced => {
            let (source, output) =
                state.session.as_ref().map(|session| (session.source, session.output)).unwrap_or_default();
            format!("The video is enhanced, from {} to {}.", size(source), size(output))
        }
    }
}

#[derive(Debug, PartialEq)]
enum Action {
    None,
    Import,
    TurnOn,
    Use(silmaril_settings::Network),
    /// Starts the effect again, which nothing does by itself. With what to do when that is not enough.
    TryAgain(&'static str),
    AskForRtxVideo(&'static str),
}

/// A part that does not come with Silmaril, and where it stands.
struct Component {
    help: Help,
    text: String,
    action: Action,
}

fn neural(state: &PanelState) -> Component {
    let (text, action) = match state.standing() {
        NeuralStanding::Unsupported(_) => ("Not on this computer. The other steps work.".to_owned(), Action::None),
        NeuralStanding::NoModel => ("Needs a file from NVIDIA. Optional.".to_owned(), Action::Import),
        NeuralStanding::SwitchedOff => ("Off. The other steps go on.".to_owned(), Action::TurnOn),
        NeuralStanding::MissingNetwork(other) => {
            let wanted = state.settings.neural.network.selected().label;
            (format!("The {wanted} network is not in your model."), Action::Use(other))
        }
        NeuralStanding::Stopped(reason) => (format!("Stopped: {reason}."), Action::TryAgain(NEURAL_ADVICE)),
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

    Component { help, text, action }
}

/// `Ready` says that it is installed, never that it is at work: another method may be chosen.
fn rtx_video(state: &PanelState) -> Component {
    let problem = state.upscaler_problem().filter(|_| state.settings.upscaler == Upscaler::RtxVideo);
    let (text, action) = match (state.machine.rtx_video, &state.rtx_video_install) {
        (RtxVideoPackage::Unsupported, _) => ("Not on this computer. The other methods work.".to_owned(), Action::None),
        (RtxVideoPackage::Installed, _) => match problem {
            Some(reason) => (format!("FSR 1 stands in: {reason}."), Action::TryAgain(RTX_VIDEO_ADVICE)),
            None => ("Ready.".to_owned(), Action::None),
        },
        (RtxVideoPackage::Missing, Installation::Idle) => {
            ("Needs a package from NVIDIA. Optional.".to_owned(), Action::AskForRtxVideo("Install"))
        }
        (RtxVideoPackage::Missing, Installation::Asking) => ("Its licence comes first.".to_owned(), Action::None),
        (RtxVideoPackage::Missing, Installation::Downloading(received)) => {
            (rtx_video_view::progress(state.rtx_video_offer.as_ref(), *received), Action::None)
        }
        (RtxVideoPackage::Missing, Installation::Failed(reason)) => {
            (format!("Not installed: {reason}."), Action::AskForRtxVideo("Try again"))
        }
    };
    let help =
        Help { title: "RTX Video".to_owned(), text: RTX_VIDEO_HELP.to_owned(), obstacle: None, facts: Vec::new() };

    Component { help, text, action }
}

fn component_row(ui: &mut Ui, component: Component, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let Component { help, text, action } = component;
    let name = theme::text(help.title.clone(), theme::XS, Weight::Semibold);

    ui.horizontal(|ui| {
        ui.set_min_height(height::SM);
        explained(ui, name, help);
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
        Action::AskForRtxVideo(label) => {
            if button(ui, label, "Shows the licence of NVIDIA first. Nothing is downloaded before you agree to it.") {
                state.rtx_video_install = Installation::Asking;
            }
        }
        Action::TryAgain(advice) => {
            if button(ui, "Try again", advice) {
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

#[cfg(test)]
mod tests {
    use silmaril_settings::Settings;

    use super::*;

    fn line(package: RtxVideoPackage, install: Installation) -> (String, Action) {
        let mut state = PanelState { rtx_video_install: install, ..PanelState::default() };
        state.machine.rtx_video = package;
        let Component { text, action, .. } = rtx_video(&state);

        (text, action)
    }

    #[test]
    fn rtx_video_says_what_it_needs_and_offers_it() {
        use Installation::{Asking, Downloading, Failed, Idle};
        use RtxVideoPackage::{Installed, Missing, Unsupported};

        assert_eq!(line(Installed, Idle), ("Ready.".to_owned(), Action::None));
        assert_eq!(line(Missing, Idle).1, Action::AskForRtxVideo("Install"));
        assert_eq!(line(Missing, Asking).1, Action::None);
        assert_eq!(line(Missing, Downloading(1)).1, Action::None);
        assert_eq!(
            line(Missing, Failed("the download was cut".to_owned())),
            ("Not installed: the download was cut.".to_owned(), Action::AskForRtxVideo("Try again"))
        );
        assert_eq!(line(Unsupported, Idle).1, Action::None);
    }

    #[test]
    fn rtx_video_is_not_ready_while_fsr_1_stands_in_for_it() {
        let upscaler_off = Some("this GPU cannot run it".to_owned());
        let session = SessionStatus { upscaler_off, ..SessionStatus::default() };
        let mut state = PanelState { session: Some(session), ..PanelState::default() };
        state.machine.rtx_video = RtxVideoPackage::Installed;
        let Component { text, action, .. } = rtx_video(&state);
        assert_eq!(text, "FSR 1 stands in: this GPU cannot run it.");
        assert_eq!(action, Action::TryAgain(RTX_VIDEO_ADVICE));

        state.settings = Settings { upscaler: Upscaler::Anime4k, ..Settings::default() };
        let Component { text, action, .. } = rtx_video(&state);
        assert_eq!((text.as_str(), action), ("Ready.", Action::None), "the problem is that of Anime4K");
    }
}
