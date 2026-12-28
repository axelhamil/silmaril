use serde::{Deserialize, Serialize};
use silmaril_settings::{Section, Step};

/// Where the time of a step goes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StepTime {
    /// In milliseconds.
    Own(f32),
    /// Done on the way by the last pass, whose time holds it.
    WithOutput,
}

/// Time of the source, of each step and of the output in the last frame, engines included.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct StepTimes {
    pub source_ms: f32,
    pub steps: Vec<(Step, StepTime)>,
    pub output_ms: f32,
}

impl StepTimes {
    pub fn of(&self, section: Section) -> StepTime {
        match (section, section.step()) {
            (_, Some(step)) => {
                let found = self.steps.iter().find(|(other, _)| *other == step);
                found.map_or(StepTime::Own(0.0), |(_, time)| *time)
            }
            (Section::Source, _) => StepTime::Own(self.source_ms),
            _ => StepTime::Own(self.output_ms),
        }
    }
}
