#!/usr/bin/env bash
# Lays a built binary out under a prefix. Shared by the release archive, the AUR and Nix.
set -euo pipefail

binary=${1:?usage: install-files.sh <binary> <prefix>}
prefix=${2:?usage: install-files.sh <binary> <prefix>}
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)

install -Dm755 "$binary" "$prefix/bin/silmaril"
install -Dm644 "$root/packaging/linux/silmaril.desktop" "$prefix/share/applications/silmaril.desktop"
install -Dm644 "$root/packaging/silmaril.svg" "$prefix/share/icons/hicolor/scalable/apps/silmaril.svg"
"$root/packaging/install-licenses.sh" "$prefix/share/licenses/silmaril"
