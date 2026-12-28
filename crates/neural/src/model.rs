//! The model: where it lives on disk and how it is read out of `nvngx_dlssnr.dll`.

use std::path::{Path, PathBuf};

pub use silmaril_settings::Network;

/// An imported model on disk.
#[derive(Clone, Debug)]
pub struct Model {
    pub network: Network,
    pub directory: PathBuf,
}

/// Parses the networks out of `dll` and writes each under `destination`, one directory per network. The DLL is read
/// as data and never executed. Returns what it found.
pub fn import(_dll: &Path, _destination: &Path) -> anyhow::Result<Vec<Model>> {
    anyhow::bail!("not implemented")
}

/// Finds an imported network under `root`, the `destination` of a previous [`import`].
pub fn find(_root: &Path, _network: Network) -> Option<Model> {
    None
}
