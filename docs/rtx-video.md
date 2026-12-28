# RTX Video

[Français](rtx-video.fr.md)

RTX Video Super Resolution is NVIDIA's upscaler for video. It enlarges the picture with a neural network that was trained on compressed video, and removes compression artifacts at the same time. It is the default upscaler, and that of every preset, once you install its package. Without it, FSR 1 stands in.

## What you need

- Linux on a 64-bit PC. NVIDIA's package is not used on macOS.
- An NVIDIA RTX card and a recent driver. Only an RTX 5070 Ti with driver 620.85.02 has been tried.
- NVIDIA's `nvidia-vfx` package, version 0.2.0.0: 443 MB to download, 608 MB on disk.

## Install it

```sh
silmaril rtx-video install
```

It shows where the package comes from and the links to NVIDIA's licence, then waits for you to type `yes`. Only then does it download the package from `pypi.nvidia.com`, check it against a checksum written in Silmaril, and unpack it in `~/.local/share/silmaril/rtx-video/`. A download that is cut or altered leaves nothing behind. In a script, `--accept-license` answers for you: read the licence first.

`silmaril rtx-video status` says whether it is installed, `silmaril rtx-video remove` deletes it. A running overlay follows both. There is nothing to turn on: `upscaler` is `rtx-video` by default.

The control panel does the same: open **Upscale** in the fine tuning, press **Install RTX Video**, open **Read the licence** and **Read its product terms**, then **I agree, download** or **Do not install**.

> [!IMPORTANT]
> The package is NVIDIA's software, under [NVIDIA's own licence](https://www.nvidia.com/en-us/agreements/enterprise-software/nvidia-software-license-agreement/) and [its terms for AI products](https://www.nvidia.com/en-us/agreements/enterprise-software/product-specific-terms-for-ai-products/), not under the MIT one. You download it yourself, from NVIDIA. Silmaril ships no file of it, and is neither affiliated with nor endorsed by NVIDIA. That licence forbids passing the package on and publishing measurements of it without NVIDIA's permission: please post neither in issues or pull requests. This is why no figure is given here.

## Quality

`rtx-video-quality` picks the network:

| Value | For |
| --- | --- |
| `auto` (default) | `high`, or `medium` when a video above 1440 lines already has the size of the output |
| `low` | the lightest, for high frame rates or beside DLSS 5 on a slower card |
| `medium` | a little cleaner than `low` |
| `high` | the best balance on compressed video |
| `ultra` | the largest network: a little more fine detail, for much more work |

Turn on `show-stats` to see what it costs on your card.

- When the video already has the size of the output, RTX Video still runs, to remove artifacts. In 4K, that is where `auto` takes `medium`, which is lighter. A level you pick is always kept. FSR 1 has nothing to do there.
- `detail.denoise` does a similar job before the upscale. Leave it at 0 with RTX Video, unless the source is very noisy.
- With DLSS 5 on, the network works first, on the video, and RTX Video enlarges its result, unless you [change the order of the steps](usage.md#control-panel).

## When it cannot run

FSR 1 stands in, and the panel says why, in the status card and in the **Upscale** step: `FSR 1 stands in for RTX Video: ...`. It is the case without the package, with a package that was damaged, on a GPU or a driver that does not support it, and for the moment it takes to load.
