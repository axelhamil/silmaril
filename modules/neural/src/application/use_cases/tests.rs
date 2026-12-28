use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError},
};

use silmaril_kit::publisher::Publisher;
use silmaril_settings::Network;

use super::import_model::ImportModel;
use crate::{
    application::{
        error::{NeuralError, NeuralResult},
        ports::model_repository::ModelRepository,
    },
    domain::model::events::ModelImported,
};

/// A DLL that holds these networks, and what was told of them.
#[derive(Default)]
struct World {
    in_dll: Vec<Network>,
    told: Mutex<Vec<ModelImported>>,
}

impl World {
    fn told(&self) -> Vec<ModelImported> {
        self.told.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}

impl ModelRepository for World {
    fn import(&self, _dll: &Path) -> NeuralResult<Vec<Network>> {
        if self.in_dll.is_empty() {
            return Err(NeuralError::Model(anyhow::anyhow!("no network")));
        }
        Ok(self.in_dll.clone())
    }

    fn imported(&self) -> Vec<Network> {
        Vec::new()
    }

    fn check(&self, _network: Network) -> NeuralResult<()> {
        Ok(())
    }
}

impl Publisher<ModelImported> for World {
    fn publish(&self, event: ModelImported) -> anyhow::Result<()> {
        self.told.lock().unwrap_or_else(PoisonError::into_inner).push(event);
        Ok(())
    }
}

#[test]
fn an_import_is_told_with_its_networks_and_a_failed_one_is_not() {
    let networks = vec![Network::Small, Network::Full];
    let sound = Arc::new(World { in_dll: networks.clone(), ..World::default() });
    let wrong = Arc::new(World::default());
    let import = |world: &Arc<World>| ImportModel::new(world.clone(), world.clone()).execute(Path::new("a.dll"));

    assert_eq!(import(&sound).expect("imports"), networks);
    assert!(import(&wrong).is_err());

    assert_eq!(sound.told(), [ModelImported { networks }]);
    assert_eq!(wrong.told(), []);
}
