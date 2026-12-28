use crate::domain::{
    catalog::step::Step,
    order::Block,
    values::{OutputSize, Settings, SizeLimit, Upscaler},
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
    use crate::domain::{order::Order, source_height::SourceHeight};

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
    fn the_default_order_and_dlss_5_after_the_upscale_raise_no_warning() {
        assert!(warned(&ordered(&[])).is_empty());
        assert!(warned(&ordered(&NEURAL_AFTER)).is_empty());
    }

    #[test]
    fn what_dlss_5_should_not_see_is_told_only_while_it_acts() {
        let order = [Block::Sharpness, Block::Color, Block::Neural, Block::EdgeSmoothing];
        let mut settings = ordered(&order);
        settings.detail.restore = false;
        assert_eq!(warned(&settings), [Block::EdgeSmoothing, Block::Sharpness, Block::Color]);

        settings.detail.sharpness = 0.0;
        assert_eq!(warned(&settings), [Block::EdgeSmoothing, Block::Color]);

        settings.neural.enabled = false;
        assert!(warned(&settings).is_empty());
    }

    #[test]
    fn sharpening_before_the_upscale_is_told_without_dlss_5_too() {
        let mut settings = ordered(&[Block::Neural, Block::Sharpness, Block::Upscale]);
        settings.neural.enabled = false;

        assert_eq!(warned(&settings), [Block::Sharpness]);
    }

    #[test]
    fn restoring_lines_before_anime4k_is_told() {
        let mut settings = ordered(&[]);
        settings.detail.restore = true;
        assert!(warned(&settings).is_empty());

        settings.upscaler = Upscaler::Anime4k;
        assert_eq!(warned(&settings), [Block::Restore]);

        settings.detail.restore = false;
        assert!(warned(&settings).is_empty());
    }

    #[test]
    fn dlss_5_after_the_upscale_is_told_when_it_gets_more_work() {
        let after = ordered(&NEURAL_AFTER);

        assert_eq!(warned(&Settings { source_height: SourceHeight::Lines(720), ..after.clone() }), [Block::Neural]);
        assert!(warning(Block::Neural, &after, Some(720)).is_some(), "found by itself");
        assert!(warning(Block::Neural, &after, Some(1080)).is_none());
        let whole = Settings { source_height: SourceHeight::Capture, ..after.clone() };
        assert!(warning(Block::Neural, &whole, Some(720)).is_none(), "the settings do not follow the video");

        let mut unlimited = after;
        unlimited.neural.size_limit = SizeLimit::Source;
        assert_eq!(warned(&unlimited), [Block::Neural]);
        assert!(warned(&Settings { output_size: OutputSize::Lines1080, ..unlimited }).is_empty());
    }
}
