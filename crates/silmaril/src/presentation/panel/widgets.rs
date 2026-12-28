//! The controls egui does not have in this look.

use std::ops::RangeInclusive;

use egui::{
    Align2, Color32, CornerRadius, CursorIcon, DragValue, EventFilter, Key, Rect, Response, RichText, Sense, Shape,
    Stroke, StrokeKind, TextStyle, Ui, Vec2, WidgetInfo, accesskit::Role, pos2, vec2,
};

use super::theme;

const TRACK: f32 = 4.0;
const KNOB: f32 = 7.0;
const KEYBOARD_STEPS: f32 = 50.0;
/// Within this distance of the default value, the slider sticks to it.
const STICKY: f32 = 4.0;

pub struct AmountSlider<'a> {
    pub value: &'a mut f32,
    pub range: RangeInclusive<f32>,
    pub default: f32,
    pub label: &'a str,
}

impl AmountSlider<'_> {
    /// A slider with a round handle. The track fills from zero, and a notch marks the default value.
    pub fn show(self, ui: &mut Ui, width: f32) -> Response {
        let (rect, mut response) = ui.allocate_exact_size(vec2(width, theme::ROW), Sense::click_and_drag());
        let track = rect.shrink2(vec2(KNOB, 0.0));

        if let Some(value) = self.dragged(&response, track).or_else(|| self.typed(ui, &response)) {
            *self.value = value;
            response.mark_changed();
        }

        let is_enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::slider(is_enabled, f64::from(*self.value), self.label));
        self.paint(ui, &response, track);

        response.on_hover_cursor(CursorIcon::ResizeHorizontal)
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
        Some((value * 100.0).round() / 100.0)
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

        (steps != 0.0).then(|| ((value * 100.0).round() / 100.0).clamp(start, end))
    }

    fn paint(&self, ui: &Ui, response: &Response, track: Rect) {
        let painter = ui.painter();
        let y = track.center().y;
        let at = self.place(track, *self.value);
        let zero = self.place(track, 0.0);
        let is_default = *self.value == self.default;
        let color = theme::accent(is_default);
        let bar =
            |from: f32, to: f32| Rect::from_x_y_ranges(from.min(to)..=from.max(to), y - TRACK / 2.0..=y + TRACK / 2.0);

        painter.rect_filled(bar(track.left(), track.right()), TRACK / 2.0, theme::LINE);
        painter.rect_filled(bar(zero, at), TRACK / 2.0, color);
        if !is_default {
            painter.vline(self.place(track, self.default), y - 7.0..=y + 7.0, Stroke::new(1.5, theme::QUIET));
        }

        let is_held = response.hovered() || response.dragged();
        let size = if is_held { KNOB + 1.5 } else { KNOB };
        let outline = Stroke::new(2.0, if response.has_focus() { theme::TEXT } else { theme::NIGHT });
        painter.circle(pos2(at, y), size, color, outline);
    }
}

/// The value of a slider, which can also be typed.
pub fn amount_field(ui: &mut Ui, value: &mut f32, range: &RangeInclusive<f32>) -> Response {
    let is_signed = *range.start() < 0.0;
    let mut percent = *value * 100.0;

    let field = DragValue::new(&mut percent)
        .range(range.start() * 100.0..=range.end() * 100.0)
        .speed(0.5)
        .custom_formatter(move |number, _| {
            let number = number.round() as i32;
            if is_signed && number > 0 { format!("+{number}") } else { number.to_string() }
        })
        .suffix(" %");
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding.x = 4.0;
            ui.add_sized([theme::VALUE_WIDTH, theme::ROW], field)
        })
        .inner;

    if response.changed() {
        *value = (percent.round() / 100.0).clamp(*range.start(), *range.end());
    }

    response
}

pub fn switch(ui: &mut Ui, value: &mut bool, is_default: bool, label: &str) -> Response {
    let (rect, mut response) = ui.allocate_exact_size(vec2(38.0, theme::ROW), Sense::click());
    if response.clicked() {
        *value = !*value;
        response.mark_changed();
    }

    let (is_enabled, is_on) = (ui.is_enabled(), *value);
    response.widget_info(|| WidgetInfo::selected(Role::CheckBox, is_enabled, is_on, label));

    let place = ui.ctx().animate_bool_responsive(response.id, is_on);
    let body = Rect::from_center_size(rect.center(), vec2(38.0, 20.0));
    let color = theme::accent(is_default);
    let fill = if is_on { color } else { theme::WELL };
    let border = if response.has_focus() { theme::TEXT } else { color };
    let knob = pos2(egui::lerp(body.left() + 10.0..=body.right() - 10.0, place), body.center().y);
    ui.painter().rect(body, 10.0, fill, Stroke::new(1.5, border), StrokeKind::Inside);
    ui.painter().circle_filled(knob, 6.0, if is_on { theme::NIGHT } else { color });

    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A short value to pick among others.
pub fn chip(ui: &mut Ui, text: &str, is_selected: bool, is_default: bool) -> Response {
    let padding = vec2(10.0, 4.0);
    let color = if is_selected { theme::NIGHT } else { theme::TEXT };
    let font = TextStyle::Body.resolve(ui.style());
    let text_size = ui.painter().layout_no_wrap(text.to_owned(), font.clone(), color).size();

    let (rect, response) = ui.allocate_exact_size(text_size + 2.0 * padding, Sense::click());
    let is_enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, is_enabled, is_selected, text));

    let fill = match (is_selected, response.hovered()) {
        (true, _) => theme::accent(is_default),
        (false, true) => theme::LINE,
        (false, false) => theme::RAISED,
    };
    let border = if response.has_focus() { theme::TEXT } else { Color32::TRANSPARENT };
    ui.painter().rect(rect, 4.0, fill, Stroke::new(1.5, border), StrokeKind::Inside);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, font, color);

    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Keeps its place when there is nothing to reset, so rows do not move.
pub fn reset_button(ui: &mut Ui, is_default: bool, label: &str) -> bool {
    let size = Vec2::new(theme::RESET_WIDTH, theme::ROW);
    if is_default {
        ui.allocate_exact_size(size, Sense::hover());
        return false;
    }

    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let is_enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, is_enabled, format!("Reset {label}")));
    let is_lit = response.hovered() || response.has_focus();
    paint_turn_back(ui, rect, if is_lit { theme::GOLD } else { theme::QUIET });

    response.on_hover_text(format!("Reset {label}")).on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// An open circle that ends on an arrow head.
fn paint_turn_back(ui: &Ui, rect: Rect, color: Color32) {
    let (first, sweep) = (-0.75 * std::f32::consts::PI, 1.6 * std::f32::consts::PI);
    let arc: Vec<_> =
        (0..=20).map(|step| rect.center() + 5.5 * Vec2::angled(first + sweep * step as f32 / 20.0)).collect();
    let tip = arc[0];
    let head = vec![tip + vec2(-2.5, -4.0), tip + vec2(-2.5, 2.5), tip + vec2(4.0, 2.5)];

    ui.painter().add(Shape::line(arc, Stroke::new(1.5, color)));
    ui.painter().add(Shape::convex_polygon(head, color, Stroke::NONE));
}

pub fn primary_button(ui: &mut Ui, text: &str, is_enabled: bool) -> Response {
    let text = RichText::new(text).font(theme::strong()).color(theme::NIGHT);
    let button = egui::Button::new(text).fill(theme::GOLD).corner_radius(CornerRadius::same(4));

    ui.add_enabled(is_enabled, button.min_size(vec2(76.0, 32.0)))
}

pub fn quiet_text(text: impl Into<String>) -> RichText {
    RichText::new(text).text_style(TextStyle::Small).color(theme::QUIET)
}
