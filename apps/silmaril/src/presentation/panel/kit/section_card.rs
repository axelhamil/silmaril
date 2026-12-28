use egui::{
    Align, CornerRadius, CursorIcon, EventFilter, Frame, Id, Label, Layout, Margin, Rect, Response, Sense, Stroke, Ui,
    UiBuilder, Vec2, WidgetInfo, accesskit::Role, collapsing_header::CollapsingState, pos2, text::LayoutJob,
    text::TextFormat, vec2,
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
const GRIP: f32 = 14.0;
/// From the left of the card to its texts, past the handle.
const PAST_GRIP: f32 = 28.0;
/// Kept for the cost, so that a figure that changes moves nothing.
const COST_WIDTH: f32 = 52.0;

/// The switch of a section that can be turned off as a whole.
pub struct SectionSwitch<'a> {
    pub value: &'a mut bool,
    pub label: &'a str,
    pub is_enabled: bool,
    pub help: Help,
}

/// The place of a section among those that can be moved.
pub struct Grip {
    /// Read aloud, such as "2 of 6".
    pub place: String,
    pub help: Help,
}

pub struct ShownCard {
    /// The title was clicked, to open or close the card.
    pub is_toggled: bool,
    pub place: Rect,
    /// What the pointer and the keyboard do to the handle.
    pub grip: Option<Response>,
}

/// One stage of a chain: its place on the rail, what it does now, what it costs, and its settings once opened.
pub struct SectionCard<'a> {
    pub number: usize,
    pub title: &'a str,
    pub summary: &'a str,
    pub cost: &'a str,
    /// A few words when something was changed.
    pub changes: Option<String>,
    pub is_on: bool,
    pub is_open: bool,
    pub is_last: bool,
    /// Keeps the room of the handle, so that the titles of a list line up.
    pub is_in_movable_list: bool,
    /// `None` for a stage that keeps its place.
    pub grip: Option<Grip>,
    /// What is wrong with it, in one line.
    pub warning: Option<&'a str>,
    pub help: Help,
    pub switch: Option<SectionSwitch<'a>>,
}

impl SectionCard<'_> {
    pub fn show(mut self, ui: &mut Ui, content: impl FnOnce(&mut Ui)) -> ShownCard {
        let outer = ui.available_rect_before_wrap();
        // Tied to the section, not to its place: the focus and the animations follow a section that moves.
        let builder = UiBuilder::new().scope_id(Id::unique(("section card", self.title)));
        let mut child = ui.new_child(builder.max_rect(outer.with_min_x(outer.left() + RAIL)));
        if ui.ctx().is_being_dragged(self.grip_id()) {
            child.set_opacity(0.5);
        }
        let frame = Frame::new()
            .fill(color::CARD)
            .stroke(Stroke::new(1.0, color::BORDER))
            .corner_radius(CornerRadius::same(radius::LG));

        let (is_toggled, grip) = frame
            .show(&mut child, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let (header, grip) = self.header(ui);
                if let Some(warning) = self.warning {
                    warning_line(ui, warning);
                }
                let id = Id::unique(("section", self.title));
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

                (header.clicked(), grip)
            })
            .inner;

        let place = child.min_rect().with_min_x(outer.left());
        ui.allocate_rect(place, Sense::hover());
        self.rail(ui, place);

        ShownCard { is_toggled, place, grip }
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

    fn grip_id(&self) -> Id {
        Id::unique(("section grip", self.title))
    }

    fn grip(&self, ui: &Ui, header: Rect) -> Option<Response> {
        let grip = self.grip.as_ref()?;
        let place = header.with_max_x(header.left() + PAST_GRIP);
        let response = ui.interact(place, self.grip_id(), Sense::drag());
        let label = format!("Move {}", self.title);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
        response.ctx.accesskit_node_builder(response.id, |node| node.set_value(grip.place.clone()));

        // Otherwise the arrows also move the focus to another control.
        let arrows = EventFilter { vertical_arrows: true, ..EventFilter::default() };
        ui.memory_mut(|memory| memory.set_focus_lock_filter(response.id, arrows));

        if response.has_focus() {
            focus_ring(ui.painter(), place.shrink2(vec2(4.0, 12.0)), radius::MD);
        }
        let is_lit = response.hovered() || response.dragged() || response.has_focus();
        let ink = if is_lit { color::FOREGROUND } else { color::MUTED_FOREGROUND };
        Icon::GripVertical.paint(ui.painter(), place.center(), GRIP, ink);

        let cursor = if response.dragged() { CursorIcon::Grabbing } else { CursorIcon::Grab };
        Some(response.on_hover_and_drag_cursor(cursor).tooltip(grip.help.clone()))
    }

    fn header(&mut self, ui: &mut Ui) -> (Response, Option<Response>) {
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
        let start = if self.is_in_movable_list { PAST_GRIP } else { PADDING };
        self.texts(ui, rect.with_min_x(rect.left() + start).with_max_x(end));
        let grip = self.grip(ui, rect);

        (response, grip)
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

impl SectionSwitch<'_> {
    fn show(&mut self, ui: &mut Ui, place: Rect) {
        let layout = Layout::left_to_right(Align::Center);
        let mut ui = ui.new_child(UiBuilder::new().max_rect(place).layout(layout));
        ui.spacing_mut().item_spacing = Vec2::ZERO;

        ui.add_enabled_ui(self.is_enabled, |ui| {
            switch(ui, self.value, self.label).tooltip(self.help.clone());
        });
    }
}

fn warning_line(ui: &mut Ui, text: &str) {
    let margin = Margin { left: 7, right: 12, top: 0, bottom: 10 };
    Frame::new().inner_margin(margin).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            let (place, _) = ui.allocate_exact_size(Vec2::splat(GRIP), Sense::hover());
            Icon::TriangleAlert.paint(ui.painter(), place.center() + vec2(0.0, 1.0), GRIP, color::FOREGROUND);
            ui.add(Label::new(theme::text(text, theme::XS, Weight::Medium)).wrap());
        });
    });
}

fn one_line(ui: &Ui, text: &str, font: egui::FontId, ink: egui::Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let format = TextFormat { font_id: font, color: ink, ..TextFormat::default() };
    let mut job = LayoutJob::single_section(text.to_owned(), format);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);

    ui.painter().layout_job(job)
}
