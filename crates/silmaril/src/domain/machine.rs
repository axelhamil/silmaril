use silmaril_settings::{Choice, Network, Settings};

use super::{session::SessionStatus, setting_catalog::SettingKey, step::Step};

/// What this computer brings to DLSS 5.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Machine {
    /// Why DLSS 5 can never run here.
    pub neural_obstacle: Option<String>,
    /// The networks found in the model of the user.
    pub imported: Vec<Network>,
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
        is_off.then(|| "Turn DLSS 5 on first.".to_owned())
    }

    /// Why this option cannot be picked.
    pub fn blocks_option(&self, key: SettingKey, option: &str) -> Option<&'static str> {
        let has_it = || self.imported.iter().any(|network| network.selected().name == option);

        (key == SettingKey::Network && !has_it())
            .then_some("Your model does not hold this network. Import another copy of the file.")
    }
}
