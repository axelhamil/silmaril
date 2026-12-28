use std::sync::Arc;

use egui::{
    Color32, Galley, Painter, Rect, Response, Sense, Stroke, StrokeKind, Ui, WidgetInfo, accesskit::Role, pos2, vec2,
};

use super::{
    badge, focus_ring, pointer,
    tooltip::{Help, WithTooltip},
};
use crate::presentation::panel::theme::{self, Weight, color, radius};

const PADDING: f32 = 10.0;
const RADIO: f32 = 16.0;
const NOTE_GAP: f32 = 6.0;
/// Below that width, two columns are kept, but not three.
const COMFORTABLE: f32 = 190.0;
/// Below that one, a single column is.
const TIGHTEST: f32 = 140.0;

/// One option among several, with what it is made for in plain sight.
pub struct RadioCard<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub badge: Option<&'a str>,
    /// One more line, apart from the description.
    pub note: Option<String>,
    pub help: Help,
    pub is_selected: bool,
    pub is_enabled: bool,
}

/// Lays the cards out in one to three columns. When they do not fill the grid, the first row holds the few that are
/// left over and shares the full width among them, so that no hole is left. Returns the index of the one clicked.
pub fn radio_cards(ui: &mut Ui, cards: &[RadioCard<'_>]) -> Option<usize> {
    let gap = ui.spacing().item_spacing.x;
    let available = ui.available_width();
    let fewest = if available >= 2.0 * TIGHTEST + gap { 2 } else { 1 };
    let columns = (((available + gap) / (COMFORTABLE + gap)) as usize).clamp(fewest, 3).min(cards.len().max(1));
    let (first_row, full_rows) = cards.split_at(cards.len() % columns);
    let rows = std::iter::once(first_row).filter(|row| !row.is_empty()).chain(full_rows.chunks(columns));
    let mut row_start = 0;
    let mut clicked = None;

    for row in rows {
        let width = ((available - gap * (row.len() - 1) as f32) / row.len() as f32).floor();
        let height = row.iter().map(|card| card.height(ui.painter(), width)).fold(0.0, f32::max);

        ui.horizontal(|ui| {
            for (index, card) in row.iter().enumerate() {
                if card.show_sized(ui, width, height).clicked() {
                    clicked = Some(row_start + index);
                }
            }
        });
        row_start += row.len();
    }

    clicked
}

/// The texts of a card, laid out for its width.
struct Texts {
    title: Arc<Galley>,
    description: Arc<Galley>,
    note: Option<Arc<Galley>>,
    /// Beside the title, or under the description when there is no room.
    is_badge_below: bool,
}

impl RadioCard<'_> {
    pub fn show(&self, ui: &mut Ui, width: f32) -> Response {
        let height = self.height(ui.painter(), width);
        self.show_sized(ui, width, height)
    }

    fn texts(&self, painter: &Painter, width: f32) -> Texts {
        let room = width - 2.0 * PADDING - RADIO - theme::GAP;
        let title = theme::font(theme::SM, Weight::Medium);
        let title = painter.layout_no_wrap(self.title.to_owned(), title, color::FOREGROUND);
        let description = theme::font(theme::XS, Weight::Regular);
        let description = painter.layout(self.description.to_owned(), description, color::MUTED_FOREGROUND, room);
        let note = theme::font(theme::XS, Weight::Regular);
        let note = self.note.clone().map(|text| painter.layout(text, note, color::MUTED_FOREGROUND, room + RADIO));
        let needed = self.badge.map_or(0.0, |badge| title.size().x + theme::GAP + badge::size(painter, badge).x);

        Texts { title, description, note, is_badge_below: needed > room }
    }

    fn height(&self, painter: &Painter, width: f32) -> f32 {
        let texts = self.texts(painter, width);
        let badge = if texts.is_badge_below { 26.0 } else { 0.0 };

        let note = texts.note.map_or(0.0, |note| note.size().y + NOTE_GAP);

        2.0 * PADDING + theme::SM.line + 2.0 + texts.description.size().y + badge + note
    }

    fn show_sized(&self, ui: &mut Ui, width: f32, height: f32) -> Response {
        ui.add_enabled_ui(self.is_enabled, |ui| {
            let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
            let is_enabled = ui.is_enabled();
            response.widget_info(|| WidgetInfo::selected(Role::RadioButton, is_enabled, self.is_selected, self.title));
            self.paint(ui.painter(), rect, &response);

            pointer(ui, response).tooltip(self.help.clone())
        })
        .inner
    }

    fn paint(&self, painter: &Painter, rect: Rect, response: &Response) {
        let (fill, border) = match (self.is_selected, response.hovered()) {
            (true, _) => (color::at(color::PRIMARY, 10.0), color::at(color::PRIMARY, 20.0)),
            (false, true) => (color::at(color::MUTED, 50.0), color::BORDER),
            (false, false) => (Color32::TRANSPARENT, color::BORDER),
        };
        painter.rect(rect, radius::LG, fill, Stroke::new(1.0, border), StrokeKind::Inside);
        if response.has_focus() {
            focus_ring(painter, rect, radius::LG);
        }

        let corner = rect.min + vec2(PADDING, PADDING);
        let texts = self.texts(painter, rect.width());
        let below_title = corner + vec2(0.0, theme::SM.line + 2.0);
        if let Some(badge) = self.badge {
            let place = if texts.is_badge_below {
                below_title + vec2(0.0, texts.description.size().y + 6.0)
            } else {
                corner + vec2(texts.title.size().x + theme::GAP, 0.0)
            };
            badge::paint(painter, place, badge, badge::Variant::Secondary);
        }
        let lift = (theme::SM.line - texts.title.size().y) / 2.0;
        painter.galley(corner + vec2(0.0, lift), texts.title, color::FOREGROUND);
        painter.galley(below_title, texts.description, color::MUTED_FOREGROUND);
        if let Some(note) = texts.note {
            let place = pos2(corner.x, rect.bottom() - PADDING - note.size().y);
            painter.galley(place, note, color::MUTED_FOREGROUND);
        }

        let center = pos2(rect.right() - PADDING - RADIO / 2.0, corner.y + theme::SM.line / 2.0);
        paint_radio(painter, center, self.is_selected);
    }
}

fn paint_radio(painter: &Painter, center: egui::Pos2, is_selected: bool) {
    if is_selected {
        painter.circle_filled(center, RADIO / 2.0, color::PRIMARY);
        painter.circle_filled(center, 4.0, color::PRIMARY_FOREGROUND);
        return;
    }

    let border = Stroke::new(1.0, color::RING);
    painter.circle(center, RADIO / 2.0 - 0.5, color::at(color::INPUT, 30.0), border);
}
