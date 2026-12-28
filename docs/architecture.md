# Architecture

One Cargo workspace, 7 crates: the program in `apps`, what it is made of in `modules`, what they share in `packages`. The public API of each crate, in its `lib.rs`, is the contract between them.

| Crate | Role | Knows about |
| --- | --- | --- |
| `silmaril` | the program: command line, control panel, the overlay loop | all the others |
| `silmaril-platform` | finding a window, capturing it, showing an overlay that lets input through; one implementation per system | `wgpu` |
| `silmaril-render` | the GPU and the image pipeline, in WGSL | `silmaril-neural`, `silmaril-vsr`, `silmaril-settings` |
| `silmaril-neural` | the DLSS 5 network, and reading it out of the user's file | `silmaril-settings`, `silmaril-kit`, vendored C++ |
| `silmaril-vsr` | NVIDIA RTX Video, loaded at run time from the package the user installed, and installing it | `silmaril-kit` |
| `silmaril-settings` | every setting, its default, its range and its words, the presets, and the files that keep them | `silmaril-kit` |
| `silmaril-kit` | what several crates share and that knows nothing of Silmaril: replacing a file in one step, the HTTP client, telling a fact to whoever listens | nothing |

A module that changes something ends on a fact, such as `SettingsChanged` or `ModelImported`, and does not know who listens. The program reacts to it in `apps/silmaril/src/application/event_handlers/`: that is how a running overlay follows a setting, or opens its engines again.

## The path of a frame

1. **Capture.** The platform hands a texture of the target window, valid during the call only. Frames that arrive while one is being processed are dropped, never queued: latency does not pile up.
2. **Back to the source size.** An area average brings the picture to `source-height`, never above the capture. When it is `auto` or `auto-1080`, `domain/video_height/` decides from two witnesses: the sizes of the buffers the browser shares (`platform`), and how well 96 rows of the capture fit an enlargement from each size (`render/src/domain/picture_rows.rs`). The network and FSR both want the real pixels of the video, not those the browser enlarged.
3. **The blocks**, in the order of the `order` setting. By default:
   - **Edge smoothing** (FXAA), optional.
   - **Restore lines**: Restore CNN S of Anime4K, a small network made for animation, on by default.
   - **Neural pass**, optional: the network runs at `neural.size-limit` times `neural.work-scale`: the size of the picture it gets, or 1080 lines when it has more. What it changed is enlarged and applied to the full picture, shaped by the `change` settings, and blended by `neural.intensity` and `neural.keep-colors`. Its detail would shimmer on its own, so `neural.stability-method` steadies it along the motion of the picture: either what it changed goes through temporal antialiasing before the blend (`neural.stability`), or the network is given its previous result, as in the runtime of NVIDIA, and a detected cut empties that past. The optical flow hardware of the GPU finds that motion, while the network runs for the antialiasing, before it otherwise.
   - **Debanding**, optional.
   - **Upscale** to `output-size`, never above the overlay, with EASU, the upscaler of FSR 1, RTX Video, Anime4K, or bilinear. RTX Video also runs when the size does not change, to remove artifacts. The blocks before it work at the size of the source, those after it at the size of the output.
   - **RCAS sharpening**, then **colours**: the simple ones, then local contrast (a guided filter at a quarter of the size), then one pass for everything else, curves, colour mixer, wheels and `.cube` look included.
4. **Present**, in a single draw: stretch to the overlay, letterbox, grain, comparison and statistics. Sharpening and colours are done in that draw when nothing comes after them, which saves their passes; sharpening only when the picture is not stretched.

`Order`, in `silmaril-settings`, is always a complete order: a file with a missing, repeated or unknown name is repaired as it loads. `domain/plan.rs`, in `silmaril-render`, turns it into passes. What is said of an order that looks worse or costs more is in `domain/chain/advice.rs`, in `silmaril-settings`, and forbids nothing.

A pass whose setting is neutral is not recorded at all.

## The neural engine

`modules/neural/vendor/opendlss-nr` is the C++ of [OpenDLSS-NR](https://github.com/maanHimself/OpenDLSS-NR), under MIT. It adopts the Vulkan device that wgpu renders with, so the picture goes through shared buffers and never back to the CPU. It exists on Linux only: elsewhere the crate compiles, and says that the pass is unavailable.

- The device is created with the extensions and features of the engine, all or nothing. If the GPU lacks one, an ordinary device is opened and the rest of the pipeline runs without the network.
- Loading a network takes seconds. It never happens inside a frame.
- The DLL is parsed as data by `silmaril_neural::model::import`, which writes the networks in the data folder of the user. Nothing loads or runs it.

## RTX Video

`silmaril-vsr` opens the libraries of NVIDIA's Video Effects package at run time: nothing links to them, and no file of the package is in the repository or the releases. The picture goes through two Vulkan buffers that CUDA maps, never back to the CPU.

- `silmaril rtx-video install` downloads the package from NVIDIA, once the user agrees to its licence, and checks its SHA-256.
- Loading the effect happens on another thread. FSR 1 upscales meanwhile, and whenever RTX Video cannot run.
- wgpu knows nothing of CUDA: the frame is submitted and waited for before the effect runs, and a barrier guards its output.

## Anime4K

The two networks of [Anime4K](https://github.com/bloc97/Anime4K) are ordinary WGSL draws, on any GPU of wgpu. `tooling/anime4k/convert.py` writes their shaders, weights included, from the mpv shaders of a pinned commit whose SHA-256 it checks.

- The upscaler always doubles the picture. The result is then resampled to the size of the output, by area average down or bilinear up.
- FSR 1 stands in while the shaders compile on another thread, when the picture grows by 1.2 times or less, when twice its size exceeds what the GPU allows, or when the GPU cannot read 14 pictures and write 3 in one draw.
- Its layers keep 14 pictures at the size of the source: about 230 MB at 1080p.

## Capture and overlay on Linux

`modules/platform/src/infrastructure/linux/contracts.rs` separates finding the window, capturing it and showing the result. The desktop decides which adapters serve them; [Linux desktops](desktops.md) lists the outcome. Without a way to draw above another window, the ScreenCast portal and PipeWire give the images, and an ordinary window shows the result.

On X11, the overlay is a window that the window manager ignores, kept right above the target. XComposite keeps the picture of the target apart, so the overlay is never in it.

On Wayland, where it can be, the overlay is a layer above the window. Two facts measured on Hyprland 0.57.2 shape the design:

- A window hidden under a fully opaque overlay goes on playing at full rate, and its capture does not contain the overlay.
- The compositor copies the window at every refresh, changed or not. Showing a new picture triggers one more capture of the same frame, so identical frames are dropped on the GPU before they reach the pipeline.

## Capture and overlay on macOS

ScreenCaptureKit gives the frames of one window, shared with Metal without a copy. The overlay is a transparent window that ignores the mouse and follows the target. It hides when another window covers the target. None of this has been run on a real Mac yet.
