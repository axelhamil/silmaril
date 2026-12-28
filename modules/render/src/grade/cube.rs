//! Reads the look of a `.cube` file, the format of Adobe and Resolve. The file comes from anywhere: nothing in it is
//! trusted, and no size is allocated before it is checked.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use anyhow::{Context, bail, ensure};

/// A table of 129 steps with 9 digits per number takes about 70 MB.
const LARGEST_FILE: u64 = 80_000_000;
/// The tools of the trade write 17, 33 or 65.
const SIZES: std::ops::RangeInclusive<usize> = 2..=129;
/// Far above what a screen shows, and far below what the GPU cannot hold.
const LARGEST_LEVEL: f32 = 100.0;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cube {
    /// Steps along each side.
    pub size: usize,
    pub low: [f32; 3],
    pub high: [f32; 3],
    /// Red goes first, then green, then blue. The fourth number is for the GPU alone.
    pub levels: Vec<[f32; 4]>,
}

impl Cube {
    pub fn read(path: &Path) -> anyhow::Result<Self> {
        ensure!(path.is_absolute(), "the file needs its full path");
        let about = std::fs::metadata(path).context("the file cannot be read")?;
        // A pipe or a device would never end.
        ensure!(about.is_file(), "this is not a file");
        ensure!(about.len() <= LARGEST_FILE, "the file is too large for a look");

        let mut text = String::new();
        let file = File::open(path).context("the file cannot be read")?;
        file.take(LARGEST_FILE).read_to_string(&mut text).context("this is not a .cube file")?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let mut size = None;
        let (mut low, mut high) = ([0.0; 3], [1.0; 3]);
        let mut levels = Vec::new();

        for line in text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')) {
            let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            match word {
                "TITLE" => {}
                "LUT_1D_SIZE" => bail!("this look has a single curve per color, and only 3D looks are read"),
                "LUT_3D_SIZE" => {
                    let steps: usize = rest.trim().parse().context("its size is not a number")?;
                    ensure!(SIZES.contains(&steps), "its size is not from {} to {}", SIZES.start(), SIZES.end());
                    ensure!(size.is_none(), "it gives its size twice");
                    size = Some(steps);
                    levels.reserve_exact(steps.pow(3));
                }
                "DOMAIN_MIN" => low = numbers(rest)?,
                "DOMAIN_MAX" => high = numbers(rest)?,
                "LUT_3D_INPUT_RANGE" => {
                    let mut ends = rest.split_whitespace().map(number);
                    let (Some(first), Some(last)) = (ends.next(), ends.next()) else {
                        bail!("its range is not 2 numbers")
                    };
                    (low, high) = ([first?; 3], [last?; 3]);
                }
                _ => {
                    let size = size.context("its size is missing")?;
                    ensure!(levels.len() < size.pow(3), "it holds more colors than its size");
                    let [red, green, blue] = numbers(line)?;
                    levels.push([red, green, blue, 1.0]);
                }
            }
        }

        let size = size.context("this is not a .cube file")?;
        ensure!(levels.len() == size.pow(3), "it is cut short");
        ensure!(low.iter().zip(&high).all(|(low, high)| high - low > 1e-3), "its range is empty");
        Ok(Self { size, low, high, levels })
    }
}

fn numbers(text: &str) -> anyhow::Result<[f32; 3]> {
    let mut parts = text.split_whitespace().map(number);
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(red), Some(green), Some(blue), None) => Ok([red?, green?, blue?]),
        _ => bail!("a line does not hold 3 numbers"),
    }
}

fn number(text: &str) -> anyhow::Result<f32> {
    let value: f32 = text.parse().context("it holds something other than numbers")?;
    ensure!(value.is_finite(), "it holds something other than numbers");
    Ok(value.clamp(-LARGEST_LEVEL, LARGEST_LEVEL))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cube(size: usize) -> String {
        let level = |step: usize| step as f32 / (size - 1) as f32;
        let colors = (0..size.pow(3)).map(|index| {
            let (red, green, blue) = (index % size, index / size % size, index / size / size);
            format!("{} {} {}\n", level(red), level(green), level(blue))
        });
        format!("TITLE \"none\"\n# made here\nLUT_3D_SIZE {size}\n{}", colors.collect::<String>())
    }

    #[test]
    fn a_look_is_read_with_red_first() {
        let look = Cube::parse(&cube(3)).expect("a look");

        assert_eq!((look.size, look.levels.len()), (3, 27));
        assert_eq!(look.levels[1], [0.5, 0.0, 0.0, 1.0]);
        assert_eq!(look.levels[9], [0.0, 0.0, 0.5, 1.0]);
    }

    #[test]
    fn a_file_that_lies_is_refused() {
        let good = cube(2);
        let bad = [
            String::new(),
            "hello".to_owned(),
            "0 0 0".to_owned(),
            "LUT_3D_SIZE 100000".to_owned(),
            "LUT_3D_SIZE -1".to_owned(),
            "LUT_3D_SIZE 1\n0 0 0".to_owned(),
            "LUT_1D_SIZE 2\n0 0 0\n1 1 1".to_owned(),
            format!("{good}1 1 1\n"),
            format!("{good}LUT_3D_SIZE 2\n"),
            good.replace("1 1 1", "1 1"),
            good.replace("1 1 1", "1 1 nan"),
            good.replace("1 1 1", ""),
            format!("DOMAIN_MAX 0 0 0\n{good}"),
        ];

        for text in bad {
            assert!(Cube::parse(&text).is_err(), "{text}");
        }
    }

    #[test]
    fn only_a_regular_file_with_its_full_path_is_opened() {
        for path in ["look.cube", "/dev/zero", "/tmp", "/nowhere/look.cube"] {
            assert!(Cube::read(Path::new(path)).is_err(), "{path}");
        }
    }
}
