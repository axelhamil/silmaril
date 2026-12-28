//! How the order of the steps is changed: by dragging a handle, with the arrows on it, or with the buttons of a step.

use egui::{Key, Rect, Response, Stroke, Ui, Vec2};
use silmaril_settings::{Block, Order};

use super::{
    kit::{
        button::{Button, Variant},
        icon::Icon,
        step_card::Grip,
        tooltip::{Help, WithTooltip},
    },
    state::PanelState,
    theme::color,
};
use crate::domain::{setting_catalog::SettingKey, step::Step};

/// How close to the edge of the list a dragged step makes it scroll.
const SCROLL_EDGE: f32 = 48.0;

/// A step that can be moved, as it was just drawn.
pub struct Movable {
    pub block: Block,
    pub place: Rect,
    pub grip: Response,
}

pub fn grip(block: Block, order: Order) -> Grip {
    let place = format!("{} of {}", order.position(block) + 1, Block::ALL.len());
    let help = Help {
        title: format!("Move {}", Step::of(block).words().title),
        text:
            "Drag it up or down to change when this step runs. Once it has the focus, the up and down arrows move it \
               too."
                .to_owned(),
        ..Help::default()
    };

    Grip { place, help }
}

/// `movables` in the order of the list.
pub fn follow(ui: &Ui, movables: &[Movable], order: &mut Order) {
    for movable in movables {
        follow_arrows(ui, movable, movables, order);
        follow_pointer(ui, movable, movables, order);
    }
}

fn follow_arrows(ui: &Ui, moved: &Movable, movables: &[Movable], order: &mut Order) {
    if !moved.grip.has_focus() {
        return;
    }

    let position = order.position(moved.block);
    let (up, down) = ui.input(|input| (input.key_pressed(Key::ArrowUp), input.key_pressed(Key::ArrowDown)));
    let target = match (up, down) {
        (true, false) => position.checked_sub(1),
        (false, true) => Some(position + 1),
        _ => None,
    };
    if let Some((target, neighbor)) = target.and_then(|target| Some((target, movables.get(target)?))) {
        order.move_to(moved.block, target);
        ui.scroll_to_rect(neighbor.place, None);
    }
}

/// The step lands where the line shows, once let go. Escape gives up.
fn follow_pointer(ui: &Ui, moved: &Movable, movables: &[Movable], order: &mut Order) {
    let Some(pointer) = moved.grip.interact_pointer_pos().or_else(|| ui.input(|input| input.pointer.latest_pos()))
    else {
        return;
    };
    let others: Vec<Rect> =
        movables.iter().filter(|other| other.block != moved.block).map(|other| other.place).collect();
    let target = others.iter().filter(|place| place.center().y < pointer.y).count();

    if moved.grip.dragged() {
        ui.scroll_to_rect(Rect::from_center_size(pointer, Vec2::splat(2.0 * SCROLL_EDGE)), None);
        if target != order.position(moved.block) {
            landing_line(ui, &others, target);
        }
    }

    let is_dropped = moved.grip.drag_stopped() && ui.input(|input| input.pointer.any_released());
    if is_dropped {
        order.move_to(moved.block, target);
    }
}

fn landing_line(ui: &Ui, others: &[Rect], target: usize) {
    let half_gap = ui.spacing().item_spacing.y / 2.0;
    let above = target.checked_sub(1).and_then(|index| others.get(index)).map(|place| place.bottom() + half_gap);
    let below = others.get(target).map(|place| place.top() - half_gap);

    if let (Some(y), Some(place)) = (above.or(below), others.first()) {
        ui.painter().hline(place.x_range(), y, Stroke::new(2.0, color::PRIMARY));
    }
}

/// For who would rather not drag.
pub fn move_buttons(ui: &mut Ui, block: Block, state: &mut PanelState) {
    let position = state.settings.order.position(block);
    let title = Step::of(block).words().title;
    let moves = [
        (Icon::ArrowDown, "down", "after the next one", (position + 1 < Block::ALL.len()).then_some(position + 1)),
        (Icon::ArrowUp, "up", "before the previous one", position.checked_sub(1)),
    ];

    for (icon, way, place, target) in moves {
        let label = format!("Move {title} {way}");
        let help = Help {
            obstacle: target.is_none().then(|| "It cannot go further.".to_owned()),
            ..Help::from(format!("Runs this step {place}."))
        };
        let button = ui.add_enabled_ui(target.is_some(), |ui| Button::icon(icon, &label).show(ui).tooltip(help));

        if let Some(target) = target.filter(|_| button.inner.clicked()) {
            state.settings.order.move_to(block, target);
        }
    }
}

/// Only there when it would do something.
pub fn reset_button(ui: &mut Ui, state: &mut PanelState) {
    if SettingKey::Order.is_default(&state.settings) {
        return;
    }

    let help = "Puts every step back in its default place. Their settings stay as they are.";
    if Button::new("Reset order", Variant::Ghost).small().show(ui).tooltip(help).clicked() {
        SettingKey::Order.reset(&mut state.settings);
    }
}
