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
        order::Order,
        preset::{BuiltIn, PresetError},
        source_height::SourceHeight,
        values::{OutputSize, Settings},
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
    let world = Arc::new(World::with_an_overlay());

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
