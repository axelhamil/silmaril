use crate::domain::{
    catalog::step::Step,
    chain::order::Block,
    settings::{OutputSize, Settings, SizeLimit, Upscaler},
};

/// Why the place of `block` looks worse or costs more than it could. Any order still runs. `found` is the height of the
/// video, once known.
pub fn warning(block: Block, settings: &Settings, found: Option<u32>) -> Option<&'static str> {
    let order = settings.order;
    let is_on = |block| Step::of(block).is_on(settings);
    let is_before = |first, second| is_on(first) && is_on(second) && order.is_before(first, second);

    match block {
        Block::EdgeSmoothing if is_before(Block::Neural, block) => Some("DLSS 5 already sharpened the stairs."),
        Block::Restore if is_before(block, Block::Upscale) && settings.upscaler == Upscaler::Anime4k => {
            Some("Anime4K in Upscale does this too: with both, detail is lost.")
        }
        Block::Restore if is_before(Block::Neural, block) => Some("DLSS 5 already redrew the lines."),
        Block::Sharpness if is_before(block, Block::Neural) => Some("DLSS 5 will exaggerate sharpened edges."),
        Block::Sharpness if is_before(block, Block::Upscale) => Some("Upscale will enlarge sharpened edges."),
        Block::Color if is_before(block, Block::Neural) => Some("DLSS 5 works best on untouched colors."),
        Block::Neural if is_on(block) => neural_cost(settings, found),
        _ => None,
    }
}

/// Whether DLSS 5 works on every pixel of the enlarged picture.
pub fn is_neural_unlimited(settings: &Settings) -> bool {
    settings.order.is_before(Block::Upscale, Block::Neural)
        && settings.neural.size_limit == SizeLimit::Source
        && settings.output_size != OutputSize::Lines1080
}

fn neural_cost(settings: &Settings, found: Option<u32>) -> Option<&'static str> {
    if is_neural_unlimited(settings) {
        return Some("Very slow here without a size limit.");
    }

    let is_small = settings.source_height.lines(found).is_some_and(|height| height < SizeLimit::AUTO_LINES);
    let is_enlarged = settings.order.is_before(Block::Upscale, Block::Neural) && is_small;
    is_enlarged.then_some("Slower here: more pixels than the video.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{chain::order::Order, settings::source_height::SourceHeight};

    const NEURAL_AFTER: [Block; 6] =
        [Block::EdgeSmoothing, Block::Deband, Block::Upscale, Block::Neural, Block::Sharpness, Block::Color];

    fn ordered(blocks: &[Block]) -> Settings {
        let mut settings = Settings { order: Order::repaired(blocks.iter().copied()), ..Settings::default() };
        settings.detail.edge_smoothing = 0.5;
        settings.color.warmth = 0.2;
        settings
    }

    fn warned(settings: &Settings) -> Vec<Block> {
        Block::ALL.into_iter().filter(|block| warning(*block, settings, None).is_some()).collect()
    }

    #[test]
    fn an_order_that_looks_worse_or_costs_more_is_told_and_no_other() {
        let anime4k = |restore| {
            let mut settings = Settings { upscaler: Upscaler::Anime4k, ..ordered(&[]) };
            settings.detail.restore = restore;
            settings
        };
        let without_neural = |blocks: &[Block]| {
            let mut settings = ordered(blocks);
            settings.neural.enabled = false;
            settings
        };
        let unlimited = |output_size| {
            let mut settings = Settings { output_size, ..ordered(&NEURAL_AFTER) };
            settings.neural.size_limit = SizeLimit::Source;
            settings
        };
        let before_neural = [Block::Sharpness, Block::Color, Block::Neural, Block::EdgeSmoothing, Block::Restore];
        let of_720_lines = Settings { source_height: SourceHeight::Lines(720), ..ordered(&NEURAL_AFTER) };

        let cases: [(&str, Settings, &[Block]); 10] = [
            ("the default order", ordered(&[]), &[]),
            ("DLSS 5 after the upscale", ordered(&NEURAL_AFTER), &[]),
            (
                "what DLSS 5 should not see",
                ordered(&before_neural),
                &[Block::EdgeSmoothing, Block::Restore, Block::Sharpness, Block::Color],
            ),
            ("the same without DLSS 5", without_neural(&[Block::Color, Block::EdgeSmoothing]), &[]),
            ("sharpened then enlarged", without_neural(&[Block::Sharpness, Block::Upscale]), &[Block::Sharpness]),
            ("lines restored twice", anime4k(true), &[Block::Restore]),
            ("lines restored by Anime4K alone", anime4k(false), &[]),
            ("a small video enlarged before DLSS 5", of_720_lines, &[Block::Neural]),
            ("DLSS 5 without a size limit", unlimited(OutputSize::Screen), &[Block::Neural]),
            ("a small output", unlimited(OutputSize::Lines1080), &[]),
        ];

        for (name, settings, expected) in cases {
            assert_eq!(warned(&settings), expected, "{name}");
        }
    }

    #[test]
    fn the_height_found_counts_only_while_the_settings_follow_the_video() {
        let after = ordered(&NEURAL_AFTER);
        let whole = Settings { source_height: SourceHeight::Capture, ..after.clone() };

        assert!(warning(Block::Neural, &after, Some(720)).is_some());
        assert!(warning(Block::Neural, &after, Some(1080)).is_none());
        assert!(warning(Block::Neural, &whole, Some(720)).is_none());
    }
}
