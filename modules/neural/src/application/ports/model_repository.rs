use std::path::Path;

use silmaril_settings::Network;

use crate::application::error::NeuralResult;

pub trait ModelRepository: Send + Sync {
    /// Reads the networks out of an NVIDIA DLL and stores them. Takes seconds.
    fn import(&self, dll: &Path) -> NeuralResult<Vec<Network>>;
    fn imported(&self) -> Vec<Network>;
    /// Fails, with what to do, when the overlay would refuse the files of an imported network. Quick.
    fn check(&self, network: Network) -> NeuralResult<()>;
}
