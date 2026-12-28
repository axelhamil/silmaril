use egui::{
    Rect, Sense, Stroke, Ui, UiBuilder, WidgetInfo, accesskit::Role, collapsing_header::CollapsingState, pos2, vec2,
};

use super::{focus_ring, icon::Icon, pointer};
use crate::presentation::panel::theme::{self, Weight, color, radius};

const HEIGHT: f32 = 40.0;

pub struct Collapsible<'a> {
    pub title: &'a str,
    pub is_open_at_first: bool,
}

impl Collapsible<'_> {
    /// `action` goes at the right of the title, before the chevron.
    pub fn show<A>(self, ui: &mut Ui, action: impl FnOnce(&mut Ui) -> A, content: impl FnOnce(&mut Ui)) -> A {
        let id = ui.make_persistent_id(self.title);
        let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, self.is_open_at_first);

        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::click());
        if response.clicked() {
            state.toggle(ui);
        }
        let (is_enabled, is_open) = (ui.is_enabled(), state.is_open());
        response.widget_info(|| WidgetInfo::selected(Role::Button, is_enabled, is_open, self.title));
        self.paint(ui, rect, response.hovered(), state.openness(ui.ctx()));
        if response.has_focus() {
            focus_ring(ui.painter(), rect.shrink2(vec2(0.0, 4.0)), radius::LG);
        }
        pointer(ui, response);

        let corner = rect.with_max_x(rect.right() - 16.0 - theme::GAP);
        let layout = egui::Layout::right_to_left(egui::Align::Center);
        let action = action(&mut ui.new_child(UiBuilder::new().max_rect(corner).layout(layout)));

        state.show_body_unindented(ui, |ui| {
            content(ui);
            ui.add_space(theme::GAP);
        });

        action
    }

    fn paint(&self, ui: &Ui, rect: Rect, is_hovered: bool, openness: f32) {
        let font = theme::font(theme::SM, Weight::Medium);
        let title = ui.painter().layout_no_wrap(self.title.to_owned(), font, color::FOREGROUND);
        let corner = pos2(rect.left(), rect.center().y - title.size().y / 2.0);
        if is_hovered {
            let line = corner.y + title.size().y - 1.0;
            let width = corner.x..=corner.x + title.size().x;
            ui.painter().hline(width, line, Stroke::new(1.0, color::FOREGROUND));
        }
        ui.painter().galley(corner, title, color::FOREGROUND);

        let chevron = pos2(rect.right() - 8.0, rect.center().y);
        let angle = openness * std::f32::consts::PI;
        Icon::ChevronDown.paint_turned(ui.painter(), chevron, 16.0, color::MUTED_FOREGROUND, angle);
    }
}
