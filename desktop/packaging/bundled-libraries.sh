#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# Write BUNDLED-LIBRARIES.md for an AppImage: every library it bundles, by
# the Ubuntu package each file came from, with that package's version and
# source package (the corresponding source, which the release attaches as
# ost-<version>-bundled-libraries-source.tar: fetch-bundled-sources.sh).
#
#   sh desktop/packaging/bundled-libraries.sh [--copyright] <AppDir> <version> <out md>
#
# <AppDir> is linuxdeploy's AppDir or an extracted AppImage (squashfs-root).
# Every bundled file (not OST's own binaries, nor the desktop entry, icon,
# metainfo and documentation under usr/share) is looked up in dpkg's file
# lists, so run it where the packages the AppImage was built from are
# installed, at the same versions (build-appimage.sh runs it right after
# linuxdeploy; bundled-sources.yml rebuilds an old release's environment).
# --copyright also installs each package's copyright file in
# <AppDir>/usr/share/doc/<package>/copyright and the licence texts those
# refer to in <AppDir>/usr/share/common-licenses.
set -eu
copyright=0
if [ "${1:-}" = --copyright ]; then copyright=1; shift; fi
A=$1
V=$2
OUT=$3
pkgs=$(mktemp)
trap 'rm -f "$pkgs" "$pkgs.files" "$pkgs.names" "$pkgs.upstream" "$pkgs.tmp" "$pkgs.rest"' EXIT
# Every bundled file, keyed as the system has it: a library by its name,
# Qt's plugins, QML modules, libexec, resources and translations by their
# path under qt6/ (usr/plugins/x/y.so is /usr/lib/<arch>/qt6/plugins/x/y.so).
(cd "$A/usr" && find . -path ./bin -prune -o -path ./share -prune -o -type f -print) | sed 's|^\./||' \
  | sort > "$pkgs.files"
# Libraries from an upstream release rather than Ubuntu (build-ffmpeg.sh's
# FFmpeg), each described by a usr/share/doc/<name>/BUILD-INFO: listed
# under "From upstream releases", not looked up in dpkg (Ubuntu's FFmpeg
# packages have files of the same names). Its files: are paths under usr/,
# or library names (lib/<name>).
: > "$pkgs.upstream"
for info in "$A"/usr/share/doc/*/BUILD-INFO; do
  [ -f "$info" ] || continue
  field() { sed -n "s/^$1: //p" "$info" | head -n 1; }
  name=$(field name) ver=$(field version) lic=$(field licence) url=$(field source) sum=$(field sha256) by=$(field built-by) files=$(field files)
  for x in "$name" "$ver" "$lic" "$url" "$sum" "$by" "$files"; do
    [ -n "$x" ] || { echo "error: $info misses a field (name, version, licence, source, sha256, built-by, files)" >&2; exit 1; }
  done
  case "$name" in [A-Z]*) ;; *) echo "error: $info: a component's name starts with a capital (Ubuntu packages' don't)" >&2; exit 1 ;; esac
  : > "$pkgs.tmp"
  for f in $files; do
    case "$f" in */*) ;; *) f=lib/$f ;; esac
    grep -qxF "$f" "$pkgs.files" || { echo "error: $info lists $f, which isn't bundled" >&2; exit 1; }
    echo "$f" >> "$pkgs.tmp"
  done
  grep -vxF -f "$pkgs.tmp" "$pkgs.files" > "$pkgs.rest" || true
  mv "$pkgs.rest" "$pkgs.files"
  # The first eight files, as for the packages.
  shown=$(awk '{ n++; if (n <= 8) { printf "%s%s", sep, $0; sep = ", " } } END { if (n > 8) printf " and %d more", n - 8 }' "$pkgs.tmp")
  printf '| %s | %s | %s | %s | %s | %s | %s |\n' "$name" "$ver" "$lic" "$url" "$sum" "$by" "$shown" >> "$pkgs.upstream"
done
# The package each one came from, from dpkg's file lists. OST's OpenSSL 3
# for systems without it (usr/lib/openssl3, appimage-openssl3.sh) is looked
# up by its file names: libssl3t64's.
for l in /var/lib/dpkg/info/*.list; do
  p=$(basename "$l" .list)
  sed "s|^|${p%%:*} |" "$l"
done | awk -v files="$pkgs.files" '
  BEGIN { while ((getline f < files) > 0) { k = f ~ /^lib\// ? substr(f, 5) : f; sub(/^openssl3\//, "", k); want[k] = f } }
  {
    path = $2; n = split(path, part, "/"); base = part[n]
    key = ""
    if (path ~ /\/lib\// && (base in want)) key = base
    else if ((i = index(path, "/qt6/")) > 0) { rest = substr(path, i + 5); if (rest in want) key = rest }
    if (key != "" && !(key in found)) { found[key] = $1; print $1, want[key] }
  }
  END { for (k in want) if (!(k in found)) print "-", want[k] }' | sort -u > "$pkgs"
grep -v '^- ' "$pkgs" | cut -d' ' -f1 | sort -u > "$pkgs.names"
[ -s "$pkgs.names" ] || { echo "error: found no package for the bundled libraries" >&2; exit 1; }
{
  echo "# Libraries bundled in OST $V's AppImage"
  echo
  echo "Unmodified Ubuntu 26.04 builds, linked dynamically (except those"
  echo "under \"From upstream releases\" below). Each package's"
  echo "copyright and licence terms are in usr/share/doc/<package>/copyright"
  echo "(the licence texts they refer to are in usr/share/common-licenses)."
  echo
  echo "The complete corresponding source of every one of them, its Ubuntu"
  echo "source package at the source version below (the .dsc, the original"
  echo "tarballs and Debian's changes), is attached to the same GitHub release"
  echo "as this AppImage: ost-$V-bundled-libraries-source.tar on"
  echo "https://github.com/RandyNorthrup/ost/releases/tag/v$V"
  echo "(https://github.com/RandyNorthrup/ost/releases/tag/v<version> for each"
  echo "release; over 2 GB it comes in pieces, .tar.part00, .tar.part01, ...,"
  echo "to join with cat). Its SHA-256 is in that release's SHA256SUMS."
  echo "How to run OST with your own build of one of them: THIRD-PARTY-NOTICES.md,"
  echo "\"Qt and the other libraries OST runs on\"."
  echo
  echo "libssl3t64 (OpenSSL 3, in usr/lib/openssl3) is used only on a system"
  echo "without OpenSSL 3 of its own, such as a fresh Fedora 45 or Ubuntu 26.10"
  echo "(AppRun decides; everywhere else OST uses the system's OpenSSL). Each"
  echo "OST release carries the version listed here, so updating OST updates it."
  echo
  echo "| Package | Version | Source package | Source version | Files |"
  echo "|---|---|---|---|---|"
  while read -r p; do
    info=$(dpkg-query -W -f='${Version}|${source:Package}|${source:Version}' "$p" | head -n 1)
    # Its files in the AppImage (paths under usr/), the first eight named.
    files=$(awk -v p="$p" '$1 == p { n++; if (n <= 8) { printf "%s%s", sep, $2; sep = ", " } }
                           END { if (n > 8) printf " and %d more", n - 8 }' "$pkgs")
    echo "| $p | $(echo "$info" | cut -d'|' -f1) | $(echo "$info" | cut -d'|' -f2) | $(echo "$info" | cut -d'|' -f3) | $files |"
    if [ "$copyright" = 1 ]; then
      c=/usr/share/doc/$p/copyright
      [ -f "$c" ] || { echo "error: $p has no $c" >&2; exit 1; }
      install -Dm644 "$(readlink -f "$c")" "$A/usr/share/doc/$p/copyright"
    fi
  done < "$pkgs.names"
  if [ -s "$pkgs.upstream" ]; then
    # Rows start with a capital, as the runtime's: not Ubuntu packages.
    echo
    echo "## From upstream releases"
    echo
    echo "Not Ubuntu's: each from its project's release below. \"Built by\" says"
    echo "who compiled it: OST's release build, from that source and with only"
    echo "what OST uses (the script named), or the project itself (its official"
    echo "binaries, which the script fetches and checks). Each one's licence and"
    echo "BUILD-INFO (for a build here, its configure line) are in"
    echo "usr/share/doc/<component>/, and its source release (checked against"
    echo "the SHA-256 below) and the script are in the same source archive"
    echo "(upstream/<component>-<version>/)."
    echo
    echo "| Component | Version | Licence | Source | SHA-256 | Built by | Files |"
    echo "|---|---|---|---|---|---|---|"
    cat "$pkgs.upstream"
  fi
  # Codecs that patents may cover (TASK-0795): which ones this AppImage
  # carries, and where the other packages get theirs.
  echo
  echo "## Media codecs and patents"
  echo
  echo "This AppImage carries decoders, and some encoders, for media formats"
  echo "that patents may cover in some countries: H.264 (AVC), H.265 (HEVC) and"
  echo "AAC. They are in its FFmpeg (build-ffmpeg.sh: H.264, HEVC and AAC"
  echo "decoders, x264 and AAC encoders), in its QtWebEngine (OST's build with"
  echo "proprietary codecs: H.264 and AAC in web pages' video and audio), and in"
  echo "ost-desktop itself (OpenH264, built from source for calls' H.264 video;"
  echo "Cisco's patent licence covers only the binaries Cisco distributes). No"
  echo "patent licence for them comes with OST; whether one is needed depends on"
  echo "where and how they are used."
  echo
  echo "The other packages get their QtWebEngine and FFmpeg elsewhere: the"
  echo "Flatpak bundles Flathub's io.qt.qtwebengine.BaseApp, which Flathub builds"
  echo "with proprietary codecs, and the .deb and .rpm use the distribution's own"
  echo "packages, whose codecs are the distribution's choice (Debian's"
  echo "QtWebEngine packaging turns proprietary codecs on; Fedora's leaves H.264"
  echo "and AAC out). ost-desktop's OpenH264 is in every package."
  # The AppImage runtime (build-appimage.sh's RUNTIME_URL; its source is in
  # the same archive: fetch-bundled-sources.sh). Its rows start with a
  # capital: they aren't Ubuntu packages (check-package-licenses.sh).
  echo
  echo "## The AppImage runtime"
  echo
  echo "The start of the AppImage file is AppImage's type2-runtime, a static"
  echo "program that mounts the rest. It compiles these in; the source of the"
  echo "first three, at these exact versions, is in the same source archive"
  echo "(appimage-type2-runtime_20251108/), and the LGPL's text is in"
  echo "usr/share/common-licenses/LGPL-2.1."
  echo
  echo "| Component | Version | Licence | Upstream |"
  echo "|---|---|---|---|"
  echo "| AppImage type2-runtime | 20251108 (commit dd6cebedcbddde9c82f89b011e8e1d40b6e43868) | MIT | https://github.com/AppImage/type2-runtime |"
  echo "| FUSE (libfuse) | 3.15.0, with type2-runtime's patch | LGPL-2.1 | https://github.com/libfuse/libfuse |"
  echo "| Squashfuse | 0.5.2 | BSD-2-Clause | https://github.com/vasi/squashfuse |"
  echo "| Alpine Linux 3.21's musl, zlib, zstd and mimalloc | as Alpine 3.21 built them | MIT, zlib, BSD-3-Clause, MIT | https://pkgs.alpinelinux.org |"
  if grep -q '^- ' "$pkgs"; then
    echo
    echo "Files no Ubuntu package lists under that name (generated while the"
    echo "AppImage was built, such as linuxdeploy's qt.conf):"
    echo
    sed -n 's/^- /- usr\//p' "$pkgs"
  fi
} > "$OUT"
if [ "$copyright" = 1 ]; then
  # The AppImage runtime's libfuse (above).
  install -Dm644 /usr/share/common-licenses/LGPL-2.1 "$A/usr/share/common-licenses/LGPL-2.1"
  grep -ho '/usr/share/common-licenses/[A-Za-z0-9.+_-]*' "$A"/usr/share/doc/*/copyright | sed 's/[.]$//' | sort -u | while read -r l; do
    if [ -f "$l" ]; then install -Dm644 "$l" "$A$l"; fi
  done
fi
echo "bundled libraries: $(wc -l < "$pkgs.names") packages, $(wc -l < "$pkgs.upstream") from upstream releases; $(grep -c '^- ' "$pkgs" || true) files not from a package"
