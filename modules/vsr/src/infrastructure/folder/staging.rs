use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

use anyhow::Context;
use tempfile::TempDir;

/// Half of an installation, gone when dropped. Each has a folder of its own, locked for as long as it runs: two of them
/// do not meet, and what a killed one leaves can be told from what is in use.
pub struct Staging {
    folder: TempDir,
    _lock: File,
}

impl Staging {
    const SUFFIX: &str = ".part";

    pub fn beside(destination: &Path) -> anyhow::Result<Self> {
        let parent = destination.parent().context("the package has no folder")?;
        let problem = || format!("cannot write in {}", parent.display());

        fs::create_dir_all(parent).with_context(problem)?;
        let folder = tempfile::Builder::new()
            .prefix(&Self::prefix(destination))
            .suffix(Self::SUFFIX)
            .tempdir_in(parent)
            .with_context(problem)?;
        let lock = File::open(folder.path()).with_context(problem)?;
        lock.lock().with_context(problem)?;

        Ok(Self { folder, _lock: lock })
    }

    pub fn path(&self) -> &Path {
        self.folder.path()
    }

    pub fn abandoned(destination: &Path) -> Vec<PathBuf> {
        let prefix = Self::prefix(destination);
        let is_staging = |path: &PathBuf| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&prefix) && name.ends_with(Self::SUFFIX))
        };
        let is_free = |path: &PathBuf| File::open(path).is_ok_and(|folder| folder.try_lock().is_ok());
        let siblings = destination.parent().and_then(|parent| fs::read_dir(parent).ok());

        siblings
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| is_staging(path) && is_free(path))
            .collect()
    }

    fn prefix(destination: &Path) -> String {
        format!("{}.", destination.file_name().unwrap_or_default().to_string_lossy())
    }
}

pub fn remove_folder(path: &Path) -> anyhow::Result<()> {
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(error).with_context(|| format!("cannot remove {}", path.display()))
        }
        _ => Ok(()),
    }
}
