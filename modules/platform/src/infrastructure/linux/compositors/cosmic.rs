//! COSMIC tells the place of every window, not which one is in front.

use std::os::fd::BorrowedFd;

use wayland_client::protocol::wl_output::WlOutput;

use crate::domain::view::{Found, Placement, Rect, View};
use crate::infrastructure::linux::contracts::{Compositor, Source};
use crate::infrastructure::linux::wayland::{CosmicWindow, Link, State, ToplevelSource};

pub struct Cosmic {
    wayland: Link,
}

impl Cosmic {
    /// `None` when the compositor does not have the extension.
    pub fn connect(wayland: &Link) -> anyhow::Result<Option<Self>> {
        let is_followed = wayland.borrow_mut().follow_with_cosmic()?;
        Ok(is_followed.then(|| Self { wayland: wayland.clone() }))
    }
}

impl Compositor for Cosmic {
    fn name(&self) -> &'static str {
        "COSMIC"
    }

    fn windows(&self) -> anyhow::Result<Vec<Found>> {
        Ok(self.wayland.borrow().state.windows())
    }

    fn focused(&self) -> anyhow::Result<Option<Found>> {
        let state = &self.wayland.borrow().state;
        let last = state
            .toplevels
            .iter()
            .max_by_key(|toplevel| state.cosmic.window(&toplevel.handle).map_or(0, |window| window.activated_at));

        Ok(last.and_then(|last| state.windows().into_iter().find(|window| window.id == last.identifier)))
    }

    fn process(&self, _window: &Found) -> Option<u32> {
        None
    }

    fn source(&self, window: &Found) -> anyhow::Result<Box<dyn Source>> {
        Ok(Box::new(ToplevelSource::new(&self.wayland, window)?))
    }

    fn events(&self) -> Option<BorrowedFd<'_>> {
        None
    }

    fn drain(&mut self) -> bool {
        true
    }

    fn view(&self, window: &Found) -> anyhow::Result<View> {
        Ok(view(&self.wayland.borrow().state, window).unwrap_or(View::HIDDEN))
    }
}

fn view(state: &State, window: &Found) -> Option<View> {
    let toplevel = state.toplevels.iter().find(|toplevel| toplevel.identifier == window.id)?;
    let target = state.cosmic.window(&toplevel.handle)?;
    let (screen, frame) = target.main_place()?;
    let area = without_title(frame, state.session.size);
    let output = state.outputs.iter().find(|output| output.proxy == *screen)?;

    // Taking the focus brings a window to the front, or its tab.
    let mut in_front = state
        .cosmic
        .windows
        .iter()
        .filter(|other| other.activated_at > target.activated_at && state.cosmic.is_on_show(other));
    let is_covered = in_front.any(|other| other.place_on(screen).is_some_and(|place| place.overlaps(&area)));

    Some(View {
        visible: state.cosmic.is_on_show(target) && !is_covered,
        placement: Some(Placement { output: output.name.clone(), window: Some(area) }),
        can_change_silently: false,
    })
}

/// The place holds the title that COSMIC draws, the images do not. Both are in logical pixels.
fn without_title(frame: Rect, (width, height): (u32, u32)) -> Rect {
    if width != frame.width || height == 0 {
        return frame;
    }

    let title = frame.height.saturating_sub(height);
    Rect { y: frame.y.saturating_add_unsigned(title), height: frame.height - title, ..frame }
}

impl CosmicWindow {
    /// On the screen that holds its left edge, or the one it sticks out of the least on that side.
    fn main_place(&self) -> Option<(&WlOutput, Rect)> {
        let (screen, area) = self.places.iter().max_by_key(|(_, area)| area.x.min(0))?;
        Some((screen, *area))
    }

    fn place_on(&self, screen: &WlOutput) -> Option<Rect> {
        self.places.iter().find(|(place, _)| place == screen).map(|(_, area)| *area)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Rect = Rect { x: 485, y: 135, width: 945, height: 720 };

    #[test]
    fn the_title_is_what_the_frame_has_above_the_images() {
        assert_eq!(without_title(FRAME, (945, 684)), Rect { y: 171, height: 684, ..FRAME });
        assert_eq!(without_title(FRAME, (945, 720)), FRAME, "no title");
    }

    #[test]
    fn images_of_another_size_or_none_yet_tell_nothing_about_the_title() {
        assert_eq!(without_title(FRAME, (900, 684)), FRAME);
        assert_eq!(without_title(FRAME, (0, 0)), FRAME);
    }
}
