use std::ops::RangeInclusive;

use egui::{Align2, CornerRadius, DragValue, Frame, Margin, Response, Stroke, TextEdit, Ui, vec2};

use super::halo;
use crate::presentation::panel::theme::{self, Weight, color, height, radius};

pub fn text_input(ui: &mut Ui, value: &mut String, placeholder: &str, width: f32) -> Response {
    // The frame is painted before the focus of this pass is known: one frame late, which nobody sees.
    let id = ui.next_auto_id();
    let is_focused = ui.memory(|memory| memory.has_focus(id));
    let border = if is_focused { color::RING } else { color::INPUT };
    let frame = Frame::new()
        .fill(color::at(color::INPUT, 30.0))
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(radius::LG))
        .inner_margin(Margin::symmetric(9, 5));

    let field = TextEdit::singleline(value)
        .id(id)
        .hint_text(theme::text(placeholder, theme::SM, Weight::Regular).color(color::MUTED_FOREGROUND))
        .text_color(color::FOREGROUND)
        .align(Align2::LEFT_CENTER)
        .frame(frame);
    let response = ui.add_sized([width, height::DEFAULT], field);
    if response.has_focus() {
        halo(ui.painter(), response.rect, radius::LG);
    }

    response
}

/// A share of one, shown in percent. It can be typed, or dragged sideways.
pub fn percent_input(ui: &mut Ui, value: &mut f32, range: &RangeInclusive<f32>, width: f32) -> Response {
    let is_signed = *range.start() < 0.0;
    let mut percent = *value * 100.0;

    let field = DragValue::new(&mut percent)
        .range(range.start() * 100.0..=range.end() * 100.0)
        .speed(0.5)
        .custom_formatter(move |number, _| {
            let number = number.round() as i32;
            if is_signed && number > 0 { format!("+{number}") } else { number.to_string() }
        })
        .suffix("%");
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding = vec2(4.0, 0.0);
            ui.spacing_mut().interact_size.y = height::SM;
            ui.add_sized([width, height::SM], field)
        })
        .inner;

    if response.changed() {
        *value = (percent.round() / 100.0).clamp(*range.start(), *range.end());
    }
    if response.has_focus() {
        halo(ui.painter(), response.rect, radius::LG);
    }

    response
}
