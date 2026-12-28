use crate::amounts::amounts;

amounts! {
    /// What becomes of the change of the network, its picture minus the source, before it is put back. By default,
    /// nothing. A factor multiplies its part of the change: at 0 the source keeps it, at 1 the network has it.
    Change {
        /// Factor of what gets lighter.
        lighten, LIGHTEN: 1.0 in 0.0..=3.5;
        /// Factor of what gets darker.
        darken, DARKEN: 1.0 in 0.0..=3.5;
        /// Factor of the change of light, whichever way it goes.
        lightness, LIGHTNESS: 1.0 in 0.0..=3.5;
        /// Factor of the change of saturation.
        chroma, CHROMA: 1.0 in 0.0..=3.5;
        /// Factor of the change of hue.
        hue, HUE: 1.0 in 0.0..=4.0;
        /// Keeps the greys of the source grey.
        neutral_tint, NEUTRAL_TINT: 0.0 in 0.0..=1.0;
        /// Factor where the source is dark.
        in_shadows, IN_SHADOWS: 1.0 in 0.0..=4.0;
        in_midtones, IN_MIDTONES: 1.0 in 0.0..=4.0;
        in_highlights, IN_HIGHLIGHTS: 1.0 in 0.0..=4.0;
        /// Factor of the light of large areas.
        broad, BROAD: 1.0 in 0.0..=4.0;
        /// Factor of the relief between the two others.
        medium, MEDIUM: 1.0 in 0.0..=4.0;
        /// Factor of fine detail.
        fine, FINE: 1.0 in 0.0..=4.0;
        /// How large fine detail is.
        radius, RADIUS: 2.0 in 1.0..=4.0;
        /// The most a pixel may lighten, in stops. 0 is no limit.
        max_lighten, MAX_LIGHTEN: 0.0 in 0.0..=4.0;
        /// The most a pixel may darken, in stops. 0 is no limit.
        max_darken, MAX_DARKEN: 0.0 in 0.0..=4.0;
        /// The most the saturation of a pixel may change. 0 is no limit.
        max_color, MAX_COLOR: 0.0 in 0.0..=2.0;
        /// Holds back large changes of light more than small ones.
        compression, COMPRESSION: 0.0 in 0.0..=1.0;
        /// Takes away the dark lines the change draws along edges.
        dark_halo, DARK_HALO: 0.0 in 0.0..=1.0;
        /// Takes away the bright lines the change draws along edges.
        bright_halo, BRIGHT_HALO: 0.0 in 0.0..=1.0;
        /// Holds back, by itself, what the change usually spoils: blacks, whites, greys and large steps of light.
        automatic, AUTOMATIC: 0.0 in 0.0..=1.0;
        /// Strengthens the change in dark scenes, as the average light of the picture goes.
        dark_scenes, DARK_SCENES: 0.0 in 0.0..=1.0;
    }
}
