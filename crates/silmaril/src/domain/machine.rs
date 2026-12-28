use silmaril_settings::{Network, Settings, StabilityMethod, Upscaler};

use super::{choice::Choice, session::SessionStatus, setting_catalog::SettingKey, step::Step};

/// What this computer brings to the steps that need NVIDIA.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Machine {
    /// By name.
    pub graphics_cards: Vec<String>,
    /// Why DLSS 5 can never run here.
    pub neural_obstacle: Option<String>,
    /// Whether the graphics card lacks the optical flow, without which nothing is steadied.
    pub lacks_optical_flow: bool,
    /// The networks found in the model of the user.
    pub imported: Vec<Network>,
    pub rtx_video: RtxVideoPackage,
}

/// NVIDIA's package for RTX Video.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RtxVideoPackage {
    /// It has no use on this system.
    Unsupported,
    #[default]
    Missing,
    Installed,
}

/// Why an option cannot be picked.
pub struct OptionObstacle {
    /// In the place of its summary.
    pub short: &'static str,
    /// With what to do about it.
    pub detail: &'static str,
}

/// Where DLSS 5 stands, from what prevents it for good to what works.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NeuralStanding {
    Unsupported(String),
    NoModel,
    SwitchedOff,
    /// The chosen network is not in the imported model. Holds one that is.
    MissingNetwork(Network),
    /// It was asked for and does not run.
    Stopped(String),
    Loading,
    Running,
    /// Nothing prevents it from running.
    Ready,
}

impl NeuralStanding {
    /// What prevents DLSS 5 from running, in a few words.
    pub fn obstacle(&self) -> Option<&'static str> {
        match self {
            Self::Unsupported(_) => Some("Not on this computer"),
            Self::NoModel => Some("Import the model first"),
            Self::MissingNetwork(_) => Some("This network is not in your model"),
            Self::Stopped(_) => Some("Stopped"),
            Self::SwitchedOff | Self::Loading | Self::Running | Self::Ready => None,
        }
    }
}

impl Machine {
    pub fn standing(&self, settings: &Settings, session: Option<&SessionStatus>) -> NeuralStanding {
        if let Some(obstacle) = &self.neural_obstacle {
            return NeuralStanding::Unsupported(obstacle.clone());
        }
        let Some(available) = self.imported.first() else {
            return NeuralStanding::NoModel;
        };
        if !settings.neural.enabled {
            return NeuralStanding::SwitchedOff;
        }
        if !self.imported.contains(&settings.neural.network) {
            return NeuralStanding::MissingNetwork(*available);
        }

        match session {
            Some(session) if session.is_neural_loading => NeuralStanding::Loading,
            Some(SessionStatus { neural_off: Some(reason), .. }) => NeuralStanding::Stopped(reason.clone()),
            Some(session) if session.neural_ms > 0.0 => NeuralStanding::Running,
            _ => NeuralStanding::Ready,
        }
    }

    /// Why this setting has no effect now, and what to do about it.
    pub fn blocks(&self, key: SettingKey, settings: &Settings) -> Option<String> {
        if key == SettingKey::RtxVideoQuality {
            return self.blocks_rtx_video_quality(settings).map(str::to_owned);
        }
        if key.definition().step != Step::Neural {
            return None;
        }
        if let Some(obstacle) = &self.neural_obstacle {
            return Some(format!(
                "DLSS 5 needs Linux and an NVIDIA RTX card. On this computer: {obstacle}. Every other step works."
            ));
        }
        if self.imported.is_empty() {
            return Some("Import the DLSS 5 model first.".to_owned());
        }

        let is_off = !settings.neural.enabled && key != SettingKey::NeuralEnabled;
        if is_off {
            return Some("Turn DLSS 5 on first.".to_owned());
        }
        self.blocks_stability(key, settings).map(str::to_owned)
    }

    fn blocks_stability(&self, key: SettingKey, settings: &Settings) -> Option<&'static str> {
        let method = settings.neural.stability_method;
        match key {
            SettingKey::StabilityMethod
            | SettingKey::Stability
            | SettingKey::StabilityTolerance
            | SettingKey::MotionSearch
                if self.lacks_optical_flow =>
            {
                Some("This graphics card or its driver has no optical flow, which finds the motion of the video.")
            }
            SettingKey::Stability | SettingKey::StabilityTolerance if method != StabilityMethod::Taa => {
                Some("Choose TAA as the stability method first.")
            }
            SettingKey::Passes if method == StabilityMethod::Nvidia && settings.neural.passes == 1 => {
                Some("The NVIDIA stability method only works with 1 pass. Choose another one first.")
            }
            _ => None,
        }
    }

    fn blocks_rtx_video_quality(&self, settings: &Settings) -> Option<&'static str> {
        if let Some(obstacle) = self.rtx_video.obstacle() {
            return Some(obstacle.detail);
        }

        (settings.upscaler != Upscaler::RtxVideo).then_some("Choose RTX Video as the method first.")
    }

    pub fn blocks_option(&self, key: SettingKey, option: &str, settings: &Settings) -> Option<OptionObstacle> {
        match key {
            SettingKey::StabilityMethod if option == StabilityMethod::Nvidia.selected().name => {
                (settings.neural.passes > 1).then_some(OptionObstacle {
                    short: "Only with 1 pass",
                    detail: "NVIDIA runs its network once per frame. Set Passes to 1 first.",
                })
            }
            SettingKey::Network => self.blocks_network(option),
            SettingKey::Upscaler if option == Upscaler::RtxVideo.selected().name => self.rtx_video.obstacle(),
            _ => None,
        }
    }

    fn blocks_network(&self, name: &str) -> Option<OptionObstacle> {
        let has_it = self.imported.iter().any(|network| network.selected().name == name);

        (!has_it).then_some(OptionObstacle {
            short: "Not in your model",
            detail: "Your model does not hold this network. Import another copy of the file.",
        })
    }
}

impl RtxVideoPackage {
    fn obstacle(self) -> Option<OptionObstacle> {
        match self {
            Self::Installed => None,
            Self::Missing => Some(OptionObstacle {
                short: "Not installed yet",
                detail: "RTX Video needs a package from NVIDIA. Install it from the status card, at the top of the panel.",
            }),
            Self::Unsupported => Some(OptionObstacle {
                short: "Not on this computer",
                detail: "RTX Video needs Linux and an NVIDIA RTX card.",
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use silmaril_settings::Neural;

    use super::*;

    fn ready() -> Machine {
        Machine { imported: vec![Network::Small], ..Machine::default() }
    }

    fn settings(stability_method: StabilityMethod, passes: u32) -> Settings {
        Settings { neural: Neural { stability_method, passes, ..Neural::default() }, ..Settings::default() }
    }

    #[test]
    fn stability_says_why_it_cannot_work() {
        let blind = Machine { lacks_optical_flow: true, ..ready() };

        for key in [SettingKey::StabilityMethod, SettingKey::Stability, SettingKey::StabilityTolerance] {
            assert!(blind.blocks(key, &Settings::default()).is_some());
            assert!(ready().blocks(key, &Settings::default()).is_none());
        }
    }

    #[test]
    fn the_strength_only_serves_taa() {
        let blocks = |method| ready().blocks(SettingKey::Stability, &settings(method, 1)).is_some();

        assert!(!blocks(StabilityMethod::Taa));
        assert!(blocks(StabilityMethod::Nvidia));
        assert!(blocks(StabilityMethod::Off));
    }

    #[test]
    fn the_method_of_nvidia_excludes_several_passes() {
        let option = |passes| {
            ready().blocks_option(SettingKey::StabilityMethod, "nvidia", &settings(StabilityMethod::Taa, passes))
        };

        assert!(option(1).is_none());
        assert!(option(2).is_some());
        assert!(ready().blocks(SettingKey::Passes, &settings(StabilityMethod::Nvidia, 1)).is_some());
        assert!(ready().blocks(SettingKey::Passes, &settings(StabilityMethod::Nvidia, 2)).is_none());
    }
}
