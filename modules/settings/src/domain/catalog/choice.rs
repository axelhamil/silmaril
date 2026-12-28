//! The settings that take one value out of a list, with the words that explain each option. The command line and the
//! panel both read them here.

use crate::domain::{
    grade::LutInput,
    values::{
        MotionSearch, Network, OutputSize, SizeLimit, SourceRange, StabilityMethod, Style, Upscaler, VideoQuality,
    },
};

/// One option, as shown to the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChoiceOption {
    /// As written in the settings file and on the command line.
    pub name: &'static str,
    pub label: &'static str,
    /// What it is made for, in one short line.
    pub summary: &'static str,
    /// How it works, and when to take it.
    pub detail: &'static str,
    /// What it takes from the graphics card, in a word or two. `None` when it depends on other settings.
    pub cost: Option<&'static str>,
    pub recommended: bool,
}

/// A setting that takes one of a list of options.
pub trait Choice {
    fn options(&self) -> &'static [ChoiceOption];
    fn selected(&self) -> &'static ChoiceOption;
    /// `None`, and no change, when no option has that name.
    fn select(&mut self, name: &str) -> Option<()>;
}

/// Lists the options of a type once. A variant without its words does not compile.
macro_rules! choices {
    ($type:ty { $($variant:ident => $option:expr,)+ }) => {
        impl Choice for $type {
            fn options(&self) -> &'static [ChoiceOption] {
                const { &[$($option),+] }
            }

            fn selected(&self) -> &'static ChoiceOption {
                match self {
                    $(Self::$variant => const { &$option },)+
                }
            }

            fn select(&mut self, name: &str) -> Option<()> {
                $(if name == const { $option.name } {
                    *self = Self::$variant;
                    return Some(());
                })+

                None
            }
        }
    };
}

choices!(Upscaler {
    Fsr => ChoiceOption {
        name: "fsr",
        label: "FSR 1",
        summary: "For any graphics card",
        detail: "Redraws clean edges from the pixels around them. It also takes over when another method cannot run.",
        cost: Some("Light, 0.2 ms"),
        recommended: false,
    },
    Anime4k => ChoiceOption {
        name: "anime4k",
        label: "Anime4K",
        summary: "For animation and text",
        detail: "A small network taught on animation. Sharp, steady lines in cartoons and anime, and clean subtitles. \
                 On any graphics card.",
        cost: Some("Light, 1.5 ms"),
        recommended: false,
    },
    Bilinear => ChoiceOption {
        name: "bilinear",
        label: "Bilinear",
        summary: "To compare, soft like the browser",
        detail: "Blends the nearest pixels, as a browser does. Nothing gets crisper.",
        cost: Some("Almost none"),
        recommended: false,
    },
    RtxVideo => ChoiceOption {
        name: "rtx-video",
        label: "RTX Video",
        summary: "Best for most videos",
        detail: "A network from NVIDIA removes compression artifacts while it enlarges. Needs Linux, an RTX card and \
                 a package from NVIDIA.",
        cost: Some("Varies with its quality"),
        recommended: true,
    },
});

choices!(VideoQuality {
    Auto => ChoiceOption {
        name: "auto",
        label: "Automatic",
        summary: "Best for any video, up to 4K",
        detail: "High, or the lighter Medium when a video above 1440p already has the size of the output and only \
                 needs cleaning.",
        cost: None,
        recommended: true,
    },
    Low => ChoiceOption {
        name: "low",
        label: "Low",
        summary: "The lightest",
        detail: "Removes the coarsest compression artifacts. For high frame rates, or beside DLSS 5 on a slower card.",
        cost: Some("The lowest"),
        recommended: false,
    },
    Medium => ChoiceOption {
        name: "medium",
        label: "Medium",
        summary: "A little cleaner than Low",
        detail: "A little heavier than Low, with smoother flat areas.",
        cost: Some("Low"),
        recommended: false,
    },
    High => ChoiceOption {
        name: "high",
        label: "High",
        summary: "The best balance on compressed video",
        detail: "Removes blocks and halos and keeps the edges, for much less work than Ultra.",
        cost: Some("Moderate"),
        recommended: false,
    },
    Ultra => ChoiceOption {
        name: "ultra",
        label: "Ultra",
        summary: "The largest network, the heaviest cleaner",
        detail: "A little more fine detail than High. For a fast card, or a film at 24 frames per second.",
        cost: Some("High"),
        recommended: false,
    },
});

choices!(Network {
    Small => ChoiceOption {
        name: "small",
        label: "Small",
        summary: "Best for smooth playback",
        detail: "The default of NVIDIA. About 1.7 times faster than Full.",
        cost: None,
        recommended: true,
    },
    Full => ChoiceOption {
        name: "full",
        label: "Full",
        summary: "Best for a stronger effect",
        detail: "Changes detail and light more. Needs a fast graphics card, or a lower work scale.",
        cost: None,
        recommended: false,
    },
});

choices!(MotionSearch {
    Off => ChoiceOption {
        name: "off",
        label: "Off",
        summary: "For slides and still shots",
        detail: "Only what does not move gets steadier. What moves shimmers as without Stability.",
        cost: Some("None"),
        recommended: false,
    },
    Fast => ChoiceOption {
        name: "fast",
        label: "Fast",
        summary: "For high frame rates",
        detail: "The quickest search. Small or quick things can be lost, and shimmer.",
        cost: Some("The lowest"),
        recommended: false,
    },
    Balanced => ChoiceOption {
        name: "balanced",
        label: "Balanced",
        summary: "Best for most videos",
        detail: "Follows what moves well enough for steady detail.",
        cost: Some("Low"),
        recommended: true,
    },
    Precise => ChoiceOption {
        name: "precise",
        label: "Precise",
        summary: "For films, at 24 frames per second",
        detail: "The most careful search. The gain is small, on fine things that move.",
        cost: Some("Moderate"),
        recommended: false,
    },
});

choices!(Style {
    Standard => ChoiceOption {
        name: "standard",
        label: "Standard",
        summary: "Best for most videos",
        detail: "The default of NVIDIA, and the look of every preset.",
        cost: None,
        recommended: true,
    },
    Bold => ChoiceOption {
        name: "bold",
        label: "Bold",
        summary: "Stronger light, warmer faces",
        detail: "More contrast and more fine detail. On animation it adds texture to flat areas and turns skin yellow.",
        cost: None,
        recommended: false,
    },
    Cool => ChoiceOption {
        name: "cool",
        label: "Cool",
        summary: "Deeper shadows, cooler tones",
        detail: "Darker films with less fine detail. On animation, sharper lines.",
        cost: None,
        recommended: false,
    },
});

choices!(StabilityMethod {
    Nvidia => ChoiceOption {
        name: "nvidia",
        label: "NVIDIA",
        summary: "DLSS 5 remembers, as in games",
        detail: "DLSS 5 sees its own previous picture and chooses what to keep of it. Made for games, which know how \
                 everything moves. In a video that motion is a guess, so faces can change more than with TAA.",
        cost: Some("About 1.3 ms"),
        recommended: false,
    },
    Taa => ChoiceOption {
        name: "taa",
        label: "TAA",
        summary: "Best for most videos",
        detail: "Blends what DLSS 5 adds to a frame with what it added before, and follows the motion. The video itself \
                 is never blended, so it cannot blur or leave a trail.",
        cost: Some("Light, 0.3 ms"),
        recommended: true,
    },
    Off => ChoiceOption {
        name: "off",
        label: "Off",
        summary: "To compare, it shimmers",
        detail: "DLSS 5 draws each frame without knowing the others. Faces and textures change all the time.",
        cost: Some("None"),
        recommended: false,
    },
});

choices!(SizeLimit {
    Auto => ChoiceOption {
        name: "auto",
        label: "Automatic",
        summary: "Best for any video, up to 4K",
        detail: "The size of the video up to 1080p, and 1080p above. The picture keeps every pixel.",
        cost: None,
        recommended: true,
    },
    Source => ChoiceOption {
        name: "source",
        label: "No limit",
        summary: "For finer detail on 4K videos",
        detail: "The size of the video. Too slow for a 4K video at 60 frames per second.",
        cost: Some("Heavy on a 4K video"),
        recommended: false,
    },
});

choices!(OutputSize {
    Screen => ChoiceOption {
        name: "screen",
        label: "Screen",
        summary: "Best for most screens",
        detail: "Every pixel of the screen is drawn. On a 4K screen, that is the most work.",
        cost: None,
        recommended: true,
    },
    Lines2160 => ChoiceOption {
        name: "2160",
        label: "4K",
        summary: "For a screen above 4K",
        detail: "2160 lines at most. The same as Screen on a 4K one.",
        cost: None,
        recommended: false,
    },
    Lines1440 => ChoiceOption {
        name: "1440",
        label: "1440p",
        summary: "Lighter on a 4K screen",
        detail: "1440 lines at most, stretched to the screen. 2.25 times fewer pixels than 4K.",
        cost: None,
        recommended: false,
    },
    Lines1080 => ChoiceOption {
        name: "1080",
        label: "1080p",
        summary: "The lightest, softer on a large screen",
        detail: "1080 lines at most, stretched to the screen. 4 times fewer pixels than 4K.",
        cost: None,
        recommended: false,
    },
});

choices!(SourceRange {
    Full => ChoiceOption {
        name: "full",
        label: "Full range",
        summary: "Best for browsers and most players",
        detail: "Black and white are already right. Nothing is changed.",
        cost: Some("None"),
        recommended: true,
    },
    Limited => ChoiceOption {
        name: "limited",
        label: "Limited range",
        summary: "When black looks grey",
        detail: "Brings dark grey back to black and light grey to white. On a video that is already right, dark and light \
                 detail is lost.",
        cost: Some("None"),
        recommended: false,
    },
});

choices!(LutInput {
    Srgb => ChoiceOption {
        name: "srgb",
        label: "Screen",
        summary: "Best for most files",
        detail: "The picture as the screen shows it.",
        cost: Some("None"),
        recommended: true,
    },
    Cineon => ChoiceOption {
        name: "cineon",
        label: "Film scan",
        summary: "For looks of film stocks",
        detail: "For files made for film scans, in Cineon. Their names often say log or film.",
        cost: Some("None"),
        recommended: false,
    },
    Pq => ChoiceOption {
        name: "pq",
        label: "HDR",
        summary: "For looks made for HDR",
        detail: "For files made for HDR video, in PQ with white at 203 nits.",
        cost: Some("None"),
        recommended: false,
    },
});

#[cfg(test)]
mod tests {
    use serde::{Deserialize, de::IntoDeserializer, de::value::Error};

    use super::*;

    /// The command line and the settings file must accept the same words.
    fn assert_names_match_the_file<T>()
    where
        T: Choice + Default + PartialEq + std::fmt::Debug + for<'a> Deserialize<'a>,
    {
        for option in T::default().options() {
            let mut selected = T::default();
            selected.select(option.name).expect("its own name");

            let read: Result<T, Error> = T::deserialize(option.name.into_deserializer());

            assert_eq!(read, Ok(selected));
        }
    }

    #[test]
    fn options_have_the_name_used_in_the_file() {
        assert_names_match_the_file::<Upscaler>();
        assert_names_match_the_file::<VideoQuality>();
        assert_names_match_the_file::<Network>();
        assert_names_match_the_file::<MotionSearch>();
        assert_names_match_the_file::<Style>();
        assert_names_match_the_file::<StabilityMethod>();
        assert_names_match_the_file::<SizeLimit>();
        assert_names_match_the_file::<OutputSize>();
        assert_names_match_the_file::<SourceRange>();
        assert_names_match_the_file::<LutInput>();
    }
}
