//! One scenario per rule.

use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

use silmaril_settings::{Network, Settings, SettingsRepository};

use super::{
    diagnose::{Diagnose, Finding},
    dismiss_update::DismissUpdate,
    doubles::World,
    import_model::ImportModel,
    install_rtx_video::{InstallOutcome, InstallRtxVideo},
    list_windows::ListWindows,
    look_for_update::LookForUpdate,
    remove_rtx_video::RemoveRtxVideo,
    take_screenshot::TakeScreenshot,
    toggle_session::ToggleSession,
};
use crate::{
    application::{error::AppError, ports::video_package::VideoPackage},
    domain::{session::WindowChoice, window::Window},
};

#[test]
fn starting_replaces_the_running_overlay() {
    let windows = vec![Window { title: "YouTube".to_owned(), ..Window::default() }];
    let world = Arc::new(World { windows, ..World::default() }.with_overlay_on("Twitch"));

    world.start().execute(Some("YouTube")).expect("the first overlay makes way");

    let overlay = world.overlay().expect("an overlay runs");
    assert_eq!(overlay.window, WindowChoice::Matching("YouTube".to_owned()));
}

#[test]
fn a_window_that_is_not_there_leaves_the_running_overlay_alone() {
    let world = Arc::new(World::default().with_overlay_on("Twitch"));
    let before = world.overlay();

    assert!(world.start().execute(Some("nosuch")).is_err());

    assert_eq!(world.overlay(), before);
}

#[test]
fn starting_without_a_window_takes_the_focused_one_and_the_saved_settings() {
    let world = Arc::new(World::default());
    let mut saved = Settings::default();
    saved.detail.sharpness = 0.25;
    world.settings().save(&saved).expect("saved");

    world.start().execute(None).expect("starts");

    let overlay = world.overlay().expect("an overlay runs");
    assert_eq!(overlay.window, WindowChoice::Focused);
    assert_eq!(overlay.settings, saved);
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
fn a_picture_goes_where_it_is_asked_or_into_the_album() {
    let world = Arc::new(World::default().with_overlay_on("Twitch"));
    let take = TakeScreenshot::new(world.clone(), world.clone());

    let asked = take.execute(Some(Path::new("here.png"))).expect("taken");
    let album = take.execute(None).expect("taken");

    assert!(asked.is_absolute(), "the overlay runs in another folder");
    assert_eq!(album, Path::new("/album/next.png"));
    assert_eq!(world.pictures(), [asked, album]);
}

#[test]
fn without_an_overlay_there_is_no_picture_to_take() {
    let world = Arc::new(World::default());

    let refusal = TakeScreenshot::new(world.clone(), world.clone()).execute(None).err();

    assert!(matches!(refusal, Some(AppError::NothingRuns)));
}

#[test]
fn an_imported_model_reaches_the_running_overlay() {
    let world = Arc::new(World::default().with_overlay_on("Twitch"));

    ImportModel::new(world.clone(), world.clone()).execute(Path::new("nvngx_dlssnr.dll")).expect("imports");

    let overlay = world.overlay().expect("still running");
    assert_eq!(overlay.models, [Network::Small, Network::Full]);
}

#[test]
fn the_window_list_starts_with_the_focused_one_and_skips_the_panel() {
    let window = |app: &str, focused| Window { app: app.to_owned(), focused, ..Window::default() };
    let world = World {
        windows: vec![window("mpv", false), window("silmaril", false), window("brave-browser", true)],
        ..World::default()
    };

    let windows = ListWindows::new(Arc::new(world), "silmaril").execute().expect("listed");

    let apps: Vec<&str> = windows.iter().map(|window| window.app.as_str()).collect();
    assert_eq!(apps, ["brave-browser", "mpv"]);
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

    let installed = |damage| World {
        models: Mutex::new(vec![Network::Small]),
        has_rtx_video: Mutex::new(true),
        damage,
        ..World::default()
    };
    let (sound, damaged) = (findings(installed(None)), findings(installed(Some("cut"))));
    for subject in ["Model", "RTX Video"] {
        assert!(sound.contains(&(subject, Finding::Works)));
        assert!(damaged.contains(&(subject, Finding::Optional)), "the overlay runs without it");
    }
}

#[test]
fn rtx_video_is_not_downloaded_without_an_agreement_to_its_licence() {
    let world = Arc::new(World::default());
    let install = InstallRtxVideo::new(world.clone(), world.clone());

    let outcome = install.execute(|offer| offer.license_urls.is_empty(), &mut |_| panic!("nothing may be downloaded"));

    assert_eq!(outcome.expect("a refusal is no failure"), InstallOutcome::Declined);
    assert!(!world.is_installed());
}

#[test]
fn rtx_video_reaches_the_running_overlay_and_leaves_it() {
    let world = Arc::new(World::default().with_overlay_on("Twitch"));
    let install = InstallRtxVideo::new(world.clone(), world.clone());

    assert_eq!(install.execute(|_| true, &mut |_| ()).expect("installs"), InstallOutcome::Done);
    assert!(world.overlay().is_some_and(|overlay| overlay.has_rtx_video));
    let again = install.execute(|_| panic!("already accepted"), &mut |_| ());
    assert_eq!(again.expect("nothing to do"), InstallOutcome::AlreadyThere);

    assert!(RemoveRtxVideo::new(world.clone(), world.clone()).execute().expect("removes"));
    assert!(world.overlay().is_some_and(|overlay| !overlay.has_rtx_video));
}

const HOUR: Duration = Duration::from_secs(60 * 60);

/// What the panel of version 0.2.0 announces when it opens at `now`.
fn announced(world: &Arc<World>, now: SystemTime) -> Option<String> {
    let running = "0.2.0".parse().expect("a version");
    let look = LookForUpdate::new(world.settings(), world.clone(), world.clone(), running);

    look.execute(now).expect("a failure stays silent").map(|version| version.to_string())
}

#[test]
fn only_a_newer_release_is_announced() {
    for (release, expected) in [("0.10.0", Some("0.10.0")), ("0.2.0", None), ("0.1.9", None)] {
        let world = Arc::new(World::default());
        world.publish(Some(release));

        assert_eq!(announced(&world, SystemTime::now()).as_deref(), expected, "{release}");
    }
}

#[test]
fn a_dismissed_release_is_silent_until_a_later_one() {
    let world = Arc::new(World::default());
    let now = SystemTime::now();
    world.publish(Some("0.3.0"));
    assert!(announced(&world, now).is_some());

    DismissUpdate::new(world.clone()).execute("0.3.0".parse().expect("a version")).expect("remembered");
    assert_eq!(announced(&world, now + HOUR), None);
    assert_eq!(announced(&world, now + 25 * HOUR), None);

    world.publish(Some("0.3.1"));
    assert_eq!(announced(&world, now + 50 * HOUR).as_deref(), Some("0.3.1"));
}

#[test]
fn github_is_asked_once_a_day_and_the_answer_is_kept_meanwhile() {
    let world = Arc::new(World::default());
    let now = SystemTime::now();
    world.publish(Some("0.3.0"));

    for later in [Duration::ZERO, HOUR, 23 * HOUR] {
        assert_eq!(announced(&world, now + later).as_deref(), Some("0.3.0"));
    }
    assert_eq!(world.release_requests(), 1);

    announced(&world, now + 24 * HOUR);
    assert_eq!(world.release_requests(), 2);
}

#[test]
fn a_clock_put_back_does_not_stop_the_checks() {
    let world = Arc::new(World::default());
    let now = SystemTime::now();
    announced(&world, now + 1000 * HOUR);

    announced(&world, now);
    announced(&world, now + HOUR);

    assert_eq!(world.release_requests(), 2);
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
