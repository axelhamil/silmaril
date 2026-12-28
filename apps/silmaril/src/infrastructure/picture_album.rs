use std::{fs, path::PathBuf};

use anyhow::Context;

use crate::application::{
    error::{AppError, AppResult},
    ports::album::Album,
};

/// A folder of numbered pictures.
pub struct PictureAlbum {
    folder: PathBuf,
}

impl PictureAlbum {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }
}

impl Album for PictureAlbum {
    /// After the last one: a number that was deleted is not used again while a later one is there.
    fn next_place(&self) -> AppResult<PathBuf> {
        let list = || {
            fs::create_dir_all(&self.folder)?;
            fs::read_dir(&self.folder)?.map(|entry| Ok(entry?.file_name())).collect::<std::io::Result<Vec<_>>>()
        };
        let names =
            list().with_context(|| format!("cannot use {}", self.folder.display())).map_err(AppError::Storage)?;
        let last = names.iter().filter_map(|name| number(name.to_str()?)).max().unwrap_or(0);

        Ok(self.folder.join(format!("silmaril-{:04}.png", last.saturating_add(1))))
    }
}

fn number(name: &str) -> Option<u32> {
    name.strip_prefix("silmaril-")?.strip_suffix(".png")?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_never_takes_the_place_of_another() {
        let home = tempfile::tempdir().expect("a folder");
        let album = PictureAlbum::new(home.path().join("Silmaril"));
        let next = || album.next_place().expect("a place").file_name().map(|name| name.to_owned());
        assert_eq!(next(), Some("silmaril-0001.png".into()));

        for name in ["silmaril-0009.png", "silmaril-0002.png", "holiday.png"] {
            fs::write(home.path().join("Silmaril").join(name), "").expect("written");
        }

        assert_eq!(next(), Some("silmaril-0010.png".into()));
    }
}
