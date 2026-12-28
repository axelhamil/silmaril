# Contributing

Thanks for helping improve Silmaril. Issues and pull requests are welcome in English or French.

- To try it first, follow the [README](README.md).
- [docs/architecture.md](docs/architecture.md) says how the pieces fit, [docs/README.md](docs/README.md) lists every page.

## Never publish an NVIDIA file

No DLL, no extracted weights, no link to copies of them: not in a commit, an issue, a pull request, a log or a fixture. CI checks the whole history, since a file added then deleted is still published. If it happens, say so at once in [a security advisory](https://github.com/axelhamil/silmaril/security/advisories/new).

Code taken from another project needs a licence compatible with MIT and a line in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Setup

Fork, clone your fork, then follow [docs/development.md](docs/development.md#build).

## Before a pull request

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
tooling/ci/check-forbidden-files.sh
```

Rules the review checks:

- **Short functions, no comment that paraphrases the code**, no `unwrap`, a `SAFETY` comment on every `unsafe` block.
- **Tests** on behaviour, where they catch a real regression. A fixed bug comes with the test that reproduces it.
- **A change to the picture** comes with a before and an after; a change to the speed with a measured figure, the GPU and the size. Never for RTX Video: NVIDIA's licence forbids publishing measurements of it.
- **What you tried it on**: system, compositor, GPU and driver. Reports from compositors other than Hyprland and from real Macs help a lot.
- **Docs** follow the code in the same pull request, in English and in French where the page has both. No em dash or en dash.

## Commit messages

[Conventional Commits](https://www.conventionalcommits.org/), with a lowercase subject: they write the changelog and pick the version. A breaking change (`!` or a `BREAKING CHANGE:` footer) must say how to migrate. Never set a version, edit `CHANGELOG.md` or create a tag by hand: see [docs/releases.md](docs/releases.md).

```text
feat(render): hide the banding of flat gradients
fix(platform): follow the window when it changes screen
```

## Pull requests

1. Branch from `develop` (`feat/`, `fix/`, `refactor/`, `chore/`, `docs/` plus a slug).
2. Run the commands above.
3. Open the pull request against `develop`. CI must be green.

By contributing, you agree that your contribution is licensed under the [MIT License](LICENSE).
