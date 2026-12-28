//! A few whole rows of the captured picture, to tell which size a video was enlarged from.

use crate::domain::layout::Size;

pub const ROWS: u32 = 96;
/// The top and the bottom hold the controls of the player.
const MARGIN: f32 = 0.06;
/// Share of the rows that count. Those that fit worst are left out: a subtitle, a button or a small player in a corner
/// is no part of the video.
const KEPT: f32 = 0.78;
/// Under this enlargement nothing can be told: every picture nearly fits.
const LEAST_ENLARGEMENT: f64 = 1.05;
/// Largest unevenness of plain bars.
const PLAIN: f32 = 1.0;

/// Rows of a picture, from top to bottom, in levels of 0 to 255.
pub struct PictureRows {
    size: Size,
    rows: Vec<Vec<f32>>,
}

impl PictureRows {
    /// Reads rows of `size`, the size of the whole picture, that are spread over its height.
    pub fn new(size: Size, rows: Vec<Vec<f32>>) -> Self {
        Self { size, rows }
    }

    /// Where the rows to read are in a picture of this height.
    pub fn positions(height: u32) -> impl Iterator<Item = u32> {
        let span = height as f32 * (1.0 - 2.0 * MARGIN);
        (0..ROWS).map(move |index| (height as f32 * MARGIN + span * index as f32 / ROWS as f32) as u32)
    }

    pub fn size(&self) -> Size {
        self.size
    }

    /// How far the picture is from being a video of this size enlarged to fill it, in levels.
    ///
    /// A browser enlarges with straight lines between the pixels of the video: at the right size, all that is left is
    /// the rounding to 8 bits, about 0.2. `None` when the video would hardly be enlarged, which leaves nothing to
    /// measure but the bars on its sides.
    pub fn misfit(&self, video: Size) -> Option<f32> {
        let shown = Shown::new(self.size, video);
        if shown.enlargement >= LEAST_ENLARGEMENT {
            let lattice = Lattice::new(&shown, video.0 as usize);
            return Some(self.typical(|row| shown.unevenness(row).max(lattice.error(shown.inside(row)))));
        }

        let bars = self.typical(|row| shown.unevenness(row));
        (bars > PLAIN).then_some(bars)
    }

    /// Root mean square of what `error` tells of the rows, without the worst.
    fn typical(&self, error: impl Fn(&[f32]) -> f64) -> f32 {
        let mut errors: Vec<f64> = self.rows.iter().map(|row| error(row)).collect();
        errors.sort_unstable_by(f64::total_cmp);
        errors.truncate((errors.len() as f32 * KEPT).ceil() as usize);

        let mean = errors.iter().sum::<f64>() / errors.len().max(1) as f64;
        mean.sqrt() as f32
    }
}

/// Where a video that fills the picture without being cut lies in each row.
struct Shown {
    enlargement: f64,
    first: usize,
    count: usize,
}

impl Shown {
    fn new((width, height): Size, video: Size) -> Self {
        let (video_width, video_height) = (f64::from(video.0.max(1)), f64::from(video.1.max(1)));
        let enlargement = f64::min(f64::from(width) / video_width, f64::from(height) / video_height);
        let shown = (video_width * enlargement).round().min(f64::from(width));

        Self { enlargement, first: ((f64::from(width) - shown) / 2.0).round() as usize, count: shown as usize }
    }

    fn inside<'a>(&self, row: &'a [f32]) -> &'a [f32] {
        row.get(self.first..self.first + self.count).unwrap_or_default()
    }

    /// Of the bars on its sides, which should be plain.
    fn unevenness(&self, row: &[f32]) -> f64 {
        let left = row.get(..self.first).unwrap_or_default();
        let right = row.get(self.first + self.count..).unwrap_or_default();

        unevenness(left).max(unevenness(right))
    }
}

/// How each pixel of a row mixes 2 neighbours of the video, with what solves the least squares of the whole row.
struct Lattice {
    mixes: Vec<Mix>,
    /// Factors of the tridiagonal system, by pixel of the video.
    upper: Vec<f64>,
    pivots: Vec<f64>,
    below: Vec<f64>,
}

struct Mix {
    left: usize,
    right: usize,
    share: f64,
}

impl Lattice {
    /// Of a video of `count` pixels a row.
    fn new(shown: &Shown, count: usize) -> Self {
        let last = count.saturating_sub(1);
        let mix = |pixel: usize| {
            let place = (pixel as f64 + 0.5) * count as f64 / shown.count as f64 - 0.5;
            let place = place.clamp(0.0, last as f64);
            let left = place as usize;
            Mix { left, right: (left + 1).min(last), share: place.fract() }
        };

        Self::factored((0..shown.count).map(mix).collect(), count)
    }

    fn factored(mixes: Vec<Mix>, count: usize) -> Self {
        // Keeps the system solvable where no pixel of the screen reads a pixel of the video.
        let mut diagonal = vec![1e-6; count];
        let mut below = vec![0.0; count];
        for Mix { left, right, share } in &mixes {
            diagonal[*left] += (1.0 - share) * (1.0 - share);
            if right != left {
                diagonal[*right] += share * share;
                below[*right] += share * (1.0 - share);
            }
        }

        let mut upper = vec![0.0; count];
        let mut pivots = diagonal;
        for index in 1..count {
            upper[index - 1] = below[index] / pivots[index - 1];
            pivots[index] -= below[index] * upper[index - 1];
        }
        Self { mixes, upper, pivots, below }
    }

    /// Mean square of what the best video row leaves, per degree of freedom: fine lattices are not favoured.
    fn error(&self, row: &[f32]) -> f64 {
        let video = self.solve(row);
        let square = |(mix, value): (&Mix, &f32)| {
            let fitted = video[mix.left] * (1.0 - mix.share) + video[mix.right] * mix.share;
            (f64::from(*value) - fitted).powi(2)
        };

        let squares: f64 = self.mixes.iter().zip(row).map(square).sum();
        squares / (self.mixes.len() - video.len()) as f64
    }

    fn solve(&self, row: &[f32]) -> Vec<f64> {
        let mut video = vec![0.0; self.pivots.len()];
        for (mix, value) in self.mixes.iter().zip(row) {
            video[mix.left] += f64::from(*value) * (1.0 - mix.share);
            video[mix.right] += f64::from(*value) * mix.share;
        }

        video[0] /= self.pivots[0];
        for index in 1..video.len() {
            video[index] = (video[index] - self.below[index] * video[index - 1]) / self.pivots[index];
        }
        for index in (1..video.len()).rev() {
            video[index - 1] -= self.upper[index - 1] * video[index];
        }
        video
    }
}

/// Mean square of the distance to the mean.
fn unevenness(bar: &[f32]) -> f64 {
    let count = bar.len().max(1) as f64;
    let mean = bar.iter().copied().map(f64::from).sum::<f64>() / count;

    bar.iter().map(|value| (f64::from(*value) - mean).powi(2)).sum::<f64>() / count
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A row of `video` pixels of noise in the middle of a frame, enlarged as a browser does, in whole levels.
    fn enlarged(frame: Size, video: u32, shown: u32) -> PictureRows {
        let mut seed = 7_u32;
        let mut noise = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as f32
        };
        let row = |_| {
            let pixels: Vec<f32> = (0..video).map(|_| noise()).collect();
            let mut row = vec![0.0; frame.0 as usize];
            for x in 0..shown {
                let place = ((x as f32 + 0.5) * video as f32 / shown as f32 - 0.5).clamp(0.0, video as f32 - 1.0);
                let (left, right) = (place as usize, (place as usize + 1).min(video as usize - 1));
                let value = pixels[left] + (pixels[right] - pixels[left]) * place.fract();
                row[((frame.0 - shown) / 2 + x) as usize] = value.round();
            }
            row
        };

        PictureRows::new(frame, (0..8).map(row).collect())
    }

    #[test]
    fn only_the_size_of_the_video_fits() {
        let rows = enlarged((3840, 2160), 1920, 3840);

        assert!(rows.misfit((1920, 1080)).is_some_and(|misfit| misfit < 0.4));
        for other in [(1280, 720), (1664, 936), (2560, 1440)] {
            assert!(rows.misfit(other).is_some_and(|misfit| misfit > 5.0), "{other:?}");
        }
        assert_eq!(rows.misfit((3840, 2160)), None, "a video that is not enlarged leaves no trace");
        assert!(rows.misfit((1440, 2560)).is_some_and(|misfit| misfit > 5.0), "but this one would leave bars");
    }

    #[test]
    fn a_video_between_black_bars_fits() {
        let rows = enlarged((3440, 1440), 1280, 2560);

        assert!(rows.misfit((1280, 720)).is_some_and(|misfit| misfit < 0.4));
        assert!(rows.misfit((1280, 536)).is_some_and(|misfit| misfit > 5.0), "as wide as the screen");
        assert!(rows.misfit((720, 1280)).is_some_and(|misfit| misfit > 5.0), "the bars would not be plain");
    }
}
