use egui::{Pos2, Response, Sense, Shape, Stroke, Ui, Vec2, emath::Rot2, vec2};

use crate::presentation::panel::theme::color;

/// Half of a ray, as in the drawing of the brand, where the longest ray reaches 35.2 from the center.
const RAY: [Vec2; 4] = [vec2(0.8, -13.0), vec2(0.8, -35.2), vec2(7.2, -19.4), vec2(4.0, -11.6)];
const REACH: f32 = 35.2;
const HEART: f32 = 9.5;
/// The diagonal rays are shorter.
const DIAGONAL: f32 = 29.4 / REACH;

/// The golden jewel, eight rays around a stone.
pub fn jewel(ui: &mut Ui, size: f32) -> Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let (center, scale) = (rect.center(), size / 2.0 / REACH);

    for ray in 0..8_u8 {
        let reach = if ray % 2 == 0 { scale } else { scale * DIAGONAL };
        let turn = Rot2::from_angle(f32::from(ray) * std::f32::consts::FRAC_PI_4);
        let half = |side: f32| -> Vec<Pos2> {
            RAY.iter().map(|corner| center + turn * vec2(corner.x * side * scale, corner.y * reach)).collect()
        };

        ui.painter().add(Shape::convex_polygon(half(1.0), color::JEWEL, Stroke::NONE));
        ui.painter().add(Shape::convex_polygon(half(-1.0), color::at(color::JEWEL, 62.0), Stroke::NONE));
    }
    ui.painter().circle_filled(center, HEART * scale, color::JEWEL);

    response
}
