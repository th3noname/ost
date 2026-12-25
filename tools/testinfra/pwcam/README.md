# pwcam: a PipeWire virtual camera

There's no `/dev/video` in WSL (its kernel has no v4l2loopback), but OST takes PipeWire cameras.
pwcam publishes a `Video/Source` node with `media.role=Camera`, playing a GStreamer test pattern:
SMPTE bars scrolling, or `ball`, `snow`, `black`, or `file:` an image or video. OST lists it, and
`OST_CAMERA_DEVICE=pipewire:<name>` opens it.

```
pwcam.sh start [--name ost-testcam] [--pattern smpte|ball|snow|black|file:PATH] [--size 1280x720] [--fps 30]
pwcam.sh shot [--name N] frame.png      pwcam.sh status      pwcam.sh stop [--name N]
pwcam.sh selftest
```

Needs PipeWire, gstreamer1.0-pipewire and gstreamer1.0-tools.

`pwcam.sh selftest` checks the node's class and role, finds 8 colour bars in a captured frame,
confirms frames are moving, and confirms the node is gone after stop. It passed in a test PC's WSL.
With pwcam running, `ost-desktop --face-camera-test` opened the camera and ran
(`FACECAM running: true` on `pipewire:ost-testcam`).

## Rate

With nobody reading, `pipewiresink mode=provide` blocks the pipeline. A live test source used to
catch up at the first reader by sending every frame it had missed (3 s idle: about 100 stale frames
in the reader's first half second; 20 s idle: 599), then ran at the set rate: a stall, then a
burst. pwcam now puts a 3-buffer leaky queue before the sink, so the source never blocks.

Measured in a test PC's WSL (GStreamer 1.28, PipeWire 1.6), counting frames per half second at a
fresh source's first and second reader:

| Pattern, size | Rate | Per half second | In 6 s |
|---|---|---|---|
| smpte 640x480, 1280x720, 1920x1080 | 30 | 15 from the first | 179 to 180 |
| smpte 640x480, 1280x720 | 15 | 7 to 8 | 90 |
| smpte 640x480 after 20 s idle | 30 | 15 from the first | 180 |
| `file:` a PNG | 30 | 15 | 180 |

A video file is not live: it still holds until its first reader and then sends the frames it owes
(2 s after start, about 95 in the first second, then 30 a second), so start the reader first. Not
measured: other rates, formats other than YUY2, and OST itself as the reader.

`selftest` reads the node after 2 s idle and fails if the first second has more than 1.5 times the
rate, or 3 s have fewer than 2 times it. The old pipeline fails it (95 in the first second).
