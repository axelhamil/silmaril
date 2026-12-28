use silmaril_settings::Network;

/// Where DLSS 5 stands, from what prevents it for good to what works.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NeuralStanding {
    Unsupported(String),
    NoModel,
    SwitchedOff,
    /// The chosen network is not in the imported model. Holds one that is.
    MissingNetwork(Network),
    /// It was asked for and does not run.
    Stopped(String),
    Loading,
    Running,
    /// Nothing prevents it from running.
    Ready,
}

impl NeuralStanding {
    /// What prevents DLSS 5 from running, in a few words.
    pub fn obstacle(&self) -> Option<&'static str> {
        match self {
            Self::Unsupported(_) => Some("Not on this computer"),
            Self::NoModel => Some("Import the model first"),
            Self::MissingNetwork(_) => Some("This network is not in your model"),
            Self::Stopped(_) => Some("Stopped"),
            Self::SwitchedOff | Self::Loading | Self::Running | Self::Ready => None,
        }
    }
}
