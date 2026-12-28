//! What the overlay does right now: its state, the sizes, the frame rate and the GPU time.

use egui::{CornerRadius, Frame, Margin, Response, Stroke, Ui, vec2};

use super::{
    kit::{
        badge::{self, badge},
        tooltip::WithTooltip,
    },
    state::PanelState,
    theme::{self, Weight, color, radius},
};
use crate::domain::session::{Phase, SessionStatus};

/// Below that width, the figures go two by two.
const FOUR_COLUMNS: f32 = 440.0;

struct Figure {
    name: &'static str,
    value: String,
    help: String,
}

pub fn show(ui: &mut Ui, state: &PanelState) {
    let frame = Frame::new()
        .fill(color::CARD)
        .stroke(Stroke::new(1.0, color::BORDER))
        .corner_radius(CornerRadius::same(radius::XL))
        .inner_margin(Margin::same(11));

    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        header(ui, state);

        if let Some(session) = state.session.as_ref().filter(|session| session.phase == Phase::Running) {
            ui.add_space(4.0);
            figures(ui, &figures_of(session));
        }
    });
}

fn header(ui: &mut Ui, state: &PanelState) {
    let (name, variant) = match state.session.as_ref().map(|session| session.phase) {
        Some(Phase::Running) => ("Running", badge::Variant::Default),
        Some(Phase::Hidden) => ("Hidden", badge::Variant::Secondary),
        Some(Phase::Starting) => ("Starting", badge::Variant::Secondary),
        None if state.is_launching => ("Starting", badge::Variant::Secondary),
        None => ("Stopped", badge::Variant::Secondary),
    };

    ui.horizontal_top(|ui| {
        badge(ui, name, variant);
        ui.vertical(|ui| {
            ui.add_space(2.0);
            ui.label(theme::muted(message(state)));
        });
    });
}

fn message(state: &PanelState) -> String {
    let Some(session) = &state.session else {
        let text = if state.is_launching { "Opening the overlay." } else { "Choose a window, then press Start." };
        return text.to_owned();
    };

    match (session.phase, &session.neural_off) {
        (Phase::Starting, _) => "Opening the overlay.".to_owned(),
        (Phase::Hidden, _) => "The overlay waits for its window to be the active one. Move this panel to another \
                               screen to see changes live."
            .to_owned(),
        (Phase::Running, Some(reason)) => format!("DLSS 5 is not running: {reason}."),
        (Phase::Running, None) if session.neural_ms > 0.0 => {
            format!("DLSS 5 takes {:.1} ms of each frame.", session.neural_ms)
        }
        (Phase::Running, None) => "The video is enhanced without DLSS 5.".to_owned(),
    }
}

fn figures_of(session: &SessionStatus) -> [Figure; 4] {
    [
        Figure {
            name: "Video",
            value: size(session.source),
            help: "Size of the picture before it is enhanced.".to_owned(),
        },
        Figure { name: "Screen", value: size(session.output), help: "Size of the enhanced picture.".to_owned() },
        Figure {
            name: "Frame rate",
            value: format!("{:.0} fps", session.fps),
            help: "Frames enhanced per second. A paused video sends none.".to_owned(),
        },
        Figure {
            name: "GPU time",
            value: format!("{:.1} ms", session.total_ms),
            help: format!(
                "Per frame, of which {:.1} ms for DLSS 5. At 60 fps, a frame lasts 16.7 ms.",
                session.neural_ms
            ),
        },
    ]
}

fn figures(ui: &mut Ui, figures: &[Figure]) {
    let columns = if ui.available_width() < FOUR_COLUMNS { 2 } else { 4 };
    let width = (ui.available_width() - theme::GAP * (columns - 1) as f32) / columns as f32;

    for row in figures.chunks(columns) {
        ui.horizontal(|ui| {
            for figure in row {
                figure_cell(ui, figure, width).tooltip(&figure.help);
            }
        });
    }
}

fn figure_cell(ui: &mut Ui, figure: &Figure, width: f32) -> Response {
    let height = theme::XS.line + theme::SM.line;

    ui.allocate_ui(vec2(width, height), |ui| {
        ui.vertical(|ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(theme::muted(figure.name));
            ui.label(theme::text(&figure.value, theme::SM, Weight::Mono));
        });
    })
    .response
}

fn size((width, height): (u32, u32)) -> String {
    format!("{width} × {height}")
}
