#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"

# Some WSLg sessions export WAYLAND_DISPLAY without a running compositor.
if [[ -n "${WAYLAND_DISPLAY:-}" && ! -S "${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/$WAYLAND_DISPLAY" ]]; then
  unset WAYLAND_DISPLAY
  export WINIT_UNIX_BACKEND=x11
fi
if [[ -d target/native-libs/usr/lib/x86_64-linux-gnu ]]; then
  export LD_LIBRARY_PATH="$PWD/target/native-libs/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
fi
exec "${CARGO_HOME:-$HOME/.cargo}/bin/cargo" run --locked --profile "${THREADDECK_RUNE_PROFILE:-preview}" -- "$@"
