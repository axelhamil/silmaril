use egui::{Color32, Painter, Pos2, Shape, emath::Rot2, epaint::TextShape};

use crate::presentation::panel::theme;

/// The Lucide icons kept in `lucide-subset.ttf`, by their code in the Lucide font.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    ArrowDown = 0xE042,
    ArrowUp = 0xE04A,
    Check = 0xE06C,
    ChevronDown = 0xE06D,
    CircleAlert = 0xE077,
    CircleCheck = 0xE226,
    Copy = 0xE09E,
    GripVertical = 0xE0EB,
    Pencil = 0xE1F9,
    RotateCcw = 0xE148,
    Search = 0xE151,
    Trash = 0xE18E,
    TriangleAlert = 0xE193,
    Undo = 0xE2A1,
    X = 0xE1B2,
}

impl Icon {
    fn glyph(self) -> String {
        char::from_u32(self as u32).map(String::from).unwrap_or_default()
    }

    pub fn paint(self, painter: &Painter, center: Pos2, size: f32, color: Color32) {
        self.paint_turned(painter, center, size, color, 0.0);
    }

    /// `angle` in radians, clockwise.
    pub fn paint_turned(self, painter: &Painter, center: Pos2, size: f32, color: Color32, angle: f32) {
        let galley = painter.layout_no_wrap(self.glyph(), theme::icon_font(size), color);
        let to_corner = Rot2::from_angle(angle) * -galley.mesh_bounds.center().to_vec2();
        let shape = TextShape::new(center + to_corner, galley, color).with_angle(angle);

        painter.add(Shape::Text(shape));
    }
}
