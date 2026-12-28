use std::{
    fmt::{self, Display, Formatter},
    str::FromStr,
    time::{Duration, SystemTime},
};

const REPOSITORY: &str = "https://github.com/axelhamil/silmaril";
/// Between two requests, at least.
const CHECK_PERIOD: Duration = Duration::from_secs(24 * 60 * 60);

/// The version of a release meant for everyone: three numbers, nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version([u32; 3]);

#[derive(Debug, thiserror::Error)]
#[error("\"{0}\" is not a version of three numbers")]
pub struct NotAVersion(String);

impl Version {
    /// Where it is presented. Built here, so that no address ever comes from the network.
    pub fn page(self) -> String {
        format!("{REPOSITORY}/releases/tag/v{self}")
    }
}

impl FromStr for Version {
    type Err = NotAVersion;

    fn from_str(text: &str) -> Result<Self, NotAVersion> {
        let numbers: Option<Vec<u32>> = text.split('.').map(number).collect();

        numbers
            .and_then(|numbers| numbers.try_into().ok())
            .map(Self)
            .ok_or_else(|| NotAVersion(text.chars().take(40).collect()))
    }
}

/// `u32` alone would take `+1` and `01`.
fn number(text: &str) -> Option<u32> {
    let is_plain = text.bytes().all(|byte| byte.is_ascii_digit()) && (text == "0" || !text.starts_with('0'));

    is_plain.then(|| text.parse().ok()).flatten()
}

impl Display for Version {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let Self([major, minor, patch]) = self;
        write!(formatter, "{major}.{minor}.{patch}")
    }
}

/// What is remembered from one opening of the panel to the next.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateRecord {
    pub checked_at: Option<SystemTime>,
    /// The latest release at the last check that had an answer.
    pub latest: Option<Version>,
    pub dismissed: Option<Version>,
}

impl UpdateRecord {
    /// A clock that was ahead must not stop the checks until it is caught up: a check in the future is an old one.
    pub fn is_check_due(&self, now: SystemTime) -> bool {
        let elapsed = self.checked_at.and_then(|checked_at| now.duration_since(checked_at).ok());

        elapsed.is_none_or(|elapsed| elapsed >= CHECK_PERIOD)
    }

    /// The release to announce to someone who runs `running`.
    pub fn news_for(&self, running: Version) -> Option<Version> {
        self.latest.filter(|latest| *latest > running && Some(*latest) > self.dismissed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_three_plain_numbers_make_a_version() {
        for text in ["", "1", "1.2", "1.2.3.4", "v1.2.3", "1.2.3-rc.1", "1.2.3+4", "1.+2.3", "1.02.3", "1..3", " 1.2.3"]
        {
            assert!(text.parse::<Version>().is_err(), "{text}");
        }
        assert!("1.2.99999999999".parse::<Version>().is_err());

        let version: Version = "0.10.2".parse().expect("a version");
        assert!(version > "0.9.30".parse().expect("a version"));
        assert_eq!(version.page(), "https://github.com/axelhamil/silmaril/releases/tag/v0.10.2");
    }

    /// The panel does not open without it.
    #[test]
    fn this_build_has_a_version_that_can_be_compared() {
        assert!(env!("CARGO_PKG_VERSION").parse::<Version>().is_ok());
    }
}
