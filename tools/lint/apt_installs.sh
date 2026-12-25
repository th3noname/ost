#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# CI installs packages with apt only through tools/ci/apt-install.sh, which
# gives each try a time limit, tries three times and says what hung: a
# plain `apt-get install` (or satisfy, upgrade, build-dep; or `apt
# install`) in a workflow or in a script CI runs from desktop/packaging or
# tools/ci is a finding, with its file and line. Comments, apt-get's other
# commands (update, source) and the same words inside a message or a
# pattern are not. Run from the top of the repository (tools/lint/lint.sh
# apt; its tests are in tools/ci/test_apt_install.sh).
set -eu
files=$(find .github/workflows -name '*.yml' 2> /dev/null; find desktop/packaging tools/ci -maxdepth 1 -name '*.sh' \
  ! -name apt-install.sh ! -name test_apt_install.sh 2> /dev/null)
[ -n "$files" ] || { echo "apt_installs: no workflow or CI script found here (run from the top of the repository)"; exit 2; }
# The command word: at the start of a command (a line, after ; & | ( { or
# a quote, or after then/do/else/exec/run:), after any VAR=value words,
# env and sudo (with its options), then apt-get's or apt's options.
start="(^|[;&|({'\"]|\\b(then|do|else|exec|run:))[[:space:]]*"
assign="([A-Za-z_][A-Za-z0-9_]*=[^[:space:]]*[[:space:]]+)*"
sudo="(sudo([[:space:]]+-[A-Za-z]+)*[[:space:]]+$assign)?"
opts="([[:space:]]+(-o[[:space:]]*[^[:space:]]+|-[A-Za-z-]+))*"
verbs="(install|satisfy|reinstall|upgrade|dist-upgrade|full-upgrade|build-dep)([[:space:]]|['\"]|\$)"
pattern="$start(env[[:space:]]+)?$assign${sudo}apt(-get)?${opts}[[:space:]]+$verbs"
# shellcheck disable=SC2086  # one file name per word
found=$(grep -nHE "$pattern" $files | grep -vE '^[^:]*:[0-9]+:[[:space:]]*#' || true)
if [ -n "$found" ]; then
  printf '%s\n' "$found"
  n=$(printf '%s\n' "$found" | wc -l)
  echo "::error::$n plain apt install(s): CI installs packages with sh tools/ci/apt-install.sh <apt-get arguments> (a time limit per try, three tries, and a report of what hung)"
  exit 1
fi
echo "apt_installs: every apt install in the workflows and CI scripts goes through tools/ci/apt-install.sh"
