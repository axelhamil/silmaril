//! What several modules need and that knows nothing of Silmaril.

pub mod atomic_file;
#[cfg(feature = "http")]
pub mod http;
pub mod publisher;
