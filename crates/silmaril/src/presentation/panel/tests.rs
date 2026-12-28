//! The view, driven through its accessibility tree as a user would, with a state made up for the test.

use egui::{Key, accesskit::Role};
use egui_kittest::{Harness, kittest::Queryable};
use silmaril_settings::{Network, Settings};

use super::{
    shortcuts_view::KeyBindings,
    state::{Intent, PanelState},
    theme, view,
};
use crate::{
    application::{ports::Window, signals::Signal},
    domain::session::{Phase, SessionStatus},
};

struct Screen {
    state: PanelState,
    intents: Vec<Intent>,
}

fn open(width: f32, state: PanelState) -> Harness<'static, Screen> {
    let screen = Screen { state, intents: Vec::new() };
    let mut harness = Harness::builder().with_size([width, 2400.0]).with_context_setup(theme::install).build_ui_state(
        |ui, screen: &mut Screen| {
            let intents = view::show(ui, &mut screen.state, KeyBindings::HyprlandLua);
            screen.intents.extend(intents);
        },
        screen,
    );
    harness.run();

    harness
}

fn window(title: &str) -> Window {
    Window { app: "brave-browser".to_owned(), title: title.to_owned(), focused: true }
}

fn ready() -> PanelState {
    let mut state = PanelState { is_neural_supported: true, imported: vec![Network::Small], ..PanelState::default() };
    state.show_windows(vec![window("YouTube")]);
    state
}

#[test]
fn a_changed_setting_can_be_reset_alone() {
    let mut settings = Settings::default();
    settings.detail.sharpness = 0.1;
    settings.detail.grain = 0.4;
    let mut harness = open(420.0, PanelState { settings, ..ready() });

    harness.get_by_label("Reset Sharpness").click();
    harness.run();

    let detail = &harness.state().state.settings.detail;
    assert_eq!(detail.sharpness, Settings::default().detail.sharpness);
    assert_eq!(detail.grain, 0.4);
    assert!(harness.query_by_label("Reset Sharpness").is_none());
}

#[test]
fn a_network_that_is_not_imported_cannot_be_picked() {
    let mut harness = open(420.0, ready());

    harness.get_by_label("Full").click();
    harness.run();

    assert_eq!(harness.state().state.settings.neural.network, Network::Small);
}

#[test]
fn a_preset_asks_to_be_applied_by_its_name() {
    let mut harness = open(420.0, ready());

    harness.get_by_label("Old video").click();
    harness.run();

    assert_eq!(harness.state().intents, [Intent::ApplyPreset("old video".to_owned())]);
}

#[test]
fn start_becomes_stop_as_soon_as_it_is_asked() {
    let mut harness = open(420.0, ready());
    harness.get_by_label("Start").click();
    harness.run();
    assert_eq!(harness.state().intents, [Intent::Start]);

    harness.state_mut().state.is_launching = true;
    harness.run();

    assert!(harness.query_by_label("Start").is_none());
    assert!(harness.query_by_label("Stop").is_some());
}

#[test]
fn the_keyboard_alone_starts_the_overlay_and_moves_a_slider() {
    let mut harness = open(420.0, ready());
    harness.key_press(Key::Tab);
    harness.run();
    harness.key_press(Key::Space);
    harness.run();
    assert_eq!(harness.state().intents, [Intent::Start]);

    let before = harness.state().state.settings.detail.sharpness;
    harness.get_by_role_and_label(Role::Slider, "Sharpness").focus();
    harness.run();
    harness.key_press(Key::ArrowRight);
    harness.run();

    assert!(harness.state().state.settings.detail.sharpness > before);
}

/// Nothing may be cut off: every named control stays inside the window.
#[test]
fn everything_fits_from_the_narrowest_width_to_two_columns() {
    for width in [360.0, 420.0, 860.0, 1200.0] {
        let harness = open(width, ready());

        for label in ["Start", "Animation", "Save preset", "Sharpness", "Bilinear", "Passes", "Network"] {
            for node in harness.query_all_by_label(label) {
                let rect = node.rect();
                assert!(rect.left() >= 0.0 && rect.right() <= width, "{label} at {width}: {rect:?}");
            }
        }
    }
}

#[test]
fn an_overlay_that_fails_to_start_says_why_and_can_be_started_again() {
    let mut state = PanelState { is_launching: true, ..ready() };

    state.receive(Signal::Session(None));
    assert!(state.is_active(), "the overlay needs a moment to appear");
    state.receive(Signal::OverlayEnded(Some("no window matches".to_owned())));

    assert!(!state.is_active());
    assert!(open(420.0, state).query_by_label("no window matches").is_some());
}

#[test]
fn the_chosen_window_stays_chosen_until_it_closes() {
    let mut state = ready();
    state.session = Some(SessionStatus { phase: Phase::Running, ..SessionStatus::default() });

    state.show_windows(vec![window("Twitch"), window("YouTube")]);
    assert_eq!(state.window, Some(window("YouTube")));

    state.show_windows(vec![window("Twitch")]);
    assert_eq!(state.window, Some(window("Twitch")));
}
