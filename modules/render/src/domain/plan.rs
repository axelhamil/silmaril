//! What a frame goes through: the blocks that have something to do, in the order of the settings, and the size of the
//! picture each one gets.

use silmaril_settings::{Block, Settings};

use crate::domain::layout::{Size, output_size};
use crate::infrastructure::wgpu::grade::has_grade;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    /// The blocks with passes of their own, each with the size of the picture it is given.
    pub steps: Vec<(Block, Size)>,
    /// The size once [`Block::Upscale`] ran.
    pub output: Size,
    /// Whether the final draw sharpens on its way, when that is the last block.
    pub sharpens_in_present: bool,
}

impl Plan {
    /// `shown` is the size the picture takes in the target.
    pub fn new(settings: &Settings, source: Size, shown: Size) -> Self {
        if !settings.enabled {
            return Self { steps: Vec::new(), output: shown, sharpens_in_present: false };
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

        // The final draw also stretches the picture, and sharpening needs the pixels as they were before.
        let sharpens_in_present = output == shown && steps.pop_if(|(last, _)| *last == Block::Sharpness).is_some();
        Self { steps, output, sharpens_in_present }
    }

    /// The size of the picture `block` is given, when it runs.
    pub fn size_at(&self, block: Block) -> Option<Size> {
        self.steps.iter().find(|(other, _)| *other == block).map(|(_, size)| *size)
    }
}

/// The upscaler decides by itself, from the sizes.
fn has_work(block: Block, settings: &Settings) -> bool {
    let Settings { neural, detail, .. } = settings;
    match block {
        Block::EdgeSmoothing => detail.edge_smoothing > 0.0,
        Block::Restore => detail.restore,
        Block::Neural => neural.enabled && neural.intensity > 0.0,
        Block::Deband => detail.deband > 0.0,
        Block::Upscale => true,
        Block::Sharpness => detail.sharpness > 0.0,
        Block::Color => has_grade(settings),
    }
}

#[cfg(test)]
mod tests {
    use silmaril_settings::{Color, Detail, Order, OutputSize};

    use super::*;

    const HD: Size = (1920, 1080);
    const UHD: Size = (3840, 2160);

    fn everything(order: &[Block]) -> Settings {
        Settings {
            order: Order::repaired(order.iter().copied()),
            detail: Detail { edge_smoothing: 0.5, restore: true, deband: 0.5, ..Detail::default() },
            color: Color { warmth: 0.5, ..Color::default() },
            ..Settings::default()
        }
    }

    #[test]
    fn sharpening_last_is_left_to_the_final_draw() {
        let plan = Plan::new(&everything(&[Block::Upscale, Block::Color, Block::Sharpness]), HD, UHD);

        assert_eq!(plan.steps.last(), Some(&(Block::Color, UHD)));
        assert!(plan.sharpens_in_present);
    }

    #[test]
    fn a_block_gets_the_picture_of_the_ones_before_it() {
        let order = [
            Block::Sharpness,
            Block::Upscale,
            Block::Neural,
            Block::Color,
            Block::EdgeSmoothing,
            Block::Restore,
            Block::Deband,
        ];

        let plan = Plan::new(&everything(&order), HD, UHD);

        let sizes = [HD, HD, UHD, UHD, UHD, UHD, UHD];
        assert_eq!(plan.steps, order.into_iter().zip(sizes).collect::<Vec<_>>());
        assert!(!plan.sharpens_in_present);
    }

    #[test]
    fn a_smaller_output_is_sharpened_before_it_is_stretched() {
        let settings = Settings { output_size: OutputSize::Lines1440, ..everything(&[]) };

        let plan = Plan::new(&settings, HD, UHD);

        let stretched = (2560, 1440);
        assert_eq!(plan.steps[5..], [(Block::Sharpness, stretched), (Block::Color, stretched)]);
        assert!(!plan.sharpens_in_present);
    }

    #[test]
    fn a_neutral_block_is_not_in_the_plan() {
        let settings =
            Settings { detail: Detail { sharpness: 0.0, restore: false, ..Detail::default() }, ..Settings::default() };

        let plan = Plan::new(&settings, HD, UHD);

        assert_eq!(plan.steps, [(Block::Neural, HD), (Block::Upscale, HD)]);
        assert!(!plan.sharpens_in_present);
    }
}
