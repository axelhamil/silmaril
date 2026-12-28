#!/usr/bin/env bash
# Points the Homebrew formula and the AUR package at a published release.
set -euo pipefail

version=${1:?usage: update-packages.sh <version> <SHA256SUMS>}
version=${version#v}
sums=${2:?usage: update-packages.sh <version> <SHA256SUMS>}
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)

sum_of() {
  local sum
  sum=$(awk -v name="$1" '$2 == name { print $1 }' "$sums")
  [[ $sum =~ ^[0-9a-f]{64}$ ]] || {
    echo "no checksum for $1 in $sums" >&2
    exit 1
  }
  echo "$sum"
}

[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || {
  echo "not a release version: $version" >&2
  exit 1
}
linux=$(sum_of silmaril-linux-x86_64.tar.gz)
macos=$(sum_of silmaril-macos-universal.tar.gz)

formula=$root/Formula/silmaril.rb
sed -i -E \
  -e "s/^  version \".*\"/  version \"$version\"/" \
  -e "s#/download/v[^/]+/#/download/v$version/#" \
  -e "/silmaril-macos-universal/,/sha256/s/sha256 \".*\"/sha256 \"$macos\"/" \
  -e "/silmaril-linux-x86_64/,/sha256/s/sha256 \".*\"/sha256 \"$linux\"/" \
  "$formula"

aur=$root/packaging/aur/silmaril-bin
previous=$(sed -n 's/^pkgver=//p' "$aur/PKGBUILD")
sed -i -E \
  -e "s/^pkgver=.*/pkgver=$version/" \
  -e "s/^pkgrel=.*/pkgrel=1/" \
  -e "s/^sha256sums=.*/sha256sums=('$linux')/" \
  "$aur/PKGBUILD"
sed -i -E \
  -e "s/${previous//./\\.}/$version/g" \
  -e "s/^(\tpkgrel = ).*/\11/" \
  -e "s/^(\tsha256sums = ).*/\1$linux/" \
  "$aur/.SRCINFO"
