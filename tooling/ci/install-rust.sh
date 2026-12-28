#!/usr/bin/env bash
# Installs the pinned Rust toolchain. Pinned because clippy gains warnings, denied here, with every release.
set -euo pipefail

toolchain=1.97.1

if ! command -v rustup >/dev/null; then
  curl -fsSL --retry 3 https://sh.rustup.rs | sh -s -- -y --quiet --profile minimal --default-toolchain none
  export PATH="$HOME/.cargo/bin:$PATH"
  echo "$HOME/.cargo/bin" >>"${GITHUB_PATH:-/dev/null}"
fi

rustup toolchain install "$toolchain" --profile minimal --component clippy,rustfmt
for target in "$@"; do rustup target add --toolchain "$toolchain" "$target"; done
echo "RUSTUP_TOOLCHAIN=$toolchain" >>"${GITHUB_ENV:-/dev/null}"
