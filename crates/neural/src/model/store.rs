//! An imported network on disk: `manifest.json`, and the tensors end to end in `model/s.bin`.

use std::{
    ffi::OsStr,
    fmt::Write as _,
    fs::{self, File},
    io::{self, BufWriter, Write as _},
    path::{Path, PathBuf},
};

use super::weights::{Tensor, Weights};

/// The engine reads tensors from offsets aligned to this.
const ALIGNMENT: usize = 16;
const MANIFEST: &str = "manifest.json";
const BLOB: &str = "model/s.bin";

pub fn is_complete(directory: &Path) -> bool {
    directory.join(MANIFEST).is_file() && directory.join(BLOB).is_file()
}

/// Writes next to `directory`, then renames, so that an interrupted import never leaves half a network there.
pub fn write(weights: &Weights<'_>, directory: &Path) -> io::Result<()> {
    let staging = sibling(directory, "partial");
    let previous = sibling(directory, "previous");
    remove(&staging)?;
    remove(&previous)?;

    if let Err(error) = write_files(weights, &staging) {
        // The first error is the one worth reporting.
        let _ = remove(&staging);
        return Err(error);
    }

    if directory.exists() {
        fs::rename(directory, &previous)?;
    }
    fs::rename(&staging, directory)?;
    remove(&previous)
}

fn sibling(directory: &Path, role: &str) -> PathBuf {
    let name = directory.file_name().unwrap_or(OsStr::new("model")).to_string_lossy();
    directory.with_file_name(format!(".{name}.{role}"))
}

fn remove(directory: &Path) -> io::Result<()> {
    match fs::remove_dir_all(directory) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn write_files(weights: &Weights<'_>, directory: &Path) -> io::Result<()> {
    let blob = directory.join(BLOB);
    if let Some(parent) = blob.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut file = BufWriter::new(File::create(blob)?);
    for tensor in &weights.tensors {
        file.write_all(tensor.data)?;
        file.write_all(&[0; ALIGNMENT][..padding(tensor)])?;
    }
    file.into_inner()?.sync_all()?;

    let mut file = File::create(directory.join(MANIFEST))?;
    file.write_all(manifest(weights).as_bytes())?;
    file.sync_all()
}

fn padding(tensor: &Tensor<'_>) -> usize {
    tensor.data.len().next_multiple_of(ALIGNMENT) - tensor.data.len()
}

/// Names are checked to be plain when parsed, so nothing here needs escaping.
fn manifest(weights: &Weights<'_>) -> String {
    let mut tensors = String::new();
    let mut offset = 0;

    for tensor in &weights.tensors {
        let Tensor { name, block, layer, parameter, data } = tensor;
        let separator = if tensors.is_empty() { "" } else { ", " };
        let length = data.len();
        let _ = write!(
            tensors,
            r#"{separator}{{"name": "{name}", "block": {block}, "layer": {layer}, "parameter": "{parameter}", "stage": "s", "stageOffset": {offset}, "byteLength": {length}}}"#
        );
        offset += length + padding(tensor);
    }

    let blocks = weights.block_count();
    format!(
        r#"{{"totals": {{"blockCount": {blocks}}}, "stages": [{{"id": "s", "file": "s.bin", "packedByteLength": {offset}, "sha256": ""}}], "tensors": [{tensors}]}}"#
    )
}
