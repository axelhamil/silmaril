//! What a frame goes through: the blocks that have something to do, in the order of the settings, and the size of the
//! picture each one gets.

use silmaril_settings::{Block, Color, Detail, Settings};

use crate::grade::has_grade;
use crate::layout::{Size, output_size};
use crate::local::has_local;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    /// The blocks with passes of their own, each with the size of the picture it is given.
    pub steps: Vec<(Block, Size)>,
    /// The size once [`Block::Upscale`] ran.
    pub output: Size,
    /// The last blocks, when the final draw can do them on its way.
    pub in_present: Vec<Block>,
}

impl Plan {
    /// `shown` is the size the picture takes in the target.
    pub fn new(settings: &Settings, source: Size, shown: Size) -> Self {
        if !settings.enabled {
            return Self { steps: Vec::new(), output: shown, in_present: Vec::new() };
        }

        let output = output_size(shown, settings.output_size.lines());
        let mut size = source;
        let mut steps = Vec::new();
        for block in settings.order.blocks().filter(|block| has_work(*block, settings)) {
            steps.push((block, size));
            if block == Block::Upscale {
                size = output;
            }
        }

        let mut in_present = Vec::new();
        for block in [Block::Color, Block::Sharpness] {
            // The final draw also stretches the picture, and sharpening needs the pixels as they were before.
            let is_possible = match block {
                Block::Color => !has_own_grade(settings),
                _ => output == shown,
            };
            if is_possible && steps.pop_if(|(last, _)| *last == block).is_some() {
                in_present.push(block);
            }
        }
        Self { steps, output, in_present }
    }

    /// The size of the picture `block` is given, when it runs.
    pub fn size_at(&self, block: Block) -> Option<Size> {
        self.steps.iter().find(|(other, _)| *other == block).map(|(_, size)| *size)
    }

    pub fn is_in_present(&self, block: Block) -> bool {
        self.in_present.contains(&block)
    }
}

/// The upscaler decides by itself, from the sizes.
fn has_work(block: Block, settings: &Settings) -> bool {
    let Settings { neural, detail, color, .. } = settings;
    match block {
        Block::Denoise => has_noise_to_remove(detail) || detail.edge_smoothing > 0.0,
        Block::Restore => detail.restore,
        Block::Neural => neural.enabled && neural.intensity > 0.0,
        Block::Deband => detail.deband > 0.0,
        Block::Upscale => true,
        Block::Sharpness => detail.sharpness > 0.0,
        Block::Color => *color != Color::default() || has_own_grade(settings),
    }
}

pub(crate) fn has_noise_to_remove(detail: &Detail) -> bool {
    detail.denoise + detail.low_light + detail.color_noise > 0.0
}

/// Whether the colors need passes of their own, which the final draw cannot do.
fn has_own_grade(settings: &Settings) -> bool {
    has_local(&settings.local) || has_grade(settings)
}

#[cfg(test)]
mod tests {
    use silmaril_settings::{Order, OutputSize};

    use super::*;

    const HD: Size = (1920, 1080);
    const UHD: Size = (3840, 2160);

    fn everything(order: &[Block]) -> Settings {
        Settings {
            order: Order::repaired(order.iter().copied()),
            detail: Detail { denoise: 0.5, restore: true, deband: 0.5, ..Detail::default() },
            color: Color { warmth: 0.5, ..Color::default() },
            ..Settings::default()
        }
    }

    #[test]
    fn by_default_the_final_draw_sharpens_and_grades() {
        let plan = Plan::new(&everything(&[]), HD, UHD);

        let steps =
            [Block::Denoise, Block::Restore, Block::Neural, Block::Deband, Block::Upscale].map(|block| (block, HD));
        assert_eq!(plan.steps, steps);
        assert_eq!(plan.in_present, [Block::Color, Block::Sharpness]);
    }

    #[test]
    fn a_block_gets_the_picture_of_the_ones_before_it() {
        let order = [
            Block::Sharpness,
            Block::Upscale,
            Block::Neural,
            Block::Color,
            Block::Denoise,
            Block::Restore,
            Block::Deband,
        ];

        let plan = Plan::new(&everything(&order), HD, UHD);

        let sizes = [HD, HD, UHD, UHD, UHD, UHD, UHD];
        assert_eq!(plan.steps, order.into_iter().zip(sizes).collect::<Vec<_>>());
        assert!(plan.in_present.is_empty());
    }

    #[test]
    fn a_smaller_output_is_sharpened_before_it_is_stretched() {
        let settings = Settings { output_size: OutputSize::Lines1440, ..everything(&[]) };

        let plan = Plan::new(&settings, HD, UHD);

        assert_eq!(plan.steps.last(), Some(&(Block::Sharpness, (2560, 1440))));
        assert_eq!(plan.in_present, [Block::Color]);
    }

    #[test]
    fn a_neutral_block_is_not_in_the_plan() {
        let settings = Settings { detail: Detail { sharpness: 0.0, ..Detail::default() }, ..Settings::default() };

        let plan = Plan::new(&settings, HD, UHD);

        assert_eq!(plan.steps, [(Block::Neural, HD), (Block::Upscale, HD)]);
        assert!(plan.in_present.is_empty());
    }
}
