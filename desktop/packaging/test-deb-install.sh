#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# Install OST's .deb packages with apt and check that they run, on the
# Debian or Ubuntu release they were built for (as root, in its container):
#
#   sh desktop/packaging/test-deb-install.sh <dir with ost-desktop_*.deb and teams-cli_*.deb>
#
# - apt installs both packages, with their dependencies from the
#   distribution's own repositories (a package built for another release
#   stops here: its Qt private-ABI or library dependencies aren't there);
# - then test-installed-app.sh: both apps name Cargo.toml's version, ldd
#   finds all their libraries, and the desktop app starts headless with no
#   missing library, Qt plugin or QML module.
set -eu
D=${1:?usage: test-deb-install.sh <dir with the .deb files>}
SRC=$(cd "$(dirname "$0")/../.." && pwd)
# shellcheck source=/dev/null  # the build container's, read at run time
. /etc/os-release
echo "== $PRETTY_NAME"

export DEBIAN_FRONTEND=noninteractive
# apt as CI's workflows have it (tools/ci/apt-install.sh: apt-get update
# with each try, a time limit per try, three tries).
apt_install() { sh "$SRC/tools/ci/apt-install.sh" install "$@"; }
D=$(cd "$D" && pwd)
set -- "$D"/ost-desktop_*.deb "$D"/teams-cli_*.deb
[ $# = 2 ] && [ -f "$1" ] && [ -f "$2" ] || { echo "::error::$D needs one ost-desktop_*.deb and one teams-cli_*.deb"; exit 1; }
# The machine OST installs on runs systemd (every Debian and Ubuntu desktop
# does); this container doesn't. Without it here, apt would install systemd
# for PipeWire (which depends on it) together with systemd's own
# recommendations, systemd-resolved among them, which then tries to take
# over the container's /etc/resolv.conf. So systemd first, as a desktop has
# it, without those (TASK-0737).
if ! dpkg-query -W -f='${Status}' systemd 2>/dev/null | grep -q 'ok installed'; then
  apt_install -y -q --no-install-recommends systemd
fi
resolved_before=$(dpkg-query -W -f='${Status}' systemd-resolved 2>/dev/null | grep -c 'ok installed' || true)
# Absolute paths: apt takes them as files, not package names.
apt_install -y -q "$1" "$2"
dpkg-query -W ost-desktop teams-cli
# Installing OST never changes the machine's DNS set-up: no
# systemd-resolved that wasn't there (nothing OST depends on or recommends
# pulls it in once systemd is installed).
if [ "$resolved_before" = 0 ] && dpkg-query -W -f='${Status}' systemd-resolved 2>/dev/null | grep -q 'ok installed'; then
  echo "::error::installing OST's packages installed systemd-resolved (it changes the machine's DNS set-up)"
  exit 1
fi

sh "$SRC/desktop/packaging/test-installed-app.sh"
