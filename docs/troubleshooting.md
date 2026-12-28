# Troubleshooting

[Français](troubleshooting.fr.md)

Run `silmaril doctor` first: it says what works on this machine and what is missing. When the overlay started from the panel fails, its log says why: `~/.local/state/silmaril/overlay.log` on Linux, `~/Library/Application Support/silmaril/overlay.log` on macOS.

| What you see | Why, and what to do |
| --- | --- |
| The window is captured black | The video is protected by DRM (Netflix and the like). Silmaril does not work around it. |
| The picture is soft | `source-height` is not the height of the video. The panel shows the one `auto` found. If the player shows another quality, or if none is found (a 4K video decoded by the graphics card, for instance), set that number: 2160 for a 4K video, or it is brought down to 1080. |
| Halos around edges | Too much sharpening: lower `detail.sharpness`. Halos already in the video get stronger too. |
| Faces or colours look wrong | Lower `neural.intensity`, and keep `neural.keep-colors` at 1. The network was trained for games. |
| Detail shimmers | Raise `neural.stability`, or lower `neural.intensity`. |
| It stutters | Turn on `show-stats`. If the GPU time is over the length of a frame (16.7 ms at 60 fps), use the small network, 1 pass, a lower `neural.work-scale`, or the Performance preset. |
| Buttons and text look odd | The whole window is processed. Put the video in full screen. |

## The DLSS 5 pass does not run

FSR 1 goes on without it. The reason is one of these:

- **No model.** Import yours: `silmaril model import path/to/nvngx_dlssnr.dll`.
- **The import fails.** Only build 310.9.16 of `nvngx_dlssnr.dll` is supported. The other `nvngx_*.dll` files hold other networks.
- **The GPU driver lacks an extension or a feature.** It takes an NVIDIA RTX 40 or newer and a recent driver. The [list is in the model guide](model.md#what-you-need).
- **macOS.** The engine only exists on Linux.

## RTX Video does not run

FSR 1 stands in, and the panel gives the reason. `silmaril rtx-video status` says whether the package is there: if not, run `silmaril rtx-video install`. Otherwise it takes an NVIDIA RTX card, its CUDA library (`libcuda.so.1`, part of the driver) and a recent driver. More in [the RTX Video guide](rtx-video.md).

## macOS

Capturing a window takes the **Screen Recording** permission. Turn it on in the system settings, then start Silmaril again. Started from a terminal, the permission belongs to the terminal.

## Still stuck

[Open an issue](https://github.com/axelhamil/silmaril/issues) with your system, compositor, driver version, the output of `silmaril doctor` and the log. Never attach the DLL or anything extracted from it.
