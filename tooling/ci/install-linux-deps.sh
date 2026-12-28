#!/usr/bin/env bash
# Build dependencies on Debian and Ubuntu: a C++ compiler for the neural engine, the Wayland libraries for the overlay.
set -euo pipefail

sudo=()
[ "$(id -u)" = 0 ] || sudo=(sudo)

export DEBIAN_FRONTEND=noninteractive
"${sudo[@]}" apt-get update -qq
"${sudo[@]}" apt-get install -y -qq --no-install-recommends \
  build-essential ca-certificates curl git pkg-config \
  libegl-dev libgbm-dev libwayland-dev libxkbcommon-dev >/dev/null
