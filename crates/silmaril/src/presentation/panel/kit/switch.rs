use egui::{Rect, Response, Sense, Ui, WidgetInfo, accesskit::Role, pos2, vec2};

use super::{focus_ring, pointer};
use crate::presentation::panel::theme::{color, height, radius};

pub const WIDTH: f32 = 32.0;
const HEIGHT: f32 = 18.4;
const THUMB: f32 = 16.0;

pub fn switch(ui: &mut Ui, value: &mut bool, label: &str) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(WIDTH, height::DEFAULT), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }

    let (is_enabled, is_on) = (ui.is_enabled(), *value);
    response.widget_info(|| WidgetInfo::selected(Role::Switch, is_enabled, is_on, label));

    let place = ui.ctx().animate_bool_responsive(response.id, is_on);
    let track = Rect::from_center_size(rect.center(), vec2(WIDTH, HEIGHT));
    let radius_of_thumb = THUMB / 2.0;
    let inset = radius_of_thumb + 1.0;
    let thumb = pos2(egui::lerp(track.left() + inset..=track.right() - inset, place), track.center().y);

    let fill = color::at(color::INPUT, 80.0).lerp_to_gamma(color::PRIMARY, place);
    let ink = color::FOREGROUND.lerp_to_gamma(color::PRIMARY_FOREGROUND, place);
    ui.painter().rect_filled(track, radius::FULL, fill);
    ui.painter().circle_filled(thumb, radius_of_thumb, ink);
    if response.has_focus() {
        focus_ring(ui.painter(), track, radius::FULL);
    }

    pointer(ui, response)
}
