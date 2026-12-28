//! Every setting, defined once: its name, its place, its values and its words. The command line and the panel both read
//! this list. To add a setting, add its field in `silmaril-settings` and its entry here.

use silmaril_settings::{Color, Compare, Detail, Neural, Settings};

use super::{
    setting_key::{Scale, Slot},
    step::Step,
};

/// What is known about one setting. The words are those of someone who watches videos, not of the code.
pub struct Setting {
    /// The path of the setting in the file, also its name on the command line.
    pub name: &'static str,
    pub step: Step,
    pub slot: fn(&mut Settings) -> Slot<'_>,
    pub label: &'static str,
    /// What it does, in one line.
    pub hint: &'static str,
    /// What is seen when it goes up, or on. Empty for a choice, whose options explain themselves, and for the order.
    pub more: &'static str,
    /// What is seen when it goes down, or off. Empty for a choice.
    pub less: &'static str,
    pub when: &'static str,
    pub cost: &'static str,
    pub recommended: &'static str,
}

const HEIGHTS: Scale = Scale { none: "As shown", unit: "p", usual: &[480, 720, 1080, 1440, 2160] };
const FRAME_RATES: Scale = Scale { none: "No limit", unit: " fps", usual: &[24, 30, 60, 120] };

/// Lists the settings once, in the order they are shown.
macro_rules! catalog {
    ($($key:ident => $setting:expr,)+) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum SettingKey {
            $($key),+
        }

        impl SettingKey {
            pub const ALL: &'static [Self] = &[$(Self::$key),+];

            pub fn definition(self) -> &'static Setting {
                match self {
                    $(Self::$key => const { &$setting },)+
                }
            }
        }
    };
}

catalog! {
    Enabled => Setting {
        name: "enabled",
        step: Step::View,
        slot: |settings| Slot::Toggle(&mut settings.enabled),
        label: "Enhance",
        hint: "Off shows the video untouched, without stopping.",
        more: "The enhanced picture.",
        less: "The original picture.",
        when: "To check quickly what the effect changes.",
        cost: "None.",
        recommended: "On",
    },
    CompareEnabled => Setting {
        name: "compare.enabled",
        step: Step::View,
        slot: |settings| Slot::Toggle(&mut settings.compare.enabled),
        label: "Before and after",
        hint: "Shows the original on the left and the result on the right, over the video.",
        more: "Both pictures, with a line between them.",
        less: "Only the enhanced picture.",
        when: "While you choose a preset or tune a setting.",
        cost: "None.",
        recommended: "Off once you are happy with the picture",
    },
    ComparePosition => Setting {
        name: "compare.position",
        step: Step::View,
        slot: |settings| Slot::Amount(&mut settings.compare.position, Compare::POSITION),
        label: "Split position",
        hint: "Where the original ends and the result begins.",
        more: "The line goes right: more of the original.",
        less: "The line goes left: more of the result.",
        when: "To put the line on a face or on fine detail.",
        cost: "None.",
        recommended: "50%",
    },
    Order => Setting {
        name: "order",
        step: Step::Order,
        slot: |settings| Slot::Order(&mut settings.order),
        label: "Order",
        hint: "The order of the steps. Drag one by its handle to move it.",
        more: "",
        less: "",
        when: "To compare, for instance with DLSS 5 after Upscale. A line under a step warns of an order that hurts.",
        cost: "Moving DLSS 5 or Upscale can change their time. Watch the time of each step.",
        recommended: "The default order",
    },
    SourceHeight => Setting {
        name: "source-height",
        step: Step::Source,
        slot: |settings| Slot::Height(&mut settings.source_height, &HEIGHTS),
        label: "Video height",
        hint: "Automatic follows the quality of the player. The other steps work better on the real pixels of the video.",
        more: "Keeps more detail, if the video really has it, and DLSS 5 has more work.",
        less: "Faster. Below the quality of the video, detail is lost.",
        when: "When the height found is wrong. Automatic takes 1080p until it is sure. It looks at the picture and, on \
               Linux, at the sizes of the memory blocks the browser shares to show videos, never at what is in them. A \
               fixed height turns that off.",
        cost: "Sets the work of DLSS 5, up to 1080p. Above, only its size limit changes that.",
        recommended: "Automatic",
    },
    FrameLimit => Setting {
        name: "frame-limit",
        step: Step::Source,
        slot: |settings| Slot::Limit(&mut settings.frame_limit, Settings::FRAME_LIMIT, &FRAME_RATES),
        label: "Frame limit",
        hint: "How many frames per second are enhanced at most. The others are skipped.",
        more: "Smoother motion, up to the frame rate of the video.",
        less: "The graphics card rests more. Below the frame rate of the video, motion looks jerky.",
        when: "On a laptop, or when a game needs the graphics card too.",
        cost: "Lower saves power.",
        recommended: "No limit",
    },
    Denoise => Setting {
        name: "detail.denoise",
        step: Step::Denoise,
        slot: |settings| Slot::Amount(&mut settings.detail.denoise, Detail::AMOUNT),
        label: "Denoise",
        hint: "Removes the dirt left by compression: blocks, and dots that dance around edges.",
        more: "A cleaner picture. Too much makes skin look like wax.",
        less: "Keeps fine texture, and the noise with it.",
        when: "On low quality uploads and old videos.",
        cost: "Under 0.1 ms.",
        recommended: "0% on a clean video, 40% to 60% on a bad one",
    },
    Restore => Setting {
        name: "detail.restore",
        step: Step::Restore,
        slot: |settings| Slot::Toggle(&mut settings.detail.restore),
        label: "Restore lines",
        hint: "Firms up the soft or blurry lines of cartoons and anime, with a small network.",
        more: "Clean, firm lines.",
        less: "The lines as they came.",
        when: "On animation in 720p or less. Not on a sharp video, nor before Anime4K in Upscale.",
        cost: "About 0.2 ms at 1080p.",
        recommended: "Off, or on for soft animation",
    },
    NeuralEnabled => Setting {
        name: "neural.enabled",
        step: Step::Neural,
        slot: |settings| Slot::Toggle(&mut settings.neural.enabled),
        label: "DLSS 5",
        hint: "Rebuilds detail and light with a neural network from NVIDIA.",
        more: "The strongest improvement of the chain.",
        less: "The other steps go on alone, which is much lighter.",
        when: "Leave it on if your graphics card keeps up.",
        cost: "The biggest of the chain: about 5 ms per frame at 1080p on an RTX 5070 Ti.",
        recommended: "On",
    },
    Network => Setting {
        name: "neural.network",
        step: Step::Neural,
        slot: |settings| Slot::Choice(&mut settings.neural.network),
        label: "Network",
        hint: "Which of the two DLSS 5 networks does the work.",
        more: "",
        less: "",
        when: "Take Full when Small leaves plenty of time free.",
        cost: "Full takes about 1.7 times as long as Small.",
        recommended: "Small",
    },
    Style => Setting {
        name: "neural.style",
        step: Step::Neural,
        slot: |settings| Slot::Choice(&mut settings.neural.style),
        label: "Style",
        hint: "Which of the 3 looks learned by DLSS 5 it gives to the picture.",
        more: "",
        less: "",
        when: "To change the mood of a film. The two others go far from the original.",
        cost: "None.",
        recommended: "Standard",
    },
    Intensity => Setting {
        name: "neural.intensity",
        step: Step::Neural,
        slot: |settings| Slot::Amount(&mut settings.neural.intensity, Neural::INTENSITY),
        label: "Intensity",
        hint: "How much of the DLSS 5 picture is mixed with the original.",
        more: "A stronger effect. Faces can start to look unreal.",
        less: "Closer to the original.",
        when: "Lower it first if faces look wrong.",
        cost: "The same at any value.",
        recommended: "50% to 90%",
    },
    KeepColors => Setting {
        name: "neural.keep-colors",
        step: Step::Neural,
        slot: |settings| Slot::Amount(&mut settings.neural.keep_colors, Neural::KEEP_COLORS),
        label: "Keep colors",
        hint: "Keeps the colors of the video, so that DLSS 5 only changes detail and light.",
        more: "Faithful colors.",
        less: "The network recolors the picture its own way.",
        when: "Lower it only if you like the colors of DLSS 5.",
        cost: "None.",
        recommended: "100%",
    },
    StabilityMethod => Setting {
        name: "neural.stability-method",
        step: Step::Neural,
        slot: |settings| Slot::Choice(&mut settings.neural.stability_method),
        label: "Stability method",
        hint: "How the detail DLSS 5 adds is kept alike from one frame to the next.",
        more: "",
        less: "",
        when: "Take NVIDIA to see DLSS 5 work as in games, Off to compare.",
        cost: "See each method.",
        recommended: "Averaged",
    },
    Stability => Setting {
        name: "neural.stability",
        step: Step::Neural,
        slot: |settings| Slot::Amount(&mut settings.neural.stability, Neural::STABILITY),
        label: "Stability",
        hint: "How long the Averaged method remembers the detail DLSS 5 adds, which would shimmer without it.",
        more: "Steadier detail.",
        less: "The detail of each frame on its own, which can shimmer. 0% turns it off.",
        when: "Raise it if walls, hair or grass shimmer.",
        cost: "About 0.3 ms. The rest is done by a part of the graphics card made for it.",
        recommended: "80%",
    },
    Light => Setting {
        name: "neural.light",
        step: Step::Neural,
        slot: |settings| Slot::Amount(&mut settings.neural.light, Neural::LIGHT),
        label: "Light",
        hint: "How much DLSS 5 changes the light of small areas.",
        more: "More depth between light and shadow.",
        less: "Flatter, closer to the light of the video.",
        when: "Lower it if the light looks artificial.",
        cost: "None.",
        recommended: "+100%",
    },
    Texture => Setting {
        name: "neural.texture",
        step: Step::Neural,
        slot: |settings| Slot::Amount(&mut settings.neural.texture, Neural::TEXTURE),
        label: "Texture",
        hint: "How much fine detail DLSS 5 adds, on fabric, walls or leaves.",
        more: "More texture.",
        less: "Smoother surfaces.",
        when: "Lower it if the detail looks invented.",
        cost: "None.",
        recommended: "100%",
    },
    SkinTexture => Setting {
        name: "neural.skin-texture",
        step: Step::Neural,
        slot: |settings| Slot::Amount(&mut settings.neural.skin_texture, Neural::SKIN_TEXTURE),
        label: "Skin texture",
        hint: "How much fine detail DLSS 5 adds on skin. Below 0%, skin follows Texture.",
        more: "Pores and wrinkles stand out.",
        less: "Faces get smoother, down to 0%.",
        when: "Set it to 0% if faces look rough or older.",
        cost: "None.",
        recommended: "Below 0%, or 0% for smooth faces",
    },
    SizeLimit => Setting {
        name: "neural.size-limit",
        step: Step::Neural,
        slot: |settings| Slot::Choice(&mut settings.neural.size_limit),
        label: "Size limit",
        hint: "The largest picture DLSS 5 works on. The video itself is never reduced.",
        more: "",
        less: "",
        when: "Only matters above 1080p.",
        cost: "Without a limit, a 4K video takes almost 4 times as long.",
        recommended: "Automatic",
    },
    WorkScale => Setting {
        name: "neural.work-scale",
        step: Step::Neural,
        slot: |settings| Slot::Amount(&mut settings.neural.work_scale, Neural::WORK_SCALE),
        label: "Work scale",
        hint: "Size of the picture given to DLSS 5, compared with its size limit.",
        more: "Finer detail.",
        less: "Much faster, with a softer effect.",
        when: "Lower it when frames take too long, before giving DLSS 5 up.",
        cost: "At 50%, DLSS 5 takes less than half the time.",
        recommended: "100%, or 50% on a modest graphics card. NVIDIA never goes below",
    },
    Passes => Setting {
        name: "neural.passes",
        step: Step::Neural,
        slot: |settings| Slot::Count(&mut settings.neural.passes, Neural::PASSES),
        label: "Passes",
        hint: "Runs DLSS 5 again on its own result.",
        more: "A stronger effect, that quickly looks unreal.",
        less: "More natural, and faster.",
        when: "Almost never. Try the Full network first.",
        cost: "Each pass costs as much as the first.",
        recommended: "1",
    },
    Deband => Setting {
        name: "detail.deband",
        step: Step::Deband,
        slot: |settings| Slot::Amount(&mut settings.detail.deband, Detail::AMOUNT),
        label: "Deband",
        hint: "Hides the stripes in skies and dark scenes, where the color should change smoothly.",
        more: "Smoother skies. Too much can erase faint texture.",
        less: "Leaves the picture as it is.",
        when: "When you see stripes in a sky, a fog or a dark wall.",
        cost: "About 0.2 ms.",
        recommended: "0%, or 40% to 60% when you see stripes",
    },
    Upscaler => Setting {
        name: "upscaler",
        step: Step::Upscale,
        slot: |settings| Slot::Choice(&mut settings.upscaler),
        label: "Method",
        hint: "How the picture grows from the size of the video to the size of your screen.",
        more: "",
        less: "",
        when: "Take FSR 1 if frames take too long. Try Anime4K on animation. Bilinear is there to compare.",
        cost: "See each method.",
        recommended: "RTX Video, or FSR 1 without an RTX card",
    },
    RtxVideoQuality => Setting {
        name: "rtx-video-quality",
        step: Step::Upscale,
        slot: |settings| Slot::Choice(&mut settings.rtx_video_quality),
        label: "RTX Video quality",
        hint: "Which network of RTX Video enlarges and cleans the picture.",
        more: "",
        less: "",
        when: "Go down when frames take too long.",
        cost: "Each level takes more time than the one before. Watch the time per frame at the top.",
        recommended: "Automatic",
    },
    OutputSize => Setting {
        name: "output-size",
        step: Step::Upscale,
        slot: |settings| Slot::Choice(&mut settings.output_size),
        label: "Output size",
        hint: "How large the picture gets, never above the screen. The steps after this one work at that size.",
        more: "",
        less: "",
        when: "On a 4K screen, when frames take too long.",
        cost: "Fewer pixels for Upscale and for every step after it.",
        recommended: "Screen",
    },
    Sharpness => Setting {
        name: "detail.sharpness",
        step: Step::Sharpness,
        slot: |settings| Slot::Amount(&mut settings.detail.sharpness, Detail::AMOUNT),
        label: "Sharpness",
        hint: "Makes edges and texture crisper.",
        more: "Crisper. Too much draws bright lines around edges.",
        less: "Softer, more like a film.",
        when: "Lower it if you see bright lines around people or text.",
        cost: "Under 0.1 ms.",
        recommended: "40% to 90%",
    },
    Brightness => Setting {
        name: "color.brightness",
        step: Step::Color,
        slot: |settings| Slot::Amount(&mut settings.color.brightness, Color::AMOUNT),
        label: "Brightness",
        hint: "Lightens or darkens the whole picture.",
        more: "A lighter picture. Bright areas can turn white.",
        less: "A darker picture. Dark areas can turn black.",
        when: "When the whole video is too dark or too light.",
        cost: "None.",
        recommended: "0%",
    },
    Contrast => Setting {
        name: "color.contrast",
        step: Step::Color,
        slot: |settings| Slot::Amount(&mut settings.color.contrast, Color::AMOUNT),
        label: "Contrast",
        hint: "Sets how far apart dark and light areas are.",
        more: "A punchier picture.",
        less: "A flatter, softer picture.",
        when: "When the video looks grey and washed out.",
        cost: "None.",
        recommended: "0% to +10%",
    },
    Saturation => Setting {
        name: "color.saturation",
        step: Step::Color,
        slot: |settings| Slot::Amount(&mut settings.color.saturation, Color::AMOUNT),
        label: "Saturation",
        hint: "Strengthens or weakens every color.",
        more: "Stronger colors. Skin quickly turns orange.",
        less: "Paler colors, down to black and white.",
        when: "To calm a video that is too colorful. To add color, try Vibrance first.",
        cost: "None.",
        recommended: "0%",
    },
    Vibrance => Setting {
        name: "color.vibrance",
        step: Step::Color,
        slot: |settings| Slot::Amount(&mut settings.color.vibrance, Color::AMOUNT),
        label: "Vibrance",
        hint: "Strengthens the dull colors only, and spares skin.",
        more: "Livelier skies and landscapes.",
        less: "Dull colors fade further.",
        when: "To add color without spoiling faces.",
        cost: "None.",
        recommended: "0% to +20%",
    },
    Warmth => Setting {
        name: "color.warmth",
        step: Step::Color,
        slot: |settings| Slot::Amount(&mut settings.color.warmth, Color::AMOUNT),
        label: "Warmth",
        hint: "Pulls the picture towards orange or towards blue.",
        more: "Warmer, like the evening sun.",
        less: "Colder, like daylight in winter.",
        when: "When white looks blue or yellow.",
        cost: "None.",
        recommended: "0%",
    },
    Shadows => Setting {
        name: "color.shadows",
        step: Step::Color,
        slot: |settings| Slot::Amount(&mut settings.color.shadows, Color::AMOUNT),
        label: "Shadows",
        hint: "Changes the dark areas only.",
        more: "Shows what hides in the dark. Noise can show too.",
        less: "Deeper blacks.",
        when: "In night scenes, or in a bright room.",
        cost: "None.",
        recommended: "0%",
    },
    Grain => Setting {
        name: "detail.grain",
        step: Step::Output,
        slot: |settings| Slot::Amount(&mut settings.detail.grain, Detail::AMOUNT),
        label: "Film grain",
        hint: "Adds the fine grain of film, which makes areas that are too smooth look natural.",
        more: "A visible grain, like an old film.",
        less: "A clean picture.",
        when: "On films, or when faces look like plastic.",
        cost: "None.",
        recommended: "0%, or 5% to 20% on films",
    },
    ShowStats => Setting {
        name: "show-stats",
        step: Step::Output,
        slot: |settings| Slot::Toggle(&mut settings.show_stats),
        label: "Show statistics",
        hint: "Writes the frame rate and the time per frame in a corner of the video.",
        more: "The figures are visible in full screen too.",
        less: "Nothing over the video.",
        when: "While you look for the best setting your graphics card can hold.",
        cost: "None.",
        recommended: "Off",
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A setting without its explanation must not ship: the panel shows these words as they are.
    #[test]
    fn every_setting_is_explained() {
        for key in SettingKey::ALL {
            let setting = key.definition();
            let mut words = vec![setting.label, setting.hint, setting.when, setting.cost, setting.recommended];
            if !matches!((setting.slot)(&mut Settings::default()), Slot::Choice(_) | Slot::Order(_)) {
                words.extend([setting.more, setting.less]);
            }

            assert!(words.iter().all(|word| !word.trim().is_empty()), "{} lacks words", setting.name);
        }
    }
}
