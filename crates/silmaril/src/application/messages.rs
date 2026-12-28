//! What a process can ask of the running overlay, one JSON value per line.

use serde::{Deserialize, Serialize};
use silmaril_settings::Settings;

use crate::domain::session::SessionStatus;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Request {
    Apply(Box<Settings>),
    ReloadModels,
    Status,
    /// Answers with the status now, then again after every change, until one side leaves.
    Watch,
    Stop,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reply {
    Done,
    Status(SessionStatus),
    Refused(String),
}
