# Silmaril

Enhances the video playing in a window and shows it in a click-through overlay above it. Video only, no games. [docs/architecture.md](docs/architecture.md) has the frame path, [CONTRIBUTING.md](CONTRIBUTING.md) the rules of a pull request.

## Licences

- No NVIDIA DLL, no extracted weights, no link to copies of them: not in a commit, fixture, log, issue or PR. A link to NVIDIA's own servers is fine: the docs name the release that holds the DLSS 5 file, and `crates/vsr/src/package.rs` the RTX Video package, which the user installs after agreeing to the licence. Test models stay outside the repo. The history is checked, so a file added then deleted still fails; so do weight extensions such as `.bin` or `.npy`, `MZ` binaries and any file over 2 MB.
- DLSS 5 Manager, NeuralScreen and NeuralScreen-Linux: ideas only, never their code.
- Other code must be MIT compatible, with its notice in `THIRD_PARTY_NOTICES.md`.

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
tooling/ci/check-forbidden-files.sh
```

- Keep `--workspace`: `default-members` is `crates/silmaril` alone.
- CI also runs on macOS and on runners without a GPU, plus `cargo deny`, `nix flake check`, shellcheck, actionlint, zizmor and commitlint (commits and PR title).
- Hooks are opt in: `git config core.hooksPath .githooks`.

## Branches and releases

- Branch from `develop`, PR to `develop`. `main` is never a PR target.
- release-please keeps its release PR on `develop`. Merging it tags, fast-forwards `main`, builds, then commits the package checksums on `main`; `sync-develop` merges that back. Without the merge back the next fast-forward is refused.
- Never edit by hand: the version, `CHANGELOG.md`, tags, the checksums in `Formula/` and `packaging/aur/silmaril-bin`.
- A new crate is named `silmaril-*`: release-please only bumps those in `Cargo.lock`, and `--locked` then fails.

## Code

- Each crate's `lib.rs` is its public contract.
- Silmaril orchestrates, it does not invent image processing. Before writing an algorithm or a shader, look for the brick that already does it: NVIDIA (driver, hardware, network), AMD FidelityFX, an MIT compatible library. Plug it in behind its port, in the crate that owns the job.
- Home made processing needs a reason written in the commit: no usable brick, or a measured gain. It stays replaceable behind the same port, and goes away when a brick does as well.
- The workspace builds on Linux and macOS: the neural engine and RTX Video are Linux only, behind stubs, so callers need no `cfg`.
- Docs follow the code in the same PR, in English and French where the page has both.
- No em dash or en dash anywhere.
