# Packaging

| Where | What it needs |
| --- | --- |
| `../install.sh` | the archives of the latest release |
| `aur/silmaril-bin`, `../Formula` | the same archives, by version and checksum |
| `aur/silmaril-git`, `../flake.nix` | the sources |

`tooling/ci/publish.sh` writes the version and the checksums of `silmaril-bin` and of the formula after each release, in
a commit on `main` that `sync-develop` brings back into `develop`. Never edit them by hand.

Every package carries the licences of what is in the binary, gathered by `install-licenses.sh`. Those of the Rust crates
come from `cargo-about` at each build, as `licenses/about.toml` says: building a package needs it installed.

## Publishing on the AUR

Needs an AUR account with an SSH key. Both names were free on 2026-12-28. Wait for the first release before
`silmaril-bin`: until then its checksum is a placeholder.

```sh
git clone ssh://aur@aur.archlinux.org/silmaril-bin.git aur-silmaril-bin
cp packaging/aur/silmaril-bin/{PKGBUILD,.SRCINFO} aur-silmaril-bin/
cd aur-silmaril-bin
makepkg --cleanbuild --syncdeps
makepkg --printsrcinfo | diff - .SRCINFO
git add PKGBUILD .SRCINFO && git commit -m "silmaril-bin 0.1.0-1" && git push
```

Do the same after each release for `silmaril-bin`, and once for `silmaril-git`, whose version follows `develop`. After a
change to a PKGBUILD, regenerate its `.SRCINFO` with `makepkg --printsrcinfo > .SRCINFO`.

## Icon

`macos/silmaril.icns` comes from `silmaril.svg`: export it at 16, 32, 128, 256, 512 and 1024 pixels with `rsvg-convert`,
then join the files with `png2icns`.
