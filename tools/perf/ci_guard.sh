#!/bin/sh
# CI's performance regression guard (docs/perf/benchmarks.md): start a
# test-harness ost-desktop headless (offscreen QPA, a fresh home: no
# account, so it needs no network sign-in) with --perf-test --perf-startup,
# three times, and fail when the median time to Main.qml created
# (qml_ready) or to the first frame (first_frame) is over its limit, or
# when it crashes, hangs or skips closing its web views on the way out.
#
#   sh tools/perf/ci_guard.sh target/debug/ost-desktop
#
# The limits are generous on purpose (a debug build on a 4-core hosted
# runner): they catch a startup that got several times slower (something
# heavy moved onto the UI thread, a QML import cycle), not noise.
# PERF_GUARD_QML_READY_MS (default 60000) and PERF_GUARD_FIRST_FRAME_MS
# (default 65000) override them. They are about 2.5 times CI's first runs
# (2026-12-03: qml_ready 23.3-24.2 s, first_frame 24.2-25.1 s); lower them
# as TASK-0491 makes the startup faster.
set -eu
bin=${1:?usage: ci_guard.sh <ost-desktop built with --features test-harness>}
qml_limit=${PERF_GUARD_QML_READY_MS:-60000}
frame_limit=${PERF_GUARD_FIRST_FRAME_MS:-65000}
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
qml=""; frame=""
for i in 1 2 3; do
  H="$T/home$i"
  mkdir -p "$H/run"
  chmod 700 "$H/run"
  t0=$(date +%s%3N)
  set +e
  env HOME="$H" XDG_RUNTIME_DIR="$H/run" XDG_CONFIG_HOME="$H/config" XDG_STATE_HOME="$H/state" \
    XDG_CACHE_HOME="$H/cache" XDG_DATA_HOME="$H/data" BROWSER=/bin/true \
    QT_QPA_PLATFORM=offscreen QTWEBENGINE_DISABLE_SANDBOX=1 \
    timeout -k 5 240 "$bin" --perf-test --perf-startup "--perf-t0=$t0" >"$T/run$i.log" 2>&1
  status=$?
  set -e
  q=$(sed -n 's/.*PERF qml_ready \([0-9]*\).*/\1/p' "$T/run$i.log" | head -n 1)
  f=$(sed -n 's/.*PERF first_frame \([0-9]*\).*/\1/p' "$T/run$i.log" | head -n 1)
  echo "run $i: exit $status, qml_ready ${q:-none} ms, first_frame ${f:-none} ms"
  if [ -z "$q" ]; then
    echo "::error::ost-desktop --perf-test --perf-startup logged no qml_ready; its output:"
    cat "$T/run$i.log"
    exit 1
  fi
  # (No first frame by --perf-startup-deadline: "first_frame timeout".)
  if [ -z "$f" ]; then
    echo "::error::no first frame within the deadline (run $i); its output:"
    cat "$T/run$i.log"
    exit 1
  fi
  # It quits on its own once timed (exit 0): a crash or a hang on the way
  # out (139, 134, timeout's 124) fails too, even after its timings.
  if [ "$status" -ne 0 ]; then
    echo "::error::ost-desktop --perf-test --perf-startup exited $status (run $i); its output:"
    cat "$T/run$i.log"
    exit 1
  fi
  # The way out closed the web views and profiles (src/webengine.cpp's
  # ost_quit_web_begin and ost_quit_web_finish ran; TASK-0591).
  if ! grep -qs "quit: web views and profiles closed" "$H/state/ost/ost-desktop.log"; then
    echo "::error::ost-desktop's log has no \"quit: web views and profiles closed\" (run $i); its output:"
    cat "$T/run$i.log"
    exit 1
  fi
  qml="$qml $q"
  frame="$frame $f"
done
# shellcheck disable=SC2086  # $1 is a space-separated list of numbers, split on purpose
median() { printf '%s\n' $1 | sort -n | awk '{a[NR]=$1} END {if (NR) print a[int((NR+1)/2)]}'; }
mq=$(median "$qml")
echo "median qml_ready: $mq ms (limit $qml_limit ms)"
[ "$mq" -le "$qml_limit" ] || { echo "::error::startup regression: Main.qml took $mq ms (limit $qml_limit ms)"; exit 1; }
mf=$(median "$frame")
echo "median first_frame: $mf ms (limit $frame_limit ms)"
[ "$mf" -le "$frame_limit" ] || { echo "::error::startup regression: the first frame took $mf ms (limit $frame_limit ms)"; exit 1; }
