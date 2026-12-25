#!/bin/sh
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# Fetch the packages an `apt-get install` (or `satisfy`) is about to
# download, eight at a time, into apt's cache, so one file the mirror serves
# slowly no longer holds up all the others:
#
#   sh tools/ci/apt-prefetch.sh install -y -q --no-install-recommends <packages>
#
# with the same apt-get arguments as the install after it, as root, after
# `apt-get update`. tools/ci/apt-install.sh, CI's one way to install, runs
# it in each of its tries. apt downloads one file at a time from a host. On
# 2026-12-15 Azure's mirror served runs of 50-80 files at 50-100 kB/s to
# some jobs while other jobs got the same files at 25 MB/s, and Lint spent
# 24 of its 30 minutes in apt (#659, #650; Build and test, Clippy and the
# package job lost up to 58 minutes the same way).
#
# Each file gets its own download with a time limit (15 s plus 1 s per MB);
# a file over it is fetched again from archive.ubuntu.com (60 s plus 1 s per
# 200 kB). apt-helper download-file (apt's own downloader) checks every file
# against its SHA-256 from apt's signed indexes and refuses one that doesn't
# match; only then does it go into apt's cache (OST_APT_ARCHIVES,
# apt-install.sh's folder, or else /var/cache/apt/archives), where apt-get
# takes it instead of downloading it. (apt-get trusts a cached file of the
# right size without checking its hash, so that check is the one that
# counts.) Whatever isn't fetched here, apt-get fetches itself as before, so
# a failure costs time, never correctness: this always exits 0. Outside
# GitHub Actions, as a user other than root, or without apt it does nothing.
set -u
# (apt-install.sh's own folder for the files, kept between its tries.)
archives=${OST_APT_ARCHIVES:-/var/cache/apt/archives}
if [ "${1:-}" = --one ]; then
  # One file (xargs runs these in parallel): <uri> <file name> <size> <hash>
  uri=$2 name=$3 size=$4 hash=$5
  tmp=$OST_PREFETCH_TMP/$name
  alt=$(printf %s "$uri" | sed -E 's#^https?://[^/]+/ubuntu/#http://archive.ubuntu.com/ubuntu/#')
  # (Where there's no other source to try, as on archive.ubuntu.com itself
  # or Debian's mirror, the one try gets the long limit.)
  limit=$((15 + size / 1000000))
  [ "$alt" != "$uri" ] || limit=$((60 + size / 200000))
  if timeout "$limit" "$OST_PREFETCH_HELPER" download-file "$uri" "$tmp" "$hash" > /dev/null 2>&1; then
    mv -f "$tmp" "$archives/$name" && echo "ok $size"
    exit 0
  fi
  rm -f "$tmp"
  if [ "$alt" != "$uri" ] &&
     timeout $((60 + size / 200000)) "$OST_PREFETCH_HELPER" download-file "$alt" "$tmp" "$hash" > /dev/null 2>&1; then
    mv -f "$tmp" "$archives/$name" && echo "slow $size $name"
    exit 0
  fi
  rm -f "$tmp"
  echo "missed $size $name"
  exit 0
fi

say() { echo "apt-prefetch: $*"; [ -z "${GITHUB_STEP_SUMMARY:-}" ] || echo "apt prefetch: $*" >> "$GITHUB_STEP_SUMMARY"; }
[ "${GITHUB_ACTIONS:-}" = true ] || exit 0
[ "$(id -u)" = 0 ] || exit 0
helper=/usr/lib/apt/apt-helper
command -v apt-get > /dev/null && [ -x "$helper" ] || exit 0

list=$(mktemp) uris=$(mktemp) hashes=$(mktemp)
# --print-uris lists what the command would download, one
# 'uri' name size [hash] per line, without installing anything. Its hash is
# the MD5 sum where the index has one (Ubuntu 26.10's indexes have none, and
# then it prints nothing), so each file's hash comes from the signed indexes
# instead: apt-cache show of the package's version (name_version_arch.deb,
# with an epoch's ":" as "%3a"), matched on the pool path, SHA-512 where the
# index has it (26.10 has only that) and else SHA-256. apt-get trusts a
# cached file of the right size without checking it again (a corrupted one
# only fails later, in dpkg), so a file without one of those hashes is left
# to apt-get.
# (Files already in the folder aren't listed.)
apt-get -o "Dir::Cache::Archives=$archives/" --print-uris -qq "$@" 2> /dev/null |
  sed -n "s/^'\([^' ]*\/pool\/[^' ]*\)' \([^ /]*\) \([0-9][0-9]*\)\( .*\)\{0,1\}$/\1 \2 \3/p" > "$uris"
# shellcheck disable=SC2046  # one package=version per word
apt-cache show $(awk '{ n = $2; sub(/\.deb$/, "", n); split(n, p, "_"); gsub(/%3a/, ":", p[2]); print p[1] "=" p[2] }' "$uris") 2> /dev/null |
  awk 'function out() { if (f != "" && h512 != "") print f, "SHA512", h512; else if (f != "" && h256 != "") print f, "SHA256", h256
                         f = h256 = h512 = "" }
       /^Filename: / { f = $2 } /^SHA256: / { h256 = $2 } /^SHA512: / { h512 = $2 } /^$/ { out() } END { out() }' > "$hashes"
# (The uri's path is percent-encoded: "+" is "%2b".)
awk 'NR == FNR { t[$1] = $2; h[$1] = $3; next }
     { k = $1; sub(/^.*\/pool\//, "pool/", k)
       gsub(/%2[bB]/, "+", k); gsub(/%3[aA]/, ":", k); gsub(/%7[eE]/, "~", k)
       ok = (t[k] == "SHA512" && length(h[k]) == 128) || (t[k] == "SHA256" && length(h[k]) == 64)
       if ((k in h) && ok && h[k] !~ /[^0-9a-f]/) print $1, $2, $3, t[k] ":" h[k] }' "$hashes" "$uris" > "$list"
n=$(wc -l < "$list")
rm -f "$uris" "$hashes"
if [ "$n" = 0 ]; then rm -f "$list"; exit 0; fi
mkdir -p "$archives/partial"
OST_PREFETCH_TMP=$(mktemp -d -p "$archives/partial")
# apt-helper downloads as _apt, as apt does.
chown _apt "$OST_PREFETCH_TMP" 2> /dev/null || true
OST_PREFETCH_HELPER=$helper
export OST_PREFETCH_TMP OST_PREFETCH_HELPER
out=$(mktemp)
start=$(date +%s)
xargs -P 8 -n 4 sh "$0" --one < "$list" > "$out" 2> /dev/null || true
took=$(($(date +%s) - start))
mb() { awk '{ s += $2 } END { printf "%.0f", s / 1e6 }'; }
got=$(grep -cE '^(ok|slow) ' "$out" || true)
slow=$(grep -c '^slow ' "$out" || true)
missed=$(grep -c '^missed ' "$out" || true)
say "$got of $n files ($(grep -E '^(ok|slow) ' "$out" | mb) MB) in ${took}s; $slow over their time limit, fetched from archive.ubuntu.com; $missed left to apt-get"
grep -E '^(slow|missed) ' "$out" | head -n 20 | sed 's/^/apt-prefetch:   /'
rm -rf "$OST_PREFETCH_TMP" "$list" "$out"
exit 0
