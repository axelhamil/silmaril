//! The few capitals and digits of the stats line, 5x6 pixels each, packed in the 30 low bits of a `u32`.

use std::time::{Duration, Instant};

use crate::renderer::Stats;

pub(crate) const CAPACITY: usize = 64;

/// One glyph per `u32`, laid out as the `array<vec4u, 16>` of the shader.
pub(crate) type Glyphs = [[u32; 4]; CAPACITY / 4];

const REFRESH: Duration = Duration::from_millis(500);

/// The stats line. It changes twice a second, or nobody could read it.
pub(crate) struct StatsLine {
    since: Instant,
    frames: u32,
    text: String,
}

impl StatsLine {
    pub fn new() -> Self {
        Self { since: Instant::now(), frames: 0, text: String::new() }
    }

    pub fn count_frame(&mut self, stats: &Stats) {
        self.frames += 1;
        let elapsed = self.since.elapsed();
        if elapsed < REFRESH {
            return;
        }

        let rate = self.frames as f32 / elapsed.as_secs_f32();
        self.text = describe(stats, rate);
        self.since = Instant::now();
        self.frames = 0;
    }

    pub fn glyphs(&self) -> (Glyphs, usize) {
        pack(&self.text)
    }
}

fn describe(stats: &Stats, rate: f32) -> String {
    let (source, output) = (stats.source, stats.output);
    let neural = if stats.neural_ms > 0.0 { format!("  NEURAL {:.1} MS", stats.neural_ms) } else { String::new() };
    format!("{rate:.0} FPS  {:.1} MS{neural}  {}X{} > {}X{}", stats.total_ms, source.0, source.1, output.0, output.1)
}

fn pack(text: &str) -> (Glyphs, usize) {
    let mut glyphs = Glyphs::default();
    let slots = glyphs.iter_mut().flatten();
    let length = slots.zip(text.chars()).map(|(slot, character)| *slot = glyph(character)).count();
    (glyphs, length)
}

#[rustfmt::skip]
fn glyph(character: char) -> u32 {
    let rows = match character {
        '0' => [0b01110, 0b10011, 0b10101, 0b10101, 0b11001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b11111],
        '3' => [0b11110, 0b00001, 0b01110, 0b00001, 0b10001, 0b01110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b01110],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100],
        '>' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00100, 0b01000],
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001],
        'E' => [0b11111, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'X' => [0b00000, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001],
        _ => [0; 6],
    };
    rows.into_iter().fold(0, |bits, row| bits << 5 | row)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_character_of_the_line_has_a_glyph_and_the_longest_line_fits() {
        let stats = Stats { source: (3840, 2160), output: (3840, 2160), neural_ms: 128.8, total_ms: 134.9 };
        let line = describe(&stats, 144.0) + "0123456789";

        assert!(line.len() - 10 <= CAPACITY);
        assert!(line.chars().filter(|&character| character != ' ').all(|character| glyph(character) != 0));
    }
}
