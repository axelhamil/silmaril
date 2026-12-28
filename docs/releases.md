# Releases

No release has been published yet. This page says how one is made.

## Branches

- Work lands on `develop` through pull requests from `feat/`, `fix/`, `refactor/`, `chore/` and `docs/` branches.
- `main` holds the latest release. `sync-develop` merges it back into `develop` after each push to `main`.

## The flow

1. [release-please](https://github.com/googleapis/release-please) keeps a release pull request open. It bumps the version in `Cargo.toml`, `Cargo.lock` and `.release-please-manifest.json`, and writes `CHANGELOG.md` from the Conventional Commits.
2. Merging it tags the release and publishes it on GitHub, with 2 builds and their `SHA256SUMS`: `silmaril-linux-x86_64.tar.gz` and `silmaril-macos-universal.tar.gz`.
3. `tooling/ci/update-packages.sh` points the Homebrew formula and the AUR package at it.

`install.sh` takes the latest release, checks its SHA-256 and installs it for the current user, without sudo. `install.sh --uninstall` removes it and keeps the settings and the imported models.

Never set a version, edit `CHANGELOG.md` or create a tag by hand.

## What each commit releases

| Commit | While in `0.x` |
| --- | --- |
| breaking (`!` or a `BREAKING CHANGE:` footer, which must say how to migrate) | bumps the minor |
| `feat`, `fix` | bump the patch |
| `chore`, `ci`, `refactor`, `test` | stay out of the release notes |

The first release is `0.1.0`.
