use egui::{CornerRadius, Frame, Margin, Response, Tooltip};

use crate::presentation::panel::theme::{self, color, radius};

pub trait WithTooltip {
    /// Shown on hover, also when the control is disabled.
    fn tooltip(self, text: impl Into<String>) -> Self;
}

impl WithTooltip for Response {
    fn tooltip(self, text: impl Into<String>) -> Self {
        let mut tooltip = if self.enabled() { Tooltip::for_enabled(&self) } else { Tooltip::for_disabled(&self) };
        tooltip.popup = tooltip.popup.frame(frame()).gap(4.0);

        tooltip.show(|ui| {
            ui.label(theme::text(text, theme::XS, theme::Weight::Regular).color(color::BACKGROUND));
        });

        self
    }
}

fn frame() -> Frame {
    Frame::new()
        .fill(color::FOREGROUND)
        .corner_radius(CornerRadius::same(radius::MD))
        .inner_margin(Margin::symmetric(12, 6))
}
