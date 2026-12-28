//! The components of shadcn/ui, for egui. Each one takes what it shows and tells what was done with it: nothing here
//! knows about Silmaril.

pub mod alert;
pub mod badge;
pub mod brand;
pub mod button;
pub mod collapsible;
pub mod curve;
pub mod field;
pub mod icon;
pub mod input;
pub mod meter;
pub mod radio_card;
pub mod section_card;
pub mod segments;
pub mod select;
pub mod slider;
pub mod switch;
pub mod tooltip;

use egui::{Painter, Rect, Response, Sense, Stroke, StrokeKind, Ui, vec2};

use super::theme::color;

pub fn separator(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(rect, 0, color::BORDER);
}

/// `focus-visible:border-ring focus-visible:ring-3 ring-ring/50`
fn focus_ring(painter: &Painter, rect: Rect, corner: u8) {
    painter.rect_stroke(rect, corner, Stroke::new(1.0, color::RING), StrokeKind::Inside);
    halo(painter, rect, corner);
}

fn halo(painter: &Painter, rect: Rect, corner: u8) {
    painter.rect_stroke(rect, corner, Stroke::new(3.0, color::at(color::RING, 50.0)), StrokeKind::Outside);
}

fn pointer(ui: &Ui, response: Response) -> Response {
    if ui.is_enabled() { response.on_hover_cursor(egui::CursorIcon::PointingHand) } else { response }
}
