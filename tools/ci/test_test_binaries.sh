#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# Tests for tools/ci/test-binaries.sh with cargo's output written out by
# hand: a run where every binary reached its result passes. A run that
# stopped at a failed binary (cargo test without --no-fail-fast) fails, and
# so does one whose binary crashed before its result. Both name the
# binaries that never ran. Colour codes don't matter, and a no-run log
# with no binary in it is an error, not a pass.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
check=$root/tools/ci/test-binaries.sh
t=$(mktemp -d)
trap 'rm -rf "$t"' EXIT
fails=0
cat >"$t/norun" <<'EOF'
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.42s
  Executable unittests src/lib.rs (target/debug/deps/teams_cli-0a1b)
  Executable unittests src/main.rs (target/debug/deps/ost_desktop-2c3d)
  Executable unittests src/lib.rs (target/debug/deps/ost_vfx-4e5f)
EOF
# result <file> <binary> <passed> <failed>: one binary's run, as cargo prints it.
result() {
  printf '     Running unittests src/x.rs (target/debug/deps/%s)\n\nrunning %s tests\ntest a ... ok\n\ntest result: %s. %s passed; %s failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s\n\n' \
    "$2" "$(($3 + $4))" "$([ "$4" = 0 ] && echo ok || echo FAILED)" "$3" "$4" >>"$1"
}
run() { # run <test log> -> output in $t/out, status in $t/status
  if sh "$check" "$t/norun" "$1" >"$t/out" 2>&1; then echo 0 >"$t/status"; else echo $? >"$t/status"; fi
}
expect() { # expect <what> <status> <text in the output>
  if [ "$(cat "$t/status")" = "$2" ] && grep -qF -- "$3" "$t/out"; then
    echo "ok: $1"
  else
    echo "FAIL: $1 (status $(cat "$t/status"), want $2 and \"$3\")"; cat "$t/out"; fails=1
  fi
}

: >"$t/all"
result "$t/all" teams_cli-0a1b 930 0
result "$t/all" ost_desktop-2c3d 4355 0
result "$t/all" ost_vfx-4e5f 146 0
run "$t/all"
expect "every binary ran" 0 "test binaries: 3 of 3 ran"

# cargo test without --no-fail-fast: the desktop's binary failed, and the
# video effects' never started.
: >"$t/stopped"
result "$t/stopped" teams_cli-0a1b 930 0
result "$t/stopped" ost_desktop-2c3d 4353 2
printf 'error: test failed, to rerun pass -p ost-desktop --bin ost-desktop\n' >>"$t/stopped"
run "$t/stopped"
expect "a run that stopped at a failed binary" 1 "test binaries: 2 of 3 ran"
expect "names the binary that never ran" 1 "test binary target/debug/deps/ost_vfx-4e5f never reached its result"

# A binary that crashed: its Running line, but no result.
: >"$t/crashed"
result "$t/crashed" teams_cli-0a1b 930 0
printf '     Running unittests src/main.rs (target/debug/deps/ost_desktop-2c3d)\n\nrunning 4355 tests\nerror: test failed, to rerun pass -p ost-desktop --bin ost-desktop\n\nCaused by:\n  process didn'"'"'t exit successfully (signal: 11, SIGSEGV)\n' >>"$t/crashed"
result "$t/crashed" ost_vfx-4e5f 146 0
run "$t/crashed"
expect "a binary that crashed before its result" 1 "test binary target/debug/deps/ost_desktop-2c3d never reached its result"

# Coloured output, as cargo prints it on a terminal.
sed 's/^\(     \)Running/\1\x1b[1m\x1b[92mRunning\x1b[0m/; s/^test result: ok/test result: \x1b[32mok\x1b[0m/' "$t/all" >"$t/colour"
run "$t/colour"
expect "colour codes don't matter" 0 "test binaries: 3 of 3 ran"

# A no-run log without a binary is an error.
printf '    Finished test profile\n' >"$t/norun"
run "$t/all"
expect "a no-run log that names no binary" 2 "names no test binary"

[ "$fails" = 0 ] && echo "test-binaries: all passed"
exit "$fails"
