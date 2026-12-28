# silmaril

## Layers

`presentation` → `application` (use cases, ports) → `domain`. `infrastructure` implements the ports. `main.rs` only wires them.

- `domain` and `application` touch no file, socket, GPU or screen, and do not depend on the platform, render or neural crates.
- What the user asks for, from the command line or the panel, goes through a use case.
- The frame loop is infrastructure and calls the renderer directly: no use case or port per frame.

## Processes

- The panel starts the overlay as a process of its own (`silmaril start`): its own GPU device, and the video does not hitch with the panel. The child reads the settings file, so save before starting.

## What packaging depends on

- `silmaril` without arguments opens the panel.
- `silmaril --version` works without a display or a GPU.
- The window `app_id` is `silmaril`, the name of the desktop entry.
