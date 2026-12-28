//! The tone curves, worked out once for each change of the settings.

use silmaril_settings::{Curve, Spline, Tone};

/// How many steps a curve is cut into, as in the shader.
pub(crate) const STEPS: usize = 1024;

/// What becomes of the light: the ends and highlights, then the 4 ranges, then the free curve.
pub(crate) fn light(tone: &Tone, free: &Curve) -> impl Fn(f32) -> f32 + use<> {
    let ranges = Spline::new(range_points(tone));
    let free = Spline::new(free.points().to_vec());
    let Tone { blacks, whites, highlights, .. } = *tone;

    move |light| {
        // Black itself stays, so that the bars of a film do.
        let dark = light * (1.0 - light).powi(8);
        let bump = 6.75 * light * light * (1.0 - light);
        let ends = light
            + blacks * dark * if blacks > 0.0 { 2.5 } else { 0.9 }
            + 0.15 * whites * light.powi(4)
            + 0.14 * highlights * bump;
        free.at(ranges.at(ends.clamp(0.0, 1.0)))
    }
}

/// The middle of each range moves by a little less than half its width, so that the curve never turns back.
fn range_points(tone: &Tone) -> Vec<[f32; 2]> {
    let bounds = [0.0, tone.split_low, tone.split_middle, tone.split_high, 1.0];
    let amounts = [tone.range_shadows, tone.range_darks, tone.range_lights, tone.range_highlights];
    let middles = bounds.windows(2).zip(amounts).map(|(ends, amount)| {
        let middle = (ends[0] + ends[1]) / 2.0;
        [middle, middle + amount * 0.45 * (ends[1] - ends[0])]
    });

    std::iter::once([0.0; 2]).chain(middles).chain([[1.0; 2]]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps() -> impl Iterator<Item = f32> {
        (0..STEPS).map(|step| step as f32 / (STEPS - 1) as f32)
    }

    #[test]
    fn a_neutral_curve_changes_nothing() {
        let curve = light(&Tone::default(), &Curve::default());

        assert!(steps().all(|value| (curve(value) - value).abs() < 1e-5));
    }

    #[test]
    fn no_setting_turns_the_curve_back() {
        for amount in [-1.0, 1.0] {
            let one_at_a_time = [
                Tone { blacks: amount, ..Tone::default() },
                Tone { whites: amount, ..Tone::default() },
                Tone { highlights: amount, ..Tone::default() },
                Tone { range_shadows: amount, range_darks: -amount, ..Tone::default() },
                Tone { range_lights: amount, range_highlights: -amount, ..Tone::default() },
            ];
            for tone in one_at_a_time {
                let curve = light(&tone, &Curve::default());
                let values: Vec<f32> = steps().map(&curve).collect();

                assert!(values.windows(2).all(|pair| pair[1] >= pair[0] - 1e-5), "{tone:?}");
                assert!(values.iter().any(|value| *value != 0.0), "{tone:?}");
            }
        }
    }
}
