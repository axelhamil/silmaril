//! Asks the compositor again where the window is, when that may have changed.

use std::os::fd::BorrowedFd;
use std::time::{Duration, Instant};

use super::contracts::Compositor;
use crate::domain::view::{Found, View};
use crate::domain::window::title_or_app;

/// Some compositors send no event when a window is moved, resized or raised.
const POLL: Duration = Duration::from_millis(50);

pub struct Tracker {
    compositor: Box<dyn Compositor>,
    target: Found,
    refreshed_at: Instant,
    can_change_silently: bool,
}

impl Tracker {
    pub fn new(compositor: Box<dyn Compositor>, target: Found) -> Self {
        Self { compositor, target, refreshed_at: Instant::now(), can_change_silently: true }
    }

    pub fn events(&self) -> Option<BorrowedFd<'_>> {
        self.compositor.events()
    }

    pub fn title(&self) -> &str {
        title_or_app(&self.target.title, &self.target.app)
    }

    pub fn process(&self) -> Option<u32> {
        self.compositor.process(&self.target)
    }

    pub fn refresh_due(&mut self) -> bool {
        self.compositor.drain() || (self.can_change_silently && self.refreshed_at.elapsed() >= POLL)
    }

    pub fn view(&mut self) -> anyhow::Result<View> {
        self.refreshed_at = Instant::now();
        let view = self.compositor.view(&self.target)?;
        self.can_change_silently = view.can_change_silently;

        Ok(view)
    }
}
