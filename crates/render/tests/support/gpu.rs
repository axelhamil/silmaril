//! The GPU of a test, and its turn on the driver.

use std::ops::Deref;
use std::path::PathBuf;
use std::sync::{PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use silmaril_neural::model::{self, Model};
use silmaril_render::Gpu;

/// The driver of NVIDIA blocks for ever when one device builds a network while another one of the same process opens or
/// builds a pipeline. The tests with a network run alone.
static NETWORK: RwLock<()> = RwLock::new(());

/// The GPU of a test without a network. The fields drop in this order.
pub struct SharedGpu {
    gpu: Gpu,
    _turn: RwLockReadGuard<'static, ()>,
}

impl Deref for SharedGpu {
    type Target = Gpu;

    fn deref(&self) -> &Gpu {
        &self.gpu
    }
}

pub fn open_gpu() -> Option<SharedGpu> {
    let turn = share_driver();

    Some(SharedGpu { gpu: new_gpu()?, _turn: turn })
}

/// For a test that opens its GPU itself: no network is built as long as the guard lives.
pub fn share_driver() -> RwLockReadGuard<'static, ()> {
    NETWORK.read().unwrap_or_else(PoisonError::into_inner)
}

/// For the tests that need a network: `SILMARIL_MODELS` is the directory holding the imported ones.
pub fn open_network() -> Option<(RwLockWriteGuard<'static, ()>, Gpu, Vec<Model>)> {
    let root = std::env::var_os("SILMARIL_MODELS").map(PathBuf::from)?;
    let turn = NETWORK.write().unwrap_or_else(PoisonError::into_inner);

    Some((turn, new_gpu()?, model::find_all(&root)))
}

fn new_gpu() -> Option<Gpu> {
    Gpu::new().inspect_err(|error| eprintln!("skipped, no GPU: {error:#}")).ok()
}
