//! A small picture of what the screen shows: the original in silver and coarse, the result in gold and clean, and the
//! line between them, which can be dragged.

use egui::{Color32, CursorIcon, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, lerp, pos2, vec2};

use super::theme;

const HEIGHT: f32 = 96.0;
const CELL: f32 = 8.0;
const STEP: f32 = 3.0;

/// `split` is where the result begins, from 0 to 1. Returns the new position while it is dragged.
pub fn light_bar(ui: &mut Ui, split: f32, is_lit: bool) -> (Response, Option<f32>) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::click_and_drag());
    let dragged =
        response.interact_pointer_pos().map(|pointer| egui::remap_clamp(pointer.x, rect.x_range(), 0.0..=1.0));

    let settled = ui.ctx().animate_value_with_time(response.id, dragged.unwrap_or(split), 0.18);
    let line = lerp(rect.x_range(), dragged.unwrap_or(settled));
    let mut painter = ui.painter().with_clip_rect(rect);
    if !is_lit {
        painter.set_opacity(0.55);
    }

    paint_result(&painter.with_clip_rect(rect.with_min_x(line)), rect);
    paint_original(&painter.with_clip_rect(rect.with_max_x(line)), rect);
    if line > rect.left() + 1.0 && line < rect.right() - 1.0 {
        paint_handle(&painter, rect, line);
    }

    (response.on_hover_cursor(CursorIcon::ResizeHorizontal), dragged)
}

struct Palette {
    sky_top: Color32,
    sky_bottom: Color32,
    disc: Color32,
    hills: Color32,
}

const MOONLIGHT: Palette = Palette {
    sky_top: Color32::from_rgb(0x2A, 0x36, 0x4C),
    sky_bottom: Color32::from_rgb(0x6B, 0x7F, 0x99),
    disc: Color32::from_rgb(0xDC, 0xE6, 0xF0),
    hills: Color32::from_rgb(0x1D, 0x26, 0x38),
};

const SUNLIGHT: Palette = Palette {
    sky_top: Color32::from_rgb(0x6A, 0x3F, 0x3C),
    sky_bottom: Color32::from_rgb(0xE9, 0xA8, 0x56),
    disc: Color32::from_rgb(0xFF, 0xE9, 0xB0),
    hills: Color32::from_rgb(0x3B, 0x25, 0x2C),
};

/// A disc over hills, the same on both sides of the line.
struct Scene {
    rect: Rect,
}

impl Scene {
    /// On the corner of a cell, so its coarse version stays round.
    fn disc(&self) -> (Pos2, f32) {
        let half_width = (self.rect.width() / 2.0 / CELL).round() * CELL;

        (self.rect.min + vec2(half_width, 5.0 * CELL), 3.5 * CELL)
    }

    /// Height of the hills at `x`.
    fn ridge(&self, x: f32) -> f32 {
        let along = (x - self.rect.left()) / HEIGHT;
        let wave = (along * 1.7 + 0.6).sin() * 0.09 + (along * 3.9).sin() * 0.035;

        self.rect.bottom() - HEIGHT * (0.26 + wave)
    }

    fn color_at(&self, point: Pos2, palette: &Palette) -> Color32 {
        let (center, radius) = self.disc();
        if point.y > self.ridge(point.x) {
            return palette.hills;
        }
        if point.distance(center) < radius {
            return palette.disc;
        }

        let depth = (point.y - self.rect.top()) / HEIGHT;
        palette.sky_top.lerp_to_gamma(palette.sky_bottom, depth)
    }
}

fn paint_original(painter: &Painter, rect: Rect) {
    let scene = Scene { rect };
    let columns = (rect.width() / CELL).ceil() as usize;
    let rows = (HEIGHT / CELL).ceil() as usize;
    let mut mesh = Mesh::default();

    for (column, row) in (0..columns).flat_map(|column| (0..rows).map(move |row| (column, row))) {
        let corner = rect.min + CELL * vec2(column as f32, row as f32);
        let cell = Rect::from_min_size(corner, egui::Vec2::splat(CELL));
        mesh.add_colored_rect(cell, scene.color_at(cell.center(), &MOONLIGHT));
    }

    painter.add(Shape::mesh(mesh));
}

fn paint_result(painter: &Painter, rect: Rect) {
    let scene = Scene { rect };
    let (center, radius) = scene.disc();
    let crest: Vec<Pos2> = (0..=(rect.width() / STEP) as usize + 1)
        .map(|step| rect.left() + step as f32 * STEP)
        .map(|x| pos2(x, scene.ridge(x)))
        .collect();

    painter.add(Shape::mesh(sky(rect, &SUNLIGHT)));
    painter.circle_filled(center, radius, SUNLIGHT.disc);
    painter.add(Shape::mesh(hills(&crest, rect.bottom(), SUNLIGHT.hills)));
    painter.add(Shape::line(crest, Stroke::new(1.5, SUNLIGHT.hills)));
}

fn sky(rect: Rect, palette: &Palette) -> Mesh {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), palette.sky_top);
    mesh.colored_vertex(rect.right_top(), palette.sky_top);
    mesh.colored_vertex(rect.left_bottom(), palette.sky_bottom);
    mesh.colored_vertex(rect.right_bottom(), palette.sky_bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);

    mesh
}

fn hills(crest: &[Pos2], bottom: f32, color: Color32) -> Mesh {
    let mut mesh = Mesh::default();

    for (point, base) in crest.iter().zip((0_u32..).step_by(2)) {
        mesh.colored_vertex(*point, color);
        mesh.colored_vertex(pos2(point.x, bottom), color);
        if base > 0 {
            mesh.add_triangle(base - 2, base - 1, base);
            mesh.add_triangle(base - 1, base, base + 1);
        }
    }

    mesh
}

fn paint_handle(painter: &Painter, rect: Rect, x: f32) {
    let center = pos2(x, rect.center().y);

    painter.vline(x, rect.y_range(), Stroke::new(2.0, theme::SILVER));
    painter.circle(center, 9.0, theme::NIGHT, Stroke::new(2.0, theme::SILVER));
    painter.circle_filled(center, 4.5, theme::GOLD);
}
