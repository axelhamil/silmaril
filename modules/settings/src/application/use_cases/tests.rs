//! One scenario per rule.

use std::sync::Arc;

use super::{
    apply_preset::{ApplyPreset, PresetPick},
    delete_preset::DeletePreset,
    doubles::World,
    rename_preset::RenamePreset,
    save_preset::SavePreset,
    toggle_compare::ToggleCompare,
    update_setting::UpdateSetting,
};
use crate::{
    application::error::SettingsError,
    domain::{
        catalog::{SettingKey, key::SettingError},
        chain::order::Order,
        preset::{BuiltIn, PresetError},
        settings::{OutputSize, Settings, source_height::SourceHeight},
    },
};

fn sharpened(sharpness: f32) -> Settings {
    let mut settings = Settings::default();
    settings.detail.sharpness = sharpness;
    settings
}

#[test]
fn a_changed_setting_is_saved_and_shown_at_once() {
    let world = Arc::new(World::with_an_overlay());

    let updated = UpdateSetting::new(world.live_settings()).execute("color.warmth", "-0.5").expect("a valid setting");

    assert_eq!(updated.value, "-0.5");
    assert_eq!(world.saved().color.warmth, -0.5);
    assert_eq!(world.shown(), Some(world.saved()));

    let compare = ToggleCompare::new(world.live_settings());
    for is_compared in [true, false] {
        assert_eq!(compare.execute().expect("the other way"), is_compared);
        assert_eq!(world.saved().compare.enabled, is_compared);
        assert_eq!(world.shown(), Some(world.saved()));
    }
}

#[test]
fn a_value_out_of_range_is_brought_back_and_one_that_makes_no_sense_changes_nothing() {
    let world = Arc::new(World::default());
    let update = UpdateSetting::new(world.live_settings());

    assert_eq!(update.execute("passes", "99").expect("a number").value, "6");
    let kept = world.live_settings().replace(sharpened(99.0)).expect("saved");
    assert_eq!(kept, sharpened(2.0));
    let saved = world.saved();

    let unknown = update.execute("sharpnes", "1").err();
    let not_a_number = update.execute("sharpness", "NaN").err();

    assert!(matches!(unknown, Some(SettingsError::Setting(SettingError::UnknownKey(_)))));
    assert!(matches!(not_a_number, Some(SettingsError::Setting(SettingError::InvalidValue { .. }))));
    assert_eq!(world.saved(), saved);
}

#[test]
fn a_preview_reaches_the_overlay_but_is_not_saved() {
    let world = Arc::new(World::with_an_overlay());

    world.live_settings().preview(sharpened(0.1)).expect("shown");

    assert_eq!(world.shown(), Some(sharpened(0.1)));
    assert_eq!(world.saved(), Settings::default());
}

#[test]
fn a_built_in_preset_keeps_what_depends_on_the_video_and_the_moment() {
    let world = Arc::new(World::with_an_overlay());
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
fn old_cgi_works_at_1080_lines_or_more_and_keeps_a_4k_video_whole() {
    let world = Arc::new(World::default());
    let update = UpdateSetting::new(world.live_settings());
    let apply = ApplyPreset::new(world.clone(), world.live_settings());
    let height_after = |name| {
        let (_, settings) = apply.execute(PresetPick::Named(name)).expect("exists");
        SettingKey::SourceHeight.value_text(&settings)
    };

    assert_eq!(height_after("Old CGI"), "auto-1080");
    assert_eq!(height_after("Natural"), "auto", "only while it is there");

    for height in ["none", "2160"] {
        update.execute("source-height", height).expect("a valid setting");
        assert_eq!(height_after("Old CGI"), height);
    }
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
fn a_preset_brings_its_picture_and_keeps_what_belongs_to_the_computer_and_the_moment() {
    let world = Arc::new(World::default());
    let evening = Settings { source_height: SourceHeight::Lines(360), show_stats: true, ..sharpened(0.2) };
    SavePreset::new(world.clone()).execute(" Evening ", evening).expect("a free name");
    let update = UpdateSetting::new(world.live_settings());
    update.execute("graphics-card", "RTX 5070").expect("a name");
    update.execute("shortcuts.start", "SUPER + V").expect("keys");
    update.execute("check-updates", "off").expect("a switch");
    let of_the_computer = world.saved();
    let apply = ApplyPreset::new(world.clone(), world.live_settings());

    let (_, natural) = apply.execute(PresetPick::Named("Natural")).expect("exists");
    assert_eq!(natural, of_the_computer);

    let (_, evening) = apply.execute(PresetPick::Named("Evening")).expect("exists");
    let detail = sharpened(0.2).detail;
    assert_eq!(evening, Settings { source_height: SourceHeight::Lines(360), detail, ..of_the_computer });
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

    let word = SavePreset::new(world).execute("Next", Settings::default()).err();
    assert!(matches!(word, Some(SettingsError::Preset(PresetError::Reserved(_)))), "a word of the command line");
}

#[test]
fn a_user_preset_is_replaced_renamed_and_deleted_whatever_the_case_of_its_name() {
    let world = Arc::new(World::default());
    let save = SavePreset::new(world.clone());
    let rename = RenamePreset::new(world.clone());
    save.execute("Streams", sharpened(0.2)).expect("a free name");
    save.execute("Films", sharpened(0.1)).expect("a free name");

    let book = save.execute("films", sharpened(0.9)).expect("replaces");
    assert_eq!(book.user().len(), 2);
    assert_eq!(book.user()[1].settings, sharpened(0.9));

    let taken = rename.execute("Films", "streams").err();
    assert!(matches!(taken, Some(SettingsError::Preset(PresetError::NameTaken(_)))));
    let book = rename.execute("Films", "FILMS").expect("the same preset");
    assert_eq!(book.user()[1].name.as_str(), "FILMS");

    DeletePreset::new(world.clone()).execute("films").expect("exists");
    let gone = ApplyPreset::new(world.clone(), world.live_settings()).execute(PresetPick::Named("Films")).err();
    assert!(matches!(gone, Some(SettingsError::Preset(PresetError::NotFound(_)))));
}
