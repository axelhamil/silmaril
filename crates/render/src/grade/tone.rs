//! The parts of the tone curve: highlights, whites, shadows, blacks, then the contrast.
//!
//! A port of the `GradingTone` of OpenColorIO, video style, on its master channel:
//! <https://github.com/AcademySoftwareFoundation/OpenColorIO/tree/592a122b37467c3376f2387fbbdbe7b571fad39f/src/OpenColorIO/ops/gradingtone>.
//! SPDX-License-Identifier: BSD-3-Clause. Copyright Contributors to the OpenColorIO Project, see
//! THIRD_PARTY_NOTICES.md at the root of this crate.

const TOP: f32 = 1.0;
const BOTTOM: f32 = 0.0;
const PIVOT: f32 = 0.4;

const HIGHLIGHTS: [f32; 2] = [0.2, 1.0];
const SHADOWS: [f32; 2] = [0.0, 0.6];
const WHITES_START: f32 = 0.5;
const WHITES_WIDTH: f32 = 0.5;
const BLACKS_START: f32 = 0.4;
const BLACKS_WIDTH: f32 = 0.4;

/// Every amount is neutral at 1 and goes from 0.1 to 1.9 at most, 0.2 to 1.8 for the highlights and the shadows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Amounts {
    pub highlights: f32,
    pub whites: f32,
    pub shadows: f32,
    pub blacks: f32,
    pub contrast: f32,
}

pub(crate) fn curve(amounts: Amounts) -> impl Fn(f32) -> f32 {
    let highlights = Zone::new(HIGHLIGHTS, End::High, 2.0 - amounts.highlights);
    let shadows = Zone::new(SHADOWS, End::Low, amounts.shadows);
    // The ends follow what the zones do to them.
    let white = [WHITES_START, WHITES_START + WHITES_WIDTH].map(|light| highlights.at(light));
    let black = [BLACKS_START - BLACKS_WIDTH, BLACKS_START].map(|light| shadows.at(light));
    let whites = Whites::new(white, amounts.whites);
    let blacks = Blacks::new(black, amounts.blacks);
    let contrast = Contrast::new(amounts.contrast);

    move |light| contrast.at(blacks.at(shadows.at(whites.at(highlights.at(light)))))
}

/// A line whose slope goes from `slopes[0]` to `slopes[1]`, and stays the same on both sides.
#[derive(Clone, Copy)]
struct Bend {
    from: [f32; 2],
    to: [f32; 2],
    slopes: [f32; 2],
}

impl Bend {
    /// Starts at `low`, where it is worth `at_low`.
    fn from_low([low, high]: [f32; 2], at_low: f32, slopes: [f32; 2]) -> Self {
        Self { from: [low, high], to: [at_low, at_low + (slopes[0] + slopes[1]) * (high - low) * 0.5], slopes }
    }

    fn from_high([low, high]: [f32; 2], at_high: f32, slopes: [f32; 2]) -> Self {
        Self { from: [low, high], to: [at_high - (slopes[0] + slopes[1]) * (high - low) * 0.5, at_high], slopes }
    }

    fn at(&self, light: f32) -> f32 {
        let Self { from: [low, high], to: [at_low, at_high], slopes: [first, last] } = *self;
        if light < low {
            return at_low + (light - low) * first;
        }
        if light >= high {
            return at_high + (light - high) * last;
        }

        let part = (light - low) / (high - low);
        part * (high - low) * (part * 0.5 * (last - first) + first) + at_low
    }

    /// The light that gives `result`.
    fn inverse(&self, result: f32) -> f32 {
        let Self { from: [low, high], to: [at_low, at_high], slopes: [first, last] } = *self;
        if result < at_low {
            return low + (result - at_low) / first;
        }
        if result >= at_high {
            return high + (result - at_high) / last;
        }

        let width = high - low;
        solve(0.5 * (last - first) * width, first * width, at_low - result) * width + low
    }
}

/// The root of `a x² + b x + c` between 0 and 1.
fn solve(a: f32, b: f32, c: f32) -> f32 {
    (-2.0 * c) / ((b * b - 4.0 * a * c).max(0.0).sqrt() + b)
}

#[derive(Clone, Copy, PartialEq)]
enum End {
    Low,
    High,
}

/// Highlights or shadows: the slope changes at one end, and the curve goes back to a line at the other.
struct Zone {
    from: [f32; 3],
    to: [f32; 3],
    slopes: [f32; 2],
    amount: f32,
}

impl Zone {
    fn new([x0, x2]: [f32; 2], end: End, amount: f32) -> Self {
        let steep = if amount <= 1.0 { amount } else { 2.0 - amount }.max(0.01);
        let [m0, m2] = if end == End::Low { [steep, 1.0] } else { [1.0, steep] };
        let x1 = x0 + (x2 - x0) * 0.5;
        let y1 =
            (0.5 / (x2 - x0)) * ((2.0 * x0 + m0 * (x1 - x0)) * (x2 - x1) + (2.0 * x2 - m2 * (x2 - x1)) * (x1 - x0));

        Self { from: [x0, x1, x2], to: [x0, y1, x2], slopes: [m0, m2], amount }
    }

    fn at(&self, light: f32) -> f32 {
        if self.amount == 1.0 {
            light
        } else if self.amount < 1.0 {
            self.bent(light)
        } else {
            self.unbent(light)
        }
    }

    fn bent(&self, light: f32) -> f32 {
        let ([x0, x1, x2], [y0, y1, y2], [m0, m2]) = (self.from, self.to, self.slopes);
        if light < x0 {
            return (light - x0) * m0 + y0;
        }
        if light >= x2 {
            return (light - x2) * m2 + y2;
        }
        if light < x1 {
            let part = (light - x0) / (x1 - x0);
            return y0 * (1.0 - part * part) + y1 * part * part + m0 * (1.0 - part) * part * (x1 - x0);
        }

        let part = (light - x1) / (x2 - x1);
        y1 * (1.0 - part) * (1.0 - part) + y2 * (2.0 - part) * part + m2 * (part - 1.0) * part * (x2 - x1)
    }

    fn unbent(&self, light: f32) -> f32 {
        let ([x0, x1, x2], [y0, y1, y2], [m0, m2]) = (self.from, self.to, self.slopes);
        if light < y0 {
            return (light - y0) / m0 + x0;
        }
        if light >= y2 {
            return (light - y2) / m2 + x2;
        }
        if light < y1 {
            let b = m0 * (x1 - x0);
            return solve(y1 - y0 - b, b, y0 - light) * (x1 - x0) + x0;
        }

        let last = m2 * (x2 - x1);
        solve(y1 - y2 + last, 2.0 * y2 - 2.0 * y1 - last, y1 - light) * (x2 - x1) + x1
    }
}

struct Whites {
    bend: Bend,
    amount: f32,
}

impl Whites {
    fn new(range: [f32; 2], amount: f32) -> Self {
        let last = if amount <= 1.0 { amount } else { 2.0 - amount }.max(0.01);
        Self { bend: Bend::from_low(range, range[0], [1.0, last]), amount }
    }

    fn at(&self, light: f32) -> f32 {
        if self.amount == 1.0 {
            light
        } else if self.amount < 1.0 {
            self.bend.at(light)
        } else {
            self.lifted(light)
        }
    }

    fn lifted(&self, light: f32) -> f32 {
        let Bend { from: [x0, x1], slopes: [m0, m1], .. } = self.bend;
        let gain = (m0 + m1) * 0.5;
        let scaled = (light - x0) * gain + x0;
        if scaled < x1 {
            return (self.bend.inverse(scaled) - x0) / gain + x0;
        }

        // Past the end, a parabola goes on from the slope just before it.
        let end = (x1 - x0) / gain + x0;
        let near = x0 + (x1 - x0) * 0.99;
        let slope = 1.0 / (m0 + (near - x0) * (m1 - m0) / (x1 - x0));
        let a = 0.5 * (1.0 / m1 - slope) / (x1 - near);
        let b = 1.0 / m1 - 2.0 * a * x1;
        (a * light + b) * light + end - b * x1 - a * x1 * x1
    }
}

struct Blacks {
    bend: Bend,
    amount: f32,
}

impl Blacks {
    fn new(range: [f32; 2], amount: f32) -> Self {
        let first = if amount >= 1.0 { 2.0 - amount } else { amount }.max(0.01);
        Self { bend: Bend::from_high(range, range[1], [first, 1.0]), amount }
    }

    fn at(&self, light: f32) -> f32 {
        if self.amount == 1.0 {
            return light;
        }
        if self.amount > 1.0 {
            return self.bend.at(light);
        }

        let Bend { from: [_, x1], slopes: [m0, m1], .. } = self.bend;
        let gain = (m0 + m1) * 0.5;
        (self.bend.inverse((light - x1) * gain + x1) - x1) / gain + x1
    }
}

struct Contrast(Option<(f32, [Bend; 2])>);

impl Contrast {
    fn new(amount: f32) -> Self {
        if amount == 1.0 {
            return Self(None);
        }

        let slope = if amount > 1.0 {
            1.0 / (1.8125 - 0.8125 * amount.min(1.99))
        } else {
            0.28125 + 0.71875 * amount.max(0.01)
        };
        Self(Some((slope, [Self::low(slope), Self::high(slope)])))
    }

    fn high(slope: f32) -> Bend {
        let y0 = PIVOT + (TOP - PIVOT) * 0.25;
        let x0 = PIVOT + (y0 - PIVOT) / slope;
        let smallest = (TOP - x0) * 0.3;
        let mut last = 1.0 / slope;
        let center = (TOP - y0 - last * TOP + slope * x0) / (slope - last);
        let (mut x1, mut x2) = (x0, 2.0 * center - x0);
        if x2 > TOP {
            (x1, x2) = (2.0 * center - TOP, TOP);
        } else if x2 - x1 < smallest {
            x2 = x1 + smallest;
            let middle = (x2 + x1) * 0.5;
            last = (TOP - y0 + slope * x0 - middle * slope) / (TOP - middle);
        }
        Bend::from_low([x1, x2], y0, [slope, last])
    }

    fn low(slope: f32) -> Bend {
        let y3 = PIVOT - (PIVOT - BOTTOM) * 0.25;
        let x3 = PIVOT - (PIVOT - y3) / slope;
        let smallest = (x3 - BOTTOM) * 0.3;
        let mut first = 1.0 / slope;
        let center = (y3 - BOTTOM - slope * x3 + first * BOTTOM) / (first - slope);
        let (mut x1, mut x2) = (2.0 * center - x3, x3);
        if x1 < BOTTOM {
            (x1, x2) = (BOTTOM, 2.0 * center - BOTTOM);
        } else if x2 - x1 < smallest {
            x1 = x2 - smallest;
            let middle = (x2 + x1) * 0.5;
            first = (y3 - BOTTOM - slope * x3 + middle * slope) / (middle - BOTTOM);
        }
        Bend::from_high([x1, x2], y3, [first, slope])
    }

    fn at(&self, light: f32) -> f32 {
        let Some((slope, [low, high])) = &self.0 else { return light };
        if light < low.from[1] {
            low.at(light)
        } else if light < high.from[0] {
            (light - PIVOT) * slope + PIVOT
        } else {
            high.at(light)
        }
    }
}
