#!/bin/bash
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# fixtures.sh: the device fixtures OST's device tests run against (docs/testing/coverage.md,
# "Device fixtures"), private to one directory so they never touch a desktop session's own:
#
#   tools/coverage/fixtures.sh start <dir>   start them; prints `export …` lines to eval
#   tools/coverage/fixtures.sh stop <dir>    stop them and remove <dir>
#
# - a D-Bus session bus (<dir>/run/bus);
# - a PipeWire server and WirePlumber (the session manager, which links a stream to the
#   node it targets), their sockets in <dir>/run;
# - a camera: a PipeWire videotestsrc node with media.role=Camera, node.name
#   ost-fixture-camera ($OST_FIXTURE_CAMERA_NODE);
# - the desktop portal's Camera interface on that bus (mock_portal.py): access
#   granted, and a PipeWire remote to the server above; and its host app registry
#   (org.freedesktop.host.portal.Registry), which takes OST's app ID once per
#   connection. With OST_MOCK_PORTAL_REQUIRE_REGISTRATION=1 set for `start`, the
#   Camera calls are refused until the connection has registered.
#
# The tests that need them are #[ignore]d with the reason "needs the device fixtures"
# unless built with --cfg ost_coverage (the Coverage workflow, which starts the fixtures
# first). To run them anywhere:
#
#   eval "$(tools/coverage/fixtures.sh start /tmp/ost-fixtures)"
#   cargo test --features video --lib fixture_tests -- --include-ignored
#   tools/coverage/fixtures.sh stop /tmp/ost-fixtures
#
# Needs: dbus-daemon, pipewire, wireplumber, pw-cli, SPA's videotestsrc plugin and
# Python's D-Bus and GLib bindings (Ubuntu: dbus-daemon pipewire pipewire-bin
# wireplumber libspa-0.2-modules python3-dbus python3-gi).
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
usage() { echo "usage: $0 start|stop <dir>" >&2; exit 2; }
[ $# -eq 2 ] || usage
cmd=$1 dir=$2
CAMERA_NODE=ost-fixture-camera

# wait_for <seconds> <what> <command…>: retry the command until it succeeds.
wait_for() {
  local secs=$1 what=$2; shift 2
  for _ in $(seq 1 $((secs * 10))); do
    if "$@" >/dev/null 2>&1; then return 0; fi
    sleep 0.1
  done
  echo "fixtures: $what didn't come up in ${secs}s (logs in $dir)" >&2
  return 1
}

start() {
  mkdir -p "$dir/run"
  chmod 700 "$dir/run"
  export XDG_RUNTIME_DIR="$dir/run"
  export DBUS_SESSION_BUS_ADDRESS="unix:path=$dir/run/bus"
  # (PipeWire and WirePlumber read their configuration and state from these.)
  export XDG_CONFIG_HOME="$dir/config" XDG_STATE_HOME="$dir/state"
  mkdir -p "$XDG_CONFIG_HOME" "$XDG_STATE_HOME"

  # (private-bus.conf: no service directories, so nothing of the machine's
  # own, such as a real desktop portal, can start on this bus.)
  dbus-daemon --config-file="$here/private-bus.conf" --address="$DBUS_SESSION_BUS_ADDRESS" --nofork --nopidfile \
    >"$dir/dbus.log" 2>&1 &
  echo $! >"$dir/dbus.pid"
  wait_for 10 "the session bus" test -S "$dir/run/bus"

  pipewire >"$dir/pipewire.log" 2>&1 &
  echo $! >"$dir/pipewire.pid"
  wait_for 10 PipeWire pw-cli info 0

  wireplumber >"$dir/wireplumber.log" 2>&1 &
  echo $! >"$dir/wireplumber.pid"

  # The desktop portal's Camera interface (mock_portal.py), for code that
  # reaches the cameras through it (OST_CAMERA_PORTAL=1, as in the Flatpak).
  python3 -I "$here/mock_portal.py" >"$dir/portal.log" 2>&1 &
  echo $! >"$dir/portal.pid"
  wait_for 10 "the mock portal" python3 -I -c \
    "import dbus,sys; sys.exit(0 if dbus.SessionBus().name_has_owner('org.freedesktop.portal.Desktop') else 1)"

  # The camera: SPA's test pattern as a Video/Source node a camera list takes for a camera.
  pw-cli create-node adapter "{ factory.name=videotestsrc library.name=videotestsrc/libspa-videotestsrc node.name=$CAMERA_NODE node.description=\"OST fixture camera\" media.class=Video/Source media.role=Camera object.linger=true }" \
    >"$dir/camera.log" 2>&1
  wait_for 10 "the fixture camera" sh -c "pw-cli ls Node | grep -q 'node.name = \"$CAMERA_NODE\"'"

  cat <<EOF
export XDG_RUNTIME_DIR='$XDG_RUNTIME_DIR'
export DBUS_SESSION_BUS_ADDRESS='$DBUS_SESSION_BUS_ADDRESS'
export OST_FIXTURE_CAMERA_NODE='$CAMERA_NODE'
EOF
}

stop() {
  for p in portal wireplumber pipewire dbus; do
    if [ -f "$dir/$p.pid" ]; then kill "$(cat "$dir/$p.pid")" 2>/dev/null || true; fi
  done
  sleep 0.5
  rm -rf "$dir"
}

case $cmd in
  start) start ;;
  stop) stop ;;
  *) usage ;;
esac
