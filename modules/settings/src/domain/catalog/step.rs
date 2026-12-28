use crate::domain::catalog::SettingKey;
use crate::domain::catalog::choice::Choice;
use crate::domain::catalog::key::Slot;
use crate::domain::chain_advice::is_neural_unlimited;
use crate::domain::cost::Cost;
use crate::{Block, Order, Settings, Upscaler};

/// Values written on the card of a step.
const MOST_IN_SUMMARY: usize = 3;

/// A stage in the life of a picture, with the settings that act there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    /// The order of the others, not a stage itself.
    Order,
    Source,
    EdgeSmoothing,
    Restore,
    Neural,
    Deband,
    Upscale,
    Sharpness,
    Color,
    Output,
    /// What is looked at, not a change of the picture.
    View,
    /// The keys written in the lines to copy.
    Shortcuts,
}

pub struct StepWords {
    pub title: &'static str,
    /// What it does, in one line.
    pub hint: &'static str,
    pub detail: &'static str,
}

impl Step {
    /// The stages, in the order the picture goes through them.
    pub fn in_order(order: Order) -> impl Iterator<Item = Self> + Clone {
        let blocks = order.blocks().map(Self::of).collect::<Vec<_>>();

        std::iter::once(Self::Source).chain(blocks).chain([Self::Output])
    }

    pub fn of(block: Block) -> Self {
        match block {
            Block::EdgeSmoothing => Self::EdgeSmoothing,
            Block::Restore => Self::Restore,
            Block::Neural => Self::Neural,
            Block::Deband => Self::Deband,
            Block::Upscale => Self::Upscale,
            Block::Sharpness => Self::Sharpness,
            Block::Color => Self::Color,
        }
    }

    /// `None` for a stage that keeps its place.
    pub fn block(self) -> Option<Block> {
        Block::ALL.into_iter().find(|block| Self::of(*block) == self)
    }

    pub fn words(self) -> StepWords {
        match self {
            Self::Order => StepWords {
                title: "Order",
                hint: "Which step works on the result of which.",
                detail: "The source always comes first and the output last.",
            },
            Self::Source => StepWords {
                title: "Source",
                hint: "Takes the picture of the window, at the real size of the video.",
                detail: "The browser stretches the video to fill the screen. This step undoes it, so that the next ones \
                         work on real pixels.",
            },
            Self::EdgeSmoothing => StepWords {
                title: "Edge smoothing",
                hint: "Smooths the stairs of slanted lines, as in games.",
                detail: "It belongs before DLSS 5, which would sharpen the stairs.",
            },
            Self::Restore => StepWords {
                title: "Restore lines",
                hint: "Firms up soft lines, before DLSS 5 and Upscale work on them.",
                detail: "A small network made for drawings, that suits films too. On a video that is already sharp, it \
                         moves a little away from the source: turn it off if lines look overdrawn.",
            },
            Self::Neural => StepWords {
                title: "DLSS 5",
                hint: "A neural network from NVIDIA rebuilds detail and light.",
                detail: "The strongest step, and the one that takes the most time. The others work without it.",
            },
            Self::Deband => StepWords {
                title: "Deband",
                hint: "Hides the stripes in skies and dark scenes.",
                detail: "It belongs after DLSS 5, which can bring stripes back.",
            },
            Self::Upscale => StepWords {
                title: "Upscale",
                hint: "Enlarges the picture, up to the size of your screen.",
                detail: "A 1080p video has 4 times fewer pixels than a 4K screen: this step draws the missing ones.",
            },
            Self::Sharpness => StepWords {
                title: "Sharpness",
                hint: "Makes the picture crisp.",
                detail: "It belongs after Upscale, so that it works on the pixels you see.",
            },
            Self::Color => StepWords {
                title: "Color",
                hint: "Changes the light and the colors to your taste.",
                detail: "Everything is neutral at 0%.",
            },
            Self::Output => StepWords {
                title: "Output",
                hint: "The last touches before the screen.",
                detail: "Film grain, and the figures written over the video.",
            },
            Self::View => StepWords {
                title: "View",
                hint: "What you look at: the result, the original, or both.",
                detail: "None of this changes the enhanced picture.",
            },
            Self::Shortcuts => StepWords {
                title: "Keyboard shortcuts",
                hint: "Keys that work everywhere, even with the video in full screen.",
                detail: "Your desktop listens to the keys, not Silmaril: each line goes in its settings.",
            },
        }
    }

    /// Whether it changes the picture. The others are drawn elsewhere than in the chain.
    pub fn is_of_the_chain(self) -> bool {
        !matches!(self, Self::View | Self::Shortcuts)
    }

    pub fn keys(self) -> impl Iterator<Item = SettingKey> {
        SettingKey::ALL.iter().copied().filter(move |key| key.definition().step == self)
    }

    /// The setting that turns the whole step on and off, for a step that has one.
    pub fn switch(self) -> Option<SettingKey> {
        match self {
            Self::Restore => Some(SettingKey::Restore),
            Self::Neural => Some(SettingKey::NeuralEnabled),
            _ => None,
        }
    }

    /// Turns the whole step on or off. Nothing happens to a step without a switch.
    pub fn turn(self, settings: &mut Settings, is_on: bool) {
        if let Some(Slot::Toggle(value)) = self.switch().map(|key| key.slot(settings)) {
            *value = is_on;
        }
    }

    pub fn is_on(self, settings: &Settings) -> bool {
        match self {
            Self::Order | Self::Source | Self::Upscale | Self::Output | Self::View | Self::Shortcuts => true,
            Self::Neural => settings.neural.enabled,
            Self::Restore => settings.detail.restore,
            Self::EdgeSmoothing => settings.detail.edge_smoothing > 0.0,
            Self::Deband => settings.detail.deband > 0.0,
            Self::Sharpness => settings.detail.sharpness > 0.0,
            // Neutral by default, whatever the number of its default values.
            Self::Color => self.changed(settings) > 0,
        }
    }

    /// What it does at these settings, in a few words.
    /// `found` is the height of the video, once known.
    pub fn summary(self, settings: &Settings, found: Option<u32>) -> String {
        if !self.is_on(settings) {
            return "Off".to_owned();
        }

        match self {
            Self::Source => {
                let limit = settings.frame_limit.map(|_| SettingKey::FrameLimit.shown_value(settings));
                let height = SettingKey::SourceHeight.shown_value(settings);
                let found = found.filter(|_| settings.source_height.is_automatic()).map(found_words);
                [Some(height), found, limit].into_iter().flatten().collect::<Vec<_>>().join(", ")
            }
            Self::Neural => {
                let neural = &settings.neural;
                format!(
                    "{} network at {}",
                    neural.network.selected().label,
                    SettingKey::Intensity.shown_value(settings)
                )
            }
            Self::Upscale => {
                let quality = (settings.upscaler == Upscaler::RtxVideo).then_some(SettingKey::RtxVideoQuality);
                let size = settings.output_size.lines().map(|_| SettingKey::OutputSize);
                let keys = [Some(SettingKey::Upscaler), quality, size];
                keys.into_iter().flatten().map(|key| key.shown_value(settings)).collect::<Vec<_>>().join(", ")
            }
            // Drawn apart, without a card.
            Self::View | Self::Shortcuts => String::new(),
            Self::Order => SettingKey::Order.shown_value(settings),
            Self::Restore => SettingKey::Restore.shown_value(settings),
            Self::Deband => SettingKey::Deband.shown_value(settings),
            Self::Sharpness => SettingKey::Sharpness.shown_value(settings),
            Self::EdgeSmoothing => SettingKey::EdgeSmoothing.shown_value(settings),
            Self::Color | Self::Output => self.active_amounts(settings),
        }
    }

    fn active_amounts(self, settings: &Settings) -> String {
        let is_active = |key: &SettingKey| {
            let is_number = matches!(key.slot(&mut settings.clone()), Slot::Amount(..) | Slot::Measure(..));
            is_number && !key.is_neutral(settings) && !key.is_default(settings)
        };
        let words = |key: SettingKey| format!("{} {}", key.definition().label, key.shown_value(settings));
        let active: Vec<String> = self.keys().filter(is_active).map(words).collect();

        match active.as_slice() {
            [] => changed_words(self.changed(settings)).unwrap_or_else(|| "Nothing added".to_owned()),
            all if all.len() <= MOST_IN_SUMMARY => all.join(", "),
            all => format!("{} and {} more", all[..MOST_IN_SUMMARY].join(", "), all.len() - MOST_IN_SUMMARY),
        }
    }

    pub fn cost(self, settings: &Settings) -> Cost {
        if !self.is_on(settings) {
            return Cost::None;
        }

        match self {
            Self::Neural if is_neural_unlimited(settings) => Cost::Heavy,
            Self::Neural => Cost::of_neural(&settings.neural),
            Self::Upscale if settings.upscaler == Upscaler::RtxVideo => Cost::Varies,
            Self::Order | Self::View | Self::Shortcuts => Cost::None,
            _ => Cost::Light,
        }
    }

    pub fn changed(self, settings: &Settings) -> usize {
        self.keys().filter(|key| !key.is_default(settings)).count()
    }

    pub fn reset(self, settings: &mut Settings) {
        self.keys().for_each(|key| key.reset(settings));
    }
}
/// Beside a title, for the settings that no longer have their default value.
pub fn changed_words(count: usize) -> Option<String> {
    (count > 0).then(|| format!("{count} changed"))
}

/// Beside a height that follows the video.
pub fn found_words(height: u32) -> String {
    format!("{height}p found")
}
