#!/usr/bin/env bash
# Runs install.sh against dist/ served as a release, in a throwaway home: install, update, bad checksum, uninstall.
set -euo pipefail

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export HOME=$work/home
mkdir -p "$HOME" "$work/releases/latest/download"
export SILMARIL_RELEASES=file://$work/releases
assets=$work/releases/latest/download

fail() {
  echo "test-install: $*" >&2
  exit 1
}

cp dist/silmaril-*.tar.gz "$assets/"
tooling/ci/checksums.sh "$assets"

./install.sh
[ -x "$HOME/.local/bin/silmaril" ] || fail "the binary is missing"
"$HOME/.local/bin/silmaril" --version
for notice in RUST-CRATES.txt geist-OFL.txt lucide-LICENSE.txt; do
  [ -n "$(find "$HOME" -name "$notice" -size +0)" ] || fail "$notice is missing"
done
if [ "$(uname -s)" = Linux ]; then
  grep -qxF "Exec=\"$HOME/.local/bin/silmaril\"" "$HOME/.local/share/applications/silmaril.desktop" ||
    fail "the launcher does not point at the binary"
fi

./install.sh

before=$(cksum <"$HOME/.local/bin/silmaril")
for archive in "$assets"/*.tar.gz; do printf 'tampered' >>"$archive"; done
if ./install.sh; then fail "a tampered archive was accepted"; fi
[ "$before" = "$(cksum <"$HOME/.local/bin/silmaril")" ] || fail "a refused archive changed the installed binary"

./install.sh --uninstall
left=$(find "$HOME" \( -type f -o -type l \) ! -name '*.cache')
[ -z "$left" ] || fail "left behind: $left"

echo "test-install: ok"
