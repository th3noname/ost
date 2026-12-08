#!/usr/bin/env bash
# Runs cargo with machine-friendly limits. Use it for EVERY build/test/check:
#   tools/cargo-safe.sh build -p ost-gpui
# - one cargo at a time machine-wide (flock; others wait),
# - at most 4 parallel jobs, 4 CPUs, 6 GiB RAM (systemd user scope; an
#   out-of-memory build fails instead of freezing the desktop), nice 15,
# - one shared target dir (the main checkout's), also from git worktrees.
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
here="$(cd "$(dirname "$0")" && pwd)"
main="$(cd "$(git -C "$here" rev-parse --path-format=absolute --git-common-dir)/.." && pwd)"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$main/target}"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
lock="${XDG_RUNTIME_DIR:-/tmp}/ost-gpui-build.lock"
# In a git worktree, a successful build's binary is copied (still under
# the lock) to <worktree>/.bin/ost-gpui, so worktrees sharing the target
# dir never run each other's binary (gpui-shot.sh prefers that copy).
top="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
copy=""
if [ "$top" != "$main" ] && [ "${1:-}" = build ]; then copy="$top/.bin"; fi
exec flock "$lock" bash -c '
  systemd-run --user --scope --quiet -p MemoryMax=6G -p MemorySwapMax=512M -p CPUQuota=400% \
    nice -n 15 cargo "$@" || exit $?
  if [ -n "'"$copy"'" ] && [ -x "$CARGO_TARGET_DIR/debug/ost-gpui" ]; then
    mkdir -p "'"$copy"'" && cp "$CARGO_TARGET_DIR/debug/ost-gpui" "'"$copy"'/ost-gpui"
  fi' cargo-safe "$@"
