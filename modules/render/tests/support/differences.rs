//! How far two pictures are from each other.

use super::transfer::Picture;

pub fn largest_difference(one: &Picture, other: &Picture) -> u8 {
    let levels = one.pixels.as_flattened().iter().zip(other.pixels.as_flattened());
    levels.map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0)
}

pub fn mean_difference(one: &Picture, other: &Picture) -> f32 {
    let levels = one.pixels.as_flattened().iter().zip(other.pixels.as_flattened());
    levels.map(|(a, b)| f32::from(a.abs_diff(*b))).sum::<f32>() / one.pixels.len() as f32
}
