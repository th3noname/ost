#!/usr/bin/env bash
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# teams_desktop.sh: Teams desktop (new Teams on a Windows 11 test PC, e.g. testpc1 signed in as
# ost-test1) side of the perf benchmark (docs/perf/benchmarks.md). Runs on the laptop; drives the PC
# named by TDHOST (required: TDHOST=testpc1 or testpc2, never assumed) over ssh with
# teams_desktop.ps1 and the Teams WebView2 over a CDP tunnel with teams_cdp.mjs.
#
#   teams_desktop.sh cdp-on            set WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=$RPORT
#                                      (user env var), restart Teams, open the tunnel
#   teams_desktop.sh startup cold|warm N
#        cold: every ms-teams/msedgewebview2 stopped >= 65 s before launch (the file cache can't be
#        dropped on Windows without a reboot); warm: relaunch right after quitting (< 10 s).
#        Start = launch wall clock on the PC (teams_desktop.ps1 -Action launch), stop = chat list /
#        interactive seen in the page with Date.now() on the same clock.
#   teams_desktop.sh metrics N [list]  N runs of the interactive metrics
#   teams_desktop.sh idle              10 min idle, then private working set (MB) and CPU % over 60 s
#   teams_desktop.sh receive [secs]    receive_latency of the pings tools/perf/ping.sh sends meanwhile
#   teams_desktop.sh ram20 [N]         open targets.json chats20, 1.5 s apart, then private working set
#                                      (FRESH=1: Teams restarted before each pass)
#   teams_desktop.sh callcpu N         echo-bot test call, CPU % over 20 s from 3 s after connect
#   teams_desktop.sh size              install_mb (MSTeams package folder) and download_mb (the MSIX)
#   teams_desktop.sh cdp-off           remove the env var, restart Teams normally, close the tunnel, and
#                                      read back that neither the env var nor a running Teams process
#                                      has the debugging port: prints "cdp-off READBACK: off" (exit 0),
#                                      "on ..." (exit 1) or "NOT READ BACK ..." (exit 2)
#
# Every batch first checks Windows CPU over 10 s (< 15%, FORCE=1 overrides) and records it with free
# RAM and vmmemWSL CPU as "load". Metric batches take the laptop's wslbuild.$TDHOST.lock (flock -n,
# at most ~20 min) so no new WSL build starts on that PC meanwhile; it's released right after.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
H=${TDHOST:?teams_desktop.sh: set TDHOST to the Teams PC (testpc1 or testpc2)}
RPORT=${RPORT:-9538}     # WebView2 debugging port on the PC
LPORT=${LPORT:-9539}     # local end of the tunnel
OUT=${OUT:-/tmp/claude-1000/-home-randy/1aef880d-8949-41e5-b7ba-2bfdba08c825/scratchpad/perfbench/teams-results.jsonl}
BUILDLOCK=${BUILDLOCK:-$HOME/.local/share/ost-remaining/wslbuild.$H.lock}
PS='powershell -NoProfile -ExecutionPolicy Bypass -File C:\Users\Technician\ost-perf\teams_desktop.ps1'
CDP() { node "$HERE/teams_cdp.mjs" "$@"; }
rps() { timeout "${T:-120}" ssh -o BatchMode=yes "$H" "$PS $*" 2>&1 | grep -v -i -e post-quantum -e 'store now' -e 'may need to be upgraded' | tr -d '\r'; }
push() { timeout 60 ssh -o BatchMode=yes "$H" 'mkdir -Force C:\Users\Technician\ost-perf | Out-Null' >/dev/null 2>&1; timeout 60 scp -q "$HERE/teams_desktop.ps1" "$H:ost-perf/teams_desktop.ps1" 2>/dev/null; }
load_note() {
  local l cpu; l=$(rps -Action load | grep cpu_pct)
  cpu=$(sed -n 's/.*cpu_pct=\([0-9.]*\).*/\1/p' <<<"$l")
  if [ "${FORCE:-0}" != 1 ] && awk -v c="$cpu" 'BEGIN{exit !(c>=15)}'; then echo "$H busy: $l" >&2; return 1; fi
  echo "$H $l${FORCE:+ forced}"
}
# Whether ssh's command line ($1) forwards LPORT to RPORT on this run's PC: a tunnel another run
# left on LPORT for another PC (or port) is never taken for this one's.
tunnel_args_ok() { [[ " $1 " == *" -L $LPORT:127.0.0.1:$RPORT "* && " $1 " == *" $H "* ]]; }
# The listener on LPORT is this PC's tunnel, or there is none; else it stops (exit 3).
tunnel_check() {
  local p a
  for p in $(ss -ltnpH "sport = :$LPORT" | grep -o 'pid=[0-9]*' | cut -d= -f2 | sort -u); do
    a=$(ps -o args= -p "$p" 2>/dev/null || true)
    tunnel_args_ok "$a" || { echo "LPORT $LPORT is taken by another tunnel or program (pid $p: $a), not $H:$RPORT; close it or set LPORT" >&2; exit 3; }
  done
}
tunnel_up() { tunnel_check; ss -ltn "sport = :$LPORT" | grep -q LISTEN || ssh -f -N -o ExitOnForwardFailure=yes -L "$LPORT:127.0.0.1:$RPORT" "$H" 2>/dev/null; }
tunnel_down() { for p in $(ss -ltnpH "sport = :$LPORT" | grep -o 'pid=[0-9]*' | cut -d= -f2 | sort -u); do [ "$(ps -o comm= -p "$p")" = ssh ] && kill "$p"; done; }
# What Teams on the PC runs with, each part behind a fixed marker: ENV=[the user's
# WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS] PROCDBG=[ms-teams/msedgewebview2 processes whose command line
# has remote-debugging-port] PROCS=[all of them]. As -EncodedCommand: no quoting lost on the way (a
# runner's own query once lost its quotes, failed, and was read as "off": 2026-12-24).
# Any error stops it before DONE=[1] (a standalone PowerShell would go on after a non-terminating
# one and print markers that look like a good read) and prints ERROR=[...] instead.
PS_DBG=$(cat <<'PS1'
$ErrorActionPreference = 'Stop'
try {
  $v = [Environment]::GetEnvironmentVariable('WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS', 'User')
  "ENV=[$v]"
  $all = @(Get-CimInstance Win32_Process -Filter "Name='ms-teams.exe' or Name='msedgewebview2.exe'")
  $d = @($all | Where-Object { $_.CommandLine -match 'remote-debugging-port' })
  "PROCDBG=[$($d.Count)] PROCS=[$($all.Count)]"
  "DONE=[1]"
} catch { "ERROR=[$($_.Exception.Message)]" }
PS1
)
dbg_raw() { timeout 60 ssh -o BatchMode=yes "$H" "powershell -NoProfile -EncodedCommand $(printf '%s' "$PS_DBG" | iconv -t UTF-16LE | base64 -w0)" </dev/null 2>&1 | tr -d '\r'; }
# off / on / NOT READ BACK: all four markers and no error, or it can't say (a missing marker, or
# PowerShell's error text next to them, is never "off").
dbg_verdict() {
  local o e p n; o=$(cat)
  e=$(grep -o 'ENV=\[[^]]*\]' <<<"$o" | head -1 || true); p=$(grep -o 'PROCDBG=\[[0-9]*\]' <<<"$o" | head -1 || true); n=$(grep -o 'PROCS=\[[0-9]*\]' <<<"$o" | head -1 || true)
  if [ -z "$e" ] || [ -z "$p" ] || [ -z "$n" ] || ! grep -q 'DONE=\[1\]' <<<"$o" \
     || grep -qE 'ERROR=\[|FullyQualifiedErrorId|CategoryInfo|Exception' <<<"$o"; then
    echo "NOT READ BACK ($(head -c 120 <<<"$o" | tr '\n' ' '))"; return
  fi
  if [[ "$e" == *remote-debugging* ]] || [ "$p" != "PROCDBG=[0]" ]; then echo "on ($e $p $n)"; else echo "off ($e $p $n)"; fi
}
# The record's UTC time to the millisecond: %N in full, less its last six digits
# (uutils' date drops %N's leading zeros for %3N: see ci_guard.sh).
utc_ms() { local t; t=$(date -u +%Y-%m-%dT%H:%M:%S.%N); echo "${t%??????}Z"; }
emit() { # metric key value run load [note]
  printf '{"client":"teams-desktop","host":"%s","metric":"%s","run":%s,"%s":%s,"load":"%s","ts":"%s"%s}\n' \
    "$H" "$1" "$4" "$2" "$3" "$5" "$(utc_ms)" "${6:+,\"note\":\"$6\"}" | tee -a "$OUT"
}
field() { tr -d , | sed -n "s/.*$1=\([0-9.]*\).*/\1/p"; }   # PowerShell prints 1,538.6
with_buildlock() { # run "$@" holding the build lock if it is free (never wait for it)
  exec 8>"$BUILDLOCK"
  if flock -n 8; then echo "holding $BUILDLOCK" >&2; timeout 1200 "$@" || true; flock -u 8; else echo "build lock busy; not taking it" >&2; "$@"; fi
  exec 8>&-
}

cmd=${1:-}; shift || true
case "$cmd" in
  cdp-on)
    push; rps -Action cdp-on -Port "$RPORT"; rps -Action stop; rps -Action launch; sleep 15; tunnel_up
    rps -Action status -Port "$RPORT" | grep -E 'listen|env|version|windows' ;;
  cdp-off)
    rps -Action cdp-off; rps -Action stop; rps -Action launch; tunnel_down; sleep 15
    rps -Action status -Port "$RPORT" | grep -E 'listen|env' || true
    v=$( { dbg_raw || true; } | dbg_verdict); echo "cdp-off READBACK: $v"
    case "$v" in off*) ;; on*) exit 1 ;; *) exit 2 ;; esac ;;
  dbg-verdict)   # (the read-back's verdict on a sample on stdin: the script's own test)
    dbg_verdict ;;
  tunnel-args-ok)   # (whether an ssh command line is this PC's tunnel: the script's own test)
    tunnel_args_ok "$1" ;;
  startup)
    kind=$1; n=${2:-5}; tunnel_up
    for i in $(seq $(( ${RUN0:-0} + 1 )) $(( ${RUN0:-0} + n ))); do  # RUN0: run-number offset when resuming
      L=$(load_note)
      rps -Action stop
      if [ "$kind" = cold ]; then sleep 65; L="$L, all Teams processes stopped 65 s before launch"; fi
      t0=$(rps -Action launch | field t0)
      CDP startup --port "$LPORT" --t0 "$t0" --kind "$kind" --run "$i" --client teams-desktop --host "$H" --out "$OUT" --load "$L" --timeout 180000 || echo "startup run $i failed" >&2
      sleep 20
    done ;;
  metrics)
    n=${1:-5}; list=${2:-}; tunnel_up
    L=$(load_note)
    with_buildlock node "$HERE/teams_cdp.mjs" run --port "$LPORT" --client teams-desktop --host "$H" --out "$OUT" --runs "$n" --load "$L" --load-cmd "$0" ${list:+--metrics "$list"} ;;
  receive)   # receive_latency: watch targets.json receive_chat for N s (default 150) while ping.sh
             # sends from SENDER (default linuxlt, as OST Test 2); see tools/perf/README.md
    secs=${1:-150}; tunnel_up; L=$(load_note)
    CDP receive --port "$LPORT" --client teams-desktop --host "$H" --out "$OUT" --load "$L" --secs "$secs" --sender-host "${SENDER:-linuxlt}" ;;
  loadnote)  # one measurement's load note (teams_cdp.mjs --load-cmd)
    echo "$H $(rps -Action load | grep cpu_pct)" ;;
  idle)
    tunnel_up; CDP neutral --port "$LPORT"
    echo "idle 10 min"; sleep 600
    L=$(FORCE=1 load_note)
    for i in 1 2 3 4 5; do   # five consecutive 60 s windows after the 10 min
      s=$(T=180 rps -Action sample -Seconds 60); echo "$s"
      emit idle_ram_mb mb "$(field private_ws_mb <<<"$s" | tr -d ,)" "$i" "$L" "private working set, ms-teams + WebView2 tree, $((10 + i - 1)) min idle; private bytes $(field private_mb <<<"$s" | tr -d ,) MB; working set $(field ws_mb <<<"$s" | tr -d ,) MB"
      emit idle_cpu_pct pct "$(field cpu_pct <<<"$s")" "$i" "$L" "60 s window starting $((10 + i - 1)) min idle"
    done ;;
  ram20)
    # N passes; FRESH=1 restarts Teams before each (90 s to settle), as OST's runs are each a
    # new launch; otherwise the passes repeat in the running Teams session.
    tunnel_up; L=$(load_note)
    for i in $(seq "${1:-1}"); do
      how="same session"
      if [ "${FRESH:-0}" = 1 ]; then rps -Action stop >/dev/null; rps -Action launch >/dev/null; sleep 90; tunnel_up; how="Teams started 90 s before"; fi
      # (Fewer than 20 chats shown: no sample for this pass.)
      if ! CDP open20 --port "$LPORT"; then continue; fi
      sleep 3
      s=$(rps -Action sample -Seconds 2); echo "$s"
      emit ram_20chats_mb mb "$(field private_ws_mb <<<"$s" | tr -d ,)" "$i" "$L" "private working set after pass $i of opening targets.json chats20 ($how); private bytes $(field private_mb <<<"$s" | tr -d ,) MB; working set $(field ws_mb <<<"$s" | tr -d ,) MB"
    done ;;
  callcpu)
    n=${1:-5}; tunnel_up
    for i in $(seq "$n"); do
      L=$(load_note)
      # (A call that never connects is no sample: skip the run.)
      if ! CDP testcall --port "$LPORT"; then CDP hangup --port "$LPORT" || true; sleep 30; continue; fi
      sleep 3
      s=$(rps -Action sample -Seconds 20); echo "$s"
      emit call_cpu_pct pct "$(field cpu_pct <<<"$s")" "$i" "$L" "echo-bot test call, no camera on $H, 20 s from 3 s after connect"
      CDP hangup --port "$LPORT"; sleep 30
    done ;;
  size)
    s=$(T=600 rps -Action size); echo "$s"
    emit install_mb mb "$(field install_mb <<<"$s" | tr -d ,)" 1 "" "MSTeams package folder in WindowsApps (excludes the shared WebView2 runtime)"
    # the x64 MSIX that teamsbootstrapper.exe downloads (fwlink 2196106)
    len=$(curl -sIL https://go.microsoft.com/fwlink/?linkid=2196106 | tr -d '\r' | awk 'tolower($1)=="content-length:"{v=$2} END{print v}')
    emit download_mb mb "$(awk -v b="$len" 'BEGIN{printf "%.1f", b/1048576}')" 1 "" "MSTeams-x64.msix via go.microsoft.com/fwlink/?linkid=2196106" ;;
  *) sed -n '2,24p' "$0"; exit 2 ;;
esac
