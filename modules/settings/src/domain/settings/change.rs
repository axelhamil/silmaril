use crate::domain::settings::amounts::amounts;

amounts! {
    /// What becomes of the change of the network, its picture minus the source, before it is put back. Each factor
    /// multiplies its part of the change: at 0 the source keeps it, at 1 the network has it.
    Change {
        /// Factor of the light where it goes up.
        lighten, LIGHTEN: 1.0 in 0.0..=3.5;
        /// Factor of the light where it goes down.
        darken, DARKEN: 1.0 in 0.0..=3.5;
        /// Factor of the color.
        chroma, CHROMA: 1.0 in 0.0..=3.5;
    }
}
