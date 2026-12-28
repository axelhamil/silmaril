use crate::{Network, Neural};

/// How much of the time of a frame something takes, before any measure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cost {
    None,
    Light,
    Medium,
    Heavy,
    /// Up to its settings, with no estimate to give.
    Varies,
}

/// In milliseconds. From the second one on, DLSS 5 alone takes more than a third of a frame at 60 fps.
const MEDIUM_FROM: f32 = 2.0;
const HEAVY_FROM: f32 = 6.0;

impl Cost {
    /// The one rule for DLSS 5, whether it is shown on its step, on a network or on a preset.
    pub fn of_neural(neural: &Neural) -> Self {
        if !neural.enabled {
            return Self::None;
        }

        match neural_ms(neural) {
            ms if ms < MEDIUM_FROM => Self::Light,
            ms if ms < HEAVY_FROM => Self::Medium,
            _ => Self::Heavy,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "No cost",
            Self::Light => "Light",
            Self::Medium => "Medium",
            Self::Heavy => "Heavy",
            Self::Varies => "Varies",
        }
    }

    pub fn meaning(self) -> &'static str {
        match self {
            Self::None => "It takes no time.",
            Self::Light => "Under 2 ms per frame, on a recent graphics card.",
            Self::Medium => "2 to 6 ms per frame, on a recent graphics card.",
            Self::Heavy => "Over 6 ms per frame, a large part of its time. Watch the time per frame at the top.",
            Self::Varies => "It depends on its settings. Watch the time per frame at the top.",
        }
    }
}

/// Time of the network on a 1080p video, fitted on the times measured on an RTX 5070 Ti: a fixed part, and one that
/// follows the number of pixels.
fn neural_ms(neural: &Neural) -> f32 {
    let (fixed, by_pixels) = match neural.network {
        Network::Small => (0.88, 3.65),
        Network::Full => (1.4, 6.3),
    };

    neural.passes as f32 * (fixed + by_pixels * neural.work_scale.powi(2))
}

#[cfg(test)]
mod tests {
    use crate::Settings;

    use super::*;
    use crate::domain::catalog::step::Step;
    use crate::domain::preset::BuiltIn;

    #[test]
    fn the_estimate_follows_the_measured_times() {
        let measured = [
            (Network::Small, 1.0, 4.52),
            (Network::Small, 720.0 / 1080.0, 2.45),
            (Network::Small, 0.5, 1.82),
            (Network::Full, 1.0, 7.67),
            (Network::Full, 720.0 / 1080.0, 4.1),
        ];

        for (network, work_scale, ms) in measured {
            let estimate = neural_ms(&Neural { network, work_scale, ..Neural::default() });
            assert!((estimate - ms).abs() < 0.1 * ms, "{network:?} at {work_scale}: {estimate} for {ms}");
        }
    }

    #[test]
    fn network_passes_and_work_scale_all_count() {
        let cost =
            |network, passes, work_scale| Cost::of_neural(&Neural { network, passes, work_scale, ..Neural::default() });

        assert_eq!(cost(Network::Small, 1, 1.0), Cost::Medium);
        assert_eq!(cost(Network::Small, 1, 0.5), Cost::Light);
        assert_eq!(cost(Network::Small, 2, 1.0), Cost::Heavy);
        assert_eq!(cost(Network::Full, 1, 1.0), Cost::Heavy);
        assert_eq!(cost(Network::Full, 1, 0.67), Cost::Medium);
    }

    #[test]
    fn a_preset_costs_what_its_dlss_5_step_says_once_applied() {
        let heavy = Neural { network: Network::Full, passes: 4, ..Neural::default() };
        let off = Neural { enabled: false, ..Neural::default() };

        for neural in [Neural::default(), heavy, off] {
            let current = Settings { neural, ..Settings::default() };
            for preset in BuiltIn::ALL {
                assert_eq!(preset.cost(), Step::Neural.cost(&preset.applied_to(&current)), "{preset:?}");
            }
        }
    }
}
