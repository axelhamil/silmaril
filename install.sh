#!/bin/sh
# Installs Silmaril for the current user, without sudo.
#
#   curl -fsSL https://raw.githubusercontent.com/axelhamil/silmaril/main/install.sh | sh
#   curl -fsSL https://raw.githubusercontent.com/axelhamil/silmaril/main/install.sh | sh -s -- --uninstall
set -eu

RELEASES=${SILMARIL_RELEASES:-https://github.com/axelhamil/silmaril/releases}
PREFIX=$HOME/.local
BIN=$PREFIX/bin/silmaril
DESKTOP=$PREFIX/share/applications/silmaril.desktop
ICON=$PREFIX/share/icons/hicolor/scalable/apps/silmaril.svg
LICENSES=$PREFIX/share/licenses/silmaril
MAC_APP=$HOME/Applications/Silmaril.app
work=

say() { printf '%s\n' "$*"; }

die() {
  printf 'silmaril: %s\n' "$*" >&2
  exit 1
}

usage() {
  say "Usage: install.sh [--version <x.y.z>] [--uninstall]"
}

detect_asset() {
  case "$(uname -s) $(uname -m)" in
    'Linux x86_64')
      check_linux
      asset=silmaril-linux-x86_64
      ;;
    'Darwin arm64' | 'Darwin x86_64') asset=silmaril-macos-universal ;;
    *) die "no build for $(uname -s) $(uname -m); build it from source with cargo" ;;
  esac
}

check_linux() {
  [ ! -e "${SILMARIL_NIXOS_MARKER:-/etc/NIXOS}" ] ||
    die "on NixOS, use the flake: nix profile install github:axelhamil/silmaril"
  [ -e /lib64/ld-linux-x86-64.so.2 ] ||
    die "this system has no glibc; build it from source with cargo"
}

fetch() {
  # A server that goes silent for 30 seconds counts as a failure.
  curl -fsSL --retry 3 --connect-timeout 30 --speed-limit 1 --speed-time 30 --output "$2" "$1" ||
    die "cannot download $1, check your connection and try again"
}

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d ' ' -f 1
  else
    shasum -a 256 "$1" | cut -d ' ' -f 1
  fi
}

verify() {
  expected=$(awk -v name="$asset.tar.gz" '$2 == name { print $1 }' "$work/SHA256SUMS")
  [ -n "$expected" ] || die "SHA256SUMS does not list $asset.tar.gz"
  actual=$(sha256_of "$work/$asset.tar.gz")
  [ "$expected" = "$actual" ] || die "wrong checksum for $asset.tar.gz: expected $expected, got $actual"
}

download() {
  if [ -n "$version" ]; then
    from=$RELEASES/download/v${version#v}
  else
    from=$RELEASES/latest/download
  fi

  say "Downloading $asset"
  fetch "$from/$asset.tar.gz" "$work/$asset.tar.gz"
  fetch "$from/SHA256SUMS" "$work/SHA256SUMS"
  verify
  tar -xzf "$work/$asset.tar.gz" -C "$work"
}

# Renaming over the old file works while the program runs, writing into it does not.
put() {
  mkdir -p "$(dirname "$2")"
  cp "$1" "$2.new"
  mv -f "$2.new" "$2"
}

install_linux() {
  tree=$work/$asset
  put "$tree/bin/silmaril" "$BIN"
  put "$tree/share/icons/hicolor/scalable/apps/silmaril.svg" "$ICON"

  # The session may not have ~/.local/bin in its PATH, so the launcher needs the full path.
  awk -v bin="$BIN" '/^Exec=/ { print "Exec=\"" bin "\""; next } { print }' \
    "$tree/share/applications/silmaril.desktop" >"$work/silmaril.desktop"
  put "$work/silmaril.desktop" "$DESKTOP"

  rm -rf "$LICENSES"
  mkdir -p "$(dirname "$LICENSES")"
  cp -R "$tree/share/licenses/silmaril" "$LICENSES"

  refresh_menu
  warn_missing_libraries
}

refresh_menu() {
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q "$PREFIX/share/applications" || true
  fi
}

warn_missing_libraries() {
  known=$(PATH="$PATH:/sbin:/usr/sbin" ldconfig -p 2>/dev/null) || return 0
  for library in libvulkan.so.1 libwayland-client.so.0 libxkbcommon.so.0 libEGL.so.1; do
    case $known in
      *"$library"*) ;;
      *) say "Warning: $library is missing, install it with your package manager." ;;
    esac
  done
}

install_macos() {
  mkdir -p "$(dirname "$MAC_APP")" "$(dirname "$BIN")"
  rm -rf "$MAC_APP"
  cp -R "$work/$asset/Silmaril.app" "$MAC_APP"
  ln -sf "$MAC_APP/Contents/MacOS/silmaril" "$BIN"
}

uninstall() {
  rm -f "$BIN" "$DESKTOP" "$ICON"
  rm -rf "$LICENSES"
  if [ "$(uname -s)" = Darwin ]; then
    rm -rf "$MAC_APP"
  else
    refresh_menu
  fi
  say "Silmaril is uninstalled. Your settings and imported models are kept."
}

hint_path() {
  case ":$PATH:" in
    *":$PREFIX/bin:"*) ;;
    *) say "Add $PREFIX/bin to your PATH to run silmaril from a terminal." ;;
  esac
}

main() {
  version=
  while [ $# -gt 0 ]; do
    case $1 in
      --uninstall)
        uninstall
        return
        ;;
      --version)
        [ $# -ge 2 ] || die "--version needs a value"
        version=$2
        shift
        ;;
      -h | --help)
        usage
        return
        ;;
      *)
        usage >&2
        die "unknown option: $1"
        ;;
    esac
    shift
  done

  detect_asset
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  trap 'exit 1' HUP INT TERM

  download
  case $asset in
    *macos*) install_macos ;;
    *) install_linux ;;
  esac

  say "Silmaril is installed: $BIN"
  hint_path
}

main "$@"
