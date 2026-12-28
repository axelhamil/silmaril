use std::sync::Arc;

use silmaril_kit::publisher::Publisher;
use silmaril_neural::ModelImported;
use silmaril_vsr::{RtxVideoInstalled, RtxVideoRemoved};

use crate::application::ports::session_control::SessionControl;

/// The running overlay takes the files of its engines as they are now.
pub struct ReloadEngines {
    session: Arc<dyn SessionControl>,
}

impl ReloadEngines {
    pub fn new(session: Arc<dyn SessionControl>) -> Self {
        Self { session }
    }

    fn reload(&self) -> anyhow::Result<()> {
        Ok(self.session.reload_models()?)
    }
}

impl Publisher<ModelImported> for ReloadEngines {
    fn publish(&self, _event: ModelImported) -> anyhow::Result<()> {
        self.reload()
    }
}

impl Publisher<RtxVideoInstalled> for ReloadEngines {
    fn publish(&self, _event: RtxVideoInstalled) -> anyhow::Result<()> {
        self.reload()
    }
}

impl Publisher<RtxVideoRemoved> for ReloadEngines {
    fn publish(&self, _event: RtxVideoRemoved) -> anyhow::Result<()> {
        self.reload()
    }
}
