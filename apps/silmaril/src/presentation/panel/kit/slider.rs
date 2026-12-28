use std::ops::RangeInclusive;

use egui::{CursorIcon, EventFilter, Key, Rect, Response, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};

use crate::presentation::panel::theme::{color, height, radius};

const TRACK: f32 = 4.0;
const THUMB: f32 = 12.0;
/// How close to the default value the thumb stops on it.
const STICKY: f32 = 5.0;
const KEYBOARD_STEPS: f32 = 50.0;

pub struct Slider<'a> {
    pub value: &'a mut f32,
    pub range: RangeInclusive<f32>,
    pub default: f32,
    pub label: &'a str,
}

impl Slider<'_> {
    /// The filled part starts from zero, which is in the middle when the range has a negative side.
    pub fn show(self, ui: &mut Ui, width: f32) -> Response {
        let (rect, mut response) = ui.allocate_exact_size(vec2(width, height::DEFAULT), Sense::click_and_drag());
        let track = rect.shrink2(vec2(THUMB / 2.0, 0.0));

        if let Some(value) = self.dragged(&response, track).or_else(|| self.typed(ui, &response)) {
            *self.value = value;
            response.mark_changed();
        }

        let is_enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::slider(is_enabled, f64::from(*self.value), self.label));
        self.paint(ui, &response, rect, track);

        if is_enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
    }

    fn place(&self, track: Rect, value: f32) -> f32 {
        egui::remap_clamp(value, self.range.clone(), track.x_range())
    }

    fn dragged(&self, response: &Response, track: Rect) -> Option<f32> {
        let pointer = response.interact_pointer_pos()?;
        if (self.place(track, self.default) - pointer.x).abs() < STICKY {
            return Some(self.default);
        }

        let value = egui::remap_clamp(pointer.x, track.x_range(), self.range.clone());
        Some(hundredths(value))
    }

    fn typed(&self, ui: &Ui, response: &Response) -> Option<f32> {
        if !response.has_focus() {
            return None;
        }
        // Otherwise the arrows also move the focus to another control.
        let arrows = EventFilter { horizontal_arrows: true, ..EventFilter::default() };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, arrows));

        let presses = |key| ui.input(|input| input.num_presses(key)) as f32;
        let steps = presses(Key::ArrowRight) - presses(Key::ArrowLeft);
        let (start, end) = (*self.range.start(), *self.range.end());
        let value = *self.value + steps * (end - start) / KEYBOARD_STEPS;

        (steps != 0.0).then(|| hundredths(value).clamp(start, end))
    }

    fn paint(&self, ui: &Ui, response: &Response, rect: Rect, track: Rect) {
        let painter = ui.painter();
        let y = track.center().y;
        let at = self.place(track, *self.value);
        let zero = if *self.range.start() < 0.0 { self.place(track, 0.0) } else { rect.left() };
        let bar =
            |from: f32, to: f32| Rect::from_x_y_ranges(from.min(to)..=from.max(to), y - TRACK / 2.0..=y + TRACK / 2.0);

        painter.rect_filled(bar(rect.left(), rect.right()), radius::FULL, color::MUTED);
        painter.rect_filled(bar(zero, at), radius::FULL, color::PRIMARY);

        let is_lit = response.hovered() || response.dragged() || response.has_focus();
        if is_lit {
            painter.circle_filled(pos2(at, y), THUMB / 2.0 + 3.0, color::at(color::RING, 50.0));
        }
        painter.circle(pos2(at, y), THUMB / 2.0 - 0.5, color::SLIDER_THUMB, Stroke::new(1.0, color::RING));
    }
}

fn hundredths(value: f32) -> f32 {
    (value * 100.0).round() / 100.0
}
