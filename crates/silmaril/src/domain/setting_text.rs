use super::setting_key::{Section, SettingKey};

impl Section {
    pub fn title(self) -> &'static str {
        match self {
            Self::Video => "Video",
            Self::Neural => "DLSS 5",
            Self::Detail => "Detail",
            Self::Color => "Color",
            Self::View => "Compare",
        }
    }
}

impl SettingKey {
    pub fn label(self) -> &'static str {
        match self {
            Self::Enabled => "Enhance",
            Self::SourceHeight => "Video height",
            Self::Upscaler => "Upscaler",
            Self::FrameLimit => "Frame limit",
            Self::NeuralEnabled => "Neural rendering",
            Self::Network => "Network",
            Self::Intensity => "Intensity",
            Self::Passes => "Passes",
            Self::WorkScale => "Work size",
            Self::LocalTone => "Light",
            Self::LocalStructure => "Structure",
            Self::SkinStructure => "Skin",
            Self::KeepColors => "Keep colors",
            Self::Sharpness => "Sharpness",
            Self::Denoise => "Denoise",
            Self::EdgeSmoothing => "Edge smoothing",
            Self::Deband => "Deband",
            Self::Grain => "Film grain",
            Self::Brightness => "Brightness",
            Self::Contrast => "Contrast",
            Self::Saturation => "Saturation",
            Self::Vibrance => "Vibrance",
            Self::Warmth => "Warmth",
            Self::Shadows => "Shadows",
            Self::CompareEnabled => "Before and after",
            Self::ComparePosition => "Split position",
            Self::ShowStats => "Show statistics",
        }
    }

    /// What it does, in one line.
    pub fn hint(self) -> &'static str {
        match self {
            Self::Enabled => "Off shows the video untouched, without closing the overlay.",
            Self::SourceHeight => {
                "The quality chosen in the player. The picture goes back to it before being enhanced."
            }
            Self::Upscaler => "How the picture grows to the size of your screen.",
            Self::FrameLimit => "Frames enhanced per second at most. Lower saves power.",
            Self::NeuralEnabled => "Rebuilds detail and light with a neural network. Needs an NVIDIA RTX card.",
            Self::Network => "Which of the two DLSS 5 networks runs.",
            Self::Intensity => "How much of the network's picture is mixed in.",
            Self::Passes => "Runs the network again on its own result. Each pass costs as much as the first.",
            Self::WorkScale => "Size the network works at, compared with the video. Lower is much faster, and softer.",
            Self::LocalTone => "How much the network relights small areas.",
            Self::LocalStructure => "How much texture the network adds.",
            Self::SkinStructure => "How much texture the network adds on skin. Lower keeps faces smooth.",
            Self::KeepColors => "Keeps the colors of the source. At 100 % the network only changes detail and light.",
            Self::Sharpness => "Sharpens the final picture. Too much shows halos around edges.",
            Self::Denoise => "Removes compression noise. Too much looks like wax.",
            Self::EdgeSmoothing => "Smooths the staircase on slanted lines.",
            Self::Deband => "Hides the steps in skies and dark gradients.",
            Self::Grain => "Adds fine grain, which hides flat areas.",
            Self::Brightness => "Lightens or darkens the whole picture.",
            Self::Contrast => "Spreads or brings together dark and light tones.",
            Self::Saturation => "Strengthens or weakens every color.",
            Self::Vibrance => "Strengthens dull colors only, and spares skin.",
            Self::Warmth => "Towards orange, or towards blue.",
            Self::Shadows => "Opens the dark areas, or deepens them.",
            Self::CompareEnabled => "Shows the original on the left and the result on the right, over the video.",
            Self::ComparePosition => "Where the original ends and the result begins.",
            Self::ShowStats => "Writes the frame rate and the GPU time in a corner of the video.",
        }
    }
}
