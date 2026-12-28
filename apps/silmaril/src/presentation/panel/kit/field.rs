use egui::{Layout, Rect, Response, Sense, Ui, UiBuilder, vec2};

use super::{
    button::Button,
    icon::Icon,
    tooltip::{Help, WithTooltip},
};
use crate::presentation::panel::theme::{self, Weight, color, height, radius};

/// From this width on, the control sits beside the words instead of under them.
const BESIDE: f32 = 520.0;
const MARK_WIDTH: f32 = 2.0;
const MARK_GAP: f32 = 10.0;

/// Where the control goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Room {
    /// At the right end, for a control of that width.
    End(u32),
    /// The right half where there is room, the full width under the words otherwise.
    Half,
    /// The full width, under the words.
    Full,
}

/// A name, one line of explanation, a control, and the way back to the first value.
pub struct Field<'a> {
    pub label: &'a str,
    pub hint: &'a str,
    pub is_changed: bool,
    pub help: Help,
    pub room: Room,
    /// Why it changes nothing now, under the explanation.
    pub note: Option<String>,
}

impl Field<'_> {
    /// `control` returns the parts of the control: each one gets the help of the field. Returns whether to go back to
    /// the first value.
    pub fn show(self, ui: &mut Ui, control: impl FnOnce(&mut Ui) -> Vec<Response>) -> bool {
        let outer = ui.available_rect_before_wrap();
        let mut inside = outer;
        inside.min.x += MARK_WIDTH + MARK_GAP;
        let mut child = ui.new_child(UiBuilder::new().max_rect(inside).layout(Layout::top_down(egui::Align::Min)));
        let (wants_reset, mut parts) = self.content(&mut child, control);

        let mut place = child.min_rect();
        place.min.x = outer.left();
        place.max.x = outer.right();
        ui.allocate_rect(place, Sense::hover());
        if self.is_changed {
            let mark = Rect::from_min_size(place.min, vec2(MARK_WIDTH, place.height()));
            ui.painter().rect_filled(mark, radius::FULL, color::PRIMARY);
        }
        for part in parts.drain(..) {
            part.tooltip_clear_of(place, self.help.clone());
        }

        wants_reset
    }

    fn content(&self, ui: &mut Ui, control: impl FnOnce(&mut Ui) -> Vec<Response>) -> (bool, Vec<Response>) {
        let width = ui.available_width();
        let beside = match self.room {
            Room::End(width) => Some(width as f32),
            Room::Half if width >= BESIDE => Some(width / 2.0),
            Room::Half | Room::Full => None,
        };
        let Some(control_width) = beside else {
            ui.spacing_mut().item_spacing.y = 6.0;
            let (wants_reset, mut parts) = ui.scope(|ui| self.words(ui)).inner;
            parts.extend(control(ui));
            return (wants_reset, parts);
        };

        ui.horizontal_top(|ui| {
            let words_width = width - control_width - 2.0 * theme::GAP;
            let (wants_reset, mut parts) = ui
                .allocate_ui(vec2(words_width, 0.0), |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(words_width);
                        self.words(ui)
                    })
                    .inner
                })
                .inner;
            ui.add_space(theme::GAP);
            let control = ui.vertical(|ui| {
                ui.set_width(control_width);
                control(ui)
            });
            parts.extend(control.inner);

            (wants_reset, parts)
        })
        .inner
    }

    fn words(&self, ui: &mut Ui) -> (bool, Vec<Response>) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (wants_reset, label) = ui
            .horizontal(|ui| {
                ui.set_min_height(height::SM);
                let label = ui.label(theme::text(self.label, theme::SM, Weight::Medium));
                (self.is_changed && self.reset(ui), label)
            })
            .inner;
        let hint = ui.label(theme::muted(self.hint));
        if let Some(note) = &self.note {
            ui.label(theme::text(note, theme::XS, Weight::Medium));
        }

        (wants_reset, vec![label, hint])
    }

    fn reset(&self, ui: &mut Ui) -> bool {
        let label = format!("Reset {}", self.label);
        let default = self.help.facts.iter().find(|(name, _)| *name == "Default").map(|(_, value)| value.as_str());
        let help = format!("Puts the default value back: {}.", default.unwrap_or_default());

        Button::icon(Icon::RotateCcw, &label).show(ui).tooltip(help).clicked()
    }
}
