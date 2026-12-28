<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/hero-dark.svg">
    <img src="assets/hero-light.svg" alt="Silmaril: a radiant golden jewel, drawn in fine lines, between the Two Trees, one in blossom, one hung with flames" width="100%">
  </picture>
</p>

<h3 align="center">Sharper video in any window, live.</h3>

<p align="center">A free, open source app for Linux and macOS that sharpens and upscales what is playing, with FSR 1 and, if you have the model, DLSS 5.</p>

<p align="center"><a href="README.fr.md">Français</a></p>

<p align="center">
  <a href="https://github.com/axelhamil/silmaril/actions/workflows/ci.yml"><img alt="ci" src="https://img.shields.io/github/actions/workflow/status/axelhamil/silmaril/ci.yml?branch=develop&style=flat-square&label=ci"></a>
  <img alt="Linux and macOS" src="https://img.shields.io/badge/Linux%20%7C%20macOS-1D2740?style=flat-square">
  <img alt="Vulkan and Metal" src="https://img.shields.io/badge/Vulkan%20%7C%20Metal-1D2740?style=flat-square">
  <a href="LICENSE"><img alt="license MIT" src="https://img.shields.io/badge/license-MIT-4A6FC4?style=flat-square"></a>
</p>

<p align="center">
  <img src="assets/bar-gollum-night.webp" alt="Gollum at night, a bar sweeps across the picture: original on its left, Silmaril on its right; hollow shadows around the eyes, spotted and wrinkled skin" width="100%">
</p>

> Look under the eyes: the shadows sink in, and small spots show up on the cheeks.

> [!WARNING]
> **Work in progress.** There is no release yet: for now, Silmaril is built from source. Options and commands may still change.

## Before and after

> [!IMPORTANT]
> **This is AI.** DLSS 5 is a neural network that redraws light, skin and textures. Part of the detail is invented, not found in the film: this is not a restoration, and it can change a face or what the director intended. In these pictures the effect is pushed all the way on purpose (**Old CGI** preset), to show clearly what it changes: some lose light. Everything can be adjusted in the app, and the default preset, **Natural**, is lighter. Everything runs live on your machine, and the original video is never modified.

What struck us on *The Lord of the Rings*: DLSS 5 seems to wipe the age off early 2000s CGI. The modelling clay look goes away, and so does the shiny, smeared, VHS-like layer over the picture. Gollum gets real skin, wrinkles and shadows, almost like an actor in makeup, and at night he is far scarier. To our eyes, it makes the film more dramatic.

For my taste, DLSS 5 adds far more than it takes away. The art direction is respected most of the time, and on old films it almost looks like the native picture. Purists may not agree, and that is fine: everything can be adjusted, and the effect turns off in one click.

<p align="center">
  <img src="assets/bar-gollum.webp" alt="Gollum in daylight, a bar sweeps across the picture: original on its left, Silmaril on its right; deeper wrinkles, textured skin, stronger shadows under the eyes" width="100%">
</p>

> The forehead creases and the bags under the eyes stand out, in a noticeably darker face.

<p align="center">
  <img src="assets/bar-gandalf-bridge.webp" alt="Gandalf facing the Balrog, a bar sweeps across the picture: original on its left, Silmaril on its right; finer hair and beard, less glow on the skin" width="100%">
</p>

> The orange glow on the skin fades and the eyebrows separate into hairs; the whole shot loses light.

<p align="center">
  <img src="assets/bar-balrog.webp" alt="The Balrog facing Gandalf, a bar sweeps across the picture: original on its left, Silmaril on its right; less haze and deeper blacks around the flames" width="100%">
</p>

> Follow the horn: its ridges are crisper, while the rock on the right sinks into black.

<p align="center">
  <img src="assets/bar-blade-runner-deckard.webp" alt="Deckard under the snow, a bar sweeps across the picture: original on its left, Silmaril on its right" width="100%">
</p>

> Pores and fine lines appear on the cheeks and nose, but the pink of the skin turns greyer.

<p align="center">
  <img src="assets/bar-star-wars-qui-gon.webp" alt="Qui-Gon in the sun, a bar sweeps across the picture: original on its left, Silmaril on its right" width="100%">
</p>

> Smooth, pinkish skin becomes weathered skin, with crow's feet and pores right up to the hairline.

<p align="center">
  <img src="assets/bar-rocky-mickey.webp" alt="Mickey, a bar sweeps across the picture: original on its left, Silmaril on its right" width="100%">
</p>

> It feels like going from a 70s film to a 70 mm print of today.

<p align="center">
  <img src="assets/bar-2001-bowman.webp" alt="Bowman behind his visor, a bar sweeps across the picture: original on its left, Silmaril on its right" width="100%">
</p>

> Pores, fine lines and eyebrows stand out under the reflections. The skin gets harsher and greyer.

**[See many more comparisons in the gallery](https://github.com/axelhamil/silmaril-gallery)**, film by film.

It is a matter of taste, and everything can be set in the app. DLSS 5 also reworks the light: lower **Light** to stay close to the original grading, or **Intensity** for a lighter touch. The gain is smaller on dark or blurred shots.

<sub>1080p from YouTube to 4K, with strong settings rather than the default ones: **Full** network, Intensity 100 %, Work scale 67 %, Sharpness 100 %, enlarged by FSR 1. The **Old CGI** preset comes closest: it uses RTX Video once installed, and steadies the detail. The bar sweeps over a single still frame: the original is on its left, Silmaril on its right. Pictures cropped, titles and rights holders in the [credits](#credits).</sub>

## What it does

- **Any window.** YouTube or Twitch in your browser, a video player: Silmaril captures the window and shows the result right above it.
- **Out of the way.** The overlay lets clicks and keys through: you keep using the window below.
- **FSR 1 and sharpening**, on any Vulkan GPU and on macOS. No model needed.
- **DLSS 5**, optional, on an NVIDIA RTX 40 or newer under Linux, with [a model you supply](#the-dlss-5-model).
- **RTX Video**, optional, NVIDIA's upscaler for compressed video, on an RTX card under Linux. Every preset uses it once installed. [One command](docs/rtx-video.md) installs it from NVIDIA.
- **Anime4K**, optional, an upscaler for cartoons and anime, on any graphics card. It can also firm up soft lines.
- **Your own order.** Drag the steps to run DLSS 5 before or after the upscale, and pick the size of the result.
- **Clean up and colours.** Compression noise, banding, grain, contrast, warmth, and a split view to compare with the original.

It is made for video, not for games.

## Install

No release exists yet. With Rust 1.95 or newer, a C++ compiler and the [system packages](docs/development.md#build), one command builds and installs it on Linux and macOS:

```sh
cargo install --locked --git https://github.com/axelhamil/silmaril --branch develop silmaril
```

With Nix, from the same sources:

```sh
nix profile install github:axelhamil/silmaril/develop
```

<details>
<summary>What the first release will add (does not work yet)</summary>

| System | Command |
| --- | --- |
| Linux x86_64 and macOS | `curl -fsSL https://raw.githubusercontent.com/axelhamil/silmaril/main/install.sh \| sh` |
| Arch Linux | `silmaril-bin` on the AUR |
| Homebrew | a formula, in `Formula/` |

</details>

## Quick start

<!-- pending: read from the source of crates/silmaril, to be run once the merge is done -->

Play a video, then name its window: part of its title or of the application name is enough.

```sh
silmaril doctor                    # what works on this machine
silmaril start --window youtube    # runs until stop, or until the window closes
silmaril set source-height auto    # or the quality picked in the player, such as 1080
silmaril compare                   # original on the left, result on the right
silmaril stop
```

`silmaril` alone opens the control panel, which does the same with sliders.

On Hyprland, key bindings act on the focused window. In `hyprland.lua`:

```lua
hl.bind("SUPER + F10", hl.dsp.exec_cmd("silmaril toggle"))
hl.bind("SUPER + F11", hl.dsp.exec_cmd("silmaril compare"))
```

With the older `hyprland.conf`: `bind = SUPER, F10, exec, silmaril toggle`.

## Settings

| Group | What you set |
| --- | --- |
| **Video** | the real height of the video (found by itself by default), FSR, RTX Video, Anime4K or bilinear, the size of the result, the order of the steps, a frame limit |
| **Neural** | on or off, small or full network, intensity, passes, working size, tone, structure, skin, how much colour to keep |
| **Detail** | sharpness, noise, banding, grain |
| **Colour** | brightness, contrast, saturation, vibrance, warmth, shadows |
| **View** | compare with the original, show the frame rate and GPU time |

7 presets are ready: Natural, Sharp, Cinema, Animation, Old CGI, Old video and Performance. Save your own next to them. The [usage guide](docs/usage.md#settings) lists every setting with its range.

> [!TIP]
> Silmaril finds the quality you picked in the player by itself, and shows it in the panel. If it is wrong, set the height yourself. A 1080p video shown full screen in 4K was already enlarged by the browser: Silmaril brings it back to 1080p first, then does the upscale itself.

## The DLSS 5 model

The network keeps the size of the picture: it reworks light and detail, and FSR does the upscale. It was trained for games, so on video it can alter faces and colours; the intensity and the colour preservation are there to hold it back.

You need `nvngx_dlssnr.dll`, build 310.9.16. NVIDIA publishes it in [RTX Remix 1.6.1](https://github.com/NVIDIAGameWorks/rtx-remix/releases/tag/remix-1.6.1): download `rtx-remix-for-x64-games-release-remix-1.6.1.zip` (531 MB) and take the DLL out of it. Its use is up to NVIDIA's terms.

```sh
silmaril model import path/to/nvngx_dlssnr.dll
```

The file is only read, never executed. **Silmaril ships no NVIDIA file.** It is an unofficial project, not affiliated with or endorsed by NVIDIA. More in [the model guide](docs/model.md).

## Performance

GPU time of the network alone, 1 pass, median, on an RTX 5070 Ti:

| Network | 1280x720 | 1920x1080 | 2560x1440 | 3840x2160 |
| --- | --- | --- | --- | --- |
| Small (default) | 2.5 ms | 4.5 ms | 6.9 ms | 16.8 ms |
| Full | 4.1 ms | 7.7 ms | 11.8 ms | 27.9 ms |

A frame lasts 16.7 ms at 60 fps. The size that counts is that of the video, not of the screen, and above 1080 lines the network works at 1080 unless you ask otherwise with `neural.size-limit`.

From the captured picture to the one handed to the screen, with the default settings but FSR 1, on a 4K screen at 60 fps:

| Network | 720p video | 1080p video | 1440p video | 4K video |
| --- | --- | --- | --- | --- |
| Small (default) | 4.3 ms | 6.8 ms | 6.9 ms | 6.8 ms |
| Full | 6.0 ms | 10.1 ms | 10.1 ms | 10.1 ms |

All of them hold 60 fps. Measured in a nested Hyprland with a virtual 4K screen.

## Compatibility

| | FSR 1, sharpening, colours | DLSS 5 |
| --- | --- | --- |
| Linux, Hyprland | yes, developed on 0.57.2 | NVIDIA RTX 40 or newer; tried on an RTX 5070 Ti only |
| Linux, other Wayland compositors | untested | untested |
| macOS | builds in CI, not tried on a real Mac yet | no |
| Windows | no | no |

## How it works

```mermaid
flowchart LR
  window["Video window"] -->|capture| source["Back to the real<br>size of the video"]
  source --> neural["DLSS 5<br>(optional)"]
  neural --> fsr["FSR 1 or RTX Video<br>upscale"]
  fsr --> finish["Sharpening<br>and colours"]
  finish --> overlay["Overlay above<br>the window"]
```

Nothing leaves your computer. The [architecture](docs/architecture.md) page has the details.

## Limits

- DRM-protected video (Netflix and the like) may be captured black: Silmaril does not work around it.
- It cannot bring back what compression removed. The network invents plausible detail, which is not the same.
- The whole window is processed, text and buttons included: it looks best in full screen.

Something does not work? See [troubleshooting](docs/troubleshooting.md), or [open an issue](https://github.com/axelhamil/silmaril/issues).

## Development

```sh
cargo build
cargo test --workspace
cargo clippy --workspace --all-targets
```

Start with the [development guide](docs/development.md); [docs/README.md](docs/README.md) lists every page. Issues and pull requests are welcome in English or French: read [CONTRIBUTING.md](CONTRIBUTING.md) first, and report a vulnerability through [SECURITY.md](SECURITY.md).

## Credits

- [OpenDLSS-NR](https://github.com/maanHimself/OpenDLSS-NR) by maan, the open implementation of the network, under MIT.
- [FidelityFX Super Resolution 1](https://github.com/GPUOpen-Effects/FidelityFX-FSR) by AMD, under MIT.
- *The Lord of the Rings: The Fellowship of the Ring* and *The Two Towers*, © New Line Productions.
- *Blade Runner 2049*, © 2017 Alcon Entertainment, LLC.
- *Star Wars: The Phantom Menace*, © Lucasfilm Ltd.
- *Rocky*, © 1976 Metro-Goldwyn-Mayer Studios Inc.
- *2001: A Space Odyssey*, © 1968 Turner Entertainment Co.

The before and after pictures are cropped frames of these films. They are not covered by the MIT license, the films are not affiliated with this project, and a picture is removed on request of its rights holder.

The full list is in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## License

[MIT](LICENSE). DLSS is a trademark of NVIDIA Corporation.

<sub>Why the name: the Silmarils are the 3 jewels in which Fëanor locked the light of the Two Trees. This one tries to give some light back to your videos. Its siblings are [Fëanor](https://github.com/axelhamil/feanor) and [Lambë](https://github.com/axelhamil/lambe).</sub>
