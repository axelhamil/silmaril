//! What a frame goes through: the steps that have something to do, in the order of the settings, and the size of the
//! picture each one gets.

use silmaril_settings::{Settings, Step};

use crate::domain::layout::{Size, output_size};
use crate::infrastructure::wgpu::grade::has_grade;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Plan {
    /// The steps with passes of their own, each with the size of the picture it is given.
    pub steps: Vec<(Step, Size)>,
    /// The size once [`Step::Upscale`] ran.
    pub output: Size,
    /// Whether the final draw sharpens on its way, when that is the last step.
    pub sharpens_in_present: bool,
}

impl Plan {
    /// `shown` is the size the picture takes in the target.
    pub fn new(settings: &Settings, source: Size, shown: Size) -> Self {
        if !settings.enabled {
            return Self { steps: Vec::new(), output: shown, sharpens_in_present: false };
        }

        let output = output_size(shown, settings.output_size.lines());
        let mut size = source;
        let mut steps = Vec::new();
        for step in settings.order.steps().filter(|step| has_work(*step, settings)) {
            steps.push((step, size));
            if step == Step::Upscale {
                size = output;
            }
        }

        // The final draw also stretches the picture, and sharpening needs the pixels as they were before.
        let sharpens_in_present = output == shown && steps.pop_if(|(last, _)| *last == Step::Sharpness).is_some();
        Self { steps, output, sharpens_in_present }
    }

    /// The size of the picture `step` is given, when it runs.
    pub fn size_at(&self, step: Step) -> Option<Size> {
        self.steps.iter().find(|(other, _)| *other == step).map(|(_, size)| *size)
    }
}

/// The upscaler decides by itself, from the sizes.
fn has_work(step: Step, settings: &Settings) -> bool {
    let Settings { neural, detail, .. } = settings;
    match step {
        Step::EdgeSmoothing => detail.edge_smoothing > 0.0,
        Step::Restore => detail.restore,
        Step::Neural => neural.enabled && neural.intensity > 0.0,
        Step::Deband => detail.deband > 0.0,
        Step::Upscale => true,
        Step::Sharpness => detail.sharpness > 0.0,
        Step::Color => has_grade(settings),
    }
}

#[cfg(test)]
mod tests {
    use silmaril_settings::{Color, Detail, Order, OutputSize};

    use super::*;

    const HD: Size = (1920, 1080);
    const UHD: Size = (3840, 2160);

    fn everything(order: &[Step]) -> Settings {
        Settings {
            order: Order::repaired(order.iter().copied()),
            detail: Detail { edge_smoothing: 0.5, restore: true, deband: 0.5, ..Detail::default() },
            color: Color { warmth: 0.5, ..Color::default() },
            ..Settings::default()
        }
    }

    #[test]
    fn sharpening_last_is_left_to_the_final_draw() {
        let plan = Plan::new(&everything(&[Step::Upscale, Step::Color, Step::Sharpness]), HD, UHD);

        assert_eq!(plan.steps.last(), Some(&(Step::Color, UHD)));
        assert!(plan.sharpens_in_present);
    }

    #[test]
    fn a_step_gets_the_picture_of_the_ones_before_it() {
        let order = [
            Step::Sharpness,
            Step::Upscale,
            Step::Neural,
            Step::Color,
            Step::EdgeSmoothing,
            Step::Restore,
            Step::Deband,
        ];

        let plan = Plan::new(&everything(&order), HD, UHD);

        let sizes = [HD, HD, UHD, UHD, UHD, UHD, UHD];
        assert_eq!(plan.steps, order.into_iter().zip(sizes).collect::<Vec<_>>());
        assert!(!plan.sharpens_in_present);
    }

    #[test]
    fn a_smaller_output_is_sharpened_before_it_is_stretched() {
        let settings = Settings { output_size: OutputSize::Lines1440, ..everything(&[]) };

        let plan = Plan::new(&settings, HD, UHD);

        let stretched = (2560, 1440);
        assert_eq!(plan.steps[5..], [(Step::Sharpness, stretched), (Step::Color, stretched)]);
        assert!(!plan.sharpens_in_present);
    }

    #[test]
    fn a_neutral_step_is_not_in_the_plan() {
        let settings =
            Settings { detail: Detail { sharpness: 0.0, restore: false, ..Detail::default() }, ..Settings::default() };

        let plan = Plan::new(&settings, HD, UHD);

        assert_eq!(plan.steps, [(Step::Neural, HD), (Step::Upscale, HD)]);
        assert!(!plan.sharpens_in_present);
    }
}
