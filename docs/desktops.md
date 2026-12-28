# Linux desktops

[Français](desktops.fr.md)

What Silmaril can do depends on what the desktop lets an application do. It looks at what is offered, not at the name of the desktop, and picks the best way. `silmaril doctor` says which one, on its `Desktop` line.

| Desktop | Way | Tried on |
| --- | --- | --- |
| Hyprland | overlay that follows the window | 0.57.2, used every day |
| Sway | overlay that follows the window | 1.12, headless |
| COSMIC | overlay that follows the window | cosmic-comp 1.12, nested |
| niri | overlay, over a fullscreen window only | 26.04, nested, patched for the test |
| labwc | overlay, over a fullscreen window only | 0.20.3, nested |
| River | overlay, over a fullscreen window only | untested |
| Wayfire | none: it does not let an application record one window | - |
| GNOME | separate window | 51.2, headless |
| Others with a ScreenCast portal that records windows | separate window | untested |

## Overlay

The effect sits on the video. Clicks and keys go through it to the window, so you use the player as usual. It hides while another window covers the video.

Sway and COSMIC give the images at scale 1: on a screen set to 150 %, they are less sharp than the window itself. COSMIC does not tell which window is in front: the last one to take the focus is taken to be.

niri, labwc and River do not tell where a window is: put the video in fullscreen. On niri, the images come through PipeWire, which needs WirePlumber too. The nested niri could not record any window, so the one of the test was patched to; the way a real session takes is the same, but was not run.

## Separate window

Some desktops let no application draw over the window of another one, or do not say where it is. Then:

1. At each start, the desktop asks which window to share. Pick the one with the video. On GNOME, the question may open behind the other windows.
2. The result shows in a window of its own. Drag it from anywhere, resize it from its edges, close it to stop. `F`, `F11` or a double click makes it fullscreen, `Escape` leaves fullscreen.
3. The original goes on playing beneath. Pause and seek there: clicks do not go through the window of the result.

Do not minimise the original: most desktops stop drawing a minimised window.

It needs PipeWire with a session manager (WirePlumber), `xdg-desktop-portal` and its backend for the desktop (`xdg-desktop-portal-gnome`, `-kde`, ...). The colours are in 8 bits, and the cursor is left out. `SILMARIL_FORCE_PORTAL=1 silmaril start` takes this way on any desktop, if the overlay gives you trouble.
