use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, ensure};

use crate::domain::package::release::RELEASE;

/// The network of Video Super Resolution, which names the version of the package.
pub(crate) const NETWORK: &str = "libnvidia-ngx-vsr.so.1.8.3";

/// The package as the user installed it, a wheel unpacked without a change: its libraries find each other by their
/// place in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    root: PathBuf,
}

impl Package {
    /// The package unpacked in `root`, if it is there.
    pub fn find(root: &Path) -> Option<Self> {
        let package = Self { root: root.to_owned() };
        package.libraries().join(NETWORK).is_file().then_some(package)
    }

    /// Compares the size of each file with the list NVIDIA put in the package. Loading a library that was cut kills the
    /// process, and nothing can catch that.
    pub fn check(&self) -> anyhow::Result<()> {
        const REMEDY: &str = "the package is damaged. Run: silmaril rtx-video remove, then install";

        let list = self.root.join(format!("nvidia_vfx-{}.dist-info/RECORD", RELEASE.version));
        let list = fs::read_to_string(list).context(REMEDY)?;

        for (path, bytes) in list.lines().filter_map(recorded_file) {
            let found = fs::metadata(self.root.join(path)).context(REMEDY)?.len();
            ensure!(found == bytes, "{REMEDY}");
        }
        Ok(())
    }

    pub(crate) fn libraries(&self) -> PathBuf {
        self.root.join("nvvfx/libs")
    }
}

/// A line holds a path, a digest and a size. The list has no size for itself.
fn recorded_file(line: &str) -> Option<(&str, u64)> {
    let mut fields = line.rsplitn(3, ',');
    let bytes = fields.next()?.parse().ok()?;

    Some((fields.nth(1)?, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_with_a_cut_or_missing_file_is_refused() {
        let root = tempfile::tempdir().expect("a folder");
        let libraries = root.path().join("nvvfx/libs");
        let info = root.path().join("nvidia_vfx-0.2.0.0.dist-info");
        let network = libraries.join(NETWORK);
        fs::create_dir_all(&libraries).expect("a folder");
        fs::create_dir_all(&info).expect("a folder");
        fs::write(&network, "network").expect("written");
        let package = Package::find(root.path()).expect("the network is there");
        assert!(package.check().is_err(), "without its list");

        let list = format!("nvvfx/libs/{NETWORK},sha256=abc,7\nnvidia_vfx-0.2.0.0.dist-info/RECORD,,\n");
        fs::write(info.join("RECORD"), list).expect("written");
        assert!(package.check().is_ok());

        fs::write(&network, "netw").expect("written");
        assert!(package.check().is_err(), "cut");
        fs::remove_file(&network).expect("removed");
        assert!(package.check().is_err(), "missing");
    }
}
