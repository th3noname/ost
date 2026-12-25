#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# Calls' own DTLS-SRTP and SRTP against OpenSSL 4 (TASK-0989): Fedora 45's and
# Ubuntu 26.10's .rpm and .deb link the system's OpenSSL 4, and the echo call
# a package test could make keys SRTP with SDES, never with DTLS. This builds
# the engine's library tests against the system's OpenSSL (it must be 4: the
# test binary has to link libssl.so.4) and runs the webrtc_audio,
# datachannel, e2ee and srtp tests: a real DTLS handshake with use_srtp and
# the exporter between two local endpoints, a 1:1 call carrying Opus both
# ways, the data line in its DTLS session, and AEAD-GCM SRTP through OpenSSL.
#
#   sh tools/ci/dtls-openssl4.sh
#
# CI runs it in its Ubuntu 26.10 job when Cargo.lock, src/tls.rs or
# src/calling/ change; the release workflow runs it on every run.
set -eu
# --color never: CI sets CARGO_TERM_COLOR=always, and the colour codes around
# "Executable" would leave the path below empty.
log=$(mktemp)
trap 'rm -f "$log"' EXIT
cargo test --color never --locked --lib --features audio --no-run > "$log" 2>&1 || { cat "$log"; exit 1; }
b=$(sed -n 's|.*Executable unittests src/lib.rs (\(.*\))$|\1|p' "$log" | tail -n 1)
[ -n "$b" ] && [ -x "$b" ] || { cat "$log"; echo "error: no test binary for src/lib.rs in cargo's output" >&2; exit 1; }
ssl=$(ldd "$b" | sed -n 's/^[[:space:]]*\(libssl\.so\.[0-9]*\) => .*/\1/p')
[ "$ssl" = libssl.so.4 ] || { echo "error: the tests link '${ssl:-no libssl}', not OpenSSL 4's libssl.so.4: this check needs a system with OpenSSL 4" >&2; exit 1; }
# The handshake test must be among them (a renamed test would otherwise
# leave only the rest).
"$b" --list calling::webrtc_audio 2>/dev/null | grep -q 'dtls_handshake_between_two_local_endpoints: test' \
  || { echo "error: calling::webrtc_audio has no dtls_handshake_between_two_local_endpoints test" >&2; exit 1; }
echo "OpenSSL $(ldd "$b" | sed -n 's/^[[:space:]]*libssl\.so\.4 => \([^ ]*\) .*/\1/p'): $b"
"$b" calling::webrtc_audio calling::datachannel calling::e2ee calling::srtp
