//! The first steps, for someone who opens the panel for the first time.

use egui::{Align, CornerRadius, Frame, Label, Layout, Margin, Sense, Stroke, Ui, vec2};

use super::{
    kit::{button::Button, icon::Icon, tooltip::WithTooltip},
    state::{Intent, PanelState},
    theme::{self, Weight, color, radius},
};

const NODE: f32 = 20.0;

struct FirstStep {
    title: &'static str,
    text: &'static str,
    is_done: bool,
}

pub fn show(ui: &mut Ui, state: &mut PanelState, intents: &mut Vec<Intent>) {
    if !state.is_guided {
        return;
    }

    let frame = Frame::new()
        .stroke(Stroke::new(1.0, color::INPUT))
        .corner_radius(CornerRadius::same(radius::LG))
        .inner_margin(Margin::same(11));
    frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(theme::text("A better picture in 3 steps", theme::SM, Weight::Semibold));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let close = Button::icon(Icon::X, "Close the first steps").show(ui);
                if close.tooltip("Hides the first steps for good.").clicked() {
                    intents.push(Intent::FinishGuide);
                }
            });
        });

        for (index, step) in first_steps(state).iter().enumerate() {
            first_step(ui, index + 1, step);
        }
    });
}

fn first_steps(state: &PanelState) -> Vec<FirstStep> {
    let mut steps = vec![FirstStep {
        title: "Play a video in a window",
        text: "YouTube, Twitch or any player. Silmaril finds the window by itself.",
        is_done: state.window.is_some(),
    }];
    if state.machine.neural_obstacle.is_none() {
        steps.push(FirstStep {
            title: "Import the DLSS 5 model",
            text: "The strongest effect needs a file from NVIDIA. You can do it later: the rest works without it.",
            is_done: !state.machine.imported.is_empty(),
        });
    }
    steps.push(FirstStep {
        title: "Press Start",
        text: "The better picture appears over the video. Press Stop to go back.",
        is_done: false,
    });

    steps
}

fn first_step(ui: &mut Ui, number: usize, step: &FirstStep) {
    ui.horizontal_top(|ui| {
        let (place, _) = ui.allocate_exact_size(vec2(NODE, NODE), Sense::hover());
        if step.is_done {
            Icon::CircleCheck.paint(ui.painter(), place.center(), NODE, color::FOREGROUND);
        } else {
            let font = theme::font(theme::XS, Weight::Medium);
            ui.painter().circle_stroke(place.center(), NODE / 2.0 - 1.5, Stroke::new(1.0, color::RING));
            ui.painter().text(place.center(), egui::Align2::CENTER_CENTER, number, font, color::FOREGROUND);
        }

        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(theme::text(step.title, theme::SM, Weight::Medium));
            ui.add(Label::new(theme::muted(step.text)).wrap());
        });
    });
}
