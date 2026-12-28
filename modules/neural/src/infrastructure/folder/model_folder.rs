use std::path::{Path, PathBuf};

use anyhow::Context;
use silmaril_settings::Network;

use super::Model;
use crate::application::{
    error::{NeuralError, NeuralResult},
    ports::model_repository::ModelRepository,
};

/// Where the networks of the user are, once imported.
#[derive(Clone)]
pub struct ModelFolder {
    path: PathBuf,
}

impl ModelFolder {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn models(&self) -> Vec<Model> {
        super::find_all(&self.path)
    }

    fn read(&self, dll: &Path) -> anyhow::Result<Vec<Model>> {
        anyhow::ensure!(dll.is_file(), "{} is not a file", dll.display());
        std::fs::create_dir_all(&self.path).with_context(|| format!("cannot create {}", self.path.display()))?;

        super::import(dll, &self.path).with_context(|| format!("cannot read a model out of {}", dll.display()))
    }
}

impl ModelRepository for ModelFolder {
    fn import(&self, dll: &Path) -> NeuralResult<Vec<Network>> {
        let models = self.read(dll).map_err(NeuralError::Model)?;

        Ok(models.into_iter().map(|model| model.network).collect())
    }

    fn imported(&self) -> Vec<Network> {
        self.models().into_iter().map(|model| model.network).collect()
    }

    fn check(&self, network: Network) -> NeuralResult<()> {
        let model = super::find(&self.path, network);

        model.map_or(Ok(()), |model| model.check()).map_err(NeuralError::Model)
    }
}
