use std::sync::Arc;

use silmaril_platform::WindowInfo;
use silmaril_settings::Network;

use crate::domain::{session::SessionStatus, update::version::Version};

/// What happens on its own while the panel is open.
#[derive(Debug, Clone, PartialEq)]
pub enum Signal {
    /// The state of the running overlay, `None` when there is none.
    Session(Option<SessionStatus>),
    /// The overlay the panel launched is over, with what went wrong if something did.
    OverlayEnded(Option<String>),
    /// Something the user asked for could not be done.
    Failed(String),
    /// The windows open now.
    Windows(Vec<WindowInfo>),
    SettingsChanged,
    PresetsChanged,
    ImportCancelled,
    ModelImported(Vec<Network>),
    /// The full path of a look.
    LookChosen(String),
    /// How many bytes of the RTX Video package have arrived.
    RtxVideoProgress(u64),
    RtxVideoInstalled,
    RtxVideoFailed(String),
    /// The full path of a picture just written.
    PictureSaved(String),
    /// The names of those that can be chosen.
    GraphicsCards(Vec<String>),
    /// A newer release than this one, that the user has not dismissed.
    UpdateFound(Version),
    /// DLSS 5 can never run on this computer, and why.
    NeuralUnsupported(String),
    /// DLSS 5 runs, but nothing can steady it.
    NoOpticalFlow,
}

pub type Emit = Arc<dyn Fn(Signal) + Send + Sync>;
