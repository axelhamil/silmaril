# Troubleshooting

[Français](troubleshooting.fr.md)

Run `silmaril doctor` first: it says what works on this machine and what is missing. When the overlay started from the panel fails, its log says why: `~/.local/state/silmaril/overlay.log` on Linux, `~/Library/Application Support/silmaril/overlay.log` on macOS.

| What you see | Why, and what to do |
| --- | --- |
| The window is captured black | The video may be protected by DRM (Netflix and the like). Silmaril does not work around it. |
| The picture is soft | `source-height` is not the height of the video. The panel shows the one `auto` found. If the player shows another quality, or if none is found (a 4K video decoded by the graphics card, for instance), set that number: 2160 for a 4K video, or it is brought down to 1080. |
| Halos around edges | Too much sharpening: lower `detail.sharpness`. Halos already in the video get stronger too. |
| Faces or colours look wrong | Lower `neural.intensity`, and keep `neural.keep-colors` at 1. The network was trained for games. |
| Detail shimmers | Set `neural.stability-method` to `average` and raise `neural.stability`, or lower `neural.intensity`. |
| It stutters, or `Too slow for 60 fps. Try the Performance preset.` | The GPU time is over the length of a frame (16.7 ms at 60 fps). Turn on `show-stats` to read it. Use the Performance preset, the small network, 1 pass, a lower `neural.work-scale`, `fsr` as the `upscaler`, a smaller `output-size` or a `frame-limit`. |
| Buttons and text look odd | The whole window is processed. Put the video in full screen. |
| `no window has an application or a title that contains "..."` | `silmaril windows` lists what can be enhanced; give `--window` a part of one of those. |
| `no window has the focus` | Name the window: `silmaril start --window <text>`. |
| `settings.toml is not valid, it is kept as ...` | The end of the message says what is wrong: fix it in the file. Or change a setting in the panel: it writes a new file and [keeps yours aside](usage.md#files). |

## The DLSS 5 pass does not run

The other steps go on without it. `silmaril doctor` and the panel give the reason:

- **No model.** `Needs a file from NVIDIA. Optional.` Import yours: `silmaril model import path/to/nvngx_dlssnr.dll`.
- **The import fails.** `it holds no DLSS 5 network, so it is not nvngx_dlssnr.dll`: you picked another file, the other `nvngx_*.dll` hold other networks. Only build 310.9.16 has been tried.
- **`the GPU driver lacks ...`** or **`the GPU lacks the Vulkan feature ...`**: it takes an NVIDIA RTX 40 or newer and a recent driver. The [list is in the model guide](model.md#what-you-need).
- **`Stopped: ...`** The panel offers **Try again**. If it stops again, lower `neural.work-scale`.
- **`the neural engine only runs on Linux`**: there is no engine on macOS.

## RTX Video does not run

FSR 1 stands in, and the panel gives the reason. `silmaril rtx-video status` says whether the package is there: if not, run `silmaril rtx-video install`. If the reason says `the package is damaged`, run `silmaril rtx-video remove`, then `install`. Otherwise it takes an NVIDIA RTX card, its CUDA library (`libcuda.so.1`, part of the driver) and a recent driver. More in [the RTX Video guide](rtx-video.md).

## macOS

`macOS does not let Silmaril see the screen`: open **System Settings > Privacy & Security > Screen & System Audio Recording** (**Screen Recording** on macOS 14), turn on Silmaril, or the terminal it was started from, then start it again. None of this has been tried on a real Mac yet.

## Still stuck

[Open an issue](https://github.com/axelhamil/silmaril/issues) with your system, compositor, driver version, the output of `silmaril doctor` and the log. Never attach the DLL or anything extracted from it.
