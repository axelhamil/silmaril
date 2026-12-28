#!/usr/bin/env bash
# Copies the licence of Silmaril and those of the vendored code, which must follow the binary.
set -euo pipefail

destination=${1:?usage: install-licenses.sh <directory>}
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

mkdir -p "$destination"
cp "$root/LICENSE" "$destination/LICENSE"

find "$root/crates" -path '*/vendor/*' -type f \( -iname 'LICENSE*' -o -iname 'NOTICE*' -o -iname 'COPYING*' \) |
  while IFS= read -r file; do
    name=${file#*/vendor/}
    cp "$file" "$destination/${name//\//-}"
  done

chmod -R u=rwX,go=rX "$destination"
