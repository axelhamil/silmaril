use serde::{Deserialize, Serialize};
use silmaril_settings::{Block, Upscaler};

use super::step::Step;

/// The window to enhance.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum WindowChoice {
    #[default]
    Focused,
    /// First window whose application or title contains the text.
    Matching(String),
}

impl WindowChoice {
    pub fn from_text(text: Option<&str>) -> Self {
        match text.map(str::trim) {
            None | Some("") => Self::Focused,
            Some(text) => Self::Matching(text.to_owned()),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    /// Opening the window and the GPU.
    #[default]
    Starting,
    Running,
    /// The enhanced window is covered or not on screen: the overlay is transparent.
    Hidden,
}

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

/// What a running overlay says about itself.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct SessionStatus {
    pub phase: Phase,
    pub window: String,
    /// Frames of the video enhanced per second.
    pub fps: f32,
    pub neural_ms: f32,
    pub total_ms: f32,
    pub source: (u32, u32),
    pub output: (u32, u32),
    /// Height found for the video, as its player names it. `None` until it is sure, or when the settings give one.
    #[serde(default)]
    pub video_height: Option<u32>,
    /// Why the neural pass the settings ask for does not run.
    pub neural_off: Option<String>,
    /// The network is being prepared, which takes seconds.
    #[serde(default)]
    pub is_neural_loading: bool,
    /// Why the upscaler the settings ask for does not run. FSR 1 stands in.
    #[serde(default)]
    pub upscaler_off: Option<String>,
    /// Why the look of the settings is not applied.
    #[serde(default)]
    pub look_off: Option<String>,
    /// `None` when the graphics card cannot measure them.
    #[serde(default)]
    pub times: Option<StepTimes>,
}

impl SessionStatus {
    /// Why FSR 1 stands in for `chosen`, when it does. The status may be older than the choice.
    pub fn upscaler_problem(&self, chosen: Upscaler) -> Option<&str> {
        let can_be_replaced = matches!(chosen, Upscaler::RtxVideo | Upscaler::Anime4k);

        self.upscaler_off.as_deref().filter(|_| can_be_replaced)
    }
}
