/// Settings of a step that few people need, kept folded together under a title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fold {
    Machine,
    Motion,
    ChangeParts,
    LaterPasses,
    LightParts,
    Hues,
    Curves,
    MixerHues,
    MixerSaturations,
    MixerLights,
    Wheels,
    Primaries,
    LookFile,
    GrainParts,
}

impl Fold {
    pub const ALL: [Self; 14] = [
        Self::Machine,
        Self::Motion,
        Self::ChangeParts,
        Self::LaterPasses,
        Self::LightParts,
        Self::Hues,
        Self::Curves,
        Self::MixerHues,
        Self::MixerSaturations,
        Self::MixerLights,
        Self::Wheels,
        Self::Primaries,
        Self::LookFile,
        Self::GrainParts,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Machine => "This computer",
            Self::Motion => "Motion",
            Self::ChangeParts => "What DLSS 5 adds",
            Self::LaterPasses => "Later passes",
            Self::LightParts => "Light, part by part",
            Self::Hues => "Tint and hue",
            Self::Curves => "Curves",
            Self::MixerHues => "Hue of each color",
            Self::MixerSaturations => "Saturation of each color",
            Self::MixerLights => "Light of each color",
            Self::Wheels => "Color wheels",
            Self::Primaries => "Primary colors",
            Self::LookFile => "Look from a file",
            Self::GrainParts => "Shape of the grain",
        }
    }

    /// What it holds, in one line.
    pub fn hint(self) -> &'static str {
        match self {
            Self::Machine => "Which graphics card does the work, and whether new versions are looked for.",
            Self::Motion => "How the stability method follows what moves and what changes.",
            Self::ChangeParts => "How strong it is where it lightens, where it darkens, and on the colors.",
            Self::LaterPasses => "When DLSS 5 runs several times, the next passes can have settings of their own.",
            Self::LightParts => "Exposure, whites and blacks.",
            Self::Hues => "For a video whose colors are all wrong.",
            Self::Curves => "Lighter or darker, for each level of light.",
            Self::MixerHues => "Turns one color and leaves the others.",
            Self::MixerSaturations => "Strengthens or fades one color and leaves the others.",
            Self::MixerLights => "Lightens or darkens one color and leaves the others.",
            Self::Wheels => "Adds a color to the shadows, the mid tones, the highlights or everything.",
            Self::Primaries => "Changes what red, green and blue are, in the whole picture.",
            Self::LookFile => "A .cube file made by a film or photo tool.",
            Self::GrainParts => "Its size and its color.",
        }
    }
}
