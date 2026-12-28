use egui::{
    Align2, Color32, CornerRadius, Frame, Id, Margin, Popup, Response, ScrollArea, Sense, Stroke, StrokeKind,
    TextFormat, Ui, WidgetInfo, accesskit::Role, pos2, text::LayoutJob, vec2,
};

use super::{focus_ring, icon::Icon, pointer};
use crate::presentation::panel::theme::{self, Weight, color, height, radius};

const TALLEST: f32 = 320.0;

pub struct Selected {
    pub trigger: Response,
    /// Index of the option that was clicked.
    pub picked: Option<usize>,
}

pub struct Select<'a> {
    /// Unique in the panel, and what is read aloud.
    pub label: &'a str,
    /// Shown while nothing is selected.
    pub placeholder: &'a str,
    /// Shown in the list when it has no option.
    pub empty: &'a str,
    pub options: &'a [String],
    pub selected: Option<usize>,
}

impl Select<'_> {
    pub fn show(self, ui: &mut Ui, width: f32) -> Selected {
        let trigger = self.trigger(ui, width);
        let popup = Popup::menu(&trigger).id(Id::unique(self.label)).width(width).gap(4.0).frame(frame());

        let list = popup.show(|ui| {
            ui.set_width(width - 8.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            ScrollArea::vertical().max_height(TALLEST).show(ui, |ui| self.list(ui)).inner
        });

        Selected { trigger, picked: list.and_then(|list| list.inner) }
    }

    fn trigger(&self, ui: &mut Ui, width: f32) -> Response {
        let (rect, response) = ui.allocate_exact_size(vec2(width, height::DEFAULT), Sense::click());
        let value = self.selected.and_then(|index| self.options.get(index));
        let (text, ink) = match value {
            Some(value) => (value.as_str(), color::FOREGROUND),
            None => (self.placeholder, color::MUTED_FOREGROUND),
        };
        let is_enabled = ui.is_enabled();
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::ComboBox, is_enabled, self.label);
            info.current_text_value = Some(text.to_owned());
            info
        });

        let share = if response.hovered() { 50.0 } else { 30.0 };
        let border = Stroke::new(1.0, color::INPUT);
        ui.painter().rect(rect, radius::LG, color::at(color::INPUT, share), border, StrokeKind::Inside);
        if response.has_focus() {
            focus_ring(ui.painter(), rect, radius::LG);
        }
        write(ui, text, ink, pos2(rect.left() + 10.0, rect.center().y), width - 10.0 - 6.0 - 16.0 - 8.0);
        let chevron = pos2(rect.right() - 16.0, rect.center().y);
        Icon::ChevronDown.paint(ui.painter(), chevron, 16.0, color::MUTED_FOREGROUND);

        pointer(ui, response)
    }

    fn list(&self, ui: &mut Ui) -> Option<usize> {
        if self.options.is_empty() {
            ui.label(theme::muted(self.empty));
        }

        let mut picked = None;
        for (index, option) in self.options.iter().enumerate() {
            if item(ui, option, self.selected == Some(index)) {
                picked = Some(index);
                ui.close();
            }
        }

        picked
    }
}

fn item(ui: &mut Ui, text: &str, is_selected: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height::SM), Sense::click());
    let is_enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(Role::ListBoxOption, is_enabled, is_selected, text));

    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, radius::MD, color::ACCENT);
    }
    write(ui, text, color::FOREGROUND, pos2(rect.left() + 6.0, rect.center().y), rect.width() - 6.0 - 32.0);
    if is_selected {
        Icon::Check.paint(ui.painter(), pos2(rect.right() - 16.0, rect.center().y), 16.0, color::FOREGROUND);
    }

    pointer(ui, response).clicked()
}

/// One line, cut with an ellipsis where it does not fit.
fn write(ui: &Ui, text: &str, ink: Color32, middle_left: egui::Pos2, width: f32) {
    let format = TextFormat { font_id: theme::font(theme::SM, Weight::Regular), color: ink, ..TextFormat::default() };
    let mut job = LayoutJob::single_section(text.to_owned(), format);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);

    let galley = ui.painter().layout_job(job);
    let corner = Align2::LEFT_CENTER.anchor_size(middle_left, galley.size()).min;
    ui.painter().galley(corner, galley, ink);
}

fn frame() -> Frame {
    Frame::new()
        .fill(color::POPOVER)
        .stroke(Stroke::new(1.0, color::at(color::FOREGROUND, 10.0)))
        .corner_radius(CornerRadius::same(radius::LG))
        .inner_margin(Margin::same(3))
}
