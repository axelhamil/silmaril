//! Sizes of the picture at each step.

pub(crate) type Size = (u32, u32);

/// The network needs a few blocks to look at.
const SMALLEST_WORK: u32 = 64;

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

pub(crate) fn work_size(source: Size, scale: f32) -> Size {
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
