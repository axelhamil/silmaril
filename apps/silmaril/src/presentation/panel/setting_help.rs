//! The tooltips, built from the words of the catalog: none is written here for one setting alone.

use silmaril_settings::Settings;

use super::{kit::tooltip::Help, state::PanelState};
use crate::domain::{
    choice::ChoiceOption, cost::Cost, session::StepTime, setting_catalog::SettingKey, setting_key::Slot, step::Step,
};

pub fn of_setting(key: SettingKey, state: &PanelState) -> Help {
    let setting = key.definition();
    let (more, less) = match key.slot(&mut Settings::default()) {
        Slot::Toggle(_) => ("On", "Off"),
        _ => ("Higher", "Lower"),
    };
    let facts = [
        (more, setting.more.to_owned()),
        (less, setting.less.to_owned()),
        ("When", setting.when.to_owned()),
        ("Cost", setting.cost.to_owned()),
        ("Default", key.shown_value(&Settings::default())),
        ("Recommended", setting.recommended.to_owned()),
    ];

    Help {
        title: setting.label.to_owned(),
        obstacle: state.machine.blocks(key, &state.settings),
        text: setting.hint.to_owned(),
        facts: facts.into_iter().filter(|(_, text)| !text.is_empty()).collect(),
    }
}

pub fn of_option(key: SettingKey, option: &ChoiceOption, state: &PanelState) -> Help {
    let own = state.machine.blocks_option(key, option.name, &state.settings).map(|obstacle| obstacle.detail.to_owned());

    Help {
        obstacle: state.machine.blocks(key, &state.settings).or(own),
        ..of_choice(option, option_cost(key, option, &state.settings))
    }
}

/// What an option costs with the other settings as they are.
pub fn option_cost(key: SettingKey, option: &ChoiceOption, settings: &Settings) -> &'static str {
    if let Some(cost) = option.cost {
        return cost;
    }

    let mut settings = settings.clone();
    settings.neural.enabled = true;
    if let Slot::Choice(value) = key.slot(&mut settings) {
        value.select(option.name);
    }

    key.definition().step.cost(&settings).label()
}

pub fn of_choice(option: &ChoiceOption, cost: &str) -> Help {
    Help {
        title: option.label.to_owned(),
        obstacle: None,
        text: format!("{}. {}", option.summary, option.detail),
        facts: vec![("Cost", format!("{cost}."))],
    }
}

pub fn of_step(step: Step, cost: Cost, time: Option<StepTime>) -> Help {
    let words = step.words();
    let fact = match time {
        Some(StepTime::WithOutput) if cost != Cost::None => {
            ("Time", "Done on the way by the last pass. The time of Output holds it.".to_owned())
        }
        _ => (cost.label(), cost.meaning().to_owned()),
    };

    Help {
        title: words.title.to_owned(),
        obstacle: None,
        text: format!("{} {}", words.hint, words.detail),
        facts: vec![fact],
    }
}
