#!/bin/sh
# Run OST's tests under the sanitizers (docs/security/unsafe-audit.md).
#
#   contrib/sanitizers.sh asan   # Rust + C/C++ under AddressSanitizer, the
#                                # C++ glue also under UndefinedBehaviorSanitizer
#   contrib/sanitizers.sh miri   # the pure-Rust modules under Miri
#
# From the repository root, with nightly Rust (rust-src and miri
# components), clang, and the desktop's build dependencies installed
# (desktop/packaging/build-deb.sh --deps-only). SANITIZER_TOOLCHAIN picks
# the nightly (default "nightly"); CARGO_BUILD_JOBS limits the build.
#
# asan: the engine's library tests (with its audio and video C++ bridges),
# the video effects' tests (ost-vfx) and the desktop's tests are built with
# -Zsanitizer=address and a std rebuilt to match (-Zbuild-std); then a
# test-harness ost-desktop built the same way runs its offscreen checks of
# the C++ glue: the video tiles (--video-item-test, left to right and right
# to left; src/videonode.cpp) and the glue's QML items (--glue-test;
# src/richtext.cpp, src/webengine.cpp). Every C and C++ file the build compiles,
# the desktop's Qt glue (desktop/src/*.cpp, cxx and cxx-qt's bridges) and
# the WebRTC audio-processing bridge (src/calling/native/apm.cpp) among
# them, is compiled by clang with -fsanitize=address,undefined. Qt and the
# system libraries are not instrumented. UBSan's handlers come from the
# ASan runtime rustc links; -fsanitize=vptr is left out because its C++
# type-info runtime is not part of it. Any report fails the run.
#
# miri: the modules that are plain Rust with no FFI (SRTP, the SDP
# compressor, TWCC, RTP/RTCP parsing, the text helpers, the desktop's link
# gate) run under Miri, which checks every unsafe operation in them and in
# the dependencies they call (aliasing, bounds, alignment, uninitialized
# memory, leaks).
set -eu
mode=${1:?usage: contrib/sanitizers.sh asan|miri}
toolchain=${SANITIZER_TOOLCHAIN:-nightly}
cd "$(dirname "$0")/.."
host=$(rustc "+$toolchain" -vV | sed -n 's/^host: //p')

case "$mode" in
asan)
  # --target keeps the sanitizer off build scripts and proc macros, which
  # run in the compiler and must not be instrumented.
  flags="-Zsanitizer=address -Cforce-frame-pointers=yes -Cdebug-assertions=yes"
  export RUSTFLAGS="$flags" RUSTDOCFLAGS="$flags"
  export CC=clang CXX=clang++
  common="-fsanitize=address -fno-omit-frame-pointer -g"
  ub="-fsanitize=undefined -fno-sanitize=vptr -fno-sanitize-recover=undefined"
  export CFLAGS="$common $ub" CXXFLAGS="$common $ub"
  # Leaks: Qt and the system libraries keep one-time allocations for the
  # life of the process, so leak checking is off; Miri checks the Rust
  # side's leaks. Container overflow needs every library instrumented.
  export ASAN_OPTIONS="${ASAN_OPTIONS:-detect_leaks=0:detect_container_overflow=0:detect_odr_violation=0:abort_on_error=1:strict_string_checks=1:detect_stack_use_after_return=1}"
  export UBSAN_OPTIONS="${UBSAN_OPTIONS:-print_stacktrace=1:halt_on_error=1}"
  export QT_QPA_PLATFORM=offscreen
  set -x
  # The SVG renderer's time bound (2 s, a guard against exponential
  # <use> expansion) doesn't hold at ASan's speed; plain CI keeps it.
  cargo "+$toolchain" test -Zbuild-std --target "$host" --locked --features audio,video --lib -- \
    --skip svg::tests::many_uses_of_a_big_shape_stay_bounded
  # Copilot's code sandbox (ka_sandbox) is left out: its child caps its
  # data size and forbids most system calls, so ASan's shadow memory and
  # runtime can't start in it (the child aborts). It has no C++ of its own.
  cargo "+$toolchain" test -Zbuild-std --target "$host" --locked -p ost-desktop --bins -- \
    --skip ka_sandbox::
  cargo "+$toolchain" test -Zbuild-std --target "$host" --locked -p ost-vfx --lib
  # The offscreen checks, with Qt Quick's software renderer (no GPU), in a
  # home of their own (they sign nothing in and reach no network).
  cargo "+$toolchain" build -Zbuild-std --target "$host" --locked -p ost-desktop --features test-harness
  bin="target/$host/debug/ost-desktop"
  scratch=$(mktemp -d)
  trap 'rm -rf "$scratch"' EXIT
  mkdir -m 700 "$scratch/run"
  for check in "--video-item-test=$scratch/video" "--video-item-test=$scratch/video-rtl --video-item-test-rtl" --glue-test; do
    # shellcheck disable=SC2086  # $check is the flags, split on purpose
    env HOME="$scratch" XDG_RUNTIME_DIR="$scratch/run" XDG_CONFIG_HOME="$scratch/config" XDG_STATE_HOME="$scratch/state" \
      XDG_CACHE_HOME="$scratch/cache" XDG_DATA_HOME="$scratch/data" BROWSER=/bin/true QT_QUICK_BACKEND=software \
      timeout -k 10 900 "$bin" $check
  done
  ;;
miri)
  # Isolation off only for the clock: a few of these tests read the time.
  export MIRIFLAGS="${MIRIFLAGS:--Zmiri-disable-isolation -Zmiri-strict-provenance}"
  set -x
  cargo "+$toolchain" miri test --locked -p teams-cli --lib -- \
    calling::srtp:: calling::sdp_compress:: calling::twcc:: calling::rtp:: \
    calling::rtcp:: calling::datapacket:: text:: --skip api::
  cargo "+$toolchain" miri test --locked -p ost-desktop --bins -- link_gate::
  ;;
*)
  echo "contrib/sanitizers.sh: asan or miri" >&2
  exit 2
  ;;
esac
