//! One scenario per rule.

use std::{
    path::Path,
    sync::Arc,
    time::{Duration, SystemTime},
};

use silmaril_platform::{Target, WindowInfo};
use silmaril_settings::{Network, Settings, SettingsRepository};

use super::{
    diagnose::{Diagnose, Finding},
    dismiss_update::DismissUpdate,
    doubles::{Overlay, World},
    look_for_update::LookForUpdate,
    take_screenshot::TakeScreenshot,
    toggle_session::ToggleSession,
};
use crate::application::{error::AppError, ports::session_control::SessionControl};

#[test]
fn starting_replaces_the_running_overlay_and_takes_the_saved_settings() {
    let windows = vec![WindowInfo { title: "YouTube".to_owned(), ..WindowInfo::default() }];
    let world = Arc::new(World { windows, ..World::default() }.with_overlay_on("Twitch"));
    let mut settings = Settings::default();
    settings.detail.sharpness = 0.25;
    world.settings().save(&settings).expect("saved");

    world.start().execute(Some("YouTube")).expect("the first overlay makes way");
    let target = Target::Matching("YouTube".to_owned());
    assert_eq!(world.overlay(), Some(Overlay { target, settings: settings.clone() }));

    world.start().execute(None).expect("starts");
    assert_eq!(world.overlay(), Some(Overlay { target: Target::Focused, settings }));
}

#[test]
fn a_window_that_is_not_there_leaves_the_running_overlay_alone() {
    let world = Arc::new(World::default().with_overlay_on("Twitch"));
    let before = world.overlay();

    assert!(world.start().execute(Some("nosuch")).is_err());

    assert_eq!(world.overlay(), before);
}

#[test]
fn toggling_stops_a_running_overlay_then_starts_one() {
    let world = Arc::new(World::default().with_overlay_on("Twitch"));
    let toggle = ToggleSession::new(world.start(), world.clone());

    assert!(toggle.execute(None).expect("stops"), "it says that it stopped one");
    assert!(world.overlay().is_none());

    assert!(!toggle.execute(None).expect("starts"));
    assert!(world.overlay().is_some());
}

#[test]
fn a_picture_of_the_overlay_goes_where_it_is_asked_or_into_the_album() {
    let world = Arc::new(World::default().with_overlay_on("Twitch"));
    let take = TakeScreenshot::new(world.clone(), world.clone());

    let asked = take.execute(Some(Path::new("here.png"))).expect("taken");
    let album = take.execute(None).expect("taken");

    assert!(asked.is_absolute(), "the overlay runs in another folder");
    assert_eq!(album, Path::new("/album/next.png"));
    assert_eq!(world.pictures(), [asked, album]);

    world.stop().expect("stops");
    assert!(matches!(take.execute(None), Err(AppError::NothingRuns)));
}

#[test]
fn the_diagnosis_blocks_on_the_gpu_but_not_on_the_model() {
    let findings = |world: World| -> Vec<(&'static str, Finding)> {
        let world = Arc::new(world);
        let diagnose = Diagnose {
            windows: world.clone(),
            gpu: world.clone(),
            models: world.clone(),
            rtx_video: world.clone(),
            settings: world.settings(),
            presets: world.presets(),
            session: world,
        };
        diagnose.execute().into_iter().map(|check| (check.subject, check.finding)).collect()
    };

    let without_model = findings(World::default());
    let in_a_window = findings(World { desktop_limit: Some("Only in a window."), ..World::default() });
    let without_gpu = findings(World { gpu_error: Some("no driver"), ..World::default() });

    assert!(without_model.contains(&("Model", Finding::Optional)));
    assert!(without_model.contains(&("DLSS 5", Finding::Optional)));
    assert!(!without_model.iter().any(|(_, finding)| *finding == Finding::Blocks));
    assert!(without_model.contains(&("Desktop", Finding::Works)));
    assert!(in_a_window.contains(&("Desktop", Finding::Optional)));
    assert!(without_gpu.contains(&("GPU", Finding::Blocks)));

    let installed = |damage| World { models: vec![Network::Small], has_rtx_video: true, damage, ..World::default() };
    let (sound, damaged) = (findings(installed(None)), findings(installed(Some("cut"))));
    for subject in ["Model", "RTX Video"] {
        assert!(sound.contains(&(subject, Finding::Works)));
        assert!(damaged.contains(&(subject, Finding::Optional)), "the overlay runs without it");
    }
}

const HOUR: Duration = Duration::from_secs(60 * 60);

/// What the panel of version 0.2.0 announces when it opens at `now`.
fn announced(world: &Arc<World>, now: SystemTime) -> Option<String> {
    let running = "0.2.0".parse().expect("a version");
    let look = LookForUpdate::new(world.settings(), world.clone(), world.clone(), running);

    look.execute(now).expect("a failure stays silent").map(|version| version.to_string())
}

#[test]
fn only_a_newer_release_is_announced_until_it_is_dismissed() {
    for (release, expected) in [("0.10.0", Some("0.10.0")), ("0.2.0", None), ("0.1.9", None)] {
        let world = Arc::new(World::default());
        world.publish(Some(release));

        assert_eq!(announced(&world, SystemTime::now()).as_deref(), expected, "{release}");
    }

    let world = Arc::new(World::default());
    let now = SystemTime::now();
    world.publish(Some("0.3.0"));
    DismissUpdate::new(world.clone()).execute("0.3.0".parse().expect("a version")).expect("remembered");
    assert_eq!(announced(&world, now), None);
    assert_eq!(announced(&world, now + HOUR), None);

    world.publish(Some("0.3.1"));
    assert_eq!(announced(&world, now + 25 * HOUR).as_deref(), Some("0.3.1"));
}

#[test]
fn github_is_asked_once_a_day_even_after_a_clock_put_back() {
    let world = Arc::new(World::default());
    let now = SystemTime::now();
    world.publish(Some("0.3.0"));

    for later in [Duration::ZERO, HOUR, 23 * HOUR] {
        assert_eq!(announced(&world, now + later).as_deref(), Some("0.3.0"), "the answer is kept meanwhile");
    }
    assert_eq!(world.release_requests(), 1);

    announced(&world, now + 24 * HOUR);
    assert_eq!(world.release_requests(), 2);

    announced(&world, now - 1000 * HOUR);
    announced(&world, now - 999 * HOUR);
    assert_eq!(world.release_requests(), 3);
}

#[test]
fn a_failed_check_is_silent_and_counts_as_the_one_of_the_day() {
    let world = Arc::new(World::default());
    let now = SystemTime::now();
    assert_eq!(announced(&world, now), None);

    world.publish(Some("0.3.0"));
    assert_eq!(announced(&world, now + HOUR), None);
    assert_eq!(world.release_requests(), 1);

    assert!(announced(&world, now + 24 * HOUR).is_some());
    world.publish(None);
    assert!(announced(&world, now + 48 * HOUR).is_some(), "what is known is not lost");
}

#[test]
fn nothing_is_asked_nor_announced_once_turned_off() {
    let world = Arc::new(World::default());
    let now = SystemTime::now();
    world.publish(Some("0.3.0"));
    assert!(announced(&world, now).is_some());

    world.settings().save(&Settings { check_updates: false, ..Settings::default() }).expect("saved");

    assert_eq!(announced(&world, now + 48 * HOUR), None);
    assert_eq!(world.release_requests(), 1);
}
