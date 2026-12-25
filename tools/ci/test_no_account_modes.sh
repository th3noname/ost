#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# Tests for tools/ci/no-account-modes.sh, with a stand-in for the app: the
# modes are found from their marker lines, run in a home of their own, and a
# load error, a missing pass line, a crash, a hang or a mode that ignores TERM
# fails the step.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
t=$(mktemp -d)
trap 'rm -rf "$t"' EXIT
fails=0
expect() { # expect <exit> <what> <qml dir>
  if OST_MODE_TIMEOUT=3 sh "$here/no-account-modes.sh" "$t/app" "$3" >"$t/out" 2>&1; then got=0; else got=$?; fi
  if [ "$got" != "$1" ]; then echo "FAIL: $2 gave $got, expected $1"; cat "$t/out"; fails=1; else echo "ok: $2 -> $got"; fi
}

# The stand-in refuses to run outside a never-signed-in home of its own
# (offscreen, no keyring, a private runtime folder, a folder for shots) and
# prints what its first argument names.
cat >"$t/app" <<APP
#!/bin/sh
real_home='$HOME'
APP
cat >>"$t/app" <<'APP'
shots=; for a; do case "$a" in --shots=*) shots=${a#--shots=} ;; esac; done
if [ "$HOME" = "$real_home" ] || [ "${OST_NO_KEYRING:-}" != 1 ] || [ "$QT_QPA_PLATFORM" != offscreen ] \
  || [ "$(stat -c %a "$XDG_RUNTIME_DIR")" != 700 ] || [ ! -d "$shots" ] || [ -e "$HOME/c" ] \
  || [ "${XDG_CONFIG_HOME#"$HOME"/}" = "$XDG_CONFIG_HOME" ]; then
  echo "BAD ENV"; exit 3
fi
mkdir "$HOME/c"
case "$1" in
  --good-test=layouts) echo "qml: GOOD-DONE 0" ;;
  --two-flags) [ "$2" = "--also" ] && echo "qml: TWO-DONE 0" ;;
  --type-test) echo "qrc:/qt/qml/ost/Page.qml:5:1: MissingCard is not a type"; echo "qml: TYPE-DONE 0" ;;
  --cannot-test) echo "qrc:/x.qml:3: TypeError: Cannot read property 'x' of null"; echo "qml: CANNOT-DONE 0" ;;
  --fail-test) echo "qml: FAIL-DONE 2" ;;
  --crash-test) echo "qml: CRASH-DONE 0"; exit 139 ;;
  --hang-test) sleep 30 ;;
  --stuck-test) trap '' TERM; exec sleep 60 ;;
esac
APP
chmod 755 "$t/app"

mode() { # mode <dir> <name> <marker line or "">
  mkdir -p "$t/$1"
  { echo "// SPDX-License-Identifier: MIT"; echo "// harness-flags: --$2"; [ -n "$3" ] && echo "// harness-no-account: $3"; echo "QtObject {}"; } >"$t/$1/HarnessMode_$2.qml"
}

mode good good_test "--good-test=layouts => GOOD-DONE 0"
mode good two "--two-flags --also => TWO-DONE 0"
mode good signed_in_test ""
expect 0 "two marked modes pass, an unmarked one isn't run" "$t/good"
grep -q "2 run(s), all passed" "$t/out" || { echo "FAIL: not 2 runs"; cat "$t/out"; fails=1; }
for m in type cannot fail crash hang stuck; do
  mode "$m" "${m}_test" "--$m-test => $(echo "$m" | tr '[:lower:]' '[:upper:]')-DONE 0"
  mode "$m" good_test "--good-test=layouts => GOOD-DONE 0"
done
expect 1 "a type the module can't resolve" "$t/type"
grep -q "load: .*MissingCard is not a type" "$t/out" || { echo "FAIL: the type line isn't shown"; fails=1; }
expect 1 "a 'Cannot' line" "$t/cannot"
expect 1 "a mode whose checks failed (no pass line)" "$t/fail"
expect 1 "a crash after the pass line" "$t/crash"
expect 1 "a hang (the time limit)" "$t/hang"
grep -q "exit 124" "$t/out" || { echo "FAIL: the hang isn't timed out"; cat "$t/out"; fails=1; }
# A mode that ignores TERM (a hung GUI thread never runs its handler) is
# killed 10 s after the limit (exit 137). The outer limit keeps this test from
# hanging if it isn't.
start=$(date +%s)
if OST_MODE_TIMEOUT=3 timeout 25 sh "$here/no-account-modes.sh" "$t/app" "$t/stuck" >"$t/out" 2>&1; then got=0; else got=$?; fi
took=$(($(date +%s) - start))
if [ "$got" != 1 ] || ! grep -q "exit 137" "$t/out" || [ "$took" -gt 20 ]; then
  echo "FAIL: a mode that ignores TERM gave $got after ${took}s, expected 1 with exit 137 within 20s"; cat "$t/out"; fails=1
else echo "ok: a mode that ignores TERM is killed -> 1 (exit 137, ${took}s)"; fi
mode bad bad_test "--bad-test GOOD-DONE 0"
expect 1 "a marker without '=>'" "$t/bad"
mode none signed_in_test ""
expect 2 "no marked mode at all (fails closed)" "$t/none"
expect 2 "no such folder" "$t/missing"
exit "$fails"
