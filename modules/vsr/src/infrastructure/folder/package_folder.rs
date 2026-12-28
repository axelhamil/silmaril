use std::{
    fs::{self, File},
    io::{self, Read, Seek},
    path::{Path, PathBuf},
};

use anyhow::Context;
use silmaril_kit::http::client;

use super::{
    download::{PATIENCE, copy_verified, download},
    package::Package,
    staging::{Staging, remove_folder},
};
use crate::{
    application::{
        error::{VsrError, VsrResult},
        ports::video_package::VideoPackage,
    },
    domain::package::{
        offer::PackageOffer,
        release::{RELEASE, Release},
    },
};

/// Where NVIDIA's package lies once the user has installed it, exactly as NVIDIA published it.
pub struct PackageFolder {
    path: PathBuf,
}

impl PackageFolder {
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

impl VideoPackage for PackageFolder {
    fn offer(&self) -> VsrResult<PackageOffer> {
        if !crate::SUPPORTED {
            return Err(VsrError::Package(anyhow::anyhow!("RTX Video only runs on Linux with an NVIDIA RTX card")));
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

    fn check(&self) -> VsrResult<()> {
        self.package().map_or(Ok(()), |package| package.check()).map_err(VsrError::Package)
    }

    fn install(&self, on_progress: &mut dyn FnMut(u64)) -> VsrResult<()> {
        let agent = client(PATIENCE).https_only(true).build().into();

        download(&agent, RELEASE.url)
            .and_then(|archive| self.unpack(archive, &RELEASE, on_progress))
            .map_err(VsrError::Package)
    }

    fn remove(&self) -> VsrResult<bool> {
        let was_there = self.path.exists();
        remove_folder(&self.path).map_err(VsrError::Package)?;
        self.sweep();

        Ok(was_there)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::{Cursor, Write},
        net::TcpListener,
        thread,
        time::Duration,
    };

    use sha2::{Digest, Sha256};
    use zip::write::SimpleFileOptions;

    use super::{super::download::STALLED, *};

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
        let folder = PackageFolder::new(data.path().join("rtx-video"));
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
        let folder = PackageFolder::new(data.path().join("rtx-video"));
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
        let folder = PackageFolder::new(data.path().join("rtx-video"));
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
        let folder = PackageFolder::new(data.path().join("rtx-video"));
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
        let folder = PackageFolder::new(data.path().join("rtx-video"));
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
