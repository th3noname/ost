#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# Update OST's AUR packages (ost, ost-bin) to a released version and push
# them. Run as root in an archlinux container once the release has its
# AppImage (the release workflow's aur job):
#
#   AUR_SSH_KEY=<private key> SHA256SUMS=<file> sh desktop/packaging/update-aur.sh <version>
#   SHA256SUMS=<file> sh desktop/packaging/update-aur.sh --check <version>
#
# --check (the aur job when there is no AUR key, TASK-0282): everything but
# the AUR. The PKGBUILDs get the version, fresh sums and .SRCINFO, the sums
# are held to SHA256SUMS, .SRCINFO is compared with a second
# makepkg --printsrcinfo, and namcap checks the PKGBUILD when it can be
# installed. No key is read, no ssh is set up, the AUR remote is never
# cloned and nothing is pushed, with or without AUR_SSH_KEY.
#
# For each desktop/packaging/aur/<pkg>/PKGBUILD: pkgver=<version>, pkgrel=1,
# fresh sums (updpkgsums) and .SRCINFO, pushed to aur.archlinux.org/<pkg>.git
# (the first push creates the package). SHA256SUMS is the release's own
# (the workflow checks its build-provenance attestation first): a release
# file a PKGBUILD downloads (ost-bin's AppImage) must have the sum it lists,
# so what goes to the AUR is what was built and attested: ost-bin's AppImage,
# and the release's source archive of the tag (ost-<version>-source.tar.gz)
# that ost builds from. A source that isn't a release file fails the update
# (Q25, TASK-0572; ost used to build from GitHub's archive of the tag, which
# no release file covered, and was skipped here).
set -eu
CHECK=""
if [ "${1:-}" = --check ]; then CHECK=1; shift; fi
V=${1:?usage: update-aur.sh [--check] <version>}
SRC=$(cd "$(dirname "$0")/../.." && pwd)
[ -n "$CHECK" ] || : "${AUR_SSH_KEY:?the AUR push key (or --check: build and check without pushing)}"
: "${SHA256SUMS:?the SHA256SUMS file of the release}"
SUMS=$(cd "$(dirname "$SHA256SUMS")" && pwd)/$(basename "$SHA256SUMS")

pacman -Syu --noconfirm --needed base-devel pacman-contrib git openssh >/dev/null
[ -z "$CHECK" ] || pacman -S --noconfirm --needed namcap >/dev/null 2>&1 || echo "namcap could not be installed: the PKGBUILDs are checked without it"
id builder >/dev/null 2>&1 || useradd -m builder
# The builder's home (AUR_HOME: the tests' stand-in for /home/builder).
H=${AUR_HOME:-/home/builder}
# The push key and ssh, only when pushing (the block isn't indented for its heredoc).
if [ -z "$CHECK" ]; then
install -d -m 700 -o builder "$H/.ssh"
printf '%s\n' "$AUR_SSH_KEY" > "$H/.ssh/aur"
chmod 600 "$H/.ssh/aur"
# AUR's host key, as https://wiki.archlinux.org/title/AUR_submission_guidelines
# lists it (SHA256:RFzBCUItH9LZS0cKB5UE6ceAYhBD5C8GeOBip8Z11+4), not one
# fetched at push time: any other key fails the first ssh contact (the
# clone below), before anything is pushed. Only this file is trusted (no
# system known_hosts, no learning new keys).
#
# Rotating it, when Arch announces a new AUR host key (arch-announce or
# aur-general) or the clone fails with "Host key verification failed":
#   1. Take the new ed25519 fingerprint from the wiki page above and the
#      announcement, two sources that don't depend on the connection
#      being checked.
#   2. ssh-keyscan -t ed25519 aur.archlinux.org | ssh-keygen -lf - must
#      print that same fingerprint; only then copy the key line here and
#      update the fingerprint in this comment.
#   3. Land it as a reviewed pull request; the next release's aur job
#      uses it. Never switch StrictHostKeyChecking off to get a push
#      through.
AUR_HOST_KEY='aur.archlinux.org ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIEuBKrPzbawxA/k2g6NcyV5jmqwJ2s+zpgZGZ7tpLIcN'
echo "$AUR_HOST_KEY" > "$H/.ssh/known_hosts"
cat > "$H/.ssh/config" <<'EOF'
Host aur.archlinux.org
  User aur
  IdentityFile ~/.ssh/aur
  IdentitiesOnly yes
  StrictHostKeyChecking yes
  UserKnownHostsFile ~/.ssh/known_hosts
  GlobalKnownHostsFile /dev/null
  UpdateHostKeys no
  CheckHostIP no
EOF
chown -R builder "$H/.ssh"
fi

# Every file a .SRCINFO downloads (source = <name>::<url>) is a release file
# with the sha256sum SHA256SUMS lists for it; anything else fails.
check_release_sums() {
  awk '$1 ~ /^source(_[a-z0-9_]+)?$/ { n[$1]++; split($3, a, "::"); src[$1, n[$1]] = a[1] }
       $1 ~ /^sha256sums(_[a-z0-9_]+)?$/ { k = $1; sub(/^sha256sums/, "source", k); m[k]++; print src[k, m[k]], $3 }' "$1" |
  while read -r name sum; do
    want=$(awk -v f="$name" '$2 == f || $2 == "*" f { print $1 }' "$SUMS")
    if [ -z "$want" ]; then echo "$name: not a release file (not in SHA256SUMS)" >&2; return 1; fi
    [ "$sum" = "$want" ] || { echo "$name: sha256 $sum, but the release's SHA256SUMS has $want" >&2; return 1; }
    echo "$name: matches the release's SHA256SUMS"
  done
}

for dir in "$SRC"/desktop/packaging/aur/*/; do
  pkg=$(basename "$dir")
  W="$H/aur-$pkg"
  rm -rf "$W"
  if [ -n "$CHECK" ]; then
    install -d -o builder "$W"
  else
    su builder -c "git clone -q ssh://aur@aur.archlinux.org/$pkg.git '$W'"
  fi
  # The AUR repo holds only the PKGBUILD, .SRCINFO and the files they name.
  find "$dir" -maxdepth 1 -type f -exec cp {} "$W/" \;
  chown -R builder "$W"
  su builder -c "cd '$W' && sed -i 's/^pkgver=.*/pkgver=$V/; s/^pkgrel=.*/pkgrel=1/' PKGBUILD && updpkgsums && makepkg --printsrcinfo > .SRCINFO"
  check_release_sums "$W/.SRCINFO"
  if [ -n "$CHECK" ]; then
    su builder -c "cd '$W' && makepkg --printsrcinfo | diff -u .SRCINFO -" || { echo "$pkg: .SRCINFO differs from a second makepkg --printsrcinfo" >&2; exit 1; }
    if command -v namcap >/dev/null 2>&1; then su builder -c "cd '$W' && namcap PKGBUILD"; fi
    echo "$pkg $V: built and checked"
    continue
  fi
  # Only with the key, never in --check (which went on to the next package above).
  [ -n "${AUR_SSH_KEY:-}" ] || { echo "update-aur: no AUR key; not pushing" >&2; exit 1; }
  if su builder -c "cd '$W' && git add -A && git diff --cached --quiet"; then
    echo "$pkg: already at $V"
    continue
  fi
  su builder -c "cd '$W' && git -c user.name='Randy Northrup' -c user.email='randy.northrup@gmail.com' commit -q -m 'Update to $V' && git push -q origin HEAD:master"
  echo "$pkg $V pushed"
done
[ -z "$CHECK" ] || echo "update-aur --check: the AUR packages for $V are built and checked; nothing was pushed to the AUR"
