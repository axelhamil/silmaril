use std::ops::RangeInclusive;

use silmaril_settings::{Choice, Settings};

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SettingError {
    #[error("no setting is named \"{0}\"")]
    UnknownKey(String),
    #[error("\"{text}\" is several settings: {}", .candidates.join(", "))]
    AmbiguousKey { text: String, candidates: Vec<&'static str> },
    #[error("{key} takes {expected}, not \"{text}\"")]
    InvalidValue { key: &'static str, expected: String, text: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Video,
    Neural,
    Detail,
    Color,
    View,
}

/// One setting. The variants are the only list of them: the command line and the panel both walk it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingKey {
    Enabled,
    SourceHeight,
    Upscaler,
    FrameLimit,
    NeuralEnabled,
    Network,
    Intensity,
    Passes,
    WorkScale,
    LocalTone,
    LocalStructure,
    SkinStructure,
    KeepColors,
    Sharpness,
    Denoise,
    EdgeSmoothing,
    Deband,
    Grain,
    Brightness,
    Contrast,
    Saturation,
    Vibrance,
    Warmth,
    Shadows,
    CompareEnabled,
    ComparePosition,
    ShowStats,
}

/// Where a setting lives, with the values it accepts.
pub enum Slot<'a> {
    Toggle(&'a mut bool),
    Amount(&'a mut f32, RangeInclusive<f32>),
    Count(&'a mut u32, RangeInclusive<u32>),
    /// A number, or nothing when the setting follows the source.
    Limit(&'a mut Option<u32>, RangeInclusive<u32>),
    Choice(&'a mut dyn Choice),
}

/// How a limit that is not set is written, on the command line and in the files.
pub const NO_LIMIT: &str = "none";

const UNIT: RangeInclusive<f32> = 0.0..=1.0;
const SIGNED: RangeInclusive<f32> = -1.0..=1.0;

impl SettingKey {
    pub const ALL: [Self; 27] = [
        Self::Enabled,
        Self::SourceHeight,
        Self::Upscaler,
        Self::FrameLimit,
        Self::NeuralEnabled,
        Self::Network,
        Self::Intensity,
        Self::Passes,
        Self::WorkScale,
        Self::LocalTone,
        Self::LocalStructure,
        Self::SkinStructure,
        Self::KeepColors,
        Self::Sharpness,
        Self::Denoise,
        Self::EdgeSmoothing,
        Self::Deband,
        Self::Grain,
        Self::Brightness,
        Self::Contrast,
        Self::Saturation,
        Self::Vibrance,
        Self::Warmth,
        Self::Shadows,
        Self::CompareEnabled,
        Self::ComparePosition,
        Self::ShowStats,
    ];

    /// The path of the setting in the file, also its name on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Self::Enabled => "enabled",
            Self::SourceHeight => "source-height",
            Self::Upscaler => "upscaler",
            Self::FrameLimit => "frame-limit",
            Self::NeuralEnabled => "neural.enabled",
            Self::Network => "neural.network",
            Self::Intensity => "neural.intensity",
            Self::Passes => "neural.passes",
            Self::WorkScale => "neural.work-scale",
            Self::LocalTone => "neural.local-tone",
            Self::LocalStructure => "neural.local-structure",
            Self::SkinStructure => "neural.skin-structure",
            Self::KeepColors => "neural.keep-colors",
            Self::Sharpness => "detail.sharpness",
            Self::Denoise => "detail.denoise",
            Self::EdgeSmoothing => "detail.edge-smoothing",
            Self::Deband => "detail.deband",
            Self::Grain => "detail.grain",
            Self::Brightness => "color.brightness",
            Self::Contrast => "color.contrast",
            Self::Saturation => "color.saturation",
            Self::Vibrance => "color.vibrance",
            Self::Warmth => "color.warmth",
            Self::Shadows => "color.shadows",
            Self::CompareEnabled => "compare.enabled",
            Self::ComparePosition => "compare.position",
            Self::ShowStats => "show-stats",
        }
    }

    pub fn section(self) -> Section {
        match self {
            Self::Enabled | Self::SourceHeight | Self::Upscaler | Self::FrameLimit => Section::Video,
            Self::NeuralEnabled
            | Self::Network
            | Self::Intensity
            | Self::Passes
            | Self::WorkScale
            | Self::LocalTone
            | Self::LocalStructure
            | Self::SkinStructure
            | Self::KeepColors => Section::Neural,
            Self::Sharpness | Self::Denoise | Self::EdgeSmoothing | Self::Deband | Self::Grain => Section::Detail,
            Self::Brightness | Self::Contrast | Self::Saturation | Self::Vibrance | Self::Warmth | Self::Shadows => {
                Section::Color
            }
            Self::CompareEnabled | Self::ComparePosition | Self::ShowStats => Section::View,
        }
    }

    /// Accepts the full name, or its last part when only one setting has it: `sharpness` is `detail.sharpness`.
    pub fn parse(text: &str) -> Result<Self, SettingError> {
        let wanted = text.trim().to_lowercase().replace('_', "-");
        if let Some(key) = Self::ALL.into_iter().find(|key| key.name() == wanted) {
            return Ok(key);
        }

        let matches: Vec<Self> = Self::ALL.into_iter().filter(|key| key.short_name() == wanted).collect();
        match matches.as_slice() {
            [] => Err(SettingError::UnknownKey(text.to_owned())),
            [key] => Ok(*key),
            several => Err(SettingError::AmbiguousKey {
                text: text.to_owned(),
                candidates: several.iter().map(|key| key.name()).collect(),
            }),
        }
    }

    pub fn slot(self, settings: &mut Settings) -> Slot<'_> {
        let Settings { neural, detail, color, compare, .. } = settings;

        match self {
            Self::Enabled => Slot::Toggle(&mut settings.enabled),
            Self::SourceHeight => Slot::Limit(&mut settings.source_height, 144..=4320),
            Self::Upscaler => Slot::Choice(&mut settings.upscaler),
            Self::FrameLimit => Slot::Limit(&mut settings.frame_limit, 10..=480),
            Self::NeuralEnabled => Slot::Toggle(&mut neural.enabled),
            Self::Network => Slot::Choice(&mut neural.network),
            Self::Intensity => Slot::Amount(&mut neural.intensity, UNIT),
            Self::Passes => Slot::Count(&mut neural.passes, 1..=4),
            Self::WorkScale => Slot::Amount(&mut neural.work_scale, 0.25..=1.0),
            Self::LocalTone => Slot::Amount(&mut neural.local_tone, SIGNED),
            Self::LocalStructure => Slot::Amount(&mut neural.local_structure, SIGNED),
            Self::SkinStructure => Slot::Amount(&mut neural.skin_structure, SIGNED),
            Self::KeepColors => Slot::Amount(&mut neural.keep_colors, UNIT),
            Self::Sharpness => Slot::Amount(&mut detail.sharpness, UNIT),
            Self::Denoise => Slot::Amount(&mut detail.denoise, UNIT),
            Self::EdgeSmoothing => Slot::Amount(&mut detail.edge_smoothing, UNIT),
            Self::Deband => Slot::Amount(&mut detail.deband, UNIT),
            Self::Grain => Slot::Amount(&mut detail.grain, UNIT),
            Self::Brightness => Slot::Amount(&mut color.brightness, SIGNED),
            Self::Contrast => Slot::Amount(&mut color.contrast, SIGNED),
            Self::Saturation => Slot::Amount(&mut color.saturation, SIGNED),
            Self::Vibrance => Slot::Amount(&mut color.vibrance, SIGNED),
            Self::Warmth => Slot::Amount(&mut color.warmth, SIGNED),
            Self::Shadows => Slot::Amount(&mut color.shadows, SIGNED),
            Self::CompareEnabled => Slot::Toggle(&mut compare.enabled),
            Self::ComparePosition => Slot::Amount(&mut compare.position, UNIT),
            Self::ShowStats => Slot::Toggle(&mut settings.show_stats),
        }
    }

    /// Reads `text` as a value of this setting. A number out of range is brought back to the nearest accepted one.
    pub fn write_text(self, settings: &mut Settings, text: &str) -> Result<(), SettingError> {
        let mut slot = self.slot(settings);

        slot.write(text.trim()).ok_or_else(|| SettingError::InvalidValue {
            key: self.name(),
            expected: slot.expected(),
            text: text.to_owned(),
        })
    }

    pub fn value_text(self, settings: &Settings) -> String {
        self.slot(&mut settings.clone()).text()
    }

    /// The name with what it accepts.
    pub fn usage(self) -> String {
        format!("{:<24} {}", self.name(), self.slot(&mut Settings::default()).expected())
    }

    pub fn is_default(self, settings: &Settings) -> bool {
        self.value_text(settings) == self.value_text(&Settings::default())
    }

    pub fn reset(self, settings: &mut Settings) {
        match (self.slot(settings), self.slot(&mut Settings::default())) {
            (Slot::Toggle(value), Slot::Toggle(default)) => *value = *default,
            (Slot::Amount(value, _), Slot::Amount(default, _)) => *value = *default,
            (Slot::Count(value, _), Slot::Count(default, _)) => *value = *default,
            (Slot::Limit(value, _), Slot::Limit(default, _)) => *value = *default,
            (Slot::Choice(value), Slot::Choice(default)) => {
                value.select(default.selected().name);
            }
            _ => {}
        }
    }

    fn short_name(self) -> &'static str {
        self.name().rsplit('.').next().unwrap_or(self.name())
    }
}

impl Section {
    pub fn keys(self) -> impl Iterator<Item = SettingKey> {
        SettingKey::ALL.into_iter().filter(move |key| key.section() == self)
    }

    pub fn is_default(self, settings: &Settings) -> bool {
        self.keys().all(|key| key.is_default(settings))
    }

    pub fn reset(self, settings: &mut Settings) {
        self.keys().for_each(|key| key.reset(settings));
    }
}

impl Slot<'_> {
    fn write(&mut self, text: &str) -> Option<()> {
        match self {
            Self::Toggle(value) => **value = parse_toggle(text)?,
            Self::Amount(value, range) => **value = parse_amount(text)?.clamp(*range.start(), *range.end()),
            Self::Count(value, range) => **value = parse_count(text, range)?,
            Self::Limit(value, _) if text == NO_LIMIT => **value = None,
            Self::Limit(value, range) => **value = Some(parse_count(text, range)?),
            Self::Choice(value) => value.select(text)?,
        }

        Some(())
    }

    fn text(&self) -> String {
        match self {
            Self::Toggle(true) => "on".to_owned(),
            Self::Toggle(false) => "off".to_owned(),
            Self::Amount(value, _) => value.to_string(),
            Self::Count(value, _) => value.to_string(),
            Self::Limit(value, _) => value.map_or_else(|| NO_LIMIT.to_owned(), |value| value.to_string()),
            Self::Choice(value) => value.selected().name.to_owned(),
        }
    }

    fn expected(&self) -> String {
        match self {
            Self::Toggle(_) => "on or off".to_owned(),
            Self::Amount(_, range) => format!("a number from {} to {}", range.start(), range.end()),
            Self::Count(_, range) => format!("a whole number from {} to {}", range.start(), range.end()),
            Self::Limit(_, range) => format!("{NO_LIMIT}, or a whole number from {} to {}", range.start(), range.end()),
            Self::Choice(value) => {
                let names: Vec<&str> = value.options().iter().map(|option| option.name).collect();
                format!("one of {}", names.join(", "))
            }
        }
    }
}

fn parse_toggle(text: &str) -> Option<bool> {
    match text {
        "on" | "true" | "yes" => Some(true),
        "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

fn parse_amount(text: &str) -> Option<f32> {
    text.parse().ok().filter(|value: &f32| value.is_finite())
}

fn parse_count(text: &str, range: &RangeInclusive<u32>) -> Option<u32> {
    text.parse().ok().map(|value: u32| value.clamp(*range.start(), *range.end()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A field added to the settings without its key would be out of reach of the command line and of the panel.
    #[test]
    fn every_setting_has_a_key() {
        let settings = Settings { source_height: Some(720), frame_limit: Some(30), ..Settings::default() };
        let table = toml::Table::try_from(settings).expect("settings serialize");

        let mut paths = leaf_paths("", &table);
        let mut names: Vec<String> = SettingKey::ALL.iter().map(|key| key.name().to_owned()).collect();
        paths.sort();
        names.sort();

        assert_eq!(paths, names);
    }

    /// The panel and the settings file must agree on what is in range.
    #[test]
    fn the_ends_of_every_range_survive_the_check_of_the_file() {
        for key in SettingKey::ALL {
            for end in ["-99999", "0", "99999"] {
                let mut settings = Settings::default();
                if key.write_text(&mut settings, end).is_err() {
                    continue;
                }

                assert_eq!(settings.clone().sanitized(), settings, "{} at {end}", key.name());
            }
        }
    }

    fn leaf_paths(prefix: &str, table: &toml::Table) -> Vec<String> {
        table
            .iter()
            .flat_map(|(name, value)| match value {
                toml::Value::Table(child) => leaf_paths(&format!("{prefix}{name}."), child),
                _ => vec![format!("{prefix}{name}")],
            })
            .collect()
    }
}
