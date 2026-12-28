use std::fmt;

use silmaril_settings::{Color, Detail, Network, Neural, Order, Settings, SourceHeight, Upscaler};

use super::{choice::ChoiceOption, cost::Cost};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PresetError {
    #[error("a preset needs a name")]
    EmptyName,
    #[error("a preset name has at most {} characters", PresetName::MAX_LENGTH)]
    NameTooLong,
    #[error("a preset name cannot contain line breaks or control characters")]
    InvalidName,
    #[error("\"{0}\" is a built-in preset: pick another name")]
    BuiltIn(PresetName),
    #[error("\"{0}\" is a word of the command line: pick another name")]
    Reserved(PresetName),
    #[error("a preset named \"{0}\" already exists")]
    NameTaken(PresetName),
    #[error("no preset is named \"{0}\"")]
    NotFound(PresetName),
}

/// The preset before or after the current one, all of them in a circle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Neighbor {
    Next,
    Previous,
}

impl Neighbor {
    pub fn named(text: &str) -> Option<Self> {
        match text.trim().to_lowercase().as_str() {
            "next" => Some(Self::Next),
            "previous" => Some(Self::Previous),
            _ => None,
        }
    }
}

/// Two names that only differ by case are the same name.
#[derive(Debug, Clone)]
pub struct PresetName(String);

impl PresetName {
    const MAX_LENGTH: usize = 40;

    pub fn parse(text: &str) -> Result<Self, PresetError> {
        let name = text.trim();

        if name.is_empty() {
            return Err(PresetError::EmptyName);
        }
        if name.chars().count() > Self::MAX_LENGTH {
            return Err(PresetError::NameTooLong);
        }
        if name.chars().any(char::is_control) {
            return Err(PresetError::InvalidName);
        }

        Ok(Self(name.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl PartialEq for PresetName {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_lowercase() == other.0.to_lowercase()
    }
}

impl Eq for PresetName {}

impl fmt::Display for PresetName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Settings saved by the user under a name.
#[derive(Debug, Clone, PartialEq)]
pub struct Preset {
    pub name: PresetName,
    pub settings: Settings,
}

impl Preset {
    /// The current settings with this preset on top. What belongs to the moment (on or off, comparison, statistics) or
    /// to the computer (graphics card, keys) stays as it is.
    pub fn applied_to(&self, current: &Settings) -> Settings {
        with_moment_of(self.settings.clone(), current)
    }
}

/// These settings, with what belongs to the moment and to the computer taken from `current`.
pub fn with_moment_of(settings: Settings, current: &Settings) -> Settings {
    Settings {
        enabled: current.enabled,
        compare: current.compare.clone(),
        show_stats: current.show_stats,
        graphics_card: current.graphics_card.clone(),
        shortcuts: current.shortcuts.clone(),
        ..settings
    }
}

/// A look shipped with the application, in the default order. It keeps the frame limit and the output size, which depend
/// on the machine, and the video height, which depends on the video. Only Old CGI raises a lower height to 1080, where its look was tuned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltIn {
    Natural,
    Sharp,
    Cinema,
    Animation,
    OldCgi,
    OldVideo,
    Performance,
}

impl BuiltIn {
    pub const ALL: [Self; 7] =
        [Self::Natural, Self::Sharp, Self::Cinema, Self::Animation, Self::OldCgi, Self::OldVideo, Self::Performance];

    pub fn named(name: &str) -> Option<Self> {
        let name = name.to_lowercase();

        Self::ALL.into_iter().find(|preset| preset.words().name == name)
    }

    pub fn words(self) -> ChoiceOption {
        match self {
            Self::Natural => ChoiceOption {
                name: "natural",
                label: "Natural",
                summary: "Best for most videos",
                detail: "Cleaner detail and light, with the colors of the video. Start here.",
                cost: None,
                recommended: true,
            },
            Self::Sharp => ChoiceOption {
                name: "sharp",
                label: "Sharp",
                summary: "Best for sport and gameplay",
                detail: "A stronger effect, crisper edges and slightly livelier colors.",
                cost: None,
                recommended: false,
            },
            Self::Cinema => ChoiceOption {
                name: "cinema",
                label: "Cinema",
                summary: "Best for films and series",
                detail: "The Full network, held back to keep the light of the film, with warm tones and a little grain.",
                cost: None,
                recommended: false,
            },
            Self::Animation => ChoiceOption {
                name: "animation",
                label: "Animation",
                summary: "Best for cartoons and anime",
                detail: "A light touch of DLSS 5, crisp lines and smooth flat areas.",
                cost: None,
                recommended: false,
            },
            Self::OldCgi => ChoiceOption {
                name: "old cgi",
                label: "Old CGI",
                summary: "Best for early 2000s effects",
                detail: "The Full network at full strength, very sharp. It raises a lower video height to 1080p.",
                cost: None,
                recommended: false,
            },
            Self::OldVideo => ChoiceOption {
                name: "old video",
                label: "Old video",
                summary: "Best for low quality uploads",
                detail: "Rebuilds detail, and hides the stripes left by compression.",
                cost: None,
                recommended: false,
            },
            Self::Performance => ChoiceOption {
                name: "performance",
                label: "Performance",
                summary: "Best for a modest GPU",
                detail: "DLSS 5 works at half the size, more than twice as fast, and the result is sharpened more.",
                cost: None,
                recommended: false,
            },
        }
    }

    /// DLSS 5 makes the difference between presets: the upscaler is the same in all of them.
    pub fn cost(self) -> Cost {
        Cost::of_neural(&self.look().0)
    }

    pub fn applied_to(self, current: &Settings) -> Settings {
        let (neural, detail, color) = self.look();

        let source_height = match self {
            Self::OldCgi => current.source_height.at_least(1080),
            // What Old CGI added to it.
            _ if current.source_height.is_automatic() => SourceHeight::Auto,
            _ => current.source_height,
        };

        Settings {
            source_height,
            order: Order::default(),
            upscaler: Upscaler::RtxVideo,
            neural,
            detail,
            color,
            ..current.clone()
        }
    }

    fn look(self) -> (Neural, Detail, Color) {
        match self {
            Self::Natural => (Neural::default(), Detail::default(), Color::default()),
            Self::Sharp => (
                Neural { intensity: 0.85, ..Neural::default() },
                Detail { sharpness: 0.9, ..Detail::default() },
                Color { contrast: 0.05, vibrance: 0.1, ..Color::default() },
            ),
            Self::Cinema => (
                Neural { network: Network::Full, intensity: 0.6, light: 0.0, keep_colors: 0.8, ..Neural::default() },
                Detail { sharpness: 0.4, deband: 0.4, grain: 0.15, ..Detail::default() },
                Color { contrast: 0.08, saturation: -0.05, warmth: 0.08, shadows: -0.05, ..Color::default() },
            ),
            Self::Animation => (
                Neural { intensity: 0.3, ..Neural::default() },
                Detail { sharpness: 0.6, deband: 0.5, ..Detail::default() },
                Color::default(),
            ),
            Self::OldCgi => (
                Neural { network: Network::Full, intensity: 1.0, work_scale: 0.67, ..Neural::default() },
                Detail { sharpness: 1.0, ..Detail::default() },
                Color::default(),
            ),
            Self::Performance => (
                Neural { work_scale: 0.5, ..Neural::default() },
                Detail { sharpness: 0.7, ..Detail::default() },
                Color::default(),
            ),
            Self::OldVideo => (
                Neural { intensity: 0.9, ..Neural::default() },
                Detail { sharpness: 0.5, deband: 0.6, grain: 0.05, ..Detail::default() },
                Color { contrast: 0.05, vibrance: 0.15, ..Color::default() },
            ),
        }
    }
}
