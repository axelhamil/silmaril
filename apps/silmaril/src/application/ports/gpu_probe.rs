use crate::application::error::AppResult;

pub struct GpuReport {
    pub name: String,
    /// With its version.
    pub driver: String,
    pub neural_unavailable: Option<String>,
    pub has_optical_flow: bool,
}

pub trait GpuProbe: Send + Sync {
    /// The names of those that can be chosen.
    fn cards(&self) -> Vec<String>;
    /// The one named `card`, or the fastest when it is empty.
    fn probe(&self, card: &str) -> AppResult<GpuReport>;
}
