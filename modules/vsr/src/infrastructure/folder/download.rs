use std::{
    io::{self, Read, Write},
    time::Duration,
};

use anyhow::{Context, bail, ensure};
use sha2::{Digest, Sha256};
use ureq::Agent;

use crate::domain::package::release::Release;

/// How long NVIDIA's server may stay silent, at any step.
pub const PATIENCE: Duration = Duration::from_secs(30);
pub const STALLED: &str =
    "NVIDIA's server stopped answering, so nothing was installed. Check your connection, then try again";
const BLOCK: usize = 1 << 20;

pub fn download(agent: &Agent, url: &str) -> anyhow::Result<impl Read + use<>> {
    match agent.get(url).call() {
        Ok(response) => Ok(response.into_parts().1.into_reader()),
        Err(ureq::Error::Timeout(_)) => bail!(STALLED),
        Err(error) => Err(error).context("cannot download the package from NVIDIA"),
    }
}

/// The reader of the body hands the errors of the client over wrapped in its own.
fn is_timeout(error: &io::Error) -> bool {
    let cause = error.get_ref().and_then(|cause| cause.downcast_ref());
    matches!(cause, Some(ureq::Error::Timeout(_)))
}

pub fn copy_verified(
    archive: impl Read,
    file: &mut impl Write,
    release: &Release,
    on_progress: &mut dyn FnMut(u64),
) -> anyhow::Result<()> {
    // One byte more than expected is enough to know that it is not the release.
    let mut archive = archive.take(release.bytes + 1);
    let mut digest = Sha256::new();
    let mut block = vec![0; BLOCK];
    let mut received = 0;

    loop {
        let read = match archive.read(&mut block) {
            Ok(0) => break,
            Ok(read) => &block[..read],
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) if is_timeout(&error) => bail!(STALLED),
            Err(error) => return Err(error).context("the download was cut, so nothing was installed"),
        };
        digest.update(read);
        file.write_all(read).context("cannot store the package")?;
        received += read.len() as u64;
        on_progress(received);
    }

    ensure!(received >= release.bytes, "the download was cut at {received} bytes of {}", release.bytes);
    let found: String = digest.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
    if found != release.sha256 {
        bail!("the download is not the expected package, nothing was installed (SHA-256 {found})");
    }
    Ok(())
}
