#!/usr/bin/env bash
# Installs the pinned cargo-about, which gathers the licences of the Rust crates for the packages.
set -euo pipefail

version=0.9.3

case $(uname -sm) in
  "Linux x86_64")
    target=x86_64-unknown-linux-musl
    sum=3ad1e94ea1e63d69d1961f4fb15ccbbe9575d906111f96d2cb4dce6df48f71b4
    ;;
  "Darwin arm64")
    target=aarch64-apple-darwin
    sum=45520df8680978a6e7c4023ace0e3f311c73efc208cd68e5a7f4ed4822fa0349
    ;;
  *)
    echo "no pinned cargo-about for $(uname -sm)" >&2
    exit 1
    ;;
esac

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
name=cargo-about-$version-$target

curl -fsSL --retry 3 --output "$work/$name.tar.gz" \
  "https://github.com/EmbarkStudios/cargo-about/releases/download/$version/$name.tar.gz"
if command -v sha256sum >/dev/null; then
  echo "$sum  $work/$name.tar.gz" | sha256sum --check --quiet
else
  echo "$sum  $work/$name.tar.gz" | shasum -a 256 --check --quiet
fi
tar -xzf "$work/$name.tar.gz" -C "$work"
mkdir -p "$HOME/.cargo/bin"
install -m755 "$work/$name/cargo-about" "$HOME/.cargo/bin/cargo-about"
