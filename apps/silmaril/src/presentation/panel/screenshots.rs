//! Pictures of the panel in its main states, drawn off screen into the folder `PANEL_SHOTS`:
//! `PANEL_SHOTS=/tmp/panel cargo test -p silmaril --features screenshots -- screenshots`.

use std::{
    env,
    io::{self, Write},
    path::PathBuf,
};

use egui::{Key, Vec2, accesskit::Role, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use silmaril_settings::{History, Network, Order, OutputSize, PresetName, Section, Settings, Step, Upscaler};

use super::{
    shortcuts_view::KeyBindings,
    state::{Installation, PanelState, PresetEdit},
    tests::{OFFER, window, with_long_messages},
    theme, view,
};
use crate::domain::{
    machine::{Machine, rtx_video::RtxVideoPackage},
    session::{
        Phase, SessionStatus,
        step_times::{StepTime, StepTimes},
    },
};

const SIZES: [Vec2; 3] = [vec2(360.0, 800.0), vec2(708.0, 900.0), vec2(1100.0, 860.0)];
const UPDATE_SIZES: [Vec2; 3] = [vec2(420.0, 800.0), vec2(700.0, 900.0), vec2(1100.0, 860.0)];

type Panel = Harness<'static, PanelState>;

struct Shot {
    name: &'static str,
    state: PanelState,
    /// What is done before the picture is taken.
    act: fn(&mut Panel),
}

fn ready() -> PanelState {
    let mut state = PanelState {
        machine: Machine { imported: vec![Network::Small, Network::Full], ..Machine::default() },
        rtx_video_offer: Some(OFFER),
        ..PanelState::default()
    };
    state.show_windows(vec![window("Big Buck Bunny 4K - YouTube"), window("Twitch")]);
    state
}

fn running() -> PanelState {
    let session = SessionStatus {
        phase: Phase::Running,
        window: "YouTube".to_owned(),
        fps: 60.0,
        neural_ms: 5.1,
        total_ms: 6.3,
        source: (1920, 1080),
        output: (3840, 2160),
        times: Some(StepTimes {
            source_ms: 0.1,
            steps: vec![
                (Step::Neural, StepTime::Own(5.1)),
                (Step::Upscale, StepTime::Own(0.8)),
                (Step::Sharpness, StepTime::WithOutput),
                (Step::Color, StepTime::WithOutput),
            ],
            output_ms: 0.3,
        }),
        video_height: Some(1080),
        ..SessionStatus::default()
    };

    PanelState { session: Some(session), ..ready() }
}

fn tuned() -> PanelState {
    let mut settings = Settings::default();
    settings.neural.intensity = 0.55;
    settings.neural.skin_texture = -0.4;
    settings.detail.grain = 0.12;

    let history = History::starting_at(&Settings::default());
    PanelState { history, settings, preset: Some("Natural".to_owned()), ..running() }
}

fn graded() -> PanelState {
    let mut state = tuned();
    state.open_sections = [Section::Color].into();
    let settings = &mut state.settings;
    settings.color.warmth = 0.1;
    settings.curves.luma = "0 0, 0.25 0.18, 0.75 0.84, 1 1".parse().expect("a curve");
    settings.wheels.shadows_hue = 210.0;
    settings.wheels.shadows_saturation = 0.3;
    settings.lut.file = "/home/someone/looks/Evening film.cube".to_owned();
    state
}

fn shots() -> Vec<Shot> {
    let nothing: fn(&mut Panel) = |_| ();
    let mut no_window = ready();
    no_window.show_windows(Vec::new());
    let mut unsupported = ready();
    unsupported.machine.neural_obstacle = Some("the graphics card is not an NVIDIA RTX".to_owned());
    unsupported.open_sections = [Section::Neural].into();
    let mut slow = running();
    slow.session = slow.session.map(|session| SessionStatus { fps: 41.0, neural_ms: 19.8, total_ms: 22.4, ..session });
    slow.settings.neural.network = Network::Full;
    slow.preset = Some("Natural".to_owned());
    let mut stopped = running();
    stopped.session = stopped.session.map(|session| SessionStatus {
        neural_ms: 0.0,
        total_ms: 1.2,
        neural_off: Some("the graphics card has no memory left".to_owned()),
        ..session
    });
    let mut split = running();
    split.settings.compare.enabled = true;
    let mut presets = tuned();
    for name in ["Evening", "Old concerts"] {
        presets.presets.save(PresetName::parse(name).expect("a name"), presets.settings.clone()).expect("a free name");
    }
    presets.settings.detail.sharpness = 0.3;
    presets.preset = Some("Evening".to_owned());
    let changed = PanelState {
        presets: presets.presets.clone(),
        settings: presets.settings.clone(),
        preset: presets.preset.clone(),
        ..tuned()
    };
    presets.preset_edit = Some(PresetEdit::Deleting { name: "Old concerts".to_owned() });
    let mut first = ready();
    first.machine.imported.clear();
    first.is_guided = true;

    let mut reordered = tuned();
    let order = [Step::Sharpness, Step::Color, Step::Upscale, Step::Neural, Step::EdgeSmoothing, Step::Deband];
    reordered.settings.order = Order::repaired(order);
    reordered.settings.color.warmth = 0.2;
    reordered.settings.output_size = OutputSize::Lines1440;
    if let Some(times) = reordered.session.as_mut().and_then(|session| session.times.as_mut()) {
        times.steps = [Step::Sharpness, Step::Color, Step::Upscale, Step::Neural]
            .into_iter()
            .zip([0.1, 0.1, 0.5, 5.1].map(StepTime::Own))
            .collect();
    }

    let upscale =
        |install| PanelState { open_sections: [Section::Upscale].into(), rtx_video_install: install, ..tuned() };
    let mut rtx_video = upscale(Installation::Idle);
    rtx_video.machine.rtx_video = RtxVideoPackage::Installed;
    rtx_video.settings.upscaler = Upscaler::RtxVideo;

    vec![
        Shot { name: "01-first-run", state: first, act: nothing },
        Shot { name: "02-ready", state: ready(), act: nothing },
        Shot { name: "03-running", state: running(), act: nothing },
        Shot { name: "04-compare", state: split, act: nothing },
        Shot { name: "05-too-slow", state: slow, act: nothing },
        Shot { name: "06-preset-changed", state: changed, act: nothing },
        Shot { name: "07-chain", state: tuned(), act: |panel| scroll_to(panel, "Output") },
        Shot {
            name: "08-dlss5",
            state: PanelState { open_sections: [Section::Neural].into(), ..tuned() },
            act: |panel| scroll_to(panel, "Reset DLSS 5"),
        },
        Shot {
            name: "24-source",
            state: PanelState { open_sections: [Section::Source].into(), ..tuned() },
            act: |panel| {
                panel.get_by_role_and_label(Role::ComboBox, "Video height").scroll_to_me();
                panel.run_steps(20);
                panel.get_by_role_and_label(Role::ComboBox, "Video height").hover();
                panel.run_steps(10);
            },
        },
        Shot {
            name: "09-tooltip",
            state: PanelState { open_sections: [Section::Neural].into(), ..tuned() },
            act: |panel| {
                scroll_to(panel, "How strong the work of DLSS 5 is. Above 100%, what it changed is multiplied.");
                panel.get_by_role_and_label(Role::Slider, "Intensity").hover();
                panel.run_steps(10);
            },
        },
        Shot {
            name: "10-tooltip-time",
            state: running(),
            act: |panel| {
                panel.get_by_label_contains("ms per frame").hover();
                panel.run_steps(10);
            },
        },
        Shot {
            name: "11-tooltip-keyboard",
            state: PanelState { open_sections: [Section::Upscale].into(), ..tuned() },
            act: |panel| {
                scroll_to(panel, "Bilinear");
                panel.key_press(Key::ArrowDown);
                panel.get_by_role_and_label(Role::RadioButton, "Bilinear").focus();
                panel.run_steps(10);
            },
        },
        Shot {
            name: "12-search",
            state: PanelState { search: "skin".to_owned(), ..tuned() },
            act: |panel| scroll_to(panel, "Clear"),
        },
        Shot {
            name: "13-search-empty",
            state: PanelState { search: "cheese".to_owned(), ..ready() },
            act: |panel| scroll_to(panel, "Show every step"),
        },
        Shot {
            name: "25-color",
            state: graded(),
            act: |panel| {
                for fold in ["Look from a file", "Color wheels", "Curves"] {
                    scroll_to(panel, fold);
                    panel.get_by_role_and_label(Role::Button, fold).click();
                    panel.run_steps(20);
                }
                scroll_to(panel, "Curve of the 3 colors");
            },
        },
        Shot { name: "26-color-folds", state: graded(), act: |panel| scroll_to(panel, "Reset Color") },
        Shot { name: "14-no-window", state: no_window, act: nothing },
        Shot { name: "15-unsupported", state: unsupported, act: |panel| scroll_to(panel, "Network") },
        Shot { name: "16-dlss5-stopped", state: stopped, act: nothing },
        Shot { name: "17-delete-preset", state: presets, act: |panel| scroll_to(panel, "Save preset") },
        Shot {
            name: "18-rtx-video-missing",
            state: upscale(Installation::Idle),
            act: |panel| scroll_to(panel, "RTX Video quality"),
        },
        Shot {
            name: "19-rtx-video-licence",
            state: upscale(Installation::Asking),
            act: |panel| scroll_to(panel, "Method"),
        },
        Shot {
            name: "20-rtx-video-download",
            state: upscale(Installation::Downloading(120_000_000)),
            act: |panel| scroll_to(panel, "Method"),
        },
        Shot { name: "21-rtx-video", state: rtx_video, act: |panel| scroll_to(panel, "Reset Upscale") },
        Shot { name: "22-order", state: reordered, act: |panel| scroll_to(panel, "Move Sharpness") },
        Shot {
            name: "23-order-dragging",
            state: tuned(),
            act: |panel| {
                scroll_to(panel, "Output");
                panel.drag_at(panel.get_by_label("Move DLSS 5").rect().center());
                panel.run_steps(2);
                panel.hover_at(panel.get_by_label("Move Sharpness").rect().center() - vec2(0.0, 12.0));
                panel.run_steps(20);
            },
        },
    ]
}

fn scroll_to(panel: &mut Panel, label: &str) {
    panel.get_all_by_label(label).last().expect("something to scroll to").scroll_to_me();
    panel.run_steps(20);
}

/// The line of a newer version, and the setting that turns it off.
fn update_shots() -> [Shot; 3] {
    let outdated = |state| PanelState { update: "0.2.0".parse().ok(), ..state };

    [
        Shot { name: "27-update", state: outdated(ready()), act: |_| () },
        Shot {
            name: "28-update-tooltip",
            state: outdated(running()),
            act: |panel| {
                panel.get_by_label("Release page").hover();
                panel.run_steps(10);
            },
        },
        Shot {
            name: "29-update-setting",
            state: PanelState { search: "new versions".to_owned(), ..outdated(ready()) },
            act: |panel| {
                scroll_to(panel, "Check for new versions");
                panel.get_by_role_and_label(Role::Switch, "Check for new versions").hover();
                panel.run_steps(10);
            },
        },
    ]
}

/// The messages that come from elsewhere, as long as they get.
fn long_messages() -> impl Iterator<Item = Shot> {
    with_long_messages().into_iter().map(|(name, state)| Shot {
        name,
        state: PanelState { open_sections: [Section::Upscale, Section::Color].into(), ..state },
        act: |_| (),
    })
}

fn take(shot: Shot, size: Vec2, scale: f32, folder: &std::path::Path) {
    let mut panel = Harness::builder()
        .with_size(size)
        .with_pixels_per_point(scale)
        .with_context_setup(theme::install)
        .wgpu()
        .build_ui_state(
            |ui, state: &mut PanelState| {
                view::show(ui, state, KeyBindings::HyprlandLua);
            },
            shot.state,
        );
    panel.run_steps(5);
    (shot.act)(&mut panel);

    let suffix = if scale == 1.0 { String::new() } else { format!("@{scale}") };
    let file = folder.join(format!("{}-{}{suffix}.png", shot.name, size.x));
    panel.render().expect("a picture").save(file).expect("a written picture");
}

#[test]
fn screenshots() {
    let Some(folder) = env::var_os("PANEL_SHOTS").map(PathBuf::from) else {
        let _ = writeln!(io::stderr(), "test screenshots ... skipped, PANEL_SHOTS is not given");
        return;
    };
    std::fs::create_dir_all(&folder).expect("a folder");

    for size in SIZES {
        shots().into_iter().for_each(|shot| take(shot, size, 1.0, &folder));
    }
    for size in UPDATE_SIZES {
        update_shots().into_iter().for_each(|shot| take(shot, size, 1.0, &folder));
    }
    for shot in shots().into_iter().filter(|shot| ["03-running", "09-tooltip"].contains(&shot.name)) {
        take(shot, SIZES[0], 1.5, &folder);
    }

    let folder = folder.join("long-messages");
    std::fs::create_dir_all(&folder).expect("a folder");
    for width in [420.0, 700.0, 1100.0] {
        long_messages().for_each(|shot| take(shot, vec2(width, 1000.0), 1.0, &folder));
    }
}
