# Unsafe code and FFI audit

This audit covers every `unsafe` in OST's Rust code (`src/`, `desktop/src/`, `vfx/src/`) and every C++ function Rust calls or that calls back into Rust (`desktop/src/*.cpp`, `src/calling/native/apm.cpp`). For each site it records why `unsafe` is needed, the invariant that makes the site sound, and the test that exercises it.

The audit was done for TASK-0509 (review Q23) against `main` at `2f4baf1f`. Sanitizer and Miri runs are described in [Sanitizers](#sanitizers).

## Rules the code follows

- **Lints:**
  - Every crate root (`src/lib.rs`, `src/main.rs`, `desktop/src/main.rs`, `vfx/src/lib.rs`) sets `#![deny(unsafe_op_in_unsafe_fn)]` and `#![warn(clippy::undocumented_unsafe_blocks)]`.
  - CI's clippy runs with `-D warnings`, so an unsafe block without a `// SAFETY:` comment fails CI. The same goes for an `unsafe impl` without one, and for an unsafe operation in an `unsafe fn` that isn't inside its own block.
- **Every `unsafe fn` has a `# Safety` section** stating what its caller must uphold. Every call site has a `// SAFETY:` comment saying how it upholds that.
- **Functions C++ calls are `unsafe extern "C" fn`.** They dereference raw pointers that only the caller can vouch for, so declaring them safe would be unsound. Their bodies run inside `ffi::guard` (`desktop/src/ffi.rs`), which catches a panic, logs it, and returns a fallback value. Without the guard, a panic reaching the `extern "C"` boundary would abort the app.
- **Every C++ function Rust calls is `noexcept`.** If a C++ exception (in practice `std::bad_alloc`) unwound into Rust's `extern "C"` frames, that would be undefined behaviour. With `noexcept` it ends in `std::terminate` instead.
- **QObjects are handed to C++ as `void *` through `ffi::item_ptr`.** The C++ side casts that pointer to the object's base class (`QQuickItem *`). Callbacks cast it back to the Rust type, and C++ maps use it as a key.
  - Both casts rely on the base class sitting at the object's own address. cxx-qt generates `class T : public Base, public CxxQtType<..>`, so the base is the primary base, at offset 0 in the Itanium ABI.
  - `item_ptr` asserts this in debug builds (tests and the test harness) on every call, by comparing the pointer against cxx-qt's `static_cast` upcast.
- **GUI-thread affinity:**
  - Qt GUI objects (the clipboard, windows, items) are only touched on the GUI thread. Every Rust caller is a cxx-qt invokable (QML calls it on the object's thread) or a `qt.queue` closure.
  - `native.cpp` also refuses a call from any other thread (`onGuiThread()`), so a future caller on a worker thread does nothing instead of racing the event loop.
  - Calls that only use thread-safe Qt classes (`QImage`, `QImageReader`, `QLocale`) or FFmpeg may run on any thread. These are `vfxpicture.cpp`, `ost_image_rgba`, `ost_language_display`, `clipedit.cpp`, `vfxplayer.cpp` and `ost_camera_feed_save`.
- **No `std::env::set_var` once threads exist.** The process environment is only changed at the start of `main`, before any thread starts. Tests no longer change it, because a test thread calling `set_var` races every other test thread's `getenv`.

## Findings

Real bugs and fixes are listed first, then hardening. Each has a regression test where one can run without a display or devices.

| # | Where | Finding | Fix | Test |
|---|---|---|---|---|
| 1 | `src/calling/device_health.rs` test | `std::env::set_var` and `remove_var` in a test, while other test threads read the environment. This is a data race (UB) in libc's `environ`. | `audio_access_denied` is split into `pipewire_socket(lookup)` and `socket_refused(path)`. The test drives them without touching the process environment. | `a_refused_audio_socket_is_a_permission_problem` |
| 2 | `desktop/src/ka_sandbox.rs` test | The same race: `set_var("OST_TOKEN_CANARY")` in a tokio test. | The canary is dropped. The test asserts that the parent process has variables to leave behind, and that the child has none of them. | `sandbox_inherits_no_secrets_and_only_its_pipes` |
| 3 | `src/calling/camera_controls.rs` `ioctl<T>` | A safe generic function passed any `&mut T` to any V4L2 request, so a wrong pairing would let the kernel write past `T`. | `T: Plain` (an unsafe marker trait for types where every bit pattern is valid). The request's `_IOC_SIZE` must equal `size_of::<T>()`, or the call fails with `InvalidInput` before the ioctl. | `ioctl_structures_match_their_requests` |
| 4 | `desktop/src/clipframes.cpp` and `clip_frames.rs` | A recording's queued callbacks turn the item pointer back into `&mut ClipFrames`. Only QML's `Component.onDestruction: release()` deleted the recording. An item destroyed without it, for example along with its window, would leave the callbacks pointing at freed memory. | `ClipFramesRust` remembers the key it prepared under. Its `Drop`, which runs in the item's C++ destructor, releases the recording, and that takes the queued callbacks with it. | Covered by the Qt item lifecycle. A unit test needs a QQuickItem tree; see the harness note in [Coverage](#coverage). |
| 5 | Every `extern "C"` function in the C++ glue | None were `noexcept`. `std::bad_alloc` from `new`, `QHash` or `std::string` would unwind into Rust: UB. | All are `noexcept`, as are the declarations of the Rust callbacks. | Compile-time. ASan and UBSan run all the glue the tests reach. |
| 6 | `desktop/src/clipedit.cpp` | The encoders are opened for yuv420p at width × height and for planar float audio, but frames from the graph were not checked against that. A mismatched graph would make libx264 or AAC read past the frame's planes. Today's only caller (`video_clips.rs`) always scales and converts. | A frame of any other format, size or channel count fails the render with `Edit: …`. | `clip_edit::tests::an_edit_renders_and_a_broken_one_fails_cleanly` (three mismatched graphs) |
| 7 | `src/calling/native/apm.cpp` | The frame length was implicit (`sample_rate / 100`). | The length crosses the boundary, and apm.cpp refuses any other length with -1. Rust has a compile-time check that `CHUNK == RATE / 100`. | `apm::tests::a_frame_of_another_length_is_refused` |
| 8 | `src/calling/hid_telephony.rs` `get_feature` / `set_feature` | A length of 0 panicked (`buf[0]`). A length past 14 bits overflowed the ioctl number's size field into its direction bits. | Both refuse an empty length or one over `IOC_SIZE_MAX`. `ioc` clamps the size field. | `feature_reports_outside_the_ioctl_size_are_refused` |
| 9 | `desktop/src/camerafeed.cpp` | `width * 4` was computed as `int` (signed overflow is UB above about 536M pixels). | `qsizetype(width) * 4`. | ASan and UBSan run |
| 10 | `native.cpp` (`ost_save_clipboard_picture`, `ost_image_rgba`), `vfxpicture.cpp` | Out-parameters were written without a null check. | Null is refused or skipped. | ASan run |
| 11 | `webengine.cpp` `ost_type_keys` | A raw `QQuickWindow *` was held across synchronous key events. Escape or Return can close and delete the window mid-loop. | `QPointer<QQuickWindow>`, checked before every event. | Harness (`KeyTyper`) |
| 12 | `clipmask.cpp` | Every `attach` added another `destroyed` connection. | One per item. | Harness |
| 13 | `native.cpp` | GUI-object calls had no thread check. | `onGuiThread()` guard. | Harness |
| 14 | `ost_qt_message`, `ost_i18n_lookup` and the clip callbacks | A panic would abort the app. Qt's message handler runs on any thread. | `ffi::guard`. The pointers are null-checked, and `len` is bounded by `isize::MAX`. | `ffi::tests::a_panic_in_a_callback_returns_the_fallback` |
| 15 | `clip_edit.rs` | `CStr::from_ptr` read the C++ error message with no bound. | `CStr::from_bytes_until_nul` reads within the buffer, so no unsafe is needed. | `clip_edit` test |
| 16 | `rich_text.rs` `take` | A safe function took any raw pointer and freed it with `ost_rich_free`. | richtext.cpp's strings come back as `RichOwned`, a private `repr(transparent)` wrapper that only the FFI declarations produce, and `take` consumes it. | `rich_text::tests::exported_code_blocks` |

Accepted as is, with reasons:

- **`i18n.cpp`** compares the scale component's engine by raw pointer. OST has one QML engine for the life of the process, so an address can't be reused.
- **`richtext.cpp` `ost_rich_blocks_to_html`** is a test-only entry point. It makes a `QGuiApplication` on a test thread. Only one test calls it, as `rich_text.rs` notes.
- **The `ka_sandbox` child's `close_range`** closes descriptors without owning them, which is an I/O-safety concern. It runs first thing in the sandbox child, before any Rust value opens a descriptor, so nothing is left owning a closed one.

## Rust sites

"Bridge" below means cxx and cxx-qt's `unsafe extern "C++"` and `unsafe extern "RustQt"` blocks. Their `unsafe` is the bridge macro's syntax: it marks declarations whose C++ signatures cxx checks at build time, and generates no unsafe operation of OST's.

An `unsafe extern "C" { … }` block declares C++ functions. Its signatures must match the C++ definitions named in each doc comment; they are reviewed below with their call sites.

### src/ (the engine)

| File, item | Why unsafe | Invariant | Test |
|---|---|---|---|
| `calling/apm.rs`: `extern` block, `Processor::{new, configure, render, capture, drop}`, `unsafe impl Send` | The WebRTC AudioProcessing C++ module (`apm.cpp`). | `raw` is non-null from `new` and freed once in `Drop`. Frames are exactly `CHUNK = RATE / 100` samples (checked at compile time, and refused otherwise by apm.cpp). `&mut self` serialises calls. Send: plain heap state with no thread ties. | `cancels_a_played_echo`, `a_frame_of_another_length_is_refused` (ASan and UBSan over apm.cpp) |
| `calling/camera_controls.rs`: `Plain` impls, `ioctl` | V4L2 control ioctls. | The kernel copies `_IOC_SIZE(request)` bytes, checked to equal `size_of::<T>()`; `T` accepts any bytes. | `ioctl_structures_match_their_requests` (devices: live) |
| `calling/camera_node.rs`: `query` | `VIDIOC_QUERYCAP`. | `RawCapability` is `struct v4l2_capability` field for field (`repr(C)`, integers and arrays); all zeroes is a valid value. | Live (a V4L2 device) |
| `calling/codec.rs`: `set_bitrate` | openh264's `SetOption`. | The encoder is initialised; `SBitrateInfo` lives across the call. | Live (video calls change the encoder's bitrate) |
| `calling/hid_telephony.rs`: `hiddev_string`, `usbfs_string`, `io::{write, read, set_feature, get_feature}` | hiddev, usbfs and hidraw syscalls. | Each request number names its struct's size. Buffers are live locals of at least that size. Descriptors are owned (`OwnedFd` or `File`). | `feature_reports_outside_the_ioctl_size_are_refused`; headset: live |
| `calling/vaapi.rs`: `Va::load`, the `call!` wrappers on `Device` (every libva call, with typed safe methods: `config`, `create_surface`, `create_context`, `buffer`, `bytes`, `render`, `with_mapped`, `with_mapped_mut`, `read_coded`, …), `join_segments`, `Plain` and its impls (`plain_struct!`), `Device::{open, drop}`, `unsafe impl Send` | libva and libva-drm, loaded at run time with `dlopen` (nothing is linked; a machine without them keeps the CPU paths). | Each symbol is looked up by name and cast to the signature va.h declares for it; the libraries stay loaded for the process. The display is opened on a render node this function owns and terminated once in `Drop`. Parameter structs are `repr(C)` copies of libva 2.x's, checked against `sizeof` in C (libva 2.24.0); the wrappers take ids and slices or references, never raw pointers, and `with_mapped`, `with_mapped_mut` and `read_coded` map, slice and unmap inside the loader (the encoder's surface upload and coded-stream read and the decoders' picture reads go through them; `vaapi_jpeg.rs`, `vaapi_h264.rs` and `vaapi_h264_dec.rs` have no `unsafe`). `Plain` (parameter structs zeroed) is implemented only for integers, arrays and structs `plain_struct!` defines, whose fields are checked to be `Plain` at compile time. The coded segments are walked as `NonNull`, each `size` bytes, to the null `next`, at most `MAX_SEGMENTS` of them and the buffer's size in all (a cycle of empty segments ends), a segment flagged as overflowed or a bad bitstream refused, and copied before the unmap (`vaapi::tests` builds lists, a cycle included, in memory). A display from `vaGetDisplayDRM` is terminated also when `vaInitialize` fails. Send: the display handle has no thread ties, and `&mut self` serialises its use. | `vaapi_jpeg_tests::the_structs_are_libvas_size`; `vaapi_h264_tests::the_structs_are_libvas_size`; GPU: `the_gpu_decodes_as_the_cpu_does`, `the_gpu_encodes_what_openh264_decodes` (skipped without a VA-API device) |
| `calling/webrtc_audio.rs`: `dtls_handshake` | `SSL_ctrl(DTLS_CTRL_HANDLE_TIMEOUT)`, which the openssl crate doesn't wrap. | The SSL is owned by `mid` on this thread. `SslRef` is a zero-sized handle, so no Rust reference covers the memory OpenSSL changes. | Call tests (DTLS handshake) |
| `../examples/camera_bench.rs`: `cpu_time` | `getrusage` (the process's CPU time, for the benchmark). | `rusage` is plain integers and timevals, so all zeroes is valid; the call fills a live local. | Run by hand (`camera_bench --live`) |
| `tls.rs`: `negotiated`, `peer_groups` | `SSL_ctrl(SSL_CTRL_GET_NEGOTIATED_GROUP / SSL_CTRL_GET_GROUPS)`, which the openssl crate doesn't wrap. | Each takes the live SSL behind a borrowed `SslRef`. `SSL_get1_groups` is called first with a null array for the count, then with a `Vec` of exactly that many ints, after the handshake, when the list can't change. Group ids are named in Rust (NIDs and IANA code points), not with `SSL_group_to_name`, which openSUSE's libssl doesn't export. | `tls::tests` (local TLS servers) |
| `private_fs.rs`: `passwd_home`, `exclusive`, `try_exclusive` | `getpwuid_r`, `flock` (`try_exclusive` with `LOCK_NB`). | `pwd` and `buf` are owned and outlive the read of `pw_dir`; `flock` is on a descriptor this function owns. | `private_fs` tests |
| `private_files.rs`: `private_dir`, `users_own_dir` | `geteuid`. | No preconditions; it can't fail. | `private_files` tests, `instance_socket_tests` |

### desktop/src/ (the Qt app)

| File, item | Why unsafe | Invariant | Test |
|---|---|---|---|
| `ffi.rs`: `item_ptr` | The address of a pinned cxx-qt object, and cxx-qt's `upcast_ptr`. | Only the address is taken; nothing moves out of the pin. The base must be at offset 0, which a debug assertion checks. | `ffi::tests`; every desktop test that reaches an item |
| `main.rs`: `ost_qt_message` | Called by `native.cpp`'s Qt message handler with `(data, len)`. | `len` bytes are readable for the call; null is ignored. Thread-safe. Wrapped in `ffi::guard`. | Every run logs through it |
| `main.rs`: `set_var` ×3 (`HOME`, `QML_XHR_ALLOW_FILE_READ`, `QTWEBENGINE_CHROMIUM_FLAGS`) | Edition 2024 marks `set_var` unsafe. | Called at the very start of `main`, before the instance listener, Qt or Tokio start any thread. | `main` (startup) |
| `main.rs`: `ost_webengine_initialize`, `ost_install_qt_message_handler`, `ost_enable_qml_debugging`, `ost_dev_qml_dir`, `ost_add_icon_provider`, `_exit` | Qt setup with no binding in cxx-qt-lib. | Main thread; before the application or engine as each requires. The engine pointer is a live `QQmlApplicationEngine`. `_exit` comes last, with nothing left to drop. | Startup, harness |
| `backend.rs`: clipboard calls (`ost_set_clipboard*`, `ost_save_clipboard_*`), taskbar badge, banner, sharing bar and overlay windows, `ost_quit_application`, `ost_install_translator` | `native.cpp` and `i18n.cpp`. | GUI thread (invokables and `qt.queue` closures, also enforced by `onGuiThread()`). Strings are NUL-terminated and copied during the call; out-ints are live. | Harness |
| `backend.rs`: `install_link_handler` | `QDesktopServices::setUrlHandler` with the Backend. | The Backend's QObject base is at its address. GUI thread. Qt drops the handler with the object, and the Backend lives as long as the app. | Harness (`link_gate`) |
| `backend.rs`: `ost_i18n_lookup` (callback), `language_display`, `graphics_data_uri`, `picture_blur_hash` | Qt translator lookups and QImage / QLocale helpers. | The callback null-checks its pointers and copies at most `cap` bytes; wrapped in `ffi::guard`. The helpers pass sized buffers and clamp the returned length. | `native_helper_tests` (`language_display`, `picture_blur_hash`); harness |
| `camera_feed.rs`: `show_in`, `save_frame` | `camerafeed.cpp`. | `sink` is null or a live QObject (C++ `qobject_cast`s it). `rgba` is `w * h * 4` bytes (`frames::publish` checks) and copied before return. | Harness (camera self-view) |
| `clip_edit.rs`: `render` | FFmpeg through `clipedit.cpp`. | NUL-terminated inputs. `err` is written within its length. Blocks until done and keeps no pointer. | `an_edit_renders_and_a_broken_one_fails_cleanly` |
| `clip_frames.rs`: `prepare`, `start`, `pause`, `resume`, `stop`, `release`, `Drop` | `clipframes.cpp` (QMediaRecorder). | The live item on the GUI thread. The recording is keyed by the item until `release` or `Drop`. Its callbacks are queued, so they never re-enter an item borrowed in Rust. | `taking_audio_without_a_microphone_means_silence`; harness (clip recorder) |
| `clip_frames.rs`: `ost_clip_frames_take_audio`, `_recorded`, `_stopped`, `_failed`, `item`, `text` | Callbacks from C++. | See each function's `# Safety`. The item is alive because the recording is deleted first. `out` holds `max` samples. Strings are NUL-terminated or null. All wrapped in `ffi::guard`. | As above |
| `clip_mask.rs`: `attach`, `paint`, `item`, `ost_clip_mask_wants`, `ost_clip_mask_frame` | `clipmask.cpp`, and Qt's painter. | The connection's context is the item, so callbacks end with it and run on its thread. `side == MASK` is checked before the slice. The painter is live for `paint` while the GUI thread is blocked. | Harness (clip backdrop) |
| `ka_sandbox.rs`: `child_main`, `confine`, the test constructor and probes | Process setup for Copilot's code sandbox: rlimits, `close_range`, `tzset`, `_exit`, raw syscalls for seccomp probes, and `.init_array`. | Integer-only syscalls; live local structs; `_exit` ends the process. `.init_array` holds an `extern "C" fn()`, run once before `main`. | `ka_sandbox` tests (seccomp kills, rlimits, fds, env) |
| `key_typer.rs`, `window_tool.rs`, `rich_text.rs` | `webengine.cpp`, `native.cpp`, `richtext.cpp`. | `item_ptr` of the live item on the GUI thread; nothing kept after the call. richtext's returned strings are `malloc`ed and freed once with `ost_rich_free` (`take`). | `rich_text::tests::exported_code_blocks` (ASan and UBSan over richtext.cpp); harness |
| `web_sso.rs`: `attach`, `ost_websso_hold`, `ost_websso_enable`, `ost_websso_disable` (TASK-0773) | `webengine.cpp`, which `dlopen`s the identity broker's plugin (`websso_plugin.cpp`, libost-websso.so in the package's lib/ost-desktop). | GUI thread (QML's call, or a `qt_thread().queue` closure). `profile` is null or a live QObject; the C++ side keeps only a `QPointer`. The plugin's path is found beside ost-desktop's own (`plugin_beside`), and the strings are NUL-terminated and copied before the call returns. Nothing is loaded or called without the broker on the session bus. | `web_sso::tests` (the broker's D-Bus side); checked live on an Intune-enrolled device |
| `video_effects.rs`: `add_upload`, `Player`, `unsafe impl Send for Player` | `vfxpicture.cpp`, `vfxplayer.cpp` (FFmpeg). | The handle is non-null from `open` and closed once. Frames are `SEND_W * SEND_H * 3 / 2` bytes. Send: FFmpeg state only, and `Player` is not Sync. | `background_player_refuses_one_bit_pictures`, `background_player_refuses_formats_it_cant_crop`, `background_player_crops_on_whole_chroma_samples` and the player tests |
| `video_item.rs`: `update_paint_node`, `initialize`, `ost_video_frame_release` | Qt's scene graph through `videonode.cpp` (GPU textures, TASK-0506). | `item_ptr` of the live item. `update_paint_node` runs on the render thread while the GUI thread waits. The frame's pixels (RGBA, or its packed YUV planes, TASK-0512) go to C++ as one `Arc` reference (`Arc::into_raw`), and `videonode.cpp` hands that back exactly once to `ost_video_frame_release`. | Harness (`video_item_test`, which checks the drawn frames) |

`vfx/src/` has no unsafe code.

## C++ entry points

| Entry point | The Rust caller upholds |
|---|---|
| `ost_apm_new`, `_set`, `_render`, `_capture`, `_free` | A handle from `new`, not yet freed. Frames of exactly `num_frames()` samples (refused otherwise). Calls serialised. Freed once. |
| `ost_camera_feed_show` | GUI thread. `sink` is null or a live QObject. `rgba` is null or `w * h * 4` bytes. |
| `ost_camera_feed_show_yuv` | GUI thread. `sink` is a live QObject. `data` is a `w` x `h` `frames::Yuv` buffer with rows `stride` bytes long (checked with `Yuv::planes`). |
| `ost_camera_feed_save` | `rgba` is `w * h * 4` bytes. `path` is NUL-terminated. Any thread. |
| `ost_clip_render` | NUL-terminated strings. `error` has `error_len` bytes. Any thread. Frames that don't fit the encoders are refused. |
| `ost_clip_frames_prepare`, `_start`, `_pause`, `_resume`, `_stop`, `_release` | GUI thread. `helper` is the live ClipFrames. Released before the item goes (`Drop`). |
| `ost_clip_mask_attach` | GUI thread. The live ClipMask. `sink` is null or a live QObject. |
| `ost_set_clipboard`, `_image`, `ost_save_clipboard_image`, `_picture`, `ost_set_taskbar_badge`, `ost_banner_*`, `ost_toolbar_*`, `ost_overlay_prepare`, `ost_window_input_region`, `ost_item_*`, `ost_quit_application`, `ost_install_link_handler` | GUI thread (refused otherwise). Strings are NUL-terminated or null. Out-ints are live or null. |
| `ost_image_rgba`, `ost_language_display`, `ost_vfx_import_picture`, `ost_picture_to_jpeg` | Sized buffers, NUL-terminated paths. Any thread. |
| `ost_vfx_player_open`, `_fps`, `_next`, `_close`, `_plays_format` | A handle from `open`, used by one thread at a time, closed once. `out` is one I420 frame of the open size. `_next` crops on whole chroma samples and refuses formats it can't crop byte-exactly (bitstream, hardware, packed with chroma wider than two pixels such as UYYVYY411); every return releases the frame. `_plays_format` takes a NUL-terminated name or null (tests). |
| `ost_websso_hold`, `ost_websso_enable`, `ost_websso_disable` | GUI thread. `profile` is null or a live QObject (kept as a `QPointer`, attached only if it is a `QQuickWebEngineProfile`). `path` is the plugin's, NUL-terminated. `name` and `value` are NUL-terminated; the plugin copies them and refuses any byte outside visible ASCII. |
| `ost_type_keys`, `ost_mouse_drag`, `ost_mouse_move` | GUI thread. The live KeyTyper. `utf8` is NUL-terminated. |
| `ost_rich_*` | GUI thread. The live RichText. Every returned `char *` is freed once with `ost_rich_free`. |
| `ost_video_update_node`, `ost_video_item_init`, `ost_video_item_rhi` | The live VideoFrame. `update_node` is called on the render thread while the GUI thread waits, with Qt's old node and one frame reference, which it releases once (also when the image or texture can't be made: it then deletes the old node and draws nothing). The pixels are `fw * fh * 4` RGBA bytes (mode 0), or a packed YUV buffer of `rows` rows of `stride` bytes (modes 1 and 2, checked with `Yuv::planes`; C++ checks, in 64-bit arithmetic, that the rows cover the planes). |
| `ost_install_translator`, `ost_webengine_initialize`, `ost_enable_qml_debugging`, `ost_dev_qml_dir`, `ost_add_icon_provider`, `ost_install_qt_message_handler`, `ost_quit_web_begin`, `ost_quit_web_finish` | Main or GUI thread, at the point in start-up or shutdown each needs (see `main.rs`). The quit steps run after the event loop ends: `begin` while the engine is alive, `finish` once it is gone and the application is still alive. |

## Sanitizers

`contrib/sanitizers.sh` runs both checks; `.github/workflows/sanitizers.yml` runs it weekly (Sunday 04:41 UTC) and on demand, in CI's Ubuntu 26.04 container with a dated nightly.

- **`asan`:**
  - The engine's library tests (`--features audio,video --lib`), the video effects' tests (`ost-vfx`) and the desktop's tests are built with `-Zsanitizer=address` and a matching std (`-Zbuild-std`).
  - A test-harness `ost-desktop` built the same way runs the offscreen checks of the C++ glue: `--video-item-test` left to right and right to left (`videonode.cpp`, Qt Quick's software renderer) and `--glue-test` (`richtext.cpp`'s RichText, `webengine.cpp`'s KeyTyper).
  - clang compiles every C and C++ file the build compiles with `-fsanitize=address,undefined`. That includes the desktop's glue, cxx and cxx-qt's bridges, and `apm.cpp`.
  - `vptr` is left out because its runtime is not in rustc's ASan runtime.
  - Leak detection is off: Qt and the system libraries keep one-time allocations, and Miri covers the Rust side's leaks. Qt itself is not instrumented.
  - Three kinds of test are skipped under ASan:
    - **`ka_sandbox`:** the sandbox child caps its data size and forbids most system calls, so ASan's shadow memory and runtime can't start inside it, and it aborts.
    - **SVG time bound:** the renderer's 2-second limit doesn't hold at ASan's speed.
    - **Heap counter (`mem_trim`):** it reads glibc's malloc statistics (`mallinfo2`), which read zero under ASan's allocator.

    Plain CI still runs all three.
- **`miri`:**
  - The engine's pure-Rust protocol and text modules: `calling::srtp`, `sdp_compress`, `twcc`, `rtp`, `rtcp`, `datapacket`, and `text`.
    `calling::srtp`'s AES-GCM tests are left out (`cfg_attr(miri, ignore)`): AEAD_AES_256_GCM is OpenSSL's, foreign code Miri can't run.
  - The desktop's `link_gate`.
  - Run with `-Zmiri-strict-provenance`.
  - `ost-vfx` is left out: its tests run ONNX inference (tract), which takes hours under Miri, and it has no unsafe code of its own.

Results of the runs for TASK-0509 on linuxlt are in the task's notes.

## Coverage

Where each extern "C" function of the desktop's main glue files runs in CI (TASK-0591):

| File | Functions | Test |
| --- | --- | --- |
| `richtext.cpp` | `ost_rich_test_apply`, `ost_rich_blocks_to_html`, `ost_rich_free` | `rich_text::tests` (unit tests) |
| `richtext.cpp` | `ost_rich_apply`, `_state`, `_export`, `_import`, `_regions`, `_dpr`, `_code_runs`, `_line_ascents`, `_chips_load`, `_chip_insert`, `_chips_raw`, `_chip_boxes` | `--glue-test` (they need a live TextEdit in a window) |
| `webengine.cpp` | `ost_type_keys`, `ost_mouse_drag`, `ost_mouse_move` | `--glue-test` |
| `webengine.cpp` | `ost_webengine_initialize`, `ost_quit_web_begin`, `ost_quit_web_finish` | the startup guard (`tools/perf/ci_guard.sh`): every run starts the whole app and must quit cleanly, with the quit's "web views and profiles closed" line in its log |
| `videonode.cpp` | `ost_video_item_init`, `ost_video_item_rhi`, `ost_video_update_node` (and Rust's `ost_video_frame_release`) | `--video-item-test`, left to right and right to left, on Qt Quick's software renderer. The GPU (RHI) half of `ost_video_update_node` (YUV planes uploaded as textures, converted by the shaders) needs a GPU, which CI's hosted runners don't have; it is checked by hand with `QT_QUICK_BACKEND=rhi` (docs/desktop.md). |
| `clipedit.cpp` | `ost_clip_render` | `clip_edit::tests` (unit test: an edit renders, a broken one fails cleanly) |

All of these but the two quit steps also run under ASan and UBSan in the weekly sanitizer job (`contrib/sanitizers.sh asan`).

What the unit tests can't reach is covered by the test harness and live checks:

- the Qt item lifecycles (clip recorder, clip backdrop, camera feed, KeyTyper, layer-shell windows);
- the clipboard;
- devices (V4L2, hidraw).

The ASan and UBSan job instruments the glue those paths share with the tested ones.
