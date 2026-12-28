//! The view, driven through its accessibility tree as a user would, with a state made up for the test.

use egui::{Event, Key, Modifiers, OutputCommand, PointerButton, accesskit::Role};
use egui_kittest::{Harness, kittest::NodeT, kittest::Queryable};
use silmaril_settings::{Block, Network, Order, Settings, Upscaler, VideoQuality};

use super::{
    shortcuts_view::KeyBindings,
    state::{Installation, Intent, Notice, PanelState},
    theme, view,
};
use crate::{
    application::{package_offer::PackageOffer, signals::Signal},
    domain::{
        history::History,
        machine::{Machine, RtxVideoPackage},
        preset::PresetName,
        session::{Phase, SessionStatus},
        setting_catalog::SettingKey,
        step::Step,
        window::Window,
    },
};

pub const OFFER: PackageOffer = PackageOffer {
    version: "1",
    url: "https://example.com/package",
    license_urls: &["https://example.com/licence", "https://example.com/terms"],
    download_bytes: 443_000_000,
    disk_bytes: 608_000_000,
};

pub struct Screen {
    pub state: PanelState,
    pub intents: Vec<Intent>,
}

fn open(width: f32, state: PanelState) -> Harness<'static, Screen> {
    let screen = Screen { state, intents: Vec::new() };
    let mut harness = Harness::builder().with_size([width, 9000.0]).with_context_setup(theme::install).build_ui_state(
        |ui, screen: &mut Screen| {
            let intents = view::show(ui, &mut screen.state, KeyBindings::HyprlandLua);
            screen.intents.extend(intents);
        },
        screen,
    );
    harness.run();

    harness
}

pub fn window(title: &str) -> Window {
    Window { id: title.to_owned(), app: "brave-browser".to_owned(), title: title.to_owned(), focused: true }
}

/// A computer that can do everything, with a video open and every step unfolded.
fn ready() -> PanelState {
    let mut state = PanelState { open_steps: Step::in_order(Order::default()).collect(), ..PanelState::default() };
    state.machine = Machine { imported: vec![Network::Small], ..Machine::default() };
    state.show_windows(vec![window("YouTube")]);
    state
}

/// A computer where RTX Video can run, without its package.
fn offered() -> PanelState {
    PanelState { rtx_video_offer: Some(OFFER), ..ready() }
}

fn sharpened(sharpness: f32) -> PanelState {
    let mut settings = Settings::default();
    settings.detail.sharpness = sharpness;

    PanelState { history: History::starting_at(&Settings::default()), settings, ..ready() }
}

#[test]
fn a_changed_setting_can_be_reset_alone() {
    let mut state = sharpened(0.1);
    state.settings.detail.grain = 0.4;
    let mut harness = open(420.0, state);

    harness.get_all_by_label("Reset Sharpness").next().expect("the button of the setting").click();
    harness.run();

    let detail = &harness.state().state.settings.detail;
    assert_eq!(detail.sharpness, Settings::default().detail.sharpness);
    assert_eq!(detail.grain, 0.4);
}

#[test]
fn a_step_is_reset_as_a_whole_and_undo_brings_it_back() {
    let mut settings = Settings::default();
    settings.color.warmth = 0.3;
    settings.color.contrast = -0.2;
    settings.detail.grain = 0.4;
    let state = PanelState { history: History::starting_at(&settings), settings: settings.clone(), ..ready() };
    let mut harness = open(420.0, state);

    harness.get_by_label("Reset Color").click();
    harness.run();
    assert_eq!(harness.state().state.settings.color, Settings::default().color);
    assert_eq!(harness.state().state.settings.detail.grain, 0.4);

    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.run();
    assert_eq!(harness.state().state.settings, settings);
}

#[test]
fn the_search_shows_only_what_matches_and_says_when_nothing_does() {
    let mut harness = open(420.0, PanelState { search: "stripes".to_owned(), ..ready() });
    assert!(harness.query_by_role_and_label(Role::Slider, "Deband").is_some());
    assert!(harness.query_by_role_and_label(Role::Slider, "Edge smoothing").is_none());

    harness.state_mut().state.search = "cheese".to_owned();
    harness.run();
    assert!(harness.query_by_label("No setting matches \"cheese\".").is_some());

    harness.state_mut().state.search = "order".to_owned();
    harness.run();
    assert!(harness.query_by_label(SettingKey::Order.definition().hint).is_some());

    harness.state_mut().state.search = "cheese".to_owned();
    harness.run();

    harness.get_by_label("Show every step").click();
    harness.run();
    assert!(harness.query_by_role_and_label(Role::Slider, "Edge smoothing").is_some());
}

/// A reason as the overlay or a broken file gives it, with a path that has no space to break at.
pub const LONG_REASON: &str = "/home/someone/.config/silmaril/a_folder_whose_name_leaves_no_place_to_break_the_line_at/\
                               presets.toml is not valid: TOML parse error at line 1, column 10, invalid array, \
                               expected `]`, then nothing was read, so check the file or move it away and start again";

/// The panel for each place that shows a message written elsewhere.
pub fn with_long_messages() -> Vec<(&'static str, PanelState)> {
    let reason = || Some(LONG_REASON.to_owned());
    let running = |session| PanelState { session: Some(session), ..offered() };
    let status = || SessionStatus { phase: Phase::Running, ..SessionStatus::default() };

    let notice = PanelState { notice: Some(Notice::Problem(LONG_REASON.to_owned())), ..ready() };
    let limit = PanelState { desktop_limit: reason(), ..ready() };
    let neural = running(SessionStatus { neural_off: reason(), ..status() });
    let mut upscaler = running(SessionStatus { upscaler_off: reason(), ..status() });
    upscaler.settings.upscaler = Upscaler::RtxVideo;
    upscaler.machine.rtx_video = RtxVideoPackage::Installed;
    let mut download = offered();
    download.receive(Signal::RtxVideoFailed(LONG_REASON.to_owned()));
    let mut look = running(SessionStatus { look_off: reason(), ..status() });
    look.settings.lut.file = format!("{LONG_REASON}.cube");
    look.open_steps = [Step::Color].into();
    let mut unsupported = ready();
    unsupported.machine.neural_obstacle = reason();
    let mut title = ready();
    title.show_windows(vec![window(LONG_REASON)]);

    vec![
        ("notice", notice),
        ("limit", limit),
        ("neural", neural),
        ("upscaler", upscaler),
        ("download", download),
        ("look", look),
        ("unsupported", unsupported),
        ("title", title),
    ]
}

#[test]
fn a_long_message_never_pushes_a_control_out_of_reach() {
    for width in [420.0, 700.0, 1100.0] {
        for (name, state) in with_long_messages() {
            let harness = open(width, state);
            let settings = harness.get_by_label("Fine tuning").rect().left();
            // The settings are beside the rest, or under it.
            let side = if settings > 100.0 { settings } else { width };

            for label in ["Undo", "Save preset", "Keyboard shortcuts"] {
                let place = harness.get_by_label(label).rect();
                assert!(place.right() < side, "{name} at {width}: {label} at {place}");
            }
            for close in harness.query_all_by_label("Close") {
                assert!(close.rect().right() < side, "{name} at {width}: Close at {}", close.rect());
            }
            let texts = harness.query_all_by_role(Role::Label).filter(|text| text.rect().left() < side);
            for text in texts.filter(|text| text.rect().left() < settings || side == width) {
                assert!(text.rect().right() <= side, "{name} at {width}: {:?}", text.accesskit_node().value());
            }
            for text in harness.query_all_by_role(Role::Label) {
                assert!(text.rect().right() <= width, "{name} at {width}: {:?}", text.accesskit_node().value());
            }
            for button in harness.query_all_by_role(Role::Button) {
                assert!(button.rect().right() <= width, "{name} at {width}: {:?}", button.accesskit_node().label());
            }
        }
    }
}

/// The top stays in place above the rest, unless a message makes it take the whole window.
#[test]
fn a_very_long_message_leaves_the_rest_within_reach() {
    let notice = Some(Notice::Problem(LONG_REASON.repeat(5)));
    let mut panel = Harness::builder().with_size([420.0, 800.0]).with_context_setup(theme::install).build_ui_state(
        |ui, state: &mut PanelState| {
            view::show(ui, state, KeyBindings::HyprlandLua);
        },
        PanelState { notice, ..ready() },
    );
    panel.run();

    panel.get_by_label("Save preset").scroll_to_me();
    panel.run();

    assert!(panel.get_by_label("Save preset").rect().bottom() <= 800.0);
}

/// A disabled control that does not say why is a dead end.
#[test]
fn the_settings_of_dlss_5_say_why_they_are_disabled() {
    let mut no_model = ready();
    no_model.machine.imported.clear();
    let mut unsupported = ready();
    unsupported.receive(Signal::NeuralUnsupported("the GPU has no second queue".to_owned()));
    let mut switched_off = ready();
    switched_off.settings.neural.enabled = false;

    let cases = [(no_model, "Import"), (unsupported, "no second queue"), (switched_off, "Turn DLSS 5 on")];
    for (state, reason) in cases {
        let harness = open(420.0, state);
        let slider = harness.get_by_role_and_label(Role::Slider, "Intensity");
        let node = slider.accesskit_node();

        assert!(node.is_disabled());
        assert!(node.description().is_some_and(|text| text.contains(reason)), "{reason}: {:?}", node.description());
    }
}

#[test]
fn the_height_found_is_written_beside_the_automatic_choice() {
    let session = SessionStatus { phase: Phase::Running, video_height: Some(720), ..SessionStatus::default() };
    let harness = open(420.0, PanelState { session: Some(session), open_steps: [Step::Source].into(), ..ready() });

    let choice = harness.get_by_role_and_label(Role::ComboBox, "Video height");

    assert_eq!(choice.accesskit_node().value(), Some("Automatic, 720p found".to_owned()));
}

/// Whatever can be clicked, moved or typed in has a tooltip, whose words are also read aloud.
#[test]
fn every_control_has_a_tooltip() {
    let session = SessionStatus { phase: Phase::Running, total_ms: 6.0, ..SessionStatus::default() };
    let mut running = PanelState { session: Some(session), is_guided: true, ..sharpened(0.2) };
    let name = PresetName::parse("Evening").expect("a name");
    running.presets.save(name, Settings::default()).expect("a free name");
    running.settings.compare.enabled = true;
    let controls = [
        Role::Button,
        Role::Slider,
        Role::Switch,
        Role::RadioButton,
        Role::ComboBox,
        Role::SpinButton,
        Role::TextInput,
    ];

    let asking = PanelState { rtx_video_install: Installation::Asking, ..offered() };

    let outdated = PanelState { update: "0.2.0".parse().ok(), ..ready() };

    for state in [ready(), running, offered(), asking, outdated, PanelState::default()] {
        let harness = open(700.0, state);

        for role in controls {
            for control in harness.query_all_by_role(role) {
                let node = control.accesskit_node();
                assert!(node.description().is_some_and(|text| !text.is_empty()), "{role:?} {:?}", node.label());
            }
        }
    }
}

#[test]
fn every_setting_is_within_reach() {
    let mut harness = open(700.0, ready());
    let keys = SettingKey::ALL.iter().filter(|key| ![Step::View, Step::Order].contains(&key.definition().step));

    for setting in keys.map(|key| key.definition()) {
        // What is folded is found by the search.
        let search = if setting.fold.is_some() || setting.step == Step::Shortcuts { setting.label } else { "" };
        if harness.state().state.search != search {
            harness.state_mut().state.search = search.to_owned();
            harness.run();
        }

        assert!(harness.query_all_by_label(setting.label).next().is_some(), "{}", setting.label);
    }
}

#[test]
fn a_typed_key_goes_into_the_line_to_copy() {
    let mut harness = open(420.0, ready());
    harness.get_by_label("Keyboard shortcuts").click();
    harness.run();
    assert!(harness.query_by_label("hl.bind(\"SUPER + F8\", hl.dsp.exec_cmd(\"silmaril screenshot\"))").is_some());

    let field = harness.get_by_role_and_label(Role::TextInput, "Save a picture");
    assert!(field.accesskit_node().description().is_some());
    field.focus();
    harness.run();
    harness.get_by_role_and_label(Role::TextInput, "Save a picture").type_text(",\"X");
    harness.run();

    assert_eq!(harness.state().state.settings.shortcuts.screenshot, "SUPER + F8X", "only what can be a key is kept");
    assert!(harness.query_by_label_contains("SUPER + F8X").is_some());
}

#[test]
fn a_graphics_card_is_picked_among_those_of_the_computer() {
    let mut state = ready();
    state.search = SettingKey::GraphicsCard.definition().label.to_owned();
    state.settings.graphics_card = "Old card".to_owned();
    state.receive(Signal::GraphicsCards(vec!["Intel Arc".to_owned(), "NVIDIA GeForce RTX 5070 Ti".to_owned()]));
    let mut harness = open(420.0, state);
    let choice = harness.get_by_role_and_label(Role::ComboBox, "Graphics card");
    assert_eq!(choice.accesskit_node().value(), Some("Old card, not on this computer".to_owned()));

    choice.click();
    harness.run();
    harness.get_by_label("Intel Arc").click();
    harness.run();

    assert_eq!(harness.state().state.settings.graphics_card, "Intel Arc");
}

#[test]
fn the_keyboard_opens_the_tooltip_of_a_control() {
    let mut harness = open(420.0, ready());
    let hint = SettingKey::Sharpness.definition().when;
    assert!(harness.query_by_label(hint).is_none());

    harness.get_by_role_and_label(Role::Slider, "Sharpness").focus();
    harness.key_press(Key::ArrowRight);
    harness.run();

    assert!(harness.query_by_label(hint).is_some());
}

#[test]
fn replacing_or_deleting_a_preset_asks_first() {
    let mut state = ready();
    state.presets.save(PresetName::parse("Evening").expect("a name"), Settings::default()).expect("a free name");
    state.preset_draft = "Evening".to_owned();
    let mut harness = open(420.0, state);

    harness.get_by_label("Save preset").click();
    harness.run();
    assert!(harness.state().intents.is_empty());
    harness.get_by_label("Replace").click();
    harness.run();
    assert_eq!(harness.state().intents, [Intent::SavePreset("Evening".to_owned())]);

    harness.get_by_label("Delete Evening").click();
    harness.run();
    harness.get_by_label("Keep").click();
    harness.run();
    assert_eq!(harness.state().intents.len(), 1);
}

#[test]
fn changes_made_to_a_preset_are_named_and_can_be_dropped() {
    let mut harness = open(420.0, ready());
    assert_eq!(harness.state().state.preset.as_deref(), Some("Natural"));

    harness.state_mut().state.settings.detail.grain = 0.3;
    harness.run();
    assert!(harness.query_by_label_contains("with your changes: Film grain").is_some());

    harness.get_by_label("Go back").click();
    harness.run();
    assert_eq!(harness.state().intents, [Intent::ApplyPreset("Natural".to_owned())]);
}

#[test]
fn a_network_that_is_not_imported_cannot_be_picked() {
    let mut harness = open(420.0, ready());

    harness.get_by_role_and_label(Role::RadioButton, "Full").click();
    harness.run();

    assert_eq!(harness.state().state.settings.neural.network, Network::Small);
}

#[test]
fn rtx_video_is_downloaded_only_once_its_licence_is_agreed_to() {
    let mut harness = open(420.0, offered());
    let method = harness.get_by_role_and_label(Role::RadioButton, "RTX Video");
    let node = method.accesskit_node();
    assert!(node.is_disabled());
    assert!(node.description().is_some_and(|text| text.contains("needs a package from NVIDIA")));

    harness.get_by_label("Install").click();
    harness.run();
    assert!(harness.query_by_label_contains("under NVIDIA's own licence").is_some());
    harness.get_by_label("Do not install").click();
    harness.run();
    assert!(harness.query_by_label("I agree, download").is_none());
    assert!(harness.state().intents.is_empty());

    harness.get_by_label("Install").click();
    harness.run();
    harness.get_by_label("I agree, download").click();
    harness.run();
    assert_eq!(harness.state().intents, [Intent::InstallRtxVideo]);
}

#[test]
fn a_failed_download_can_be_tried_again() {
    let mut state = offered();
    state.receive(Signal::RtxVideoProgress(120_000_000));
    assert!(open(420.0, state).query_by_label("Downloading: 120 of 443 MB.").is_some());

    let mut state = offered();
    state.receive(Signal::RtxVideoFailed("the download was cut".to_owned()));
    let harness = open(420.0, state);
    assert!(harness.query_by_label("Not installed: the download was cut.").is_some());
    assert!(harness.query_by_label("Try again").is_some());
}

#[test]
fn once_installed_rtx_video_can_be_chosen_then_tuned() {
    let mut state = offered();
    state.settings.upscaler = Upscaler::Fsr;
    state.receive(Signal::RtxVideoInstalled);
    assert_eq!(state.machine.rtx_video, RtxVideoPackage::Installed);
    let mut harness = open(420.0, state);
    let quality = harness.get_by_role_and_label(Role::RadioButton, "Ultra");
    assert!(quality.accesskit_node().description().is_some_and(|text| text.contains("Choose RTX Video")));

    harness.get_by_role_and_label(Role::RadioButton, "RTX Video").click();
    harness.run();
    harness.get_by_role_and_label(Role::RadioButton, "Ultra").click();
    harness.run();

    let settings = &harness.state().state.settings;
    assert_eq!((settings.upscaler, settings.rtx_video_quality), (Upscaler::RtxVideo, VideoQuality::Ultra));
}

#[test]
fn an_upscaler_that_cannot_run_says_why() {
    let upscaler_off = Some("this GPU cannot run it".to_owned());
    let session = SessionStatus { phase: Phase::Running, upscaler_off, ..SessionStatus::default() };
    let settings = Settings { upscaler: Upscaler::RtxVideo, ..Settings::default() };
    let harness = open(420.0, PanelState { session: Some(session), settings, ..offered() });

    assert!(harness.query_by_label("FSR 1 stands in for RTX Video: this GPU cannot run it.").is_some());
    assert!(harness.query_by_label_contains("with FSR 1 in the place of RTX Video").is_some());
}

#[test]
fn a_video_that_hardly_grows_says_why_anime4k_rests() {
    let upscaler_off = Some("the video is already almost as large as its output".to_owned());
    let session = SessionStatus { phase: Phase::Running, upscaler_off, ..SessionStatus::default() };
    let settings = Settings { upscaler: Upscaler::Anime4k, ..Settings::default() };
    let harness = open(420.0, PanelState { session: Some(session), settings, ..ready() });

    assert!(harness.query_by_label_contains("FSR 1 stands in for Anime4K: the video is already").is_some());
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
    harness.get_by_label("Start").focus();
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
    for width in [360.0, 420.0, 708.0, 860.0, 1200.0] {
        let mut state = ready();
        state.settings.order.move_to(Block::Color, 0);
        state.update = "0.2.0".parse().ok();
        let harness = open(width, state);

        for label in [
            "Start",
            "Animation",
            "Save preset",
            "Bilinear",
            "Passes",
            "Open all",
            "Reset order",
            "Reset Color",
            "Move Color up",
            "Release page",
            "Dismiss this version",
        ] {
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
fn a_newer_version_is_announced_until_it_is_dismissed_or_turned_off() {
    let mut state = ready();
    state.receive(Signal::UpdateFound("0.2.0".parse().expect("a version")));
    let mut harness = open(360.0, state);
    let is_shown = |harness: &Harness<'_, Screen>| harness.query_by_label("Silmaril 0.2.0 is available").is_some();
    assert!(is_shown(&harness));

    harness.get_by_label("Release page").click();
    harness.step();
    let opened = harness.output().platform_output.commands.iter().find_map(|command| match command {
        OutputCommand::OpenUrl(open) => Some(open.url.clone()),
        _ => None,
    });
    assert_eq!(opened.as_deref(), Some("https://github.com/axelhamil/silmaril/releases/tag/v0.2.0"));

    harness.get_by_label("Dismiss this version").click();
    harness.run();
    assert_eq!(harness.state().intents, [Intent::DismissUpdate("0.2.0".parse().expect("a version"))]);

    harness.state_mut().state.settings.check_updates = false;
    harness.run();
    assert!(!is_shown(&harness));
}

#[test]
fn the_chosen_window_stays_chosen_until_it_closes() {
    let mut state = ready();
    state.session = Some(SessionStatus { phase: Phase::Running, ..SessionStatus::default() });

    state.show_windows(vec![window("Twitch"), window("YouTube")]);
    assert_eq!(state.window, Some(window("YouTube")));

    let next_video = Window { title: "The next video".to_owned(), ..window("YouTube") };
    state.receive(Signal::Windows(vec![window("Twitch"), next_video.clone()]));
    assert_eq!(state.window, Some(next_video));

    state.receive(Signal::Windows(vec![window("Twitch")]));
    assert_eq!(state.window, Some(window("Twitch")));
}

fn order(harness: &Harness<'static, Screen>) -> Vec<Block> {
    harness.state().state.settings.order.blocks().collect()
}

fn folded() -> PanelState {
    PanelState { open_steps: [].into(), ..ready() }
}

#[test]
fn a_step_is_dragged_to_another_place_and_undo_brings_it_back() {
    let mut harness = open(360.0, folded());
    let grip = harness.get_by_label("Move DLSS 5").rect().center();
    let target = harness.get_by_label("Move Sharpness").rect().center();

    harness.drag_at(grip);
    harness.run();
    harness.hover_at(target + egui::vec2(0.0, 40.0));
    harness.run();
    assert_eq!(order(&harness), Block::ALL, "nothing moves before it is let go");
    harness.drop_at(target + egui::vec2(0.0, 40.0));
    harness.run();
    assert_eq!(
        order(&harness),
        [
            Block::EdgeSmoothing,
            Block::Restore,
            Block::Deband,
            Block::Upscale,
            Block::Sharpness,
            Block::Neural,
            Block::Color,
        ]
    );
    assert!(harness.query_by_label("DLSS 5 will exaggerate sharpened edges.").is_some());

    harness.get_by_label("Undo").click();
    harness.run();
    assert_eq!(order(&harness), Block::ALL);
}

#[test]
fn a_point_is_added_dragged_and_removed_on_a_curve() {
    let mut harness = open(420.0, ready());
    harness.get_by_label("Curves").click();
    harness.run();
    let graph = harness.get_by_role_and_label(Role::Canvas, "Curve of light").rect();
    let at = |from: f32, to: f32| graph.lerp_inside(egui::vec2(from, 1.0 - to));
    let points = |harness: &Harness<'_, Screen>| harness.state().state.settings.curves.luma.points().to_vec();

    harness.drag_at(at(0.5, 0.4));
    harness.run();
    harness.hover_at(at(0.5, 0.8));
    harness.run();
    harness.drop_at(at(0.5, 0.8));
    harness.run();
    let [first, middle, last] = points(&harness)[..] else { panic!("{:?}", points(&harness)) };
    assert_eq!((first, last), ([0.0; 2], [1.0; 2]));
    assert!((middle[0] - 0.5).abs() < 0.02 && middle[1] > 0.75, "{middle:?}");

    // In one frame: each event sent apart takes a quarter of a second.
    let press = |pressed| Event::PointerButton {
        pos: at(0.5, 0.8),
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    harness.hover_at(at(0.5, 0.8));
    harness.run();
    harness.input_mut().events.extend([true, false, true, false].map(press));
    harness.run();
    assert!(harness.state().state.settings.curves.luma.is_neutral());
}

#[test]
fn escape_gives_a_drag_up() {
    let mut harness = open(420.0, folded());
    let grip = harness.get_by_label("Move DLSS 5").rect().center();
    let far = harness.get_by_label("Move Color").rect().center() + egui::vec2(0.0, 40.0);

    harness.drag_at(grip);
    harness.run();
    harness.hover_at(far);
    harness.run();
    harness.key_press(Key::Escape);
    harness.run();
    harness.drop_at(far);
    harness.run();

    assert_eq!(order(&harness), Block::ALL);
}

#[test]
fn the_arrows_move_a_step_which_keeps_the_focus() {
    let mut harness = open(420.0, folded());

    harness.get_by_role_and_label(Role::Button, "Move DLSS 5").focus();
    harness.run();
    for _ in 0..2 {
        harness.key_press(Key::ArrowDown);
        harness.run();
    }

    assert_eq!(harness.state().state.settings.order.position(Block::Neural), 4);
    assert!(harness.get_by_role_and_label(Role::Button, "Move DLSS 5").is_focused());

    harness.key_press(Key::ArrowUp);
    harness.run();
    assert_eq!(harness.state().state.settings.order.position(Block::Neural), 3);
}

#[test]
fn buttons_move_a_step_too_and_the_order_is_reset_in_one_click() {
    let mut harness = open(420.0, ready());
    assert!(harness.query_by_label("Reset order").is_none());
    assert!(harness.get_by_label("Move Edge smoothing up").accesskit_node().is_disabled());

    harness.get_by_label("Move Color up").click();
    harness.run();
    assert_eq!(harness.state().state.settings.order.position(Block::Color), 5);
    assert!(harness.query_by_label_contains("with your changes: Order").is_some());

    harness.get_by_label("Reset order").click();
    harness.run();
    assert_eq!(order(&harness), Block::ALL);
}
