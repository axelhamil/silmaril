# silmaril

## Layers

`presentation` → `application` (use cases, ports) → `domain`. `infrastructure` implements the ports. `main.rs` only wires them.

- `domain` and `application` touch no file, socket, GPU or screen, and do not depend on the platform, render or neural crates.
- What the user asks for, from the command line or the panel, goes through a use case.
- The frame loop is infrastructure and calls the renderer directly: no use case or port per frame.

## Processes

- The panel starts the overlay as a process of its own (`silmaril start`): its own GPU device, and the video does not hitch with the panel. The child reads the settings file, so save before starting.

- `start` runs the overlay in the foreground and ends with it. One at a time: a new one asks the old one to stop through the socket, then takes its lock.

## Frame loop

- A paused video sends no frame: the loop keeps a copy of the last one and draws it again after a change, and for as long as the network loads.
- The loop applies the frame limit. The renderer gets none, as it would draw its last picture again instead of skipping.

## Panel

- Silver is the original and what was left alone, gold is the result and what was changed.
- The label, summary, cost and recommended mark of an option live beside its enum, in `crates/settings/src/choice.rs`. The command line and the panel both read them.

## What packaging depends on

- `silmaril` without arguments opens the panel.
- `silmaril --version` works without a display or a GPU.
- The window `app_id` is `silmaril`, the name of the desktop entry.
