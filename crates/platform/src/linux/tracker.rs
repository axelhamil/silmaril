//! Follows the target: is it on show, on which screen, and where.

use std::os::fd::{AsFd, BorrowedFd};
use std::time::{Duration, Instant};

use wayland_protocols_wlr::foreign_toplevel::v1::client::zwlr_foreign_toplevel_manager_v1::ZwlrForeignToplevelManagerV1;

use super::hyprland::Hyprland;
use super::overlay::Placement;
use super::wayland::{ManagedToplevel, Toplevel, Wayland};

/// Hyprland sends no event when a window is moved, resized or raised.
const POLL: Duration = Duration::from_millis(50);

pub struct View {
    pub visible: bool,
    /// `None` leaves the overlay where it is.
    pub placement: Option<Placement>,
    /// Whether a window moved without an event could change this answer.
    pub can_change_silently: bool,
}

impl View {
    pub const HIDDEN: Self = Self { visible: false, placement: None, can_change_silently: false };
}

pub struct Tracker {
    source: Source,
    refreshed_at: Instant,
    can_change_silently: bool,
}

enum Source {
    Hyprland(Hyprland),
    Generic,
}

impl Source {
    fn generic(wayland: &mut Wayland, reason: &str) -> anyhow::Result<Self> {
        let _: ZwlrForeignToplevelManagerV1 = wayland.require(3)?;
        wayland.roundtrip()?;
        wayland.roundtrip()?;
        log::warn!("window positions are unknown, the overlay only shows over a fullscreen window: {reason}");

        Ok(Self::Generic)
    }
}

impl Tracker {
    pub fn new(wayland: &mut Wayland) -> anyhow::Result<Self> {
        let source = match Hyprland::connect() {
            Ok(Some(hyprland)) => Source::Hyprland(hyprland),
            Ok(None) => Source::generic(wayland, "this compositor does not tell them")?,
            Err(error) => Source::generic(wayland, &format!("{error:#}"))?,
        };

        Ok(Self { source, refreshed_at: Instant::now(), can_change_silently: false })
    }

    pub fn events(&self) -> Option<BorrowedFd<'_>> {
        match &self.source {
            Source::Hyprland(hyprland) => Some(hyprland.events.as_fd()),
            Source::Generic => None,
        }
    }

    /// Identifier of the window that has the focus.
    pub fn focused(&self, wayland: &Wayland) -> anyhow::Result<Option<String>> {
        if let Source::Hyprland(hyprland) = &self.source {
            return hyprland.focused();
        }

        let state = &wayland.state;
        let focused = state.managed.iter().find(|managed| managed.activated);
        let toplevel = focused.and_then(|managed| state.toplevels.iter().find(|toplevel| managed.is(toplevel)));
        Ok(toplevel.map(|toplevel| toplevel.identifier.clone()))
    }

    pub fn process(&self, target: &Toplevel) -> Option<u32> {
        match &self.source {
            Source::Hyprland(hyprland) => hyprland.process(target).ok().flatten(),
            Source::Generic => None,
        }
    }

    pub fn refresh_due(&mut self) -> bool {
        match &mut self.source {
            Source::Hyprland(hyprland) => {
                hyprland.drain() || (self.can_change_silently && self.refreshed_at.elapsed() >= POLL)
            }
            Source::Generic => true,
        }
    }

    pub fn view(&mut self, wayland: &Wayland, target: &Toplevel) -> anyhow::Result<View> {
        self.refreshed_at = Instant::now();
        let view = match &self.source {
            Source::Hyprland(hyprland) => hyprland.view(target)?,
            Source::Generic => generic_view(wayland, target),
        };
        self.can_change_silently = view.can_change_silently;

        Ok(view)
    }
}

fn generic_view(wayland: &Wayland, target: &Toplevel) -> View {
    let state = &wayland.state;
    let Some(current) = state.toplevels.iter().find(|toplevel| toplevel.handle == target.handle) else {
        return View::HIDDEN;
    };
    let Some(managed) = state.managed.iter().find(|managed| managed.is(current)) else { return View::HIDDEN };

    let focus_is_elsewhere = state.managed.iter().any(|other| other.activated && other.output != managed.output);
    let on_show = managed.activated || focus_is_elsewhere;
    let output = state.outputs.iter().find(|output| managed.output.as_ref() == Some(&output.proxy));

    View {
        visible: managed.fullscreen && !managed.minimized && on_show,
        placement: output.map(|output| Placement { output: output.name.clone(), window: None }),
        can_change_silently: false,
    }
}

impl ManagedToplevel {
    /// The two window lists share no identifier.
    fn is(&self, toplevel: &Toplevel) -> bool {
        self.app == toplevel.app && self.title == toplevel.title
    }
}
