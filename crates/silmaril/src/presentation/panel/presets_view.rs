use egui::{Key, Response, Ui};

use super::{
    kit::{
        button::{Button, Variant},
        collapsible::Collapsible,
        icon::Icon,
        input::text_input,
        radio_card::{RadioCard, radio_cards},
        tooltip::WithTooltip,
    },
    state::{Intent, PanelState, PresetEdit},
    theme::{self, Weight, height},
};
use crate::domain::{
    preset::{BuiltIn, Preset},
    setting_key::Section,
};

/// Room for the two buttons beside a field.
const BUTTONS_WIDTH: f32 = 150.0;

pub fn show(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    Collapsible { title: "Presets", is_open_at_first: true }.show(
        ui,
        |_| (),
        |ui| {
            built_in(ui, state, intents);
            for preset in state.presets.user().to_vec() {
                ui.horizontal(|ui| user_row(ui, &preset, state, intents));
            }
            save_row(ui, state, intents);
        },
    );
}

fn built_in(ui: &mut Ui, state: &PanelState, intents: &mut Vec<Intent>) {
    let words = BuiltIn::ALL.map(BuiltIn::words);
    let cards: Vec<RadioCard<'_>> = BuiltIn::ALL
        .iter()
        .zip(&words)
        .map(|(preset, option)| RadioCard {
            title: option.label,
            description: option.summary,
            badge: option.recommended.then_some("Recommended"),
            tooltip: option.detail,
            is_selected: preset.applied_to(&state.settings) == state.settings,
            is_enabled: true,
        })
        .collect();

    if let Some(index) = radio_cards(ui, &cards) {
        intents.push(Intent::ApplyPreset(words[index].name.to_owned()));
    }
}

fn user_row(ui: &mut Ui, preset: &Preset, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let name = preset.name.as_str();

    match &mut state.preset_edit {
        Some(PresetEdit::Renaming { name: renamed, draft }) if renamed == name => {
            let width = ui.available_width() - BUTTONS_WIDTH;
            let field = text_input(ui, draft, "Name", width);
            let is_renamed = Button::new("Rename", Variant::Default).show(ui).clicked() || is_sent(ui, &field);
            let is_cancelled = Button::new("Cancel", Variant::Ghost).show(ui).clicked();

            if is_renamed {
                intents.push(Intent::RenamePreset { from: name.to_owned(), to: draft.clone() });
            } else if is_cancelled {
                state.preset_edit = None;
            }
        }
        Some(PresetEdit::Deleting { name: deleted }) if deleted == name => {
            ui.label(theme::text(format!("Delete {name}?"), theme::SM, Weight::Medium));
            if Button::new("Delete", Variant::Destructive).show(ui).clicked() {
                intents.push(Intent::DeletePreset(name.to_owned()));
            }
            if Button::new("Keep", Variant::Ghost).show(ui).clicked() {
                state.preset_edit = None;
            }
        }
        _ => saved(ui, preset, state, intents),
    }
}

fn saved(ui: &mut Ui, preset: &Preset, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let name = preset.name.as_str();
    let card = RadioCard {
        title: name,
        description: &describe(preset),
        badge: None,
        tooltip: "Apply this preset.",
        is_selected: preset.applied_to(&state.settings) == state.settings,
        is_enabled: true,
    };

    let width = ui.available_width() - 2.0 * (height::SM + theme::GAP);
    if card.show(ui, width).clicked() {
        intents.push(Intent::ApplyPreset(name.to_owned()));
    }
    if icon_button(ui, Icon::Pencil, "Rename", name) {
        state.preset_edit = Some(PresetEdit::Renaming { name: name.to_owned(), draft: name.to_owned() });
    }
    if icon_button(ui, Icon::Trash, "Delete", name) {
        state.preset_edit = Some(PresetEdit::Deleting { name: name.to_owned() });
    }
}

fn save_row(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    ui.horizontal(|ui| {
        let save = Button::new("Save preset", Variant::Outline);
        let width = ui.available_width() - save.width(ui) - theme::GAP;
        let field = text_input(ui, &mut state.preset_draft, "Name of a new preset", width);
        let has_name = !state.preset_draft.trim().is_empty();
        let help = if has_name {
            "Keeps the current settings under this name, or replaces your preset of that name."
        } else {
            "Type a name to keep the current settings."
        };

        let save = ui.add_enabled_ui(has_name, |ui| save.show(ui).tooltip(help).clicked());
        if has_name && (save.inner || is_sent(ui, &field)) {
            intents.push(Intent::SavePreset(state.preset_draft.clone()));
        }
    });
}

fn icon_button(ui: &mut Ui, icon: Icon, action: &str, preset: &str) -> bool {
    let label = format!("{action} {preset}");

    Button::icon(icon, &label).show(ui).tooltip(&label).clicked()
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
        return "Same as the default settings".to_owned();
    }
    format!("Changes {}", changed.join(", "))
}
