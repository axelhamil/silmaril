use std::path::{Path, PathBuf};

use anyhow::Context;
use silmaril_neural::model::{self, Model};
use silmaril_settings::Network;

use crate::application::{
    error::{AppError, AppResult},
    ports::ModelRepository,
};

const NETWORKS: [Network; 2] = [Network::Small, Network::Full];

#[derive(Clone)]
pub struct ModelFolder {
    path: PathBuf,
}

impl ModelFolder {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn models(&self) -> Vec<Model> {
        NETWORKS.into_iter().filter_map(|network| model::find(&self.path, network)).collect()
    }

    fn read(&self, dll: &Path) -> anyhow::Result<Vec<Model>> {
        anyhow::ensure!(dll.is_file(), "{} is not a file", dll.display());
        std::fs::create_dir_all(&self.path).with_context(|| format!("cannot create {}", self.path.display()))?;

        let models =
            model::import(dll, &self.path).with_context(|| format!("cannot read a model out of {}", dll.display()))?;
        anyhow::ensure!(!models.is_empty(), "{} holds no DLSS 5 network", dll.display());

        Ok(models)
    }
}

impl ModelRepository for ModelFolder {
    fn import(&self, dll: &Path) -> AppResult<Vec<Network>> {
        let models = self.read(dll).map_err(AppError::Model)?;

        Ok(models.into_iter().map(|model| model.network).collect())
    }

    fn imported(&self) -> Vec<Network> {
        self.models().into_iter().map(|model| model.network).collect()
    }
}
