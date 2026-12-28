//! The pictures the tests feed.

use super::transfer::Picture;

pub fn flat(width: u32, height: u32, color: [u8; 4]) -> Picture {
    Picture { width, height, pixels: vec![color; (width * height) as usize] }
}

/// Every pixel differs from its neighbours, so a shift of one pixel shows.
pub fn pattern(width: u32, height: u32) -> Picture {
    let pixel = |x: u32, y: u32| [(x * 7 % 256) as u8, (y * 11 % 256) as u8, ((x * 3 + y * 5) % 256) as u8, 255];
    let pixels = (0..height).flat_map(|y| (0..width).map(move |x| pixel(x, y))).collect();
    Picture { width, height, pixels }
}

pub const CLIP: (u32, u32) = (640, 360);

pub fn picture_of(color: impl Fn(u32, u32) -> [u8; 3]) -> Picture {
    let (width, height) = CLIP;
    let pixel = |x, y| {
        let [red, green, blue] = color(x, y);
        [red, green, blue, 255]
    };
    let pixels = (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).map(|(x, y)| pixel(x, y)).collect();
    Picture { width, height, pixels }
}

/// Smooth shapes under a noise of 2 levels at most, another one for each `seed`: a still shot, once compressed.
pub fn noisy_shot(seed: u32) -> Picture {
    let level = |x: u32, y: u32| {
        let shape = 110.0 + 60.0 * (x as f32 / 23.0).sin() * (y as f32 / 17.0).cos();
        let noise = (x * 7919 + y * 104_729 + seed * 1_299_709).wrapping_mul(2_654_435_761) >> 16;
        (shape as u32 + noise % 5) as u8
    };
    picture_of(|x, y| [level(x, y); 3])
}

/// A bright textured square on a dark textured wall.
pub fn square_at(left: u32) -> Picture {
    picture_of(|x, y| {
        let texture = ((x * 13 + y * 29) % 17) as u8;
        let is_inside = (left..left + 120).contains(&x) && (120..240).contains(&y);
        let light = if is_inside { 200 } else { 40 };
        [light + texture, light, light - texture]
    })
}

/// Every tone and every hue, with edges, between a dark side and a bright one.
pub fn colorful() -> Picture {
    picture_of(|x, y| {
        let light = x as f32 / CLIP.0 as f32;
        let turn = y as f32 / CLIP.1 as f32 * std::f32::consts::TAU;
        let relief = if (x / 24 + y / 24) % 2 == 0 { 0.4 } else { 1.0 };
        let texture = ((x * 13 + y * 29) % 17) as f32;
        let color = if y < 60 { 0.0 } else { 45.0 };
        [0.0, 2.1, 4.2].map(|phase| (light * relief * (190.0 + color * (turn + phase).cos()) + texture) as u8)
    })
}
