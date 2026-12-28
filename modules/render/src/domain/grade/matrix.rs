//! What a matrix can do to a color: white balance, primaries and a turn of every hue. From published formulas alone.

use silmaril_settings::{Primaries, Tone};

pub(crate) type Matrix = [[f32; 3]; 3];
type Point = [f64; 2];

/// Of Rec. 709 and sRGB.
const PRIMARIES: [Point; 3] = [[0.64, 0.33], [0.30, 0.60], [0.15, 0.06]];
const WHITE: Point = [0.3127, 0.3290];
/// Correlated color temperature of `WHITE`.
const KELVIN: f64 = 6504.0;

/// How far an amount of 1 moves the white along the light of day, in mired, about the step from noon to a studio lamp.
const MIRED: f64 = 45.0;
/// And across it, on the Duv scale.
const DUV: f64 = 0.01;

/// On linear colors: exposure in stops, white balance, then primaries.
pub(crate) fn light(warmth: f32, tone: &Tone, primaries: &Primaries) -> Matrix {
    let stops = f64::from(tone.exposure).exp2();
    let balance = white_balance(f64::from(warmth) * MIRED, f64::from(tone.tint) * DUV);
    multiply(&moved_primaries(primaries), &balance).map(|row| row.map(|part| (part * stops) as f32))
}

/// `hueRotate` of the W3C Filter Effects Module, on colors as they are written.
pub(crate) fn hue_turn(degrees: f32) -> Matrix {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [
        [0.213 + cos * 0.787 - sin * 0.213, 0.715 - cos * 0.715 - sin * 0.715, 0.072 - cos * 0.072 + sin * 0.928],
        [0.213 - cos * 0.213 + sin * 0.143, 0.715 + cos * 0.285 + sin * 0.140, 0.072 - cos * 0.072 - sin * 0.283],
        [0.213 - cos * 0.213 - sin * 0.787, 0.715 - cos * 0.715 + sin * 0.715, 0.072 + cos * 0.928 + sin * 0.072],
    ]
}

/// The adaptation of Bradford from the white of the screen to one of the CIE daylight locus, then away from the locus.
fn white_balance(mired: f64, duv: f64) -> [[f64; 3]; 3] {
    const BRADFORD: [[f64; 3]; 3] = [[0.8951, 0.2664, -0.1614], [-0.7502, 1.7135, 0.0367], [0.0389, -0.0685, 1.0296]];
    if mired == 0.0 && duv == 0.0 {
        return IDENTITY;
    }

    let from = white_at(WHITE);
    let daylight = if mired == 0.0 { WHITE } else { daylight(1e6 / (1e6 / KELVIN + mired)) };
    let to = white_at(across(daylight, mired, duv));
    let [before, after] = [from, to].map(|white| apply(&BRADFORD, white));
    let scale = std::array::from_fn(|row| {
        std::array::from_fn(|column| if row == column { after[row] / before[row] } else { 0.0 })
    });
    let adapt = multiply(&inverse(&BRADFORD), &multiply(&scale, &BRADFORD));

    let to_xyz = to_xyz(&PRIMARIES);
    multiply(&inverse(&to_xyz), &multiply(&adapt, &to_xyz))
}

/// CIE 15, from 4000 K to 25 000 K.
fn daylight(kelvin: f64) -> Point {
    let k = 1e3 / kelvin;
    let x = if kelvin <= 7000.0 {
        ((-4.607 * k + 2.9678) * k + 0.09911) * k + 0.244063
    } else {
        ((-2.0064 * k + 1.9018) * k + 0.24748) * k + 0.23704
    };
    [x, (-3.0 * x + 2.87) * x - 0.275]
}

/// Moves `white` by `duv` across the locus, in the CIE 1960 diagram. Green is below 0, magenta above.
fn across(white: Point, mired: f64, duv: f64) -> Point {
    let [near, far] = [mired - 1.0, mired + 1.0].map(|mired| to_uv(daylight(1e6 / (1e6 / KELVIN + mired))));
    let along = [far[0] - near[0], far[1] - near[1]];
    let length = along[0].hypot(along[1]);
    let [u, v] = to_uv(white);
    let (u, v) = (u + duv * along[1] / length, v - duv * along[0] / length);

    let scale = 2.0 * u - 8.0 * v + 4.0;
    [3.0 * u / scale, 2.0 * v / scale]
}

fn to_uv([x, y]: Point) -> Point {
    let scale = -2.0 * x + 12.0 * y + 3.0;
    [4.0 * x / scale, 6.0 * y / scale]
}

/// Reads the picture as if the screen had other primaries: each turns around white and moves away from it or closer.
fn moved_primaries(primaries: &Primaries) -> [[f64; 3]; 3] {
    if *primaries == Primaries::default() {
        return IDENTITY;
    }

    const TURN: f64 = 0.25;
    const REACH: f64 = 0.4;
    let Primaries { red_hue, red_saturation, green_hue, green_saturation, blue_hue, blue_saturation } = *primaries;
    let amounts = [[red_hue, red_saturation], [green_hue, green_saturation], [blue_hue, blue_saturation]];
    let moved = std::array::from_fn(|index| {
        let [hue, saturation] = amounts[index].map(f64::from);
        let [x, y] = [PRIMARIES[index][0] - WHITE[0], PRIMARIES[index][1] - WHITE[1]];
        let (sin, cos) = (hue * TURN).sin_cos();
        let scale = 1.0 + saturation * REACH;
        [WHITE[0] + scale * (x * cos - y * sin), WHITE[1] + scale * (x * sin + y * cos)]
    });
    multiply(&inverse(&to_xyz(&PRIMARIES)), &to_xyz(&moved))
}

const IDENTITY: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// The normalised primary matrix of SMPTE RP 177.
fn to_xyz(primaries: &[Point; 3]) -> [[f64; 3]; 3] {
    let columns = primaries.map(white_at);
    let rows = std::array::from_fn(|row| columns.map(|column| column[row]));
    let scales = apply(&inverse(&rows), white_at(WHITE));
    rows.map(|row| std::array::from_fn(|column| row[column] * scales[column]))
}

/// XYZ of a chromaticity, with a luminance of 1.
fn white_at([x, y]: Point) -> [f64; 3] {
    [x / y, 1.0, (1.0 - x - y) / y]
}

fn apply(matrix: &[[f64; 3]; 3], [x, y, z]: [f64; 3]) -> [f64; 3] {
    matrix.map(|row| row[0] * x + row[1] * y + row[2] * z)
}

fn multiply(one: &[[f64; 3]; 3], other: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    one.map(|row| std::array::from_fn(|column| (0..3).map(|index| row[index] * other[index][column]).sum()))
}

fn inverse(matrix: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let minor = |row: usize, column: usize| {
        let [r1, r2, c1, c2] = [(row + 1) % 3, (row + 2) % 3, (column + 1) % 3, (column + 2) % 3];
        matrix[r1][c1] * matrix[r2][c2] - matrix[r1][c2] * matrix[r2][c1]
    };
    let determinant: f64 = (0..3).map(|column| matrix[0][column] * minor(0, column)).sum();
    std::array::from_fn(|row| std::array::from_fn(|column| minor(column, row) / determinant))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::wgpu::grade::tests::references;

    #[test]
    fn the_white_balance_is_that_of_colour_science() {
        for (amounts, expected) in references(include_str!("../../../tests/references/white_balance.txt")) {
            let matrix = white_balance(f64::from(amounts[0]), 0.0);

            for (part, expected) in matrix.as_flattened().iter().zip(expected) {
                assert!((*part as f32 - expected).abs() < 2e-3, "{amounts:?}: {part} for {expected}");
            }
        }
    }

    #[test]
    fn a_tint_goes_from_green_to_magenta_and_keeps_the_light() {
        for (tint, is_green) in [(-0.01, true), (0.01, false)] {
            let [red, green, blue] = apply(&white_balance(0.0, tint), [1.0; 3]);

            assert_eq!(green > red && green > blue, is_green, "{tint}: {red} {green} {blue}");
            assert!((0.2126 * red + 0.7152 * green + 0.0722 * blue - 1.0).abs() < 1e-3);
        }
    }

    #[test]
    fn neutral_primaries_leave_every_color_and_the_others_leave_white() {
        let moved = Primaries { red_hue: 1.0, green_saturation: -1.0, blue_saturation: 1.0, ..Primaries::default() };

        assert_eq!(moved_primaries(&Primaries::default()), IDENTITY);
        assert!(apply(&moved_primaries(&moved), [1.0; 3]).iter().all(|part| (part - 1.0).abs() < 1e-9));
    }
}
