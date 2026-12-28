use std::time::{Duration, SystemTime};

use super::version::Version;

/// Between two requests, at least.
const CHECK_PERIOD: Duration = Duration::from_secs(24 * 60 * 60);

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

    /// Counted before the answer: a check that fails, or that the panel does not wait for, is one too.
    pub fn begin_check(&mut self, now: SystemTime) {
        self.checked_at = Some(now);
    }

    pub fn keep_answer(&mut self, latest: Version) {
        self.latest = Some(latest);
    }

    /// This release is known: only a later one is announced.
    pub fn dismiss(&mut self, version: Version) {
        self.dismissed = Some(version);
    }

    /// The release to announce to someone who runs `running`.
    pub fn news_for(&self, running: Version) -> Option<Version> {
        self.latest.filter(|latest| *latest > running && Some(*latest) > self.dismissed)
    }
}
