#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# CI's one way to install packages with apt, in every workflow, container
# job or hosted runner (tools/lint/apt_installs.sh fails on any other):
#
#   sh tools/ci/apt-install.sh install -y -q --no-install-recommends <packages>
#   sh tools/ci/apt-install.sh satisfy -y -q --no-install-recommends "<deps>"
#
# (the arguments are apt-get's; as root, or through sudo on a hosted runner,
# after tools/ci/apt-mirror.sh in a container job). Each try runs
# `apt-get update`, tools/ci/apt-prefetch.sh (the files fetched eight at a
# time, each with its own time limit, from archive.ubuntu.com when the
# mirror is slow) and then apt-get itself, each try within a time limit:
# OST_APT_TRY_LIMIT seconds, 300 on GitHub Actions (an install takes 1-2
# minutes there), none elsewhere. `apt-get update` and apt-prefetch.sh
# share one limit; once apt-prefetch.sh has run to its end, apt-get gets a
# limit of its own, so slow downloads never cut an install short and dpkg
# is only stopped when it hangs itself. (At most 2 limits per try, and one
# for `dpkg --configure -a` between tries: 40 minutes for three tries that
# all hang, against 25 before.) A try that fails or runs past the limit
# is followed by `dpkg --configure -a` and another try, up to OST_APT_TRIES
# (3); after the last one the step fails with an error saying what went
# wrong.
#
# Why: apt fetches one file at a time over one connection, and Azure's
# mirror sometimes serves a job at 25-110 kB/s (2026-12-23: #899's
# Reproducible build, all four attempts, in reproducible.yml's own
# install; 0.6.3's Release run, 26.10 package). Bytes keep arriving, so
# apt's own Acquire::http::Timeout never fires, and a 200 MB install would
# take over half an hour. The installs that went through apt-prefetch.sh
# were done in under a minute on the same runners.
#
# At the limit, before anything is stopped, it prints what was running
# (apt's download methods, dpkg, a package's maintainer script), apt's and
# dpkg's latest log lines and the downloads in progress, and says whether
# the try was still fetching or setting packages up. apt-get, and all it
# started, run in a session of their own, which is stopped as a whole.
#
# On GitHub Actions apt keeps the files it fetches in a folder of its own,
# OST_APT_KEEP_DIR (/var/cache/ost-apt/archives), until the install is
# over, so a later try fetches only what an earlier one didn't. Ubuntu's
# container images delete /var/cache/apt/archives/*.deb after every dpkg
# run and every `apt-get update` (/etc/apt/apt.conf.d/docker-clean), so
# there each try started from nothing: on 2026-12-23 a slow
# archive.ubuntu.com took 287 of a try's 300 s for build-deb.sh's 455 MB,
# and all three tries ran out the same way.
#
# The packages and where they come from don't change: apt reads the same
# sources and checks every file against Ubuntu's signed indexes, as before
# (apt-prefetch.sh checks the files it fetches the same way).
set -u
here=$(cd "$(dirname "$0")" && pwd)
verb=${1:?usage: apt-install.sh <apt-get arguments>, e.g. install -y -q <packages>}

if [ "${GITHUB_ACTIONS:-}" = true ] && [ "$(id -u)" != 0 ] && [ -z "${OST_APT_AS_ROOT:-}" ] && command -v sudo > /dev/null; then
  # (Hosted runners: passwordless sudo; the environment goes along, so
  # GITHUB_ACTIONS and the settings below still count. Elsewhere, as
  # build-deb.sh --deps by hand, it never asks for sudo itself.)
  OST_APT_AS_ROOT=1 exec sudo -E sh "$0" "$@"
fi
export DEBIAN_FRONTEND="${DEBIAN_FRONTEND:-noninteractive}"
if [ "${GITHUB_ACTIONS:-}" = true ]; then limit=${OST_APT_TRY_LIMIT:-300}; else limit=${OST_APT_TRY_LIMIT:-0}; fi
tries=${OST_APT_TRIES:-3}
# (Seconds per try waited before the next: 10, then 15.)
case "${OST_APT_RETRY_PAUSE:-5}" in *[!0-9]* | "") echo "::error::apt-install: OST_APT_RETRY_PAUSE is a whole number"; exit 2 ;; esac
case "$limit$tries" in *[!0-9]*) echo "::error::apt-install: OST_APT_TRY_LIMIT ($limit) and OST_APT_TRIES ($tries) are whole numbers"; exit 2 ;; esac
[ "$tries" -ge 1 ] || tries=1
# A lock held by another apt (a hosted runner's own updates) is waited for,
# not failed on; a server that sends nothing for 30 s is a failed fetch.
opts="-o Acquire::Retries=3 -o Acquire::http::Timeout=30 -o DPkg::Lock::Timeout=120"
# The kept files (see above); apt-prefetch.sh fetches into the same folder.
# (If it can't be made, apt uses its own as before.) Emptied at the end.
# Made here as apt has its own: owned by root and writable by no one else
# (apt-get trusts a cached file of the right size without checking its hash
# again, so only files apt-helper checked, in apt-prefetch.sh, or apt-get
# fetched itself go in), and partial/ owned by _apt, which downloads.
keep=""
if [ "${GITHUB_ACTIONS:-}" = true ]; then
  keep=${OST_APT_KEEP_DIR:-/var/cache/ost-apt/archives}
  if mkdir -p "$keep/partial" 2> /dev/null; then
    if [ "$(id -u)" = 0 ]; then
      chown root:root "$keep" && chmod 755 "$keep" && chown _apt:root "$keep/partial" && chmod 700 "$keep/partial" ||
        echo "apt-install: couldn't set $keep's owner and mode"
    fi
    opts="$opts -o Dir::Cache::Archives=$keep/"
    OST_APT_ARCHIVES=$keep
    export OST_APT_ARCHIVES
  else
    keep=""
  fi
fi
# (Also what a stopped apt-prefetch.sh left in partial/.)
forget() { [ -z "$keep" ] || { rm -f "$keep"/*.deb; find "$keep/partial" -name '*.deb' -delete; } 2> /dev/null || true; }
kept() { [ -z "$keep" ] || find "$keep" -maxdepth 1 -name '*.deb' | wc -l; }

say() { echo "apt-install: $*"; [ -z "${GITHUB_STEP_SUMMARY:-}" ] || echo "apt install: $*" >> "$GITHUB_STEP_SUMMARY" 2> /dev/null || true; }

# tree <pid>: the pid and every process under it, from /proc (apt-get
# runs dpkg in a session of its own: stopping apt-get's session alone
# could leave dpkg and a maintainer script running).
tree() {
  for d in /proc/[0-9]*; do
    # stat: pid (comm) state ppid ...; comm may hold spaces.
    rest=$(sed 's/^.*) //' "$d/stat" 2> /dev/null) || continue
    # shellcheck disable=SC2086  # its fields, one per word
    set -- $rest
    echo "${d#/proc/} ${2:-0}"
  done | awk -v root="$1" '{ up[$1] = $2 }
    END { found[root] = 1
          do { n = 0; for (p in up) if (!(p in found) && (up[p] in found)) { found[p] = 1; n++ } } while (n > 0)
          for (p in found) print p }'
}

# alive <pid>: running, not a zombie. (In a container whose first process
# is `tail -f /dev/null`, as GitHub's are, a stopped process's orphans stay
# zombies: nothing reaps them.)
alive() {
  kill -0 "$1" 2> /dev/null || return 1
  [ -r "/proc/$1/stat" ] || return 0
  case $(sed 's/^.*) //' "/proc/$1/stat" 2> /dev/null) in Z* | X* | "") return 1 ;; esac
}

# The try's processes, and any other apt or dpkg (one that holds apt's
# lock: a hosted runner's own updates), with ps or, in a container without
# procps, from /proc. Others are told by their command: apt-get, apt,
# dpkg, apt-helper, an apt download method or a maintainer script, or
# unattended-upgrade(s) and apt.systemd.daily run by an interpreter.
others='^([^ ]*/)?(apt-get|apt|dpkg|apt-helper|unattended-upgrades?)( |$)|^[^ ]*/usr/lib/apt/methods/|^[^ ]+ [^ ]*(apt[.]systemd[.]daily|unattended-upgrades?|/var/lib/dpkg/info/)'
processes() {
  mine=" $(tree "${pid:-0}" | tr '\n' ' ') "
  # (OST_APT_NO_PS: as a container without procps, for the tests.)
  if [ -z "${OST_APT_NO_PS:-}" ] && command -v ps > /dev/null; then
    ps -eo pid,ppid,sid,etime,stat,args 2> /dev/null |
      awk -v mine="$mine" -v others="$others" '{ cmd = $0; sub(/^ *([^ ]+ +){5}/, "", cmd) }
        NR == 1 || index(mine, " " $1 " ") || cmd ~ others' && return
  fi
  echo "    PID    PPID     SID STAT COMMAND"
  for d in /proc/[0-9]*; do
    [ -r "$d/cmdline" ] || continue
    cmd=$(tr '\0\n' '  ' < "$d/cmdline" 2> /dev/null)
    [ -n "$cmd" ] || continue
    rest=$(sed 's/^.*) //' "$d/stat" 2> /dev/null)
    # shellcheck disable=SC2086  # its fields, one per word
    set -- $rest
    case $mine in
      *" ${d#/proc/} "*) ;;
      *) printf '%s\n' "$cmd" | grep -qE "$others" || continue ;;
    esac
    printf '%7s %7s %7s %-4s %s\n' "${d#/proc/}" "${2:-?}" "${4:-?}" "${1:-?}" "$cmd"
  done
}

# Called at the limit, while the try is still running.
report() {
  echo "::group::apt-install: what was running when try $try reached its ${limit}s limit"
  procs=$(processes)
  printf '%s\n' "$procs"
  # (dpkg's log from this run on, not the image's own installs.)
  since=""
  [ ! -s /var/log/dpkg.log ] || since=$(awk -v s="$began" '$1 " " $2 >= s' /var/log/dpkg.log | tail -n 15)
  [ -z "${since:-}" ] || printf -- '--- dpkg.log since this step began\n%s\n' "$since"
  [ ! -s /var/log/apt/term.log ] || { echo "--- the last lines of /var/log/apt/term.log"; tail -n 15 /var/log/apt/term.log; }
  partial=$(find "${keep:-/var/cache/apt/archives}/partial" -name '*.deb' -printf '%10s bytes so far  %f\n' 2> /dev/null | tail -n 15)
  [ -z "$partial" ] || printf -- '--- downloads in progress (%s)\n%s\n' "${keep:-/var/cache/apt/archives}/partial" "$partial"
  echo "::endgroup::"
  # dpkg or a maintainer script running: packages were being set up;
  # otherwise apt was still fetching (or waiting for a lock or an index).
  if printf '%s\n' "$procs" | grep -qE '/usr/bin/dpkg|(^| )dpkg |/var/lib/dpkg/info/|/usr/share/debconf/frontend'; then
    phase="while setting packages up (dpkg)"
  elif printf '%s\n' "$procs" | grep -qE '/usr/lib/apt/methods/|apt-helper|apt-prefetch'; then
    phase="while still fetching packages"
  else
    phase="with no download or dpkg running"
  fi
}

# bounded <stage> <command...>: runs the command (in a session of its own
# where setsid is there); at the try's deadline, reports and stops it and
# every process under it. Returns the command's status, or 124 when it was
# stopped.
bounded() {
  stage=$1
  shift
  if [ "$limit" = 0 ]; then "$@"; return; fi
  left=$((deadline - $(date +%s)))
  if [ "$left" -le 0 ]; then
    echo "apt-install: try $try reached its ${limit}s limit before $stage"
    phase="before $stage could start"
    return 124
  fi
  if command -v setsid > /dev/null; then setsid -w "$@" & else "$@" & fi
  pid=$!
  while kill -0 "$pid" 2> /dev/null; do
    if [ "$(date +%s)" -ge "$deadline" ]; then
      echo "apt-install: try $try reached its ${limit}s limit in $stage"
      report
      # (The list first: once their parent is gone, they're no longer
      # under it.)
      all=$(tree "$pid")
      # shellcheck disable=SC2086  # one pid per word
      kill -TERM "-$pid" $all 2> /dev/null
      n=0
      while [ "$n" -lt 15 ]; do
        left=""
        for p in $all; do alive "$p" && left="$left $p"; done
        [ -n "$left" ] || break
        sleep 1
        n=$((n + 1))
      done
      # shellcheck disable=SC2086  # one pid per word
      [ -z "$left" ] || kill -KILL "-$pid" $left 2> /dev/null
      wait "$pid" 2> /dev/null
      return 124
    fi
    sleep 1
  done
  wait "$pid"
}

# A job that is cancelled takes apt's session with it.
trap '[ -z "${pid:-}" ] || kill -TERM "-$pid" $(tree "$pid") 2> /dev/null; forget; exit 130' INT TERM

began=$(date '+%Y-%m-%d %H:%M:%S')
try=1
history=""
while :; do
  deadline=$(($(date +%s) + limit))
  phase=""
  # shellcheck disable=SC2086  # apt's options, one per word
  bounded "apt-get update" apt-get $opts update -q
  rc=$?
  if [ "$rc" = 0 ]; then
    if [ -f "$here/apt-prefetch.sh" ]; then
      # (It always exits 0: what it doesn't fetch, apt-get does.)
      bounded "apt-prefetch.sh" sh "$here/apt-prefetch.sh" "$@"
      rc=$?
      [ "$rc" = 124 ] || rc=0
      # (The install's own limit: see above.)
      [ "$rc" != 0 ] || deadline=$(($(date +%s) + limit))
    fi
    if [ "$rc" = 0 ]; then
      # shellcheck disable=SC2086  # apt's options, one per word
      bounded "apt-get $verb" apt-get $opts "$@"
      rc=$?
    fi
  fi
  if [ "$rc" = 0 ]; then
    [ "$try" = 1 ] || say "apt-get $verb went through on try $try of $tries ($history)"
    forget
    exit 0
  fi
  if [ "$rc" = 124 ]; then what="ran past its ${limit}s limit ${phase:-while still fetching packages}"; else what="failed (exit $rc)"; fi
  history="${history:+$history; }try $try $what"
  if [ "$try" -ge "$tries" ]; then
    echo "::error::apt-install: apt-get $verb didn't go through in $tries tries: $history. What was running at each limit is in the log above."
    say "apt-get $verb failed: $history"
    forget
    exit 1
  fi
  echo "::warning::apt-install: apt-get $verb $what (try $try of $tries); finishing what dpkg had begun and trying again${keep:+, with the $(kept) files fetched so far}"
  # Packages unpacked but not set up when the try stopped are set up now
  # (the next apt-get refuses to run until they are).
  deadline=$(($(date +%s) + limit))
  bounded "dpkg --configure -a" dpkg --configure -a || echo "apt-install: dpkg --configure -a exited $?; the next try goes ahead anyway"
  # A package whose unpacking was stopped is left "reinst-required"
  # (dpkg-query's third status letter R): dpkg refuses to set it up and
  # apt-get to go on until it is unpacked again, from the kept files.
  bad=$(dpkg-query -W -f '${db:Status-Abbrev} ${binary:Package}\n' 2> /dev/null | awk 'substr($1, 3, 1) == "R" { print $2 }' | tr '\n' ' ')
  if [ -n "$bad" ]; then
    echo "apt-install: unpacking again what dpkg was stopped in the middle of: $bad"
    # shellcheck disable=SC2086  # apt's options and the packages, one per word
    bounded "apt-get install --reinstall" apt-get $opts install --reinstall -y -q $bad ||
      echo "apt-install: apt-get install --reinstall exited $?; the next try goes ahead anyway"
  fi
  # (What a stopped apt-prefetch.sh left in partial/ is no download in
  # progress: its folders go.)
  [ -z "$keep" ] || { find "$keep/partial" -mindepth 2 -delete; find "$keep/partial" -mindepth 1 -maxdepth 1 -type d -empty -delete; } 2> /dev/null || true
  try=$((try + 1))
  sleep $((try * ${OST_APT_RETRY_PAUSE:-5}))
done
