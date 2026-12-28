/// Settings of a step that few people need, kept folded together under a title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fold {
    Edges,
    Machine,
    Motion,
    ChangeParts,
    ChangeLimits,
    LaterPasses,
    LocalContrast,
    LightParts,
    Hues,
    Curves,
    MixerHues,
    MixerSaturations,
    MixerLights,
    Gray,
    Wheels,
    Primaries,
    LookFile,
    GrainParts,
}

impl Fold {
    pub const ALL: [Self; 18] = [
        Self::Machine,
        Self::Edges,
        Self::Motion,
        Self::ChangeParts,
        Self::ChangeLimits,
        Self::LaterPasses,
        Self::LocalContrast,
        Self::LightParts,
        Self::Hues,
        Self::Curves,
        Self::MixerHues,
        Self::MixerSaturations,
        Self::MixerLights,
        Self::Gray,
        Self::Wheels,
        Self::Primaries,
        Self::LookFile,
        Self::GrainParts,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Edges => "Edges of games",
            Self::Machine => "This computer",
            Self::Motion => "Motion",
            Self::ChangeParts => "Parts of the change",
            Self::ChangeLimits => "Limits and protections",
            Self::LaterPasses => "Later passes",
            Self::LocalContrast => "Local contrast",
            Self::LightParts => "Light, part by part",
            Self::Hues => "Tint and hue",
            Self::Curves => "Curves",
            Self::MixerHues => "Hue of each color",
            Self::MixerSaturations => "Saturation of each color",
            Self::MixerLights => "Light of each color",
            Self::Gray => "Black and white",
            Self::Wheels => "Color wheels",
            Self::Primaries => "Primary colors",
            Self::LookFile => "Look from a file",
            Self::GrainParts => "Shape of the grain",
        }
    }

    /// What it holds, in one line.
    pub fn hint(self) -> &'static str {
        match self {
            Self::Edges => "For the stairs that games and old CGI draw along slanted lines.",
            Self::Machine => "Which graphics card does the work, for a computer that has several.",
            Self::Motion => "How Stability follows what moves.",
            Self::ChangeParts => "How strong each part of what DLSS 5 changes is: light, color, shadows, detail.",
            Self::ChangeLimits => "Keeps DLSS 5 from going too far, everywhere or where it usually spoils the picture.",
            Self::LaterPasses => "When DLSS 5 runs several times, the next passes can have settings of their own.",
            Self::LocalContrast => "Relief and haze, against what is around each point.",
            Self::LightParts => "Exposure, the ends of the light, and 4 ranges between them.",
            Self::Hues => "For a video whose colors are all wrong.",
            Self::Curves => "What comes out for each light that goes in.",
            Self::MixerHues => "Turns one color and leaves the others.",
            Self::MixerSaturations => "Strengthens or fades one color and leaves the others.",
            Self::MixerLights => "Lightens or darkens one color and leaves the others.",
            Self::Gray => "A picture without colors, and how light each one becomes.",
            Self::Wheels => "Adds a color to the shadows, the mid tones, the highlights or everything.",
            Self::Primaries => "Changes what red, green and blue are, in the whole picture.",
            Self::LookFile => "A .cube file made by a film or photo tool.",
            Self::GrainParts => "Its size and its color.",
        }
    }
}
