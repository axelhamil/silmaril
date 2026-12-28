use egui::{Color32, Painter, Pos2, Rect, Response, Sense, Ui, Vec2, vec2};

use crate::presentation::panel::theme::{self, Weight, color, radius};

const HEIGHT: f32 = 20.0;
const PADDING: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Default,
    Secondary,
}

impl Variant {
    fn colors(self) -> (Color32, Color32) {
        match self {
            Self::Default => (color::PRIMARY, color::PRIMARY_FOREGROUND),
            Self::Secondary => (color::SECONDARY, color::SECONDARY_FOREGROUND),
        }
    }
}

pub fn badge(ui: &mut Ui, text: &str, variant: Variant) -> Response {
    let (rect, response) = ui.allocate_exact_size(size(ui.painter(), text), Sense::hover());
    paint(ui.painter(), rect.min, text, variant);

    response
}

pub fn size(painter: &Painter, text: &str) -> Vec2 {
    let font = theme::font(theme::XS, Weight::Medium);
    let text = painter.layout_no_wrap(text.to_owned(), font, color::SECONDARY_FOREGROUND);

    vec2(text.size().x + 2.0 * PADDING, HEIGHT)
}

pub fn paint(painter: &Painter, corner: Pos2, text: &str, variant: Variant) {
    let (fill, ink) = variant.colors();
    let rect = Rect::from_min_size(corner, size(painter, text));
    let text = painter.layout_no_wrap(text.to_owned(), theme::font(theme::XS, Weight::Medium), ink);

    painter.rect_filled(rect, radius::FULL, fill);
    painter.galley(rect.center() - text.size() / 2.0, text, ink);
}
