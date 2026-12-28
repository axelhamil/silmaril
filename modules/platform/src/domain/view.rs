//! What a desktop says of its windows: which, where, and whether the overlay may show.

use serde::Deserialize;

/// A window the desktop knows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// What the compositor and the capture both call it.
    pub id: String,
    pub app: String,
    pub title: String,
}

/// Logical pixels.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    /// Two rectangles that only touch do not overlap.
    pub fn overlaps(&self, other: &Self) -> bool {
        let shares = |start: i32, length: u32, other_start: i32, other_length: u32| {
            start < other_start.saturating_add_unsigned(other_length)
                && other_start < start.saturating_add_unsigned(length)
        };

        shares(self.x, self.width, other.x, other.width) && shares(self.y, self.height, other.y, other.height)
    }

    pub fn contains(&self, other: &Self) -> bool {
        let holds = |start: i32, length: u32, other_start: i32, other_length: u32| {
            start <= other_start
                && other_start.saturating_add_unsigned(other_length) <= start.saturating_add_unsigned(length)
        };

        holds(self.x, self.width, other.x, other.width) && holds(self.y, self.height, other.y, other.height)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placement {
    pub output: String,
    /// From the top left corner of the screen; `None` covers all of it.
    pub window: Option<Rect>,
}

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
