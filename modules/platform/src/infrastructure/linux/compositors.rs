//! Who knows where the windows are: one adapter per compositor, or per protocol.

mod chosen_by_user;
mod cosmic;
mod fullscreen_only;
mod hyprland;
mod kwin;
mod niri;
mod sway;
mod x11;

use std::io::{ErrorKind, Read};

pub use self::chosen_by_user::ChosenByUser;
pub use self::x11::Desk;
use super::contracts::Compositor;
use super::wayland::Link;

/// The most precise one that this desktop offers. `None` when nothing tells where a window is.
pub fn connect(wayland: &Link) -> Option<Box<dyn Compositor>> {
    let can_capture_a_window = wayland.borrow_mut().list_windows();
    if !can_capture_a_window {
        return usable("niri", niri::Niri::connect(wayland)).or_else(|| usable("KDE", kwin::Kwin::connect(wayland)));
    }

    speaking("Hyprland", hyprland::Hyprland::connect(wayland), wayland)
        .or_else(|| speaking("Sway", sway::Sway::connect(wayland), wayland))
        .or_else(|| usable("COSMIC", cosmic::Cosmic::connect(wayland)))
        .or_else(|| usable("niri", niri::Niri::connect(wayland)))
        .or_else(|| usable("this desktop", fullscreen_only::FullscreenOnly::connect(wayland)))
}

/// One that is there but cannot be used is worth a word, not a failure.
fn usable<C: Compositor + 'static>(name: &str, compositor: anyhow::Result<Option<C>>) -> Option<Box<dyn Compositor>> {
    let compositor = compositor.unwrap_or_else(|error| {
        log::warn!("{name} does not tell where its windows are: {error:#}");
        None
    })?;
    Some(Box::new(compositor))
}

/// A desktop started inside another one inherits the address of its socket: only the one that knows our windows is ours.
fn speaking<C: Compositor + 'static>(
    name: &str,
    compositor: anyhow::Result<Option<C>>,
    wayland: &Link,
) -> Option<Box<dyn Compositor>> {
    let windows = wayland.borrow().state.windows();

    usable(name, compositor)
        .filter(|found| windows.is_empty() || windows.iter().any(|window| found.process(window).is_some()))
}

/// What a socket that does not block holds.
fn read_all(socket: &mut impl Read) -> Vec<u8> {
    let mut received = Vec::new();
    let mut chunk = [0; 4096];

    loop {
        match socket.read(&mut chunk) {
            Ok(0) => return received,
            Ok(length) => received.extend_from_slice(&chunk[..length]),
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(_) => return received,
        }
    }
}
