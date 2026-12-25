#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# Install the Qt that OST's AppImage (and so the tarball and AUR ost-bin)
# bundles: The Qt Company's official Linux binaries of a pinned Qt release
# (TASK-0654), with OST's own build of its QtWebEngine (TASK-0795):
#
#   sh desktop/packaging/fetch-qt.sh <prefix> [download dir]
#
# OST's QtWebEngine and QtPdf: Qt's QtWebEngine source release of the same
# version, built with proprietary codecs (H.264 and AAC, through Chromium's
# own FFmpeg) and OST's patches (qtwebengine/patches: WebAuthn's hybrid
# transport) against this Qt, by qtwebengine/build-qtwebengine.sh, and
# published with its recipe, inputs and source as a release asset of
# github.com/RandyNorthrup/ost-deps. Its SHA-256 is pinned below
# (OST_QTWEBENGINE) and checked before it is unpacked, as for Qt's archives,
# so the download location isn't trusted. It replaces Qt's prebuilt
# QtWebEngine and QtPdf, which have no proprietary codecs (Teams' meeting
# recordings, videos in chats and Stream are H.264 and AAC).
# FETCH_QT_WEBENGINE=qt keeps Qt's prebuilt ones (what
# build-qtwebengine.sh starts from, before it removes them).
#
# Why: Ubuntu 26.04's Qt is 6.10.2, and its QtWebEngine carries Chromium
# security fixes only up to 144.0.7559.96 (wiki.qt.io/QtWebEngine/
# ChromiumVersions); Ubuntu doesn't update qt6-webengine, and its qt6-base
# fixes ship only in Ubuntu Pro. Qt's own release has every fix to its
# date: Qt 6.12.1 with QtWebEngine 6.140.0 (Chromium 140, security level
# 157.0.8103.50).
#
# The archives are the ones Qt's online installer and aqtinstall install
# (download.qt.io/online/qtsdkrepository/linux_x64, built on RHEL 9.6),
# each checked against the SHA-256 pinned below before it is unpacked:
# qtbase, qtdeclarative, qtsvg, qtwayland, qttranslations, Qt's ICU,
# qtmultimedia, qtimageformats, qtpositioning, qtwebchannel, qtshadertools,
# and the QtWebEngine and QtPdf extensions. Qt Multimedia's archive
# carries Qt's own build of FFmpeg; build-appimage.sh deploys
# build-ffmpeg.sh's instead (same sonames).
#
# Bump QT_VERSION, the WebEngine version and every archive (their names
# carry the build's date) together: list a release's archives in its
# Updates.xml (desktop/qt6_<ver>/qt6_<ver>/ and extensions/qtwebengine/
# <ver>/<webengine>/x86_64/) and take each file's SHA-256 after checking
# it against the .sha1 Qt publishes beside it. The release's source, which
# the bundled-sources archive carries, is listed in QT_SOURCES below.
#
# Needs curl, 7z (Ubuntu's 7zip) and xz.
set -eu
QT_VERSION=6.12.1
QT_WEBENGINE_VERSION=6.140.1
# OST's QtWebEngine: <SHA-256> <URL>, its build number for this
# QtWebEngine version, and the ost-deps release it's from (whose README
# has its recipe, inputs, checks and corresponding source). A new build
# of the same version is a new release there and a new pin here.
OST_QTWEBENGINE_BUILD=1
OST_QTWEBENGINE_RELEASE=https://github.com/RandyNorthrup/ost-deps/releases/tag/qtwebengine-$QT_WEBENGINE_VERSION-$OST_QTWEBENGINE_BUILD
OST_QTWEBENGINE="2f441769254b8b4fa1ac75181800e717f9d95bed7d92856a67dc040eae68b7fc https://github.com/RandyNorthrup/ost-deps/releases/download/qtwebengine-$QT_WEBENGINE_VERSION-$OST_QTWEBENGINE_BUILD/ost-qtwebengine-$QT_WEBENGINE_VERSION-$OST_QTWEBENGINE_BUILD-x86_64-runtime.tar.xz"
REPO=https://download.qt.io/online/qtsdkrepository/linux_x64
Q=$REPO/desktop/qt6_6121/qt6_6121
E=$REPO/extensions
# <SHA-256> <path under $REPO>
QT_ARCHIVES="
5e2f2e0016e4c3264a2eb38073e65f4a39b7aea8d48424e205551b3ac44c5937 $Q/qt.qt6.6121.linux_gcc_64/6.12.1-0-202611180427icu-linux-Rhel8.6-x86_64.7z
4d788ab11c38af56f0d6fead23cf6e133e5fb9c8c31ffe41bfc1df2a21c1dc39 $Q/qt.qt6.6121.linux_gcc_64/6.12.1-0-202611180427qtbase-Linux-RHEL_9_6-GCC-Linux-RHEL_9_6-X86_64.7z
f1099a9debf5c610ea4d59504dda85b62536febc62e68f47e47cb65c870f08d5 $Q/qt.qt6.6121.linux_gcc_64/6.12.1-0-202611180427qtdeclarative-Linux-RHEL_9_6-GCC-Linux-RHEL_9_6-X86_64.7z
7f1be015cf4adb403e671410931605da3ec4d446cd18407fdac16199dab2e75e $Q/qt.qt6.6121.linux_gcc_64/6.12.1-0-202611180427qtsvg-Linux-RHEL_9_6-GCC-Linux-RHEL_9_6-X86_64.7z
08a80343d60079d763e92d12a8be58240a35677ccdcfc1beabe41164fef69546 $Q/qt.qt6.6121.linux_gcc_64/6.12.1-0-202611180427qttranslations-Linux-RHEL_9_6-GCC-Linux-RHEL_9_6-X86_64.7z
df935afbc94287e2f916ce24d27758cbc63c3368eb194ba815c434ee8fc56565 $Q/qt.qt6.6121.linux_gcc_64/6.12.1-0-202611180427qtwayland-Linux-RHEL_9_6-GCC-Linux-RHEL_9_6-X86_64.7z
11e6010aa7cacf0cc64ed42f15828b5af567756ca0b7f6dcff069e6abae9b83e $Q/qt.qt6.6121.addons.qtimageformats.linux_gcc_64/6.12.1-0-202611180427qtimageformats-Linux-RHEL_9_6-GCC-Linux-RHEL_9_6-X86_64.7z
dee0a33e0e301d53ec853876cff870b8be6e369ce634f198d29312bbfb1ded5a $Q/qt.qt6.6121.addons.qtmultimedia.linux_gcc_64/6.12.1-0-202611180427qtmultimedia-Linux-RHEL_9_6-GCC-Linux-RHEL_9_6-X86_64.7z
1fae32c57e8705fdd89b599dbadee8e532bfc517f2a58b9816aed5327ce82757 $Q/qt.qt6.6121.addons.qtpositioning.linux_gcc_64/6.12.1-0-202611180427qtpositioning-Linux-RHEL_9_6-GCC-Linux-RHEL_9_6-X86_64.7z
2bedd95167d4af3ae0fde66bcf018cc464ebad151d4c9cbd6a085c1b807f43fb $Q/qt.qt6.6121.addons.qtshadertools.linux_gcc_64/6.12.1-0-202611180427qtshadertools-Linux-RHEL_9_6-GCC-Linux-RHEL_9_6-X86_64.7z
6ad2d82d50b13cb01fc10f19a347e6dfb4a79df2282173c87b7598297fccc338 $Q/qt.qt6.6121.addons.qtwebchannel.linux_gcc_64/6.12.1-0-202611180427qtwebchannel-Linux-RHEL_9_6-GCC-Linux-RHEL_9_6-X86_64.7z
0e9981edd191e58285e050f82e38ed781f3e2bc3405891899b4ea536e31e31df $E/qtwebengine/6121/61401/x86_64/extensions.qtwebengine.6121.61401.linux_gcc_64/6.12.1-0-202612090532qtwebengine-Linux-RHEL_9_6-GCC-Linux-RHEL_9_6-X86_64.7z
a7525892060fc54ca0412f11f5907e05e05f1d07e65e6806cd3ad7184bd0bfc5 $E/qtpdf/6121/61401/x86_64/extensions.qtpdf.6121.61401.linux_gcc_64/6.12.1-0-202612090532qtpdf-Linux-RHEL_9_6-GCC-Linux-RHEL_9_6-X86_64.7z
"
# The release's source (LGPL-3.0: the bundled-sources archive carries it,
# fetch-bundled-sources.sh): <SHA-256> <URL>.
S=https://download.qt.io/official_releases/qt/6.12/6.12.1/submodules
QT_SOURCES="
cd837bb9fd631e20439a04eaa0c2f252f19ad92fdf5adf10229d0fbc2fab2d53 $S/qtbase-everywhere-src-6.12.1.tar.xz
91853e52d7ba958bfd85ea46b5efcf4a3b28b02e7bcd0e7c97a7b797ed6d1ecc $S/qtdeclarative-everywhere-src-6.12.1.tar.xz
6a7157a9a0556a129ae6582c7fbe57a0d6c0b83083cfcbd38d5d4a93b30c46e1 $S/qtsvg-everywhere-src-6.12.1.tar.xz
226cafcfd3b8c009f178d157d0772f902f6ee693ee39d219aba50eef0473c143 $S/qtwayland-everywhere-src-6.12.1.tar.xz
5d537a0b849df9a0586fb20435ce232bc3e21e95025134f6ea8f5cc19622158a $S/qttranslations-everywhere-src-6.12.1.tar.xz
20a40732228cf0734c5b2335d4a816c1cab97dcdcc6d13073c0b1065e1c6c608 $S/qtimageformats-everywhere-src-6.12.1.tar.xz
5a125bc2bede8c6512296e0f3204a9922741fd144fcae7d4a66b3c007bb125e3 $S/qtmultimedia-everywhere-src-6.12.1.tar.xz
8d8a27660c52c45ad71ab552968c1b073912cd09a4eb864ef67b7d6133e74fef $S/qtpositioning-everywhere-src-6.12.1.tar.xz
1bbaf9a23f807f3d1dd749b85bd9c145e8ee9ca9361e00b2321897904209d09e $S/qtwebchannel-everywhere-src-6.12.1.tar.xz
f8c5b9c91eca0927198918c537d1b4d515f96dc9a3b178a88a1ff1d2f85c7877 $S/qtshadertools-everywhere-src-6.12.1.tar.xz
41178e50c07c5c2d33e6852b7eca50a45124a492872fc0cad6ad056cb4e6f9d3 https://download.qt.io/official_releases/qtwebengine/6.140/6.140.1/src/qtwebengine-everywhere-src-6.140.1.tar.xz
818a80712ed3caacd9b652305e01afc7fa167e6f2e94996da44b90c2ab604ce1 https://github.com/unicode-org/icu/releases/download/release-73-2/icu4c-73_2-src.tgz
"

case "${1:-}" in
  --version) echo "$QT_VERSION"; exit 0 ;;
  --webengine-version) echo "$QT_WEBENGINE_VERSION"; exit 0 ;;
  --sources) printf '%s\n' "$QT_SOURCES" | grep .; exit 0 ;;
  --archives) printf '%s\n%s\n' "$QT_ARCHIVES" "$OST_QTWEBENGINE" | grep .; exit 0 ;;
  "") echo "usage: fetch-qt.sh <prefix> [download dir]" >&2; exit 64 ;;
esac
mkdir -p "$1"
P=$(cd "$1" && pwd)
DL=${2:-$P.download}
mkdir -p "$DL"

case "${FETCH_QT_WEBENGINE:-ost}" in
  ost) ARCHIVES=$(printf '%s\n%s\n' "$QT_ARCHIVES" "$OST_QTWEBENGINE") ;;
  qt) ARCHIVES=$QT_ARCHIVES ;;
  *) echo "error: FETCH_QT_WEBENGINE is ost (the default) or qt" >&2; exit 64 ;;
esac
printf '%s\n' "$ARCHIVES" | grep . | while read -r sum url; do
  f=$DL/${url##*/}
  if [ ! -f "$f" ]; then
    curl -fsSL --retry 3 -o "$f.part" "$url"
    mv "$f.part" "$f"
  fi
  printf '%s  %s\n' "$sum" "$f" | sha256sum -c --quiet - || { echo "error: $f doesn't match its pinned SHA-256 ($url)" >&2; rm -f "$f"; exit 1; }
done
# Each is unpacked on its own first, to record which component (and so
# which licence and source) each file comes from:
# share/doc/<component>/BUILD-INFO, which build-appimage.sh narrows to the
# files the AppImage bundles (bundled-libraries.sh lists them by it).
rm -rf "$P" && mkdir -p "$P"
x=$(mktemp -d)
trap 'rm -rf "$x"' EXIT
SRC_DIR=$(cd "$(dirname "$0")/../.." && pwd)
printf '%s\n' "$QT_ARCHIVES" | grep . | while read -r _ url; do
  a=${url##*/}
  # Its component: the module the archive is (qtpdf is built from
  # qtwebengine's source), or ICU.
  case "$a" in
    *icu-linux*) c=icu ;;
    *qtpdf-*|*qtwebengine-*) c=qtwebengine ;;
    *) c=$(echo "$a" | sed 's/^[0-9.]*-[0-9]*-[0-9]*\(qt[a-z0-9]*\)-.*/\1/') ;;
  esac
  rm -rf "$x/a" && mkdir -p "$x/a"
  # 7-Zip refuses a symbolic link to another link ("Dangerous link via
  # another link was ignored": Qt's lib/libQt6Foo.so -> libQt6Foo.so.6 ->
  # libQt6Foo.so.6.12.1) and fails. Those, and only those, are made here
  # afterwards, when the link names a file in its own folder.
  if ! 7z x -y -bd -o"$x/a" "$DL/$a" > "$x/7z.log" 2>&1; then
    grep '^ERROR:' "$x/7z.log" > "$x/7z.err" || true
    [ -s "$x/7z.err" ] || { cat "$x/7z.log" >&2; echo "error: 7z failed on $a" >&2; exit 1; }
    while IFS= read -r line; do
      case "$line" in
        "ERROR: Dangerous link via another link was ignored : "*" : "*)
          rest=${line#"ERROR: Dangerous link via another link was ignored : "}
          link=${rest%% : *} target=${rest#* : }
          case "$link$target" in *..*) echo "error: $a: refused link $link -> $target" >&2; exit 1 ;; esac
          case "$target" in */*) echo "error: $a: refused link $link -> $target" >&2; exit 1 ;; esac
          ln -sfn "$target" "$x/a/$link" ;;
        *) cat "$x/7z.log" >&2; echo "error: 7z failed on $a" >&2; exit 1 ;;
      esac
    done < "$x/7z.err"
  fi
  # (Qt's ICU archive holds just the libraries, which the installer puts
  # in the prefix's lib/.)
  # Older releases' archives unpack to <version>/gcc_64/, Qt 6.12's to the
  # prefix's own layout.
  b=$x/a/$QT_VERSION/gcc_64
  [ -d "$b" ] || b=$x/a
  if [ -z "$(find "$b" -mindepth 1 -type d -print -quit)" ]; then
    mkdir -p "$x/l/lib" && mv "$b"/* "$x/l/lib/" && rm -rf "$x/a" && mv "$x/l" "$x/a"
    b=$x/a
  fi
  for dir in "$b"/*; do
    [ -d "$dir" ] || continue
    case "${dir##*/}" in bin|lib|libexec|plugins|qml|resources|translations|include|mkspecs|metatypes|modules|share|sbom|doc) ;;
      *) echo "error: $a has ${dir##*/}/, not a Qt prefix's folder" >&2; exit 1 ;;
    esac
  done
  (cd "$b" && find . \( -type f -o -type l \) | sed 's|^\./||') >> "$x/files.$c"
  cp -a "$b/." "$P/"
  echo "$c" >> "$x/components"
done
sort -u "$x/components" > "$x/c" && while read -r c; do
  case "$c" in
    icu) name=ICU ver=$(find "$P/lib" -name 'libicuuc.so.*' | sed -n 's/.*libicuuc\.so\.\([0-9]*\)$/\1/p' | head -n 1) lic=Unicode-3.0
         src=$(printf '%s\n' "$QT_SOURCES" | grep "icu4c-${ver}_" | head -n 1)
         ver=$(echo "$src" | sed -n 's/.*icu4c-\([0-9]*\)_\([0-9]*\)-src.*/\1.\2/p') ;;
    qtwebengine) name=QtWebEngine ver=$QT_WEBENGINE_VERSION lic=LGPL-3.0-only
         src=$(printf '%s\n' "$QT_SOURCES" | grep "/qtwebengine-everywhere-src-" | head -n 1)
         [ "${FETCH_QT_WEBENGINE:-ost}" = qt ] || continue ;;  # OST's: below
    *) name=Qt$(echo "$c" | sed 's/^qt//; s/^\(.\)/\U\1/; s/formats/Formats/; s/channel/Channel/; s/tools/Tools/') ver=$QT_VERSION lic=LGPL-3.0-only
         src=$(printf '%s\n' "$QT_SOURCES" | grep "/$c-everywhere-src-" | head -n 1) ;;
  esac
  [ -n "$src" ] && [ -n "$ver" ] || { echo "error: no source release for Qt component $c (QT_SOURCES)" >&2; exit 1; }
  d=$P/share/doc/$(echo "$name" | tr '[:upper:]' '[:lower:]')
  mkdir -p "$d"
  if [ "$c" = icu ]; then cp "$SRC_DIR/desktop/packaging/licenses/ICU-73.txt" "$d/LICENSE"
  else cp "$SRC_DIR/desktop/packaging/licenses/LGPL-3.0.txt" "$d/LICENSE.LGPL-3.0.txt"; cp "$SRC_DIR/desktop/packaging/licenses/GPL-3.0.txt" "$d/LICENSE.GPL-3.0.txt"; fi
  {
    echo "name: $name"
    echo "version: $ver"
    echo "licence: $lic"
    echo "source: ${src#* }"
    echo "sha256: ${src%% *}"
    echo "built-by: The Qt Company (official binaries, Qt $QT_VERSION; desktop/packaging/fetch-qt.sh)"
    printf 'files:'
    LC_ALL=C sort -u "$x/files.$c" | tr '\n' ' ' | sed 's/ $//; s/^/ /'
    echo
  } > "$d/BUILD-INFO"
done < "$x/c"
# OST's QtWebEngine and QtPdf in place of Qt's: Qt's files out (all the
# component's files, as the archives unpacked them), OST's in, and its
# BUILD-INFO.
if [ "${FETCH_QT_WEBENGINE:-ost}" = ost ]; then
  t=$DL/${OST_QTWEBENGINE##*/}
  LC_ALL=C sort -u "$x/files.qtwebengine" | (cd "$P" && while IFS= read -r f; do rm -f -- "./$f"; done)
  # Only a Qt prefix's folders, no absolute path and no "..".
  tar -tJf "$t" > "$x/ours" || { echo "error: can't list $t" >&2; exit 1; }
  if grep -Ev '^\./((bin|lib|libexec|plugins|qml|resources|translations|include|mkspecs|metatypes|modules|share|sbom)(/.*)?)?$' "$x/ours" | grep -q . \
     || grep -q '\.\.' "$x/ours"; then
    echo "error: $t has files outside a Qt prefix's folders" >&2; exit 1
  fi
  tar -xJf "$t" -C "$P" --no-same-owner --no-same-permissions
  src=$(printf '%s\n' "$QT_SOURCES" | grep "/qtwebengine-everywhere-src-" | head -n 1)
  d=$P/share/doc/qtwebengine
  mkdir -p "$d"
  cp "$SRC_DIR/desktop/packaging/licenses/LGPL-3.0.txt" "$d/LICENSE.LGPL-3.0.txt"
  cp "$SRC_DIR/desktop/packaging/licenses/GPL-3.0.txt" "$d/LICENSE.GPL-3.0.txt"
  {
    echo "name: QtWebEngine"
    echo "version: $QT_WEBENGINE_VERSION"
    echo "licence: LGPL-3.0-only"
    echo "source: ${src#* }"
    echo "sha256: ${src%% *}"
    echo "built-by: OST, Qt's source with OST's patches and proprietary codecs (desktop/packaging/qtwebengine/: build-qtwebengine.sh, build $OST_QTWEBENGINE_BUILD; $OST_QTWEBENGINE_RELEASE), fetched by desktop/packaging/fetch-qt.sh"
    printf 'files:'
    grep -v '/$' "$x/ours" | sed 's|^\./||' | LC_ALL=C sort -u | tr '\n' ' ' | sed 's/ $//; s/^/ /'
    echo
  } > "$d/BUILD-INFO"
fi
rm -rf "$x"
# Relocated: qmake and qtpaths find the installation from their own place
# (what Qt's installer and aqtinstall write).
printf '[Paths]\nPrefix=..\n' > "$P/bin/qt.conf"
# The build machine's paths in the pkg-config and libtool files.
find "$P/lib" \( -name '*.pc' -o -name '*.la' -o -name '*.prl' \) -exec sed -i "s|/home/qt/work/install|$P|g" {} +
[ "$("$P/bin/qmake" -query QT_VERSION)" = "$QT_VERSION" ] || { echo "error: $P/bin/qmake isn't Qt $QT_VERSION" >&2; exit 1; }
[ "$("$P/bin/qmake" -query QT_INSTALL_PREFIX)" = "$P" ] || { echo "error: $P/bin/qmake doesn't see its own prefix" >&2; exit 1; }
[ -f "$P/lib/libQt6WebEngineCore.so.6" ] && [ -x "$P/libexec/QtWebEngineProcess" ] || { echo "error: no QtWebEngine in $P" >&2; exit 1; }
echo "Qt $QT_VERSION with QtWebEngine $QT_WEBENGINE_VERSION ($([ "${FETCH_QT_WEBENGINE:-ost}" = ost ] && echo "OST's build $OST_QTWEBENGINE_BUILD" || echo "Qt's prebuilt")) in $P"
