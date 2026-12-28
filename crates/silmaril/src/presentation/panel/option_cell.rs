use egui::{
    Color32, CursorIcon, FontId, Response, Sense, Stroke, StrokeKind, TextFormat, TextStyle, Ui, WidgetInfo,
    accesskit::Role, text::LayoutJob, vec2,
};
use silmaril_settings::ChoiceOption;

use super::theme;

const PADDING: f32 = 10.0;
const NARROWEST: f32 = 165.0;

/// One option among several, with what it is made for in plain sight.
pub struct OptionCell<'a> {
    pub option: &'a ChoiceOption,
    pub is_selected: bool,
    pub is_default: bool,
    /// Why it cannot be picked, shown in place of the summary.
    pub unavailable: Option<&'a str>,
}

/// Lays the options out in as many columns as fit. Returns the index of the one clicked.
pub fn option_grid(ui: &mut Ui, cells: &[OptionCell<'_>]) -> Option<usize> {
    let gap = ui.spacing().item_spacing.x;
    let available = ui.available_width();
    let columns = (((available + gap) / (NARROWEST + gap)) as usize).clamp(1, 3);
    let width = (available - gap * (columns - 1) as f32) / columns as f32;
    let mut clicked = None;

    for (row_index, row) in cells.chunks(columns).enumerate() {
        let height = row.iter().map(|cell| cell.height(ui, width)).fold(0.0, f32::max);

        ui.horizontal(|ui| {
            for (index, cell) in row.iter().enumerate() {
                if cell.show(ui, width, height).clicked() {
                    clicked = Some(row_index * columns + index);
                }
            }
        });
    }

    clicked
}

impl OptionCell<'_> {
    fn text(&self, ui: &Ui, width: f32) -> LayoutJob {
        let is_dim = !ui.is_enabled() || self.unavailable.is_some();
        let small = TextStyle::Small.resolve(ui.style());
        let mut job = LayoutJob::default();
        job.wrap.max_width = width - 2.0 * PADDING;

        write(&mut job, self.option.label, theme::strong(), if is_dim { theme::QUIET } else { theme::TEXT });
        if self.option.recommended {
            write(&mut job, "  Recommended", small.clone(), theme::SILVER);
        }
        write(&mut job, "\n", small.clone(), theme::QUIET);
        write(&mut job, self.unavailable.unwrap_or(self.option.summary), small, theme::QUIET);

        job
    }

    fn height(&self, ui: &Ui, width: f32) -> f32 {
        ui.painter().layout_job(self.text(ui, width)).size().y + 14.0
    }

    fn show(&self, ui: &mut Ui, width: f32, height: f32) -> Response {
        let is_enabled = ui.is_enabled() && self.unavailable.is_none();
        let sense = if is_enabled { Sense::click() } else { Sense::hover() };
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), sense);
        let label = self.option.label;
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, is_enabled, self.is_selected, label));

        let border = match (response.has_focus(), self.is_selected) {
            (true, _) => Stroke::new(2.0, theme::TEXT),
            (false, true) => Stroke::new(1.5, theme::accent(self.is_default)),
            (false, false) => Stroke::new(1.0, theme::RAISED),
        };
        let is_lit = self.is_selected || (is_enabled && response.hovered());
        let fill = if is_lit { theme::RAISED } else { theme::NIGHT };
        let text = ui.painter().layout_job(self.text(ui, width));
        ui.painter().rect(rect, 5.0, fill, border, StrokeKind::Inside);
        ui.painter().galley(rect.min + vec2(PADDING, 7.0), text, theme::TEXT);

        let response = response.on_hover_text(self.option.detail);
        if is_enabled { response.on_hover_cursor(CursorIcon::PointingHand) } else { response }
    }
}

fn write(job: &mut LayoutJob, text: &str, font_id: FontId, color: Color32) {
    job.append(text, 0.0, TextFormat { font_id, color, ..TextFormat::default() });
}
