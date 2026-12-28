# silmaril-platform

`ListWindows` and its port `WindowCatalog` are for what the user asks for. The path of a frame does not go through them: the app opens a `Session` and hears its `SessionEvent`s, which carry the picture and are not domain events.

The overlay must be transparent while hidden, and let every input through.

`SessionEvent::Idle` only comes after 50 ms of silence: callers read their commands on every event.

## Linux

`infrastructure/linux/contracts.rs` holds what a session needs from a desktop: `Compositor` (which windows, and where), `Source` and `Capture` (their images), `Screen` (where the result shows), `Display` (the connection). One adapter per mechanism, chosen by what the desktop offers, never by its name.

- `ChosenByUser` is the last resort, for a desktop that tells nothing or has no layer: the portal asks for the window, PipeWire brings its images, `PictureWindow` shows them. No restore token is kept.
- KWin has a protocol that records a window without a question, reserved to the parts of the desktop: do not use it. It draws the title bar and the menus of a window into its images, so `kwin.rs` cuts the content out.
- The portal of KDE does not tell which window was picked: only the `media.name` of the node (its application) and the size of the images do.
- KWin may give the same number to two scripts: run them with `Scripting.start`, never by number.
- On X11 nothing is transparent without a compositing manager: the overlay is unmapped while hidden, through `Screen::show`. It is a sibling of the frame that the window manager puts around the target, not of the target.
- libxcb is opened at run time (`dl-libxcb`), for the same reason as libpipewire.
- `pipewire/library.rs` copies the C headers by hand, so that libpipewire stays optional. PipeWire reads as many callbacks as the announced version has: one field missing at the end is a crash, not an error.
- A buffer of PipeWire is only valid under `Stream::lock`: copy the image out, never keep it.
- `PictureWindow` must never declare itself opaque: a compositor may stop drawing the video it covers, which freezes it.
- Under an opaque overlay, Hyprland 0.57.2 keeps the window playing and leaves the overlay out of its capture: no alpha trick needed.
- The compositor copies the window at every screen refresh, changed or not, and presenting the overlay causes one more. Identical frames must be dropped before `SessionEvent::Frame`, or a paused video is processed for ever.
- Hyprland 0.57.2 draws tiled, then fullscreen, floating, special workspace and pinned windows. Inside each of these, `j/clients` goes from back to front. `focusHistoryID` does not tell the stacking: a floating window can have the focus and stay below.
- In `j/clients`, the background tab of a group has `hidden: false`: only `acceptsInput` tells it, and also what a fullscreen or maximized window hides.
- Hyprland sends no event for a window moved, resized or raised: `tracker.rs` asks again every 50 ms while that can change the answer.
- `shared_buffers.rs` reads the sizes of the browser's shared buffers and nothing else, a promise made to the user in `docs/usage.md`: no `mem`, `map_files`, file descriptor, `ptrace` or added privilege. A command line is only tested for the process type, never kept nor logged.
- Chromium's GPU process is a grandchild of the window's process. A video decoded by the graphics card has no such buffer.
- Test with your own windows, never by changing the user's windows or compositor config.

## macOS

- `Session` is opened, run and dropped on the main thread, and no other event loop can run on that thread during `run`.
- Configure the surface `PreMultiplied`. With `Opaque`, a cleared overlay is a black rectangle and the browser may think it is hidden and freeze the video.
- A still video sends no new frame: keep the last one to redraw after a resize or a return to the front.
- Never run on a real Mac. CI only builds and tests it. From Linux: `cargo clippy -p silmaril-platform --all-targets --target aarch64-apple-darwin -- -D warnings`.
- macOS 14 is the minimum: `capture.rs` calls `SCStreamConfiguration` setters that do not exist before.
- `domain/stack.rs` stays free of Apple types, so that the visibility rule is testable.
