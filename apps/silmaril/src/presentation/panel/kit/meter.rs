use egui::{Rect, Response, Sense, Ui, pos2, vec2};

use crate::presentation::panel::theme::{color, radius};

const HEIGHT: f32 = 8.0;

/// A bar filled by two shares of the same whole, one after the other. It turns red when they go over it.
pub fn meter(ui: &mut Ui, first: f32, second: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::hover());
    let is_over = first + second > 1.0;
    let ink = if is_over { color::DESTRUCTIVE } else { color::PRIMARY };
    let place = |share: f32| rect.left() + rect.width() * share.clamp(0.0, 1.0);
    let bar = |end: f32| Rect::from_min_max(rect.min, pos2(place(end), rect.bottom()));

    let painter = ui.painter();
    painter.rect_filled(rect, radius::FULL, color::MUTED);
    painter.rect_filled(bar(first + second), radius::FULL, color::at(ink, 45.0));
    painter.rect_filled(bar(first), radius::FULL, ink);

    response
}
