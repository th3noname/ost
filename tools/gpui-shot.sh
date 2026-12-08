#!/usr/bin/env bash
# Screenshot of the GPUI app on a private, invisible X display (Xvfb,
# software Vulkan). Usage:
#   tools/gpui-shot.sh <out.png> [app args...]     e.g.
#   tools/gpui-shot.sh /tmp/x.png --demo --open chat:19:plattform
# Uses the shared target/debug/ost-gpui (build it first with
# tools/cargo-safe.sh) unless OST_GPUI_BIN is set. Runs under the same
# machine-wide lock as builds, capped at 2 CPUs and 2 GiB.
# OST_SHOT_DELAY (seconds, default 4) is how long to wait before capturing.
set -euo pipefail
out="$1"; shift
here="$(cd "$(dirname "$0")" && pwd)"
main="$(cd "$(git -C "$here" rev-parse --path-format=absolute --git-common-dir)/.." && pwd)"
top="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
if [ -x "$top/.bin/ost-gpui" ] && [ "$top" != "$main" ]; then def="$top/.bin/ost-gpui"; else def="${CARGO_TARGET_DIR:-$main/target}/debug/ost-gpui"; fi
bin="${OST_GPUI_BIN:-$def}"
# Serialize with builds and other shots (re-exec under the lock and limits).
if [ -z "${OST_SHOT_LOCKED:-}" ]; then
  export OST_SHOT_LOCKED=1 OST_GPUI_BIN="$bin"
  exec flock "${XDG_RUNTIME_DIR:-/tmp}/ost-gpui-build.lock" systemd-run --user --scope --quiet \
    -p MemoryMax=2G -p CPUQuota=200% \
    nice -n 10 "$0" "$out" "$@"
fi
delay="${OST_SHOT_DELAY:-4}"
# A display number per call so parallel shots don't collide.
dnum=$(( 100 + RANDOM % 800 ))
Xvfb ":$dnum" -screen 0 1440x900x24 -nolisten tcp >/dev/null 2>&1 &
xpid=$!
trap 'kill $apid 2>/dev/null || true; kill $xpid 2>/dev/null || true' EXIT
sleep 0.7
env -u WAYLAND_DISPLAY DISPLAY=":$dnum" "$bin" --quit-after $((delay + 3)) "$@" >/dev/null 2>&1 &
apid=$!
sleep "$delay"
DISPLAY=":$dnum" import -window root "$out"
echo "$out"
