//! What depends on the operating system: finding a window, capturing it, and showing an overlay that lets input through.

use std::ops::ControlFlow;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "linux", test))]
mod video_buffer;

#[cfg(target_os = "linux")]
use linux as imp;
#[cfg(target_os = "macos")]
use macos as imp;

pub use imp::{Browser, Session};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowInfo {
    /// Stays the same when the title changes.
    pub id: String,
    pub app: String,
    pub title: String,
    pub focused: bool,
}

/// The window to enhance.
#[derive(Clone, Debug, Default)]
pub enum Target {
    #[default]
    Focused,
    /// First window whose application or title contains the text, case ignored.
    Matching(String),
}

pub enum Event<'a> {
    /// A new frame. The texture is only valid during the call and is never sRGB-typed.
    Frame(&'a wgpu::Texture),
    /// The overlay changed size, in physical pixels.
    Resized { width: u32, height: u32 },
    /// The target got covered or left the screen, or came back. While hidden the overlay must be transparent.
    Visible(bool),
    /// Nothing happened for a while (at most 50 ms): time to look at commands.
    Idle,
}

/// How this desktop lets a window be captured and the result shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mechanism {
    pub name: &'static str,
    /// What the user must know because the result cannot always follow the video, in full sentences.
    pub limit: Option<String>,
}

pub fn mechanism() -> anyhow::Result<Mechanism> {
    imp::mechanism()
}

/// Lists the windows that can be enhanced.
pub fn windows() -> anyhow::Result<Vec<WindowInfo>> {
    imp::windows()
}

/// Fails, with the reason, when [`Session::open`] would not find the target.
pub fn check(target: &Target) -> anyhow::Result<()> {
    imp::check(target)
}

/// The rule of [`Target::Matching`].
fn matches(app: &str, title: &str, text: &str) -> bool {
    let text = text.to_lowercase();
    app.to_lowercase().contains(&text) || title.to_lowercase().contains(&text)
}

/// What to call a window: some have no title.
fn title_or_app<'a>(title: &'a str, app: &'a str) -> &'a str {
    if title.is_empty() { app } else { title }
}

/// Contract of [`Session`], implemented once per system.
pub trait Platform: Sized {
    /// Finds the target and creates the overlay on its screen. Nothing is captured yet.
    fn open(target: &Target) -> anyhow::Result<Self>;

    /// Display handle to create the [`wgpu::Instance`] with, when the system needs one.
    fn display(&self) -> Option<Box<dyn wgpu::wgt::WgpuHasDisplayHandle>>;

    /// Surface of the overlay, which it keeps alive: the two can go in any order.
    fn surface(&self, instance: &wgpu::Instance) -> anyhow::Result<wgpu::Surface<'static>>;

    /// Size of the overlay, in physical pixels.
    fn size(&self) -> (u32, u32);

    /// Title the target had when it was found, or its application when it has none.
    fn title(&self) -> &str;

    /// Process of the target, when the system tells.
    fn process(&self) -> Option<u32>;

    /// Captures the target until it closes or `on_event` breaks. Frames that arrive while `on_event` runs are dropped,
    /// never queued.
    fn run(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        on_event: &mut dyn FnMut(Event<'_>) -> anyhow::Result<ControlFlow<()>>,
    ) -> anyhow::Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_looked_for_in_the_application_and_the_title_case_ignored() {
        assert!(matches("firefox", "A film", "FireFox"));
        assert!(matches("firefox", "A Film", "a film"));
        assert!(!matches("firefox", "A film", "mpv"));
    }
}
