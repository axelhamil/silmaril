use std::{path::Path, sync::Arc};

use silmaril_settings::Network;

use crate::application::{
    error::AppResult,
    ports::{model_repository::ModelRepository, session_control::SessionControl},
};

#[derive(Clone)]
pub struct ImportModel {
    models: Arc<dyn ModelRepository>,
    session: Arc<dyn SessionControl>,
}

impl ImportModel {
    pub fn new(models: Arc<dyn ModelRepository>, session: Arc<dyn SessionControl>) -> Self {
        Self { models, session }
    }

    /// Imports the networks and hands them to the running overlay.
    pub fn execute(&self, dll: &Path) -> AppResult<Vec<Network>> {
        let networks = self.models.import(dll)?;

        self.session.reload_models()?;

        Ok(networks)
    }
}
