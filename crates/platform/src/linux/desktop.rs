//! Puts together what this desktop offers.

use std::cell::RefCell;
use std::rc::Rc;

use anyhow::Context;

use super::compositors::{self, ChosenByUser};
use super::ports::{Compositor, Display, Found, Placement, Screen};
use super::wayland::{LayerOverlay, Link, PictureWindow, Wayland};
use crate::{Mechanism, Target};

pub struct Desktop {
    pub compositor: Box<dyn Compositor>,
    pub display: Box<dyn Display>,
    show: Show,
    /// Why there is no overlay.
    problem: Option<&'static str>,
}

enum Show {
    Overlay(Link),
    OwnWindow(Link),
}

impl Desktop {
    pub fn reach() -> anyhow::Result<Self> {
        let wayland = Rc::new(RefCell::new(Wayland::connect()?));
        let display = Box::new(wayland.clone());

        let problem = if std::env::var_os("SILMARIL_FORCE_PORTAL").is_some() {
            "SILMARIL_FORCE_PORTAL asks for a separate window."
        } else if !LayerOverlay::is_offered(&wayland) {
            "This desktop lets no application draw over the window of another one."
        } else if let Some(compositor) = compositors::connect(&wayland) {
            return Ok(Self { compositor, display, show: Show::Overlay(wayland), problem: None });
        } else {
            "This desktop does not tell where its windows are."
        };

        Ok(Self { compositor: Box::new(ChosenByUser), display, show: Show::OwnWindow(wayland), problem: Some(problem) })
    }

    pub fn find(&self, target: &Target) -> anyhow::Result<Found> {
        match target {
            Target::Focused => self.compositor.focused()?.context("no window that can be captured has the focus"),
            Target::Matching(text) => self
                .compositor
                .matching(&text.to_lowercase())?
                .with_context(|| format!("no window has an application or a title that contains \"{text}\"")),
        }
    }

    pub fn screen(&self, placement: Option<Placement>) -> anyhow::Result<Box<dyn Screen>> {
        Ok(match &self.show {
            Show::Overlay(wayland) => Box::new(LayerOverlay::new(wayland, placement)?),
            Show::OwnWindow(wayland) => Box::new(PictureWindow::new(wayland)?),
        })
    }

    pub fn mechanism(&self) -> Mechanism {
        let sentences: Vec<_> = self.problem.into_iter().chain(self.compositor.limit()).collect();
        Mechanism { name: self.compositor.name(), limit: (!sentences.is_empty()).then(|| sentences.join(" ")) }
    }
}
