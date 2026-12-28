use silmaril_settings::Network;

/// The user brought their copy of the model: these networks are ready.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelImported {
    pub networks: Vec<Network>,
}
