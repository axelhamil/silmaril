//! For a desktop that tells nothing about its windows: it asks the user which one, and the result shows elsewhere.

use std::os::fd::BorrowedFd;

use crate::domain::view::{Found, View};
use crate::infrastructure::linux::contracts::{Compositor, Source};
use crate::infrastructure::linux::portal;

pub struct ChosenByUser;

impl ChosenByUser {
    fn window() -> Found {
        Found { id: String::new(), app: "Your choice".to_owned(), title: "A window picked at the start".to_owned() }
    }
}

impl Compositor for ChosenByUser {
    fn name(&self) -> &'static str {
        "desktop portal"
    }

    fn limit(&self) -> Option<&'static str> {
        Some(
            "The desktop asks which window to enhance, and the result shows in a window of its own: press F there for \
             fullscreen, and use the original window to pause or seek.",
        )
    }

    fn windows(&self) -> anyhow::Result<Vec<Found>> {
        portal::check()?;
        Ok(vec![Self::window()])
    }

    fn focused(&self) -> anyhow::Result<Option<Found>> {
        Ok(Some(Self::window()))
    }

    /// Whatever name was asked for: only the user can tell which window it is.
    fn matching(&self, _text: &str) -> anyhow::Result<Option<Found>> {
        self.focused()
    }

    fn process(&self, _window: &Found) -> Option<u32> {
        None
    }

    fn source(&self, _window: &Found) -> anyhow::Result<Box<dyn Source>> {
        Ok(Box::new(portal::ask()?))
    }

    fn events(&self) -> Option<BorrowedFd<'_>> {
        None
    }

    fn drain(&mut self) -> bool {
        false
    }

    fn view(&self, _window: &Found) -> anyhow::Result<View> {
        Ok(View { visible: true, placement: None, can_change_silently: false })
    }
}
