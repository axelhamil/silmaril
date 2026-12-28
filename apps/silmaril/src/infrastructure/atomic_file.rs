use std::{
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

use anyhow::Context;
use tempfile::NamedTempFile;

/// Replaces the file in one step: a reader, or a crash, sees the old text or the new one, never a part.
pub fn write(path: &Path, text: &str) -> anyhow::Result<()> {
    replace(path, text).with_context(|| format!("cannot write {}", path.display()))
}

/// `None` when the file does not exist.
pub fn read(path: &Path) -> anyhow::Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("cannot read {}", path.display())),
    }
}

/// Copies the file next to it, for a caller about to replace it. A copy rather than a move: a symbolic link stays one, and
/// the file is still there when the write that follows fails.
pub fn keep_aside(path: &Path) -> anyhow::Result<PathBuf> {
    let aside = free_name_aside(path);
    copy_to_new(path, &aside).with_context(|| format!("cannot keep {} as {}", path.display(), aside.display()))?;

    Ok(aside)
}

/// Where [`keep_aside`] would put the file now: a name that no earlier copy has.
pub fn free_name_aside(path: &Path) -> PathBuf {
    let named = |suffix: &str| {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        PathBuf::from(name)
    };

    let mut aside = named(".invalid");
    let mut number = 2;
    while fs::symlink_metadata(&aside).is_ok() {
        aside = named(&format!(".invalid-{number}"));
        number += 1;
    }
    aside
}

fn copy_to_new(from: &Path, to: &Path) -> anyhow::Result<()> {
    let bytes = fs::read(from)?;
    let folder = to.parent().context("the path has no folder")?;

    let mut file = NamedTempFile::new_in(folder)?;
    file.write_all(&bytes)?;
    file.as_file().sync_all()?;
    file.persist_noclobber(to)?;

    Ok(())
}

fn replace(path: &Path, text: &str) -> anyhow::Result<()> {
    // A symbolic link, as dotfiles managers make, stays a link.
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let folder = path.parent().context("the path has no folder")?;
    fs::create_dir_all(folder)?;

    let mut file = NamedTempFile::new_in(folder)?;
    file.write_all(text.as_bytes())?;
    file.as_file().sync_all()?;
    file.persist(&path)?;

    Ok(())
}
