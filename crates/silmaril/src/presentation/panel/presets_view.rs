use egui::{Key, Label, Response, Ui, vec2};

use super::{
    kit::{
        button::{Button, Variant},
        collapsible::Collapsible,
        icon::Icon,
        input::text_input,
        radio_card::{RadioCard, radio_cards},
        tooltip::{Help, WithTooltip},
    },
    setting_help,
    state::{Intent, PanelState, PresetEdit},
    theme::{self, Weight, height},
};
use crate::domain::{
    preset::{BuiltIn, Preset, PresetGroup},
    setting_catalog::SettingKey,
    step::Step,
};

/// Room for the two buttons beside a field.
const BUTTONS_WIDTH: f32 = 160.0;
/// How many changes are named before the others are only counted.
const NAMED_CHANGES: usize = 3;

pub fn show(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let help = "Ready made settings. Pick the one that matches the video, and change what you like afterwards.";

    Collapsible { title: "Presets", note: "", is_open_at_first: true, help }.show(ui, |ui| {
        let changes = state.changes_to_preset();
        standing_row(ui, &changes, state, intents);
        for group in PresetGroup::ALL {
            ui.label(theme::text(group.title(), theme::XS, Weight::Medium));
            built_in(ui, group, changes.is_empty(), state, intents);
        }
        if !state.presets.user().is_empty() {
            ui.label(theme::text("Yours", theme::XS, Weight::Medium));
        }
        for preset in state.presets.user().to_vec() {
            ui.horizontal(|ui| user_row(ui, &preset, changes.is_empty(), state, intents));
        }
        save_row(ui, state, intents);
    });
}

/// Which preset is on, and what was changed since. It keeps its height, so that a slider moves nothing.
fn standing_row(ui: &mut Ui, changes: &[SettingKey], state: &PanelState, intents: &mut Vec<Intent>) {
    let height = 2.0 * theme::XS.line;
    let preset = state.preset.as_deref();
    let text = match preset {
        None => "Your own settings. Save them under a name to find them again.".to_owned(),
        Some(name) if changes.is_empty() => format!("{name}, unchanged. Pick what matches the video."),
        Some(name) => format!("{name}, with your changes: {}. Not saved.", named(changes)),
    };

    ui.horizontal(|ui| {
        ui.set_min_height(height);
        let go_back = Button::new("Go back", Variant::Outline).small();
        let update = Button::new("Update", Variant::Outline).small();
        let is_changed = preset.is_some() && !changes.is_empty();
        let is_own = is_changed && preset.is_some_and(|name| state.presets.has_user(name));
        let mut width = ui.available_width();
        width -= if is_changed { go_back.width(ui) + theme::GAP } else { 0.0 };
        width -= if is_own { update.width(ui) + theme::GAP } else { 0.0 };

        ui.allocate_ui(vec2(width, height), |ui| {
            ui.set_min_size(vec2(width, height));
            ui.add(Label::new(theme::muted(text)).wrap());
        });
        let Some(name) = preset.filter(|_| is_changed) else {
            return;
        };
        if is_own && update.show(ui).tooltip(format!("Saves your changes in {name}.")).clicked() {
            intents.push(Intent::SavePreset(name.to_owned()));
        }
        if go_back.show(ui).tooltip(format!("Drops your changes and applies {name} again.")).clicked() {
            intents.push(Intent::ApplyPreset(name.to_owned()));
        }
    });
}

fn named(changes: &[SettingKey]) -> String {
    let labels: Vec<&str> = changes.iter().take(NAMED_CHANGES).map(|key| key.definition().label).collect();
    let others = changes.len().saturating_sub(NAMED_CHANGES);

    if others == 0 { labels.join(", ") } else { format!("{} and {others} more", labels.join(", ")) }
}

fn built_in(ui: &mut Ui, group: PresetGroup, is_unchanged: bool, state: &PanelState, intents: &mut Vec<Intent>) {
    let presets = BuiltIn::ALL.into_iter().filter(|preset| preset.group() == group);
    let presets: Vec<_> = presets.map(|preset| (preset.words(), preset.cost().label())).collect();
    let cards: Vec<RadioCard<'_>> = presets
        .iter()
        .map(|(option, cost)| RadioCard {
            title: option.label,
            description: option.summary,
            badge: option.recommended.then_some("Recommended"),
            note: Some(format!("Cost: {}", cost.to_lowercase())),
            help: setting_help::of_choice(option, cost),
            is_selected: is_unchanged && state.preset.as_deref() == Some(option.label),
            is_enabled: true,
        })
        .collect();

    if let Some(index) = radio_cards(ui, &cards) {
        intents.push(Intent::ApplyPreset(presets[index].0.name.to_owned()));
    }
}

fn user_row(ui: &mut Ui, preset: &Preset, is_unchanged: bool, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let name = preset.name.as_str();

    match &mut state.preset_edit {
        Some(PresetEdit::Renaming { name: renamed, draft }) if renamed == name => {
            let width = ui.available_width() - BUTTONS_WIDTH;
            let field = text_input(ui, draft, "Name", width);
            let rename = Button::new("Rename", Variant::Default).show(ui).tooltip("Keeps the preset under this name.");
            let is_renamed = rename.clicked() || is_sent(ui, &field);
            field.tooltip("The new name of the preset. Enter confirms.");
            let is_cancelled = Button::new("Cancel", Variant::Ghost).show(ui).tooltip("Keeps the old name.").clicked();

            if is_renamed {
                intents.push(Intent::RenamePreset { from: name.to_owned(), to: draft.clone() });
            } else if is_cancelled {
                state.preset_edit = None;
            }
        }
        Some(PresetEdit::Deleting { name: deleted }) if deleted == name => {
            let answer = confirm(ui, &format!("Delete {name}?"), "Delete", "Deletes it for good.");
            answer.carry_out(state, || intents.push(Intent::DeletePreset(name.to_owned())));
        }
        _ => saved(ui, preset, is_unchanged, state, intents),
    }
}

enum Answer {
    Yes,
    No,
    None,
}

impl Answer {
    fn carry_out(self, state: &mut PanelState, work: impl FnOnce()) {
        match self {
            Self::Yes => {
                work();
                state.preset_edit = None;
            }
            Self::No => state.preset_edit = None,
            Self::None => {}
        }
    }
}

fn confirm(ui: &mut Ui, question: &str, action: &str, help: &str) -> Answer {
    let width = ui.available_width() - BUTTONS_WIDTH;
    ui.allocate_ui(vec2(width, height::DEFAULT), |ui| {
        ui.set_min_width(width);
        ui.add(Label::new(theme::text(question, theme::SM, Weight::Medium)).truncate());
    });

    if Button::new(action, Variant::Destructive).show(ui).tooltip(help).clicked() {
        return Answer::Yes;
    }
    if Button::new("Keep", Variant::Ghost).show(ui).tooltip("Changes nothing.").clicked() {
        return Answer::No;
    }

    Answer::None
}

fn saved(ui: &mut Ui, preset: &Preset, is_unchanged: bool, state: &mut PanelState, intents: &mut Vec<Intent>) {
    let name = preset.name.as_str();
    let changes = describe(preset);
    let card = RadioCard {
        title: name,
        description: &changes,
        badge: None,
        note: None,
        help: Help {
            title: name.to_owned(),
            text: "A preset of yours. Undo brings the settings you have now back.".to_owned(),
            ..Help::default()
        },
        is_selected: is_unchanged && state.preset.as_deref() == Some(name),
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
    if let Some(PresetEdit::Replacing { name }) = state.preset_edit.clone() {
        ui.horizontal(|ui| {
            let help = "Your current settings take the place of those of this preset.";
            let answer = confirm(ui, &format!("Replace {name}?"), "Replace", help);
            answer.carry_out(state, || intents.push(Intent::SavePreset(name)));
        });
        return;
    }

    ui.horizontal(|ui| {
        let save = Button::new("Save preset", Variant::Outline);
        let width = ui.available_width() - save.width(ui) - theme::GAP;
        let field = text_input(ui, &mut state.preset_draft, "Name of a new preset", width);
        let name = state.preset_draft.trim().to_owned();
        let has_name = !name.is_empty();
        let is_entered = is_sent(ui, &field);
        field.tooltip("Type a name to keep the current settings as a preset of yours.");

        let help = Help {
            obstacle: (!has_name).then(|| "Type a name first.".to_owned()),
            ..Help::from("Keeps the current settings under this name.")
        };
        let is_saved = ui.add_enabled_ui(has_name, |ui| save.show(ui).tooltip(help).clicked()).inner;
        if !has_name || !(is_saved || is_entered) {
            return;
        }
        if state.presets.has_user(&name) {
            state.preset_edit = Some(PresetEdit::Replacing { name });
        } else {
            intents.push(Intent::SavePreset(name));
        }
    });
}

fn icon_button(ui: &mut Ui, icon: Icon, action: &str, preset: &str) -> bool {
    let label = format!("{action} {preset}");

    Button::icon(icon, &label).show(ui).tooltip(format!("{label}.")).clicked()
}

fn is_sent(ui: &Ui, field: &Response) -> bool {
    field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter))
}

/// What the preset changes, since only its author knows what it is made for.
fn describe(preset: &Preset) -> String {
    let changed: Vec<&str> = std::iter::once(Step::Order)
        .chain(Step::in_order(preset.settings.order))
        .filter(|step| step.changed(&preset.settings) > 0)
        .map(|step| step.words().title)
        .collect();

    if changed.is_empty() {
        return "Same as the default settings".to_owned();
    }
    format!("Changes {}", changed.join(", "))
}
