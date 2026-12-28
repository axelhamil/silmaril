use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::application::{
    error::{AppError, AppResult},
    ports::{album::Album, session_control::SessionControl},
};

/// Saves what the overlay shows, as it shows it.
#[derive(Clone)]
pub struct TakeScreenshot {
    session: Arc<dyn SessionControl>,
    album: Arc<dyn Album>,
}

impl TakeScreenshot {
    pub fn new(session: Arc<dyn SessionControl>, album: Arc<dyn Album>) -> Self {
        Self { session, album }
    }

    /// Into `path`, or into the album under a name of its own. Returns where it is.
    pub fn execute(&self, path: Option<&Path>) -> AppResult<PathBuf> {
        if self.session.status()?.is_none() {
            return Err(AppError::NothingRuns);
        }

        let path = match path {
            Some(path) => std::path::absolute(path).map_err(|error| AppError::Storage(error.into()))?,
            None => self.album.next_place()?,
        };
        self.session.save_picture(&path)?;

        Ok(path)
    }
}
