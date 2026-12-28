#!/usr/bin/env bash
# Builds Silmaril.app around a binary. A bundle gives macOS an identity to attach the Screen Recording permission to.
set -euo pipefail

binary=${1:?usage: bundle.sh <binary> <directory>}
app=${2:?usage: bundle.sh <binary> <directory>}/Silmaril.app
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
version=$("$root/packaging/version.sh")

mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m755 "$binary" "$app/Contents/MacOS/silmaril"
install -m644 "$root/packaging/macos/silmaril.icns" "$app/Contents/Resources/silmaril.icns"
sed "s/@VERSION@/$version/" "$root/packaging/macos/Info.plist" >"$app/Contents/Info.plist"
"$root/packaging/install-licenses.sh" "$app/Contents/Resources/licenses"
