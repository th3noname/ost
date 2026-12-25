#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# OST's linters for everything but Rust (CONTRIBUTING.md "Code style"); CI
# runs each part in ci.yml's "Lint" job, and `just lint` runs them all with
# Clippy. Usage: tools/lint/lint.sh [qml|cpp|js|sh|py|cov|spdx|tasks|qmltext|changelog|apt|all]...
#
#   qml  the harness's modes in files of their own (tools/harness/harness_modes.py
#        check), the typed theme (tools/qml/type_theme.py --check), then qmllint
#        over desktop/qml, against tools/lint/qmllint-baseline.json, then the
#        keyboard and sub-pixel line baselines (qml_keyboard.py, qml_hairlines.py)
#   cpp  clang-format (Qt style, .clang-format) and clang-tidy
#        (desktop/src/.clang-tidy) over desktop/src/*.cpp and *.h;
#        TIDY_FILES narrows clang-tidy to some of the .cpp files, or "none"
#        (CI on a pull request: the ones it changes, see tidy_files below)
#   js   ESLint (eslint.config.mjs) over the .js and .mjs files; needs
#        `npm ci --prefix tools/lint` once
#   sh   ShellCheck over every shell script
#   py   Ruff (ruff.toml) over every Python tool
#   cov  Rust test code is marked to stay out of the coverage figures
#        (tools/lint/coverage_off.py; --fix there adds what's missing)
#   spdx every source file starts with its copyright and licence lines
#        (tools/ci/spdx_headers.py; --fix adds them)
#   tasks  no added task-file line names a later task (AGENTS.md: "Never
#        reference future tasks (only tasks with id < current task id)";
#        tools/lint/task_refs.py, against the PR's base or origin/main)
#   changelog  changelog.d's fragments are well formed, and the change adds
#        no entry to CHANGELOG.md's Unreleased section (tools/ci/changelog.py,
#        against the PR's base or origin/main)
#   apt  the workflows and CI scripts install packages only through
#        tools/ci/apt-install.sh (tools/lint/apt_installs.sh; its tests and
#        the wrapper's are tools/ci/test_apt_install.sh)
#
# Every part fails on any finding. Tools are found on PATH, or set
# QMLLINT, CLANG_FORMAT, CLANG_TIDY, SHELLCHECK or RUFF.
# shellcheck disable=SC2329  # the lint_* functions are called as "lint_$part"
set -eu
cd "$(dirname "$0")/../.."
jobs=$(nproc 2>/dev/null || echo 2)

# Shell scripts: *.sh outside build output and dependencies.
shell_scripts() {
  find . \( -path ./target -o -path ./.git -o -name node_modules -o -path ./fuzz/target \) -prune \
    -o -type f -name '*.sh' -print | sort
}

lint_qml() {
  echo "== Harness modes, one file each"
  # A mode's blocks go in its own HarnessMode_<flag>.qml, not
  # HarnessTimers.qml, and HarnessModes.qml lists them all (TASK-0866;
  # tools/harness/harness_modes.py, its tests first).
  python3 -m unittest tools/harness/test_harness_modes.py || return 1
  # A mode that takes its own pictures over a longer run is left out of the
  # harness's picture timer, or the timer cuts it short (TASK-0671).
  python3 -m unittest tools/harness/test_picture_timer.py || return 1
  python3 tools/harness/harness_modes.py check || return 1
  # The theme read through the root's typed alias (`root.th.<token>`), not a
  # bare `theme.` qmlcachegen can't compile: only the files
  # tools/qml/theme-untyped.txt lists still may, and the list only shrinks
  # (TASK-0666; tools/qml/type_theme.py, its tests first).
  echo "== typed theme"
  python3 -m unittest tools/qml/test_type_theme.py || return 1
  python3 tools/qml/type_theme.py --check || return 1
  echo "== qmllint"
  # The wrapper's own tests first: its check for files qmllint cuts short
  # (tools/lint/test_qmllint.py), against this qmllint.
  python3 -m unittest tools/lint/test_qmllint.py || return 1
  # In CI (GitHub sets CI=true) a qmllint other than the baseline's fails
  # instead of warning; locally another Qt only warns.
  if [ "${CI:-}" = true ]; then
    python3 tools/lint/qmllint.py --strict --jobs "$jobs" || return 1
  else
    python3 tools/lint/qmllint.py --jobs "$jobs" || return 1
  fi
  # Pointer-only buttons (a TapHandler or MouseArea instead of a Control)
  # must work by keyboard too; the count per file may only shrink (TASK-0857).
  echo "== keyboard access of pointer-only buttons"
  python3 -m unittest tools/lint/test_qml_keyboard.py || return 1
  python3 tools/lint/qml_keyboard.py || return 1
  # Lines thinner than a device pixel (a size literal under 1, not a border)
  # vanish at 100 %: lines read the theme's tableBorder; the count per file
  # may only shrink (TASK-0731).
  echo "== sub-pixel lines"
  python3 -m unittest tools/lint/test_qml_hairlines.py || return 1
  python3 tools/lint/qml_hairlines.py || return 1
  # A line starting with "(", "[" or a backtick joins the line before it:
  # `copilotSent = true` then `(host.item as WebApp).send(...)` calls
  # true(...), with no qmllint finding (Codex on #929; TASK-1106; tools/lint/asi_paren.py,
  # its tests first).
  echo "== no line joins the one before it"
  python3 -m unittest tools/lint/test_asi_paren.py || return 1
  python3 tools/lint/asi_paren.py desktop/qml
}

# The .cpp files clang-tidy checks: all of desktop/src/*.cpp, or those
# TIDY_FILES names ("none": no file). ci.yml's Changed files job sets it on a
# pull request to the .cpp files the pull request changes, or to "all" when
# it changes what every file is checked against (a header, .clang-tidy, this
# script, the workflow, the build dependencies); main, tags and every other
# run check all of them. A name that isn't an existing desktop/src/*.cpp
# file of plain characters means all of them.
tidy_files() {
  case ${TIDY_FILES:-all} in
    all) printf '%s\n' desktop/src/*.cpp; return ;;
    none) return ;;
  esac
  set -f  # (the names as given, never as patterns)
  # shellcheck disable=SC2086  # one file name per word
  names=$(printf '%s\n' $TIDY_FILES)
  set +f
  if printf '%s\n' "$names" | grep -qvxE 'desktop/src/[A-Za-z0-9_][A-Za-z0-9_.-]*\.cpp'; then
    printf '%s\n' desktop/src/*.cpp
    return
  fi
  for f in $names; do
    [ -f "$f" ] || { printf '%s\n' desktop/src/*.cpp; return; }
  done
  printf '%s\n' "$names"
}

lint_cpp() {
  echo "== clang-format"
  "${CLANG_FORMAT:-clang-format}" --version
  # (`set -e` is off inside a function called as `lint_cpp || status=1`, so
  # each failure returns explicitly.)
  "${CLANG_FORMAT:-clang-format}" --dry-run --Werror desktop/src/*.cpp desktop/src/*.h || return 1
  echo "== clang-tidy"
  files=$(tidy_files)
  all=$(printf '%s\n' desktop/src/*.cpp | wc -l)
  if [ -z "$files" ]; then
    echo "clang-tidy: no .cpp file to check (TIDY_FILES=none: this pull request changes none, and none of what they're checked against)"
    return 0
  fi
  echo "clang-tidy: $(printf '%s\n' "$files" | wc -l) of $all .cpp files"
  "${CLANG_TIDY:-clang-tidy}" --version | sed -n 2p
  # The same headers the build compiles against (build.rs: Qt's modules
  # and FFmpeg), as system headers so their own findings don't count.
  TIDY_FLAGS=$(pkg-config --cflags Qt6Core Qt6Gui Qt6Qml Qt6Quick Qt6QuickControls2 Qt6Multimedia \
    Qt6WebEngineQuick libavfilter libavformat libavcodec libavutil libswscale) || return 1
  TIDY_FLAGS=$(printf '%s\n' "$TIDY_FLAGS" | sed 's/-I/-isystem /g')
  export TIDY_FLAGS
  rm -f target/clang-tidy.*.log
  # shellcheck disable=SC2016  # expanded by the inner shell, once per file
  printf '%s\n' "$files" | xargs -P "$jobs" -n 1 sh -c \
    '${CLANG_TIDY:-clang-tidy} --quiet "$0" -- -std=c++20 -fPIC -Idesktop/src $TIDY_FLAGS \
       > "target/clang-tidy.$(basename "$0").log" 2>&1 \
       || echo "error: clang-tidy failed on $0" >> "target/clang-tidy.$(basename "$0").log"'
  cat target/clang-tidy.*.log | grep -v 'warnings generated' > target/clang-tidy.log || true
  cat target/clang-tidy.log
  if grep -qE '(warning|error):' target/clang-tidy.log; then
    echo "::error::clang-tidy found problems (above)"
    return 1
  fi
}

lint_js() {
  echo "== ESLint"
  if [ ! -x tools/lint/node_modules/.bin/eslint ]; then
    echo "ESLint isn't installed: run npm ci --prefix tools/lint" >&2
    return 1
  fi
  tools/lint/node_modules/.bin/eslint --version
  tools/lint/node_modules/.bin/eslint --max-warnings 0 .
}

lint_sh() {
  echo "== ShellCheck"
  "${SHELLCHECK:-shellcheck}" --version | sed -n 2p
  shell_scripts | xargs "${SHELLCHECK:-shellcheck}"
}

lint_py() {
  echo "== Ruff"
  "${RUFF:-ruff}" --version
  "${RUFF:-ruff}" check . || return 1
  # OST Sans (tools/fonts/build_ost_sans.py): the shipped files are the
  # built ones, and their widths match Segoe UI's (TASK-0727).
  python3 -m unittest tools/fonts/test_ost_sans.py || return 1
  # The virtual FIDO2 key's authenticator and CTAPHID framing (no device or root needed).
  python3 -m unittest tools/testinfra/fidokey/test_fidokey.py || return 1
  # The harness's args-file runner (tools/testinfra/harness/ost-run-args.sh, TASK-0835).
  python3 -m unittest tools/testinfra/harness/test_ost_run_args.py || return 1
  # The overlap scan's pixel checks (bleed.py, seethrough.py) over synthetic windows. They need
  # Pillow (python3-pil), which the lint venv (Ruff only) hasn't: the system interpreter runs them.
  /usr/bin/python3 -m unittest tools/testinfra/overlap/test_bleed.py tools/testinfra/overlap/test_seethrough.py
}

lint_cov() {
  echo "== Test code left out of coverage"
  # The checker's own tests first (tools/lint/test_coverage_off.py).
  python3 -m unittest tools/lint/test_coverage_off.py || return 1
  python3 tools/lint/coverage_off.py
}

lint_spdx() {
  echo "== SPDX headers"
  # The tool's own tests first: where the header goes and how --fix moves
  # the living documents' line citations (tools/ci/test_spdx_headers.py).
  python3 -m unittest tools/ci/test_spdx_headers.py || return 1
  python3 tools/ci/spdx_headers.py
}

lint_apt() {
  echo "== apt installs"
  sh tools/lint/apt_installs.sh
}

lint_changelog() {
  echo "== Changelog entries are fragments in changelog.d"
  # The assembler's own tests first (tools/ci/test_changelog.py).
  python3 -m unittest tools/ci/test_changelog.py || return 1
  python3 tools/ci/changelog.py check
}

lint_apt() {
  echo "== apt installs"
  sh tools/lint/apt_installs.sh
}

lint_qmltext() {
  echo "== QML strings the tests read"
  # Rust and node tests read QML files as text; a rename that changes no
  # behaviour fails them late, in harness-tests or the node tests (#929,
  # lint round 3c; TASK-1106). Every string a test reads that a QML file it names had
  # at the base and no longer has (tools/lint/qml_text_strings.py, its tests
  # first). Needs the base's history: CI runs it in Changed files.
  python3 -m unittest tools/lint/test_qml_text_strings.py || return 1
  python3 tools/lint/qml_text_strings.py
}

lint_tasks() {
  echo "== Task files name no later task"
  # The checker's own tests first (tools/lint/test_task_refs.py).
  python3 -m unittest tools/lint/test_task_refs.py || return 1
  python3 tools/lint/task_refs.py
}

[ $# -gt 0 ] || set -- all
mkdir -p target
status=0
for part in "$@"; do
  case $part in
    all) for p in qml cpp js sh py cov spdx tasks qmltext changelog apt; do "lint_$p" || status=1; done ;;
    qml|cpp|js|sh|py|cov|spdx|tasks|qmltext|changelog|apt) "lint_$part" || status=1 ;;
    *) echo "unknown part: $part (qml, cpp, js, sh, py, cov, spdx, tasks, qmltext, changelog, apt or all)" >&2; exit 2 ;;
  esac
done
exit $status
