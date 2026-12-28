use egui::{
    Align2, CursorIcon, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, WidgetInfo, accesskit::Role, pos2, vec2,
};

use crate::presentation::panel::theme::{self, Weight, color, radius};

const HEIGHT: f32 = 180.0;
const POINT: f32 = 5.0;
/// How close to a point the pointer takes it.
const REACH: f32 = 14.0;

/// A graph whose points are dragged. A click on an empty place adds one, a double click takes one away.
pub struct CurveEditor<'a, D: Fn(f32) -> f32> {
    /// From left to right, both ends included, from 0 to 1.
    pub points: &'a mut Vec<[f32; 2]>,
    /// What goes out for what comes in, to draw the line.
    pub drawn: D,
    pub most_points: usize,
    /// Between two points, side by side.
    pub gap: f32,
    pub label: &'a str,
}

impl<D: Fn(f32) -> f32> CurveEditor<'_, D> {
    pub fn show(mut self, ui: &mut Ui) -> Response {
        let size = vec2(ui.available_width().min(HEIGHT * 1.6), HEIGHT);
        let (rect, mut response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let graph = rect.shrink(POINT + 2.0);
        let held = ui.scope_id().with(self.label);

        if self.edit(ui, &response, graph, held) {
            response.mark_changed();
        }
        let is_enabled = ui.is_enabled();
        response.widget_info(|| WidgetInfo::labeled(Role::Canvas, is_enabled, self.label));
        self.paint(ui, rect, graph);

        if is_enabled { response.on_hover_cursor(CursorIcon::Crosshair) } else { response }
    }

    fn edit(&mut self, ui: &Ui, response: &Response, graph: Rect, held: egui::Id) -> bool {
        let Some(pointer) = response.interact_pointer_pos() else { return false };
        if response.double_clicked() {
            return self.nearest(graph, pointer).is_some_and(|index| self.remove(index));
        }
        if response.clicked() || response.drag_started() {
            // A drag starts a few pixels after the press.
            let pressed = ui.input(|input| input.pointer.press_origin()).unwrap_or(pointer);
            let taken = self.nearest(graph, pressed);
            let index = taken.or_else(|| self.add(value_at(graph, pressed)));
            ui.data_mut(|data| data.insert_temp(held, index));
            if response.clicked() {
                return taken.is_none() && index.is_some();
            }
        }
        if !response.dragged() {
            return false;
        }

        let index = ui.data(|data| data.get_temp::<Option<usize>>(held)).flatten();
        index.is_some_and(|index| self.drag(index, value_at(graph, pointer)))
    }

    fn nearest(&self, graph: Rect, pointer: Pos2) -> Option<usize> {
        let distance = |index: &usize| place_of(graph, self.points[*index]).distance(pointer);
        let nearest = (0..self.points.len()).min_by(|one, other| distance(one).total_cmp(&distance(other)));
        nearest.filter(|index| distance(index) < REACH)
    }

    /// The ends stay: without them, the darkest and the lightest areas would have no value.
    fn remove(&mut self, index: usize) -> bool {
        let is_inside = index > 0 && index + 1 < self.points.len();
        if is_inside {
            self.points.remove(index);
        }
        is_inside
    }

    fn add(&mut self, value: [f32; 2]) -> Option<usize> {
        let index = self.points.partition_point(|point| point[0] < value[0]);
        let is_free = self.points.iter().all(|point| (point[0] - value[0]).abs() >= self.gap);
        if !is_free || index == 0 || index == self.points.len() || self.points.len() >= self.most_points {
            return None;
        }

        self.points.insert(index, value);
        Some(index)
    }

    /// A point never passes its neighbours.
    fn drag(&mut self, index: usize, [from, to]: [f32; 2]) -> bool {
        let Some(&before) = self.points.get(index) else { return false };
        let low = index.checked_sub(1).map_or(0.0, |left| self.points[left][0] + self.gap);
        let high = self.points.get(index + 1).map_or(1.0, |right| right[0] - self.gap);

        self.points[index] = [if low <= high { from.clamp(low, high) } else { before[0] }, to];
        self.points[index] != before
    }

    fn paint(&self, ui: &Ui, rect: Rect, graph: Rect) {
        let painter = ui.painter().with_clip_rect(rect);
        let faint = Stroke::new(1.0, color::BORDER);
        painter.rect(rect, radius::LG, color::at(color::INPUT, 30.0), faint, StrokeKind::Inside);
        for quarter in 1..4 {
            let part = quarter as f32 / 4.0;
            painter.vline(egui::lerp(graph.x_range(), part), graph.y_range(), faint);
            painter.hline(graph.x_range(), egui::lerp(graph.y_range(), part), faint);
        }
        painter.line_segment([graph.left_bottom(), graph.right_top()], faint);

        let steps = graph.width() as usize;
        let line = (0..=steps).map(|step| {
            let from = step as f32 / steps as f32;
            place_of(graph, [from, (self.drawn)(from).clamp(0.0, 1.0)])
        });
        painter.line(line.collect(), Stroke::new(2.0, color::PRIMARY));
        for point in self.points.iter() {
            painter.circle(place_of(graph, *point), POINT, color::SLIDER_THUMB, Stroke::new(1.0, color::RING));
        }

        let font = theme::font(theme::XS, Weight::Regular);
        let words =
            [(graph.left_bottom(), Align2::LEFT_BOTTOM, "Dark"), (graph.right_bottom(), Align2::RIGHT_BOTTOM, "Light")];
        for (corner, align, word) in words {
            painter.text(
                corner + vec2(align.x().to_sign() * -24.0, -2.0),
                align,
                word,
                font.clone(),
                color::MUTED_FOREGROUND,
            );
        }
    }
}

fn place_of(graph: Rect, [from, to]: [f32; 2]) -> Pos2 {
    pos2(egui::lerp(graph.x_range(), from), egui::lerp(graph.bottom()..=graph.top(), to))
}

/// In hundredths, as every other value of the panel.
fn value_at(graph: Rect, place: Pos2) -> [f32; 2] {
    let part = |value: f32| (value.clamp(0.0, 1.0) * 100.0).round() / 100.0;
    [part((place.x - graph.left()) / graph.width()), part((graph.bottom() - place.y) / graph.height())]
}
