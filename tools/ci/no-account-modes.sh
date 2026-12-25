#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# no-account-modes.sh BINARY [QML_DIR]: run every harness mode that needs no
# account, offscreen, against a test-harness build, and fail when one didn't
# load or didn't pass (TASK-0942).
#
# qmllint reads the QML files on disk and qmltestrunner's tests load
# desktop/qml directly, so neither sees what the app's own module can't
# resolve (a file the module doesn't have, a type it doesn't know); cargo's
# tests never start the app. These runs start it.
#
# The modes are found, not listed: a mode file (QML_DIR, default
# desktop/qml, HarnessMode_*.qml) says it needs no account in a line
#   // harness-no-account: <flags> => <the line that means it passed>
# e.g. "// harness-no-account: --meeting-chat-card-test=layouts => MCC-DONE 0".
# Each such line is a run: BINARY <flags> --shots=<its folder>, with a home
# of its own that was never signed in (HOME and the XDG folders), no keyring
# (OST_NO_KEYRING=1), Qt's offscreen platform and software renderer, and a
# time limit (OST_MODE_TIMEOUT seconds, default 120; TERM, then KILL 10 s later for an
# app whose GUI thread hangs and never handles TERM). A run fails when a line
# of its output says "is not a type" or "Cannot ", or when no line ends with
# its pass line (a hang, a failed check), or when it exits other than 0 (a
# crash).
# Exit 0: every run passed; 1: one failed (its lines on stdout); 2: no such
# mode was found, or the usage was wrong.
set -eu

[ $# -ge 1 ] && [ $# -le 2 ] || { echo "usage: $0 BINARY [QML_DIR]" >&2; exit 2; }
bin=$(realpath "$1")
qml=${2:-desktop/qml}
limit=${OST_MODE_TIMEOUT:-120}
[ -x "$bin" ] || { echo "no-account-modes: $1: not an executable" >&2; exit 2; }

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# The marker lines, "<file>:<flags> => <pass>" each.
grep -H '^// harness-no-account: ' "$qml"/HarnessMode_*.qml 2>/dev/null \
  | sed 's|^\([^:]*\):// harness-no-account: |\1:|' >"$work/modes" || true
[ -s "$work/modes" ] || { echo "no-account-modes: no '// harness-no-account:' line in $qml/HarnessMode_*.qml" >&2; exit 2; }

fails=0
n=0
while IFS= read -r line; do
  n=$((n + 1))
  file=${line%%:*}
  rest=${line#*:}
  flags=${rest%% => *}
  pass=${rest#* => }
  if [ "$pass" = "$rest" ] || [ -z "$pass" ] || [ -z "$flags" ]; then
    echo "FAIL $file: its harness-no-account line needs '<flags> => <pass line>': $rest"
    fails=1
    continue
  fi
  home="$work/run$n"
  mkdir -p "$home/shots"
  mkdir -m 700 "$home/run"
  start=$(date +%s)
  rc=0
  # (flags split on spaces on purpose: a mode's line gives its arguments)
  # shellcheck disable=SC2086
  HOME="$home" XDG_CONFIG_HOME="$home/c" XDG_CACHE_HOME="$home/k" XDG_DATA_HOME="$home/d" \
    XDG_STATE_HOME="$home/s" XDG_RUNTIME_DIR="$home/run" OST_NO_KEYRING=1 \
    QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QTWEBENGINE_DISABLE_SANDBOX=1 \
    timeout -k 10 "$limit" "$bin" $flags --shots="$home/shots" >"$home/out" 2>&1 </dev/null || rc=$?
  secs=$(($(date +%s) - start))
  bad=$(grep -a -n -e 'is not a type' -e 'Cannot ' "$home/out" || true)
  passed=$(awk -v p="$pass" 'length($0) >= length(p) && substr($0, length($0) - length(p) + 1) == p { f = 1 } END { print f ? 1 : 0 }' "$home/out")
  if [ -n "$bad" ] || [ "$passed" != 1 ] || [ "$rc" != 0 ]; then
    fails=1
    echo "FAIL $flags ($file, exit $rc, ${secs}s):"
    [ -n "$bad" ] && echo "$bad" | sed 's/^/  load: /'
    [ "$passed" = 1 ] || echo "  no line ending '$pass'"
    echo "  the end of its output:"
    tail -n 30 "$home/out" | sed 's/^/  | /'
  else
    echo "ok   $flags ($file, exit $rc, ${secs}s)"
  fi
done <"$work/modes"
echo "no-account-modes: $n run(s), $( [ "$fails" = 0 ] && echo all passed || echo FAILED )"
exit "$fails"
