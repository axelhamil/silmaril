use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use silmaril_kit::publisher::Publisher;

use super::{
    install_rtx_video::{InstallOutcome, InstallRtxVideo},
    remove_rtx_video::RemoveRtxVideo,
};
use crate::{
    application::{error::VsrResult, ports::video_package::VideoPackage},
    domain::package::{
        events::{RtxVideoInstalled, RtxVideoRemoved},
        offer::PackageOffer,
    },
};

/// Whether the package is there, and what was told of it.
#[derive(Default)]
struct World {
    is_installed: Mutex<bool>,
    told: Mutex<Vec<&'static str>>,
}

impl World {
    fn install(self: &Arc<Self>) -> InstallRtxVideo {
        InstallRtxVideo::new(self.clone(), self.clone())
    }

    fn told(&self) -> Vec<&'static str> {
        lock(&self.told).clone()
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl VideoPackage for World {
    fn offer(&self) -> VsrResult<PackageOffer> {
        Ok(PackageOffer { version: "1", url: "url", license_urls: &["terms"], download_bytes: 2, disk_bytes: 3 })
    }

    fn is_installed(&self) -> bool {
        *lock(&self.is_installed)
    }

    fn check(&self) -> VsrResult<()> {
        Ok(())
    }

    fn install(&self, on_progress: &mut dyn FnMut(u64)) -> VsrResult<()> {
        on_progress(2);
        *lock(&self.is_installed) = true;
        Ok(())
    }

    fn remove(&self) -> VsrResult<bool> {
        Ok(std::mem::take(&mut *lock(&self.is_installed)))
    }
}

impl Publisher<RtxVideoInstalled> for World {
    fn publish(&self, _event: RtxVideoInstalled) -> anyhow::Result<()> {
        lock(&self.told).push("installed");
        Ok(())
    }
}

impl Publisher<RtxVideoRemoved> for World {
    fn publish(&self, _event: RtxVideoRemoved) -> anyhow::Result<()> {
        lock(&self.told).push("removed");
        Ok(())
    }
}

#[test]
fn nothing_is_downloaded_without_an_agreement_to_the_licence() {
    let world = Arc::new(World::default());

    let outcome =
        world.install().execute(|offer| offer.license_urls.is_empty(), &mut |_| panic!("nothing may be downloaded"));

    assert_eq!(outcome.expect("a refusal is no failure"), InstallOutcome::Declined);
    assert!(!world.is_installed());
    assert!(world.told().is_empty());
}

#[test]
fn the_package_is_installed_once_then_removed_and_each_is_told() {
    let world = Arc::new(World::default());

    assert_eq!(world.install().execute(|_| true, &mut |_| ()).expect("installs"), InstallOutcome::Done);
    let again = world.install().execute(|_| panic!("already accepted"), &mut |_| ());
    assert_eq!(again.expect("nothing to do"), InstallOutcome::AlreadyThere);
    assert_eq!(world.told(), ["installed"]);

    assert!(RemoveRtxVideo::new(world.clone(), world.clone()).execute().expect("removes"));
    assert!(!world.is_installed());
    assert_eq!(world.told(), ["installed", "removed"]);
}
