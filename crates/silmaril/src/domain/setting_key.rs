use std::ops::RangeInclusive;
use std::path::Path;

use silmaril_settings::{Block, Curve, Order, Settings, Shortcuts, SourceHeight};

use super::{choice::Choice, setting_catalog::SettingKey, step::Step};

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SettingError {
    #[error("no setting is named \"{0}\"")]
    UnknownKey(String),
    #[error("\"{text}\" is several settings: {}", .candidates.join(", "))]
    AmbiguousKey { text: String, candidates: Vec<&'static str> },
    #[error("{key} takes {expected}, not \"{text}\"")]
    InvalidValue { key: &'static str, expected: String, text: String },
}

/// Where a setting lives, with the values it accepts.
pub enum Slot<'a> {
    Toggle(&'a mut bool),
    /// A share, shown in percent.
    Amount(&'a mut f32, RangeInclusive<f32>),
    /// A number with a unit.
    Measure(&'a mut f32, RangeInclusive<f32>, &'static Unit),
    Count(&'a mut u32, RangeInclusive<u32>),
    Height(&'a mut SourceHeight, &'static Scale),
    /// A number, or nothing when the setting follows the source.
    Limit(&'a mut Option<u32>, RangeInclusive<u32>, &'static Scale),
    Choice(&'a mut dyn Choice),
    Order(&'a mut Order),
    Curve(&'a mut Curve),
    /// The full path of a file. Empty for none.
    File(&'a mut String),
    /// The name of a graphics card, or a part of it. Empty for the fastest one.
    Card(&'a mut String),
    /// Keys pressed together. Empty for none.
    Keys(&'a mut String),
}

/// How a number is shown.
pub struct Unit {
    pub suffix: &'static str,
    /// The words for 0, when it means that there is no limit.
    pub none: Option<&'static str>,
}

/// How a limit is shown.
pub struct Scale {
    /// The words for no limit.
    pub none: &'static str,
    pub unit: &'static str,
    pub usual: &'static [u32],
}

/// How a limit that is not set is written, on the command line and in the files.
pub const NO_LIMIT: &str = "none";

/// The value that turns what is on off, and the other way round: one key is enough for both.
const OTHER_WAY: &str = "toggle";

impl SettingKey {
    pub fn name(self) -> &'static str {
        self.definition().name
    }

    pub fn slot(self, settings: &mut Settings) -> Slot<'_> {
        (self.definition().slot)(settings)
    }

    /// Accepts the full name, or its last part when only one setting has it: `sharpness` is `detail.sharpness`.
    pub fn parse(text: &str) -> Result<Self, SettingError> {
        let wanted = text.trim().to_lowercase().replace('_', "-");
        if let Some(key) = Self::ALL.iter().copied().find(|key| key.name() == wanted) {
            return Ok(key);
        }

        let matches: Vec<Self> = Self::ALL.iter().copied().filter(|key| key.short_name() == wanted).collect();
        match matches.as_slice() {
            [] => Err(SettingError::UnknownKey(text.to_owned())),
            [key] => Ok(*key),
            several => Err(SettingError::AmbiguousKey {
                text: text.to_owned(),
                candidates: several.iter().map(|key| key.name()).collect(),
            }),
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

    /// The value as the panel writes it.
    pub fn shown_value(self, settings: &Settings) -> String {
        self.slot(&mut settings.clone()).shown()
    }

    /// Whether it leaves the picture as it is.
    pub fn is_neutral(self, settings: &Settings) -> bool {
        match self.slot(&mut settings.clone()) {
            Slot::Amount(value, _) | Slot::Measure(value, ..) => *value == 0.0,
            Slot::Toggle(value) => !*value,
            Slot::Limit(value, ..) => value.is_none(),
            Slot::Curve(value) => value.is_neutral(),
            Slot::File(value) | Slot::Card(value) | Slot::Keys(value) => value.is_empty(),
            Slot::Count(..) | Slot::Height(..) | Slot::Choice(_) | Slot::Order(_) => false,
        }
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
            (Slot::Measure(value, ..), Slot::Measure(default, ..)) => *value = *default,
            (Slot::Count(value, _), Slot::Count(default, _)) => *value = *default,
            (Slot::Height(value, _), Slot::Height(default, _)) => *value = *default,
            (Slot::Limit(value, ..), Slot::Limit(default, ..)) => *value = *default,
            (Slot::Order(value), Slot::Order(default)) => *value = *default,
            (Slot::Curve(value), Slot::Curve(default)) => value.clone_from(default),
            (Slot::File(value), Slot::File(default))
            | (Slot::Card(value), Slot::Card(default))
            | (Slot::Keys(value), Slot::Keys(default)) => value.clone_from(default),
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

impl Slot<'_> {
    fn write(&mut self, text: &str) -> Option<()> {
        match self {
            Self::Toggle(value) if text == OTHER_WAY => **value = !**value,
            Self::Toggle(value) => **value = parse_toggle(text)?,
            Self::Amount(value, range) | Self::Measure(value, range, _) => {
                **value = parse_amount(text)?.clamp(*range.start(), *range.end());
            }
            Self::Count(value, range) => **value = parse_count(text, range)?,
            Self::Height(value, _) => **value = text.parse().ok()?,
            Self::Limit(value, ..) if text == NO_LIMIT => **value = None,
            Self::Limit(value, range, _) => **value = Some(parse_count(text, range)?),
            Self::Choice(value) => value.select(text)?,
            Self::Order(value) => **value = parse_order(text)?,
            Self::Curve(value) => **value = text.parse().ok()?,
            Self::File(value) | Self::Card(value) | Self::Keys(value) if text == NO_LIMIT => value.clear(),
            Self::File(value) => **value = Path::new(text).is_absolute().then(|| text.to_owned())?,
            Self::Card(value) => **value = (!text.is_empty()).then(|| text.to_owned())?,
            Self::Keys(value) => **value = Shortcuts::is_valid(text).then(|| text.to_owned())?,
        }

        Some(())
    }

    fn text(&self) -> String {
        match self {
            Self::Toggle(true) => "on".to_owned(),
            Self::Toggle(false) => "off".to_owned(),
            Self::Amount(value, _) | Self::Measure(value, ..) => value.to_string(),
            Self::Count(value, _) => value.to_string(),
            Self::Height(value, _) => value.to_string(),
            Self::Limit(value, ..) => value.map_or_else(|| NO_LIMIT.to_owned(), |value| value.to_string()),
            Self::Choice(value) => value.selected().name.to_owned(),
            Self::Order(value) => joined(value.blocks().map(Block::name)),
            Self::Curve(value) => value.to_string(),
            Self::File(value) | Self::Card(value) | Self::Keys(value) if value.is_empty() => NO_LIMIT.to_owned(),
            Self::File(value) | Self::Card(value) | Self::Keys(value) => value.to_string(),
        }
    }

    fn shown(&self) -> String {
        match self {
            Self::Toggle(true) => "On".to_owned(),
            Self::Toggle(false) => "Off".to_owned(),
            Self::Amount(value, range) => shown_share(**value, range),
            Self::Measure(value, range, unit) => unit.shown(**value, range),
            Self::Count(value, _) => value.to_string(),
            Self::Height(value, scale) => scale.shown_height(**value),
            Self::Limit(value, _, scale) => scale.shown(**value),
            Self::Choice(value) => value.selected().label.to_owned(),
            Self::Order(value) => joined(value.blocks().map(|block| Step::of(block).words().title)),
            Self::Curve(value) if value.is_neutral() => "Straight".to_owned(),
            Self::Curve(value) => format!("{} points", value.points().len()),
            Self::Card(value) if value.is_empty() => "Automatic".to_owned(),
            Self::File(value) | Self::Keys(value) if value.is_empty() => "None".to_owned(),
            Self::Card(value) | Self::Keys(value) => value.to_string(),
            Self::File(value) => file_name(value).to_owned(),
        }
    }

    fn expected(&self) -> String {
        match self {
            Self::Toggle(_) => format!("on, off or {OTHER_WAY}"),
            Self::Amount(_, range) | Self::Measure(_, range, _) => {
                format!("a number from {} to {}", range.start(), range.end())
            }
            Self::Count(_, range) => format!("a whole number from {} to {}", range.start(), range.end()),
            Self::Height(..) => SourceHeight::EXPECTED.to_owned(),
            Self::Limit(_, range, _) => {
                format!("{NO_LIMIT}, or a whole number from {} to {}", range.start(), range.end())
            }
            Self::Choice(value) => {
                let names: Vec<&str> = value.options().iter().map(|option| option.name).collect();
                format!("one of {}", names.join(", "))
            }
            Self::Curve(_) => Curve::EXPECTED.to_owned(),
            Self::File(_) => format!("{NO_LIMIT}, or the full path of a file"),
            Self::Card(_) => format!("{NO_LIMIT}, or the name of a graphics card, or a part of it"),
            Self::Keys(_) => format!("{NO_LIMIT}, or keys joined by +, such as SUPER + F9"),
            Self::Order(_) => format!("these names in any order: {}", Block::ALL.map(Block::name).join(",")),
        }
    }
}

impl Unit {
    pub fn shown(&self, value: f32, range: &RangeInclusive<f32>) -> String {
        if let Some(none) = self.none.filter(|_| value == 0.0) {
            return none.to_owned();
        }
        let sign = if *range.start() < 0.0 && value > 0.0 { "+" } else { "" };

        format!("{sign}{value:.1}{}", self.suffix)
    }
}

impl Scale {
    pub fn shown_height(&self, height: SourceHeight) -> String {
        match height {
            SourceHeight::Auto => "Automatic".to_owned(),
            SourceHeight::AutoFrom(least) => format!("Automatic, at least {}", self.shown(Some(least))),
            SourceHeight::Capture => self.shown(None),
            SourceHeight::Lines(lines) => self.shown(Some(lines)),
        }
    }

    pub fn shown(&self, value: Option<u32>) -> String {
        value.map_or_else(|| self.none.to_owned(), |value| format!("{value}{}", self.unit))
    }
}

/// Without its folders.
pub fn file_name(path: &str) -> &str {
    Path::new(path).file_name().and_then(|name| name.to_str()).unwrap_or(path)
}

/// In percent, with its sign when the range has a negative side.
fn shown_share(value: f32, range: &RangeInclusive<f32>) -> String {
    let percent = (value * 100.0).round() as i32;
    let sign = if *range.start() < 0.0 && percent > 0 { "+" } else { "" };

    format!("{sign}{percent}%")
}

fn joined<'a>(names: impl Iterator<Item = &'a str>) -> String {
    names.collect::<Vec<_>>().join(", ")
}

/// A misspelled name is refused here, where someone can correct it. A block left out goes back to its default place.
fn parse_order(text: &str) -> Option<Order> {
    let blocks: Option<Vec<Block>> = text.split(',').map(|name| Block::named(name.trim())).collect();
    blocks.map(Order::repaired)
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
        let settings = Settings { frame_limit: Some(30), ..Settings::default() };
        let table = toml::Table::try_from(settings).expect("settings serialize");

        let mut paths = leaf_paths("", &table);
        let mut names: Vec<String> = SettingKey::ALL.iter().map(|key| key.name().to_owned()).collect();
        paths.sort();
        names.sort();

        assert_eq!(paths, names);
    }

    #[test]
    fn a_curve_and_a_file_are_typed_or_refused() {
        let mut settings = Settings::default();

        SettingKey::CurveLuma.write_text(&mut settings, "0 0, 0.5 0.6, 1 1").expect("a curve");
        assert_eq!(SettingKey::CurveLuma.shown_value(&settings), "3 points");
        assert!(SettingKey::CurveLuma.write_text(&mut settings, "0 0").is_err());

        SettingKey::LutFile.write_text(&mut settings, "/looks/warm.cube").expect("a full path");
        assert_eq!(SettingKey::LutFile.shown_value(&settings), "warm.cube");
        assert!(SettingKey::LutFile.write_text(&mut settings, "warm.cube").is_err());
        SettingKey::LutFile.write_text(&mut settings, NO_LIMIT).expect("no file");
        SettingKey::CurveLuma.reset(&mut settings);
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn keys_cannot_carry_anything_else_into_the_settings_of_the_desktop() {
        let mut settings = Settings::default();

        SettingKey::KeysScreenshot.write_text(&mut settings, "SUPER + SHIFT + S").expect("keys");
        for text in ["SUPER, S, exec, rm", "S\") hl.quit()", "S\nbind = x"] {
            assert!(SettingKey::KeysScreenshot.write_text(&mut settings, text).is_err(), "{text}");
        }
        assert_eq!(settings.shortcuts.screenshot, "SUPER + SHIFT + S");

        SettingKey::KeysScreenshot.write_text(&mut settings, NO_LIMIT).expect("no key");
        assert_eq!(SettingKey::KeysScreenshot.shown_value(&settings), "None");
    }

    #[test]
    fn one_key_turns_a_setting_on_and_off() {
        let mut settings = Settings::default();

        SettingKey::NeuralEnabled.write_text(&mut settings, "toggle").expect("the other way");
        assert!(!settings.neural.enabled);
        SettingKey::NeuralEnabled.write_text(&mut settings, "toggle").expect("and back");
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn an_order_is_typed_as_a_list_of_names() {
        let mut settings = Settings::default();

        SettingKey::Order.write_text(&mut settings, "denoise, upscale,neural").expect("known names");
        assert_eq!(
            SettingKey::Order.value_text(&settings),
            "denoise, restore, upscale, sharpness, color, neural, deband"
        );
        assert!(!SettingKey::Order.is_default(&settings));
        assert!(SettingKey::Order.write_text(&mut settings, "denoise,uspcale").is_err());

        SettingKey::Order.reset(&mut settings);
        assert_eq!(settings, Settings::default());
    }

    /// The panel and the settings file must agree on what is in range.
    #[test]
    fn the_ends_of_every_range_survive_the_check_of_the_file() {
        for key in SettingKey::ALL.iter().copied() {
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
