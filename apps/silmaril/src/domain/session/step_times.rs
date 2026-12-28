use serde::{Deserialize, Serialize};
use silmaril_settings::{Block, Step};

/// Where the time of a block goes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StepTime {
    /// In milliseconds.
    Own(f32),
    /// Done on the way by the last pass, whose time holds it.
    WithOutput,
}

/// Time of each step of the last frame, engines included.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct StepTimes {
    pub source_ms: f32,
    pub blocks: Vec<(Block, StepTime)>,
    pub output_ms: f32,
}

impl StepTimes {
    pub fn of(&self, step: Step) -> StepTime {
        match (step, step.block()) {
            (_, Some(block)) => {
                let found = self.blocks.iter().find(|(other, _)| *other == block);
                found.map_or(StepTime::Own(0.0), |(_, time)| *time)
            }
            (Step::Source, _) => StepTime::Own(self.source_ms),
            _ => StepTime::Own(self.output_ms),
        }
    }
}
