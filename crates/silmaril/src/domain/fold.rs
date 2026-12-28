/// Settings of a step that few people need, kept folded together under a title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fold {
    ChangeParts,
    ChangeLimits,
    LaterPasses,
}

impl Fold {
    pub const ALL: [Self; 3] = [Self::ChangeParts, Self::ChangeLimits, Self::LaterPasses];

    pub fn title(self) -> &'static str {
        match self {
            Self::ChangeParts => "Parts of the change",
            Self::ChangeLimits => "Limits and protections",
            Self::LaterPasses => "Later passes",
        }
    }

    /// What it holds, in one line.
    pub fn hint(self) -> &'static str {
        match self {
            Self::ChangeParts => "How strong each part of what DLSS 5 changes is: light, color, shadows, detail.",
            Self::ChangeLimits => "Keeps DLSS 5 from going too far, everywhere or where it usually spoils the picture.",
            Self::LaterPasses => "When DLSS 5 runs several times, the next passes can have settings of their own.",
        }
    }
}
