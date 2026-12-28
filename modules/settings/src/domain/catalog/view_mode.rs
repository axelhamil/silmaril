use crate::domain::settings::Settings;

/// What is looked at while the overlay runs. Two settings make it, which would contradict each other if shown apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Result,
    BeforeAndAfter,
    Original,
}

impl ViewMode {
    pub const ALL: [Self; 3] = [Self::Result, Self::BeforeAndAfter, Self::Original];

    pub fn label(self) -> &'static str {
        match self {
            Self::Result => "Result",
            Self::BeforeAndAfter => "Before and after",
            Self::Original => "Original",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Result => "Shows the enhanced video.",
            Self::BeforeAndAfter => {
                "Shows the original on the left and the result on the right, with a line you can move."
            }
            Self::Original => "Shows the video untouched, without stopping. Handy for a quick look.",
        }
    }

    pub fn of(settings: &Settings) -> Self {
        match (settings.enabled, settings.compare.enabled) {
            (false, _) => Self::Original,
            (true, true) => Self::BeforeAndAfter,
            (true, false) => Self::Result,
        }
    }

    pub fn apply(self, settings: &mut Settings) {
        settings.enabled = self != Self::Original;
        settings.compare.enabled = self == Self::BeforeAndAfter;
    }
}
