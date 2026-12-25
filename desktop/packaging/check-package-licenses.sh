#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# Check that every release package carries OST's licence and third-party
# notices, and list the licence files each one holds (the release
# workflow runs it on all the files it is about to publish). Each .deb,
# .rpm and AppImage is also held to the TLS library expected for it
# (check-tls-library.sh, TASK-1006) while it is unpacked here:
#
#   sh desktop/packaging/check-package-licenses.sh <dir>
#
# <dir> holds the .debs, .rpms, AppImage and tarball (the Flatpak is
# checked in its own job, where flatpak can install the bundle), and the
# AppImage's bundled libraries' source, ost-<version>-bundled-libraries-
# source.tar (or its .partNN pieces), which must hold the .dsc of every
# source package the AppImage's BUNDLED-LIBRARIES.md names. Needs
# dpkg-deb, rpm2cpio, cpio and unsquashfs. Fails if any package misses a
# file. Nothing in the packages is run: the AppImage is unpacked with
# appimage-extract.sh (unsquashfs), not by running it (Q25, TASK-0572).
set -eu
DIR=$(cd "$1" && pwd)
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
fail=0
seen=0

# need <package file> <unpacked root> <path>...: each path must be a
# non-empty file.
need() {
  name=$1 root=$2
  shift 2
  for p in "$@"; do
    if [ -s "$root/$p" ]; then
      echo "  ok  $p"
    else
      echo "::error::$name has no $p"
      fail=1
    fi
  done
}

# tls <package file name> <unpacked root>: its programs link the TLS
# library expected for it (check-tls-library.sh).
tls() {
  sh "$(dirname "$0")/check-tls-library.sh" "$1" "$2" || fail=1
}

# list <unpacked root>: the licence files in it.
list() {
  (cd "$1" && find . \( -path '*/share/doc/*' -o -path '*/share/licenses/*' -o -path '*/common-licenses/*' \
                        -o -iname 'LICENSE*' -o -iname '*NOTICE*' -o -iname 'BUNDLED-LIBRARIES*' \) \
                     \( -type f -o -type l \) | sed 's|^\./|  |' | sort)
}

# rpm_unpack <rpm> <dir>: an RPM's files, unpacked into <dir> only. This
# job holds the release key, so the payload is checked first and refused
# whole when any member is something other than a regular file or a
# directory (a symbolic link, a hard link to another member, a device or a
# pipe; OST's packages have none), or has a path that is absolute or has a
# ".." part. The type and link count come from cpio's own listing, so no
# spelling of a name ("./dir/file", spaces) gets past it. cpio reads only
# the newc format RPM payloads use (-H newc): a tar payload, whose hard
# links cpio would list as plain files, is refused. cpio also keeps
# any absolute name inside <dir>.
rpm_unpack() {
  listing=$(rpm2cpio "$1" | cpio -itv -H newc --quiet) || { echo "::error::$(basename "$1"): can't list its files"; return 1; }
  names=$(rpm2cpio "$1" | cpio -it -H newc --quiet) || { echo "::error::$(basename "$1"): can't list its files"; return 1; }
  # Type: the mode's first letter ("-" a file, "d" a folder). Links: a
  # file's second column (a hard-linked file counts more than one).
  bad=$(printf '%s\n' "$listing" | awk 'NF && !(/^-/ && $2 == 1) && !/^d/ { print; exit }')
  if [ -z "$bad" ]; then
    bad=$(printf '%s\n' "$names" | grep -E '^/|(^|/)\.\.(/|$)' | head -n 1 || true)
  fi
  if [ -n "$bad" ]; then
    echo "::error::$(basename "$1") has a member that isn't a plain file or folder in its own tree: $bad"
    return 1
  fi
  (cd "$2" && rpm2cpio "$1" | cpio -idm -H newc --quiet --no-absolute-filenames)
}

for f in "$DIR"/*; do
  b=$(basename "$f")
  r="$T/$b.d"
  mkdir -p "$r"
  case "$b" in
    ost-desktop_*.deb)
      dpkg-deb -x "$f" "$r"
      echo "== $b"
      need "$b" "$r" usr/share/doc/ost-desktop/copyright usr/share/doc/ost-desktop/LICENSE \
        usr/share/doc/ost-desktop/THIRD-PARTY-NOTICES.md
      tls "$b" "$r" ;;
    teams-cli_*.deb)
      dpkg-deb -x "$f" "$r"
      echo "== $b"
      need "$b" "$r" usr/share/doc/teams-cli/copyright usr/share/doc/teams-cli/LICENSE \
        usr/share/doc/teams-cli/THIRD-PARTY-NOTICES.md
      tls "$b" "$r" ;;
    ost-desktop-*.rpm)
      rpm_unpack "$f" "$r" || { fail=1; continue; }
      echo "== $b"
      need "$b" "$r" usr/share/licenses/ost-desktop/LICENSE usr/share/licenses/ost-desktop/THIRD-PARTY-NOTICES.md
      tls "$b" "$r" ;;
    teams-cli-*.rpm)
      rpm_unpack "$f" "$r" || { fail=1; continue; }
      echo "== $b"
      need "$b" "$r" usr/share/licenses/teams-cli/LICENSE usr/share/licenses/teams-cli/THIRD-PARTY-NOTICES-teams-cli.md
      tls "$b" "$r" ;;
    *.AppImage)
      # Its files, read from its SquashFS image without running the
      # AppImage runtime in front of it.
      sh "$(dirname "$0")/appimage-extract.sh" "$f" "$r/squashfs-root"
      r="$r/squashfs-root"
      echo "== $b"
      need "$b" "$r" usr/share/doc/ost/LICENSE usr/share/doc/ost/THIRD-PARTY-NOTICES.md \
        usr/share/doc/ost/THIRD-PARTY-NOTICES-teams-cli.md usr/share/doc/ost/BUNDLED-LIBRARIES.md
      tls "$b" "$r"
      # Every package BUNDLED-LIBRARIES.md names has its copyright file.
      # shellcheck disable=SC2013  # package names have no spaces (the pattern above)
      for p in $(sed -n 's/^| \([a-z0-9][a-z0-9.+-]*\) | .*/\1/p' "$r/usr/share/doc/ost/BUNDLED-LIBRARIES.md" | grep -v '^Package$'); do
        [ -s "$r/usr/share/doc/$p/copyright" ] || { echo "::error::$b has no usr/share/doc/$p/copyright"; fail=1; }
      done
      echo "  $(find "$r/usr/share/doc" -mindepth 1 -maxdepth 1 ! -name ost | wc -l) bundled packages' copyright files"
      # Their source goes out beside it (fetch-bundled-sources.sh): the
      # .dsc of every source package BUNDLED-LIBRARIES.md names, at its
      # version (file names drop the epoch), is in the source archive.
      v=${b#OST-}
      v=${v%-x86_64.AppImage}
      n=ost-$v-bundled-libraries-source
      if [ -f "$DIR/$n.tar" ]; then
        tar -tf "$DIR/$n.tar" > "$T/src.list"
      elif [ -f "$DIR/$n.tar.part00" ]; then
        cat "$DIR/$n.tar".part* | tar -tf - > "$T/src.list"
      else
        echo "::error::no $n.tar beside $b (the bundled libraries' source)"
        fail=1
        : > "$T/src.list"
      fi
      nsrc=0
      # shellcheck disable=SC2013  # source_version words have no spaces
      for sv in $(awk -F' [|] ' 'NF >= 5 && $1 ~ /^[|] [a-z0-9]/ { s = $4; sub(/^[0-9]+:/, "", s); print $3 "_" s }' \
                    "$r/usr/share/doc/ost/BUNDLED-LIBRARIES.md" | sort -u); do
        nsrc=$((nsrc + 1))
        grep -qxF "$n/$sv/$sv.dsc" "$T/src.list" || { echo "::error::$n.tar has no $sv/$sv.dsc"; fail=1; }
      done
      [ "$nsrc" -gt 0 ] || { echo "::error::$b's BUNDLED-LIBRARIES.md lists no source packages"; fail=1; }
      # The AppImage runtime's (libfuse, LGPL-2.1, is linked into it).
      for rf in fuse-3.15.0.tar.xz squashfuse-0.5.2.tar.gz; do
        grep -q "^$n/appimage-type2-runtime_[0-9]*/$rf\$" "$T/src.list" \
          || { echo "::error::$n.tar has no AppImage runtime source $rf"; fail=1; }
      done
      grep -q "^$n/appimage-type2-runtime_[0-9]*/type2-runtime-[0-9a-f]*\.tar\.gz\$" "$T/src.list" \
        || { echo "::error::$n.tar has no AppImage type2-runtime source"; fail=1; }
      grep -q '^| AppImage type2-runtime | ' "$r/usr/share/doc/ost/BUNDLED-LIBRARIES.md" \
        || { echo "::error::$b's BUNDLED-LIBRARIES.md doesn't list the AppImage runtime"; fail=1; }
      [ -s "$r/usr/share/common-licenses/LGPL-2.1" ] \
        || { echo "::error::$b has no usr/share/common-licenses/LGPL-2.1 (the runtime's libfuse)"; fail=1; }
      # Each library from an upstream release (FFmpeg): its licence and
      # BUILD-INFO in the AppImage, its source release and script in the
      # source archive (fetch-bundled-sources.sh's upstream/).
      nup=0
      awk -F' [|] ' '/^## / { on = ($0 ~ /^## From upstream releases/) } on && NF >= 7 && $1 ~ /^[|] [A-Z]/ && $1 != "| Component" { sub(/^[|] /, "", $1); print $1 "|" $2 "|" $4 "|" $6 }' \
        "$r/usr/share/doc/ost/BUNDLED-LIBRARIES.md" > "$T/uprows"
      while IFS='|' read -r name ver url by; do
        nup=$((nup + 1))
        lc=$(echo "$name" | tr '[:upper:]' '[:lower:]')
        need "$b" "$r" "usr/share/doc/$lc/BUILD-INFO"
        # (Either name: Qt's are LICENSE.*.txt only, FFmpeg's COPYING.* and
        # LICENSE.md; ls with both globs fails when one matches nothing.)
        [ -n "$(find "$r/usr/share/doc/$lc" -maxdepth 1 -type f \( -name 'COPYING*' -o -name 'LICENSE*' \) 2>/dev/null | head -n 1)" ] \
          || { echo "::error::$b has no licence file in usr/share/doc/$lc"; fail=1; }
        script=$(echo "$by" | grep -o 'desktop/packaging/[a-z0-9-]*\.sh' | head -n 1)
        for sf in "${url##*/}" "${script##*/}"; do
          grep -qxF "$n/upstream/$lc-$ver/$sf" "$T/src.list" \
            || { echo "::error::$n.tar has no upstream/$lc-$ver/$sf ($name's source)"; fail=1; }
        done
      done < "$T/uprows"
      [ "$nup" -eq 0 ] || echo "  $nup libraries from upstream releases; their licences and source checked"
      echo "  $nsrc source packages; their .dsc files checked in $n.tar"
      # Qt is linked as shared libraries, not compiled in.
      if readelf -d "$r/usr/bin/ost-desktop" | grep -q 'NEEDED.*libQt6Core\.so\.6'; then
        echo "  ok  ost-desktop links libQt6Core.so.6 dynamically"
      else
        echo "::error::$b: ost-desktop doesn't link Qt dynamically"
        fail=1
      fi ;;
    *.tar.gz)
      tar -xzf "$f" -C "$r"
      d=$(ls "$r")
      echo "== $b"
      need "$b" "$r/$d" LICENSE THIRD-PARTY-NOTICES.md THIRD-PARTY-NOTICES-teams-cli.md BUNDLED-LIBRARIES.md
      # The AppImage inside is checked like the one beside it.
      r="$r/$d" ;;
    *) rm -rf "$r"; continue ;;
  esac
  seen=$((seen + 1))
  echo "  licence files:"
  list "$r" | grep -vE '/share/doc/[^/]+/copyright$' || true
  rm -rf "$T/$b.d"
done
[ "$seen" -gt 0 ] || { echo "::error::no packages in $DIR"; exit 1; }
[ "$fail" = 0 ] || exit 1
echo "all $seen packages carry LICENSE and the third-party notices"
