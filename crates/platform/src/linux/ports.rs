//! What the session needs from a desktop, each with one adapter per mechanism.

use std::os::fd::BorrowedFd;
use std::time::Duration;

use serde::Deserialize;
use wgpu::wgt::WgpuHasDisplayHandle;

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

/// Finds the windows, and says where one is and whether something covers it.
pub trait Compositor {
    /// For `doctor`.
    fn name(&self) -> &'static str;

    /// What does not work here, in full sentences.
    fn limit(&self) -> Option<&'static str> {
        None
    }

    fn windows(&self) -> anyhow::Result<Vec<Found>>;

    fn focused(&self) -> anyhow::Result<Option<Found>>;

    /// The first window whose application or title contains `text`, in lower case.
    fn matching(&self, text: &str) -> anyhow::Result<Option<Found>> {
        let matches =
            |window: &Found| window.app.to_lowercase().contains(text) || window.title.to_lowercase().contains(text);
        Ok(self.windows()?.into_iter().find(matches))
    }

    fn process(&self, window: &Found) -> Option<u32>;

    /// What gives the images of `window`.
    fn source(&self, window: &Found) -> anyhow::Result<Box<dyn Source>>;

    /// Becomes readable when something changed, unless that comes through the [`Display`].
    fn events(&self) -> Option<BorrowedFd<'_>>;

    /// Empties the events and tells whether [`Self::view`] may answer something else.
    fn drain(&mut self) -> bool;

    fn view(&self, window: &Found) -> anyhow::Result<View>;
}

/// What can be captured, before the graphics device exists.
pub trait Source {
    fn start(&self, device: &wgpu::Device, queue: &wgpu::Queue) -> anyhow::Result<Box<dyn Capture>>;

    /// The window is gone.
    fn is_closed(&self) -> bool;
}

/// Images of the window. At most one is held: nothing is ever queued.
pub trait Capture {
    /// Becomes readable when an image is there, unless that comes through the [`Display`].
    fn events(&self) -> Option<BorrowedFd<'_>> {
        None
    }

    /// Asks for the next image, unless one is already on its way.
    fn request(&mut self) -> anyhow::Result<()>;

    /// The new image, when there is one and it differs from the previous one.
    fn take(&mut self) -> anyhow::Result<Option<wgpu::Texture>>;

    /// Stops asking for images; the next one is delivered whatever it contains.
    fn pause(&mut self);

    /// Delivers the last image again, without waiting for the window to change.
    fn redeliver(&mut self);
}

/// Where the result is shown.
pub trait Screen {
    /// The session must outlive the surface.
    fn surface(&self, instance: &wgpu::Instance) -> anyhow::Result<wgpu::Surface<'static>>;

    /// In physical pixels.
    fn size(&self) -> (u32, u32);

    /// Follows the window; tells whether the image was lost on the way.
    fn place(&mut self, placement: Option<Placement>) -> anyhow::Result<bool>;

    /// For a screen that cannot be transparent.
    fn show(&mut self, _visible: bool) -> anyhow::Result<()> {
        Ok(())
    }

    /// The size of the images, for a screen that has its own proportions.
    fn fit(&mut self, _content: (u32, u32)) {}

    /// The user closed it.
    fn is_closed(&self) -> bool {
        false
    }

    /// Applies what the desktop asked for; returns the new size in physical pixels when it changed.
    fn update(&mut self) -> Option<(u32, u32)>;
}

/// The connection to the display server.
pub trait Display {
    /// To create the [`wgpu::Instance`] with.
    fn handle(&self) -> Box<dyn WgpuHasDisplayHandle>;

    /// Handles what is pending, or waits for something from the display server or from `others`.
    fn wait(&self, others: &[BorrowedFd<'_>], timeout: Duration) -> anyhow::Result<()>;
}
