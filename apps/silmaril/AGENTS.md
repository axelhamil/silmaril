# silmaril

## Layers

`presentation` → `application` (use cases, event handlers, ports) → `domain`. `infrastructure` implements the ports. `main.rs` only wires them.

- `domain` and `application` touch no file, socket, GPU or screen. `application` and `presentation` take the domain types, ports and use cases of the modules as they are, never one of their adapters. `tests/layering.rs` enforces the layers of every crate.
- What the user asks for, from the command line or the panel, goes through a use case, of the app when it joins several modules, of the module otherwise. A call that would only be passed on goes to the port.
- A use case of a module ends on a fact (`SettingsChanged`), and what the app does about it is a handler of `application/event_handlers/`, wired in `main.rs`. A fact exists only if someone listens. `Signal` is how the panel hears, the socket messages how 2 processes talk: neither is a fact.
- The frame loop is infrastructure and calls the renderer directly: no use case or port per frame.

## Processes

- The panel starts the overlay as a process of its own (`silmaril start`): its own GPU device, and the video does not hitch with the panel. The child reads the settings file, so save before starting.
- `start` runs the overlay in the foreground and ends with it. One at a time: a new one asks the old one to stop through the socket, then takes its lock.

## Frame loop

- A paused video sends no frame: the loop keeps a copy of the last one and draws it again after a change, and for as long as the network loads.
- `HeightFinder` only exists while `source-height` is `auto` or `auto-1080`: with a number or `none`, nothing is asked about the browser. The renderer never sees `auto`.
- `domain/video_height/` never guesses: what the browser plays may be in another tab, so an answer the picture contradicts is dropped. Its thresholds are measured: change them only with new measures.
- The loop applies the frame limit. The renderer knows nothing of it: a frame over the limit is not given to it.
- A picture is saved by `overlay/snapshot.rs`: the loop only draws and starts the copy, a thread of its own waits, compresses and writes. It never writes over a file.

## Panel

- The look is shadcn/ui, "nova" style, neutral dark theme. Its values come from the shadcn/ui source and live in `panel/theme.rs`: no color, radius or text size in a widget.
- `panel/kit` holds the components and knows nothing about Silmaril: a view passes texts and values in, and reads back what was clicked.
- A new setting is described in [`modules/settings/AGENTS.md`](../../modules/settings/AGENTS.md). Here it takes its proof in `infrastructure/overlay/setting_proofs.rs`: run it with `SILMARIL_MODELS` and `SILMARIL_RTX_VIDEO`. What makes it idle while another setting or the video stands so goes in `domain/session/no_effect.rs`. No word about a setting in a view.
- The order of the steps is the `order` setting, never a list of the panel.
- A section card is drawn under an id of its own, not of its place: the focus and the animations must follow a section that moves.
- Every control ends with `.tooltip(...)`, which also sets its accessible description: the test `every_control_has_a_tooltip` reads that. What a control needs before it works comes from `domain/machine/`, shown first in the tooltip.
- The keys of `shortcuts.*` are only words for the lines to copy: never bind one in the desktop of the user.
- Start and Stop are the only on and off. `enabled` and `compare` are shown as one choice of what to look at.
- A figure or a message that changes while the panel is looked at keeps its height, so that nothing moves under the pointer.
- See the panel without a window: `PANEL_SHOTS=<folder> cargo test -p silmaril --features screenshots -- screenshots` draws its main states at 3 widths. Look at them after a change of the view. `assets/panel.webp`, in the README, is `02-ready-1100.png`: never take a state that shows a time beside RTX Video.
- The download of RTX Video starts only from the button under the licence notice (`LICENSE_NOTICE` of `silmaril-vsr`), which the command line prints too: `Intent::InstallRtxVideo` means the user agreed.
- Gold is for the jewel of the brand mark only.
- `lucide-subset.ttf` only holds the icons listed in `kit/icon.rs`, under their Lucide codes. A new icon needs a new subset, made without the `GSUB` table, which `pyftsubset` fails on.

## What packaging depends on

- `silmaril` without arguments opens the panel.
- `silmaril --version` works without a display or a GPU.
- The window `app_id` is `silmaril`, the name of the desktop entry.
