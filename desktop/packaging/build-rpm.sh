#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# Build OST's RPM packages (ost-desktop, teams-cli) on the Fedora or
# openSUSE release they are for, against its own Rust, Qt, FFmpeg,
# PipeWire, OpenSSL and webrtc-audio-processing:
#
#   sh desktop/packaging/build-rpm.sh [--deps|--deps-only] <version> [work dir]
#
# --deps (as root, e.g. in a container) first installs rpm-build and the
# spec's BuildRequires (dnf or zypper); --deps-only installs them and stops.
# The packages land in <work dir> (default target/rpm). CARGO_TARGET_DIR
# keeps the build between runs; JOBS caps the compile jobs; RPM_WITH=debuginfo
# also makes the -debuginfo and -debugsource packages.
set -eu
deps=0
case "${1:-}" in --deps) deps=1; shift ;; --deps-only) deps=2; shift ;; esac
V=${1:-0}
SRC=$(cd "$(dirname "$0")/../.." && pwd)
W=${2:-$SRC/target/rpm}
mkdir -p "$W"
W=$(cd "$W" && pwd)
JOBS=${JOBS:-$(nproc)}
SPEC="$SRC/desktop/packaging/rpm/ost-desktop.spec"
# RPM versions have no "-": a pre-release (0.2.1-rc1) becomes 0.2.1~rc1.
RV=$(printf %s "$V" | tr - "~")
# shellcheck source=/dev/null  # the build container's, read at run time
. /etc/os-release
# Fedora's packages carry .fcNN; openSUSE's get .suse.tw or .suse.leapNN.N.
case "$ID" in
  opensuse-tumbleweed) dist=".suse.tw" ;;
  opensuse-leap) dist=".suse.leap$VERSION_ID" ;;
  *) dist="" ;;
esac

if [ "$deps" != 0 ]; then
  if command -v dnf >/dev/null; then
    dnf install -y -q rpm-build 'dnf-command(builddep)'
    dnf builddep -y -q "$SPEC"
  else
    # --force-resolution: busybox stand-ins (busybox-gawk…) make way for the real tools.
    sh "$SRC/desktop/packaging/zypper-retry.sh" install --force-resolution rpm-build
    # zypper has no builddep: the spec's BuildRequires, as listed by rpmspec.
    # shellcheck disable=SC2046  # one argument per requirement; none has spaces (sed removes them)
    sh "$SRC/desktop/packaging/zypper-retry.sh" install --force-resolution \
      $(rpmspec -q --buildrequires "$SPEC" | sed "s/ //g")
  fi
  [ "$deps" = 2 ] && exit 0
fi

mkdir -p "$W/SOURCES"
# Write the tarball outside the source tree, then move it in: the work
# folder ($W) is often inside the checkout (the release workflow uses
# ./rpm), and tar would otherwise read its own growing output.
tmp=$(mktemp -d)
skip_w=./target
case "$W" in "$SRC"/*) skip_w="./${W#"$SRC"/}" ;; esac
(cd "$SRC" && tar --exclude=./target --exclude=./.git --exclude=./.claude \
  --exclude="$skip_w" \
  --transform "s,^\.,ost-$RV," -czf "$tmp/ost-$RV.tar.gz" .)
mv "$tmp/ost-$RV.tar.gz" "$W/SOURCES/" && rmdir "$tmp"
when=${SOURCE_DATE_EPOCH:-$(git -C "$SRC" log -1 --format=%ct 2>/dev/null || date +%s)}
{
  sed "s/^Version:.*/Version:        $RV/" "$SPEC"
  printf '\n%%changelog\n* %s Randy Northrup <randy.northrup@gmail.com> - %s-1\n- OST %s: https://github.com/RandyNorthrup/ost/releases/tag/v%s\n' \
    "$(LC_ALL=C date -u -d "@$when" '+%a %b %d %Y')" "$RV" "$V" "$V"
} > "$W/ost-desktop.spec"
# Reproducible packages (docs/security/reproducible-builds.md): every
# timestamp, the build time included, from SOURCE_DATE_EPOCH, and no build
# machine's name in the header.
export SOURCE_DATE_EPOCH="$when"
set -- --define "_topdir $W" --define "_smp_mflags -j$JOBS" \
  --define "use_source_date_epoch_as_buildtime 1" --define "clamp_mtime_to_source_date_epoch 1" \
  --define "_buildhost reproducible"
[ -n "$dist" ] && set -- "$@" --define "dist $dist"
# RPM_WITH=debuginfo: rpmbuild --with debuginfo (-debuginfo and -debugsource
# packages; docs/desktop.md, "Debugging information").
[ -n "${RPM_WITH:-}" ] && set -- "$@" --with "$RPM_WITH"
rpmbuild -bb "$@" "$W/ost-desktop.spec"
rm -rf "$W/BUILD" "$W/BUILDROOT"
ls -la "$W"/RPMS/*/*-"$RV"-*.rpm
