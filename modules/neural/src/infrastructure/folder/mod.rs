//! The model: where it lives on disk and how it is read out of `nvngx_dlssnr.dll`.

pub mod model_folder;
mod store;

use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, ensure};
pub use silmaril_settings::Network;

use super::dll::{resources::Resources, weights::Weights};
use crate::domain::shape;

/// Far above any release of the DLL. Keeps a wrong pick, such as a disk image, from filling the memory.
const MAX_DLL_BYTES: u64 = 2 << 30;

const NETWORKS: [Source; 2] = [
    Source { network: Network::Small, resource: "WEIGHTS_CC_SMALL_FP8", magic: 0x06c9_dfdf },
    Source { network: Network::Full, resource: "WEIGHTS_HT", magic: 0x08cd_a732 },
];

/// Where the DLL keeps a network.
struct Source {
    network: Network,
    resource: &'static str,
    magic: u32,
}

/// An imported model on disk.
#[derive(Clone, Debug)]
pub struct Model {
    pub network: Network,
    pub directory: PathBuf,
}

impl Model {
    /// Refuses files that are cut, or that the engine would read past the end of. Reads the manifest and no weight: quick
    /// enough for a status.
    pub fn check(&self) -> anyhow::Result<()> {
        store::read_manifest(&self.directory)
            .and_then(|manifest| {
                store::check_length(&self.directory, &manifest)?;
                shape::check(self.network, manifest.block_count(), manifest.lengths())
            })
            .context("the imported model is damaged, import nvngx_dlssnr.dll again")
    }
}

/// Parses the networks out of `dll` and writes each under `destination`, one directory per network. The DLL is read
/// as data and never executed. Returns what it found.
///
/// Nothing is written unless every network found is sound, and a network only appears under its final name once whole.
pub fn import(dll: &Path, destination: &Path) -> anyhow::Result<Vec<Model>> {
    let bytes = read_dll(dll)?;
    let networks = parse(&bytes)
        .and_then(|networks| check_shapes(&networks).map(|()| networks))
        .with_context(|| format!("cannot import {}", dll.display()))?;

    write(&networks, destination)
}

fn check_shapes(networks: &[(Network, Weights<'_>)]) -> anyhow::Result<()> {
    for (network, weights) in networks {
        let lengths = weights.tensors.iter().map(|tensor| (tensor.name, tensor.data.len()));
        shape::check(*network, usize::try_from(weights.block_count())?, lengths)
            .with_context(|| format!("the {} network was altered", directory_name(*network)))?;
    }
    Ok(())
}

fn write(networks: &[(Network, Weights<'_>)], destination: &Path) -> anyhow::Result<Vec<Model>> {
    networks
        .iter()
        .map(|(network, weights)| {
            let directory = destination.join(directory_name(*network));
            store::write(weights, &directory).with_context(|| format!("cannot write {}", directory.display()))?;
            Ok(Model { network: *network, directory })
        })
        .collect()
}

/// Finds an imported network under `root`, the `destination` of a previous [`import`].
pub fn find(root: &Path, network: Network) -> Option<Model> {
    let directory = root.join(directory_name(network));
    store::is_complete(&directory).then_some(Model { network, directory })
}

/// Every imported network under `root`.
pub fn find_all(root: &Path) -> Vec<Model> {
    NETWORKS.iter().filter_map(|source| find(root, source.network)).collect()
}

fn directory_name(network: Network) -> &'static str {
    match network {
        Network::Small => "small",
        Network::Full => "full",
    }
}

fn read_dll(dll: &Path) -> anyhow::Result<Vec<u8>> {
    let unreadable = || format!("cannot read {}", dll.display());
    let metadata = fs::metadata(dll).with_context(unreadable)?;
    ensure!(metadata.is_file(), "{} is not a file", dll.display());
    ensure!(metadata.len() <= MAX_DLL_BYTES, "{} is too large to be nvngx_dlssnr.dll", dll.display());

    fs::read(dll).with_context(unreadable)
}

fn parse(dll: &[u8]) -> anyhow::Result<Vec<(Network, Weights<'_>)>> {
    let resources = Resources::parse(dll)?;
    let mut networks = Vec::new();

    for source in &NETWORKS {
        let Some(data) = resources.raw_data(source.resource)? else { continue };
        let weights =
            Weights::parse(data, source.magic).with_context(|| format!("resource {} is damaged", source.resource))?;
        networks.push((source.network, weights));
    }

    ensure!(!networks.is_empty(), "it holds no DLSS 5 network, so it is not nvngx_dlssnr.dll");
    Ok(networks)
}

#[cfg(test)]
mod tests;
