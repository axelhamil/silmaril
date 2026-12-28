use egui::{
    Align, CornerRadius, Frame, Id, Layout, Margin, Rect, Response, Sense, Stroke, Ui, UiBuilder, Vec2, WidgetInfo,
    accesskit::Role, collapsing_header::CollapsingState, pos2, text::LayoutJob, text::TextFormat, vec2,
};

use super::{
    badge, focus_ring,
    icon::Icon,
    pointer,
    switch::{self, switch},
    tooltip::{Help, WithTooltip},
};
use crate::presentation::panel::theme::{self, Weight, color, radius};

const NODE: f32 = 24.0;
const RAIL: f32 = NODE + 10.0;
const HEADER: f32 = 56.0;
const PADDING: f32 = 12.0;
const CHEVRON: f32 = 16.0;
/// Kept for the cost, so that a figure that changes moves nothing.
const COST_WIDTH: f32 = 52.0;

/// The switch of a step that can be turned off as a whole.
pub struct StepSwitch<'a> {
    pub value: &'a mut bool,
    pub label: &'a str,
    pub is_enabled: bool,
    pub help: Help,
}

/// One stage of a chain: its place on the rail, what it does now, what it costs, and its settings once opened.
pub struct StepCard<'a> {
    pub number: usize,
    pub title: &'a str,
    pub summary: &'a str,
    pub cost: &'a str,
    /// A few words when something was changed.
    pub changes: Option<String>,
    pub is_on: bool,
    pub is_open: bool,
    pub is_last: bool,
    pub help: Help,
    pub switch: Option<StepSwitch<'a>>,
}

impl StepCard<'_> {
    /// Returns whether the title was clicked, to open or close it.
    pub fn show(mut self, ui: &mut Ui, content: impl FnOnce(&mut Ui)) -> bool {
        let outer = ui.available_rect_before_wrap();
        let mut child = ui.new_child(UiBuilder::new().max_rect(outer.with_min_x(outer.left() + RAIL)));
        let frame = Frame::new()
            .fill(color::CARD)
            .stroke(Stroke::new(1.0, color::BORDER))
            .corner_radius(CornerRadius::same(radius::LG));

        let is_toggled = frame
            .show(&mut child, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let header = self.header(ui);
                let id = Id::unique(("step", self.title));
                let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, self.is_open);
                state.set_open(self.is_open);
                state.show_body_unindented(ui, |ui| {
                    let margin = Margin { left: 12, right: 12, top: 4, bottom: 12 };
                    Frame::new().inner_margin(margin).show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = theme::GAP;
                        ui.set_width(ui.available_width());
                        content(ui);
                    });
                });

                header.clicked()
            })
            .inner;

        let place = child.min_rect().with_min_x(outer.left());
        ui.allocate_rect(place, Sense::hover());
        self.rail(ui, place);

        is_toggled
    }

    fn rail(&self, ui: &Ui, place: Rect) {
        let painter = ui.painter();
        let center = pos2(place.left() + NODE / 2.0, place.top() + HEADER / 2.0);
        if !self.is_last {
            let line = center.y + NODE / 2.0..=place.bottom() + ui.spacing().item_spacing.y + (HEADER - NODE) / 2.0;
            painter.vline(center.x, line, Stroke::new(1.0, color::RING));
        }

        let ink = if self.is_on {
            painter.circle_filled(center, NODE / 2.0, color::PRIMARY);
            color::PRIMARY_FOREGROUND
        } else {
            painter.circle_stroke(center, NODE / 2.0 - 0.5, Stroke::new(1.0, color::RING));
            color::MUTED_FOREGROUND
        };
        let font = theme::font(theme::XS, Weight::Medium);
        painter.text(center, egui::Align2::CENTER_CENTER, self.number, font, ink);
    }

    fn header(&mut self, ui: &mut Ui) -> Response {
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), HEADER), Sense::click());
        let (is_enabled, is_open, title) = (ui.is_enabled(), self.is_open, self.title);
        response.widget_info(|| WidgetInfo::selected(Role::Button, is_enabled, is_open, title));
        if response.hovered() {
            ui.painter().rect_filled(rect, radius::LG, color::at(color::MUTED, 50.0));
        }
        if response.has_focus() {
            focus_ring(ui.painter(), rect, radius::LG);
        }

        let chevron = pos2(rect.right() - PADDING - CHEVRON / 2.0, rect.center().y);
        let turn = if self.is_open { std::f32::consts::PI } else { 0.0 };
        let turn = ui.ctx().animate_value_with_time(response.id, turn, ui.style().animation_time);
        Icon::ChevronDown.paint_turned(ui.painter(), chevron, CHEVRON, color::MUTED_FOREGROUND, turn);

        let mut end = chevron.x - CHEVRON / 2.0 - theme::GAP;
        let response = pointer(ui, response).tooltip(self.help.clone());
        if let Some(switch) = &mut self.switch {
            let place = Rect::from_min_max(pos2(end - switch::WIDTH, rect.top()), pos2(end, rect.bottom()));
            switch.show(ui, place);
            end = place.left() - theme::GAP;
        }
        self.texts(ui, rect.with_min_x(rect.left() + PADDING).with_max_x(end));

        response
    }

    fn texts(&self, ui: &Ui, place: Rect) {
        let painter = ui.painter();
        let cost = theme::font(theme::XS, Weight::Regular);
        let cost = painter.layout_no_wrap(self.cost.to_owned(), cost, color::MUTED_FOREGROUND);
        let cost_width = cost.size().x.max(COST_WIDTH);
        let corner = pos2(place.right() - cost.size().x, place.center().y - cost.size().y / 2.0);
        painter.galley(corner, cost, color::MUTED_FOREGROUND);

        let room = place.width() - cost_width - theme::GAP;
        let top = place.center().y - (theme::SM.line + theme::XS.line) / 2.0;
        let title = one_line(ui, self.title, theme::font(theme::SM, Weight::Medium), color::FOREGROUND, room);
        let badge_corner = pos2(place.left() + title.size().x + theme::GAP, top - 1.0);
        painter.galley(pos2(place.left(), top), title, color::FOREGROUND);
        if let Some(changes) = &self.changes {
            badge::paint(painter, badge_corner, changes, badge::Variant::Secondary);
        }

        let summary = theme::font(theme::XS, Weight::Regular);
        let summary = one_line(ui, self.summary, summary, color::MUTED_FOREGROUND, room);
        painter.galley(pos2(place.left(), top + theme::SM.line + 1.0), summary, color::MUTED_FOREGROUND);
    }
}

impl StepSwitch<'_> {
    fn show(&mut self, ui: &mut Ui, place: Rect) {
        let layout = Layout::left_to_right(Align::Center);
        let mut ui = ui.new_child(UiBuilder::new().max_rect(place).layout(layout));
        ui.spacing_mut().item_spacing = Vec2::ZERO;

        ui.add_enabled_ui(self.is_enabled, |ui| {
            switch(ui, self.value, self.label).tooltip(self.help.clone());
        });
    }
}

fn one_line(ui: &Ui, text: &str, font: egui::FontId, ink: egui::Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let format = TextFormat { font_id: font, color: ink, ..TextFormat::default() };
    let mut job = LayoutJob::single_section(text.to_owned(), format);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);

    ui.painter().layout_job(job)
}
