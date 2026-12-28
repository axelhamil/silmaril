<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/hero-dark.svg">
    <img src="assets/hero-light.svg" alt="Silmaril: a radiant golden jewel, drawn in fine lines, between the Two Trees, one in blossom, one hung with flames" width="100%">
  </picture>
</p>

<h3 align="center">Sharper video in any window, live.</h3>

<p align="center">A free, open source app that sharpens and upscales the video playing on your screen.</p>

<p align="center">
  <b>Linux</b>: DLSS 5 and RTX Video on an NVIDIA RTX, FSR 1 and Anime4K on any graphics card.<br>
  <b>macOS</b>: FSR 1 and Anime4K only. No DLSS 5, no RTX Video.
</p>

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

> [!IMPORTANT]
> **This is AI.** DLSS 5 is a neural network that redraws light, skin and textures. Part of the detail is invented, not found in the film: this is not a restoration, and it can change a face or what the director intended. In these pictures the effect is pushed all the way on purpose (close to the **Old CGI** preset), to show clearly what it changes: some lose light. Everything can be adjusted in the app, and the default preset, **Natural**, is lighter. Everything runs live on your machine, and the original video is never modified.

## What it does

- **Any window.** YouTube or Twitch in your browser, a video player: the result shows right above it, and clicks and keys go through.
- **FSR 1 and sharpening**, on any Vulkan GPU and on macOS. Nothing else to install.
- **RTX Video** (Linux only), NVIDIA's upscaler for compressed video, on an RTX card. It is the default once [one command](docs/rtx-video.md) has installed it; FSR 1 stands in without it.
- **DLSS 5** (Linux only), optional, on an NVIDIA RTX 40 or newer, with [a file you supply](#the-dlss-5-model).
- **Anime4K**, optional, an upscaler for cartoons and anime that can also firm up soft lines, on any graphics card.
- **The real height of the video**, found by itself: it follows the quality you pick in the player.
- **Your own order.** Drag the steps to run DLSS 5 before or after the upscale, and pick the size of the result.
- **Banding, grain and colours**, down to curves, a colour mixer, colour wheels and `.cube` looks, and a split view to compare with the original.

It is made for video, not for games. For games on Windows, see [DLSS 5 Manager](https://github.com/NODIX-TECH/DLSS-5-MANAGER), a separate project: the two complement each other.

## Install

On Linux x86_64 (glibc 2.35 or newer) and macOS 14 or newer:

```sh
curl -fsSL https://raw.githubusercontent.com/axelhamil/silmaril/main/install.sh | sh
```

It installs the latest release for the current user, without sudo, and checks its SHA-256. The same line ending in `| sh -s -- --uninstall` removes it and keeps your settings and models.

| Other way | Command |
| --- | --- |
| Arch Linux | `git clone https://github.com/axelhamil/silmaril && cd silmaril/packaging/aur/silmaril-bin && makepkg -si` |
| Homebrew | `brew tap axelhamil/silmaril https://github.com/axelhamil/silmaril && brew install axelhamil/silmaril/silmaril` |
| Nix (x86_64 Linux, Apple silicon) | `nix profile install github:axelhamil/silmaril` |

The [latest release](https://github.com/axelhamil/silmaril/releases/latest) also has the archives, `silmaril-linux-x86_64.tar.gz` and `silmaril-macos-universal.tar.gz`, with their `SHA256SUMS`. The macOS app is not notarized.

From source, with Rust 1.95 or newer, a C++ compiler and the [system packages](docs/development.md#build):

```sh
cargo install --locked --git https://github.com/axelhamil/silmaril silmaril
```

Silmaril is still in 0.x: options and commands may change between releases. The macOS builds have not been tried on a real Mac yet.

## Quick start

Play a video, run `silmaril`, pick a preset and press **Start**.

<p align="center">
  <img src="assets/panel.webp" alt="The control panel: on the left, the window, the status and the presets; on the right, the 9 steps of the picture, 7 of them with a handle to move them" width="100%">
</p>

Or from a terminal, with a part of the window title or of the application name:

```sh
silmaril doctor                    # what works on this machine
silmaril start --window youtube    # runs until stop, or until the window closes
silmaril compare                   # original on the left, result on the right
silmaril stop
```

The [usage guide](docs/usage.md) has every command, the [key bindings](docs/usage.md#key-bindings) and every [setting](docs/usage.md#settings) with its range.

## Before and after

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

It is a matter of taste, and everything can be set in the app. DLSS 5 also reworks the light: lower **Relighting** to stay close to the original grading, or **Intensity** for a lighter touch. The gain is smaller on dark or blurred shots.

<sub>1080p from YouTube to 4K, with strong settings rather than the default ones: **Full** network, Intensity 100 %, Work scale 67 %, Sharpness 100 %, enlarged by FSR 1. The **Old CGI** preset comes closest: it uses RTX Video once installed, and steadies the detail. The bar sweeps over a single still frame: the original is on its left, Silmaril on its right. Pictures cropped, titles and rights holders in the [credits](#credits).</sub>

## The DLSS 5 model

Linux only, on an NVIDIA RTX 40 or newer. There is no DLSS 5 on macOS.

The network keeps the size of the picture: it reworks light and detail, and the upscaler enlarges it. It was trained for games, so on video it can alter faces and colours; the intensity and the colour preservation are there to hold it back.

Silmaril runs the network with an open source Vulkan engine, [OpenDLSS-NR](https://github.com/maanHimself/OpenDLSS-NR), without Wine or Proton. What it learned, its weights, belongs to NVIDIA and only exists inside a Windows file, so you supply that file once and Silmaril reads the weights out of it.

The file is `nvngx_dlssnr.dll`, build 310.9.16. NVIDIA publishes it in [RTX Remix 1.6.1](https://github.com/NVIDIAGameWorks/rtx-remix/releases/tag/remix-1.6.1): download `rtx-remix-for-x64-games-release-remix-1.6.1.zip` (531 MB) and take the DLL out of it. Its use is up to NVIDIA's terms.

```sh
silmaril model import path/to/nvngx_dlssnr.dll
```

The DLL is never executed. **Silmaril ships no NVIDIA file.** It is an unofficial project, not affiliated with or endorsed by NVIDIA. More in [the model guide](docs/model.md).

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

All of them hold 60 fps, on the same card. Measured in a nested Hyprland with a virtual 4K screen.

## Compatibility

| | FSR 1, Anime4K, sharpening, colours | RTX Video | DLSS 5 |
| --- | --- | --- | --- |
| Linux x86_64, Hyprland | yes, developed on 0.57.2 | NVIDIA RTX | NVIDIA RTX 40 or newer |
| Linux x86_64, [other desktops](docs/desktops.md) | overlay on KDE, Sway, COSMIC and X11, in fullscreen or in a separate window elsewhere. Tried in test sessions only | NVIDIA RTX | NVIDIA RTX 40 or newer |
| macOS 14 or newer | builds in CI, never tried on a real Mac | no | no |
| Windows | [planned](#what-comes-next) | planned | planned |

The only NVIDIA card tried is an RTX 5070 Ti. Firefox is untested.

## What comes next

- **0.1.0**
  - More settings with wider ranges, and presets by use: YouTube, Twitch, films, sport, animation.
- **0.2**
  - Frame generation, for smoother motion.
  - Ready to use packages in each release, installed by opening them, with a step by step guide for each system.
  - Updates from the app, without a terminal.
- **0.2 or 0.3**
  - Windows.
- **Being studied**
  - Files: enhance a video or a picture and save the result.
  - Plugins: OBS for streams and webcams, and OpenFX for editors such as DaVinci Resolve.
  - Cloud gaming and remote play, which reach you as compressed video: the delay has to be measured first.

## How it works

```mermaid
flowchart LR
  window["Video window"] -->|capture| source["Back to the real<br>size of the video"]
  source --> neural["DLSS 5<br>(optional)"]
  neural --> upscale["Upscale: RTX Video,<br>FSR 1 or Anime4K"]
  upscale --> finish["Sharpening<br>and colours"]
  finish --> overlay["Overlay above<br>the window"]
```

This is the default order, and you can change it. Your video never leaves your computer. On its own, the panel only asks GitHub for the number of the latest version, once a day at most, and `silmaril set check-updates off` [turns that off](docs/usage.md#new-versions). The [architecture](docs/architecture.md) page has the details.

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
- [Anime4K](https://github.com/bloc97/Anime4K) by bloc97, under MIT.
- The FXAA of [three.js](https://github.com/mrdoob/three.js), by Jasper Flick and Dave Hoskins, under MIT.
- Colours after [OpenColorIO](https://github.com/AcademySoftwareFoundation/OpenColorIO), under BSD-3-Clause, and [SweetFX](https://github.com/CeeJayDK/SweetFX) by CeeJay.dk, under MIT.
- The debanding of [ReShade](https://github.com/crosire/reshade-shaders) by Niklas Haas and JPulowski, and the noise of [webgl-noise](https://github.com/stegu/webgl-noise), under MIT.
- *The Lord of the Rings: The Fellowship of the Ring* and *The Two Towers*, © New Line Productions.
- *Blade Runner 2049*, © 2017 Alcon Entertainment, LLC.
- *Star Wars: The Phantom Menace*, © Lucasfilm Ltd.
- *Rocky*, © 1976 Metro-Goldwyn-Mayer Studios Inc.
- *2001: A Space Odyssey*, © 1968 Turner Entertainment Co.

The before and after pictures are cropped frames of these films. They are not covered by the MIT license, the films are not affiliated with this project, and a picture is removed on request of its rights holder.

The full list is in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## License

[MIT](LICENSE). DLSS and RTX are trademarks of NVIDIA Corporation.

<sub>Why the name: the Silmarils are the 3 jewels in which Fëanor locked the light of the Two Trees. This one tries to give some light back to your videos. Its siblings are [Fëanor](https://github.com/axelhamil/feanor) and [Lambë](https://github.com/axelhamil/lambe).</sub>
