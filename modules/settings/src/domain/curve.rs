use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// A curve through 2 to 16 points, from what comes in to what goes out, both from 0 to 1. Written `0 0, 0.5 0.6, 1 1`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub struct Curve(Vec<[f32; 2]>);

impl Curve {
    pub const EXPECTED: &'static str = "2 to 16 points such as \"0 0, 0.5 0.6, 1 1\"";
    pub const MOST_POINTS: usize = 16;
    /// Two points closer than this would be a step.
    pub const SMALLEST_GAP: f32 = 0.01;

    /// Sorts the points. `None` when they are too few, too many, not numbers or on top of each other.
    pub fn new(points: impl IntoIterator<Item = [f32; 2]>) -> Option<Self> {
        let mut points: Vec<[f32; 2]> = points.into_iter().take(Self::MOST_POINTS + 1).collect();
        if !(2..=Self::MOST_POINTS).contains(&points.len()) || points.as_flattened().iter().any(|part| part.is_nan()) {
            return None;
        }

        for part in points.as_flattened_mut() {
            *part = part.clamp(0.0, 1.0);
        }
        points.sort_by(|one, other| one[0].total_cmp(&other[0]));
        let is_spread = points.windows(2).all(|pair| pair[1][0] - pair[0][0] >= Self::SMALLEST_GAP * 0.99);
        is_spread.then_some(Self(points))
    }

    /// From left to right.
    pub fn points(&self) -> &[[f32; 2]] {
        &self.0
    }

    /// Whether what comes in goes out as it is.
    pub fn is_neutral(&self) -> bool {
        self.0.first() == Some(&[0.0; 2])
            && self.0.last() == Some(&[1.0; 2])
            && self.0.iter().all(|[from, to]| from == to)
    }
}

impl Default for Curve {
    fn default() -> Self {
        Self(vec![[0.0; 2], [1.0; 2]])
    }
}

impl FromStr for Curve {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        let point = |text: &str| {
            let mut parts = text.split_whitespace().map(str::parse);
            match (parts.next(), parts.next(), parts.next()) {
                (Some(Ok(from)), Some(Ok(to)), None) => Some([from, to]),
                _ => None,
            }
        };
        let points: Option<Vec<[f32; 2]>> = text.split(',').take(Self::MOST_POINTS + 1).map(point).collect();
        points.and_then(Self::new).ok_or(())
    }
}

/// A curve that cannot be read is a straight line: one bad value must not refuse the whole file.
impl From<String> for Curve {
    fn from(text: String) -> Self {
        text.parse().unwrap_or_default()
    }
}

impl From<Curve> for String {
    fn from(curve: Curve) -> Self {
        curve.to_string()
    }
}

impl fmt::Display for Curve {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let points: Vec<String> = self.0.iter().map(|[from, to]| format!("{from} {to}")).collect();
        formatter.write_str(&points.join(", "))
    }
}

/// Goes through every point and never past them: the PCHIP of Fritsch and Butland (1984), with the ends of Moler's
/// Numerical Computing with MATLAB, as `PchipInterpolator` of SciPy draws it.
pub struct Spline {
    points: Vec<[f32; 2]>,
    slopes: Vec<f32>,
}

impl Spline {
    /// `points` go from left to right.
    pub fn new(points: Vec<[f32; 2]>) -> Self {
        let widths: Vec<f32> = points.windows(2).map(|pair| pair[1][0] - pair[0][0]).collect();
        let secants: Vec<f32> =
            points.windows(2).zip(&widths).map(|(pair, width)| (pair[1][1] - pair[0][1]) / width).collect();
        let slope = |index: usize| match index {
            _ if secants.len() < 2 => secants.first().copied().unwrap_or(1.0),
            0 => end_slope([widths[0], widths[1]], [secants[0], secants[1]]),
            _ if index == secants.len() => {
                end_slope([widths[index - 1], widths[index - 2]], [secants[index - 1], secants[index - 2]])
            }
            _ => inner_slope([widths[index - 1], widths[index]], [secants[index - 1], secants[index]]),
        };
        let slopes = (0..points.len()).map(slope).collect();

        Self { points, slopes }
    }

    pub fn at(&self, value: f32) -> f32 {
        let next = self.points.partition_point(|[from, _]| *from <= value);
        let (Some(before), Some(after)) = (next.checked_sub(1), self.points.get(next)) else {
            let end = if next == 0 { self.points.first() } else { self.points.last() };
            return end.map_or(value, |[_, to]| *to);
        };

        let [from, low] = self.points[before];
        let [to, high] = *after;
        let width = to - from;
        let part = (value - from) / width;
        let (squared, cubed) = (part * part, part * part * part);
        low * (2.0 * cubed - 3.0 * squared + 1.0)
            + self.slopes[before] * width * (cubed - 2.0 * squared + part)
            + high * (3.0 * squared - 2.0 * cubed)
            + self.slopes[next] * width * (cubed - squared)
    }
}

/// The harmonic mean of the slopes on both sides, weighted by their widths.
fn inner_slope([before_width, after_width]: [f32; 2], [before, after]: [f32; 2]) -> f32 {
    if before * after <= 0.0 {
        return 0.0;
    }

    let (first, second) = (2.0 * after_width + before_width, after_width + 2.0 * before_width);
    (first + second) / (first / before + second / after)
}

/// From the slope at an end and the one beside it.
fn end_slope([width, next_width]: [f32; 2], [slope, next]: [f32; 2]) -> f32 {
    let guess = ((2.0 * width + next_width) * slope - width * next) / (width + next_width);
    if guess * slope <= 0.0 {
        0.0
    } else if slope * next <= 0.0 && guess.abs() > 3.0 * slope.abs() {
        3.0 * slope
    } else {
        guess
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_curve_survives_being_written() {
        let curve: Curve = "1 0.9, 0 0.1,0.5 0.75".parse().expect("a curve");

        assert_eq!(curve.points(), [[0.0, 0.1], [0.5, 0.75], [1.0, 0.9]]);
        assert_eq!(curve.to_string().parse(), Ok(curve));
    }

    #[test]
    fn what_is_not_a_curve_is_refused_and_a_file_falls_back_on_a_line() {
        for text in ["", "0 0", "0 0, 1", "0 0, 0 1", "0 0, nan 1, 1 1", "a b, c d", "0 0 0, 1 1 1"] {
            assert_eq!(text.parse::<Curve>(), Err(()), "{text}");
            assert!(Curve::from(text.to_owned()).is_neutral());
        }
        let too_many = (0..40).map(|index| format!("{} 0", index as f32 / 40.0)).collect::<Vec<_>>().join(",");
        assert_eq!(too_many.parse::<Curve>(), Err(()));
    }

    #[test]
    fn a_free_curve_goes_through_its_points() {
        let points = vec![[0.0, 0.1], [0.3, 0.6], [0.6, 0.6], [1.0, 0.9]];
        let spline = Spline::new(points.clone());

        for [from, to] in points {
            assert!((spline.at(from) - to).abs() < 1e-5);
        }
        assert!((spline.at(0.45) - 0.6).abs() < 1e-5, "flat between two equal points");
    }
}
