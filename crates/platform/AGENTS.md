# silmaril-platform

The overlay must be transparent while hidden, and let every input through.

## Linux (Wayland)

- Under an opaque overlay, Hyprland 0.57.2 keeps the window playing and leaves the overlay out of its capture: no alpha trick needed.
- The compositor copies the window at every screen refresh, changed or not, and presenting the overlay causes one more. Identical frames must be dropped before `Event::Frame`, or a paused video is processed for ever.
- Test with your own windows, never by changing the user's windows or compositor config.

## macOS

- `Session` is opened, run and dropped on the main thread, and no other event loop can run on that thread during `run`.
- Configure the surface `PreMultiplied`. With `Opaque`, a cleared overlay is a black rectangle and the browser may think it is hidden and freeze the video.
- A still video sends no new frame: keep the last one to redraw after a resize or a return to the front.
- `Idle` only comes after 50 ms of silence: callers read their commands on every event.
- Never run on a real Mac. CI only builds and tests it. From Linux: `cargo clippy -p silmaril-platform --all-targets --target aarch64-apple-darwin -- -D warnings`.
- Release builds target macOS 13, but `capture.rs` calls `SCStreamConfiguration` setters introduced in macOS 14.
- `stack.rs` stays free of Apple types, so that the visibility rule is testable.
