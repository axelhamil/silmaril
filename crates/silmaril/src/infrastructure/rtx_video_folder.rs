use std::{
    fs::{self, File},
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use anyhow::{Context, bail, ensure};
use sha2::{Digest, Sha256};
use silmaril_vsr::{Package, RELEASE, Release};
use tempfile::TempDir;
use ureq::{
    Agent,
    config::ConfigBuilder,
    tls::{RootCerts, TlsConfig},
    typestate::AgentScope,
};

use crate::application::{
    error::{AppError, AppResult},
    package_offer::PackageOffer,
    ports::VideoPackage,
};

/// How long NVIDIA's server may stay silent, at any step.
const PATIENCE: Duration = Duration::from_secs(30);
const STALLED: &str =
    "NVIDIA's server stopped answering, so nothing was installed. Check your connection, then try again";
const BLOCK: usize = 1 << 20;

/// Where NVIDIA's package lies once the user has installed it, exactly as NVIDIA published it.
#[derive(Clone)]
pub struct RtxVideoFolder {
    path: PathBuf,
}

impl RtxVideoFolder {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn package(&self) -> Option<Package> {
        Package::find(&self.path)
    }

    /// Unpacks `archive` beside the folder, and puts it in place only once it is known to be the release.
    fn unpack(&self, archive: impl Read, release: &Release, on_progress: &mut dyn FnMut(u64)) -> anyhow::Result<()> {
        self.sweep();
        let staging = Staging::beside(&self.path)?;
        let mut file = File::options()
            .read(true)
            .write(true)
            .create_new(true)
            .open(staging.path().join("package.whl"))
            .context("cannot store the package")?;
        copy_verified(archive, &mut file, release, on_progress)?;

        let unpacked = staging.path().join("unpacked");
        file.rewind()?;
        zip::ZipArchive::new(file)
            .and_then(|mut archive| archive.extract(&unpacked))
            .context("cannot unpack the package")?;

        self.replace_with(&unpacked, &staging.path().join("previous"))
    }

    /// The package that was there goes with the staging folder, once the new one has its place.
    fn replace_with(&self, unpacked: &Path, previous: &Path) -> anyhow::Result<()> {
        let problem = || format!("cannot create {}", self.path.display());
        match fs::rename(&self.path, previous) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error).with_context(problem),
            _ => {}
        }

        match fs::rename(unpacked, &self.path) {
            Ok(()) => Ok(()),
            // Another installation was faster, and its package is the same release.
            Err(_) if self.is_installed() => Ok(()),
            Err(error) => {
                // The first error is the one worth reporting.
                let _ = fs::rename(previous, &self.path);
                Err(error).with_context(problem)
            }
        }
    }

    /// Removes what the installations that were killed left behind.
    fn sweep(&self) {
        for folder in Staging::abandoned(&self.path) {
            if let Err(error) = remove_folder(&folder) {
                log::warn!("{error:#}");
            }
        }
    }
}

impl VideoPackage for RtxVideoFolder {
    fn offer(&self) -> AppResult<PackageOffer> {
        if !silmaril_vsr::SUPPORTED {
            return Err(AppError::Package(anyhow::anyhow!("RTX Video only runs on Linux with an NVIDIA RTX card")));
        }

        Ok(PackageOffer {
            version: RELEASE.version,
            url: RELEASE.url,
            license_urls: &RELEASE.license_urls,
            download_bytes: RELEASE.bytes,
            disk_bytes: RELEASE.unpacked_bytes,
        })
    }

    fn is_installed(&self) -> bool {
        self.package().is_some()
    }

    fn check(&self) -> AppResult<()> {
        self.package().map_or(Ok(()), |package| package.check()).map_err(AppError::Package)
    }

    fn install(&self, on_progress: &mut dyn FnMut(u64)) -> AppResult<()> {
        let agent = client(PATIENCE).https_only(true).build().into();

        download(&agent, RELEASE.url)
            .and_then(|archive| self.unpack(archive, &RELEASE, on_progress))
            .map_err(AppError::Package)
    }

    fn remove(&self) -> AppResult<bool> {
        let was_there = self.path.exists();
        remove_folder(&self.path).map_err(AppError::Package)?;
        self.sweep();

        Ok(was_there)
    }
}

/// Half of an installation, gone when dropped. Each has a folder of its own, locked for as long as it runs: two of them
/// do not meet, and what a killed one leaves can be told from what is in use.
struct Staging {
    folder: TempDir,
    _lock: File,
}

impl Staging {
    const SUFFIX: &str = ".part";

    fn beside(destination: &Path) -> anyhow::Result<Self> {
        let parent = destination.parent().context("the package has no folder")?;
        let problem = || format!("cannot write in {}", parent.display());

        fs::create_dir_all(parent).with_context(problem)?;
        let folder = tempfile::Builder::new()
            .prefix(&Self::prefix(destination))
            .suffix(Self::SUFFIX)
            .tempdir_in(parent)
            .with_context(problem)?;
        let lock = File::open(folder.path()).with_context(problem)?;
        lock.lock().with_context(problem)?;

        Ok(Self { folder, _lock: lock })
    }

    fn path(&self) -> &Path {
        self.folder.path()
    }

    fn abandoned(destination: &Path) -> Vec<PathBuf> {
        let prefix = Self::prefix(destination);
        let is_staging = |path: &PathBuf| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&prefix) && name.ends_with(Self::SUFFIX))
        };
        let is_free = |path: &PathBuf| File::open(path).is_ok_and(|folder| folder.try_lock().is_ok());
        let siblings = destination.parent().and_then(|parent| fs::read_dir(parent).ok());

        siblings
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| is_staging(path) && is_free(path))
            .collect()
    }

    fn prefix(destination: &Path) -> String {
        format!("{}.", destination.file_name().unwrap_or_default().to_string_lossy())
    }
}

#[expect(deprecated, reason = "aws-lc would add a C build and a licence; the pinned checksum guards the content")]
fn client(patience: Duration) -> ConfigBuilder<AgentScope> {
    let tls = TlsConfig::builder()
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build();

    Agent::config_builder()
        .tls_config(tls)
        .timeout_resolve(Some(patience))
        .timeout_connect(Some(patience))
        .timeout_recv_response(Some(patience))
        .timeout_per_read(Some(patience))
        .timeout_per_write(Some(patience))
}

fn download(agent: &Agent, url: &str) -> anyhow::Result<impl Read + use<>> {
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

fn copy_verified(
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

fn remove_folder(path: &Path) -> anyhow::Result<()> {
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(error).with_context(|| format!("cannot remove {}", path.display()))
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::{io::Cursor, net::TcpListener, thread};

    use zip::write::SimpleFileOptions;

    use super::*;

    const NETWORK: &str = "nvvfx/libs/libnvidia-ngx-vsr.so.1.8.3";

    fn wheel() -> Vec<u8> {
        let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
        archive.start_file(NETWORK, SimpleFileOptions::default()).expect("a new entry");
        archive.write_all(b"a network").expect("written in memory");
        archive.finish().expect("a whole archive").into_inner()
    }

    fn release_of(archive: &[u8]) -> Release {
        let digest: String = Sha256::digest(archive).iter().map(|byte| format!("{byte:02x}")).collect();
        Release { bytes: archive.len() as u64, sha256: digest.leak(), ..RELEASE }
    }

    #[test]
    fn a_verified_package_is_found_until_it_is_removed() {
        let data = tempfile::tempdir().expect("a folder");
        let folder = RtxVideoFolder::new(data.path().join("rtx-video"));
        let archive = wheel();
        let mut received = 0;

        folder
            .unpack(archive.as_slice(), &release_of(&archive), &mut |bytes| received = bytes)
            .expect("the right package");

        assert_eq!(received, archive.len() as u64);
        assert!(folder.is_installed());
        assert!(folder.remove().expect("removed"));
        assert!(!folder.is_installed());
        assert!(!folder.remove().expect("nothing to remove"));
    }

    #[test]
    fn a_package_that_is_not_the_release_leaves_nothing_behind() {
        let data = tempfile::tempdir().expect("a folder");
        let folder = RtxVideoFolder::new(data.path().join("rtx-video"));
        let archive = wheel();
        let release = release_of(&archive);
        let mut altered = archive.clone();
        altered[40] ^= 1;
        let longer = [archive.as_slice(), b"more"].concat();

        for wrong in [&altered, &longer, &archive[..archive.len() - 1].to_vec()] {
            assert!(folder.unpack(wrong.as_slice(), &release, &mut |_| ()).is_err());
        }

        assert_eq!(fs::read_dir(data.path()).expect("readable").count(), 0);
    }

    #[test]
    fn two_installations_at_once_both_end_with_the_package() {
        let data = tempfile::tempdir().expect("a folder");
        let folder = RtxVideoFolder::new(data.path().join("rtx-video"));
        let archive = wheel();
        let release = release_of(&archive);
        let entries = || fs::read_dir(data.path()).expect("readable").count();
        let mut second = None;

        let first = folder.unpack(archive.as_slice(), &release, &mut |_| {
            second = Some(folder.unpack(archive.as_slice(), &release, &mut |_| ()));
            assert_eq!(entries(), 2, "the package of the second, and what the first has so far");
        });

        first.expect("not disturbed by the second");
        second.expect("it ran").expect("not disturbed by the first");
        assert!(folder.is_installed());
        assert_eq!(entries(), 1);
    }

    #[test]
    fn what_a_killed_installation_left_goes_with_the_next() {
        let data = tempfile::tempdir().expect("a folder");
        let folder = RtxVideoFolder::new(data.path().join("rtx-video"));
        let left = data.path().join("rtx-video.killed.part");
        fs::create_dir_all(left.join("unpacked")).expect("a folder");
        let archive = wheel();

        folder.unpack(archive.as_slice(), &release_of(&archive), &mut |_| ()).expect("the right package");

        assert!(folder.is_installed() && !left.exists());
    }

    /// Answers one request with `answer`, then says nothing more. Gives its address.
    fn silent_server(answer: &'static str) -> String {
        let server = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let address = server.local_addr().expect("an address");

        thread::spawn(move || {
            let (mut client, _) = server.accept()?;
            client.write_all(answer.as_bytes())?;
            // Until the client hangs up.
            io::copy(&mut client, &mut io::sink())
        });
        format!("http://{address}")
    }

    #[test]
    fn a_server_that_goes_silent_ends_the_download() {
        let data = tempfile::tempdir().expect("a folder");
        let folder = RtxVideoFolder::new(data.path().join("rtx-video"));
        let agent = client(Duration::from_millis(100)).build().into();

        for answer in ["", "HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\nthe start"] {
            let problem = download(&agent, &silent_server(answer))
                .and_then(|archive| folder.unpack(archive, &RELEASE, &mut |_| ()))
                .expect_err("the server is silent");

            assert_eq!(problem.to_string(), STALLED);
        }

        assert_eq!(fs::read_dir(data.path()).expect("readable").count(), 0);
    }
}
