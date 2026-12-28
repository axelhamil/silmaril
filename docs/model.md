# The DLSS 5 model

[Français](model.fr.md)

The neural pass is optional. Without a model, every other step still works.

## What it does, and does not

The network keeps the size of the picture. It reworks light and detail, then the upscaler enlarges it.

It was trained for games, not for video. On film it can add texture that was never shot, and alter faces and colours. Two settings are there for that:

- **Intensity** (`neural.intensity`, 0.7 by default) blends between the original and the picture of the network.
- **Keep colours** (`neural.keep-colors`, 1 by default) holds the hue and saturation of the source, so that only light and detail change.

![Gandalf, original on the left, after Silmaril on the right: finer hair and beard, deeper shadows on the face](../assets/before-after-gandalf.webp)

<sub>Left: 1080p from YouTube, enlarged. Right: Silmaril to 4K, enlarged by FSR 1, with DLSS 5 at its default intensity. *The Lord of the Rings: The Fellowship of the Ring*, © New Line Productions, cropped.</sub>

## What you need

- Linux. The engine is not built on macOS.
- An NVIDIA RTX 40 or newer, with a driver that offers Vulkan 1.3 and `VK_KHR_cooperative_matrix`, `VK_NV_cooperative_matrix2`, `VK_EXT_shader_float8`, `VK_NV_cuda_kernel_launch` and `VK_NV_shader_sm_builtins`, plus CUDA compute capability 8.9. Only an RTX 5070 Ti with driver 620.85.02 has been tried.
- `nvngx_dlssnr.dll`, build 310.9.16, from NVIDIA: see below.

`VK_NV_optical_flow` is used too when the driver offers it: without it, the network runs but its detail can shimmer. If anything else is missing, `silmaril doctor` and the panel say what, and the other steps run without the network.

## Get it and import it

NVIDIA publishes the file in [RTX Remix 1.6.1](https://github.com/NVIDIAGameWorks/rtx-remix/releases/tag/remix-1.6.1). Download `rtx-remix-for-x64-games-release-remix-1.6.1.zip` (531 MB), then:

```sh
unzip rtx-remix-for-x64-games-release-remix-1.6.1.zip nvngx_dlssnr.dll
sha256sum nvngx_dlssnr.dll
silmaril model import nvngx_dlssnr.dll
```

The checksum must be `2bc19bc09a7b89dd44f73e2ac0108fcc586e2154bdd0830f242f4f040e28789f`.

The **Import** button of the panel does the same as the last command. The file is read as data to take the weights out of it. It is never executed, and nothing is downloaded or sent.

> [!IMPORTANT]
> Silmaril ships no NVIDIA file, and this link goes to NVIDIA's own release. You must hold the right to use the file you import. Please do not post the DLL, its weights or links to copies of them in issues or pull requests.

Silmaril is an unofficial project, not affiliated with or endorsed by NVIDIA. The network runs on [OpenDLSS-NR](https://github.com/maanHimself/OpenDLSS-NR), an independent MIT implementation.

## Small or full

The file holds two networks. `neural.network` picks one:

| Network | Blocks | 1280x720 | 1920x1080 | 2560x1440 | 3840x2160 |
| --- | --- | --- | --- | --- | --- |
| `small` (default) | 31 | 2.5 ms | 4.5 ms | 6.9 ms | 16.8 ms |
| `full`, a stronger effect | 71 | 4.1 ms | 7.7 ms | 11.8 ms | 27.9 ms |

<sub>GPU time of the network alone, 1 pass, median, RTX 5070 Ti, with `neural.size-limit` on `source`. Capture, upscale and display come on top.</sub>

A frame lasts 16.7 ms at 60 fps and 41.7 ms at 24 fps. The network works at the size of the video, not of the screen, so a 1080p video on a 4K screen costs the 1080p price. Above 1080 lines it works at 1080 and its correction is applied to the full picture, so a 4K video costs about the same. To go faster, lower `neural.work-scale`; each extra pass (`neural.passes`) costs as much as the first.
