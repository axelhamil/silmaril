#!/usr/bin/env bash
# Gathers the licences that must follow the binary: Silmaril, the vendored code, the fonts and the Rust crates.
# Needs cargo-about, and the crates already downloaded.
set -euo pipefail

destination=${1:?usage: install-licenses.sh <directory>}
root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)

mkdir -p "$destination"
cp "$root/LICENSE" "$root/THIRD_PARTY_NOTICES.md" "$destination/"

for notice in "$root"/{apps,modules}/*/THIRD_PARTY_NOTICES.md; do
  [ -e "$notice" ] || continue
  crate=$(basename "$(dirname "$notice")")
  cp "$notice" "$destination/$crate-THIRD_PARTY_NOTICES.md"
done

find "$root/apps" "$root/modules" -path '*/vendor/*' -type f \( -iname 'LICENSE*' -o -iname 'NOTICE*' -o -iname 'COPYING*' \) |
  while IFS= read -r file; do
    name=${file#*/vendor/}
    cp "$file" "$destination/${name//\//-}"
  done

fonts=$root/apps/silmaril/assets/fonts
cp "$fonts/OFL.txt" "$destination/geist-OFL.txt"
cp "$fonts/LUCIDE-LICENSE.txt" "$destination/lucide-LICENSE.txt"

cargo-about generate --frozen --fail \
  --manifest-path "$root/apps/silmaril/Cargo.toml" \
  --config "$root/packaging/licenses/about.toml" \
  --output-file "$destination/RUST-CRATES.txt" \
  "$root/packaging/licenses/crates.hbs"

chmod -R u=rwX,go=rX "$destination"
