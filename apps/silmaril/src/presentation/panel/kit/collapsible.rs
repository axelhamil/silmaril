use egui::{
    Align2, Rect, Sense, Stroke, Ui, WidgetInfo, accesskit::Role, collapsing_header::CollapsingState, pos2, vec2,
};

use super::{focus_ring, icon::Icon, pointer, tooltip::WithTooltip};
use crate::presentation::panel::theme::{self, Weight, color, radius};

const HEIGHT: f32 = 40.0;

pub struct Collapsible<'a> {
    pub title: &'a str,
    /// Beside the title, seen while it is closed too.
    pub note: &'a str,
    pub is_open_at_first: bool,
    pub help: &'a str,
}

impl Collapsible<'_> {
    pub fn show(self, ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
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
        pointer(ui, response).tooltip(self.help);

        state.show_body_unindented(ui, |ui| {
            content(ui);
            ui.add_space(theme::GAP);
        });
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

        if !self.note.is_empty() {
            let font = theme::font(theme::XS, Weight::Medium);
            let right = pos2(rect.right() - 24.0, rect.center().y);
            ui.painter().text(right, Align2::RIGHT_CENTER, self.note, font, color::MUTED_FOREGROUND);
        }

        let chevron = pos2(rect.right() - 8.0, rect.center().y);
        let angle = openness * std::f32::consts::PI;
        Icon::ChevronDown.paint_turned(ui.painter(), chevron, 16.0, color::MUTED_FOREGROUND, angle);
    }
}
