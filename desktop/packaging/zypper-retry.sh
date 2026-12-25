#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# zypper-retry.sh <zypper command and arguments>: zypper -n -q <args>, tried three times. Before each
# retry it waits a minute and refreshes the repositories, because a Tumbleweed mirror can serve a
# repomd.xml whose files it hasn't got yet while a snapshot is being published (exit 104, "not found
# on medium"; release dry run 51063488554, 2026-12-22). A package that really doesn't exist fails
# the same way three times, so the third failure is the error.
set -u
try=1
while :; do
  zypper -n -q "$@" && exit 0
  st=$?
  if [ "$try" -ge 3 ]; then
    echo "::error::zypper $1 failed three times (exit $st)"
    exit "$st"
  fi
  echo "::warning::zypper $1 failed (exit $st, try $try of 3); refreshing the repositories"
  sleep "${OST_ZYPPER_RETRY_WAIT:-60}"
  zypper -n -q refresh -f || true
  try=$((try + 1))
done
