#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# Run OST's fuzz targets (docs/fuzzing.md), each for SECONDS, side by side.
#
#   fuzz/run.sh SECONDS [SHARD SHARDS] [TARGET...]
#
# From the repository root, with nightly Rust and cargo-fuzz installed.
# SHARD/SHARDS (e.g. 0 4) run every 4th target starting at the first, so
# CI can spread them over several runners; TARGETs name them instead.
# Each target starts from its seeds, its regression inputs and what earlier
# runs found (fuzz/corpus/<target>, kept between runs), keeps going after a
# crash, a hang or running out of memory (fork mode), and saves each
# finding in fuzz/artifacts/<target>/. Logs go to fuzz/logs/<target>.log.
# Exit status 1 when anything was found or a target failed to run.
#
# FUZZ_FEATURES (default "video") are the fuzz crate's features: "video"
# needs the camera and codec build dependencies; set it empty without them
# (the targets fuzz/Cargo.toml gives required-features = ["video"], such as
# h264_depacketizer, h264_headers and mjpeg_headers, are then left out).
set -eu
secs=${1:?usage: fuzz/run.sh SECONDS [SHARD SHARDS] [TARGET...]}
shift
shard=0 shards=1
case "${1:-}" in
  [0-9]*) shard=$1 shards=${2:?SHARDS}; shift 2 ;;
esac
case "$secs$shard$shards" in *[!0-9]*) echo "fuzz/run.sh: SECONDS, SHARD and SHARDS are numbers" >&2; exit 2 ;; esac
features=${FUZZ_FEATURES-video}
# openh264 (the video feature) links some C++ tables twice; AddressSanitizer
# would stop every target at start-up over that.
export ASAN_OPTIONS="${ASAN_OPTIONS:-detect_odr_violation=0}"
toolchain=${FUZZ_TOOLCHAIN:-nightly}
cd "$(dirname "$0")/.."

all=$(cargo "+$toolchain" fuzz list)
# Without the video feature, the targets that require it can't run: which
# they are comes from fuzz/Cargo.toml, so a new one is left out too.
if [ -z "$features" ]; then
  video_only=$(awk '/^\[\[bin\]\]/ { name = "" }
    /^name *= */ { gsub(/"/, "", $3); name = $3 }
    /^required-features *=.*"video"/ && name != "" { print name }' fuzz/Cargo.toml)
  all=$(printf '%s\n' "$all" | grep -vxF "$video_only" || true)
fi
if [ $# -gt 0 ]; then
  picked="$*"
else
  picked=$(printf '%s\n' "$all" | awk -v s="$shard" -v n="$shards" '(NR - 1) % n == s')
fi
echo "fuzz: $secs s each: $(printf '%s\n' "$picked" | tr '\n' ' ')"

flags=""
[ -n "$features" ] && flags="--features $features"
# One build for all of them (release, debug assertions and AddressSanitizer).
# shellcheck disable=SC2086
cargo "+$toolchain" fuzz build $flags

mkdir -p fuzz/logs
pids=""
for t in $picked; do
  mkdir -p "fuzz/corpus/$t" "fuzz/artifacts/$t" "fuzz/seeds/$t" "fuzz/regressions/$t"
  rm -f "fuzz/logs/$t.status"
  # The run's exit status goes to fuzz/logs/<target>.status: a target that
  # didn't run (a sanitizer stopping it at start-up, a kill) fails too.
  (
    # shellcheck disable=SC2086
    if cargo "+$toolchain" fuzz run $flags "$t" "fuzz/corpus/$t" "fuzz/seeds/$t" "fuzz/regressions/$t" -- \
      -max_total_time="$secs" -fork=1 -ignore_crashes=1 -ignore_ooms=1 -ignore_timeouts=1 \
      -timeout=10 -rss_limit_mb=2048 -max_len=65536 -print_final_stats=1 \
      > "fuzz/logs/$t.log" 2>&1; then
      echo 0 > "fuzz/logs/$t.status"
    else
      echo $? > "fuzz/logs/$t.status"
    fi
  ) &
  pids="$pids $!"
done
for p in $pids; do wait "$p" || true; done

found=0
for t in $picked; do
  n=$(find "fuzz/artifacts/$t" -type f \( -name 'crash-*' -o -name 'oom-*' -o -name 'timeout-*' -o -name 'leak-*' \) | wc -l)
  status=$(cat "fuzz/logs/$t.status" 2>/dev/null || echo "none")
  runs=$(grep -Eo 'exec/s: [0-9]+|#[0-9]+' "fuzz/logs/$t.log" | tail -n 2 | tr '\n' ' ')
  echo "fuzz: $t: $n finding(s), exit status $status; $runs"
  [ "$n" = 0 ] && [ "$status" = 0 ] || found=1
done
exit $found
