use egui::{Button, CollapsingHeader, Key, Response, RichText, TextEdit, Ui, vec2};

use super::{
    option_cell::{OptionCell, option_grid},
    state::{Intent, PanelState, PresetEdit},
    theme,
    widgets::{chip, quiet_text},
};
use crate::domain::{
    preset::{BuiltIn, Preset},
    setting_key::Section,
};

const SAVE_WIDTH: f32 = 110.0;

pub fn show(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let title = RichText::new("Presets").font(theme::heading());

    CollapsingHeader::new(title).id_salt("presets").default_open(true).show_unindented(ui, |ui| {
        built_in(ui, state, intents);
        for preset in state.presets.user().to_vec() {
            ui.horizontal(|ui| user_row(ui, &preset, state, intents));
        }
        save_row(ui, state, intents);
        ui.add_space(8.0);
    });
}

fn built_in(ui: &mut Ui, state: &PanelState, intents: &mut Vec<Intent>) {
    let words = BuiltIn::ALL.map(BuiltIn::words);
    let cells: Vec<OptionCell<'_>> = BuiltIn::ALL
        .iter()
        .zip(&words)
        .map(|(preset, option)| OptionCell {
            option,
            is_selected: preset.applied_to(&state.settings) == state.settings,
            is_default: option.recommended,
            unavailable: None,
        })
        .collect();

    if let Some(index) = option_grid(ui, &cells) {
        intents.push(Intent::ApplyPreset(words[index].name.to_owned()));
    }
}

fn user_row(ui: &mut Ui, preset: &Preset, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let name = preset.name.as_str();

    match &mut state.preset_edit {
        Some(PresetEdit::Renaming { name: renamed, draft }) if renamed == name => {
            let field = ui.add(TextEdit::singleline(draft).desired_width(170.0));
            if ui.button("Rename").clicked() || is_sent(ui, &field) {
                intents.push(Intent::RenamePreset { from: name.to_owned(), to: draft.clone() });
            } else if ui.button("Cancel").clicked() {
                state.preset_edit = None;
            }
        }
        Some(PresetEdit::Deleting { name: deleted }) if deleted == name => {
            ui.label(format!("Delete {name}?"));
            if ui.button("Delete").clicked() {
                intents.push(Intent::DeletePreset(name.to_owned()));
            }
            if ui.button("Keep").clicked() {
                state.preset_edit = None;
            }
        }
        _ => {
            let is_selected = preset.applied_to(&state.settings) == state.settings;
            if chip(ui, name, is_selected, false).on_hover_text(describe(preset)).clicked() {
                intents.push(Intent::ApplyPreset(name.to_owned()));
            }
            if quiet_button(ui, "Rename", name) {
                state.preset_edit = Some(PresetEdit::Renaming { name: name.to_owned(), draft: name.to_owned() });
            }
            if quiet_button(ui, "Delete", name) {
                state.preset_edit = Some(PresetEdit::Deleting { name: name.to_owned() });
            }
        }
    }
}

fn save_row(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    ui.horizontal(|ui| {
        let width = ui.available_width() - SAVE_WIDTH - ui.spacing().item_spacing.x;
        let field = TextEdit::singleline(&mut state.preset_draft).hint_text("Name of a new preset");
        let field = ui.add_sized([width, theme::ROW], field);
        let has_name = !state.preset_draft.trim().is_empty();

        let save = ui
            .add_enabled(has_name, Button::new("Save preset").min_size(vec2(SAVE_WIDTH, theme::ROW)))
            .on_hover_text("Keeps the current settings under this name, or replaces your preset of that name.")
            .on_disabled_hover_text("Type a name to keep the current settings.");
        if has_name && (save.clicked() || is_sent(ui, &field)) {
            intents.push(Intent::SavePreset(state.preset_draft.clone()));
        }
    });
}

fn quiet_button(ui: &mut Ui, text: &str, preset: &str) -> bool {
    ui.add(Button::new(quiet_text(text)).frame(false)).on_hover_text(format!("{text} {preset}")).clicked()
}

fn is_sent(ui: &Ui, field: &Response) -> bool {
    field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter))
}

/// What the preset changes, since only its author knows what it is made for.
fn describe(preset: &Preset) -> String {
    let sections = [Section::Video, Section::Neural, Section::Detail, Section::Color];
    let changed: Vec<&str> =
        sections.into_iter().filter(|section| !section.is_default(&preset.settings)).map(Section::title).collect();

    if changed.is_empty() {
        return "Your preset. Same as the default settings.".to_owned();
    }
    format!("Your preset. Changes: {}.", changed.join(", "))
}
