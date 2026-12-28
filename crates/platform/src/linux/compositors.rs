//! Who knows where the windows are: one adapter per compositor, or per protocol.

mod fullscreen_only;
mod hyprland;

use std::io::{ErrorKind, Read};

use super::ports::Compositor;
use super::wayland::Link;

/// The most precise one that this desktop offers.
pub fn connect(wayland: &Link) -> anyhow::Result<Box<dyn Compositor>> {
    if let Some(hyprland) = found("Hyprland", hyprland::Hyprland::connect(wayland)) {
        return Ok(Box::new(hyprland));
    }

    Ok(Box::new(fullscreen_only::FullscreenOnly::connect(wayland)?))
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
