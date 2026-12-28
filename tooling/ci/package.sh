#!/usr/bin/env bash
# Puts a release build in dist/silmaril-<platform>.tar.gz.
set -euo pipefail

platform=${1:?usage: package.sh <linux-x86_64|macos-universal> <binary>}
binary=${2:?usage: package.sh <linux-x86_64|macos-universal> <binary>}
name=silmaril-$platform

mkdir -p dist
tree=$(mktemp -d)
trap 'rm -rf "$tree"' EXIT

# The licences cover both systems, so they need the crates of both.
cargo fetch --locked

case $platform in
  linux-*) packaging/linux/install-files.sh "$binary" "$tree/$name" ;;
  macos-*)
    packaging/macos/bundle.sh "$binary" "$tree/$name"
    # Ad hoc: it needs no Apple account, and Apple silicon refuses to run unsigned code.
    codesign --force --sign - "$tree/$name/Silmaril.app"
    codesign --verify --strict "$tree/$name/Silmaril.app"
    ;;
  *)
    echo "unknown platform: $platform" >&2
    exit 1
    ;;
esac

tar -C "$tree" -czf "dist/$name.tar.gz" "$name"
echo "dist/$name.tar.gz"
