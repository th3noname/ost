#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# Build OST's Qt WebEngine (TASK-0795): Qt's qtwebengine-everywhere-src
# release with proprietary codecs (H.264, AAC) and OST's patches
# (patches/), against fetch-qt.sh's Qt, in the freedesktop SDK the Flatpak
# uses (qtwebengine-build.yml). The AppImage and the Flatpak bundle the
# result in place of Qt's prebuilt Qt WebEngine and Qt PDF, which have no
# proprietary codecs.
#
#   sh desktop/packaging/qtwebengine/build-qtwebengine.sh <work dir> [jobs]
#
# Once per Qt WebEngine release, on a build box, never in CI: about 2.5 h at
# -j6 on linuxlt (8 threads), and about 14.5 GB of RAM at its peak (allow
# 2.5 GB per job). It needs flatpak and flatpak-builder, and installs
# Flathub's freedesktop SDK 25.08 and its node22 extension for the user if
# they're missing.
#
# Start it with setsid to be able to stop it: it records its process group
# in <work dir>/build.pgid (kill -TERM -- -<pgid>; under dash, /bin/kill,
# as dash's own kill rejects "--"). A stopped build is rebuilt from scratch
# in a new work dir, never resumed: a published build must come from one
# uninterrupted flatpak-builder run (6.140.0's build 1 was resumed twice
# outside flatpak-builder, its Qt-side libraries lost their debug info on
# the way, and a second build didn't reproduce its bytes).
#
# Writes into <work dir>/out:
#   ost-qtwebengine-<version>-<build>-x86_64.tar.xz  the build's one tarball:
#     the module's files, relocatable as fetch-qt.sh's Qt (staged with
#     DESTDIR, sorted, dated SOURCE_DATE_EPOCH, owner 0)
#   ...-runtime.tar.xz  all of it but the separate debug info and
#     webenginedriver, unpacked over fetch-qt.sh's prefix
#   ...-debug.tar.xz  the *.debug files (symbol tables), listed in debug.list
#   SHA256SUMS, and inputs.txt: the SDK's commit, the source's and every
#     patch's SHA-256, SOURCE_DATE_EPOCH, tar's and xz's versions, the
#     configure summary's codec, hybrid, sandbox and ICU lines.
# The runtime and debug tarballs are published as release assets of
# RandyNorthrup/ost-deps with the recipe and inputs; fetch-qt.sh pins the
# runtime's SHA-256. GNU tar 1.35 and XZ Utils 5.8 made build 1's assets:
# other versions may give other bytes for the same files.
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
W=${1:?usage: build-qtwebengine.sh <work dir> [jobs]}
JOBS=${2:-6}
mkdir -p "$W"
W=$(cd "$W" && pwd)  # absolute: the build below runs from inside it
ps -o pgid= -p $$ | tr -d ' ' > "$W/build.pgid"
BUILD=1   # this recipe's build number for the same Qt WebEngine version (6.140.0 needed 2: its 1 wasn't reproducible)
VERSION=$(sed -n 's/^QT_WEBENGINE_VERSION=//p' "$HERE/../fetch-qt.sh")
SRC_URL=$(sed -n 's/^ *url: \(https:.*qtwebengine-everywhere-src-.*\.tar\.xz\)$/\1/p' "$HERE/qtwebengine-build.yml")
[ -n "$VERSION" ] && [ -n "$SRC_URL" ] || { echo "error: no Qt WebEngine version or source URL" >&2; exit 1; }
case "$SRC_URL" in *"-$VERSION.tar.xz") ;; *) echo "error: the manifest builds $SRC_URL, fetch-qt.sh pins $VERSION" >&2; exit 1 ;; esac

command -v flatpak-builder >/dev/null || { echo "error: flatpak-builder isn't installed" >&2; exit 1; }
# Flathub's signing key, pinned as release.yml pins it (the SHA-256 of the
# key flathub.flatpakrepo carries; fingerprint
# 6E5C05D979C76DAF93C081354184DD4D907A7CAE, expires 2027-06-14): flatpak
# checks the SDK and its extension against it, and they compile what gets
# published and pinned, so a key taken from the download itself would let
# a compromised download vouch for itself. An existing flathub remote must
# trust that key alone, with signature checks on.
FLATHUB_KEY_SHA256=8b124b52da2b0c8a54b338969ebc108488ca1caf718fb45ba6ffee6c7adfcbe0
FLATHUB_KEY_FPR=6E5C05D979C76DAF93C081354184DD4D907A7CAE
repo=$(mktemp)
curl -fsSL --retry 3 -o "$repo" https://dl.flathub.org/repo/flathub.flatpakrepo
key=$(sed -n 's/^GPGKey=//p' "$repo" | tr -d '\n' | sha256sum | cut -d' ' -f1)
[ "$key" = "$FLATHUB_KEY_SHA256" ] || { echo "error: Flathub's signing key changed ($key): check it and update FLATHUB_KEY_SHA256" >&2; exit 1; }
if flatpak remotes --user --columns=name | grep -qx flathub; then
  flatpak remotes --user --columns=name,options | awk '$1=="flathub"' | grep -q 'no-gpg-verify' \
    && { echo "error: the user's flathub remote doesn't check signatures" >&2; exit 1; }
  kr=${FLATPAK_USER_DIR:-$HOME/.local/share/flatpak}/repo/flathub.trustedkeys.gpg
  fpr=$(gpg --no-default-keyring --keyring "$kr" --with-colons --list-keys 2>/dev/null \
    | awk -F: '$1=="pub" {p=1; next} $1=="fpr" && p {print $10; p=0}')
  [ "$fpr" = "$FLATHUB_KEY_FPR" ] || { echo "error: the user's flathub remote trusts another key (${fpr:-none}), not $FLATHUB_KEY_FPR" >&2; exit 1; }
else
  flatpak remote-add --user flathub "$repo"
fi
rm -f "$repo"
flatpak install --user --noninteractive flathub org.freedesktop.Sdk//25.08 org.freedesktop.Platform//25.08 \
  org.freedesktop.Sdk.Extension.node22//25.08 >/dev/null

mkdir -p "$W/recipe/qtwebengine" "$W/out"
# The recipe beside fetch-qt.sh and the licences, as the manifest's paths expect.
cp "$HERE/../fetch-qt.sh" "$W/recipe/"
cp -r "$HERE/../licenses" "$W/recipe/"
cp -r "$HERE/patches" "$W/recipe/qtwebengine/"
cp "$HERE/qtwebengine-build.yml" "$W/recipe/qtwebengine/"
epoch=$(sed -n "s/^ *SOURCE_DATE_EPOCH: '\([0-9]*\)'$/\1/p" "$HERE/qtwebengine-build.yml")
[ -n "$epoch" ] || { echo "error: the manifest pins no SOURCE_DATE_EPOCH" >&2; exit 1; }

cd "$W"
nice -n 19 ionice -c3 flatpak-builder --user --jobs="$JOBS" --ccache --disable-rofiles-fuse --force-clean \
  --state-dir="$W/state" build "$W/recipe/qtwebengine/qtwebengine-build.yml"

base=ost-qtwebengine-$VERSION-$BUILD-x86_64
cp build/files/share/ost-qtwebengine/ost-qtwebengine.tar.xz "out/$base.tar.xz"
# The runtime and debug assets: the same files, split, with the manifest's tar options.
dtar() { tar --sort=name --mtime="@$epoch" --owner=0 --group=0 --numeric-owner "$@"; }
rm -rf out/split && mkdir out/split && tar -xJf "out/$base.tar.xz" -C out/split
(cd out/split && find . -name '*.debug' | LC_ALL=C sort > ../debug.list &&
  dtar -cf - --exclude='*.debug' --exclude='./libexec/webenginedriver' . | xz -T1 -9 > "../$base-runtime.tar.xz" &&
  dtar -cf - -T ../debug.list | xz -T1 -9 > "../$base-debug.tar.xz")
rm -rf out/split
(cd out && sha256sum "$base.tar.xz" "$base-runtime.tar.xz" "$base-debug.tar.xz" > SHA256SUMS)
{
  echo "ost-qtwebengine $VERSION, build $BUILD:"; sed 's/^/  /' out/SHA256SUMS
  echo "SOURCE_DATE_EPOCH=$epoch"
  echo "split with: $(tar --version | head -1), $(xz --version | head -1)"
  echo "source: $SRC_URL"
  echo "        $(sed -n '/qtwebengine-everywhere-src/{n;s/^ *sha256: //p;}' "$HERE/qtwebengine-build.yml")"
  for p in "$HERE"/patches/*.patch; do echo "patch: $(sha256sum "$p" | sed "s|$HERE/||")"; done
  flatpak info --user org.freedesktop.Sdk//25.08 | sed -n 's/^ *\(Commit\|Version\): */sdk \1: /p'
  flatpak info --user org.freedesktop.Sdk.Extension.node22//25.08 | sed -n 's/^ *Commit: */node22 commit: /p'
  echo "configure:"
  grep -aiE 'proprietary|ffmpeg|webauthn|sandbox|icu|kerberos' build/files/share/ost-qtwebengine/configure.log
} > out/inputs.txt
cat out/inputs.txt
