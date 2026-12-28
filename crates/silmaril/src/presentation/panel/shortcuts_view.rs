use egui::{CornerRadius, Frame, Label, Margin, Ui};

use super::{
    kit::{button::Button, collapsible::Collapsible, icon::Icon, tooltip::WithTooltip},
    theme::{self, Weight, color, height, radius},
};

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
    let help = "Keys that work everywhere, even with the video in full screen.";

    Collapsible { title: "Keyboard shortcuts", note: "", is_open_at_first: false, help }.show(ui, |ui| {
        ui.label(theme::muted(keys.intro()));

        for (purpose, key, command) in SUGGESTIONS {
            ui.label(theme::text(purpose, theme::SM, Weight::Medium));
            ui.horizontal(|ui| line(ui, purpose, &keys.line(key, command)));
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
