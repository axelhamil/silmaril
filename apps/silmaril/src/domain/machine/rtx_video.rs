use super::OptionObstacle;

/// NVIDIA's package for RTX Video.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RtxVideoPackage {
    /// It has no use on this system.
    Unsupported,
    #[default]
    Missing,
    Installed,
}

impl RtxVideoPackage {
    pub fn obstacle(self) -> Option<OptionObstacle> {
        match self {
            Self::Installed => None,
            Self::Missing => Some(OptionObstacle {
                short: "Not installed yet",
                detail: "RTX Video needs a package from NVIDIA. Install it from the status card, at the top of the panel.",
            }),
            Self::Unsupported => Some(OptionObstacle {
                short: "Not on this computer",
                detail: "RTX Video needs Linux and an NVIDIA RTX card.",
            }),
        }
    }
}
