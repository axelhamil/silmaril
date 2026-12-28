use std::sync::Arc;

use egui::{Color32, Galley, Response, Sense, Stroke, StrokeKind, Ui, WidgetInfo, accesskit::Role, vec2};

use super::{focus_ring, icon::Icon, pointer};
use crate::presentation::panel::theme::{self, Weight, color, height, radius};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Default,
    Outline,
    Ghost,
    Destructive,
}

const PADDING: f32 = 10.0;

pub struct Button<'a> {
    label: &'a str,
    icon: Option<Icon>,
    variant: Variant,
    is_small: bool,
}

impl<'a> Button<'a> {
    pub fn new(label: &'a str, variant: Variant) -> Self {
        Self { label, icon: None, variant, is_small: false }
    }

    /// A square ghost button. Its label is only read aloud.
    pub fn icon(icon: Icon, label: &'a str) -> Self {
        Self { label, icon: Some(icon), variant: Variant::Ghost, is_small: true }
    }

    pub fn small(self) -> Self {
        Self { is_small: true, ..self }
    }

    /// The width it will take.
    pub fn width(&self, ui: &Ui) -> f32 {
        if self.icon.is_some() { self.height() } else { self.text(ui).size().x + 2.0 * PADDING }
    }

    fn height(&self) -> f32 {
        if self.is_small { height::SM } else { height::DEFAULT }
    }

    fn text(&self, ui: &Ui) -> Arc<Galley> {
        let size = if self.is_small { theme::BUTTON_SM } else { theme::SM };
        ui.painter().layout_no_wrap(self.label.to_owned(), theme::font(size, Weight::Medium), self.ink())
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let text = self.text(ui);
        let size = vec2(self.width(ui), self.height());
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let is_enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::labeled(Role::Button, is_enabled, self.label));

        let corner = if self.is_small { radius::MD } else { radius::LG };
        let rect_pressed = if response.is_pointer_button_down_on() { rect.translate(vec2(0.0, 1.0)) } else { rect };
        ui.painter().rect(rect_pressed, corner, self.fill(&response), self.border(), StrokeKind::Inside);
        if response.has_focus() {
            focus_ring(ui.painter(), rect_pressed, corner);
        }
        match self.icon {
            Some(icon) => {
                let ink = if response.hovered() { color::FOREGROUND } else { color::MUTED_FOREGROUND };
                icon.paint(ui.painter(), rect_pressed.center(), 14.0, ink);
            }
            None => {
                ui.painter().galley(rect_pressed.center() - text.size() / 2.0, text, self.ink());
            }
        }

        pointer(ui, response)
    }

    fn ink(&self) -> Color32 {
        match self.variant {
            Variant::Default => color::PRIMARY_FOREGROUND,
            Variant::Outline | Variant::Ghost => color::FOREGROUND,
            Variant::Destructive => color::DESTRUCTIVE,
        }
    }

    fn fill(&self, response: &Response) -> Color32 {
        match (self.variant, response.hovered()) {
            (Variant::Default, false) => color::PRIMARY,
            (Variant::Default, true) => color::at(color::PRIMARY, 80.0),
            (Variant::Outline, false) => color::at(color::INPUT, 30.0),
            (Variant::Outline, true) => color::at(color::INPUT, 50.0),
            (Variant::Ghost, false) => Color32::TRANSPARENT,
            (Variant::Ghost, true) => color::at(color::MUTED, 50.0),
            (Variant::Destructive, false) => color::at(color::DESTRUCTIVE, 20.0),
            (Variant::Destructive, true) => color::at(color::DESTRUCTIVE, 30.0),
        }
    }

    fn border(&self) -> Stroke {
        if self.variant == Variant::Outline { Stroke::new(1.0, color::INPUT) } else { Stroke::NONE }
    }
}
