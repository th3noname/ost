#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# Check that a release package's programs link the TLS library expected for
# it, and only that one (TASK-1006). All of OST's TLS goes through the
# library the programs link: HTTP (reqwest's native-tls), the WebSockets and
# calls' DTLS-SRTP. From 0.2.1 to 0.6.2 the openSUSE .rpm linked LibreSSL
# without anybody choosing it: the spec asked for pkgconfig(openssl), which
# Tumbleweed's libressl-devel provides too. This makes such a change fail
# the release instead of passing unnoticed.
#
#   sh desktop/packaging/check-tls-library.sh <package file name> <unpacked root>
#
# <package file name> names the package (its file name as released; for
# the Flatpak, "flatpak") and so the library expected:
#
#   Fedora 45 .rpm, Ubuntu 26.10 .deb         OpenSSL 4 (libssl.so.4)
#   openSUSE Tumbleweed .rpm, Ubuntu 26.04
#   and Debian forky .deb, AppImage (and the
#   tarball and AUR ost-bin, which carry it),
#   Flatpak (its KDE runtime)                 OpenSSL 3 (libssl.so.3)
#
# A package not in this list fails: a new format or distribution names its
# library here first. Every ELF file in the root's bin folders (usr/bin, or
# bin for the Flatpak) that links libssl or libcrypto must link exactly
# libssl.so.N and libcrypto.so.N of that library, with OpenSSL's symbol
# versions (OPENSSL_N.x), not LibreSSL's (LIBRESSL). The package's own
# programs must be among them: ost-desktop's .deb and .rpm ost-desktop,
# teams-cli's teams-cli, the AppImage and the Flatpak both. Nothing is run:
# readelf reads the files.
set -eu
name=$1
root=$2
case "$name" in
  *.fc45.*.rpm | *ubuntu26.10_*.deb) want=4 ;;
  *.suse.tw.*.rpm | *ubuntu26.04_*.deb | *debian.forky_*.deb | *.AppImage | flatpak) want=3 ;;
  *) echo "::error::$name: no TLS library is expected for it in check-tls-library.sh: name it there"; exit 1 ;;
esac
case "$name" in
  ost-desktop[-_]*) progs=ost-desktop ;;
  teams-cli[-_]*) progs=teams-cli ;;
  *) progs="ost-desktop teams-cli" ;;
esac
fail=0
found=""
for d in "$root/usr/bin" "$root/bin"; do
  [ -d "$d" ] || continue
  for f in "$d"/*; do
    [ -f "$f" ] && [ ! -L "$f" ] || continue
    # ELF files only ("\177ELF").
    [ "$(head -c 4 "$f" | od -An -c | tr -d ' ')" = '177ELF' ] || continue
    libs=$(readelf -d "$f" | sed -n 's/.*(NEEDED).*\[\(lib\(ssl\|crypto\)\.so[^]]*\)\]/\1/p' | sort | tr '\n' ' ')
    [ -n "$libs" ] || continue
    b=$(basename "$f")
    found="$found $b"
    if [ "$libs" != "libcrypto.so.$want libssl.so.$want " ]; then
      echo "::error::$name: $b links ${libs% }, not OpenSSL $want's libcrypto.so.$want and libssl.so.$want"
      fail=1
      continue
    fi
    vers=$(readelf -V "$f" | grep -oE 'OPENSSL_[0-9][0-9.]*|LIBRESSL[A-Z0-9_.]*' | sort -u | tr '\n' ' ')
    case "$vers" in
      *LIBRESSL*) echo "::error::$name: $b uses LibreSSL's symbols ($vers)"; fail=1 ;;
      "OPENSSL_$want."*) echo "  ok  $b links OpenSSL $want (${libs% }; ${vers% })" ;;
      *) echo "::error::$name: $b has no OpenSSL $want symbol versions (${vers:-none})"; fail=1 ;;
    esac
  done
done
for p in $progs; do
  case " $found " in
    *" $p "*) ;;
    *) echo "::error::$name: no $p linking libssl and libcrypto in $root/usr/bin or $root/bin"; fail=1 ;;
  esac
done
exit "$fail"
