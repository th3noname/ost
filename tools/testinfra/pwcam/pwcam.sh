#!/bin/bash
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
# pwcam.sh: a virtual camera as a PipeWire node, where there is no /dev/video (WSL, a CI box) or a
# test needs a known picture. OST lists it as a camera (Video/Source, media.role Camera) and opens it
# with OST_CAMERA_DEVICE=pipewire:<name>. Needs PipeWire running and gstreamer1.0-pipewire +
# gstreamer1.0-tools.
#
#   pwcam.sh start [--name N] [--pattern smpte|ball|snow|black|file:PATH] [--size WxH] [--fps F]
#       smpte (default) scrolls, so frames differ; file: an image (held) or a video (played once)
#   pwcam.sh stop [--name N]      pwcam.sh status      pwcam.sh shot [--name N] FILE.png
#   pwcam.sh selftest             start, check the node, read it after 2 s idle (no backlog burst,
#                                 steady rate), grab two frames, check they show the pattern and
#                                 move, stop
set -euo pipefail
run=${XDG_RUNTIME_DIR:-/tmp}
name=ost-testcam pattern=smpte size=1280x720 fps=30
cmd=${1:-status}; [ $# -gt 0 ] && shift
args=()
while [ $# -gt 0 ]; do
  case $1 in
    --name) name=$2; shift 2;; --pattern) pattern=$2; shift 2;; --size) size=$2; shift 2;; --fps) fps=$2; shift 2;;
    *) args+=("$1"); shift;;
  esac
done
[[ $name =~ ^[A-Za-z0-9_.-]+$ ]] || { echo "pwcam: --name: letters, digits, _ . - only" >&2; exit 2; }
[[ $size =~ ^([0-9]+)x([0-9]+)$ ]] || { echo "pwcam: --size WxH" >&2; exit 2; }
w=${BASH_REMATCH[1]} h=${BASH_REMATCH[2]}
pidf=$run/pwcam-$name.pid

node_json() { # the node's id, class, role and state, or nothing
  pw-dump 2>/dev/null | python3 -I -c '
import json, sys
for o in json.load(sys.stdin):
    info = o.get("info") or {}
    p = info.get("props") or {}
    if o.get("type", "").endswith(":Node") and p.get("node.name") == sys.argv[1]:
        print(json.dumps({"id": o["id"], "class": p.get("media.class"), "role": p.get("media.role"),
                          "description": p.get("node.description"), "state": info.get("state")}))
' "$name"
}

start() {
  if [ -f "$pidf" ] && kill -0 "$(cat "$pidf")" 2>/dev/null; then echo "pwcam: $name is running (pid $(cat "$pidf"))"; return 0; fi
  [ -n "$(node_json)" ] && { echo "pwcam: a node named $name exists already (not ours); pick another --name" >&2; exit 3; }
  local caps="video/x-raw,format=YUY2,width=$w,height=$h,framerate=$fps/1" src
  case $pattern in
    smpte) src=(videotestsrc is-live=true pattern=smpte horizontal-speed=4);;
    ball|snow|black) src=(videotestsrc is-live=true "pattern=$pattern");;
    file:*) local f=${pattern#file:}; [ -r "$f" ] || { echo "pwcam: cannot read $f" >&2; exit 2; }
      case ${f,,} in
        *.png|*.jpg|*.jpeg) src=(filesrc "location=$f" ! decodebin ! imagefreeze is-live=true);;
        # a video is not live: identity paces it to the clock for the leaky queue below. It
        # still holds until the first reader and then sends the frames it owes at once (2 s:
        # ~95 frames in the 1st second, then 30 a second; testpc1 2026-12-23): start the reader first
        *) src=(filesrc "location=$f" ! decodebin ! identity sync=true);;
      esac;;
    *) echo "pwcam: unknown --pattern $pattern" >&2; exit 2;;
  esac
  # gst-launch joins its arguments and parses them again: the structure goes in quotes, with the
  # description's own quotes escaped
  local props="props,media.class=(string)Video/Source,media.role=(string)Camera,node.name=(string)$name,node.description=(string)\\\"OST test camera ($name)\\\""
  # The leaky queue keeps the source from blocking while nobody reads the node: pipewiresink holds
  # the pipeline then, and a live source catches up when a reader comes, sending every missed frame
  # at once (20 s idle at 30 fps: 599 stale frames in the reader's first half second, measured on
  # testpc1 2026-12-23). With the queue the reader gets the rate from the first frame.
  setsid gst-launch-1.0 -q "${src[@]}" ! videoconvert ! videoscale ! videorate ! "$caps" ! \
    queue leaky=downstream max-size-buffers=3 max-size-bytes=0 max-size-time=0 ! \
    pipewiresink mode=provide "client-name=$name" "stream-properties=\"$props\"" >"$run/pwcam-$name.log" 2>&1 < /dev/null &
  echo $! > "$pidf"
  local _; for _ in $(seq 50); do [ -n "$(node_json)" ] && break; sleep 0.1; done
  if [ -z "$(node_json)" ]; then cat "$run/pwcam-$name.log" >&2; stop >/dev/null 2>&1 || true; echo "pwcam: the node did not appear" >&2; exit 1; fi
  echo "OST_CAMERA_DEVICE=pipewire:$name"
}

stop() {
  [ -f "$pidf" ] || { echo "pwcam: $name is not running"; return 0; }
  local p; p=$(cat "$pidf")
  # only our own gst-launch (the pid file's process, if it is still gst-launch)
  if [ "$(ps -o comm= -p "$p" 2>/dev/null)" = gst-launch-1.0 ]; then kill "$p"; fi
  rm -f "$pidf"; echo "pwcam: $name stopped"
}

shot() { # one frame from the node, as PNG
  local out=${args[0]:?pwcam shot FILE.png}
  timeout 15 gst-launch-1.0 -q pipewiresrc "target-object=$name" num-buffers=1 ! videoconvert ! pngenc ! filesink "location=$out" >/dev/null 2>&1
  [ -s "$out" ] && echo "$out"
}

selftest() {
  name=pwcam-selftest-$$; pidf=$run/pwcam-$name.pid
  local ok=1 d; d=$(mktemp -d)
  # shellcheck disable=SC2064  # the folder expands now: it is local
  trap "stop >/dev/null 2>&1; rm -rf '$d'" EXIT
  echo "== pwcam selftest ($name)"
  start >/dev/null || { echo "  FAIL start"; exit 1; }
  local nj; nj=$(node_json); echo "  node $nj"
  if [[ $nj == *'"class": "Video/Source"'* && $nj == *'"role": "Camera"'* ]]; then echo "  ok   Video/Source, role Camera"; else echo "  FAIL node class/role"; ok=0; fi
  # idle first: a source that blocked while nobody read it bursts its backlog at the first reader
  sleep 2
  local rate; rate=$(timeout 3 gst-launch-1.0 -v pipewiresrc "target-object=$name" ! videoconvert ! fakesink sync=false silent=false 2>&1 | python3 -I -c '
import sys, time
t0 = time.monotonic(); first = total = 0
for line in sys.stdin:
    if "chain" in line:
        total += 1; first += time.monotonic() - t0 < 1.0
print(first, total)') || true
  local first=${rate% *} total=${rate#* }
  if [ "${first:-x}" -le $((fps * 3 / 2)) ] 2>/dev/null && [ "$total" -ge $((fps * 2)) ]; then
    echo "  ok   rate: $first frames in the 1st second, $total in 3 s at $fps fps"
  else echo "  FAIL rate: ${first:-?} frames in the 1st second (at most $((fps * 3 / 2))), ${total:-?} in 3 s (at least $((fps * 2)))"; ok=0; fi
  args=("$d/a.png"); shot >/dev/null; sleep 0.7; args=("$d/b.png"); shot >/dev/null
  if [ -s "$d/a.png" ] && [ -s "$d/b.png" ]; then
    python3 -I - "$d/a.png" "$d/b.png" <<'PY' || ok=0
import struct, sys, zlib
def rows(path):  # decode an 8-bit RGB/RGBA PNG (gst pngenc: no interlace) to the first row's bytes and size
    data = open(path, "rb").read()
    pos, idat, w, h, ct = 8, b"", 0, 0, 0
    while pos < len(data):
        n, kind = struct.unpack(">I4s", data[pos:pos + 8]); body = data[pos + 8:pos + 8 + n]; pos += 12 + n
        if kind == b"IHDR": w, h, _, ct = struct.unpack(">IIBB", body[:10])
        elif kind == b"IDAT": idat += body
    bpp = 4 if ct == 6 else 3
    raw = zlib.decompress(idat); stride = w * bpp + 1
    prev = bytearray(w * bpp); out = []
    for y in range(h):
        f, line = raw[y * stride], bytearray(raw[y * stride + 1:(y + 1) * stride])
        for i in range(len(line)):
            a = line[i - bpp] if i >= bpp else 0; b = prev[i]; c = prev[i - bpp] if i >= bpp else 0
            if f == 1: line[i] = (line[i] + a) & 255
            elif f == 2: line[i] = (line[i] + b) & 255
            elif f == 3: line[i] = (line[i] + (a + b) // 2) & 255
            elif f == 4:
                p = a + b - c; pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                line[i] = (line[i] + (a if pa <= pb and pa <= pc else b if pb <= pc else c)) & 255
        out.append(bytes(line)); prev = line
    return out, w, h, bpp
a, w, h, bpp = rows(sys.argv[1]); b, *_ = rows(sys.argv[2])
top_a = a[h // 4]; colours = {top_a[i:i + 3] for i in range(0, len(top_a), bpp * 8)}
print(f"  frame {w}x{h}, {len(colours)} colours across the bars")
ok_bars = len(colours) >= 6
ok_move = a[h // 4] != b[h // 4]
print(("  ok  " if ok_bars else "  FAIL") + " colour bars"); print(("  ok  " if ok_move else "  FAIL") + " frames move")
sys.exit(0 if ok_bars and ok_move else 1)
PY
  else echo "  FAIL no frame from the node"; ok=0; fi
  stop >/dev/null
  if [ -z "$(node_json)" ]; then echo "  ok   stopped, node gone"; else echo "  FAIL node still there"; ok=0; fi
  if [ "$ok" = 1 ]; then echo "SELFTEST PASS (pwcam)"; else echo "SELFTEST FAIL (pwcam)"; exit 1; fi
}

status() {
  local f; for f in "$run"/pwcam-*.pid; do [ -e "$f" ] || continue
    local n=${f##*/pwcam-}; n=${n%.pid}; name=$n
    echo "$n pid $(cat "$f") $(kill -0 "$(cat "$f")" 2>/dev/null && echo running || echo dead) $(node_json)"; done
}

case $cmd in
  start) start;; stop) stop;; shot) shot;; status) status;; selftest) selftest;;
  *) sed -n '4,15p' "$0"; exit 2;;
esac
