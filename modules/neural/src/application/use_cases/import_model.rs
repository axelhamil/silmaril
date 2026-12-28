use std::{path::Path, sync::Arc};

use silmaril_kit::publisher::Publisher;
use silmaril_settings::Network;

use crate::{
    application::{
        error::{NeuralError, NeuralResult},
        ports::model_repository::ModelRepository,
    },
    domain::model::events::ModelImported,
};

#[derive(Clone)]
pub struct ImportModel {
    models: Arc<dyn ModelRepository>,
    imports: Arc<dyn Publisher<ModelImported>>,
}

impl ImportModel {
    pub fn new(models: Arc<dyn ModelRepository>, imports: Arc<dyn Publisher<ModelImported>>) -> Self {
        Self { models, imports }
    }

    /// Returns the networks found in the DLL, once stored.
    pub fn execute(&self, dll: &Path) -> NeuralResult<Vec<Network>> {
        let networks = self.models.import(dll)?;

        self.imports.publish(ModelImported { networks: networks.clone() }).map_err(NeuralError::Reaction)?;

        Ok(networks)
    }
}
