# Fuzzing

OST reads a lot of input it doesn't control: packets from the other side
of a call, frames from Trouter, JSON from Microsoft's services, message
HTML, cards and links other people send. `fuzz/` holds
[cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz) (libFuzzer) targets
for each parser of such input. A panic, a hang or unbounded memory use on
any input is a bug; some targets also check properties (an SRTP packet
round-trips, a changed one fails authentication, our compressed SDP
decompresses to what went in).

`fuzz/` is a Cargo workspace of its own: normal builds, CI's clippy and
`cargo deny` don't see it, and it is the only place that needs nightly
Rust. The engine's private parsers are reached through `fuzzing` modules
that exist only with teams-cli's `fuzzing` feature, which only the fuzz
crate turns on.

## The targets

| Target | What it feeds | Where |
|---|---|---|
| `sdp_compress` | SDP blobs: plain, base64 of raw DEFLATE with and without Teams' dictionary; our compressed SDP round-trips | `calling/sdp_compress.rs` |
| `sdp_parse` | SDP offers and answers, candidate, crypto and simulcast lines | `calling/sdp.rs`, `ice.rs`, `webrtc_audio.rs`, `twcc.rs`, `much.rs`, `srtp.rs`, `webrtc_video.rs` |
| `srtp` | SRTP and SRTCP from the peer; protect/unprotect round trips; a changed byte must fail authentication | `calling/srtp.rs` |
| `stun` | STUN and TURN messages on the media socket | `calling/ice.rs`, `turn.rs` |
| `rtp` | RTP headers and extensions, Teams' H.264 metadata, TWCC sequence numbers, x-much2 audio | `calling/rtp.rs`, `twcc.rs`, `much.rs` |
| `rtcp` | RTCP compound packets and TWCC feedback, read by the send-side estimator | `calling/rtcp.rs`, `send_bwe.rs` |
| `twcc_recorder` | Transport-wide sequence numbers recorded and reported | `calling/twcc.rs` |
| `data_packets` | A meeting's data channel packets put back together into messages; what waits stays within its limits | `calling/datapacket.rs` |
| `h264_fua` | H.264 RTP payloads (single NAL, FU-A) reassembled | `calling/video.rs` |
| `h264_depacketizer` | H.264 RTP payloads (single NAL, STAP-A, FU-A) put back in order, then into access units (needs `--features video`) | `calling/webrtc_video.rs` |
| `h264_headers` | A received H.264 stream through the GPU decoder's parsers (SPS, PPS and slice headers) and its picture buffer, checking that no surface is lost or used twice (needs `--features video`, Linux) | `calling/vaapi_h264_dec.rs` |
| `mjpeg_headers` | A camera's MJPEG frames through the GPU decoder's JPEG header parser (needs `--features video`, Linux) | `calling/vaapi_jpeg.rs` |
| `call_signaling` | Call invitations and callbacks (re-offers, transfers, parks) | `calling/incoming.rs`, `calling/mod.rs` |
| `trouter_frame` | Trouter socket frames: the data frame decoded once (`DataFrame::parse`), the gzip and base64 layers, `chat_event_json`, call payloads and sync replies | `trouter/mod.rs`, `trouter/websocket.rs` |
| `html_sanitizer` | Message HTML: `sanitize_core` through every entry point, `strip_html`, `body_for_display`, link previews, reader text | `api/messages.rs`, `api/chat.rs`, `calling/meeting_info.rs`, `api/url_preview.rs`, `api/reader_text.rs` |
| `chat_message` | A chat service message as JSON, as the chat shows it | `api/messages.rs` |
| `adaptive_card` | Adaptive and other cards, their reader text, bot invoke replies and action values | `api/messages.rs`, `api/reader_text.rs`, `api/bot_invoke.rs` |
| `percent_decode` | The percent-decoding helpers (strict and lenient) and the code that reads network addresses with them | `text.rs`, `api/*`, `calling/outgoing.rs`, `desktop/src/teams_link.rs`, `desktop/src/link_gate.rs` |
| `teams_link` | Teams deep links and the link gate (what OST opens, `href` escaping) | `desktop/src/teams_link.rs`, `desktop/src/link_gate.rs` |
| `calendar` | Calendar replies: the middle tier, Outlook's OWS/EWS JSON, Graph, meeting links, ids | `api/calendar.rs` |
| `redact` | Log redaction at both levels | `redact.rs` |

OST has no iCalendar (ICS) parser: calendar data arrives as JSON, which
`calendar` covers.

The target bodies are in `fuzz/src/lib.rs`; `fuzz/fuzz_targets/` only
hands libFuzzer's input to them. The desktop's link modules have no Qt in
them, so the fuzz crate compiles them in from `desktop/src`.

## Running locally

You need nightly Rust and cargo-fuzz, once:

```sh
rustup toolchain install nightly --profile minimal
cargo install cargo-fuzz --locked
```

and the build dependencies of the engine (the desktop's `build-deb.sh
--deps-only` installs them; `h264_depacketizer`, `h264_headers` and `mjpeg_headers` need
the camera and codec ones, the `video` feature). Then, from the repository root:

```sh
# one target until you stop it (Ctrl-C), with its seeds
cargo +nightly fuzz run --features video srtp fuzz/corpus/srtp fuzz/seeds/srtp

# every target for 5 minutes, side by side; findings in fuzz/artifacts/
fuzz/run.sh 300

# some of them, for 30 minutes each
fuzz/run.sh 1800 trouter_frame html_sanitizer

# without the video build dependencies
FUZZ_FEATURES= fuzz/run.sh 300
```

With the `video` feature, openh264 links some C++ tables twice, and
AddressSanitizer stops every target at start-up over that unless
`ASAN_OPTIONS=detect_odr_violation=0` is set (`fuzz/run.sh` sets it).

`fuzz/run.sh` keeps going after a finding (libFuzzer's fork mode), so one
run can find several; each one is saved as
`fuzz/artifacts/<target>/crash-…` (or `oom-…`, `timeout-…`). What a run
learns is kept in `fuzz/corpus/<target>` for the next one (not committed).

To look at a finding:

```sh
cargo +nightly fuzz run --features video <target> fuzz/artifacts/<target>/crash-…   # reproduce, with the stack
cargo +nightly fuzz tmin --features video <target> fuzz/artifacts/<target>/crash-…  # minimize it
cargo +nightly fuzz fmt --features video <target> fuzz/artifacts/<target>/crash-…   # print it
```

## Seeds and regressions

- `fuzz/seeds/<target>/test-*` are the unit tests' own fixtures (SDP,
  JSON, HTML, links, log lines), read from the `#[cfg(test)]` modules by
  `python3 fuzz/seeds_from_tests.py`. Run it again when tests gain
  fixtures.
- `fuzz/seeds/<target>/builder-*` are packets from the builders the unit
  tests use (STUN, RTP, RTCP, TWCC feedback, H.264, SRTP packets as sent,
  generated SDP), written by
  `cargo test --manifest-path fuzz/Cargo.toml --features video --test write_seeds -- --ignored`.
- `fuzz/seeds/h264_headers/testdata-*` are the first 4 KB (the parameter
  sets and first slices) of the GPU decoder's test streams in
  `src/calling/testdata/`.
- `fuzz/regressions/<target>/` holds the minimized input of every fixed
  finding. Every run starts from them, and
  `cargo test --manifest-path fuzz/Cargo.toml --features video --test replay`
  runs them and the seeds on stable Rust. The Fuzz corpus workflow
  (`.github/workflows/fuzz-replay.yml`) runs it on every pull request that
  changes a file the fuzz targets can reach (and on `main` after one
  merges). `tools/ci/fuzz_replay_paths.py` works that list out from the
  code, following each module's `use` paths from `fuzz/src/lib.rs` and the
  targets; the workflow fails when a file they reach isn't listed, and
  `python3 tools/ci/fuzz_replay_paths.py --write` brings the list up to
  date (a new target's parser included).
- `fuzz/regressions/open/<target>/` holds findings whose fix hasn't landed
  yet; move an input up a level with its fix. A fix also gets a unit test
  in the module it fixes, so normal CI keeps it fixed.

Multi-packet targets (`srtp`, `rtcp`, `h264_*`) read their input as
packets, each after a big-endian 16-bit length; the first byte picks a mode
where the target says so (`fuzz/src/lib.rs`).

## In CI

`.github/workflows/fuzz.yml` runs every target for 5 minutes each Sunday,
spread over four runners, in the CI container with a dated nightly. Its
findings are uploaded as the run's artifacts (`fuzz-findings-shard-N`,
with each target's log), and the run fails when there are any. Start it
by hand (Actions, Fuzz, Run workflow) for a longer run: `seconds` is how
long each target runs.

**Before every release.** The release workflow calls the same workflow on
the tagged commit (every target for 2 minutes, without the build cache),
and its `release` job needs it: a crash, hang or out-of-memory stops the
release before anything is attached or published. So every release has
had a fuzzing run with new inputs on exactly its code. From the release the
findings aren't uploaded as artifacts (the release job publishes the run's
artifacts); a failing target's inputs are printed in the job log as base64
instead.
