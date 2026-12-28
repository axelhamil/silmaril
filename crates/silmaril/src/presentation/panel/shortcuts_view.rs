use egui::{CollapsingHeader, Label, RichText, Ui};

use super::{theme, widgets::quiet_text};

/// How this desktop writes a key binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyBindings {
    HyprlandLua,
    HyprlandConf,
    /// Only the commands: the user knows where to put them.
    Commands,
}

const SUGGESTIONS: [(&str, &str, &str); 4] = [
    ("Start or stop on the focused window", "F9", "silmaril toggle"),
    ("Before and after", "F10", "silmaril compare"),
    ("Apply a preset", "F11", "silmaril preset cinema"),
    ("Change one setting", "F12", "silmaril set neural.enabled off"),
];

impl KeyBindings {
    fn line(self, key: &str, command: &str) -> String {
        match self {
            Self::HyprlandLua => format!("hl.bind(\"SUPER + {key}\", hl.dsp.exec_cmd(\"{command}\"))"),
            Self::HyprlandConf => format!("bind = SUPER, {key}, exec, {command}"),
            Self::Commands => command.to_owned(),
        }
    }

    fn intro(self) -> &'static str {
        match self {
            Self::HyprlandLua => "Copy a line into hyprland.lua. The keys are suggestions.",
            Self::HyprlandConf => "Copy a line into hyprland.conf. The keys are suggestions.",
            Self::Commands => "Bind these commands to keys in your system settings.",
        }
    }
}

pub fn show(ui: &mut Ui, keys: KeyBindings) {
    let title = RichText::new("Keyboard shortcuts").font(theme::heading());

    CollapsingHeader::new(title).id_salt("shortcuts").default_open(false).show_unindented(ui, |ui| {
        ui.label(quiet_text(keys.intro()));

        for (purpose, key, command) in SUGGESTIONS {
            let line = keys.line(key, command);
            ui.label(purpose);
            ui.horizontal(|ui| {
                if ui.button("Copy").on_hover_text(&line).clicked() {
                    ui.ctx().copy_text(line.clone());
                }
                let code = RichText::new(&line).monospace().color(theme::SILVER);
                ui.add(Label::new(code).truncate());
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;
    use crate::presentation::cli::Cli;

    /// A reminder of a command that does not exist would be worse than none.
    #[test]
    fn every_suggested_command_exists() {
        for (_, _, command) in SUGGESTIONS {
            assert!(Cli::try_parse_from(command.split(' ')).is_ok(), "{command}");
        }
    }
}
