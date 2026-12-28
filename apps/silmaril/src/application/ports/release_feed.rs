use crate::{application::error::AppResult, domain::update::version::Version};

/// Where the releases of Silmaril are published.
pub trait ReleaseFeed: Send + Sync {
    /// The latest release meant for everyone. Fails when there is none. Goes on the network, for seconds at most.
    fn latest(&self) -> AppResult<Version>;
}
