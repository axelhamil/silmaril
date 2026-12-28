//! One scenario per rule.

use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

use silmaril_settings::{Network, Order, OutputSize, Settings, SourceHeight};

use super::{
    apply_preset::{ApplyPreset, PresetPick},
    delete_preset::DeletePreset,
    diagnose::{Diagnose, Finding},
    dismiss_update::DismissUpdate,
    doubles::World,
    import_model::ImportModel,
    install_rtx_video::{InstallOutcome, InstallRtxVideo},
    list_windows::ListWindows,
    look_for_update::LookForUpdate,
    remove_rtx_video::RemoveRtxVideo,
    rename_preset::RenamePreset,
    save_preset::SavePreset,
    take_screenshot::TakeScreenshot,
    toggle_compare::ToggleCompare,
    toggle_session::ToggleSession,
    update_setting::UpdateSetting,
};
use crate::{
    application::{error::AppError, ports::video_package::VideoPackage, settings_error::SettingsError},
    domain::{
        preset::{BuiltIn, PresetError},
        session::WindowChoice,
        setting_catalog::SettingKey,
        setting_key::SettingError,
        window::Window,
    },
};

fn sharpened(sharpness: f32) -> Settings {
    let mut settings = Settings::default();
    settings.detail.sharpness = sharpness;
    settings
}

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
    UpdateSetting::new(world.live_settings()).execute("sharpness", "0.25").expect("a valid setting");

    world.start().execute(None).expect("starts");

    let overlay = world.overlay().expect("an overlay runs");
    assert_eq!(overlay.window, WindowChoice::Focused);
    assert_eq!(overlay.settings.detail.sharpness, 0.25);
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
fn a_changed_setting_is_saved_and_shown_at_once() {
    let world = Arc::new(World::default().with_overlay_on("Twitch"));

    let updated = UpdateSetting::new(world.live_settings()).execute("color.warmth", "-0.5").expect("a valid setting");

    assert_eq!(updated.value, "-0.5");
    assert_eq!(world.saved().color.warmth, -0.5);
    assert_eq!(world.shown(), Some(world.saved()));
}

#[test]
fn a_value_out_of_range_takes_the_nearest_accepted_one() {
    let world = Arc::new(World::default());
    let update = UpdateSetting::new(world.live_settings());

    assert_eq!(update.execute("passes", "99").expect("a number").value, "6");
    assert_eq!(update.execute("source-height", "none").expect("no height").value, "none");
}

#[test]
fn a_setting_that_makes_no_sense_changes_nothing() {
    let world = Arc::new(World::default());
    let update = UpdateSetting::new(world.live_settings());

    let unknown = update.execute("sharpnes", "1").err();
    let not_a_number = update.execute("sharpness", "NaN").err();

    assert!(matches!(unknown, Some(SettingsError::Setting(SettingError::UnknownKey(_)))));
    assert!(matches!(not_a_number, Some(SettingsError::Setting(SettingError::InvalidValue { .. }))));
    assert_eq!(world.saved(), Settings::default());
}

#[test]
fn a_preview_reaches_the_overlay_but_is_not_saved() {
    let world = Arc::new(World::default().with_overlay_on("Twitch"));

    world.live_settings().preview(sharpened(0.1)).expect("shown");

    assert_eq!(world.shown(), Some(sharpened(0.1)));
    assert_eq!(world.saved(), Settings::default());
}

#[test]
fn comparing_works_with_or_without_an_overlay() {
    let world = Arc::new(World::default());
    let compare = ToggleCompare::new(world.live_settings());

    assert!(compare.execute().expect("on"));
    assert!(world.saved().compare.enabled);
    assert!(!compare.execute().expect("off"));
}

#[test]
fn a_built_in_preset_keeps_what_depends_on_the_video_and_the_moment() {
    let world = Arc::new(World::default().with_overlay_on("Twitch"));
    let update = UpdateSetting::new(world.live_settings());
    for (key, value) in [
        ("source-height", "480"),
        ("frame-limit", "30"),
        ("compare.enabled", "on"),
        ("grain", "1"),
        ("order", "color"),
        ("output-size", "1440"),
    ] {
        update.execute(key, value).expect("a valid setting");
    }

    ApplyPreset::new(world.clone(), world.live_settings())
        .execute(PresetPick::Named("natural"))
        .expect("names ignore case");

    let saved = world.saved();
    assert_eq!((saved.source_height, saved.frame_limit), (SourceHeight::Lines(480), Some(30)));
    assert!(saved.compare.enabled);
    assert_eq!(saved.detail.grain, 0.0);
    assert_eq!((saved.order, saved.output_size), (Order::default(), OutputSize::Lines1440));
    assert_eq!(world.shown(), Some(saved));
}

#[test]
fn a_built_in_preset_leaves_nothing_of_the_look_before() {
    let world = Arc::new(World::default());
    let update = UpdateSetting::new(world.live_settings());
    for (key, value) in [
        ("darken", "3"),
        ("repeat.custom", "on"),
        ("exposure", "1"),
        ("wheels.global-light", "0.5"),
        ("mixer.red-hue", "1"),
        ("restore", "off"),
    ] {
        update.execute(key, value).expect("a valid setting");
    }

    let applied =
        ApplyPreset::new(world.clone(), world.live_settings()).execute(PresetPick::Named("Natural")).expect("exists").1;

    assert_eq!(applied, Settings::default());
}

#[test]
fn old_cgi_keeps_a_4k_video_whole() {
    let world = Arc::new(World::default());
    for height in ["none", "2160"] {
        UpdateSetting::new(world.live_settings()).execute("source-height", height).expect("a valid setting");

        let applied = ApplyPreset::new(world.clone(), world.live_settings())
            .execute(PresetPick::Named("Old CGI"))
            .expect("exists")
            .1;

        assert_eq!(SettingKey::SourceHeight.value_text(&applied), height);
    }
}

#[test]
fn old_cgi_works_at_1080_lines_or_more_only_while_it_is_there() {
    let world = Arc::new(World::default());
    let apply = ApplyPreset::new(world.clone(), world.live_settings());

    assert_eq!(
        apply.execute(PresetPick::Named("Old CGI")).expect("exists").1.source_height,
        SourceHeight::AutoFrom(1080)
    );
    assert_eq!(apply.execute(PresetPick::Named("Natural")).expect("exists").1.source_height, SourceHeight::Auto);
}

#[test]
fn a_user_preset_restores_the_height_it_was_saved_with() {
    let world = Arc::new(World::default());
    let old_show = Settings { source_height: SourceHeight::Lines(360), show_stats: true, ..sharpened(0.2) };
    SavePreset::new(world.clone()).execute(" Old show ", old_show).expect("a free name");

    let applied = ApplyPreset::new(world.clone(), world.live_settings())
        .execute(PresetPick::Named("Old show"))
        .expect("exists")
        .1;

    assert_eq!(applied, Settings { source_height: SourceHeight::Lines(360), ..sharpened(0.2) });
}

#[test]
fn one_key_goes_through_every_preset_and_comes_back() {
    let world = Arc::new(World::default());
    let save = SavePreset::new(world.clone());
    save.execute("Like natural", Settings::default()).expect("a free name");
    save.execute("Evening", sharpened(0.2)).expect("a free name");
    let apply = ApplyPreset::new(world.clone(), world.live_settings());
    apply.execute(PresetPick::Named("Natural")).expect("exists");
    let go = |pick| apply.execute(pick).expect("a preset").0.to_string();

    let seen: Vec<String> = (0..=BuiltIn::ALL.len()).map(|_| go(PresetPick::Next)).collect();

    assert_eq!(seen[0], BuiltIn::ALL[1].words().label);
    assert_eq!(seen[seen.len() - 2..], ["Evening", "Natural"], "a double is no trap");
    assert_eq!(go(PresetPick::Previous), "Evening");
}

#[test]
fn a_preset_keeps_what_belongs_to_the_computer() {
    let world = Arc::new(World::default());
    SavePreset::new(world.clone()).execute("Evening", sharpened(0.2)).expect("a free name");
    let update = UpdateSetting::new(world.live_settings());
    update.execute("graphics-card", "RTX 5070").expect("a name");
    update.execute("shortcuts.start", "SUPER + V").expect("keys");
    update.execute("check-updates", "off").expect("a switch");
    let apply = ApplyPreset::new(world.clone(), world.live_settings());

    for name in ["Natural", "Evening"] {
        let applied = apply.execute(PresetPick::Named(name)).expect("exists").1;
        assert_eq!((applied.graphics_card.as_str(), applied.shortcuts.start.as_str()), ("RTX 5070", "SUPER + V"));
        assert!(!applied.check_updates);
    }
}

#[test]
fn the_words_of_the_command_line_are_not_names_of_presets() {
    let refusal = SavePreset::new(Arc::new(World::default())).execute("Next", Settings::default()).err();

    assert!(matches!(refusal, Some(SettingsError::Preset(PresetError::Reserved(_)))));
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
fn saving_under_the_name_of_a_user_preset_replaces_it() {
    let world = Arc::new(World::default());
    let save = SavePreset::new(world.clone());

    save.execute("Films", sharpened(0.1)).expect("a free name");
    let book = save.execute("films", sharpened(0.9)).expect("replaces");

    assert_eq!(book.user().len(), 1);
    assert_eq!(book.user()[0].settings, sharpened(0.9));
}

#[test]
fn a_built_in_preset_cannot_be_replaced_renamed_or_deleted() {
    let world = Arc::new(World::default());

    let refusals = [
        SavePreset::new(world.clone()).execute("cinema", Settings::default()).err(),
        RenamePreset::new(world.clone()).execute("Cinema", "Mine").err(),
        DeletePreset::new(world.clone()).execute("Cinema").err(),
    ];

    for refusal in refusals {
        assert!(matches!(refusal, Some(SettingsError::Preset(PresetError::BuiltIn(_)))), "{refusal:?}");
    }
}

#[test]
fn renaming_refuses_a_name_already_used_but_accepts_a_change_of_case() {
    let world = Arc::new(World::default());
    let save = SavePreset::new(world.clone());
    save.execute("Films", sharpened(0.1)).expect("a free name");
    save.execute("Streams", sharpened(0.2)).expect("a free name");
    let rename = RenamePreset::new(world.clone());

    let taken = rename.execute("Films", "streams").err();
    let book = rename.execute("Films", "FILMS").expect("the same preset");

    assert!(matches!(taken, Some(SettingsError::Preset(PresetError::NameTaken(_)))));
    assert_eq!(book.user()[0].name.as_str(), "FILMS");
}

#[test]
fn a_deleted_preset_can_no_longer_be_applied() {
    let world = Arc::new(World::default());
    SavePreset::new(world.clone()).execute("Films", sharpened(0.1)).expect("a free name");

    DeletePreset::new(world.clone()).execute("films").expect("exists");

    let gone = ApplyPreset::new(world.clone(), world.live_settings()).execute(PresetPick::Named("Films")).err();
    assert!(matches!(gone, Some(SettingsError::Preset(PresetError::NotFound(_)))));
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
            settings: world.clone(),
            presets: world.clone(),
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
    let look = LookForUpdate::new(world.clone(), world.clone(), world.clone(), running);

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

    UpdateSetting::new(world.live_settings()).execute("check-updates", "off").expect("a switch");

    assert_eq!(announced(&world, now + 48 * HOUR), None);
    assert_eq!(world.release_requests(), 1);
}
