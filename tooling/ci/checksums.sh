#!/usr/bin/env bash
# Writes SHA256SUMS next to the release archives of a directory.
set -euo pipefail

cd "${1:?usage: checksums.sh <directory>}"
if command -v sha256sum >/dev/null; then
  sha256sum silmaril-*.tar.gz >SHA256SUMS
else
  shasum -a 256 silmaril-*.tar.gz >SHA256SUMS
fi
