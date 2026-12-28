use egui::{CornerRadius, Frame, Label, Margin, Sense, Stroke, Ui, Vec2, vec2};

use super::{button::Button, icon::Icon, tooltip::WithTooltip};
use crate::presentation::panel::theme::{self, Weight, color, height, radius};

/// Returns whether it was dismissed.
pub fn alert(ui: &mut Ui, text: &str, is_problem: bool) -> bool {
    let (icon, ink) =
        if is_problem { (Icon::CircleAlert, color::DESTRUCTIVE) } else { (Icon::CircleCheck, color::FOREGROUND) };
    let frame = Frame::new()
        .fill(color::CARD)
        .stroke(Stroke::new(1.0, color::BORDER))
        .corner_radius(CornerRadius::same(radius::LG))
        .inner_margin(Margin::symmetric(9, 7));

    frame
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                let (place, _) = ui.allocate_exact_size(Vec2::splat(theme::SM.line), Sense::hover());
                icon.paint(ui.painter(), place.center(), 16.0, ink);

                let width = ui.available_width() - height::SM - theme::GAP;
                ui.allocate_ui(vec2(width, 0.0), |ui| {
                    ui.set_width(width);
                    // A row never breaks a text on its own.
                    ui.add(Label::new(theme::text(text, theme::SM, Weight::Regular).color(ink)).wrap());
                });
                Button::icon(Icon::X, "Close").show(ui).tooltip("Hides this message.").clicked()
            })
            .inner
        })
        .inner
}
