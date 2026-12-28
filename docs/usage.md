# Using Silmaril

[Français](usage.fr.md)

## Commands

| Command | What it does |
| --- | --- |
| `silmaril` | opens the control panel |
| `silmaril start [--window <text>]` | enhances a window, until `stop` or until it closes |
| `silmaril stop` | stops the overlay |
| `silmaril toggle [--window <text>]` | stops the overlay, or starts it when none runs |
| `silmaril compare` | shows the original next to the result, or stops showing it |
| `silmaril set <setting> <value>` | changes a setting, now and for the next time. `toggle` turns one that is `on` or `off` the other way |
| `silmaril preset <name>`, `next`, `previous` | applies a preset, or goes to the one beside it |
| `silmaril screenshot [<file>]` | saves what the overlay shows as a new PNG file, in `Silmaril` in your Pictures folder unless you name one, and prints where |
| `silmaril windows` | lists the windows that can be enhanced, `*` marks the focused one |
| `silmaril model import <dll>`, `silmaril model status` | imports [the DLSS 5 model](model.md), or says what is imported |
| `silmaril rtx-video install`, `remove`, `status` | downloads [RTX Video](rtx-video.md) from NVIDIA once you agree to its licence, deletes it, or says whether it is there |
| `silmaril doctor` | says what works on this machine and what is missing |

`<text>` is part of the title or of the application name, `<name>` a preset (`silmaril preset "old cgi"`). Without `<text>`, the focused window is taken: from a terminal, that is the terminal, so name the window there and keep the short form for key bindings.

There is one overlay at a time: starting again replaces it. The effect stays on while you work in another window. The overlay only turns transparent when its window is covered, even partly, or is not on screen. On other Wayland compositors than Hyprland (none tried), the overlay needs a fullscreen window, and turns transparent when another window of that screen takes the focus.

### Key bindings

In `hyprland.lua`:

```lua
hl.bind("SUPER + F9", hl.dsp.exec_cmd("silmaril toggle"))
hl.bind("SUPER + F10", hl.dsp.exec_cmd("silmaril compare"))
hl.bind("SUPER + F11", hl.dsp.exec_cmd("silmaril preset next"))
hl.bind("SUPER + F12", hl.dsp.exec_cmd("silmaril set neural.enabled toggle"))
hl.bind("SUPER + F8", hl.dsp.exec_cmd("silmaril screenshot"))
```

With the older `hyprland.conf`:

```ini
bind = SUPER, F9, exec, silmaril toggle
bind = SUPER, F10, exec, silmaril compare
```

On another compositor or on macOS, bind these commands in the system settings. **Keyboard shortcuts**, at the bottom of the panel, writes the 5 lines with the keys you type and copies them. Silmaril listens to no key and never touches the settings of your desktop: a line works once you put it there.

## Control panel

A window at least 860 px wide shows 2 columns, the steps on the right. A narrower one stacks everything.

1. Play a video in a window, then open Silmaril. It picks a window; choose another one in the list at the top, or press **Look again** when none is found. **A better picture in 3 steps** guides you, until you close it or a video is enhanced once.
2. Press **Start**. That is the only on and off: **Stop** gives the original back.
3. Under **Presets**, pick the one that matches the video. Each says what it is best for and what it costs.

The status card says what happens now: **Off**, **Starting**, **On** or **Waiting** (the video is covered or off screen). Its **DLSS 5** line says why the network is not running and offers the fix: **Import**, **Turn on** or **Try again**. While the effect runs, the card shows the time of a frame against the time it may take, at your frame limit, or else at 60 fps. Over it, frames are skipped. **Result**, **Before and after** and **Original** choose what you look at; **Before and after** adds the **Split position**. **Save a picture** keeps what you see, comparison and figures included.

**Fine tuning** is optional. Its 9 steps follow the picture, from top to bottom: source, denoise, restore lines, DLSS 5, deband, upscale, sharpness, color, output. A filled number means that the step is on. Each says what it costs and how many settings you changed; **Open all** and **Close all** unfold them. While the effect runs, each step shows its own time; `in Output` means that the last pass does it on the way. The search also finds a setting by what you see, such as `stripes` or `skin`.

- Drag a step by its handle to change when it runs. The up and down arrows do the same once the handle has the focus, and so do the 2 arrow buttons in an open step. Source stays first and output last. A line under a step warns of an order that looks worse or costs more; **Reset order** goes back to the default one.
- Point at anything, or reach it with Tab, to read what it does, what more and less of it look like, its cost, and its default and recommended values. A disabled control says why.
- A bar on the left marks a setting that is not at its default. The arrow beside it resets it, and each step has its own reset.
- `Ctrl Z` or the arrow at the top takes the last change back. `Ctrl F` goes to the search. On macOS, it is `Cmd`.
- When you change a preset, the panel names what changed. **Go back** drops the changes. **Update** saves them in a preset of yours.
- **Save preset** keeps the current settings under a name. Your own presets can be renamed and deleted.

## Settings

Change them in the control panel, on the command line or in the settings file. The command line and the file use the names below. A number out of range is brought back to the nearest accepted value. In the file, words go between quotes, `source-height = "none"`, and `on` and `off` are written `true` and `false`.

### Video

| Setting | Values | Default | What it does |
| --- | --- | --- | --- |
| `enabled` | `on`, `off` | `on` | `off` shows the capture untouched |
| `source-height` | `auto`, `auto-1080`, `none`, 144 to 4320 | `auto` | Height the picture is brought down to first, the real height of the video. `auto` [finds it](#the-height-of-the-video); `auto-1080` too, but never goes below 1080. `none` keeps the capture as it is |
| `source-range` | `full`, `limited` | `full` | `limited` stretches a video whose black is at 16 and white at 235, which some players show grey and pale |
| `upscaler` | `fsr`, `anime4k`, `bilinear`, `rtx-video` | `rtx-video` | [`rtx-video`](rtx-video.md) needs NVIDIA's package: without it, `fsr` stands in. `anime4k` is for animation and text, on any graphics card; `fsr` stands in when the video grows by 1.2 times or less. `bilinear` is there to compare |
| `rtx-video-quality` | `auto`, `low`, `medium`, `high`, `ultra` | `auto` | Network of RTX Video. `auto` is [`high`, or `medium` to clean a 4K video on a 4K screen](rtx-video.md#quality) |
| `output-size` | `screen`, `2160`, `1440`, `1080` | `screen` | Lines of the picture once enlarged, on its short side, never above the screen. The steps after the upscale work at that size, and the last pass stretches it to the window |
| `order` | `denoise`, `restore`, `neural`, `deband`, `upscale`, `sharpness`, `color` | in that order | Order of the steps. `silmaril set order denoise,deband,upscale,neural` runs DLSS 5 after the upscale. A name left out goes back after the one it follows by default. In the file, it is a list: `order = ["upscale", "neural"]` |
| `frame-limit` | `none`, 10 to 480 | `none` | Frames processed per second at most |
| `graphics-card` | `none`, a name | `none` | Graphics card that does the work, by its name or a part of it. `none` takes the fastest. It is read when the overlay starts; the panel starts it again for you. Only tried on a computer with one card |

#### The height of the video

With `auto`, Silmaril follows the quality of the player, within about 2 seconds of a change, and the panel shows the height found. The video must fill the window. While it is not sure, it keeps the last height found, or 1080.

It never guesses a height the picture contradicts. It finds none, and works at 1080, for a video smaller than the window, and often for a soft or dark one that the graphics card decodes, or while another tab plays a video. It cannot tell a 4K video on a 4K screen either in these last two cases. Set the number yourself then.

To find it, Silmaril looks at a few rows of the captured picture, about once a second and more often while a change settles. On Linux with Hyprland, for a browser based on Chromium, it also reads the **sizes** of the memory blocks the browser shares to show videos, at most once a second. To know where to look, it goes through the list of processes to see which one started which. It then checks the command line of those the program of the window started, only for the word that marks the one that draws. It never reads what is in the blocks nor which page is open. It keeps no trace of this and sends nothing. A number or `none` turns all of it off.

### Neural

These need [the model](model.md).

| Setting | Values | Default | What it does |
| --- | --- | --- | --- |
| `neural.enabled` | `on`, `off` | `on` | Runs the network |
| `neural.network` | `small`, `full` | `small` | `full` has a stronger effect and takes about 1.7 times as long |
| `neural.style` | `standard`, `bold`, `cool` | `standard` | Which of the 3 looks the network learned. `bold` has more contrast and warmer faces, `cool` has deeper shadows. Both go far from the original |
| `neural.intensity` | 0 to 5 | 0.7 | Blend towards the picture of the network. Above 1, what the network changed is multiplied; above 2, faces turn hard |
| `neural.keep-colors` | 0 to 1 | 1 | How much of the hue and saturation of the source is kept |
| `neural.stability` | 0 to 1 | 0.8 | Averages what the network changes over time, so that detail stops shimmering. 0 turns it off. Uses the optical flow hardware of the card |
| `neural.motion` | `off`, `fast`, `balanced`, `precise` | `balanced` | How carefully `neural.stability` looks for where things went. `off` only steadies what does not move |
| `neural.passes` | 1 to 6 | 1 | Runs the network again on its own result; each pass costs as much as the first |
| `neural.size-limit` | `auto`, `source` | `auto` | Size the network works at. `auto` is the source up to 1080 lines, and 1080 lines above. `source` has no limit: almost 4 times slower on a 4K video, or after an upscale to 4K. The picture itself is never reduced |
| `neural.work-scale` | 0.1 to 1 | 1 | Share of the size limit. Lower is faster. NVIDIA stays between 0.5 and 1 |
| `neural.light` | -1 to 2 | 1 | Conditioning of the network: light |
| `neural.texture` | 0 to 2 | 1 | Conditioning of the network: detail. Above 1, it often gets softer again |
| `neural.skin-texture` | -1 to 2.5 | -1 | Conditioning of the network: detail on skin. 0 gives smoother faces, below 0 skin follows `neural.texture` |

### The change of DLSS 5

What the network changed, its picture minus the source, can be shaped before it is put back. By default, nothing is. The first 11 are factors: at 0 the source keeps that part, at 1 the network has it, above 1 it is amplified. `change.chroma`, `change.hue`, `change.max-color` and `change.neutral-tint` only show when `neural.keep-colors` is below 1, which otherwise puts the colours of the source back.

| Setting | Values | Default | What it does |
| --- | --- | --- | --- |
| `change.lighten` | 0 to 3.5 | 1 | What gets lighter |
| `change.darken` | 0 to 3.5 | 1 | What gets darker |
| `change.lightness` | 0 to 3.5 | 1 | Every change of light, on top of the two above |
| `change.chroma` | 0 to 3.5 | 1 | The change of saturation |
| `change.hue` | 0 to 4 | 1 | The change of hue. At 0, the hues of the source stay |
| `change.in-shadows` | 0 to 4 | 1 | The change in dark areas |
| `change.in-midtones` | 0 to 4 | 1 | The change in mid tones |
| `change.in-highlights` | 0 to 4 | 1 | The change in light areas |
| `change.broad` | 0 to 4 | 1 | The light of large areas |
| `change.medium` | 0 to 4 | 1 | Relief, between the two others |
| `change.fine` | 0 to 4 | 1 | Fine detail |
| `change.radius` | 1 to 4 | 2 | How large fine detail is, in pixels of the network |
| `change.automatic` | 0 to 1 | 0 | Holds the change back in blacks, whites and greys, and where the light jumps |
| `change.compression` | 0 to 1 | 0 | Holds back large changes of light more than small ones |
| `change.max-lighten` | 0 to 4 | 0 | The most a pixel may lighten, in stops. 0 is no limit |
| `change.max-darken` | 0 to 4 | 0 | The most a pixel may darken, in stops. 0 is no limit |
| `change.max-color` | 0 to 2 | 0 | The most the saturation may change. 0 is no limit |
| `change.neutral-tint` | 0 to 1 | 0 | Keeps greys grey |
| `change.dark-halo` | 0 to 1 | 0 | Removes the dark lines the change draws along edges |
| `change.bright-halo` | 0 to 1 | 0 | Removes the bright lines along edges |
| `change.dark-scenes` | 0 to 1 | 0 | Strengthens the change in dark scenes: up to double at 1, when the average light is under 10 % |

With an intensity above 1, `change.automatic` or `change.compression` keep faces believable.

`repeat.custom on` gives the passes after the first one settings of their own, with the values of those of the first: `repeat.pass-style`, `repeat.pass-light`, `repeat.pass-texture` and `repeat.pass-skin-texture`.

### Detail

At 0 or `off`, a pass does not run.

| Setting | Values | Default | What it does |
| --- | --- | --- | --- |
| `detail.sharpness` | 0 to 2 | 0.6 | Sharpens the picture (RCAS) |
| `detail.sharpness-limit` | 0 to 1 | 0 | Keeps the sharpening within the lights around each pixel, so that it draws no outline |
| `detail.denoise` | 0 to 2 | 0 | Removes compression noise |
| `detail.low-light` | 0 to 2 | 0 | Removes more noise, in dark areas only |
| `detail.color-noise` | 0 to 2 | 0 | Removes the stains of colour left by compression, and keeps the detail of the light |
| `detail.edge-smoothing` | 0 to 1 | 0 | Smooths the stairs of slanted lines, as in games (FXAA) |
| `detail.edge-threshold` | 0.02 to 0.3 | 0.12 | How contrasted a line must be to be smoothed |
| `detail.restore` | `on`, `off` | `off` | Firms up the soft lines of cartoons and anime, such as 720p shown larger. It harms a sharp video, and loses detail before `anime4k` |
| `detail.deband` | 0 to 2 | 0 | Hides the bands in flat gradients |
| `detail.deband-range` | 0.25 to 4 | 1 | How far around the bands are looked for |
| `detail.grain` | 0 to 2 | 0 | Adds film grain |
| `detail.grain-size` | 0.5 to 4 | 1 | Size of the grain |
| `detail.grain-color` | 0 to 1 | 0 | 0 is a grain of light alone, 1 a grain of colour |
| `detail.vignette` | -1 to 1 | 0 | Darkens the corners, or lightens them below 0 |

### Colour

Neutral at 0. `color.brightness` and `color.warmth` go from -2 to 2, `color.contrast` from -1 to 1, `color.saturation`, `color.vibrance` (dull colours only) and `color.shadows` (lifts or crushes them) from -1 to 2. `color.brightness` is a gamma: black and white stay where they are.

The settings below are finer, and all neutral by default. They work after the ones above, in this order: local contrast, light, colours, look.

| Setting | Values | Default | What it does |
| --- | --- | --- | --- |
| `local.clarity`, `local.fine-contrast` | -1 to 2 | 0 | Contrast of shapes, or of cloth, hair and stone, against what is around them |
| `local.dehaze` | -1 to 1 | 0 | Takes the veil of haze away, or adds one |
| `tone.exposure` | -5 to 5 | 0 | In stops |
| `tone.highlights`, `tone.whites`, `tone.blacks` | -1 to 1 | 0 | The light areas, the very lightest, the very darkest |
| `tone.black-point`, `tone.white-point` | 0 to 0.45 | 0 | What is this close to black, or to white, becomes black, or white |
| `tone.range-shadows`, `-darks`, `-lights`, `-highlights` | -1 to 1 | 0 | The light in 4 ranges, split at `tone.split-low` (0.25), `tone.split-middle` (0.5) and `tone.split-high` (0.75) |
| `tone.tint` | -2 to 2 | 0 | Towards green, or magenta |
| `tone.hue` | -180 to 180 | 0 | Turns every hue, in degrees |
| `curves.luma`, `.all`, `.red`, `.green`, `.blue` | 2 to 16 points | `0 0, 1 1` | What comes out for what comes in. `luma` moves the light and keeps the saturation, `all` moves the 3 colours together |
| `mixer.<colour>-hue`, `-saturation`, `-light` | -1 to 1 | 0 | One colour alone: `red`, `orange`, `yellow`, `green`, `aqua`, `blue`, `purple`, `magenta` |
| `gray.enabled` | `on`, `off` | `off` | Black and white. `gray.<colour>`, from -1 to 1, sets how light each colour becomes |
| `wheels.<part>-hue`, `-saturation`, `-light` | 0 to 360, 0 to 1, -1 to 1 | 0 | A colour and a light for the `shadows`, the `midtones`, the `highlights` or everything (`global`) |
| `wheels.blending`, `wheels.balance` | 0 to 1, -1 to 1 | 0.5, 0 | How much these parts overlap, and which one holds more of the picture |
| `primaries.<primary>-hue`, `-saturation` | -1 to 1 | 0 | What `red`, `green` and `blue` are, in the whole picture. `primaries.shadow-tint` tints dark areas alone |
| `lut.file` | `none`, a full path | `none` | Look of a `.cube` file, 3D, up to 129 steps a side. A file that is not one is left out, and the panel says why |
| `lut.strength` | 0 to 1 | 1 | How much of the look is mixed in |
| `lut.input` | `srgb`, `cineon`, `pq` | `srgb` | How the file expects the picture: as on a screen, as a film scan, or in HDR |

A curve is written `silmaril set curves.luma "0 0, 0.25 0.18, 0.75 0.84, 1 1"`.

### View

| Setting | Values | Default | What it does |
| --- | --- | --- | --- |
| `compare.enabled` | `on`, `off` | `off` | Original on the left, result on the right |
| `compare.position` | 0 to 1 | 0.5 | Where the split is |
| `show-stats` | `on`, `off` | `off` | Frame rate and GPU time in a corner |

### Keys

`shortcuts.start`, `shortcuts.compare`, `shortcuts.next-preset`, `shortcuts.neural` and `shortcuts.screenshot` hold the keys the panel writes in [the lines to copy](#key-bindings), such as `SUPER + F9`, or `none`. They bind nothing by themselves.

## Presets

| Preset | For |
| --- | --- |
| Natural | the defaults |
| Sharp | more detail and a little more contrast |
| Cinema | the full network, held back to keep the light of the film, with grain, less banding and a warmer picture |
| Animation | cartoons and anime: little network, crisp lines, smooth flat areas |
| Old CGI | early 2000s effects: the full network at full strength and full sharpness, close to the [before and after pictures](../README.md#before-and-after) |
| Old video | low quality sources: noise and banding removed |
| Performance | the network at half its usual size: 540 lines, on a 4K video too |

These 7 all enlarge with `rtx-video`, or FSR 1 in its place, and put the steps back in the default order. They keep your frame limit, your output size, your RTX Video quality and your video height, except Old CGI, which raises a lower height to 1080, also one found by `auto`. Your own presets restore everything they were saved with, except `enabled`, `compare`, `show-stats`, `graphics-card` and the keys. Their names have at most 40 characters, case ignored; `next` and `previous` are taken by the command.

## Files

| | Linux | macOS |
| --- | --- | --- |
| Settings and presets | `~/.config/silmaril/settings.toml`, `presets.toml` | `~/Library/Application Support/silmaril/` |
| Imported networks | `~/.local/share/silmaril/models/` | same folder, `models/` |
| First steps already seen | `~/.local/state/silmaril/guide-done` | same folder, `guide-done` |
| RTX Video | `~/.local/share/silmaril/rtx-video/` | not available |
| Log of the overlay | `~/.local/state/silmaril/overlay.log` | same folder, `overlay.log` |

On Linux, `XDG_CONFIG_HOME`, `XDG_DATA_HOME` and `XDG_STATE_HOME` are followed when they hold an absolute path. `overlay.log` is written when the panel starts the overlay, and replaced each time; `silmaril start` in a terminal logs to the terminal.

A setting missing from the file takes its default. When `settings.toml` is not valid, `silmaril doctor` says where, and `set` and `start` stop with that error. The panel starts from the defaults, and its first change keeps your file as `settings.toml.invalid` (then `.invalid-2`, and so on) before writing a new one.
