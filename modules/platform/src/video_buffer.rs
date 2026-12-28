//! The size of a video, from the size of the buffers that hold its frames.

/// Chromium hands the frames it decodes on the processor to its GPU process as NV12, 12 bits per pixel, in shared
/// memory made of whole pages.
const PAGE: u64 = 4096;

/// The boxes a video site fits every video in, the largest side it can have in each direction.
const BOXES: [(u32, u32); 9] = [
    (256, 144),
    (426, 240),
    (640, 360),
    (854, 480),
    (1280, 720),
    (1920, 1080),
    (2560, 1440),
    (3840, 2160),
    (7680, 4320),
];
/// Sizes Twitch and others have besides, only as they are.
const OTHERS: [(u32, u32); 6] = [(1664, 936), (1600, 900), (1536, 864), (1024, 576), (852, 480), (848, 480)];
/// Wider than any film.
const WIDEST: f32 = 2.8;
/// Ratios of the videos that do not fill the width of their box.
const NARROW: [f32; 9] =
    [16.0 / 10.0, 3.0 / 2.0, 4.0 / 3.0, 5.0 / 4.0, 1.0, 4.0 / 5.0, 3.0 / 4.0, 2.0 / 3.0, 9.0 / 16.0];

/// The sizes a buffer of `bytes` can hold, the most likely first. Empty when it is not a frame.
pub fn readings(bytes: u64) -> Vec<(u32, u32)> {
    let holds = |size: &(u32, u32)| frame_bytes(*size) == bytes;

    let wide = BOXES.into_iter().filter_map(|(width, height)| {
        let lowest = (width as f32 / WIDEST) as u32;
        (lowest..=height).rev().filter(|height| height % 2 == 0).map(|height| (width, height)).find(holds)
    });
    let narrow = BOXES.into_iter().flat_map(|(long, short)| {
        NARROW.into_iter().map(move |ratio| {
            // A portrait video stands in the same box on its side.
            if ratio < 1.0 {
                (short, even(short as f32 / ratio).min(long))
            } else {
                (even(short as f32 * ratio), short)
            }
        })
    });

    wide.chain(OTHERS.into_iter().chain(narrow).filter(holds)).collect()
}

fn even(length: f32) -> u32 {
    (length / 2.0).round() as u32 * 2
}

fn frame_bytes((width, height): (u32, u32)) -> u64 {
    let pixels = u64::from(width) * u64::from(height);
    (pixels + pixels / 2).next_multiple_of(PAGE)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sizes of the buffers of Brave 159 while it played videos of these sizes.
    #[test]
    fn the_buffer_of_a_frame_tells_its_size() {
        let measured = [
            (348_160, (640, 360)),
            (618_496, (854, 480)),
            (1_384_448, (1280, 720)),
            (3_112_960, (1920, 1080)),
            (5_529_600, (2560, 1440)),
            (12_443_648, (3840, 2160)),
            (262_144, (640, 272)),
            (1_032_192, (1280, 536)),
            (9_265_152, (3840, 1608)),
        ];

        for (bytes, size) in measured {
            assert_eq!(readings(bytes).first(), Some(&size), "{bytes}");
        }
    }

    #[test]
    fn a_video_that_is_not_wide_is_read_too() {
        assert!(readings(frame_bytes((1440, 1080))).contains(&(1440, 1080)));
        assert!(readings(frame_bytes((1080, 1920))).contains(&(1080, 1920)));
        assert!(readings(frame_bytes((1664, 936))).contains(&(1664, 936)), "a stream on Twitch");
    }

    #[test]
    fn other_memory_is_not_a_frame() {
        for bytes in [0, 4096, 65_536, 4_198_400, 6_291_456] {
            assert_eq!(readings(bytes), [], "{bytes}");
        }
    }
}
