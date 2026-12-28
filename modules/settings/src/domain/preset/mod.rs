pub mod book;

use std::fmt;

use crate::domain::{
    catalog::choice::ChoiceOption,
    chain::cost::Cost,
    settings::{Color, Detail, Network, Neural, Repeat, Settings, change::Change, source_height::SourceHeight},
};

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

    /// Another name close to this one, the `count`th tried.
    pub fn variant(&self, count: usize) -> Self {
        Self(if count == 1 { format!("{self} (mine)") } else { format!("{self} (mine {count})") })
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
    /// to the computer (graphics card, search for new versions, keys) stays as it is.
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
        check_updates: current.check_updates,
        shortcuts: current.shortcuts.clone(),
        ..settings
    }
}

/// Where a built-in preset is found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetGroup {
    Everyday,
    Services,
    Content,
    Limits,
}

impl PresetGroup {
    pub const ALL: [Self; 4] = [Self::Everyday, Self::Services, Self::Content, Self::Limits];

    pub fn title(self) -> &'static str {
        match self {
            Self::Everyday => "Everyday",
            Self::Services => "Where you watch",
            Self::Content => "What you watch",
            Self::Limits => "What your graphics card can hold",
        }
    }
}

/// A preset shipped with the application, in the default order of the steps. It keeps the frame limit, the output size and the quality
/// of RTX Video, which depend on the machine, and the height and levels of the video. Everything else is its own. Only
/// Old CGI raises a lower height to 1080, where it was tuned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuiltIn {
    Natural,
    YouTube,
    Twitch,
    Netflix,
    PrimeVideo,
    DisneyPlus,
    Cinema,
    Sharp,
    Animation,
    OldCgi,
    OldVideo,
    Maximum,
    Performance,
}

impl BuiltIn {
    pub const ALL: [Self; 13] = [
        Self::Natural,
        Self::YouTube,
        Self::Twitch,
        Self::Netflix,
        Self::PrimeVideo,
        Self::DisneyPlus,
        Self::Cinema,
        Self::Sharp,
        Self::Animation,
        Self::OldCgi,
        Self::OldVideo,
        Self::Maximum,
        Self::Performance,
    ];

    pub fn named(name: &str) -> Option<Self> {
        let name = name.to_lowercase();

        Self::ALL.into_iter().find(|preset| preset.words().name == name)
    }

    pub fn group(self) -> PresetGroup {
        match self {
            Self::Natural => PresetGroup::Everyday,
            Self::YouTube | Self::Twitch | Self::Netflix | Self::PrimeVideo | Self::DisneyPlus => PresetGroup::Services,
            Self::Cinema | Self::Sharp | Self::Animation | Self::OldCgi | Self::OldVideo => PresetGroup::Content,
            Self::Maximum | Self::Performance => PresetGroup::Limits,
        }
    }

    pub fn words(self) -> ChoiceOption {
        let words = |name, label, summary, detail| ChoiceOption {
            name,
            label,
            summary,
            detail,
            cost: None,
            recommended: self == Self::Natural,
        };

        match self {
            Self::Natural => words(
                "natural",
                "Natural",
                "Best for most videos",
                "Cleaner detail and light, with the colors of the video. Start here.",
            ),
            Self::YouTube => words(
                "youtube",
                "YouTube",
                "Compressed, often a face",
                "More detail, natural skin, fewer stripes. Fast enough for 60 frames per second.",
            ),
            Self::Twitch => words(
                "twitch",
                "Twitch",
                "Live: games, text, motion",
                "Steady detail in motion, smooth game edges and blocks held back. Fast enough for 60 frames per second.",
            ),
            Self::Netflix => words(
                "netflix",
                "Netflix",
                "Clean films, dark scenes",
                "The Full network, which keeps the bright areas of the film, with lighter shadows and no stripes in the dark.",
            ),
            Self::PrimeVideo => words(
                "prime video",
                "Prime Video",
                "Low definition on Linux",
                "Rebuilds a small picture gently, so that faces stay right, and hides stripes and blocks.",
            ),
            Self::DisneyPlus => words(
                "disney+",
                "Disney+",
                "Bright films, animation",
                "Smooth skin and flat areas, firm lines and livelier colors, from 480 to 720 lines.",
            ),
            Self::Cinema => words(
                "cinema",
                "Cinema",
                "Best for the mood of a film",
                "The Full network at work on light: deep relief, warm tones, bright areas kept, and a little grain.",
            ),
            Self::Sharp => words(
                "sharp",
                "Sharp",
                "Best for sport and gameplay",
                "A strong effect, very crisp edges and livelier colors.",
            ),
            Self::Animation => words(
                "animation",
                "Animation",
                "Best for cartoons and anime",
                "Firm lines and smooth flat areas. DLSS 5 stays light and leaves the drawing its light.",
            ),
            Self::OldCgi => words(
                "old cgi",
                "Old CGI",
                "Best for early 2000s effects",
                "The Full network at 130%, very sharp. It raises a lower video height to 1080p.",
            ),
            Self::OldVideo => words(
                "old video",
                "Old video",
                "Best for low quality uploads",
                "Rebuilds detail, hides the stripes of compression, and brings colors back.",
            ),
            Self::Maximum => words(
                "maximum",
                "Maximum",
                "The strongest, for 24 fps",
                "The Full network twice, for films on a fast graphics card. Too slow for 60 frames per second.",
            ),
            Self::Performance => words(
                "performance",
                "Performance",
                "Best for a modest GPU",
                "DLSS 5 works at half the size, more than twice as fast, and the result is sharpened more.",
            ),
        }
    }

    /// DLSS 5 makes the difference between presets: the upscaler is the same in all of them.
    pub fn cost(self) -> Cost {
        Cost::of_neural(&self.settings().neural)
    }

    pub fn applied_to(self, current: &Settings) -> Settings {
        let source_height = match self {
            Self::OldCgi => current.source_height.at_least(1080),
            // What Old CGI added to it.
            _ if current.source_height.is_automatic() => SourceHeight::Auto,
            _ => current.source_height,
        };
        let settings = Settings {
            source_height,
            source_range: current.source_range,
            frame_limit: current.frame_limit,
            output_size: current.output_size,
            rtx_video_quality: current.rtx_video_quality,
            ..self.settings()
        };

        with_moment_of(settings, current)
    }

    /// Tuned on frames of films and streams enlarged to 4K. `darken` under 1 is what keeps the bright areas of the
    /// video, that DLSS 5 darkens, while its relief stays.
    fn settings(self) -> Settings {
        let full = Neural { network: Network::Full, ..Neural::default() };
        let darkened = |darken| Change { darken, ..Change::default() };

        match self {
            Self::Natural => Settings::default(),
            Self::YouTube => Settings {
                neural: Neural { intensity: 1.2, skin_texture: 0.6, ..Neural::default() },
                change: darkened(0.7),
                detail: Detail { sharpness: 0.45, deband: 0.3, ..Detail::default() },
                color: Color { contrast: 0.04, vibrance: 0.1, ..Color::default() },
                ..Settings::default()
            },
            Self::Twitch => Settings {
                neural: Neural { intensity: 1.1, skin_texture: 0.7, stability: 1.0, ..Neural::default() },
                change: darkened(0.7),
                detail: Detail { sharpness: 0.4, deband: 0.5, edge_smoothing: 0.4, ..Detail::default() },
                color: Color { contrast: 0.04, vibrance: 0.1, ..Color::default() },
                ..Settings::default()
            },
            Self::Netflix => Settings {
                neural: Neural { intensity: 1.2, skin_texture: 0.8, ..full },
                change: darkened(0.5),
                detail: Detail { deband: 0.5, ..Detail::default() },
                color: Color { shadows: 0.08, ..Color::default() },
                ..Settings::default()
            },
            Self::PrimeVideo => Settings {
                neural: Neural { intensity: 1.1, texture: 0.8, skin_texture: 0.4, ..full },
                change: darkened(0.5),
                detail: Detail { sharpness: 0.5, deband: 0.7, grain: 0.05, ..Detail::default() },
                color: Color { shadows: 0.05, ..Color::default() },
                ..Settings::default()
            },
            Self::DisneyPlus => Settings {
                neural: Neural { intensity: 1.2, skin_texture: 0.4, ..full },
                change: darkened(0.5),
                detail: Detail { sharpness: 0.45, deband: 0.6, ..Detail::default() },
                color: Color { vibrance: 0.12, ..Color::default() },
                ..Settings::default()
            },
            Self::Cinema => Settings {
                neural: Neural { intensity: 1.3, skin_texture: 0.7, keep_colors: 0.8, ..full },
                change: Change { lighten: 1.1, ..darkened(0.5) },
                detail: Detail { sharpness: 0.25, deband: 0.4, grain: 0.15, ..Detail::default() },
                color: Color { contrast: 0.1, saturation: -0.05, warmth: 0.1, ..Color::default() },
                ..Settings::default()
            },
            Self::Sharp => Settings {
                neural: Neural { intensity: 1.4, ..Neural::default() },
                change: darkened(0.8),
                detail: Detail { sharpness: 0.8, ..Detail::default() },
                color: Color { contrast: 0.07, vibrance: 0.12, ..Color::default() },
                ..Settings::default()
            },
            Self::Animation => Settings {
                neural: Neural { intensity: 0.4, light: 0.0, texture: 0.5, ..Neural::default() },
                detail: Detail { sharpness: 0.6, deband: 0.5, ..Detail::default() },
                color: Color { vibrance: 0.1, ..Color::default() },
                ..Settings::default()
            },
            Self::OldCgi => Settings {
                neural: Neural { intensity: 1.3, work_scale: 0.67, ..full },
                change: darkened(0.8),
                detail: Detail { sharpness: 1.0, ..Detail::default() },
                ..Settings::default()
            },
            Self::OldVideo => Settings {
                neural: Neural { intensity: 1.15, skin_texture: 0.6, ..full },
                change: darkened(0.6),
                detail: Detail { sharpness: 0.4, deband: 0.8, grain: 0.08, ..Detail::default() },
                color: Color { contrast: 0.06, vibrance: 0.18, ..Color::default() },
                ..Settings::default()
            },
            Self::Maximum => Settings {
                neural: Neural { intensity: 1.3, passes: 2, skin_texture: 0.8, ..full },
                // The second pass adds detail, and leaves light and skin as the first one made them.
                repeat: Repeat { custom: true, light: 0.0, skin_texture: 0.0, ..Repeat::default() },
                change: darkened(0.5),
                detail: Detail { sharpness: 0.6, deband: 0.4, ..Detail::default() },
                color: Color { contrast: 0.05, vibrance: 0.08, ..Color::default() },
                ..Settings::default()
            },
            Self::Performance => Settings {
                neural: Neural { intensity: 1.1, work_scale: 0.5, ..Neural::default() },
                change: darkened(0.8),
                detail: Detail { sharpness: 0.55, ..Detail::default() },
                ..Settings::default()
            },
        }
    }
}
