use egui::{CornerRadius, Frame, Label, Margin, Ui};

use super::{
    kit::{button::Button, collapsible::Collapsible, icon::Icon, tooltip::WithTooltip},
    setting_row,
    state::{Intent, PanelState},
    theme::{self, Weight, color, height, radius},
};
use crate::domain::{setting_catalog::SettingKey, setting_key::NO_LIMIT, step::Step};

/// How this desktop writes a key binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyBindings {
    HyprlandLua,
    HyprlandConf,
    /// Only the commands: the user knows where to put them.
    Commands,
}

impl KeyBindings {
    fn line(self, keys: &str, command: &str) -> String {
        let mut parts: Vec<&str> = keys.split('+').map(str::trim).filter(|part| !part.is_empty()).collect();
        let Some(last) = parts.pop() else { return command.to_owned() };

        match self {
            Self::HyprlandLua => {
                parts.push(last);
                format!("hl.bind(\"{}\", hl.dsp.exec_cmd(\"{command}\"))", parts.join(" + "))
            }
            Self::HyprlandConf => format!("bind = {}, {last}, exec, {command}", parts.join(" ")),
            Self::Commands => command.to_owned(),
        }
    }

    fn intro(self) -> &'static str {
        match self {
            Self::HyprlandLua => "Type the keys you want, then copy the line into hyprland.lua.",
            Self::HyprlandConf => "Type the keys you want, then copy the line into hyprland.conf.",
            Self::Commands => "Bind these commands to keys in your system settings.",
        }
    }
}

/// What the key is for. `None` for a setting that is no key.
fn command(key: SettingKey) -> Option<&'static str> {
    match key {
        SettingKey::KeysStart => Some("silmaril toggle"),
        SettingKey::KeysCompare => Some("silmaril compare"),
        SettingKey::KeysNextPreset => Some("silmaril preset next"),
        SettingKey::KeysNeural => Some("silmaril set neural.enabled toggle"),
        SettingKey::KeysScreenshot => Some("silmaril screenshot"),
        _ => None,
    }
}

pub fn show(ui: &mut Ui, bindings: KeyBindings, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let words = Step::Shortcuts.words();
    let changed = Step::Shortcuts.changed(&state.settings);
    let note = if changed > 0 { format!("{changed} changed") } else { String::new() };

    Collapsible { title: words.title, note: &note, is_open_at_first: false, help: words.hint }.show(ui, |ui| {
        ui.label(theme::muted(format!("{} {}", words.detail, bindings.intro())));

        for key in Step::Shortcuts.keys() {
            let Some(command) = command(key) else { continue };
            let purpose = key.definition().label;

            ui.add_space(theme::GAP);
            if bindings == KeyBindings::Commands {
                ui.label(theme::text(purpose, theme::SM, Weight::Medium));
            } else {
                setting_row::show(ui, key, state, intents);
            }
            let typed = key.value_text(&state.settings);
            let keys = if typed == NO_LIMIT { "" } else { &typed };
            ui.horizontal(|ui| line(ui, purpose, &bindings.line(keys, command)));
        }
    });
}

fn line(ui: &mut Ui, purpose: &str, line: &str) {
    let code = Frame::new()
        .fill(color::MUTED)
        .corner_radius(CornerRadius::same(radius::MD))
        .inner_margin(Margin::symmetric(8, 6));
    let width = ui.available_width() - height::SM - theme::GAP - 16.0;

    code.show(ui, |ui| {
        ui.set_width(width);
        ui.add(Label::new(theme::text(line, theme::XS, Weight::Mono)).truncate());
    });
    if Button::icon(Icon::Copy, &format!("Copy: {purpose}"))
        .show(ui)
        .tooltip(format!("Copies this line: {line}"))
        .clicked()
    {
        ui.ctx().copy_text(line.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use silmaril_settings::Settings;

    use super::*;
    use crate::presentation::cli::Cli;

    /// A reminder of a command that does not exist would be worse than none.
    #[test]
    fn every_key_has_a_command_that_exists() {
        for key in Step::Shortcuts.keys() {
            let command = command(key).unwrap_or_else(|| panic!("{} does nothing", key.name()));
            assert!(Cli::try_parse_from(command.split(' ')).is_ok(), "{command}");

            if let Some(change) = command.strip_prefix("silmaril set ") {
                let (name, value) = change.split_once(' ').expect("a value");
                let setting = SettingKey::parse(name).expect("a setting");
                setting.write_text(&mut Settings::default(), value).expect("a value it takes");
            }
        }
    }

    #[test]
    fn the_typed_keys_are_written_as_the_desktop_wants_them() {
        let typed = "SUPER+ SHIFT + F9";

        assert_eq!(
            KeyBindings::HyprlandConf.line(typed, "silmaril toggle"),
            "bind = SUPER SHIFT, F9, exec, silmaril toggle"
        );
        assert_eq!(
            KeyBindings::HyprlandLua.line(typed, "silmaril toggle"),
            "hl.bind(\"SUPER + SHIFT + F9\", hl.dsp.exec_cmd(\"silmaril toggle\"))"
        );
        assert_eq!(KeyBindings::HyprlandConf.line("", "silmaril toggle"), "silmaril toggle");
    }
}
