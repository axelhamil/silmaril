# The DLSS 5 model

[Français](model.fr.md)

The neural pass is optional. Without a model, Silmaril upscales with FSR 1, sharpens and grades the colours; nothing else changes.

## What it does, and does not

The network keeps the size of the picture. It reworks light and detail, then FSR 1 does the upscale.

It was trained for games, not for video. On film it can add texture that was never shot, and alter faces and colours. Two settings are there for that:

- **Intensity** (`neural.intensity`, 0.7 by default) blends between the original and the picture of the network.
- **Keep colours** (`neural.keep-colors`, 1 by default) holds the hue and saturation of the source, so that only light and detail change.

![A street scene, original on the left, after the network on the right: the stone, the jacket and the railing have more contrast and texture](../assets/before-after-street.webp)

<sub>Left: original. Right: the network alone, small, at full intensity, with its own colours; no upscale, no sharpening. *Tears of Steel*, (CC) Blender Foundation, [mango.blender.org](https://mango.blender.org), [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/), cropped.</sub>

## What you need

- Linux. The engine is not built on macOS.
- An NVIDIA RTX 40 or newer, with a driver that offers Vulkan 1.3 and `VK_KHR_cooperative_matrix`, `VK_NV_cooperative_matrix2`, `VK_EXT_shader_float8`, `VK_NV_cuda_kernel_launch` and `VK_NV_shader_sm_builtins`. Only an RTX 5070 Ti with driver 620.85.02 has been tried.
- Your own copy of `nvngx_dlssnr.dll`, build 310.9.16.

If something is missing, Silmaril says what and goes on with FSR 1.

## Import it

```sh
silmaril model import path/to/nvngx_dlssnr.dll
```

The file is read as data to take the weights out of it. It is never executed, and nothing is downloaded or sent.

> [!IMPORTANT]
> Silmaril ships no NVIDIA file and does not say where to find one. You must hold the right to use the file you import. Please do not post the DLL, its weights or links to them in issues or pull requests.

Silmaril is an unofficial project, not affiliated with or endorsed by NVIDIA. The network runs on [OpenDLSS-NR](https://github.com/maanHimself/OpenDLSS-NR), an independent MIT implementation.

## Small or full

The file holds two networks. `neural.network` picks one:

| Network | Blocks | 1280x720 | 1920x800 | 2560x1440 | 3840x2160 |
| --- | --- | --- | --- | --- | --- |
| `small` (default) | 31 | 2.2 ms | 3.6 ms | 6.9 ms | 15.8 ms |
| `full`, a stronger effect | 71 | 3.9 ms | 6.0 ms | 12.0 ms | 26.7 ms |

<sub>GPU time of the network alone, 1 pass, median, RTX 5070 Ti. Capture, upscale and display come on top.</sub>

A frame lasts 16.7 ms at 60 fps and 41.7 ms at 24 fps. The network works at the size of the video, not of the screen, so a 1080p video on a 4K screen costs the 1080p price. To go faster, lower `neural.work-scale`; each extra pass (`neural.passes`) costs as much as the first.
