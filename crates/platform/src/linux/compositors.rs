//! Who knows where the windows are: one adapter per compositor, or per protocol.

mod chosen_by_user;
mod fullscreen_only;
mod hyprland;

use std::io::{ErrorKind, Read};

pub use self::chosen_by_user::ChosenByUser;
use super::ports::Compositor;
use super::wayland::Link;

/// The most precise one that this desktop offers. `None` when nothing tells where a window is.
pub fn connect(wayland: &Link) -> Option<Box<dyn Compositor>> {
    let can_capture_a_window = wayland.borrow_mut().list_windows();

    if can_capture_a_window && let Some(hyprland) = found("Hyprland", hyprland::Hyprland::connect(wayland)) {
        return Some(Box::new(hyprland));
    }
    if can_capture_a_window
        && let Some(windows) = found("this desktop", fullscreen_only::FullscreenOnly::connect(wayland))
    {
        return Some(Box::new(windows));
    }
    None
}

/// One that is there but cannot be used is worth a word, not a failure.
fn found<C>(name: &str, compositor: anyhow::Result<Option<C>>) -> Option<C> {
    compositor.unwrap_or_else(|error| {
        log::warn!("{name} does not tell where its windows are: {error:#}");
        None
    })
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
