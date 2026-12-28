use egui::{Id, Rect, Response, Sense, Stroke, StrokeKind, Ui, WidgetInfo, accesskit::Role, vec2};

use super::{focus_ring, pointer};
use crate::presentation::panel::theme::{self, Weight, color, height, radius};

const INSET: f32 = 3.0;
const PADDING: f32 = 8.0;

pub struct Segments {
    /// Index of the option that was clicked.
    pub picked: Option<usize>,
    /// One per option.
    pub parts: Vec<Response>,
}

/// The list of `Tabs`, for one choice among a few short ones.
pub fn segments(ui: &mut Ui, options: &[String], selected: Option<usize>) -> Segments {
    let widths: Vec<f32> = options.iter().map(|option| segment_width(ui, option)).collect();
    let (list, response) = ui.allocate_exact_size(vec2(width(ui, options), height::DEFAULT), Sense::hover());
    ui.painter().rect_filled(list, radius::LG, color::MUTED);

    let mut left = list.left() + INSET;
    let mut segments = Segments { picked: None, parts: Vec::new() };
    for (index, (option, width)) in options.iter().zip(widths).enumerate() {
        let rect = Rect::from_min_size(egui::pos2(left, list.top() + INSET), vec2(width, list.height() - 2.0 * INSET));
        let part = segment(ui, response.id.with(option), rect, option, selected == Some(index));
        if part.clicked() {
            segments.picked = Some(index);
        }
        segments.parts.push(part);
        left += width;
    }

    segments
}

/// The width they need, to pick something else where it lacks.
pub fn width(ui: &Ui, options: &[String]) -> f32 {
    options.iter().map(|option| segment_width(ui, option)).sum::<f32>() + 2.0 * INSET
}

fn segment_width(ui: &Ui, text: &str) -> f32 {
    let font = theme::font(theme::SM, Weight::Medium);
    ui.painter().layout_no_wrap(text.to_owned(), font, color::FOREGROUND).size().x.ceil() + 2.0 * PADDING
}

fn segment(ui: &mut Ui, id: Id, rect: Rect, text: &str, is_selected: bool) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    let is_enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, is_enabled, is_selected, text));

    if is_selected {
        let border = Stroke::new(1.0, color::INPUT);
        ui.painter().rect(rect, radius::MD, color::at(color::INPUT, 30.0), border, StrokeKind::Inside);
    }
    if response.has_focus() {
        focus_ring(ui.painter(), rect, radius::MD);
    }

    let is_bright = is_selected || response.hovered();
    let ink = if is_bright { color::FOREGROUND } else { color::MUTED_FOREGROUND };
    let text = ui.painter().layout_no_wrap(text.to_owned(), theme::font(theme::SM, Weight::Medium), ink);
    ui.painter().galley(rect.center() - text.size() / 2.0, text, ink);

    pointer(ui, response)
}
