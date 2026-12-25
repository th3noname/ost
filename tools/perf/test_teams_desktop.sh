#!/usr/bin/env bash
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# Tests for teams_desktop.sh's parts that need no test PC (TASK-1114): it refuses to run without
# TDHOST; cdp-off's read-back says off, on or NOT READ BACK from what the PC printed (a missing
# marker, or PowerShell's error text even next to good-looking markers, is never "off"); and a
# tunnel already on LPORT is used only if it goes to this PC's debugging port.
set -u
TD="$(cd "$(dirname "$0")" && pwd)/teams_desktop.sh"
fails=0
ok() { echo "ok: $1"; }
bad() { echo "FAIL: $1"; fails=$((fails + 1)); }

out=$(env -u TDHOST bash "$TD" dbg-verdict </dev/null 2>&1); rc=$?
if [ $rc -ne 0 ] && grep -q "set TDHOST" <<<"$out"; then ok "without TDHOST it refuses and names it"; else bad "without TDHOST: rc $rc, $out"; fi

verdict() { printf '%s\n' "$1" | TDHOST=nowhere bash "$TD" dbg-verdict; }
check() { # sample, wanted start of the verdict
  local got; got=$(verdict "$1")
  case "$got" in "$2"*) ok "'$(head -c 60 <<<"$1" | tr '\n' ' ')' -> $2" ;; *) bad "'$1' -> '$got', wanted $2" ;; esac
}
check $'ENV=[--remote-debugging-port=9644]\nPROCDBG=[3] PROCS=[9]\nDONE=[1]' "on"
check $'ENV=[]\nPROCDBG=[0] PROCS=[9]\nDONE=[1]' "off"
check $'ENV=[]\nPROCDBG=[2] PROCS=[9]\nDONE=[1]' "on"
# PowerShell's error text next to markers that look good (a process read that failed and went on).
check $'Get-CimInstance : Access denied\n    + CategoryInfo          : PermissionDenied: (:) [Get-CimInstance], CimException\n    + FullyQualifiedErrorId : HRESULT 0x80041003\nENV=[]\nPROCDBG=[0] PROCS=[0]\nDONE=[1]' "NOT READ BACK"
check $'ENV=[]\nERROR=[Access denied]' "NOT READ BACK"
check $'ENV=[]\nPROCDBG=[0] PROCS=[9]' "NOT READ BACK"
check $'GetEnvironmentVariable : Exception calling "GetEnvironmentVariable" with "1" argument(s)' "NOT READ BACK"
check '' "NOT READ BACK"
check $'ENV=[]' "NOT READ BACK"

# A tunnel already on LPORT is taken only if it goes to this PC's port.
targs() { TDHOST=$1 LPORT=9539 RPORT=9538 bash "$TD" tunnel-args-ok "$2"; }
if targs testpc1 "ssh -f -N -o ExitOnForwardFailure=yes -L 9539:127.0.0.1:9538 testpc1"; then ok "this PC's tunnel is taken"; else bad "this PC's tunnel refused"; fi
if targs testpc2 "ssh -f -N -o ExitOnForwardFailure=yes -L 9539:127.0.0.1:9538 testpc1"; then bad "testpc1's tunnel taken for testpc2"; else ok "another PC's tunnel is refused"; fi
if targs testpc1 "ssh -f -N -o ExitOnForwardFailure=yes -L 9539:127.0.0.1:9600 testpc1"; then bad "a tunnel to another port taken"; else ok "a tunnel to another port is refused"; fi
if targs testpc1 "node server.js 9539"; then bad "another program taken for the tunnel"; else ok "another program on the port is refused"; fi

if [ $fails -ne 0 ]; then echo "teams_desktop.sh: $fails failed"; exit 1; fi
echo "teams_desktop.sh: all passed"
