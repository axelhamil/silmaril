//! Sizes of the picture at each step.

use silmaril_settings::SizeLimit;

pub(crate) type Size = (u32, u32);

/// The network needs a few blocks to look at.
const SMALLEST_WORK: u32 = 64;

/// Lines the network works on at most when it picks its size: what a fast GPU holds at 60 frames per second.
const AUTO_LINES: u32 = 1080;

/// Where the picture sits in the target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rect {
    pub origin: Size,
    pub size: Size,
}

/// The size to work at: `height` high with the ratio of the frame, never larger than the frame.
pub(crate) fn source_size(frame: Size, height: Option<u32>) -> Size {
    match height {
        Some(height) if height < frame.1 => (scaled(frame.0, height, frame.1), height.max(1)),
        _ => frame,
    }
}

/// The size the picture is enlarged to: `shown`, or less when it has more than `lines`.
pub(crate) fn output_size(shown: Size, lines: Option<u32>) -> Size {
    // The short side, as for the network: a portrait video is as wide as the same one is high on its side.
    let short = shown.0.min(shown.1);
    match lines {
        Some(lines) if lines < short => (scaled(shown.0, lines, short), scaled(shown.1, lines, short)),
        _ => shown,
    }
}

/// The size of the network. Only its change is computed there: `source`, the picture it is given, keeps its size.
pub(crate) fn work_size(source: Size, limit: SizeLimit, scale: f32) -> Size {
    // The short side, or a portrait video would get a third of what the same one gets on its side.
    let lines = source.0.min(source.1);
    let fitted = match limit {
        SizeLimit::Auto if lines > AUTO_LINES => AUTO_LINES as f32 / lines as f32,
        _ => 1.0,
    };
    let scale = fitted * scale;
    let side = |length: u32| ((length as f32 * scale).round() as u32).max(SMALLEST_WORK.min(length));
    (side(source.0), side(source.1))
}

/// The largest centred rectangle of `target` with the ratio of `frame`. A bar thinner than 2 pixels is only rounding.
pub(crate) fn letterbox(frame: Size, target: Size) -> Rect {
    let width = scaled(frame.0, target.1, frame.1).min(target.0);
    let height = scaled(frame.1, target.0, frame.0).min(target.1);
    let snap = |length: u32, full: u32| if full - length < 2 { full } else { length };
    let size = (snap(width, target.0), snap(height, target.1));

    Rect { origin: ((target.0 - size.0) / 2, (target.1 - size.1) / 2), size }
}

fn scaled(length: u32, numerator: u32, denominator: u32) -> u32 {
    let exact = f64::from(length) * f64::from(numerator) / f64::from(denominator.max(1));
    (exact.round() as u32).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_is_never_larger_than_the_frame() {
        assert_eq!(source_size((3840, 2160), Some(1080)), (1920, 1080));
        assert_eq!(source_size((1280, 720), Some(1080)), (1280, 720));
        assert_eq!(source_size((1280, 720), None), (1280, 720));
    }

    #[test]
    fn the_output_is_never_larger_than_what_is_shown() {
        assert_eq!(output_size((3840, 2160), None), (3840, 2160));
        assert_eq!(output_size((3840, 2160), Some(1440)), (2560, 1440));
        assert_eq!(output_size((1215, 2160), Some(1080)), (1080, 1920));
        assert_eq!(output_size((1920, 1080), Some(2160)), (1920, 1080));
    }

    #[test]
    fn the_automatic_work_size_only_shrinks_above_1080_lines() {
        let sizes = [(640, 360), (1920, 1080), (2560, 1080), (1080, 1920), (2560, 1440), (3840, 2160), (2160, 3840)];

        let works = sizes.map(|source| work_size(source, SizeLimit::Auto, 1.0));

        let hd = (1920, 1080);
        assert_eq!(works, [(640, 360), hd, (2560, 1080), (1080, 1920), hd, hd, (1080, 1920)]);
        assert_eq!(work_size((3840, 2160), SizeLimit::Source, 1.0), (3840, 2160));
    }

    /// The scale of a preset costs the same whatever the video.
    #[test]
    fn a_scale_is_a_share_of_the_automatic_size() {
        let on = |source| work_size(source, SizeLimit::Auto, 0.67);
        assert_eq!(on((3840, 2160)), on((1920, 1080)));
    }

    #[test]
    fn bars_go_on_the_sides_the_ratio_leaves_empty() {
        let pillars = letterbox((1920, 1080), (2560, 1080));
        assert_eq!(pillars, Rect { origin: (320, 0), size: (1920, 1080) });

        let bars = letterbox((2560, 1080), (3840, 2160));
        assert_eq!(bars, Rect { origin: (0, 270), size: (3840, 1620) });
    }

    #[test]
    fn a_rounding_error_makes_no_bar() {
        assert_eq!(letterbox((1920, 1080), (1919, 1080)).size, (1919, 1080));
        assert_eq!(letterbox((1920, 1080), (1000, 563)).size, (1000, 563));
    }
}
