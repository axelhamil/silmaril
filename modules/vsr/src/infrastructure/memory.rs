//! How much video memory the effect takes on its first run. NVIDIA's library does not say it, and does not notice when
//! it is missing.

use anyhow::ensure;

use crate::Level;

const MIB: u64 = 1 << 20;
/// The largest step in which the library takes memory, which some sizes need once more than their neighbours.
const STEP: u64 = 256 * MIB;
/// Above it, the network works on a smaller picture.
const MOST_INPUT_PIXELS: u64 = 2_800_000;
const BYTES_PER_OUTPUT_PIXEL: u64 = 9;

/// An upper bound, for pictures from 640x360 to 3840x2160 enlarged up to 7680x4320.
pub fn needed(input: (u32, u32), output: (u32, u32), level: Level) -> u64 {
    let bytes_per_input_pixel = match level {
        Level::Low | Level::Medium => 90,
        Level::High | Level::Ultra => 215,
    };

    STEP + pixels(input).min(MOST_INPUT_PIXELS) * bytes_per_input_pixel + pixels(output) * BYTES_PER_OUTPUT_PIXEL
}

pub fn check(free: u64, needed: u64) -> anyhow::Result<()> {
    ensure!(
        free >= needed,
        "not enough video memory: RTX Video needs {} MiB, {} MiB are free",
        needed.div_ceil(MIB),
        free / MIB
    );
    Ok(())
}

fn pixels((width, height): (u32, u32)) -> u64 {
    u64::from(width) * u64::from(height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn too_little_free_memory_is_refused_with_both_figures() {
        assert!(check(700 * MIB, 700 * MIB).is_ok());

        let refusal = check(699 * MIB, 700 * MIB).expect_err("one is missing").to_string();
        assert_eq!(refusal, "not enough video memory: RTX Video needs 700 MiB, 699 MiB are free");
    }
}
