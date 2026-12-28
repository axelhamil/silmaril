//! Every setting of the picture, shared by the renderer, the command line and the control panel.

mod application;
mod domain;
mod infrastructure;

pub use application::{
    error::{SettingsError, SettingsResult},
    ports::{preset_repository::PresetRepository, settings_repository::SettingsRepository},
    services::live_settings::LiveSettings,
    use_cases::{
        apply_preset::{ApplyPreset, PresetPick},
        delete_preset::DeletePreset,
        rename_preset::RenamePreset,
        save_preset::SavePreset,
        toggle_compare::ToggleCompare,
        update_setting::{UpdateSetting, UpdatedSetting},
    },
};
pub use domain::{
    catalog::{
        Setting, SettingKey,
        choice::{Choice, ChoiceOption},
        fold::Fold,
        key::{NO_LIMIT, Scale, SettingError, Slot, Unit, file_name},
        search::search,
        section::{Section, SectionWords, changed_words, found_words},
        view_mode::ViewMode,
    },
    chain::{
        advice as chain_advice,
        cost::Cost,
        order::{Order, Step},
    },
    grade::{
        Curves, Lut, LutInput, Mixer, Primaries, Tone, Wheels,
        curve::{Curve, Spline},
    },
    preset::{BuiltIn, Preset, PresetError, PresetGroup, PresetName, book::PresetBook},
    settings::{
        Color, Compare, Detail, MotionSearch, Network, Neural, OutputSize, Repeat, Settings, SizeLimit, SourceRange,
        StabilityMethod, Style, Upscaler, VideoQuality,
        change::Change,
        events::{SettingsChanged, SettingsPreviewed},
        history::{History, picture_changes},
        shortcuts::Shortcuts,
        source_height::SourceHeight,
    },
};
pub use infrastructure::toml::{presets::TomlPresets, settings::TomlSettings};
