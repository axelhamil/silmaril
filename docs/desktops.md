# Linux desktops

[Français](desktops.fr.md)

What Silmaril can do depends on what the desktop lets an application do. It looks at what is offered, not at the name of the desktop, and picks the best way. `silmaril doctor` says which one, on its `Desktop` line.

| Desktop | Way | Tried on |
| --- | --- | --- |
| Hyprland | overlay that follows the window | 0.57.2, used every day |
| Sway | overlay that follows the window | 1.12, headless |
| COSMIC | overlay that follows the window | cosmic-comp 1.12, nested |
| KDE Plasma | overlay that follows the window, once you have picked it | KWin 6.8.4, nested |
| X11, any window manager | overlay that follows the window | Openbox on Xwayland 24.1, with and without picom |
| niri | overlay, over a fullscreen window only | 26.04, nested, patched for the test |
| labwc | overlay, over a fullscreen window only | 0.20.3, nested |
| River | overlay, over a fullscreen window only | untested |
| Wayfire | none: it does not let an application record one window | - |
| GNOME | separate window | 51.2, headless |
| Others with a ScreenCast portal that records windows | separate window | untested |

## Overlay

The effect sits on the video. Clicks and keys go through it to the window, so you use the player as usual. It hides while another window covers the video.

Sway and COSMIC give the images at scale 1: on a screen set to 150 %, they are less sharp than the window itself. COSMIC does not tell which window is in front: the last one to take the focus is taken to be.

KDE asks at each start which window to share: pick the one with the video. A small script inside KWin tells where the windows are while Silmaril runs, and is removed when it stops. Two windows of the same application and the same size look alike: the one `silmaril start` looks for is preferred, then the one in front. On a fractional scale, a window whose size does not fall on whole pixels may be off by one pixel.

On X11, the overlay sits right above its window in the stack: the effect stays on the part that another window leaves in sight. When the X server and the graphics card cannot share pictures, they go through memory, at 60 images per second in 4K here. That is the only way that was run: the nested server hands out pictures in a layout the card does not read. A server of its own, such as Xorg with XFCE, Cinnamon or i3, was not run either. A screen in 10 bits per colour is not handled.

niri, labwc and River do not tell where a window is: put the video in fullscreen. On niri, the images come through PipeWire, which needs WirePlumber too. The nested niri could not record any window, so the one of the test was patched to; the way a real session takes is the same, but was not run.

## Separate window

Some desktops let no application draw over the window of another one, or do not say where it is. Then:

1. At each start, the desktop asks which window to share. Pick the one with the video. On GNOME, the question may open behind the other windows.
2. The result shows in a window of its own. Drag it from anywhere, resize it from its edges, close it to stop. `F`, `F11` or a double click makes it fullscreen, `Escape` leaves fullscreen.
3. The original goes on playing beneath. Pause and seek there: clicks do not go through the window of the result.

Do not minimise the original: most desktops stop drawing a minimised window.

It needs PipeWire with a session manager (WirePlumber), `xdg-desktop-portal` and its backend for the desktop (`xdg-desktop-portal-gnome`, `-kde`, ...). The colours are in 8 bits, and the cursor is left out. `SILMARIL_FORCE_PORTAL=1 silmaril start` takes this way on any desktop, if the overlay gives you trouble.
