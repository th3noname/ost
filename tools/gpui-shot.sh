#!/usr/bin/env bash
# Screenshot of the GPUI app on a private, invisible X display (Xvfb,
# software Vulkan). Usage:
#   tools/gpui-shot.sh <out.png> [app args...]     e.g.
#   tools/gpui-shot.sh /tmp/x.png --demo --open chat:19:plattform
# Uses target/debug/ost-gpui (build it first) unless OST_GPUI_BIN is set.
# OST_SHOT_DELAY (seconds, default 4) is how long to wait before capturing.
set -euo pipefail
out="$1"; shift
bin="${OST_GPUI_BIN:-$(dirname "$0")/../target/debug/ost-gpui}"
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
