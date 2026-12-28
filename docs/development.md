# Development

[CONTRIBUTING.md](../CONTRIBUTING.md) has the rules of a pull request, [architecture.md](architecture.md) says how the pieces fit.

## Build

You need Rust 1.95 or newer. On macOS, the Xcode command line tools are enough. On Linux, add a C++ compiler for the neural engine, and:

| System | Packages |
| --- | --- |
| Debian, Ubuntu | `build-essential pkg-config libegl-dev libgbm-dev libwayland-dev libxkbcommon-dev` |
| Arch | `base-devel libglvnd libxkbcommon vulkan-icd-loader wayland` |
| Nix | `nix develop` brings everything |

```sh
git clone https://github.com/axelhamil/silmaril && cd silmaril
git switch develop
cargo build --release   # target/release/silmaril
```

The shaders and kernels of the engine are vendored already generated: no Vulkan SDK is needed.

## Checks

| Command | What it does |
| --- | --- |
| `cargo fmt --all --check` | formatting |
| `cargo clippy --workspace --all-targets -- -D warnings` | lints; `unwrap` and an `unsafe` block without its `SAFETY` comment are errors |
| `cargo test --workspace` | tests |
| `tooling/ci/check-forbidden-files.sh` | no NVIDIA library, Windows binary or weights anywhere in the history |

## Working on the neural pass

You need an NVIDIA RTX 40 or newer, Linux, and [your own model](model.md). Keep the DLL and what is extracted from it outside the repository: a file committed then deleted is still published, and the check above fails on it.

## Working on RTX Video

Install the package with `silmaril rtx-video install`, then give its folder to the example that renders a still picture:

```sh
cargo run --release -p silmaril-render --example render -- in.png out.png 3840x2160 \
  --rtx-video ~/.local/share/silmaril/rtx-video --settings '{"upscaler":"rtx-video"}'
```

NVIDIA's licence forbids passing the package on and publishing measurements of it: keep both out of commits, issues and pull requests.

## Working on Anime4K

Never edit `modules/render/src/infrastructure/wgpu/shaders/anime4k`: change `tooling/anime4k/convert.py` and run it. `--check` says whether the shaders are what it writes.

```sh
python3 -I tooling/anime4k/convert.py --check
```

## Validation

`WGPU_VALIDATION=1` turns on the Vulkan validation of wgpu.

## Packaging

`packaging/` holds the icon, the launcher, the macOS bundle and the Nix and AUR packages, `Formula/` the Homebrew one, and `install.sh` installs a release. [releases.md](releases.md) says how they are published.
