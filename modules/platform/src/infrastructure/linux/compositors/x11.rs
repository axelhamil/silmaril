//! An X server tells everything about its windows, whatever the window manager.

use std::os::fd::BorrowedFd;

use anyhow::Context;
use x11rb::protocol::xproto::{
    ConnectionExt as _, GetGeometryReply, GetWindowAttributesReply, MapState, Window, WindowClass,
};

use crate::domain::view::{Found, Placement, Rect, View};
use crate::infrastructure::linux::contracts::{Compositor, Source};
use crate::infrastructure::linux::x11::{Link, WindowSource};

pub struct Desk {
    x11: Link,
}

impl Desk {
    pub fn new(x11: &Link) -> Self {
        Self { x11: x11.clone() }
    }

    /// From back to front, when the window manager says so.
    fn clients(&self) -> anyhow::Result<Vec<Window>> {
        let atoms = &self.x11.atoms;
        let stacked = self.x11.numbers(self.x11.root, atoms._NET_CLIENT_LIST_STACKING)?;
        if !stacked.is_empty() {
            return Ok(stacked);
        }
        self.x11.numbers(self.x11.root, atoms._NET_CLIENT_LIST)
    }

    fn describe(&self, window: Window) -> anyhow::Result<Found> {
        let atoms = &self.x11.atoms;
        let title = self.text(window, atoms._NET_WM_NAME)?;
        let title =
            if title.is_empty() { self.text(window, x11rb::protocol::xproto::AtomEnum::WM_NAME)? } else { title };
        let class = self.text(window, x11rb::protocol::xproto::AtomEnum::WM_CLASS)?;

        // The instance, then the class.
        let app = class.split('\0').rfind(|part| !part.is_empty()).unwrap_or_default().to_owned();
        Ok(Found { id: window.to_string(), app, title })
    }

    fn text(&self, window: Window, property: impl Into<u32>) -> anyhow::Result<String> {
        let any = x11rb::NONE;
        let reply = self.x11.connection.get_property(false, window, property.into(), any, 0, 1024)?.reply();
        Ok(reply.map(|reply| String::from_utf8_lossy(&reply.value).into_owned()).unwrap_or_default())
    }

    /// The child of the root that holds `window`: its frame, or itself.
    fn frame(&self, window: Window) -> anyhow::Result<Window> {
        let mut frame = window;
        loop {
            let parent = self.x11.connection.query_tree(frame)?.reply()?.parent;
            if parent == self.x11.root || parent == x11rb::NONE {
                return Ok(frame);
            }
            frame = parent;
        }
    }

    fn area(&self, window: Window) -> anyhow::Result<Rect> {
        let size = self.x11.connection.get_geometry(window)?;
        let corner = self.x11.connection.translate_coordinates(window, self.x11.root, 0, 0)?.reply()?;
        let size = size.reply()?;

        Ok(Rect {
            x: corner.dst_x.into(),
            y: corner.dst_y.into(),
            width: size.width.into(),
            height: size.height.into(),
        })
    }

    fn hides(&self, window: Window, area: &Rect) -> anyhow::Result<bool> {
        let (attributes, geometry) =
            (self.x11.connection.get_window_attributes(window)?, self.x11.connection.get_geometry(window)?);
        // It may be gone since the list was made.
        let (Ok(attributes), Ok(geometry)) = (attributes.reply(), geometry.reply()) else { return Ok(false) };

        Ok(hides(&attributes, &geometry, area))
    }

    fn look(&self, window: Window) -> anyhow::Result<View> {
        let connection = &self.x11.connection;
        let is_shown = connection.get_window_attributes(window)?.reply()?.map_state == MapState::VIEWABLE;
        let (area, frame) = (self.area(window)?, self.frame(window)?);
        let stack = connection.query_tree(self.x11.root)?.reply()?.children;
        let overlay = self.x11.stack().overlay;

        let is_right_above = overlay.is_some_and(|overlay| stack.windows(2).any(|pair| pair == [frame, overlay]));
        self.x11.must_go_above((!is_right_above).then_some(frame));

        let mut is_hidden = false;
        for other in above(&stack, frame, overlay) {
            is_hidden |= self.hides(other, &area)?;
        }
        let placement = Placement { output: String::new(), window: Some(area) };
        Ok(View { visible: is_shown && !is_hidden, placement: Some(placement), can_change_silently: false })
    }
}

impl Compositor for Desk {
    fn name(&self) -> &'static str {
        "X11"
    }

    fn windows(&self) -> anyhow::Result<Vec<Found>> {
        self.clients()?.into_iter().rev().map(|window| self.describe(window)).collect()
    }

    fn focused(&self) -> anyhow::Result<Option<Found>> {
        let active = self.x11.numbers(self.x11.root, self.x11.atoms._NET_ACTIVE_WINDOW)?;
        let active = active.first().copied().filter(|window| *window != x11rb::NONE);
        active.map(|window| self.describe(window)).transpose()
    }

    fn process(&self, window: &Found) -> Option<u32> {
        self.x11.numbers(id(window).ok()?, self.x11.atoms._NET_WM_PID).ok()?.first().copied()
    }

    fn source(&self, window: &Found) -> anyhow::Result<Box<dyn Source>> {
        Ok(Box::new(WindowSource::new(&self.x11, id(window)?)?))
    }

    fn events(&self) -> Option<BorrowedFd<'_>> {
        None
    }

    fn drain(&mut self) -> bool {
        self.x11.take_desk_changed()
    }

    /// The window may be gone, which its source tells.
    fn view(&self, window: &Found) -> anyhow::Result<View> {
        Ok(self.look(id(window)?).unwrap_or_else(|error| {
            log::debug!("the window cannot be found any more: {error:#}");
            View::HIDDEN
        }))
    }
}

/// What is drawn over `frame`, from back to front, but our overlay.
fn above(stack: &[Window], frame: Window, overlay: Option<Window>) -> impl Iterator<Item = Window> {
    let above = stack.iter().copied().skip_while(move |window| *window != frame).skip(1);
    above.filter(move |window| Some(*window) != overlay)
}

/// Whether a single opaque window hides `area`: working for it would be a waste.
fn hides(attributes: &GetWindowAttributesReply, geometry: &GetGeometryReply, area: &Rect) -> bool {
    let is_opaque = geometry.depth != 32 && attributes.class == WindowClass::INPUT_OUTPUT;
    let place = Rect {
        x: geometry.x.into(),
        y: geometry.y.into(),
        width: geometry.width.into(),
        height: geometry.height.into(),
    };

    attributes.map_state == MapState::VIEWABLE && is_opaque && place.contains(area)
}

fn id(window: &Found) -> anyhow::Result<Window> {
    window.id.parse().context("not a window of the X server")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_only_under_an_opaque_window_that_covers_all_of_it() {
        const BELOW: Window = 1;
        const FRAME: Window = 2;
        const OVERLAY: Window = 3;
        const OTHER: Window = 4;
        let over: Vec<_> = above(&[BELOW, FRAME, OVERLAY, OTHER], FRAME, Some(OVERLAY)).collect();
        assert_eq!(over, [OTHER]);

        let area = Rect { x: 100, y: 50, width: 800, height: 600 };
        let shown = GetWindowAttributesReply {
            class: WindowClass::INPUT_OUTPUT,
            map_state: MapState::VIEWABLE,
            ..Default::default()
        };
        let unmapped = GetWindowAttributesReply { map_state: MapState::UNMAPPED, ..shown };
        let without_picture = GetWindowAttributesReply { class: WindowClass::INPUT_ONLY, ..shown };
        let whole = GetGeometryReply { depth: 24, x: 100, y: 50, width: 800, height: 600, ..Default::default() };

        assert!(hides(&shown, &whole, &area));
        assert!(!hides(&shown, &GetGeometryReply { width: 799, ..whole }, &area), "a part still shows");
        assert!(!hides(&shown, &GetGeometryReply { depth: 32, ..whole }, &area), "transparent");
        assert!(!hides(&unmapped, &whole, &area));
        assert!(!hides(&without_picture, &whole, &area));
    }
}
