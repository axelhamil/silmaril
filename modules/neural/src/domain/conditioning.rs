//! How the network treats a frame.

/// Conditioning of one frame. The defaults are those of the reference implementation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Conditioning {
    pub local_tone: f32,
    pub local_structure: f32,
    /// Below 0, skin follows `local_structure`.
    pub skin_structure: f32,
    /// One of the looks the network learned, 0 to 2.
    pub style: u8,
}

impl Default for Conditioning {
    fn default() -> Self {
        Self { local_tone: 1.0, local_structure: 1.0, skin_structure: -1.0, style: 0 }
    }
}
