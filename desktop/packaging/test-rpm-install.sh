#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# Install OST's .rpm packages with dnf (Fedora) or zypper (openSUSE) and
# check that they run, on the distribution they were built for (as root, in
# its container):
#
#   sh desktop/packaging/test-rpm-install.sh <dir with ost-desktop-*.rpm and teams-cli-*.rpm>
#
# - the package manager installs both packages, with their dependencies
#   from the distribution's own repositories (a Requires: that names a
#   package the distribution doesn't have stops here);
# - then test-installed-app.sh: both apps name Cargo.toml's version, ldd
#   finds all their libraries, and the desktop app starts headless with no
#   missing library, Qt plugin or QML module.
set -eu
D=${1:?usage: test-rpm-install.sh <dir with the .rpm files>}
SRC=$(cd "$(dirname "$0")/../.." && pwd)
# shellcheck source=/dev/null  # the build container's, read at run time
. /etc/os-release
echo "== $PRETTY_NAME"

D=$(cd "$D" && pwd)
# The packages themselves, not their -debuginfo or -debugsource.
set -- "$D"/ost-desktop-[0-9]*.rpm "$D"/teams-cli-[0-9]*.rpm
[ $# = 2 ] && [ -f "$1" ] && [ -f "$2" ] || { echo "::error::$D needs one ost-desktop-*.rpm and one teams-cli-*.rpm"; exit 1; }
if command -v dnf >/dev/null; then
  dnf install -y -q "$1" "$2"
else
  # Built here, so not signed.
  sh "$(dirname "$0")/zypper-retry.sh" install --allow-unsigned-rpm "$1" "$2"
fi
rpm -q ost-desktop teams-cli

sh "$SRC/desktop/packaging/test-installed-app.sh"
