//! Images that come through PipeWire: what the desktop portal gives, and some compositors directly.

mod capture;
mod library;
mod pod;
mod stream;

pub use self::capture::{Live, Recording, RecordingSession};
pub use self::library::{Region, is_installed};
