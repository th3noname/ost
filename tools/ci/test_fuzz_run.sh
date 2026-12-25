#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# Tests for fuzz/run.sh's choice of targets, with cargo stubbed out: with
# the video feature every target runs; without it (FUZZ_FEATURES=, as
# docs/fuzzing.md has it) the targets fuzz/Cargo.toml gives
# required-features = ["video"] are left out, and the run passes.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
t=$(mktemp -d)
trap 'rm -rf "$t"' EXIT
mkdir -p "$t/repo/fuzz" "$t/bin"
cp "$root/fuzz/run.sh" "$root/fuzz/Cargo.toml" "$t/repo/fuzz/"
# cargo +toolchain fuzz list|build|run: the targets fuzz/Cargo.toml names;
# a run of a target that requires video without --features video fails, as
# cargo-fuzz does.
cat >"$t/bin/cargo" <<'STUB'
#!/bin/sh
toml=fuzz/Cargo.toml
case "$3" in
  list) awk '/^name *= */ { gsub(/"/, "", $3); if (seen++) print $3 }' "$toml" ;;
  build) ;;
  run)
    shift 3
    features=""
    [ "$1" = --features ] && { features=$2; shift 2; }
    target=$1
    needs=$(awk -v t="$target" '/^\[\[bin\]\]/ { n = "" } /^name *= */ { gsub(/"/, "", $3); n = $3 }
      /^required-features *=.*"video"/ && n == t { print "video" }' "$toml")
    if [ -n "$needs" ] && [ "$features" != video ]; then
      echo "error: target \`$target\` requires the features: \`video\`" >&2
      exit 101
    fi
    echo "#1 DONE exec/s: 1"
    ;;
esac
STUB
chmod +x "$t/bin/cargo"
fails=0
run() { # run <FUZZ_FEATURES> -> picked targets on stdout, run.sh's status in $t/status
  if (cd "$t/repo" && FUZZ_FEATURES="$1" PATH="$t/bin:$PATH" sh fuzz/run.sh 1 >"$t/out" 2>&1); then
    echo 0 >"$t/status"
  else
    echo $? >"$t/status"
  fi
  sed -n 's/^fuzz: 1 s each: //p' "$t/out" | tr ' ' '\n' | sed '/^$/d' | sort
}
check() { # check <what> <condition result>
  if [ "$2" = 0 ]; then echo "ok: $1"; else echo "FAIL: $1"; cat "$t/out"; fails=1; fi
}

# The targets fuzz/Cargo.toml says need video (mjpeg_headers among them).
video_only=$(awk '/^\[\[bin\]\]/ { n = "" } /^name *= */ { gsub(/"/, "", $3); n = $3 }
  /^required-features *=.*"video"/ && n != "" { print n }' "$root/fuzz/Cargo.toml" | sort)
if printf '%s\n' "$video_only" | grep -qx mjpeg_headers; then r=0; else r=1; fi
check "fuzz/Cargo.toml gives mjpeg_headers required-features video" $r

with=$(run video)
check "with video: run.sh passes" "$(cat "$t/status")"
for v in $video_only; do
  if printf '%s\n' "$with" | grep -qx "$v"; then r=0; else r=1; fi
  check "with video: $v runs" $r
done
without=$(run "")
check "without video: run.sh passes" "$(cat "$t/status")"
for v in $video_only; do
  if printf '%s\n' "$without" | grep -qx "$v"; then r=1; else r=0; fi
  check "without video: $v is left out" $r
done
if [ "$(printf '%s\n' "$with" | grep -vxF "$video_only")" = "$without" ]; then r=0; else r=1; fi
check "without video: every other target runs" $r
exit $fails
