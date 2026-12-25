#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# Tests for tools/ci/apt-install.sh, with a stand-in apt-get (and dpkg and
# sudo) that hangs as Azure's mirror made it hang: an install that hangs
# once goes through on the next try, one that always hangs fails after
# three with an error, and at each limit the wrapper says what was running
# and stops all of it. Then tools/lint/apt_installs.sh: it finds a plain
# `apt-get install` and passes the wrapper.
#
#   sh tools/ci/test_apt_install.sh
#
# OST_APT_INSTALL=<another copy> tests that copy instead (the red drill:
# a copy without the time limit fails here instead of hanging).
set -u
here=$(cd "$(dirname "$0")" && pwd)
top=$(cd "$here/../.." && pwd)
wrapper=${OST_APT_INSTALL:-$here/apt-install.sh}
t=$(mktemp -d)
trap '[ -n "${OST_APT_TEST_KEEP:-}" ] || rm -rf "$t"' EXIT
fails=0
fail() { echo "FAIL: $*"; fails=1; }

# The stand-ins. apt-get's install does what $t/mode says; its "download"
# runs under the name of one of apt's download methods (or, in the dpkg
# mode, of a package's maintainer script), as the real one would, so the
# wrapper's report can tell the two apart.
mkdir -p "$t/bin" "$t/usr/lib/apt/methods" "$t/var/lib/dpkg/info" "$t/apt-archives" "$t/slow"
# (Scripts, not links to sleep: Ubuntu 26.04's sleep is one program for
# all of coreutils, which refuses to run under another name.)
for f in "$t/usr/lib/apt/methods/http" "$t/var/lib/dpkg/info/weston.postinst"; do
  # shellcheck disable=SC2016  # the stand-in's own "$1"
  printf '#!/bin/sh\nsleep "$1"\nexit 0\n' > "$f"
  chmod +x "$f"
done
cat > "$t/bin/apt-get" << EOF
#!/bin/sh
t=$t
EOF
cat >> "$t/bin/apt-get" << 'EOF'
# (apt-prefetch.sh's question, as root on GitHub Actions: nothing to fetch.)
case " $* " in *" --print-uris "*) exit 0 ;; esac
arch=$t/apt-archives
for a; do
  case $a in
    update | install | satisfy) verb=$a ;;
    Dir::Cache::Archives=*) arch=${a#*=} ;;
  esac
done
case " $* " in *" --reinstall "*) verb=reinstall ;; esac
echo "apt-get ${verb:-?}" >> "$t/calls"
# (Unpacked again: dpkg-query no longer reports it.)
[ "${verb:-}" = reinstall ] && { rm -f "$t/reinst"; exit 0; }
# (As Ubuntu's container images do after every update and dpkg run, in
# apt's own folder: /etc/apt/apt.conf.d/docker-clean.)
rm -f "$t/apt-archives"/*.deb
[ "${verb:-}" = update ] && { echo "Hit:1 http://stand-in resolute InRelease"; exit 0; }
n=$(grep -c '^apt-get install' "$t/calls")
hang() {
  "$@" 300 &
  echo $! >> "$t/children"
  wait
  exit 100
}
case $(cat "$t/mode") in
  ok) ;;
  hang-once) [ "$n" -gt 1 ] || hang "$t/usr/lib/apt/methods/http" ;;
  # (apt-get runs dpkg in a session of its own.)
  hang-in-dpkg) [ "$n" -gt 1 ] || hang setsid "$t/var/lib/dpkg/info/weston.postinst" ;;
  always) hang "$t/usr/lib/apt/methods/http" ;;
  fail-once) [ "$n" -gt 1 ] || { echo "E: Failed to fetch http://stand-in/pool/x.deb  404  Not Found"; exit 100; } ;;
  # The first try fetches a file and then hangs; the next one needs it.
  # (With what a stopped apt-prefetch.sh leaves in partial/.)
  keep)
    if [ "$n" = 1 ]; then
      mkdir -p "$arch/partial/tmp.prefetch" && : > "$arch/weston_14.0.2-1_amd64.deb" && : > "$arch/partial/tmp.prefetch/libx_1_amd64.deb"
      hang "$t/usr/lib/apt/methods/http"
    fi
    [ -f "$arch/weston_14.0.2-1_amd64.deb" ] || { echo "E: weston_14.0.2-1_amd64.deb, fetched by try 1, is gone"; exit 100; }
    [ ! -e "$arch/partial/tmp.prefetch" ] || { echo "E: try 1's apt-prefetch.sh leftovers are still in partial/"; exit 100; }
    ;;
  # The first try is stopped while dpkg unpacks weston, which dpkg then
  # leaves "reinst-required": every later install fails until it is
  # unpacked again.
  half-unpacked)
    if [ "$n" = 1 ]; then : > "$t/reinst"; hang setsid "$t/var/lib/dpkg/info/weston.postinst"; fi
    [ ! -e "$t/reinst" ] || { echo "E: Sub-process /usr/bin/dpkg returned an error code (1)"; exit 100; }
    ;;
  # Setting up takes 7 of the try's 10 s (after an apt-prefetch.sh that took 6).
  slow-install) sleep 7 ;;
esac
echo "Setting up weston (14.0.2-1) ..."
EOF
printf '#!/bin/sh\necho "dpkg $*" >> %s/calls\n' "$t" > "$t/bin/dpkg"
# (dpkg-query's ${db:Status-Abbrev}: R third is reinst-required.)
printf '#!/bin/sh\necho "ii  libc6:amd64"\n[ ! -e %s/reinst ] || echo "iHR weston:amd64"\n' "$t" > "$t/bin/dpkg-query"
# (sudo as a hosted runner has it: the command, as is.)
# shellcheck disable=SC2016  # the stand-in's own "$1" and "$@"
printf '#!/bin/sh\necho sudo >> %s/calls\n[ "$1" = -E ] && shift\nexec "$@"\n' "$t" > "$t/bin/sudo"
chmod +x "$t/bin/"*

# run <mode> <expected status> [VAR=value...]: the wrapper with a 5 s
# limit, no pause between tries, and an outer limit that a wrapper
# without one runs into.
run() {
  mode=$1 want=$2
  shift 2
  echo "$mode" > "$t/mode"
  : > "$t/calls"
  : > "$t/children"
  if env -u GITHUB_STEP_SUMMARY -u OST_APT_AS_ROOT GITHUB_ACTIONS=true PATH="$t/bin:$PATH" \
       OST_APT_TRY_LIMIT=5 OST_APT_RETRY_PAUSE=0 OST_APT_KEEP_DIR="$t/kept-archives" "$@" timeout 60 sh "$wrapper" install -y -q --no-install-recommends weston \
       > "$t/out" 2>&1; then got=0; else got=$?; fi
  if [ "$got" != "$want" ]; then
    fail "$mode${1:+ ($*)}: exit $got, expected $want"
    sed 's/^/    /' "$t/out"
  else
    echo "ok: $mode${1:+ ($*)} -> $got"
  fi
}
count() { grep -c "^$1" "$t/calls"; }
# expect_count <what> <calls prefix> <n>
expect_count() {
  [ "$(count "$2")" = "$3" ] && return
  fail "$1: $(count "$2") x \"$2\", expected $3"
  sed 's/^/    /' "$t/out"
}
says() { grep -qF -- "$2" "$t/out" || { fail "$1: the log doesn't say \"$2\""; sed 's/^/    /' "$t/out"; }; }
# (A zombie is gone: in a container whose first process doesn't reap,
# as GitHub's, a stopped process's orphans stay zombies.)
none_left() {
  while read -r p; do
    [ -r "/proc/$p/stat" ] || continue
    case $(sed 's/^.*) //' "/proc/$p/stat") in Z* | X*) continue ;; esac
    fail "$1: a stopped try's process ($p) is still running"
    kill "$p"
  done < "$t/children"
}

run ok 0
expect_count ok 'apt-get install' 1
expect_count ok dpkg 0
# Not root, as on a hosted runner: once through sudo, and not again.
if [ "$(id -u)" != 0 ]; then
  [ "$(count sudo)" = 1 ] || fail "ok, not root: sudo ran $(count sudo) times, expected 1"
fi

run hang-once 0
expect_count hang-once 'apt-get install' 2
expect_count hang-once 'dpkg --configure -a' 1
says hang-once "try 1 reached its 5s limit in apt-get install"
says hang-once "what was running when try 1 reached its 5s limit"
says hang-once "usr/lib/apt/methods/http 300"
grep -q "awk:" "$t/out" && fail "hang-once: the process list failed: $(grep "awk:" "$t/out" | head -n 1)"
says hang-once "ran past its 5s limit while still fetching packages (try 1 of 3)"
none_left hang-once

# As in a container without procps: the list comes from /proc.
run hang-once 0 OST_APT_NO_PS=1
says "hang-once, from /proc" "usr/lib/apt/methods/http 300"
says "hang-once, from /proc" "ran past its 5s limit while still fetching packages (try 1 of 3)"
none_left "hang-once, from /proc"

run hang-in-dpkg 0
says hang-in-dpkg "ran past its 5s limit while setting packages up (dpkg) (try 1 of 3)"
none_left hang-in-dpkg

run always 1
expect_count always 'apt-get install' 3
expect_count always 'dpkg --configure -a' 2
says always "::error::apt-install: apt-get install didn't go through in 3 tries: try 1 ran past its 5s limit while still fetching packages; try 2 ran past"
none_left always

run fail-once 0
says fail-once "apt-get install failed (exit 100) (try 1 of 3)"

# What a try fetched is still there for the next one (in its own folder,
# which the container's update doesn't empty), and gone once it's over.
run keep 0
expect_count keep 'apt-get install' 2
says keep "trying again, with the 1 files fetched so far"
[ -z "$(find "$t/kept-archives" -name '*.deb')" ] || fail "keep: the kept files are still there after the install: $(find "$t/kept-archives" -name '*.deb')"

run half-unpacked 0
expect_count half-unpacked 'apt-get reinstall' 1
expect_count half-unpacked 'apt-get install' 2
says half-unpacked "unpacking again what dpkg was stopped in the middle of: weston:amd64"

# An apt-prefetch.sh that takes 6 of the try's 10 s (a slow mirror) leaves
# apt-get its own 10 s: the install's 7 s aren't cut short. (10 s, not the
# other tests' 5: bounded() looks once a second and the deadline is in
# whole seconds, so each stage needs 2 s to spare; together the two take
# 13, past the shared limit.)
cp "$wrapper" "$t/slow/apt-install.sh"
printf '#!/bin/sh\nsleep 6\n' > "$t/slow/apt-prefetch.sh"
real=$wrapper wrapper=$t/slow/apt-install.sh
run slow-install 0 OST_APT_TRY_LIMIT=10
wrapper=$real
expect_count slow-install 'apt-get install' 1
grep -q "reached its 10s limit" "$t/out" && fail "slow-install: the install was stopped: $(grep "reached its 10s limit" "$t/out" | head -n 1)"

# The lint: a plain install in a workflow or a CI script is found, with
# where it is; the wrapper, comments, apt-get's other commands and the
# words in a message or a pattern are not.
mkdir -p "$t/repo/.github/workflows" "$t/repo/tools/ci" "$t/repo/desktop/packaging"
cat > "$t/repo/.github/workflows/w.yml" << 'EOF'
jobs:
  a:
    steps:
      - run: |
          # apt-get install -y x (a comment)
          sh tools/ci/apt-install.sh install -y -q --no-install-recommends curl
          apt-get -o Acquire::Retries=3 update -q
          awk '/^sudo apt install/ { on = 1 }' docs/desktop.md
          echo "::error::docs/desktop.md has no sudo apt install line"
          apt-get source --download-only -q x
EOF
lint() {
  if (cd "$t/repo" && sh "$top/tools/lint/apt_installs.sh") > "$t/out" 2>&1; then got=0; else got=$?; fi
  [ "$got" = "$1" ] || { fail "lint ($2): exit $got, expected $1"; sed 's/^/    /' "$t/out"; }
  [ "$got" != "$1" ] || echo "ok: lint ($2) -> $got"
}
lint 0 "the wrapper and lookalikes"
# shellcheck disable=SC2016  # the lines as a workflow has them, unexpanded
for bad in \
  'DEBIAN_FRONTEND=noninteractive apt-get install -y -q curl' \
  'sudo DEBIAN_FRONTEND=noninteractive apt-get install -y curl' \
  'apt-get -o Acquire::Retries=3 install -y -q "$1" "$2"' \
  'apt-get update -q && apt-get satisfy -y "x (>= 1)"' \
  "docker run --rm img sh -c 'apt-get update -q >/dev/null && apt-get install -y openssl'" \
  'sudo apt install -y curl'; do
  cp "$t/repo/.github/workflows/w.yml" "$t/keep"
  printf '          %s\n' "$bad" >> "$t/repo/.github/workflows/w.yml"
  lint 1 "$bad"
  says "lint ($bad)" ".github/workflows/w.yml:11"
  cp "$t/keep" "$t/repo/.github/workflows/w.yml"
done
printf '#!/bin/sh\napt-get install -y x\n' > "$t/repo/desktop/packaging/s.sh"
lint 1 "a packaging script"
says "lint (a packaging script)" "desktop/packaging/s.sh:2"
rm "$t/repo/desktop/packaging/s.sh"
# Any workflow file, and an install inside an if in a run: block (as
# agent-build.yml's qml-tests kind had one, 2026-12-24).
cat > "$t/repo/.github/workflows/other.yml" << 'EOF'
jobs:
  b:
    steps:
      - run: |
          if [ "$KIND" = qml-tests ]; then
            DEBIAN_FRONTEND=noninteractive apt-get install -y -q --no-install-recommends qml6-module-qttest
          fi
EOF
lint 1 "another workflow"
says "lint (another workflow)" ".github/workflows/other.yml:6"
rm "$t/repo/.github/workflows/other.yml"
# A CI script's install in a { ...; } group (as app-steps.sh had one).
printf '#!/bin/sh\n{ apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq python3; } > /dev/null\n' > "$t/repo/tools/ci/x.sh"
lint 1 "a group in a CI script"
says "lint (a group in a CI script)" "tools/ci/x.sh:2"
rm "$t/repo/tools/ci/x.sh"
lint 0 "all clean again"

[ "$fails" = 0 ] && echo "all apt-install tests pass"
exit "$fails"
