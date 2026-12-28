use egui::{
    Context, CornerRadius, CursorIcon, Event, Frame, Id, Label, Margin, Popup, Rect, Response, Sense, Stroke, Tooltip,
    Ui, Vec2, vec2,
};

use super::icon::Icon;
use crate::presentation::panel::theme::{self, Weight, color, radius};

const FACT_NAME_WIDTH: f32 = 92.0;
/// Between a control and its tooltip, clear of the focus ring.
const DISTANCE: f32 = 8.0;

/// What a tooltip says. A plain text is enough for a simple button.
#[derive(Debug, Clone, Default)]
pub struct Help {
    pub title: String,
    /// Why the control does nothing now.
    pub obstacle: Option<String>,
    pub text: String,
    pub facts: Vec<(&'static str, String)>,
}

impl From<&str> for Help {
    fn from(text: &str) -> Self {
        Self { text: text.to_owned(), ..Self::default() }
    }
}

impl From<String> for Help {
    fn from(text: String) -> Self {
        Self { text, ..Self::default() }
    }
}

pub trait WithTooltip: Sized {
    /// Shown under the pointer or once the keyboard gets there, also when the control is disabled.
    fn tooltip(self, help: impl Into<Help>) -> Self;
    /// Same, kept clear of the whole `place` the control belongs to.
    fn tooltip_clear_of(self, place: Rect, help: impl Into<Help>) -> Self;
}

impl WithTooltip for Response {
    fn tooltip(self, help: impl Into<Help>) -> Self {
        let place = self.rect;
        self.tooltip_clear_of(place, help)
    }

    fn tooltip_clear_of(self, place: Rect, help: impl Into<Help>) -> Self {
        let help = help.into();
        self.ctx.accesskit_node_builder(self.id, |node| node.set_description(help.spoken()));

        let is_reached = self.has_focus() && is_keyboard_in_use(&self.ctx);
        if is_reached && self.gained_focus() {
            self.scroll_to_me(None);
        }

        let is_wanted = is_reached && !Popup::is_any_open(&self.ctx);
        let mut tooltip = Tooltip::for_widget(&self);
        let is_open = is_wanted || (!is_keyboard_in_use(&self.ctx) && Tooltip::should_show_tooltip(&self, true));
        tooltip.popup = tooltip.popup.anchor(place).open(is_open).frame(frame()).gap(DISTANCE);
        tooltip.show(|ui| help.show(ui));

        self
    }
}

impl Help {
    fn spoken(&self) -> String {
        let facts = self.facts.iter().map(|(name, value)| format!("{name}: {value}"));
        let texts = self.obstacle.iter().cloned().chain([self.text.clone()]).chain(facts);

        texts.filter(|text| !text.is_empty()).collect::<Vec<_>>().join(" ")
    }

    fn show(&self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing = vec2(theme::GAP, 6.0);

        if !self.title.is_empty() {
            ui.label(theme::text(&self.title, theme::SM, Weight::Semibold));
        }
        if let Some(obstacle) = &self.obstacle {
            ui.horizontal_top(|ui| {
                let (place, _) = ui.allocate_exact_size(Vec2::splat(theme::XS.line), Sense::hover());
                Icon::CircleAlert.paint(ui.painter(), place.center(), 14.0, color::FOREGROUND);
                ui.add(Label::new(theme::text(obstacle, theme::XS, Weight::Medium)).wrap());
            });
        }
        if !self.text.is_empty() {
            ui.label(theme::text(&self.text, theme::XS, Weight::Regular));
        }
        if !self.facts.is_empty() {
            ui.add_space(2.0);
        }
        for (name, value) in &self.facts {
            fact(ui, name, value);
        }
    }
}

fn fact(ui: &mut Ui, name: &str, value: &str) {
    ui.horizontal_top(|ui| {
        ui.scope(|ui| {
            ui.set_width(FACT_NAME_WIDTH);
            ui.label(theme::muted(name));
        });
        ui.add(Label::new(theme::text(value, theme::XS, Weight::Regular)).wrap());
    });
}

/// Tells the keyboard from the pointer, whichever was used last. To call once per frame, before the controls: a click
/// also gives the focus, and must not leave a tooltip open.
pub fn follow_keyboard(context: &Context) {
    let last = context.input(|input| {
        input.events.iter().rev().find_map(|event| match event {
            Event::Key { pressed: true, .. } => Some(true),
            Event::PointerMoved(_) | Event::PointerButton { .. } | Event::MouseWheel { .. } => Some(false),
            _ => None,
        })
    });

    if let Some(is_keyboard) = last {
        context.data_mut(|data| data.insert_temp(keyboard_id(), is_keyboard));
    }
}

fn is_keyboard_in_use(context: &Context) -> bool {
    context.data(|data| data.get_temp(keyboard_id())).unwrap_or_default()
}

fn keyboard_id() -> Id {
    Id::unique("keyboard in use")
}

/// A text with a tooltip, for a figure or a name.
pub fn explained(ui: &mut Ui, text: egui::RichText, help: impl Into<Help>) -> Response {
    ui.add(Label::new(text).sense(Sense::hover())).on_hover_cursor(CursorIcon::Help).tooltip(help)
}

fn frame() -> Frame {
    Frame::new()
        .fill(color::POPOVER)
        .stroke(Stroke::new(1.0, color::RING))
        .corner_radius(CornerRadius::same(radius::LG))
        .inner_margin(Margin::symmetric(12, 10))
}
