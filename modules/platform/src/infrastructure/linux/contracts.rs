//! What the session needs from a desktop, each with one adapter per mechanism.

use std::os::fd::BorrowedFd;
use std::time::Duration;

use wgpu::wgt::WgpuHasDisplayHandle;

use crate::domain::view::{Found, Placement, View};
use crate::domain::window::matches;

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

    /// The first window whose application or title contains `text`, case ignored.
    fn matching(&self, text: &str) -> anyhow::Result<Option<Found>> {
        let mut windows = self.windows()?.into_iter();
        Ok(windows.find(|window| matches(&window.app, &window.title, text)))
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
    /// Keeps what it draws on alive.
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
