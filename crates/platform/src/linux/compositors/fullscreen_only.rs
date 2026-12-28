//! wlr-foreign-toplevel-management tells the state of the windows, not their place: enough for a fullscreen one.

use std::os::fd::BorrowedFd;

use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_manager_v1::ZwlrForeignToplevelManagerV1;

use crate::linux::ports::{Compositor, Found, Placement, Source, View};
use crate::linux::wayland::{Link, ManagedToplevel, ToplevelSource};

pub struct FullscreenOnly {
    wayland: Link,
}

impl FullscreenOnly {
    /// `None` when the compositor does not have the protocol.
    pub fn connect(wayland: &Link) -> anyhow::Result<Option<Self>> {
        let mut connection = wayland.borrow_mut();
        let manager: Result<ZwlrForeignToplevelManagerV1, _> = connection.bind(3);
        if manager.is_err() {
            return Ok(None);
        }
        connection.roundtrip()?;
        connection.roundtrip()?;
        log::warn!("this desktop does not tell where its windows are: the overlay only shows over a fullscreen window");

        Ok(Some(Self { wayland: wayland.clone() }))
    }
}

impl Compositor for FullscreenOnly {
    fn name(&self) -> &'static str {
        "Wayland overlay"
    }

    fn limit(&self) -> Option<&'static str> {
        Some("This desktop does not tell where its windows are: the effect only shows over a fullscreen window.")
    }

    fn windows(&self) -> anyhow::Result<Vec<Found>> {
        Ok(self.wayland.borrow().state.windows())
    }

    fn focused(&self) -> anyhow::Result<Option<Found>> {
        let state = &self.wayland.borrow().state;
        let Some(focused) = state.managed.iter().find(|managed| managed.activated) else { return Ok(None) };

        Ok(state.windows().into_iter().find(|window| focused.is(window)))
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
        let state = &self.wayland.borrow().state;
        let Some(current) = state.windows().into_iter().find(|current| current.id == window.id) else {
            return Ok(View::HIDDEN);
        };
        let Some(managed) = state.managed.iter().find(|managed| managed.is(&current)) else {
            return Ok(View::HIDDEN);
        };

        let focus_is_elsewhere = state.managed.iter().any(|other| other.activated && other.output != managed.output);
        let on_show = managed.activated || focus_is_elsewhere;
        let output = state.outputs.iter().find(|output| managed.output.as_ref() == Some(&output.proxy));

        Ok(View {
            visible: managed.fullscreen && !managed.minimized && on_show,
            placement: output.map(|output| Placement { output: output.name.clone(), window: None }),
            can_change_silently: false,
        })
    }
}

impl ManagedToplevel {
    /// The two window lists share no identifier.
    fn is(&self, window: &Found) -> bool {
        self.app == window.app && self.title == window.title
    }
}
