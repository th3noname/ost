#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# test-binaries.sh <no-run log> <test log>: did every test binary run?
# <no-run log> is `cargo test ... --no-run`'s output: one "Executable" line
# for each test binary that the same `cargo test` would run. <test log> is
# that run's output, stderr included. Each binary starts with a "Running"
# line and ends with a "test result:" line. A binary that never started (a
# run that stopped at an earlier binary's failure), or that crashed before
# its result, is listed and fails the check: its tests didn't pass, they
# never ran. Prints "test binaries: N of M ran"; exit 0 when all M ran,
# 1 when some didn't, 2 when the no-run log names no binary at all.
set -eu
[ $# = 2 ] || { echo "usage: test-binaries.sh <no-run log> <test log>" >&2; exit 2; }
strip() { sed 's/\x1b\[[0-9;]*m//g' "$1"; }
# A binary's path: the last parenthesised part of its Executable or Running line.
expected=$(strip "$1" | sed -n 's/^ *Executable .*(\([^()]*\))$/\1/p' | sort -u)
[ -n "$expected" ] || { echo "::error::test-binaries.sh: $1 names no test binary (no \"Executable\" line)"; exit 2; }
# The binaries that reached their result: the Running line before each "test result:".
done_=$(strip "$2" | awk '
  /^ *Running .*\([^()]*\)$/ { cur = $0; sub(/.*\(/, "", cur); sub(/\)$/, "", cur); next }
  /^test result:/ { if (cur != "") print cur; cur = "" }' | sort -u)
m=$(printf '%s\n' "$expected" | grep -c .)
missing=$(printf '%s\n' "$expected" | while IFS= read -r b; do printf '%s\n' "$done_" | grep -qxF -- "$b" || echo "$b"; done)
n=$((m - $(printf '%s' "$missing" | grep -c . || true)))
echo "test binaries: $n of $m ran"
[ -z "$missing" ] && exit 0
printf '%s\n' "$missing" | while IFS= read -r b; do
  echo "::error::test binary $b never reached its result: none of its tests ran, so they didn't pass"
done
exit 1
