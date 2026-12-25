#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# OpenSSL 3 for systems that don't have it (TASK-0989): Fedora 45 and Ubuntu
# 26.10 moved to OpenSSL 4 and keep version 3 in a package of its own
# (openssl3-libs, libssl3t64), which a fresh install lacks. ost-desktop,
# teams-cli and the bundled FFmpeg link libssl.so.3 and libcrypto.so.3.
#
#   sh desktop/packaging/appimage-openssl3.sh <AppDir> <source dir>
#
# Puts the build system's own libssl3t64 libraries (the Ubuntu 26.04 package
# the build links against; only libssl.so.3 and libcrypto.so.3) in
# <AppDir>/usr/lib/openssl3, a folder nothing's RUNPATH names, with a probe
# linked against exactly those two (openssl3-probe.c). AppRun
# (build-appimage.sh) lists the probe with the system's loader and puts the
# folder on the library path only when the system has no OpenSSL 3: everyone
# else keeps the system's, with its fixes and its configuration. A release
# carries the libssl3t64 of its build, so updating OST updates the copy
# (BUNDLED-LIBRARIES.md, the bundled-libraries SBOM and the VEX list it).
set -eu
A=$1
SRC=$2
D="$A/usr/lib/openssl3"
rm -rf "$D"
mkdir -p "$D"
ver=$(dpkg-query -W -f='${Version}' libssl3t64:amd64 2>/dev/null || dpkg-query -W -f='${Version}' libssl3t64)
[ -n "$ver" ] || { echo "error: libssl3t64 isn't installed on the build system" >&2; exit 1; }
for f in libssl.so.3 libcrypto.so.3; do
  p=$(dpkg -L libssl3t64 | grep "/$f\$" | head -n 1)
  [ -n "$p" ] && [ -f "$p" ] || { echo "error: libssl3t64 has no $f" >&2; exit 1; }
  install -m644 "$(readlink -f "$p")" "$D/$f"
done
# Compiled from its folder by a relative name, so no build path goes into it
# (the reproducible-build check builds in two places).
probe=$(cd "$D" && pwd)/probe
(cd "$SRC/desktop/packaging" && cc -O2 -o "$probe" openssl3-probe.c -Wl,--no-as-needed -lssl -lcrypto -Wl,--as-needed)
chmod 755 "$D/probe"
# The probe needs those two and the C library, nothing else: any other
# missing library would read as "no OpenSSL 3".
needed=$(readelf -d "$D/probe" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p' | LC_ALL=C sort | tr '\n' ' ')
[ "$needed" = "libc.so.6 libcrypto.so.3 libssl.so.3 " ] \
  || { echo "error: the OpenSSL 3 probe needs '$needed', not exactly libc.so.6, libcrypto.so.3 and libssl.so.3" >&2; exit 1; }
# The copy is whole: with only the folder on the path, the probe and OST's
# binaries take both from it (libssl.so.3 needs libcrypto.so.3 beside it).
ld=/lib64/ld-linux-x86-64.so.2
for b in "$D/probe" "$A/usr/bin/ost-desktop" "$A/usr/bin/teams-cli"; do
  [ -f "$b" ] || continue
  for f in libssl.so.3 libcrypto.so.3; do
    got=$(LD_LIBRARY_PATH="$D" "$ld" --list "$b" | sed -n "s|^[[:space:]]*$f => \([^ ]*\) .*|\1|p")
    [ "$got" = "$D/$f" ] || { echo "error: with $D on the library path, $(basename "$b") takes $f from '$got'" >&2; exit 1; }
  done
done
line="OpenSSL 3 for systems without it: libssl3t64 $ver (libssl.so.3 $(sha256sum < "$D/libssl.so.3" | cut -c1-16), libcrypto.so.3 $(sha256sum < "$D/libcrypto.so.3" | cut -c1-16)) in usr/lib/openssl3"
echo "$line"
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then echo "$line" >> "$GITHUB_STEP_SUMMARY"; fi
