# Third-party notices: OST desktop

OST desktop (ost-desktop) is open source under the MIT License (see
LICENSE). OST grew out of Mark Ruvald Pedersen's eisbaw/ost
(https://github.com/eisbaw/ost). It is built with the software below,
each under its own licence.

OST is an independent project, not affiliated with, endorsed by or
supported by Microsoft. Microsoft, Microsoft Teams, Microsoft 365,
OneDrive, Outlook, Loop and Copilot are trademarks of the Microsoft group
of companies.

Written by desktop/third_party_notices.py (`just notices`) from
Cargo.lock and the files it names; don't edit it by hand.

## Qt and the other libraries OST runs on

OST desktop is a Qt 6 application (Qt Quick, Qt Quick Controls, Qt
Multimedia, Qt WebEngine, Qt WebChannel, Qt PDF, Qt SVG, Qt Wayland and
their modules), by The Qt Company Ltd. and other contributors, used
under the GNU Lesser General Public License version 3 (LGPL-3.0; some
Qt modules are under LGPL-3.0 or GPL-2.0/GPL-3.0, and Qt WebEngine
includes Chromium, whose components carry their own licences). The
LGPL-3.0 is a set of additional permissions on the GNU General Public
License version 3; both texts are at the end of this file. OST links
Qt dynamically, as shared libraries (libQt6*.so.6), never statically,
so you can use OST with a Qt you build or modify yourself. OST's
binary also contains code from Qt's header files (inline functions and
templates, through cxx-qt), which the LGPL-3.0 (section 3) allows with
this notice. Qt's source: https://code.qt.io/ and
https://download.qt.io/official_releases/qt/. Qt WebEngine's
third-party components and their licences:
https://doc.qt.io/qt-6/qtwebengine-licensing.html.

The other libraries OST links at run time are likewise shared
libraries: FFmpeg (libavcodec, libavformat, libavutil, libavfilter,
libswscale; LGPL-2.1-or-later, or GPL-2.0-or-later where a
distribution builds it with GPL parts), webrtc-audio-processing
(BSD-3-Clause), LayerShellQt (LGPL-3.0-or-later, loaded as a Qt
plugin), OpenSSL (Apache-2.0), PipeWire (MIT), ALSA (LGPL-2.1-or-later)
and the C and C++ runtimes, each with its own licence. libopus and
OpenH264 are compiled in from their sources (opusic-sys, openh264-sys2;
their licences are with the crates below).

The FFmpeg the AppImage, the release tarball and AUR `ost-bin` bundle
is built with x264, a GPL part, and OpenSSL (desktop/packaging/build-ffmpeg.sh),
so it and those libraries are under the GNU GPL version 3 or later;
distributions build theirs with GPL parts too (version 2 or later, or 3
or later). OST's own code stays
under the MIT License, which the GPL allows it to be combined with; the GPL's terms
(its texts are in usr/share/common-licenses) apply to that combination
as distributed, and OST's complete source is at
https://github.com/RandyNorthrup/ost.

Where they come from depends on the package:

- **.deb, .rpm and the AUR `ost` package:** the distribution's own Qt and
  libraries, installed as separate packages with their licences
  (/usr/share/doc/<package>/copyright or /usr/share/licenses/<package>).
  OST bundles none of them.
- **AppImage, release tarball and the AUR `ost-bin` package:** these
  bundle Qt (with Qt WebEngine), LayerShellQt, webrtc-audio-processing
  and the libraries those need, unmodified, as Ubuntu 26.04 builds
  them, and FFmpeg built from its upstream release with only what OST
  uses (usr/share/doc/ffmpeg: its licence, BUILD-INFO with its
  configure line, and SOURCES; its release tarball and build script are
  in the source archive below). The AppImage and the tarball also carry
  Ubuntu 26.04's OpenSSL 3 (libssl3t64, Apache-2.0; usr/lib/openssl3),
  which AppRun uses only on a system without OpenSSL 3 of its own;
  everywhere else, and always with ost-bin, OpenSSL is the system's.
  Inside the AppImage (or /usr/lib/ost for
  ost-bin), usr/share/doc/ost/BUNDLED-LIBRARIES.md lists every bundled
  library with its Ubuntu package, version and source package,
  usr/share/doc/<package>/copyright has each package's copyright and
  licence terms, and usr/share/common-licenses has the licence texts
  those files refer to. The complete corresponding source of every
  bundled library, its Ubuntu source package at the version
  BUNDLED-LIBRARIES.md lists (the .dsc, the original tarballs and
  Debian's changes), is attached to the same GitHub release as the
  AppImage and the tarball: ost-<version>-bundled-libraries-source.tar
  on https://github.com/RandyNorthrup/ost/releases/tag/v<version> (over
  2 GB, in pieces, .tar.part00, .tar.part01, ..., to join with cat; its
  SHA-256 is in that release's SHA256SUMS). ost-bin installs the same
  release's tarball.
  To use OST with another build of a bundled library, extract the
  AppImage (`./OST-<version>-x86_64.AppImage --appimage-extract`),
  replace the library in squashfs-root/usr/lib (for example
  libQt6Core.so.6) with your own build of the same major version, and
  run squashfs-root/AppRun (or repack it with appimagetool). With
  ost-bin, replace the file in /usr/lib/ost/lib.
- **Flatpak:** Qt comes from the KDE runtime (org.kde.Platform 6.11),
  which Flathub distributes separately; the bundle includes Qt
  WebEngine from Qt's io.qt.qtwebengine.BaseApp 6.11 (source:
  https://github.com/flathub/io.qt.qtwebengine.BaseApp and Qt's
  source above) and LayerShellQt 6.8.3, built from
  https://download.kde.org/stable/plasma/6.8.3/layer-shell-qt-6.8.3.tar.xz.
  To use another build, rebuild the Flatpak from
  desktop/packaging/flatpak/io.github.RandyNorthrup.ost.yml with it, or
  run OST with your libraries first on the library path
  (`flatpak run --filesystem=<dir> --env=LD_LIBRARY_PATH=<dir>
  io.github.RandyNorthrup.ost`).

OST also builds Cisco's OpenH264 from source (openh264-sys2, BSD-2-Clause,
below) for H.264 video. Cisco's patent licence covers only the binaries
Cisco distributes, not this build.

## Rust crates

Every crate compiled into ost-desktop:

| Crate | Version | Licence | Source |
|---|---|---|---|
| adler2 | 2.0.1 | 0BSD OR MIT OR Apache-2.0 | https://github.com/oyvindln/adler2 |
| aes | 0.9.4 | MIT OR Apache-2.0 | https://github.com/RustCrypto/block-ciphers |
| aho-corasick | 1.1.5 | Unlicense OR MIT | https://github.com/BurntSushi/aho-corasick |
| allocator-api2 | 0.2.21 | MIT OR Apache-2.0 | https://github.com/zakarumych/allocator-api2 |
| alsa | 0.11.0 | Apache-2.0 OR MIT | https://github.com/diwic/alsa-rs |
| alsa-sys | 0.4.0 | MIT | https://github.com/diwic/alsa-sys |
| anstream | 1.0.0 | MIT OR Apache-2.0 | https://github.com/rust-cli/anstyle.git |
| anstyle | 1.0.14 | MIT OR Apache-2.0 | https://github.com/rust-cli/anstyle.git |
| anstyle-parse | 1.0.0 | MIT OR Apache-2.0 | https://github.com/rust-cli/anstyle.git |
| anstyle-query | 1.1.5 | MIT OR Apache-2.0 | https://github.com/rust-cli/anstyle.git |
| anyhow | 1.0.105 | MIT OR Apache-2.0 | https://github.com/dtolnay/anyhow |
| anymap3 | 1.1.0 | BlueOak-1.0.0 OR MIT OR Apache-2.0 | https://github.com/reivilibre/anymap3 |
| arc-swap | 1.9.4 | MIT OR Apache-2.0 | https://github.com/vorner/arc-swap |
| ashpd | 0.14.3 | MIT | https://github.com/bilelmoussaoui/ashpd |
| async-executor | 1.14.1 | Apache-2.0 OR MIT | https://github.com/smol-rs/async-executor |
| async-io | 2.6.0 | Apache-2.0 OR MIT | https://github.com/smol-rs/async-io |
| async-lock | 3.5.0 | Apache-2.0 OR MIT | https://github.com/smol-rs/async-lock |
| async-task | 4.7.1 | Apache-2.0 OR MIT | https://github.com/smol-rs/async-task |
| async-trait | 0.1.92 | MIT OR Apache-2.0 | https://github.com/dtolnay/async-trait |
| atomic-waker | 1.1.2 | Apache-2.0 OR MIT | https://github.com/smol-rs/atomic-waker |
| base64 | 0.23.1 | MIT OR Apache-2.0 | https://github.com/marshallpierce/rust-base64 |
| bit-set | 0.11.1 | Apache-2.0 OR MIT | https://github.com/contain-rs/bit-vec |
| bit-vec | 0.10.2 | Apache-2.0 OR MIT | https://github.com/contain-rs/bit-vec |
| bitflags | 1.3.2 | MIT OR Apache-2.0 | https://github.com/bitflags/bitflags |
| bitflags | 2.13.2 | MIT OR Apache-2.0 | https://github.com/bitflags/bitflags |
| block-buffer | 0.12.1 | MIT OR Apache-2.0 | https://github.com/RustCrypto/utils |
| block-padding | 0.4.2 | MIT OR Apache-2.0 | https://github.com/RustCrypto/utils |
| bytemuck | 1.25.2 | Zlib OR Apache-2.0 OR MIT | https://github.com/Lokathor/bytemuck |
| byteorder | 1.5.0 | Unlicense OR MIT | https://github.com/BurntSushi/byteorder |
| bytes | 1.12.2 | MIT | https://github.com/tokio-rs/bytes |
| castaway | 0.2.4 | MIT | https://github.com/sagebind/castaway |
| cbc | 0.2.1 | MIT OR Apache-2.0 | https://github.com/RustCrypto/block-modes |
| cfg-if | 1.0.5 | MIT OR Apache-2.0 | https://github.com/rust-lang/cfg-if |
| chacha20 | 0.10.2 | MIT OR Apache-2.0 | https://github.com/RustCrypto/stream-ciphers |
| cipher | 0.5.2 | MIT OR Apache-2.0 | https://github.com/RustCrypto/traits |
| clang-format | 0.3.0 | MIT OR Apache-2.0 | https://github.com/KDAB/clang-format-rs/ |
| clap | 4.6.10 | MIT OR Apache-2.0 | https://github.com/clap-rs/clap |
| clap_builder | 4.6.10 | MIT OR Apache-2.0 | https://github.com/clap-rs/clap |
| clap_derive | 4.6.9 | MIT OR Apache-2.0 | https://github.com/clap-rs/clap |
| clap_lex | 1.1.1 | MIT OR Apache-2.0 | https://github.com/clap-rs/clap |
| cmov | 0.5.4 | Apache-2.0 OR MIT | https://github.com/RustCrypto/utils |
| codespan-reporting | 0.13.1 | Apache-2.0 | https://github.com/brendanzab/codespan |
| colorchoice | 1.0.5 | MIT OR Apache-2.0 | https://github.com/rust-cli/anstyle.git |
| compact_str | 0.9.1 | MIT | https://github.com/ParkMyCar/compact_str |
| concurrent-queue | 2.5.0 | Apache-2.0 OR MIT | https://github.com/smol-rs/concurrent-queue |
| const-oid | 0.10.2 | Apache-2.0 OR MIT | https://github.com/RustCrypto/formats |
| convert_case | 0.10.0 | MIT | https://github.com/rutrum/convert-case |
| convert_case | 0.6.0 | MIT | https://github.com/rutrum/convert-case |
| cookie-factory | 0.3.3 | MIT | https://github.com/rust-bakery/cookie-factory |
| core_detect | 1.0.0 | MIT OR Apache-2.0 | https://github.com/thomcc/core_detect |
| cpal | 0.18.2 | Apache-2.0 | https://github.com/RustAudio/cpal |
| cpubits | 0.1.1 | MIT OR Apache-2.0 | https://github.com/RustCrypto/utils |
| cpufeatures | 0.3.1 | MIT OR Apache-2.0 | https://github.com/RustCrypto/utils |
| crc | 3.4.0 | MIT OR Apache-2.0 | https://github.com/mrhooray/crc-rs.git |
| crc-catalog | 2.5.0 | MIT OR Apache-2.0 | https://github.com/akhilles/crc-catalog.git |
| crc32fast | 1.5.4 | MIT OR Apache-2.0 | https://github.com/srijs/rust-crc32fast |
| critical-section | 1.2.0 | MIT OR Apache-2.0 | https://github.com/rust-embedded/critical-section |
| crossbeam-deque | 0.8.8 | MIT OR Apache-2.0 | https://github.com/crossbeam-rs/crossbeam |
| crossbeam-epoch | 0.9.21 | MIT OR Apache-2.0 | https://github.com/crossbeam-rs/crossbeam |
| crossbeam-queue | 0.3.14 | MIT OR Apache-2.0 | https://github.com/crossbeam-rs/crossbeam |
| crossbeam-utils | 0.8.23 | MIT OR Apache-2.0 | https://github.com/crossbeam-rs/crossbeam |
| crossterm | 0.29.0 | MIT | https://github.com/crossterm-rs/crossterm |
| crypto-common | 0.2.2 | MIT OR Apache-2.0 | https://github.com/RustCrypto/traits |
| ctr | 0.10.1 | MIT OR Apache-2.0 | https://github.com/RustCrypto/block-modes |
| ctutils | 0.4.8 | Apache-2.0 OR MIT | https://github.com/RustCrypto/utils |
| cxx | 1.0.206 | MIT OR Apache-2.0 | https://github.com/dtolnay/cxx |
| cxx-gen | 0.7.206 | MIT OR Apache-2.0 | https://github.com/dtolnay/cxx |
| cxx-qt | 0.10.0 | MIT OR Apache-2.0 | https://github.com/KDAB/cxx-qt/ |
| cxx-qt-gen | 0.10.0 | MIT OR Apache-2.0 | https://github.com/KDAB/cxx-qt/ |
| cxx-qt-lib | 0.10.0 | MIT OR Apache-2.0 | https://github.com/KDAB/cxx-qt/ |
| cxx-qt-macro | 0.10.0 | MIT OR Apache-2.0 | https://github.com/KDAB/cxx-qt/ |
| cxxbridge-macro | 1.0.206 | MIT OR Apache-2.0 | https://github.com/dtolnay/cxx |
| darling | 0.24.1 | MIT | https://github.com/TedDriggs/darling |
| darling_core | 0.24.1 | MIT | https://github.com/TedDriggs/darling |
| darling_macro | 0.24.1 | MIT | https://github.com/TedDriggs/darling |
| dasp_sample | 0.11.0 | MIT OR Apache-2.0 | https://github.com/rustaudio/sample.git |
| data-encoding | 2.11.1 | MIT | https://github.com/ia0/data-encoding |
| deranged | 0.5.9 | MIT OR Apache-2.0 | https://github.com/jhpratt/deranged |
| derive-new | 0.7.0 | MIT | https://github.com/nrc/derive-new |
| derive_more | 2.1.1 | MIT | https://github.com/JelteF/derive_more |
| derive_more-impl | 2.1.1 | MIT | https://github.com/JelteF/derive_more |
| digest | 0.11.3 | MIT OR Apache-2.0 | https://github.com/RustCrypto/traits |
| directories | 6.0.0 | MIT OR Apache-2.0 | https://github.com/soc/directories-rs |
| dirs-sys | 0.5.0 | MIT OR Apache-2.0 | https://github.com/dirs-dev/dirs-sys-rs |
| displaydoc | 0.2.7 | MIT OR Apache-2.0 | https://github.com/yaahc/displaydoc |
| document-features | 0.2.12 | MIT OR Apache-2.0 | https://github.com/slint-ui/document-features |
| downcast-rs | 2.0.2 | MIT OR Apache-2.0 | https://github.com/marcianx/downcast-rs |
| dyn-clone | 1.0.20 | MIT OR Apache-2.0 | https://github.com/dtolnay/dyn-clone |
| dyn-hash | 1.0.0 | MIT OR Apache-2.0 | https://github.com/dtolnay/dyn-hash |
| either | 1.19.0 | MIT OR Apache-2.0 | https://github.com/rayon-rs/either |
| encoding_rs | 0.8.44 | (Apache-2.0 OR MIT) AND BSD-3-Clause | https://github.com/hsivonen/encoding_rs |
| endi | 1.1.1 | MIT | https://github.com/zeenix/endi |
| equivalent | 1.0.3 | Apache-2.0 OR MIT | https://github.com/indexmap-rs/equivalent |
| erased-serde | 0.4.11 | MIT OR Apache-2.0 | https://github.com/dtolnay/erased-serde |
| errno | 0.3.14 | MIT OR Apache-2.0 | https://github.com/lambda-fairy/rust-errno |
| event-listener | 5.4.2 | Apache-2.0 OR MIT | https://github.com/smol-rs/event-listener |
| event-listener-strategy | 0.5.4 | Apache-2.0 OR MIT | https://github.com/smol-rs/event-listener-strategy |
| fastrand | 2.5.0 | Apache-2.0 OR MIT | https://github.com/smol-rs/fastrand |
| fdeflate | 0.3.7 | MIT OR Apache-2.0 | https://github.com/image-rs/fdeflate |
| filetime | 0.2.29 | MIT OR Apache-2.0 | https://github.com/alexcrichton/filetime |
| flate2 | 1.1.11 | MIT OR Apache-2.0 | https://github.com/rust-lang/flate2-rs |
| float-ord | 0.3.2 | MIT  OR  Apache-2.0 | https://github.com/notriddle/rust-float-ord |
| fnv | 1.0.7 | Apache-2.0  OR  MIT | https://github.com/servo/rust-fnv |
| foldhash | 0.2.0 | Zlib | https://github.com/orlp/foldhash |
| foreign-types | 0.3.2 | MIT OR Apache-2.0 | https://github.com/sfackler/foreign-types |
| foreign-types-shared | 0.1.1 | MIT OR Apache-2.0 | https://github.com/sfackler/foreign-types |
| form_urlencoded | 1.2.3 | MIT OR Apache-2.0 | https://github.com/servo/rust-url |
| futures | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| futures-channel | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| futures-core | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| futures-executor | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| futures-io | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| futures-lite | 2.6.1 | Apache-2.0 OR MIT | https://github.com/smol-rs/futures-lite |
| futures-macro | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| futures-sink | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| futures-task | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| futures-util | 0.3.34 | MIT OR Apache-2.0 | https://github.com/rust-lang/futures-rs |
| getrandom | 0.3.4 | MIT OR Apache-2.0 | https://github.com/rust-random/getrandom |
| getrandom | 0.4.4 | MIT OR Apache-2.0 | https://github.com/rust-random/getrandom |
| h2 | 0.4.20 | MIT | https://github.com/hyperium/h2 |
| half | 2.7.1 | MIT OR Apache-2.0 | https://github.com/VoidStarKat/half-rs |
| hashbrown | 0.16.1 | MIT OR Apache-2.0 | https://github.com/rust-lang/hashbrown |
| hashbrown | 0.17.1 | MIT OR Apache-2.0 | https://github.com/rust-lang/hashbrown |
| heck | 0.5.0 | MIT OR Apache-2.0 | https://github.com/withoutboats/heck |
| hex | 0.4.3 | MIT OR Apache-2.0 | https://github.com/KokaKiwi/rust-hex |
| hkdf | 0.13.0 | MIT OR Apache-2.0 | https://github.com/RustCrypto/KDFs/ |
| hmac | 0.13.0 | MIT OR Apache-2.0 | https://github.com/RustCrypto/MACs |
| home | 0.5.12 | MIT OR Apache-2.0 | https://github.com/rust-lang/cargo |
| html5ever | 0.40.1 | MIT OR Apache-2.0 | https://github.com/servo/html5ever |
| http | 1.5.0 | MIT OR Apache-2.0 | https://github.com/hyperium/http |
| http-body | 1.1.0 | MIT | https://github.com/hyperium/http-body |
| http-body-util | 0.1.5 | MIT | https://github.com/hyperium/http-body |
| httparse | 1.10.1 | MIT OR Apache-2.0 | https://github.com/seanmonstar/httparse |
| hybrid-array | 0.4.15 | MIT OR Apache-2.0 | https://github.com/RustCrypto/hybrid-array |
| hyper | 1.12.0 | MIT | https://github.com/hyperium/hyper |
| hyper-tls | 0.6.0 | MIT OR Apache-2.0 | https://github.com/hyperium/hyper-tls |
| hyper-util | 0.1.21 | MIT | https://github.com/hyperium/hyper-util |
| iana-time-zone | 0.1.65 | MIT OR Apache-2.0 | https://github.com/strawlab/iana-time-zone |
| icu_collections | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| icu_list | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| icu_list_data | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| icu_locale_core | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| icu_locale_fallback | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| icu_locale_fallback_data | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| icu_normalizer | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| icu_normalizer_data | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| icu_properties | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| icu_properties_data | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| icu_provider | 2.4.0 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| ident_case | 1.0.1 | MIT OR Apache-2.0 | https://github.com/TedDriggs/ident_case |
| idna | 1.1.0 | MIT OR Apache-2.0 | https://github.com/servo/rust-url/ |
| idna_adapter | 1.2.2 | Apache-2.0 OR MIT | https://github.com/hsivonen/idna_adapter |
| indexmap | 2.14.2 | Apache-2.0 OR MIT | https://github.com/indexmap-rs/indexmap |
| indoc | 2.0.8 | MIT OR Apache-2.0 | https://github.com/dtolnay/indoc |
| inout | 0.2.5 | MIT OR Apache-2.0 | https://github.com/RustCrypto/utils |
| instability | 0.3.14 | MIT | https://github.com/ratatui/instability |
| inventory | 0.3.25 | MIT OR Apache-2.0 | https://github.com/dtolnay/inventory |
| ipnet | 2.12.2 | MIT OR Apache-2.0 | https://github.com/krisprice/ipnet |
| is_terminal_polyfill | 1.70.2 | MIT OR Apache-2.0 | https://github.com/polyfill-rs/is_terminal_polyfill |
| itertools | 0.14.0 | MIT OR Apache-2.0 | https://github.com/rust-itertools/itertools |
| itertools | 0.15.0 | MIT OR Apache-2.0 | https://github.com/rust-itertools/itertools |
| itoa | 1.0.18 | MIT OR Apache-2.0 | https://github.com/dtolnay/itoa |
| jiff | 1.1.1 | Unlicense OR MIT | https://github.com/BurntSushi/jiff |
| jiff-core | 1.1.1 | Unlicense OR MIT | https://github.com/BurntSushi/jiff |
| kasuari | 0.4.13 | MIT OR Apache-2.0 | https://github.com/ratatui/kasuari |
| keyring | 4.2.0 | MIT OR Apache-2.0 | https://github.com/open-source-cooperative/keyring-rs |
| keyring-core | 1.0.1 | MIT OR Apache-2.0 | https://github.com/open-source-cooperative/keyring-core.git |
| ksni | 0.3.7 | Unlicense | https://github.com/jmortlock/ksni |
| lazy_static | 1.5.1 | MIT OR Apache-2.0 | https://github.com/rust-lang-nursery/lazy-static.rs |
| libc | 0.2.191 | MIT OR Apache-2.0 | https://github.com/rust-lang/libc |
| libm | 0.2.16 | MIT | https://github.com/rust-lang/compiler-builtins |
| libspa | 0.10.1 | MIT | https://gitlab.freedesktop.org/pipewire/pipewire-rs |
| libspa-sys | 0.10.1 | MIT | https://gitlab.freedesktop.org/pipewire/pipewire-rs |
| line-clipping | 0.3.8 | MIT OR Apache-2.0 | https://github.com/ratatui/line-clipping |
| link-cplusplus | 1.0.12 | MIT OR Apache-2.0 | https://github.com/dtolnay/link-cplusplus |
| linux-raw-sys | 0.12.1 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | https://github.com/sunfishcode/linux-raw-sys |
| litemap | 0.8.3 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| litrs | 1.0.1 | MIT OR Apache-2.0 | https://github.com/LukasKalbertodt/litrs |
| lock_api | 0.4.14 | MIT OR Apache-2.0 | https://github.com/Amanieu/parking_lot |
| log | 0.4.35 | MIT OR Apache-2.0 | https://github.com/rust-lang/log |
| lru | 0.18.5 | MIT | https://github.com/jeromefroe/lru-rs.git |
| maplit | 1.0.2 | MIT OR Apache-2.0 | https://github.com/bluss/maplit |
| markup5ever | 0.40.0 | MIT OR Apache-2.0 | https://github.com/servo/html5ever |
| matchers | 0.2.0 | MIT | https://github.com/hawkw/matchers |
| matrixmultiply | 0.3.11 | MIT OR Apache-2.0 | https://github.com/bluss/matrixmultiply/ |
| md-5 | 0.11.0 | MIT OR Apache-2.0 | https://github.com/RustCrypto/hashes |
| memchr | 2.8.3 | Unlicense OR MIT | https://github.com/BurntSushi/memchr |
| memmap2 | 0.9.12 | MIT OR Apache-2.0 | https://github.com/RazrFalcon/memmap2-rs |
| metrics | 0.24.6 | MIT | https://github.com/metrics-rs/metrics |
| mime | 0.3.18 | MIT OR Apache-2.0 | https://github.com/hyperium/mime |
| miniz_oxide | 0.8.9 | MIT OR Zlib OR Apache-2.0 | https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide |
| miniz_oxide | 0.9.1 | MIT OR Zlib OR Apache-2.0 | https://github.com/Frommi/miniz_oxide/tree/master/miniz_oxide |
| mio | 1.2.4 | MIT | https://github.com/tokio-rs/mio |
| multiversion_no_op | 1.0.0 | Apache-2.0 OR MIT | https://github.com/hsivonen/multiversion_no_op |
| native-tls | 0.2.18 | MIT OR Apache-2.0 | https://github.com/rust-native-tls/rust-native-tls |
| ndarray | 0.17.2 | MIT OR Apache-2.0 | https://github.com/rust-ndarray/ndarray |
| new_debug_unreachable | 1.0.6 | MIT | https://github.com/mbrubeck/rust-debug-unreachable |
| nom | 8.0.0 | MIT | https://github.com/rust-bakery/nom |
| nom-language | 0.1.0 | MIT | https://github.com/rust-bakery/nom |
| nu-ansi-term | 0.50.3 | MIT | https://github.com/nushell/nu-ansi-term |
| num | 0.4.3 | MIT OR Apache-2.0 | https://github.com/rust-num/num |
| num-bigint | 0.4.8 | MIT OR Apache-2.0 | https://github.com/rust-num/num-bigint |
| num-complex | 0.4.6 | MIT OR Apache-2.0 | https://github.com/rust-num/num-complex |
| num-conv | 0.2.2 | MIT OR Apache-2.0 | https://github.com/jhpratt/num-conv |
| num-integer | 0.1.47 | MIT OR Apache-2.0 | https://github.com/rust-num/num-integer |
| num-iter | 0.1.46 | MIT OR Apache-2.0 | https://github.com/rust-num/num-iter |
| num-rational | 0.4.2 | MIT OR Apache-2.0 | https://github.com/rust-num/num-rational |
| num-traits | 0.2.19 | MIT OR Apache-2.0 | https://github.com/rust-num/num-traits |
| num_threads | 0.1.8 | MIT OR Apache-2.0 | https://github.com/jhpratt/num_threads |
| once_cell | 1.21.4 | MIT OR Apache-2.0 | https://github.com/matklad/once_cell |
| openh264 | 0.9.10 | BSD-2-Clause | https://github.com/ralfbiedert/openh264-rs |
| openh264-sys2 | 0.9.10 | BSD-2-Clause | https://github.com/ralfbiedert/openh264-rs |
| openssl | 0.10.82 | Apache-2.0 | https://github.com/rust-openssl/rust-openssl |
| openssl-macros | 0.1.1 | MIT OR Apache-2.0 | https://crates.io/crates/openssl-macros |
| openssl-probe | 0.2.2 | MIT OR Apache-2.0 | https://github.com/rustls/openssl-probe |
| openssl-sys | 0.9.118 | MIT | https://github.com/rust-openssl/rust-openssl |
| option-ext | 0.2.0 | MPL-2.0 | https://github.com/soc/option-ext.git |
| opus | 0.4.0 | MIT OR Apache-2.0 | https://github.com/SpaceManiac/opus-rs |
| opusic-sys | 0.7.7 | BSD-3-Clause | https://github.com/DoumanAsh/opusic-sys |
| ordered-stream | 0.2.0 | MIT OR Apache-2.0 | https://github.com/danieldg/ordered-stream |
| parking | 2.2.1 | Apache-2.0 OR MIT | https://github.com/smol-rs/parking |
| parking_lot | 0.12.5 | MIT OR Apache-2.0 | https://github.com/Amanieu/parking_lot |
| parking_lot_core | 0.9.12 | MIT OR Apache-2.0 | https://github.com/Amanieu/parking_lot |
| pastey | 0.2.3 | MIT OR Apache-2.0 | https://github.com/as1100k/pastey |
| percent-encoding | 2.3.2 | MIT OR Apache-2.0 | https://github.com/servo/rust-url/ |
| phf | 0.14.0 | MIT | https://github.com/rust-phf/rust-phf |
| phf_shared | 0.14.0 | MIT | https://github.com/rust-phf/rust-phf |
| pin-project-lite | 0.2.19 | Apache-2.0 OR MIT | https://github.com/taiki-e/pin-project-lite |
| pipewire | 0.10.1 | MIT | https://gitlab.freedesktop.org/pipewire/pipewire-rs |
| pipewire-sys | 0.10.1 | MIT | https://gitlab.freedesktop.org/pipewire/pipewire-rs |
| png | 0.18.1 | MIT OR Apache-2.0 | https://github.com/image-rs/image-png |
| polling | 3.11.0 | Apache-2.0 OR MIT | https://github.com/smol-rs/polling |
| potential_utf | 0.1.6 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| powerfmt | 0.2.1 | MIT OR Apache-2.0 | https://github.com/jhpratt/powerfmt |
| ppv-lite86 | 0.2.21 | MIT OR Apache-2.0 | https://github.com/cryptocorrosion/cryptocorrosion |
| precomputed-hash | 0.1.1 | MIT | https://github.com/emilio/precomputed-hash |
| primal-check | 0.3.4 | MIT OR Apache-2.0 | https://github.com/huonw/primal |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 | https://github.com/dtolnay/proc-macro2 |
| prost | 0.14.6 | Apache-2.0 | https://github.com/tokio-rs/prost |
| prost-derive | 0.14.6 | Apache-2.0 | https://github.com/tokio-rs/prost |
| qrcode | 0.15.0 | MIT OR Apache-2.0 | https://github.com/kennytm/qrcode-rust |
| quote | 1.0.47 | MIT OR Apache-2.0 | https://github.com/dtolnay/quote |
| rand | 0.10.3 | MIT OR Apache-2.0 | https://github.com/rust-random/rand |
| rand | 0.9.5 | MIT OR Apache-2.0 | https://github.com/rust-random/rand |
| rand_chacha | 0.9.0 | MIT OR Apache-2.0 | https://github.com/rust-random/rand |
| rand_core | 0.10.1 | MIT OR Apache-2.0 | https://github.com/rust-random/rand_core |
| rand_core | 0.9.5 | MIT OR Apache-2.0 | https://github.com/rust-random/rand |
| rand_distr | 0.6.0 | MIT OR Apache-2.0 | https://github.com/rust-random/rand_distr |
| rapidhash | 4.5.1 | MIT OR Apache-2.0 | https://github.com/hoxxep/rapidhash |
| ratatui | 0.30.2 | MIT | https://github.com/ratatui/ratatui |
| ratatui-core | 0.1.2 | MIT | https://github.com/ratatui/ratatui |
| ratatui-crossterm | 0.1.2 | MIT | https://github.com/ratatui/ratatui |
| ratatui-macros | 0.7.2 | MIT | https://github.com/ratatui/ratatui |
| ratatui-widgets | 0.3.2 | MIT | https://github.com/ratatui/ratatui |
| rawpointer | 0.2.1 | MIT OR Apache-2.0 | https://github.com/bluss/rawpointer/ |
| rayon | 1.12.0 | MIT OR Apache-2.0 | https://github.com/rayon-rs/rayon |
| rayon-core | 1.13.0 | MIT OR Apache-2.0 | https://github.com/rayon-rs/rayon |
| regex | 1.13.2 | MIT OR Apache-2.0 | https://github.com/rust-lang/regex |
| regex-automata | 0.4.19 | MIT OR Apache-2.0 | https://github.com/rust-lang/regex |
| regex-syntax | 0.8.12 | MIT OR Apache-2.0 | https://github.com/rust-lang/regex |
| reqwest | 0.13.5 | MIT OR Apache-2.0 | https://github.com/seanmonstar/reqwest |
| rquickjs | 0.15.0 | MIT | https://github.com/DelSkayn/rquickjs.git |
| rquickjs-core | 0.15.0 | MIT | https://github.com/DelSkayn/rquickjs.git |
| rquickjs-sys | 0.15.0 | MIT | https://github.com/DelSkayn/rquickjs.git |
| rustc-hash | 2.1.3 | Apache-2.0 OR MIT | https://github.com/rust-lang/rustc-hash |
| rustfft | 6.4.1 | MIT OR Apache-2.0 | https://github.com/ejmahler/RustFFT |
| rustix | 1.1.6 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | https://github.com/bytecodealliance/rustix |
| rustls-pki-types | 1.15.1 | MIT OR Apache-2.0 | https://github.com/rustls/pki-types |
| rustversion | 1.0.23 | MIT OR Apache-2.0 | https://github.com/dtolnay/rustversion |
| ryu | 1.0.23 | Apache-2.0 OR BSL-1.0 | https://github.com/dtolnay/ryu |
| safe_arch | 1.2.0 | Zlib OR Apache-2.0 OR MIT | https://github.com/Lokathor/safe_arch |
| same-file | 1.0.6 | Unlicense OR MIT | https://github.com/BurntSushi/same-file |
| scopeguard | 1.2.0 | MIT OR Apache-2.0 | https://github.com/bluss/scopeguard |
| sctp-proto | 0.11.0 | MIT OR Apache-2.0 | https://github.com/algesten/sctp-proto |
| seccompiler | 0.5.0 | Apache-2.0 OR BSD-3-Clause | https://github.com/rust-vmm/seccompiler |
| secret-service | 6.0.0 | MIT OR Apache-2.0 | https://github.com/open-source-cooperative/secret-service-rs.git |
| serde | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| serde_core | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| serde_derive | 1.0.230 | MIT OR Apache-2.0 | https://github.com/serde-rs/serde |
| serde_json | 1.0.157 | MIT OR Apache-2.0 | https://github.com/serde-rs/json |
| serde_repr | 0.1.21 | MIT OR Apache-2.0 | https://github.com/dtolnay/serde-repr |
| serde_spanned | 1.1.2 | MIT OR Apache-2.0 | https://github.com/toml-rs/toml |
| serde_urlencoded | 0.7.1 | MIT OR Apache-2.0 | https://github.com/nox/serde_urlencoded |
| sha1 | 0.11.0 | MIT OR Apache-2.0 | https://github.com/RustCrypto/hashes |
| sha2 | 0.11.3 | MIT OR Apache-2.0 | https://github.com/RustCrypto/hashes |
| sharded-slab | 0.1.7 | MIT | https://github.com/hawkw/sharded-slab |
| signal-hook | 0.3.18 | Apache-2.0 OR MIT | https://github.com/vorner/signal-hook |
| signal-hook-mio | 0.2.5 | MIT OR Apache-2.0 | https://github.com/vorner/signal-hook |
| signal-hook-registry | 1.4.8 | MIT OR Apache-2.0 | https://github.com/vorner/signal-hook |
| simd-adler32 | 0.3.10 | MIT | https://github.com/mcountryman/simd-adler32 |
| simdutf8 | 0.1.5 | MIT OR Apache-2.0 | https://github.com/rusticstuff/simdutf8 |
| siphasher | 1.0.4 | MIT OR Apache-2.0 | https://github.com/jedisct1/rust-siphash |
| slab | 0.4.12 | MIT | https://github.com/tokio-rs/slab |
| smallvec | 1.16.4 | MIT OR Apache-2.0 | https://github.com/servo/rust-smallvec |
| socket2 | 0.6.5 | MIT OR Apache-2.0 | https://github.com/rust-lang/socket2 |
| stable_deref_trait | 1.2.1 | MIT OR Apache-2.0 | https://github.com/storyyeller/stable_deref_trait |
| static_assertions | 1.1.0 | MIT OR Apache-2.0 | https://github.com/nvzqz/static-assertions-rs |
| strength_reduce | 0.2.4 | MIT OR Apache-2.0 | http://github.com/ejmahler/strength_reduce |
| string-interner | 0.20.0 | MIT OR Apache-2.0 | https://github.com/robbepop/string-interner |
| string_cache | 0.11.0 | MIT OR Apache-2.0 | https://github.com/servo/string-cache |
| strsim | 0.11.1 | MIT | https://github.com/rapidfuzz/strsim-rs |
| strum | 0.28.0 | MIT | https://github.com/Peternator7/strum |
| strum_macros | 0.28.0 | MIT | https://github.com/Peternator7/strum |
| syn | 2.0.119 | MIT OR Apache-2.0 | https://github.com/dtolnay/syn |
| syn | 3.0.10 | MIT OR Apache-2.0 | https://github.com/dtolnay/syn |
| sync_wrapper | 1.0.2 | Apache-2.0 | https://github.com/Actyx/sync_wrapper |
| synstructure | 0.14.0 | MIT | https://github.com/mystor/synstructure |
| tar | 0.4.46 | MIT OR Apache-2.0 | https://github.com/composefs/tar-rs |
| task-local | 0.1.1 | MIT OR Apache-2.0 | https://github.com/BugenZhao/task-local |
| tendril | 0.5.1 | MIT OR Apache-2.0 | https://github.com/servo/html5ever |
| termcolor | 1.4.1 | Unlicense OR MIT | https://github.com/BurntSushi/termcolor |
| thiserror | 1.0.69 | MIT OR Apache-2.0 | https://github.com/dtolnay/thiserror |
| thiserror | 2.0.21 | MIT OR Apache-2.0 | https://github.com/dtolnay/thiserror |
| thiserror-impl | 1.0.69 | MIT OR Apache-2.0 | https://github.com/dtolnay/thiserror |
| thiserror-impl | 2.0.21 | MIT OR Apache-2.0 | https://github.com/dtolnay/thiserror |
| thread_local | 1.1.10 | MIT OR Apache-2.0 | https://github.com/Amanieu/thread_local-rs |
| time | 0.3.55 | MIT OR Apache-2.0 | https://github.com/time-rs/time |
| time-core | 0.1.9 | MIT OR Apache-2.0 | https://github.com/time-rs/time |
| tinystr | 0.8.5 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| tokio | 1.54.2 | MIT | https://github.com/tokio-rs/tokio |
| tokio-macros | 2.7.2 | MIT | https://github.com/tokio-rs/tokio |
| tokio-native-tls | 0.3.1 | MIT | https://github.com/tokio-rs/tls |
| tokio-stream | 0.1.19 | MIT | https://github.com/tokio-rs/tokio |
| tokio-tungstenite | 0.30.0 | MIT | https://github.com/snapview/tokio-tungstenite |
| tokio-util | 0.7.20 | MIT | https://github.com/tokio-rs/tokio |
| toml | 1.2.0+spec-1.1.0 | MIT OR Apache-2.0 | https://github.com/toml-rs/toml |
| toml_datetime | 1.1.2+spec-1.1.0 | MIT OR Apache-2.0 | https://github.com/toml-rs/toml |
| toml_parser | 1.1.5+spec-1.1.0 | MIT OR Apache-2.0 | https://github.com/toml-rs/toml |
| toml_writer | 1.2.0+spec-1.1.0 | MIT OR Apache-2.0 | https://github.com/toml-rs/toml |
| tower | 0.5.3 | MIT | https://github.com/tower-rs/tower |
| tower-http | 0.6.11 | MIT | https://github.com/tower-rs/tower-http |
| tower-layer | 0.3.3 | MIT | https://github.com/tower-rs/tower |
| tower-service | 0.3.3 | MIT | https://github.com/tower-rs/tower |
| tracing | 0.1.45 | MIT | https://github.com/tokio-rs/tracing |
| tracing-attributes | 0.1.32 | MIT | https://github.com/tokio-rs/tracing |
| tracing-core | 0.1.36 | MIT | https://github.com/tokio-rs/tracing |
| tracing-log | 0.2.0 | MIT | https://github.com/tokio-rs/tracing |
| tracing-subscriber | 0.3.24 | MIT | https://github.com/tokio-rs/tracing |
| tract-core | 0.23.11 | MIT OR Apache-2.0 | https://github.com/sonos/tract |
| tract-data | 0.23.11 | MIT OR Apache-2.0 | https://github.com/sonos/tract |
| tract-extra | 0.23.11 | MIT OR Apache-2.0 | https://github.com/sonos/tract |
| tract-hir | 0.23.11 | MIT OR Apache-2.0 | https://github.com/sonos/tract |
| tract-linalg | 0.23.11 | MIT OR Apache-2.0 | https://github.com/sonos/tract |
| tract-nnef | 0.23.11 | MIT OR Apache-2.0 | https://github.com/sonos/tract |
| tract-onnx | 0.23.11 | MIT OR Apache-2.0 | https://github.com/sonos/tract |
| tract-onnx-opl | 0.23.11 | MIT OR Apache-2.0 | https://github.com/sonos/tract |
| tract-transformers | 0.23.11 | MIT OR Apache-2.0 | https://github.com/sonos/tract |
| transpose | 0.2.3 | MIT OR Apache-2.0 | https://github.com/ejmahler/transpose |
| try-lock | 0.2.5 | MIT | https://github.com/seanmonstar/try-lock |
| tungstenite | 0.30.0 | MIT OR Apache-2.0 | https://github.com/snapview/tungstenite-rs |
| typeid | 1.0.3 | MIT OR Apache-2.0 | https://github.com/dtolnay/typeid |
| typenum | 1.20.1 | MIT OR Apache-2.0 | https://github.com/paholg/typenum |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | https://github.com/dtolnay/unicode-ident |
| unicode-segmentation | 1.13.3 | MIT OR Apache-2.0 | https://github.com/unicode-rs/unicode-segmentation |
| unicode-truncate | 2.0.1 | MIT OR Apache-2.0 | https://github.com/Aetf/unicode-truncate |
| unicode-width | 0.2.3 | MIT OR Apache-2.0 | https://github.com/unicode-rs/unicode-width |
| url | 2.5.9 | MIT OR Apache-2.0 | https://github.com/servo/rust-url |
| utf8_iter | 1.1.0 | Apache-2.0 OR MIT | https://github.com/hsivonen/utf8_iter |
| utf8parse | 0.2.2 | Apache-2.0 OR MIT | https://github.com/alacritty/vte |
| utf_types | 1.0.0 | Apache-2.0 OR MIT | https://github.com/hsivonen/utf_types |
| uuid | 1.29.3 | Apache-2.0 OR MIT | https://github.com/uuid-rs/uuid |
| v4l | 0.14.0 | MIT | https://github.com/raymanfx/libv4l-rs |
| v4l2-sys-mit | 0.3.0 | MIT | https://crates.io/crates/v4l2-sys-mit |
| walkdir | 2.5.0 | Unlicense OR MIT | https://github.com/BurntSushi/walkdir |
| want | 0.3.2 | MIT | https://github.com/seanmonstar/want |
| web_atoms | 0.3.0 | MIT OR Apache-2.0 | https://github.com/servo/html5ever |
| wide | 1.7.1 | Zlib OR Apache-2.0 OR MIT | https://github.com/Lokathor/wide |
| winnow | 1.0.5 | MIT | https://github.com/winnow-rs/winnow |
| writeable | 0.6.4 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| xattr | 1.7.0 | MIT OR Apache-2.0 | https://github.com/Stebalien/xattr |
| yoke | 0.8.4 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| yoke-derive | 0.8.4 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| zbus | 6.6.0 | MIT | https://github.com/z-galaxy/zbus/ |
| zbus-secret-service-keyring-store | 1.0.1 | MIT OR Apache-2.0 | https://github.com/distronode-corporation/zbus-secret-service-keyring-store |
| zbus_macros | 6.6.0 | MIT | https://github.com/z-galaxy/zbus/ |
| zbus_utils | 6.2.0 | MIT | https://github.com/z-galaxy/zbus/ |
| zcheapstr | 1.4.0 | MIT | https://github.com/z-galaxy/zcheapstr/ |
| zerocopy | 0.8.63 | BSD-2-Clause OR Apache-2.0 OR MIT | https://github.com/google/zerocopy |
| zerocopy-derive | 0.8.63 | BSD-2-Clause OR Apache-2.0 OR MIT | https://github.com/google/zerocopy |
| zerofrom | 0.1.8 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| zerofrom-derive | 0.1.8 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| zeroize | 1.9.1 | Apache-2.0 OR MIT | https://github.com/RustCrypto/utils |
| zerotrie | 0.2.5 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| zerovec | 0.11.9 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| zerovec-derive | 0.11.7 | Unicode-3.0 | https://github.com/unicode-org/icu4x |
| zlib-rs | 0.6.8 | Zlib | https://github.com/trifectatechfoundation/zlib-rs |
| zmij | 1.0.23 | MIT | https://github.com/dtolnay/zmij |
| zruntime | 0.2.2 | MIT | https://github.com/z-galaxy/zruntime |
| zune-core | 0.5.6 | MIT OR Apache-2.0 OR Zlib | https://github.com/etemesi254/zune-image |
| zune-jpeg | 0.5.17 | MIT OR Apache-2.0 OR Zlib | https://github.com/etemesi254/zune-image/tree/dev/crates/zune-jpeg |

### Licence texts

Each text below is the licence file a crate ships (with its copyright
lines), followed by the crates it applies to. For a crate offered under
a choice of licences ("MIT OR Apache-2.0"), OST uses the first of
MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0 it
offers. A crate that ships no licence file gets the licence's standard
text; its authors, from its Cargo.toml, are named with it.

#### Apache License 2.0 (Apache-2.0)

- codespan-reporting 0.13.1 (by Brendan Zabarauskas)
- cpal 0.18.2

````text
                                 Apache License
                           Version 2.0, January 2004
                        http://www.apache.org/licenses/

   TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

   1. Definitions.

      "License" shall mean the terms and conditions for use, reproduction,
      and distribution as defined by Sections 1 through 9 of this document.

      "Licensor" shall mean the copyright owner or entity authorized by
      the copyright owner that is granting the License.

      "Legal Entity" shall mean the union of the acting entity and all
      other entities that control, are controlled by, or are under common
      control with that entity. For the purposes of this definition,
      "control" means (i) the power, direct or indirect, to cause the
      direction or management of such entity, whether by contract or
      otherwise, or (ii) ownership of fifty percent (50%) or more of the
      outstanding shares, or (iii) beneficial ownership of such entity.

      "You" (or "Your") shall mean an individual or Legal Entity
      exercising permissions granted by this License.

      "Source" form shall mean the preferred form for making modifications,
      including but not limited to software source code, documentation
      source, and configuration files.

      "Object" form shall mean any form resulting from mechanical
      transformation or translation of a Source form, including but
      not limited to compiled object code, generated documentation,
      and conversions to other media types.

      "Work" shall mean the work of authorship, whether in Source or
      Object form, made available under the License, as indicated by a
      copyright notice that is included in or attached to the work
      (an example is provided in the Appendix below).

      "Derivative Works" shall mean any work, whether in Source or Object
      form, that is based on (or derived from) the Work and for which the
      editorial revisions, annotations, elaborations, or other modifications
      represent, as a whole, an original work of authorship. For the purposes
      of this License, Derivative Works shall not include works that remain
      separable from, or merely link (or bind by name) to the interfaces of,
      the Work and Derivative Works thereof.

      "Contribution" shall mean any work of authorship, including
      the original version of the Work and any modifications or additions
      to that Work or Derivative Works thereof, that is intentionally
      submitted to Licensor for inclusion in the Work by the copyright owner
      or by an individual or Legal Entity authorized to submit on behalf of
      the copyright owner. For the purposes of this definition, "submitted"
      means any form of electronic, verbal, or written communication sent
      to the Licensor or its representatives, including but not limited to
      communication on electronic mailing lists, source code control systems,
      and issue tracking systems that are managed by, or on behalf of, the
      Licensor for the purpose of discussing and improving the Work, but
      excluding communication that is conspicuously marked or otherwise
      designated in writing by the copyright owner as "Not a Contribution."

      "Contributor" shall mean Licensor and any individual or Legal Entity
      on behalf of whom a Contribution has been received by Licensor and
      subsequently incorporated within the Work.

   2. Grant of Copyright License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      copyright license to reproduce, prepare Derivative Works of,
      publicly display, publicly perform, sublicense, and distribute the
      Work and such Derivative Works in Source or Object form.

   3. Grant of Patent License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      (except as stated in this section) patent license to make, have made,
      use, offer to sell, sell, import, and otherwise transfer the Work,
      where such license applies only to those patent claims licensable
      by such Contributor that are necessarily infringed by their
      Contribution(s) alone or by combination of their Contribution(s)
      with the Work to which such Contribution(s) was submitted. If You
      institute patent litigation against any entity (including a
      cross-claim or counterclaim in a lawsuit) alleging that the Work
      or a Contribution incorporated within the Work constitutes direct
      or contributory patent infringement, then any patent licenses
      granted to You under this License for that Work shall terminate
      as of the date such litigation is filed.

   4. Redistribution. You may reproduce and distribute copies of the
      Work or Derivative Works thereof in any medium, with or without
      modifications, and in Source or Object form, provided that You
      meet the following conditions:

      (a) You must give any other recipients of the Work or
          Derivative Works a copy of this License; and

      (b) You must cause any modified files to carry prominent notices
          stating that You changed the files; and

      (c) You must retain, in the Source form of any Derivative Works
          that You distribute, all copyright, patent, trademark, and
          attribution notices from the Source form of the Work,
          excluding those notices that do not pertain to any part of
          the Derivative Works; and

      (d) If the Work includes a "NOTICE" text file as part of its
          distribution, then any Derivative Works that You distribute must
          include a readable copy of the attribution notices contained
          within such NOTICE file, excluding those notices that do not
          pertain to any part of the Derivative Works, in at least one
          of the following places: within a NOTICE text file distributed
          as part of the Derivative Works; within the Source form or
          documentation, if provided along with the Derivative Works; or,
          within a display generated by the Derivative Works, if and
          wherever such third-party notices normally appear. The contents
          of the NOTICE file are for informational purposes only and
          do not modify the License. You may add Your own attribution
          notices within Derivative Works that You distribute, alongside
          or as an addendum to the NOTICE text from the Work, provided
          that such additional attribution notices cannot be construed
          as modifying the License.

      You may add Your own copyright statement to Your modifications and
      may provide additional or different license terms and conditions
      for use, reproduction, or distribution of Your modifications, or
      for any such Derivative Works as a whole, provided Your use,
      reproduction, and distribution of the Work otherwise complies with
      the conditions stated in this License.

   5. Submission of Contributions. Unless You explicitly state otherwise,
      any Contribution intentionally submitted for inclusion in the Work
      by You to the Licensor shall be under the terms and conditions of
      this License, without any additional terms or conditions.
      Notwithstanding the above, nothing herein shall supersede or modify
      the terms of any separate license agreement you may have executed
      with Licensor regarding such Contributions.

   6. Trademarks. This License does not grant permission to use the trade
      names, trademarks, service marks, or product names of the Licensor,
      except as required for reasonable and customary use in describing the
      origin of the Work and reproducing the content of the NOTICE file.

   7. Disclaimer of Warranty. Unless required by applicable law or
      agreed to in writing, Licensor provides the Work (and each
      Contributor provides its Contributions) on an "AS IS" BASIS,
      WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
      implied, including, without limitation, any warranties or conditions
      of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A
      PARTICULAR PURPOSE. You are solely responsible for determining the
      appropriateness of using or redistributing the Work and assume any
      risks associated with Your exercise of permissions under this License.

   8. Limitation of Liability. In no event and under no legal theory,
      whether in tort (including negligence), contract, or otherwise,
      unless required by applicable law (such as deliberate and grossly
      negligent acts) or agreed to in writing, shall any Contributor be
      liable to You for damages, including any direct, indirect, special,
      incidental, or consequential damages of any character arising as a
      result of this License or out of the use or inability to use the
      Work (including but not limited to damages for loss of goodwill,
      work stoppage, computer failure or malfunction, or any and all
      other commercial damages or losses), even if such Contributor
      has been advised of the possibility of such damages.

   9. Accepting Warranty or Additional Liability. While redistributing
      the Work or Derivative Works thereof, You may choose to offer,
      and charge a fee for, acceptance of support, warranty, indemnity,
      or other liability obligations and/or rights consistent with this
      License. However, in accepting such obligations, You may act only
      on Your own behalf and on Your sole responsibility, not on behalf
      of any other Contributor, and only if You agree to indemnify,
      defend, and hold each Contributor harmless for any liability
      incurred by, or claims asserted against, such Contributor by reason
      of your accepting any such warranty or additional liability.

   END OF TERMS AND CONDITIONS

   APPENDIX: How to apply the Apache License to your work.

      To apply the Apache License to your work, attach the following
      boilerplate notice, with the fields enclosed by brackets "[]"
      replaced with your own identifying information. (Don't include
      the brackets!)  The text should be enclosed in the appropriate
      comment syntax for the file format. We also recommend that a
      file or class name and description of purpose be included on the
      same "printed page" as the copyright notice for easier
      identification within third-party archives.

   Copyright [yyyy] [name of copyright owner]

   Licensed under the Apache License, Version 2.0 (the "License");
   you may not use this file except in compliance with the License.
   You may obtain a copy of the License at

       http://www.apache.org/licenses/LICENSE-2.0

   Unless required by applicable law or agreed to in writing, software
   distributed under the License is distributed on an "AS IS" BASIS,
   WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
   See the License for the specific language governing permissions and
   limitations under the License.
````

#### Apache License 2.0 (Apache-2.0)

- openssl 0.10.82 (by Steven Fackler)

````text
                                 Apache License
                           Version 2.0, January 2004
                        http://www.apache.org/licenses/

   TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

   1. Definitions.

      "License" shall mean the terms and conditions for use, reproduction,
      and distribution as defined by Sections 1 through 9 of this document.

      "Licensor" shall mean the copyright owner or entity authorized by
      the copyright owner that is granting the License.

      "Legal Entity" shall mean the union of the acting entity and all
      other entities that control, are controlled by, or are under common
      control with that entity. For the purposes of this definition,
      "control" means (i) the power, direct or indirect, to cause the
      direction or management of such entity, whether by contract or
      otherwise, or (ii) ownership of fifty percent (50%) or more of the
      outstanding shares, or (iii) beneficial ownership of such entity.

      "You" (or "Your") shall mean an individual or Legal Entity
      exercising permissions granted by this License.

      "Source" form shall mean the preferred form for making modifications,
      including but not limited to software source code, documentation
      source, and configuration files.

      "Object" form shall mean any form resulting from mechanical
      transformation or translation of a Source form, including but
      not limited to compiled object code, generated documentation,
      and conversions to other media types.

      "Work" shall mean the work of authorship, whether in Source or
      Object form, made available under the License, as indicated by a
      copyright notice that is included in or attached to the work
      (an example is provided in the Appendix below).

      "Derivative Works" shall mean any work, whether in Source or Object
      form, that is based on (or derived from) the Work and for which the
      editorial revisions, annotations, elaborations, or other modifications
      represent, as a whole, an original work of authorship. For the purposes
      of this License, Derivative Works shall not include works that remain
      separable from, or merely link (or bind by name) to the interfaces of,
      the Work and Derivative Works thereof.

      "Contribution" shall mean any work of authorship, including
      the original version of the Work and any modifications or additions
      to that Work or Derivative Works thereof, that is intentionally
      submitted to Licensor for inclusion in the Work by the copyright owner
      or by an individual or Legal Entity authorized to submit on behalf of
      the copyright owner. For the purposes of this definition, "submitted"
      means any form of electronic, verbal, or written communication sent
      to the Licensor or its representatives, including but not limited to
      communication on electronic mailing lists, source code control systems,
      and issue tracking systems that are managed by, or on behalf of, the
      Licensor for the purpose of discussing and improving the Work, but
      excluding communication that is conspicuously marked or otherwise
      designated in writing by the copyright owner as "Not a Contribution."

      "Contributor" shall mean Licensor and any individual or Legal Entity
      on behalf of whom a Contribution has been received by Licensor and
      subsequently incorporated within the Work.

   2. Grant of Copyright License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      copyright license to reproduce, prepare Derivative Works of,
      publicly display, publicly perform, sublicense, and distribute the
      Work and such Derivative Works in Source or Object form.

   3. Grant of Patent License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      (except as stated in this section) patent license to make, have made,
      use, offer to sell, sell, import, and otherwise transfer the Work,
      where such license applies only to those patent claims licensable
      by such Contributor that are necessarily infringed by their
      Contribution(s) alone or by combination of their Contribution(s)
      with the Work to which such Contribution(s) was submitted. If You
      institute patent litigation against any entity (including a
      cross-claim or counterclaim in a lawsuit) alleging that the Work
      or a Contribution incorporated within the Work constitutes direct
      or contributory patent infringement, then any patent licenses
      granted to You under this License for that Work shall terminate
      as of the date such litigation is filed.

   4. Redistribution. You may reproduce and distribute copies of the
      Work or Derivative Works thereof in any medium, with or without
      modifications, and in Source or Object form, provided that You
      meet the following conditions:

      (a) You must give any other recipients of the Work or
          Derivative Works a copy of this License; and

      (b) You must cause any modified files to carry prominent notices
          stating that You changed the files; and

      (c) You must retain, in the Source form of any Derivative Works
          that You distribute, all copyright, patent, trademark, and
          attribution notices from the Source form of the Work,
          excluding those notices that do not pertain to any part of
          the Derivative Works; and

      (d) If the Work includes a "NOTICE" text file as part of its
          distribution, then any Derivative Works that You distribute must
          include a readable copy of the attribution notices contained
          within such NOTICE file, excluding those notices that do not
          pertain to any part of the Derivative Works, in at least one
          of the following places: within a NOTICE text file distributed
          as part of the Derivative Works; within the Source form or
          documentation, if provided along with the Derivative Works; or,
          within a display generated by the Derivative Works, if and
          wherever such third-party notices normally appear. The contents
          of the NOTICE file are for informational purposes only and
          do not modify the License. You may add Your own attribution
          notices within Derivative Works that You distribute, alongside
          or as an addendum to the NOTICE text from the Work, provided
          that such additional attribution notices cannot be construed
          as modifying the License.

      You may add Your own copyright statement to Your modifications and
      may provide additional or different license terms and conditions
      for use, reproduction, or distribution of Your modifications, or
      for any such Derivative Works as a whole, provided Your use,
      reproduction, and distribution of the Work otherwise complies with
      the conditions stated in this License.

   5. Submission of Contributions. Unless You explicitly state otherwise,
      any Contribution intentionally submitted for inclusion in the Work
      by You to the Licensor shall be under the terms and conditions of
      this License, without any additional terms or conditions.
      Notwithstanding the above, nothing herein shall supersede or modify
      the terms of any separate license agreement you may have executed
      with Licensor regarding such Contributions.

   6. Trademarks. This License does not grant permission to use the trade
      names, trademarks, service marks, or product names of the Licensor,
      except as required for reasonable and customary use in describing the
      origin of the Work and reproducing the content of the NOTICE file.

   7. Disclaimer of Warranty. Unless required by applicable law or
      agreed to in writing, Licensor provides the Work (and each
      Contributor provides its Contributions) on an "AS IS" BASIS,
      WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
      implied, including, without limitation, any warranties or conditions
      of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A
      PARTICULAR PURPOSE. You are solely responsible for determining the
      appropriateness of using or redistributing the Work and assume any
      risks associated with Your exercise of permissions under this License.

   8. Limitation of Liability. In no event and under no legal theory,
      whether in tort (including negligence), contract, or otherwise,
      unless required by applicable law (such as deliberate and grossly
      negligent acts) or agreed to in writing, shall any Contributor be
      liable to You for damages, including any direct, indirect, special,
      incidental, or consequential damages of any character arising as a
      result of this License or out of the use or inability to use the
      Work (including but not limited to damages for loss of goodwill,
      work stoppage, computer failure or malfunction, or any and all
      other commercial damages or losses), even if such Contributor
      has been advised of the possibility of such damages.

   9. Accepting Warranty or Additional Liability. While redistributing
      the Work or Derivative Works thereof, You may choose to offer,
      and charge a fee for, acceptance of support, warranty, indemnity,
      or other liability obligations and/or rights consistent with this
      License. However, in accepting such obligations, You may act only
      on Your own behalf and on Your sole responsibility, not on behalf
      of any other Contributor, and only if You agree to indemnify,
      defend, and hold each Contributor harmless for any liability
      incurred by, or claims asserted against, such Contributor by reason
      of your accepting any such warranty or additional liability.

   END OF TERMS AND CONDITIONS

   APPENDIX: How to apply the Apache License to your work.

      To apply the Apache License to your work, attach the following
      boilerplate notice, with the fields enclosed by brackets "{}"
      replaced with your own identifying information. (Don't include
      the brackets!)  The text should be enclosed in the appropriate
      comment syntax for the file format. We also recommend that a
      file or class name and description of purpose be included on the
      same "printed page" as the copyright notice for easier
      identification within third-party archives.

   Copyright {yyyy} {name of copyright owner}

   Licensed under the Apache License, Version 2.0 (the "License");
   you may not use this file except in compliance with the License.
   You may obtain a copy of the License at

       http://www.apache.org/licenses/LICENSE-2.0

   Unless required by applicable law or agreed to in writing, software
   distributed under the License is distributed on an "AS IS" BASIS,
   WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
   See the License for the specific language governing permissions and
   limitations under the License.
````

#### Apache License 2.0 (Apache-2.0)

- prost 0.14.6 (by Dan Burkert, Lucio Franco, Casper Meijn, Tokio Contributors)
- prost-derive 0.14.6 (by Dan Burkert, Lucio Franco, Casper Meijn, Tokio Contributors)

````text
                              Apache License
                        Version 2.0, January 2004
                     http://www.apache.org/licenses/

TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

1. Definitions.

   "License" shall mean the terms and conditions for use, reproduction,
   and distribution as defined by Sections 1 through 9 of this document.

   "Licensor" shall mean the copyright owner or entity authorized by
   the copyright owner that is granting the License.

   "Legal Entity" shall mean the union of the acting entity and all
   other entities that control, are controlled by, or are under common
   control with that entity. For the purposes of this definition,
   "control" means (i) the power, direct or indirect, to cause the
   direction or management of such entity, whether by contract or
   otherwise, or (ii) ownership of fifty percent (50%) or more of the
   outstanding shares, or (iii) beneficial ownership of such entity.

   "You" (or "Your") shall mean an individual or Legal Entity
   exercising permissions granted by this License.

   "Source" form shall mean the preferred form for making modifications,
   including but not limited to software source code, documentation
   source, and configuration files.

   "Object" form shall mean any form resulting from mechanical
   transformation or translation of a Source form, including but
   not limited to compiled object code, generated documentation,
   and conversions to other media types.

   "Work" shall mean the work of authorship, whether in Source or
   Object form, made available under the License, as indicated by a
   copyright notice that is included in or attached to the work
   (an example is provided in the Appendix below).

   "Derivative Works" shall mean any work, whether in Source or Object
   form, that is based on (or derived from) the Work and for which the
   editorial revisions, annotations, elaborations, or other modifications
   represent, as a whole, an original work of authorship. For the purposes
   of this License, Derivative Works shall not include works that remain
   separable from, or merely link (or bind by name) to the interfaces of,
   the Work and Derivative Works thereof.

   "Contribution" shall mean any work of authorship, including
   the original version of the Work and any modifications or additions
   to that Work or Derivative Works thereof, that is intentionally
   submitted to Licensor for inclusion in the Work by the copyright owner
   or by an individual or Legal Entity authorized to submit on behalf of
   the copyright owner. For the purposes of this definition, "submitted"
   means any form of electronic, verbal, or written communication sent
   to the Licensor or its representatives, including but not limited to
   communication on electronic mailing lists, source code control systems,
   and issue tracking systems that are managed by, or on behalf of, the
   Licensor for the purpose of discussing and improving the Work, but
   excluding communication that is conspicuously marked or otherwise
   designated in writing by the copyright owner as "Not a Contribution."

   "Contributor" shall mean Licensor and any individual or Legal Entity
   on behalf of whom a Contribution has been received by Licensor and
   subsequently incorporated within the Work.

2. Grant of Copyright License. Subject to the terms and conditions of
   this License, each Contributor hereby grants to You a perpetual,
   worldwide, non-exclusive, no-charge, royalty-free, irrevocable
   copyright license to reproduce, prepare Derivative Works of,
   publicly display, publicly perform, sublicense, and distribute the
   Work and such Derivative Works in Source or Object form.

3. Grant of Patent License. Subject to the terms and conditions of
   this License, each Contributor hereby grants to You a perpetual,
   worldwide, non-exclusive, no-charge, royalty-free, irrevocable
   (except as stated in this section) patent license to make, have made,
   use, offer to sell, sell, import, and otherwise transfer the Work,
   where such license applies only to those patent claims licensable
   by such Contributor that are necessarily infringed by their
   Contribution(s) alone or by combination of their Contribution(s)
   with the Work to which such Contribution(s) was submitted. If You
   institute patent litigation against any entity (including a
   cross-claim or counterclaim in a lawsuit) alleging that the Work
   or a Contribution incorporated within the Work constitutes direct
   or contributory patent infringement, then any patent licenses
   granted to You under this License for that Work shall terminate
   as of the date such litigation is filed.

4. Redistribution. You may reproduce and distribute copies of the
   Work or Derivative Works thereof in any medium, with or without
   modifications, and in Source or Object form, provided that You
   meet the following conditions:

   (a) You must give any other recipients of the Work or
       Derivative Works a copy of this License; and

   (b) You must cause any modified files to carry prominent notices
       stating that You changed the files; and

   (c) You must retain, in the Source form of any Derivative Works
       that You distribute, all copyright, patent, trademark, and
       attribution notices from the Source form of the Work,
       excluding those notices that do not pertain to any part of
       the Derivative Works; and

   (d) If the Work includes a "NOTICE" text file as part of its
       distribution, then any Derivative Works that You distribute must
       include a readable copy of the attribution notices contained
       within such NOTICE file, excluding those notices that do not
       pertain to any part of the Derivative Works, in at least one
       of the following places: within a NOTICE text file distributed
       as part of the Derivative Works; within the Source form or
       documentation, if provided along with the Derivative Works; or,
       within a display generated by the Derivative Works, if and
       wherever such third-party notices normally appear. The contents
       of the NOTICE file are for informational purposes only and
       do not modify the License. You may add Your own attribution
       notices within Derivative Works that You distribute, alongside
       or as an addendum to the NOTICE text from the Work, provided
       that such additional attribution notices cannot be construed
       as modifying the License.

   You may add Your own copyright statement to Your modifications and
   may provide additional or different license terms and conditions
   for use, reproduction, or distribution of Your modifications, or
   for any such Derivative Works as a whole, provided Your use,
   reproduction, and distribution of the Work otherwise complies with
   the conditions stated in this License.

5. Submission of Contributions. Unless You explicitly state otherwise,
   any Contribution intentionally submitted for inclusion in the Work
   by You to the Licensor shall be under the terms and conditions of
   this License, without any additional terms or conditions.
   Notwithstanding the above, nothing herein shall supersede or modify
   the terms of any separate license agreement you may have executed
   with Licensor regarding such Contributions.

6. Trademarks. This License does not grant permission to use the trade
   names, trademarks, service marks, or product names of the Licensor,
   except as required for reasonable and customary use in describing the
   origin of the Work and reproducing the content of the NOTICE file.

7. Disclaimer of Warranty. Unless required by applicable law or
   agreed to in writing, Licensor provides the Work (and each
   Contributor provides its Contributions) on an "AS IS" BASIS,
   WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
   implied, including, without limitation, any warranties or conditions
   of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A
   PARTICULAR PURPOSE. You are solely responsible for determining the
   appropriateness of using or redistributing the Work and assume any
   risks associated with Your exercise of permissions under this License.

8. Limitation of Liability. In no event and under no legal theory,
   whether in tort (including negligence), contract, or otherwise,
   unless required by applicable law (such as deliberate and grossly
   negligent acts) or agreed to in writing, shall any Contributor be
   liable to You for damages, including any direct, indirect, special,
   incidental, or consequential damages of any character arising as a
   result of this License or out of the use or inability to use the
   Work (including but not limited to damages for loss of goodwill,
   work stoppage, computer failure or malfunction, or any and all
   other commercial damages or losses), even if such Contributor
   has been advised of the possibility of such damages.

9. Accepting Warranty or Additional Liability. While redistributing
   the Work or Derivative Works thereof, You may choose to offer,
   and charge a fee for, acceptance of support, warranty, indemnity,
   or other liability obligations and/or rights consistent with this
   License. However, in accepting such obligations, You may act only
   on Your own behalf and on Your sole responsibility, not on behalf
   of any other Contributor, and only if You agree to indemnify,
   defend, and hold each Contributor harmless for any liability
   incurred by, or claims asserted against, such Contributor by reason
   of your accepting any such warranty or additional liability.

END OF TERMS AND CONDITIONS

APPENDIX: How to apply the Apache License to your work.

   To apply the Apache License to your work, attach the following
   boilerplate notice, with the fields enclosed by brackets "[]"
   replaced with your own identifying information. (Don't include
   the brackets!)  The text should be enclosed in the appropriate
   comment syntax for the file format. We also recommend that a
   file or class name and description of purpose be included on the
   same "printed page" as the copyright notice for easier
   identification within third-party archives.

Copyright [yyyy] [name of copyright owner]

Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at

	http://www.apache.org/licenses/LICENSE-2.0

Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the License for the specific language governing permissions and
limitations under the License.
````

#### Apache License 2.0 (Apache-2.0)

- ryu 1.0.23 (by David Tolnay)
- sync_wrapper 1.0.2 (by Actyx AG)

These crates ship no licence file; the standard text applies, with the authors above as the copyright holders.

````text
Apache License
Version 2.0, January 2004
http://www.apache.org/licenses/

TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

1. Definitions.

"License" shall mean the terms and conditions for use, reproduction, and distribution as defined by Sections 1 through 9 of this document.

"Licensor" shall mean the copyright owner or entity authorized by the copyright owner that is granting the License.

"Legal Entity" shall mean the union of the acting entity and all other entities that control, are controlled by, or are under common control with that entity. For the purposes of this definition, "control" means (i) the power, direct or indirect, to cause the direction or management of such entity, whether by contract or otherwise, or (ii) ownership of fifty percent (50%) or more of the outstanding shares, or (iii) beneficial ownership of such entity.

"You" (or "Your") shall mean an individual or Legal Entity exercising permissions granted by this License.

"Source" form shall mean the preferred form for making modifications, including but not limited to software source code, documentation source, and configuration files.

"Object" form shall mean any form resulting from mechanical transformation or translation of a Source form, including but not limited to compiled object code, generated documentation, and conversions to other media types.

"Work" shall mean the work of authorship, whether in Source or Object form, made available under the License, as indicated by a copyright notice that is included in or attached to the work (an example is provided in the Appendix below).

"Derivative Works" shall mean any work, whether in Source or Object form, that is based on (or derived from) the Work and for which the editorial revisions, annotations, elaborations, or other modifications represent, as a whole, an original work of authorship. For the purposes of this License, Derivative Works shall not include works that remain separable from, or merely link (or bind by name) to the interfaces of, the Work and Derivative Works thereof.

"Contribution" shall mean any work of authorship, including the original version of the Work and any modifications or additions to that Work or Derivative Works thereof, that is intentionally submitted to Licensor for inclusion in the Work by the copyright owner or by an individual or Legal Entity authorized to submit on behalf of the copyright owner. For the purposes of this definition, "submitted" means any form of electronic, verbal, or written communication sent to the Licensor or its representatives, including but not limited to communication on electronic mailing lists, source code control systems, and issue tracking systems that are managed by, or on behalf of, the Licensor for the purpose of discussing and improving the Work, but excluding communication that is conspicuously marked or otherwise designated in writing by the copyright owner as "Not a Contribution."

"Contributor" shall mean Licensor and any individual or Legal Entity on behalf of whom a Contribution has been received by Licensor and subsequently incorporated within the Work.

2. Grant of Copyright License. Subject to the terms and conditions of this License, each Contributor hereby grants to You a perpetual, worldwide, non-exclusive, no-charge, royalty-free, irrevocable copyright license to reproduce, prepare Derivative Works of, publicly display, publicly perform, sublicense, and distribute the Work and such Derivative Works in Source or Object form.

3. Grant of Patent License. Subject to the terms and conditions of this License, each Contributor hereby grants to You a perpetual, worldwide, non-exclusive, no-charge, royalty-free, irrevocable (except as stated in this section) patent license to make, have made, use, offer to sell, sell, import, and otherwise transfer the Work, where such license applies only to those patent claims licensable by such Contributor that are necessarily infringed by their Contribution(s) alone or by combination of their Contribution(s) with the Work to which such Contribution(s) was submitted. If You institute patent litigation against any entity (including a cross-claim or counterclaim in a lawsuit) alleging that the Work or a Contribution incorporated within the Work constitutes direct or contributory patent infringement, then any patent licenses granted to You under this License for that Work shall terminate as of the date such litigation is filed.

4. Redistribution. You may reproduce and distribute copies of the Work or Derivative Works thereof in any medium, with or without modifications, and in Source or Object form, provided that You meet the following conditions:

     (a) You must give any other recipients of the Work or Derivative Works a copy of this License; and

     (b) You must cause any modified files to carry prominent notices stating that You changed the files; and

     (c) You must retain, in the Source form of any Derivative Works that You distribute, all copyright, patent, trademark, and attribution notices from the Source form of the Work, excluding those notices that do not pertain to any part of the Derivative Works; and

     (d) If the Work includes a "NOTICE" text file as part of its distribution, then any Derivative Works that You distribute must include a readable copy of the attribution notices contained within such NOTICE file, excluding those notices that do not pertain to any part of the Derivative Works, in at least one of the following places: within a NOTICE text file distributed as part of the Derivative Works; within the Source form or documentation, if provided along with the Derivative Works; or, within a display generated by the Derivative Works, if and wherever such third-party notices normally appear. The contents of the NOTICE file are for informational purposes only and do not modify the License. You may add Your own attribution notices within Derivative Works that You distribute, alongside or as an addendum to the NOTICE text from the Work, provided that such additional attribution notices cannot be construed as modifying the License.

     You may add Your own copyright statement to Your modifications and may provide additional or different license terms and conditions for use, reproduction, or distribution of Your modifications, or for any such Derivative Works as a whole, provided Your use, reproduction, and distribution of the Work otherwise complies with the conditions stated in this License.

5. Submission of Contributions. Unless You explicitly state otherwise, any Contribution intentionally submitted for inclusion in the Work by You to the Licensor shall be under the terms and conditions of this License, without any additional terms or conditions. Notwithstanding the above, nothing herein shall supersede or modify the terms of any separate license agreement you may have executed with Licensor regarding such Contributions.

6. Trademarks. This License does not grant permission to use the trade names, trademarks, service marks, or product names of the Licensor, except as required for reasonable and customary use in describing the origin of the Work and reproducing the content of the NOTICE file.

7. Disclaimer of Warranty. Unless required by applicable law or agreed to in writing, Licensor provides the Work (and each Contributor provides its Contributions) on an "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied, including, without limitation, any warranties or conditions of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A PARTICULAR PURPOSE. You are solely responsible for determining the appropriateness of using or redistributing the Work and assume any risks associated with Your exercise of permissions under this License.

8. Limitation of Liability. In no event and under no legal theory, whether in tort (including negligence), contract, or otherwise, unless required by applicable law (such as deliberate and grossly negligent acts) or agreed to in writing, shall any Contributor be liable to You for damages, including any direct, indirect, special, incidental, or consequential damages of any character arising as a result of this License or out of the use or inability to use the Work (including but not limited to damages for loss of goodwill, work stoppage, computer failure or malfunction, or any and all other commercial damages or losses), even if such Contributor has been advised of the possibility of such damages.

9. Accepting Warranty or Additional Liability. While redistributing the Work or Derivative Works thereof, You may choose to offer, and charge a fee for, acceptance of support, warranty, indemnity, or other liability obligations and/or rights consistent with this License. However, in accepting such obligations, You may act only on Your own behalf and on Your sole responsibility, not on behalf of any other Contributor, and only if You agree to indemnify, defend, and hold each Contributor harmless for any liability incurred by, or claims asserted against, such Contributor by reason of your accepting any such warranty or additional liability.

END OF TERMS AND CONDITIONS

APPENDIX: How to apply the Apache License to your work.

To apply the Apache License to your work, attach the following boilerplate notice, with the fields enclosed by brackets "[]" replaced with your own identifying information. (Don't include the brackets!)  The text should be enclosed in the appropriate comment syntax for the file format. We also recommend that a file or class name and description of purpose be included on the same "printed page" as the copyright notice for easier identification within third-party archives.

Copyright [yyyy] [name of copyright owner]

Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at

http://www.apache.org/licenses/LICENSE-2.0

Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the License for the specific language governing permissions and
limitations under the License.
````

#### Apache License 2.0 (Apache-2.0)

- seccompiler 0.5.0 (by Amazon Firecracker Team)

````text
                                 Apache License
                           Version 2.0, January 2004
                        http://www.apache.org/licenses/

   TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

   1. Definitions.

      "License" shall mean the terms and conditions for use, reproduction,
      and distribution as defined by Sections 1 through 9 of this document.

      "Licensor" shall mean the copyright owner or entity authorized by
      the copyright owner that is granting the License.

      "Legal Entity" shall mean the union of the acting entity and all
      other entities that control, are controlled by, or are under common
      control with that entity. For the purposes of this definition,
      "control" means (i) the power, direct or indirect, to cause the
      direction or management of such entity, whether by contract or
      otherwise, or (ii) ownership of fifty percent (50%) or more of the
      outstanding shares, or (iii) beneficial ownership of such entity.

      "You" (or "Your") shall mean an individual or Legal Entity
      exercising permissions granted by this License.

      "Source" form shall mean the preferred form for making modifications,
      including but not limited to software source code, documentation
      source, and configuration files.

      "Object" form shall mean any form resulting from mechanical
      transformation or translation of a Source form, including but
      not limited to compiled object code, generated documentation,
      and conversions to other media types.

      "Work" shall mean the work of authorship, whether in Source or
      Object form, made available under the License, as indicated by a
      copyright notice that is included in or attached to the work
      (an example is provided in the Appendix below).

      "Derivative Works" shall mean any work, whether in Source or Object
      form, that is based on (or derived from) the Work and for which the
      editorial revisions, annotations, elaborations, or other modifications
      represent, as a whole, an original work of authorship. For the purposes
      of this License, Derivative Works shall not include works that remain
      separable from, or merely link (or bind by name) to the interfaces of,
      the Work and Derivative Works thereof.

      "Contribution" shall mean any work of authorship, including
      the original version of the Work and any modifications or additions
      to that Work or Derivative Works thereof, that is intentionally
      submitted to Licensor for inclusion in the Work by the copyright owner
      or by an individual or Legal Entity authorized to submit on behalf of
      the copyright owner. For the purposes of this definition, "submitted"
      means any form of electronic, verbal, or written communication sent
      to the Licensor or its representatives, including but not limited to
      communication on electronic mailing lists, source code control systems,
      and issue tracking systems that are managed by, or on behalf of, the
      Licensor for the purpose of discussing and improving the Work, but
      excluding communication that is conspicuously marked or otherwise
      designated in writing by the copyright owner as "Not a Contribution."

      "Contributor" shall mean Licensor and any individual or Legal Entity
      on behalf of whom a Contribution has been received by Licensor and
      subsequently incorporated within the Work.

   2. Grant of Copyright License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      copyright license to reproduce, prepare Derivative Works of,
      publicly display, publicly perform, sublicense, and distribute the
      Work and such Derivative Works in Source or Object form.

   3. Grant of Patent License. Subject to the terms and conditions of
      this License, each Contributor hereby grants to You a perpetual,
      worldwide, non-exclusive, no-charge, royalty-free, irrevocable
      (except as stated in this section) patent license to make, have made,
      use, offer to sell, sell, import, and otherwise transfer the Work,
      where such license applies only to those patent claims licensable
      by such Contributor that are necessarily infringed by their
      Contribution(s) alone or by combination of their Contribution(s)
      with the Work to which such Contribution(s) was submitted. If You
      institute patent litigation against any entity (including a
      cross-claim or counterclaim in a lawsuit) alleging that the Work
      or a Contribution incorporated within the Work constitutes direct
      or contributory patent infringement, then any patent licenses
      granted to You under this License for that Work shall terminate
      as of the date such litigation is filed.

   4. Redistribution. You may reproduce and distribute copies of the
      Work or Derivative Works thereof in any medium, with or without
      modifications, and in Source or Object form, provided that You
      meet the following conditions:

      (a) You must give any other recipients of the Work or
          Derivative Works a copy of this License; and

      (b) You must cause any modified files to carry prominent notices
          stating that You changed the files; and

      (c) You must retain, in the Source form of any Derivative Works
          that You distribute, all copyright, patent, trademark, and
          attribution notices from the Source form of the Work,
          excluding those notices that do not pertain to any part of
          the Derivative Works; and

      (d) If the Work includes a "NOTICE" text file as part of its
          distribution, then any Derivative Works that You distribute must
          include a readable copy of the attribution notices contained
          within such NOTICE file, excluding those notices that do not
          pertain to any part of the Derivative Works, in at least one
          of the following places: within a NOTICE text file distributed
          as part of the Derivative Works; within the Source form or
          documentation, if provided along with the Derivative Works; or,
          within a display generated by the Derivative Works, if and
          wherever such third-party notices normally appear. The contents
          of the NOTICE file are for informational purposes only and
          do not modify the License. You may add Your own attribution
          notices within Derivative Works that You distribute, alongside
          or as an addendum to the NOTICE text from the Work, provided
          that such additional attribution notices cannot be construed
          as modifying the License.

      You may add Your own copyright statement to Your modifications and
      may provide additional or different license terms and conditions
      for use, reproduction, or distribution of Your modifications, or
      for any such Derivative Works as a whole, provided Your use,
      reproduction, and distribution of the Work otherwise complies with
      the conditions stated in this License.

   5. Submission of Contributions. Unless You explicitly state otherwise,
      any Contribution intentionally submitted for inclusion in the Work
      by You to the Licensor shall be under the terms and conditions of
      this License, without any additional terms or conditions.
      Notwithstanding the above, nothing herein shall supersede or modify
      the terms of any separate license agreement you may have executed
      with Licensor regarding such Contributions.

   6. Trademarks. This License does not grant permission to use the trade
      names, trademarks, service marks, or product names of the Licensor,
      except as required for reasonable and customary use in describing the
      origin of the Work and reproducing the content of the NOTICE file.

   7. Disclaimer of Warranty. Unless required by applicable law or
      agreed to in writing, Licensor provides the Work (and each
      Contributor provides its Contributions) on an "AS IS" BASIS,
      WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
      implied, including, without limitation, any warranties or conditions
      of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A
      PARTICULAR PURPOSE. You are solely responsible for determining the
      appropriateness of using or redistributing the Work and assume any
      risks associated with Your exercise of permissions under this License.

   8. Limitation of Liability. In no event and under no legal theory,
      whether in tort (including negligence), contract, or otherwise,
      unless required by applicable law (such as deliberate and grossly
      negligent acts) or agreed to in writing, shall any Contributor be
      liable to You for damages, including any direct, indirect, special,
      incidental, or consequential damages of any character arising as a
      result of this License or out of the use or inability to use the
      Work (including but not limited to damages for loss of goodwill,
      work stoppage, computer failure or malfunction, or any and all
      other commercial damages or losses), even if such Contributor
      has been advised of the possibility of such damages.

   9. Accepting Warranty or Additional Liability. While redistributing
      the Work or Derivative Works thereof, You may choose to offer,
      and charge a fee for, acceptance of support, warranty, indemnity,
      or other liability obligations and/or rights consistent with this
      License. However, in accepting such obligations, You may act only
      on Your own behalf and on Your sole responsibility, not on behalf
      of any other Contributor, and only if You agree to indemnify,
      defend, and hold each Contributor harmless for any liability
      incurred by, or claims asserted against, such Contributor by reason
      of your accepting any such warranty or additional liability.

   END OF TERMS AND CONDITIONS

   APPENDIX: How to apply the Apache License to your work.

      To apply the Apache License to your work, attach the following
      boilerplate notice, with the fields enclosed by brackets "[]"
      replaced with your own identifying information. (Don't include
      the brackets!)  The text should be enclosed in the appropriate
      comment syntax for the file format. We also recommend that a
      file or class name and description of purpose be included on the
      same "printed page" as the copyright notice for easier
      identification within third-party archives.

   Copyright [yyyy] [name of copyright owner]

   Licensed under the Apache License, Version 2.0 (the "License");
   you may not use this file except in compliance with the License.
   You may obtain a copy of the License at

       http://www.apache.org/licenses/LICENSE-2.0

   Unless required by applicable law or agreed to in writing, software
   distributed under the License is distributed on an "AS IS" BASIS,
   WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
   See the License for the specific language governing permissions and
   limitations under the License.
````

#### BSD 2-Clause "Simplified" License (BSD-2-Clause)

- openh264 0.9.10 (by Ralf Biedert)

These crates ship no licence file; the standard text applies, with the authors above as the copyright holders.

````text
Copyright (c) <year> <owner>

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
````

#### BSD 2-Clause "Simplified" License (BSD-2-Clause)

- openh264-sys2 0.9.10 (by Ralf Biedert)

````text
/*!
 * \copy
 *     Copyright (c)  2008-2013, Cisco Systems
 *     All rights reserved.
 *
 *     Redistribution and use in source and binary forms, with or without
 *     modification, are permitted provided that the following conditions
 *     are met:
 *
 *        * Redistributions of source code must retain the above copyright
 *          notice, this list of conditions and the following disclaimer.
 *
 *        * Redistributions in binary form must reproduce the above copyright
 *          notice, this list of conditions and the following disclaimer in
 *          the documentation and/or other materials provided with the
 *          distribution.
 *
 *     THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
 *     "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
 *     LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
 *     FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
 *     COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
 *     INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
 *     BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
 *     LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 *     CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
 *     LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
 *     ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 *     POSSIBILITY OF SUCH DAMAGE.
 *
 *  read_config.h
 *
 *  Abstract
 *      Class for reading parameter settings in a configure file.
 *
 *  History
 *      08/18/2008 Created
 *
 *****************************************************************************/
#ifndef READ_CONFIG_H__
#define READ_CONFIG_H__

#include <stdlib.h>
#include <string>


class CReadConfig {
 public:
  CReadConfig();
  CReadConfig (const char* pConfigFileName);
  CReadConfig (const std::string& pConfigFileName);
  virtual ~CReadConfig();

  void Openf (const char* strFile);
  long ReadLine (std::string* strVal, const int iValSize = 4);
  const bool EndOfFile();
  const int GetLines();
  const bool ExistFile();
  const std::string& GetFileName();

 private:
  FILE*             m_pCfgFile;
  std::string       m_strCfgFileName;
  unsigned int      m_iLines;
};

#endif // READ_CONFIG_H__
````

#### BSD 2-Clause "Simplified" License (BSD-2-Clause)

- openh264-sys2 0.9.10 (by Ralf Biedert)

````text
/*!
 * \copy
 *     Copyright (c)  2009-2013, Cisco Systems
 *     All rights reserved.
 *
 *     Redistribution and use in source and binary forms, with or without
 *     modification, are permitted provided that the following conditions
 *     are met:
 *
 *        * Redistributions of source code must retain the above copyright
 *          notice, this list of conditions and the following disclaimer.
 *
 *        * Redistributions in binary form must reproduce the above copyright
 *          notice, this list of conditions and the following disclaimer in
 *          the documentation and/or other materials provided with the
 *          distribution.
 *
 *     THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
 *     "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
 *     LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
 *     FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
 *     COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
 *     INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
 *     BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
 *     LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 *     CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
 *     LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
 *     ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 *     POSSIBILITY OF SUCH DAMAGE.
 *
 *
 *  \file   manage_dec_ref.h
 *
 *  Abstract
 *      Interface for managing reference picture
 *
 *  History
 *      08/14/2009 Created
 *
 *****************************************************************************/
#ifndef WELS_MANAGE_DEC_REF_H__
#define WELS_MANAGE_DEC_REF_H__


#include "typedefs.h"
#include "decoder_context.h"

namespace WelsDec {

void  WelsResetRefPic (PWelsDecoderContext pCtx);
void  WelsResetRefPicWithoutUnRef (PWelsDecoderContext pCtx);
void  WelsReleaseDroppedRefs (PPicBuff pPicBuf, PRefPic pDst, PRefPic pSrc);
int32_t WelsInitRefList (PWelsDecoderContext pCtx, int32_t iPoc);
int32_t WelsInitBSliceRefList (PWelsDecoderContext pCtx, int32_t iPoc);
int32_t WelsReorderRefList (PWelsDecoderContext pCtx);
int32_t WelsReorderRefList2 (PWelsDecoderContext pCtx);
int32_t WelsMarkAsRef (PWelsDecoderContext pCtx, PPicture pLastDec = NULL);

} // namespace WelsDec

#endif//WELS_MANAGE_DEC_REF_H__
````

#### BSD 2-Clause "Simplified" License (BSD-2-Clause)

- openh264-sys2 0.9.10 (by Ralf Biedert)

````text
/*!
 * \copy
 *     Copyright (c)  2009-2015, Cisco Systems
 *     All rights reserved.
 *
 *     Redistribution and use in source and binary forms, with or without
 *     modification, are permitted provided that the following conditions
 *     are met:
 *
 *        * Redistributions of source code must retain the above copyright
 *          notice, this list of conditions and the following disclaimer.
 *
 *        * Redistributions in binary form must reproduce the above copyright
 *          notice, this list of conditions and the following disclaimer in
 *          the documentation and/or other materials provided with the
 *          distribution.
 *
 *     THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
 *     "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
 *     LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
 *     FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
 *     COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
 *     INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
 *     BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
 *     LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 *     CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
 *     LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
 *     ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 *     POSSIBILITY OF SUCH DAMAGE.
 *
 *
 * \file    WelsLock.h
 *
 * \brief   class wrapping for locks
 *
 * \date    5/09/2012 Created
 *
 *************************************************************************************
 */

#ifndef _WELS_LOCK_H_
#define _WELS_LOCK_H_

#include "macros.h"
#include "typedefs.h"
#include "WelsThreadLib.h"

namespace WelsCommon {

class CWelsLock {
  DISALLOW_COPY_AND_ASSIGN (CWelsLock);
 public:
  CWelsLock() {
    WelsMutexInit (&m_cMutex);
  }

  virtual ~CWelsLock() {
    WelsMutexDestroy (&m_cMutex);
  }

  WELS_THREAD_ERROR_CODE  Lock() {
    return WelsMutexLock (&m_cMutex);
  }

  WELS_THREAD_ERROR_CODE Unlock() {
    return WelsMutexUnlock (&m_cMutex);
  }

 private:
  WELS_MUTEX   m_cMutex;
};

class CWelsAutoLock {
  DISALLOW_COPY_AND_ASSIGN (CWelsAutoLock);
 public:
  CWelsAutoLock (CWelsLock& cLock) : m_cLock (cLock) {
    m_cLock.Lock();
  }

  virtual ~CWelsAutoLock() {
    m_cLock.Unlock();
  }

 private:
  CWelsLock&    m_cLock;
};

}

#endif
````

#### BSD 2-Clause "Simplified" License (BSD-2-Clause)

- openh264-sys2 0.9.10 (by Ralf Biedert)

````text
/*!
 * \copy
 *     Copyright (c)  2009-2015, Cisco Systems
 *     All rights reserved.
 *
 *     Redistribution and use in source and binary forms, with or without
 *     modification, are permitted provided that the following conditions
 *     are met:
 *
 *        * Redistributions of source code must retain the above copyright
 *          notice, this list of conditions and the following disclaimer.
 *
 *        * Redistributions in binary form must reproduce the above copyright
 *          notice, this list of conditions and the following disclaimer in
 *          the documentation and/or other materials provided with the
 *          distribution.
 *
 *     THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
 *     "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
 *     LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
 *     FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
 *     COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
 *     INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
 *     BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
 *     LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 *     CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
 *     LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
 *     ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 *     POSSIBILITY OF SUCH DAMAGE.
 *
 *
 * \file    WelsTask.h
 *
 * \brief   Interfaces introduced in thread pool
 *
 * \date    5/09/2012 Created
 *
 *************************************************************************************
 */

#ifndef _WELS_TASK_H_
#define _WELS_TASK_H_

#include "codec_def.h"

namespace WelsCommon {

class IWelsTaskSink {
 public:
  virtual int OnTaskExecuted() = 0;
  virtual int OnTaskCancelled() = 0;
};

class IWelsTask {
 public:
  IWelsTask (IWelsTaskSink* pSink) {
    m_pSink = pSink;
  };
  virtual ~IWelsTask() { }

  virtual int Execute() = 0;

  IWelsTaskSink* GetSink() {
    return m_pSink;
  };

 protected:
  IWelsTaskSink*   m_pSink;
};

}

#endif
````

#### BSD 2-Clause "Simplified" License (BSD-2-Clause)

- openh264-sys2 0.9.10 (by Ralf Biedert)

````text
/*!
 * \copy
 *     Copyright (c)  2009-2015, Cisco Systems
 *     All rights reserved.
 *
 *     Redistribution and use in source and binary forms, with or without
 *     modification, are permitted provided that the following conditions
 *     are met:
 *
 *        * Redistributions of source code must retain the above copyright
 *          notice, this list of conditions and the following disclaimer.
 *
 *        * Redistributions in binary form must reproduce the above copyright
 *          notice, this list of conditions and the following disclaimer in
 *          the documentation and/or other materials provided with the
 *          distribution.
 *
 *     THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
 *     "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
 *     LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
 *     FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
 *     COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
 *     INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
 *     BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
 *     LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 *     CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
 *     LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
 *     ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 *     POSSIBILITY OF SUCH DAMAGE.
 *
 *
 * \file    WelsTaskThread.cpp
 *
 * \brief   functions for TaskThread
 *
 * \date    5/09/2012 Created
 *
 *************************************************************************************
 */
#include "WelsTaskThread.h"

namespace WelsCommon {

CWelsTaskThread::CWelsTaskThread (IWelsTaskThreadSink* pSink) : m_pSink (pSink) {
  WelsThreadSetName ("CWelsTaskThread");

  m_uiID = (uintptr_t) (this);
  m_pTask = NULL;
}


CWelsTaskThread::~CWelsTaskThread() {
}

void CWelsTaskThread::ExecuteTask() {
  CWelsAutoLock cLock (m_cLockTask);
  if (m_pSink) {
    m_pSink->OnTaskStart (this, m_pTask);
  }

  if (m_pTask) {
    m_pTask->Execute();
  }

  if (m_pSink) {
    m_pSink->OnTaskStop (this, m_pTask);
  }

  m_pTask = NULL;
}

WELS_THREAD_ERROR_CODE CWelsTaskThread::SetTask (WelsCommon::IWelsTask* pTask) {
  CWelsAutoLock cLock (m_cLockTask);

  if (!GetRunning()) {
    return WELS_THREAD_ERROR_GENERAL;
  }
  WelsMutexLock(&m_hMutex);
  m_pTask = pTask;
  WelsMutexUnlock(&m_hMutex);
  SignalThread();

  return WELS_THREAD_ERROR_OK;
}


}
````

#### BSD 2-Clause "Simplified" License (BSD-2-Clause)

- openh264-sys2 0.9.10 (by Ralf Biedert)

````text
/*!
 * \copy
 *     Copyright (c)  2009-2015, Cisco Systems
 *     All rights reserved.
 *
 *     Redistribution and use in source and binary forms, with or without
 *     modification, are permitted provided that the following conditions
 *     are met:
 *
 *        * Redistributions of source code must retain the above copyright
 *          notice, this list of conditions and the following disclaimer.
 *
 *        * Redistributions in binary form must reproduce the above copyright
 *          notice, this list of conditions and the following disclaimer in
 *          the documentation and/or other materials provided with the
 *          distribution.
 *
 *     THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
 *     "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
 *     LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
 *     FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
 *     COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
 *     INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
 *     BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
 *     LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 *     CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
 *     LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
 *     ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 *     POSSIBILITY OF SUCH DAMAGE.
 *
 *
 * \file    wels_task_base.cpp
 *
 * \brief   function for base task
 *
 * \date    5/09/2012 Created
 *
 *************************************************************************************
 */
#include "wels_task_base.h"

namespace WelsEnc {


CWelsBaseTask::~CWelsBaseTask() {
}


}
````

#### BSD 2-Clause "Simplified" License (BSD-2-Clause)

- openh264-sys2 0.9.10 (by Ralf Biedert)

````text
/*!
 * \copy
 *     Copyright (c)  2009-2015, Cisco Systems
 *     All rights reserved.
 *
 *     Redistribution and use in source and binary forms, with or without
 *     modification, are permitted provided that the following conditions
 *     are met:
 *
 *        * Redistributions of source code must retain the above copyright
 *          notice, this list of conditions and the following disclaimer.
 *
 *        * Redistributions in binary form must reproduce the above copyright
 *          notice, this list of conditions and the following disclaimer in
 *          the documentation and/or other materials provided with the
 *          distribution.
 *
 *     THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
 *     "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
 *     LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
 *     FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
 *     COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
 *     INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
 *     BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
 *     LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 *     CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
 *     LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
 *     ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 *     POSSIBILITY OF SUCH DAMAGE.
 *
 *
 * \file    wels_task_base.h
 *
 * \brief   interface for base task
 *
 * \date    5/09/2012 Created
 *
 *************************************************************************************
 */



#ifndef  _WELS_BASE_TASK_H_
#define  _WELS_BASE_TASK_H_

#include "typedefs.h"
#include "WelsTask.h"

namespace WelsEnc {

class CWelsBaseTask : public WelsCommon::IWelsTask {
 public:
  enum ETaskType {
    WELS_ENC_TASK_ENCODING = 0,
    WELS_ENC_TASK_ENCODE_FIXED_SLICE = WELS_ENC_TASK_ENCODING,
    WELS_ENC_TASK_ENCODE_SLICE_LOADBALANCING = WELS_ENC_TASK_ENCODING,
    WELS_ENC_TASK_ENCODE_SLICE_SIZECONSTRAINED = WELS_ENC_TASK_ENCODING,
    WELS_ENC_TASK_UPDATEMBMAP = 1,
    WELS_ENC_TASK_PREPROCESS = 2,
    WELS_ENC_TASK_ALL = 3,
  };

  CWelsBaseTask (WelsCommon::IWelsTaskSink* pSink): IWelsTask (pSink) {};
  virtual ~CWelsBaseTask();

  virtual uint32_t GetTaskType() const = 0;

 private:

};

}


#endif
````

#### BSD 2-Clause "Simplified" License (BSD-2-Clause)

- openh264-sys2 0.9.10 (by Ralf Biedert)

````text
/*!
 * \copy
 *     Copyright (c)  2011-2013, Cisco Systems
 *     All rights reserved.
 *
 *     Redistribution and use in source and binary forms, with or without
 *     modification, are permitted provided that the following conditions
 *     are met:
 *
 *        * Redistributions of source code must retain the above copyright
 *          notice, this list of conditions and the following disclaimer.
 *
 *        * Redistributions in binary form must reproduce the above copyright
 *          notice, this list of conditions and the following disclaimer in
 *          the documentation and/or other materials provided with the
 *          distribution.
 *
 *     THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
 *     "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
 *     LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
 *     FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
 *     COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
 *     INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
 *     BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
 *     LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 *     CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
 *     LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
 *     ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 *     POSSIBILITY OF SUCH DAMAGE.
 *
 * \file        :  typedef.h
 *
 * \brief       :  basic type definition
 *
 * \date        :  2011/01/04
 *
 * \description :  1. Define basic type with platform-independent;
 *                 2. Define specific namespace to avoid name pollution;
 *                 3. C++ ONLY;
 *
 *************************************************************************************
 */

#ifndef WELSVP_TYPEDEF_H
#define WELSVP_TYPEDEF_H

#define WELSVP_EXTERN_C_BEGIN       extern "C" {
#define WELSVP_EXTERN_C_END         }

#define WELSVP_NAMESPACE_BEGIN      namespace WelsVP {
#define WELSVP_NAMESPACE_END        }

// Get the stdint type definitions from typedefs.h in the common lib
#include "typedefs.h"

#endif
````

#### BSD 2-Clause "Simplified" License (BSD-2-Clause)

- openh264-sys2 0.9.10 (by Ralf Biedert)

````text
/*!
 * \copy
 *     Copyright (c)  2013, Cisco Systems
 *     All rights reserved.
 *
 *     Redistribution and use in source and binary forms, with or without
 *     modification, are permitted provided that the following conditions
 *     are met:
 *
 *        * Redistributions of source code must retain the above copyright
 *          notice, this list of conditions and the following disclaimer.
 *
 *        * Redistributions in binary form must reproduce the above copyright
 *          notice, this list of conditions and the following disclaimer in
 *          the documentation and/or other materials provided with the
 *          distribution.
 *
 *     THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
 *     "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
 *     LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
 *     FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
 *     COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
 *     INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
 *     BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
 *     LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 *     CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
 *     LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
 *     ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 *     POSSIBILITY OF SUCH DAMAGE.
 *
 */

#ifdef HAVE_NEON

.syntax unified

#ifdef __APPLE__

.text

.macro WELS_ASM_FUNC_BEGIN
.align 2
.arm
.globl _$0
_$0:
.endm

.macro WELS_ASM_FUNC_END
mov pc, lr
.endm
#else

#ifdef __ELF__
.section .note.GNU-stack,"",%progbits // Mark stack as non-executable
#endif
.text
#ifdef __ELF__
.arch armv7-a
.fpu neon
#endif

.macro WELS_ASM_FUNC_BEGIN funcName
.align 2
.arm
.global \funcName
#ifdef __ELF__
.type \funcName, %function
#endif
#ifndef __clang__
.func \funcName
#endif
\funcName:
.endm

.macro WELS_ASM_FUNC_END
mov pc, lr
#ifndef __clang__
.endfunc
#endif
.endm
#endif

#endif
````

#### BSD 2-Clause "Simplified" License (BSD-2-Clause)

- openh264-sys2 0.9.10 (by Ralf Biedert)

````text
/*!
 * \copy
 *     Copyright (c)  2013, Cisco Systems
 *     All rights reserved.
 *
 *     Redistribution and use in source and binary forms, with or without
 *     modification, are permitted provided that the following conditions
 *     are met:
 *
 *        * Redistributions of source code must retain the above copyright
 *          notice, this list of conditions and the following disclaimer.
 *
 *        * Redistributions in binary form must reproduce the above copyright
 *          notice, this list of conditions and the following disclaimer in
 *          the documentation and/or other materials provided with the
 *          distribution.
 *
 *     THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
 *     "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
 *     LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
 *     FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
 *     COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
 *     INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
 *     BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
 *     LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 *     CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
 *     LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
 *     ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 *     POSSIBILITY OF SUCH DAMAGE.
 *
 */

#ifdef HAVE_NEON
#include "arm_arch_common_macro.S"


WELS_ASM_FUNC_BEGIN WelsSetMemZero_neon
    veor q0, q0
    cmp r1, #32
    beq mem_zero_32_neon_start
    blt mem_zero_24_neon_start

mem_zero_loop:
    subs r1, r1, #64
    vst1.64 {q0}, [r0]!
    vst1.64 {q0}, [r0]!
    vst1.64 {q0}, [r0]!
    vst1.64 {q0}, [r0]!
    bne mem_zero_loop
    bx lr

mem_zero_32_neon_start:
    vst1.64 {q0}, [r0]!
    vst1.64 {q0}, [r0]!
    bx lr

mem_zero_24_neon_start:
    vst1.64 {q0}, [r0]!
    vst1.64 {d0}, [r0]!
WELS_ASM_FUNC_END

#endif
````

#### BSD 2-Clause "Simplified" License (BSD-2-Clause)

- openh264-sys2 0.9.10 (by Ralf Biedert)

````text
/*!
 * \copy
 *     Copyright (c)  2013, Cisco Systems
 *     All rights reserved.
 *
 *     Redistribution and use in source and binary forms, with or without
 *     modification, are permitted provided that the following conditions
 *     are met:
 *
 *        * Redistributions of source code must retain the above copyright
 *          notice, this list of conditions and the following disclaimer.
 *
 *        * Redistributions in binary form must reproduce the above copyright
 *          notice, this list of conditions and the following disclaimer in
 *          the documentation and/or other materials provided with the
 *          distribution.
 *
 *     THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
 *     "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
 *     LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
 *     FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
 *     COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
 *     INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
 *     BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
 *     LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 *     CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
 *     LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
 *     ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 *     POSSIBILITY OF SUCH DAMAGE.
 *
 */

#ifndef WELS_CODEC_TRACE
#define WELS_CODEC_TRACE

#include <stdarg.h>
#include "typedefs.h"
#include "utils.h"
#include "codec_app_def.h"
#include "codec_api.h"

class welsCodecTrace {
 public:
  welsCodecTrace();
  ~welsCodecTrace();

  void SetCodecInstance (void* pCodecInstance);
  void SetTraceLevel (const int32_t kiLevel);
  void SetTraceCallback (WelsTraceCallback func);
  void SetTraceCallbackContext (void* pCtx);

 private:
  static void StaticCodecTrace (void* pCtx, const int32_t kiLevel, const char* kpStrFormat, va_list vl);
  void CodecTrace (const int32_t kiLevel, const char* kpStrFormat, va_list vl);

  int32_t       m_iTraceLevel;
  WelsTraceCallback m_fpTrace;
  void*         m_pTraceCtx;
 public:

  SLogContext m_sLogCtx;
};

#endif //WELS_CODEC_TRACE
````

#### BSD 2-Clause "Simplified" License (BSD-2-Clause)

- openh264-sys2 0.9.10 (by Ralf Biedert)

````text
/*!
 * \copy
 *     Copyright (c)  2013, Cisco Systems
 *     All rights reserved.
 *
 *     Redistribution and use in source and binary forms, with or without
 *     modification, are permitted provided that the following conditions
 *     are met:
 *
 *        * Redistributions of source code must retain the above copyright
 *          notice, this list of conditions and the following disclaimer.
 *
 *        * Redistributions in binary form must reproduce the above copyright
 *          notice, this list of conditions and the following disclaimer in
 *          the documentation and/or other materials provided with the
 *          distribution.
 *
 *     THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
 *     "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
 *     LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
 *     FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
 *     COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
 *     INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
 *     BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
 *     LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 *     CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
 *     LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
 *     ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 *     POSSIBILITY OF SUCH DAMAGE.
 *
 */

#include "SceneChangeDetection.h"
#include "cpu.h"

WELSVP_NAMESPACE_BEGIN

IStrategy* BuildSceneChangeDetection (EMethods eMethod, int32_t iCpuFlag) {
  switch (eMethod) {
  case METHOD_SCENE_CHANGE_DETECTION_VIDEO:
    return new CSceneChangeDetection<CSceneChangeDetectorVideo> (eMethod, iCpuFlag);
    break;
  case METHOD_SCENE_CHANGE_DETECTION_SCREEN:
    return new CSceneChangeDetection<CSceneChangeDetectorScreen> (eMethod, iCpuFlag);
    break;
  default:
    // not support yet
    return NULL;
  }
}

WELSVP_NAMESPACE_END
````

#### BSD 2-Clause "Simplified" License (BSD-2-Clause)

- openh264-sys2 0.9.10 (by Ralf Biedert)

````text
/*!
 * \copy
 *     Copyright (c)  2013, Cisco Systems
 *     All rights reserved.
 *
 *     Redistribution and use in source and binary forms, with or without
 *     modification, are permitted provided that the following conditions
 *     are met:
 *
 *        * Redistributions of source code must retain the above copyright
 *          notice, this list of conditions and the following disclaimer.
 *
 *        * Redistributions in binary form must reproduce the above copyright
 *          notice, this list of conditions and the following disclaimer in
 *          the documentation and/or other materials provided with the
 *          distribution.
 *
 *     THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
 *     "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
 *     LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
 *     FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
 *     COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
 *     INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
 *     BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
 *     LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 *     CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
 *     LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
 *     ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 *     POSSIBILITY OF SUCH DAMAGE.
 *
 */

#include "arm_aarch64_common.h"

#ifdef __APPLE__

.text

.macro WELS_ASM_AARCH64_FUNC_BEGIN
.align 2
.globl _$0
_$0:
.endm

.macro WELS_ASM_AARCH64_FUNC_END
ret
.endm
#else

#ifdef __ELF__
.section .note.GNU-stack,"",%progbits // Mark stack as non-executable
#endif
.text

.macro WELS_ASM_AARCH64_FUNC_BEGIN funcName
.align 2
.global \funcName
#ifdef __ELF__
.type \funcName, %function
#endif
#ifndef __clang__
.func \funcName
#endif
\funcName:
    BTI_C
.endm

.macro WELS_ASM_AARCH64_FUNC_END
ret
#ifndef __clang__
.endfunc
#endif
.endm

#endif

.macro SIGN_EXTENSION arg0, arg1
  sxtw \arg0, \arg1
.endm
````

#### BSD 2-Clause "Simplified" License (BSD-2-Clause)

- openh264-sys2 0.9.10 (by Ralf Biedert)

````text
/*!
 * \copy
 *     Copyright (c)  2013, Cisco Systems
 *     All rights reserved.
 *
 *     Redistribution and use in source and binary forms, with or without
 *     modification, are permitted provided that the following conditions
 *     are met:
 *
 *        * Redistributions of source code must retain the above copyright
 *          notice, this list of conditions and the following disclaimer.
 *
 *        * Redistributions in binary form must reproduce the above copyright
 *          notice, this list of conditions and the following disclaimer in
 *          the documentation and/or other materials provided with the
 *          distribution.
 *
 *     THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
 *     "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
 *     LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
 *     FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
 *     COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
 *     INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
 *     BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
 *     LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 *     CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
 *     LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
 *     ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 *     POSSIBILITY OF SUCH DAMAGE.
 *
 */

#include <windows.h>

/////////////////////////////////////////////////////////////////////////////
// DLL Entry Point

BOOL WINAPI DllEntryPoint (HINSTANCE hInstance, DWORD dwReason, LPVOID lpReserved) {
  if (DLL_PROCESS_ATTACH == dwReason) {
    DisableThreadLibraryCalls (hInstance);
  }
  return TRUE;
}
````

#### BSD 2-Clause "Simplified" License (BSD-2-Clause)

- openh264-sys2 0.9.10 (by Ralf Biedert)

````text
/*!
 * \copy
 *     Copyright (c)  2013, Cisco Systems
 *     All rights reserved.
 *
 *     Redistribution and use in source and binary forms, with or without
 *     modification, are permitted provided that the following conditions
 *     are met:
 *
 *        * Redistributions of source code must retain the above copyright
 *          notice, this list of conditions and the following disclaimer.
 *
 *        * Redistributions in binary form must reproduce the above copyright
 *          notice, this list of conditions and the following disclaimer in
 *          the documentation and/or other materials provided with the
 *          distribution.
 *
 *     THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
 *     "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
 *     LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
 *     FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
 *     COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
 *     INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
 *     BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
 *     LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
 *     CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
 *     LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
 *     ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 *     POSSIBILITY OF SUCH DAMAGE.
 *
 */

//nal_prefix.h  -       definitions for NAL Unit Header(/Ext) and PrefixNALUnit
#ifndef WELS_NAL_UNIT_PREFIX_H__
#define WELS_NAL_UNIT_PREFIX_H__

#include "typedefs.h"
#include "wels_common_basis.h"
#include "slice.h"

namespace WelsDec {

///////////////////////////////////NAL Unit prefix/headers///////////////////////////////////

/* Prefix NAL Unix syntax, refer to Page 392 in JVT X201wcm */
typedef struct TagPrefixNalUnit {
  SRefBasePicMarking sRefPicBaseMarking;
  bool               bStoreRefBasePicFlag;
  bool               bPrefixNalUnitAdditionalExtFlag;
  bool               bPrefixNalUnitExtFlag;
  bool               bPrefixNalCorrectFlag;
} SPrefixNalUnit, *PPrefixNalUnit;

} // namespace WelsDec

#endif//WELS_NAL_UNIT_PREFIX_H__
````

#### BSD 2-Clause "Simplified" License (BSD-2-Clause)

- openh264-sys2 0.9.10 (by Ralf Biedert)

````text
;*!
;* \copy
;*     Copyright (c)  2009-2013, Cisco Systems
;*     All rights reserved.
;*
;*     Redistribution and use in source and binary forms, with or without
;*     modification, are permitted provided that the following conditions
;*     are met:
;*
;*        ?Redistributions of source code must retain the above copyright
;*          notice, this list of conditions and the following disclaimer.
;*
;*        ?Redistributions in binary form must reproduce the above copyright
;*          notice, this list of conditions and the following disclaimer in
;*          the documentation and/or other materials provided with the
;*          distribution.
;*
;*     THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
;*     "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
;*     LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
;*     FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
;*     COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
;*     INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
;*     BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
;*     LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
;*     CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
;*     LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
;*     ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
;*     POSSIBILITY OF SUCH DAMAGE.
;*
;*
;*  dct.asm
;*
;*  Abstract
;*      WelsDctFourT4_sse2
;*
;*  History
;*      8/4/2009 Created
;*
;*
;*************************************************************************/

%include "asm_inc.asm"

SECTION .text

;void WelsBlockZero16x16_sse2(int16_t * block, int32_t stride);
WELS_EXTERN WelsBlockZero16x16_sse2
    %assign  push_num 0
    LOAD_2_PARA
    SIGN_EXTENSION r1, r1d
    shl     r1, 1
    pxor    xmm0, xmm0
%rep 16
    movdqa  [r0], xmm0
    movdqa  [r0+16], xmm0
    add     r0, r1
%endrep
    ret

;void WelsBlockZero8x8_sse2(int16_t * block, int32_t stride);
WELS_EXTERN WelsBlockZero8x8_sse2
    %assign  push_num 0
    LOAD_2_PARA
    SIGN_EXTENSION r1, r1d
    shl     r1, 1
    pxor    xmm0, xmm0
%rep 8
    movdqa  [r0], xmm0
    add     r0, r1
%endrep
    ret
````

#### BSD 2-Clause "Simplified" License (BSD-2-Clause)

- openh264-sys2 0.9.10 (by Ralf Biedert)

````text
;*!
;* \copy
;*     Copyright (c)  2011-2013, Cisco Systems
;*     All rights reserved.
;*
;*     Redistribution and use in source and binary forms, with or without
;*     modification, are permitted provided that the following conditions
;*     are met:
;*
;*        * Redistributions of source code must retain the above copyright
;*          notice, this list of conditions and the following disclaimer.
;*
;*        * Redistributions in binary form must reproduce the above copyright
;*          notice, this list of conditions and the following disclaimer in
;*          the documentation and/or other materials provided with the
;*          distribution.
;*
;*     THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
;*     "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
;*     LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS
;*     FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE
;*     COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
;*     INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
;*     BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
;*     LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
;*     CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
;*     LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
;*     ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
;*     POSSIBILITY OF SUCH DAMAGE.
;*
;*

LIBRARY         welsvp.dll
EXPORTS
                WelsCreateVpInterface
                WelsDestroyVpInterface
````

#### BSD 2-Clause "Simplified" License (BSD-2-Clause)

- openh264-sys2 0.9.10 (by Ralf Biedert)

````text
Copyright (c) 2013, Cisco Systems
All rights reserved.

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright notice, this
  list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright notice, this
  list of conditions and the following disclaimer in the documentation and/or
  other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
````

#### BSD 3-Clause "New" or "Revised" License (BSD-3-Clause)

- encoding_rs 0.8.44 (by Henri Sivonen)

````text
// Copyright © WHATWG (Apple, Google, Mozilla, Microsoft).
//
// Redistribution and use in source and binary forms, with or without
// modification, are permitted provided that the following conditions are met:
//
// 1. Redistributions of source code must retain the above copyright notice, this
//    list of conditions and the following disclaimer.
//
// 2. Redistributions in binary form must reproduce the above copyright notice,
//    this list of conditions and the following disclaimer in the documentation
//    and/or other materials provided with the distribution.
//
// 3. Neither the name of the copyright holder nor the names of its
//    contributors may be used to endorse or promote products derived from
//    this software without specific prior written permission.
//
// THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
// AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
// IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
// DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
// FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
// DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
// SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
// CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
// OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
// OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

/// The PUA code points special-cased in the GB18030 encoder.
pub(crate) static GB18030_2022_OVERRIDE_PUA: [u16; 18] = [
    0xE78D, 0xE78E, 0xE78F, 0xE790, 0xE791, 0xE792, 0xE793, 0xE794, 0xE795, 0xE796, 0xE81E, 0xE826,
    0xE82B, 0xE82C, 0xE832, 0xE843, 0xE854, 0xE864,
];

/// The bytes corresponding to the PUA code points special-cased in the GB18030 encoder.
pub(crate) static GB18030_2022_OVERRIDE_BYTES: [[u8; 2]; 18] = [
    [0xA6, 0xD9],
    [0xA6, 0xDA],
    [0xA6, 0xDB],
    [0xA6, 0xDC],
    [0xA6, 0xDD],
    [0xA6, 0xDE],
    [0xA6, 0xDF],
    [0xA6, 0xEC],
    [0xA6, 0xED],
    [0xA6, 0xF3],
    [0xFE, 0x59],
    [0xFE, 0x61],
    [0xFE, 0x66],
    [0xFE, 0x67],
    [0xFE, 0x6D],
    [0xFE, 0x7E],
    [0xFE, 0x90],
    [0xFE, 0xA0],
];
````

#### BSD 3-Clause "New" or "Revised" License (BSD-3-Clause)

- encoding_rs 0.8.44 (by Henri Sivonen)

````text
Copyright © WHATWG (Apple, Google, Mozilla, Microsoft).

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its
   contributors may be used to endorse or promote products derived from
   this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
````

#### BSD 3-Clause "New" or "Revised" License (BSD-3-Clause)

- opusic-sys 0.7.7 (by Douman)

````text
/***********************************************************************
Copyright (C) 2013 Xiph.Org Foundation and contributors
Copyright (c) 2013       Parrot
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
- Redistributions of source code must retain the above copyright notice,
this list of conditions and the following disclaimer.
- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.
- Neither the name of Internet Society, IETF or IETF Trust, nor the
names of specific contributors, may be used to endorse or promote
products derived from this software without specific prior written
permission.
THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
***********************************************************************/

#ifndef SILK_SIGPROC_FIX_ARMv4_H
#define SILK_SIGPROC_FIX_ARMv4_H

#undef silk_MLA
static OPUS_INLINE opus_int32 silk_MLA_armv4(opus_int32 a, opus_int32 b,
 opus_int32 c)
{
  opus_int32 res;
  __asm__(
      "#silk_MLA\n\t"
      "mla %0, %1, %2, %3\n\t"
      : "=&r"(res)
      : "r"(b), "r"(c), "r"(a)
  );
  return res;
}
#define silk_MLA(a, b, c) (silk_MLA_armv4(a, b, c))

#endif
````

#### BSD 3-Clause "New" or "Revised" License (BSD-3-Clause)

- opusic-sys 0.7.7 (by Douman)

````text
/***********************************************************************
Copyright (C) 2015 Vidyo
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
- Redistributions of source code must retain the above copyright notice,
this list of conditions and the following disclaimer.
- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.
- Neither the name of Internet Society, IETF or IETF Trust, nor the
names of specific contributors, may be used to endorse or promote
products derived from this software without specific prior written
permission.
THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
***********************************************************************/

#ifndef SILK_MACROS_ARM64_H
#define SILK_MACROS_ARM64_H

#include <arm_neon.h>

#undef silk_ADD_SAT32
#define silk_ADD_SAT32(a, b) (vqadds_s32((a), (b)))

#undef silk_SUB_SAT32
#define silk_SUB_SAT32(a, b) (vqsubs_s32((a), (b)))

#endif /* SILK_MACROS_ARM64_H */
````

#### BSD 3-Clause "New" or "Revised" License (BSD-3-Clause)

- opusic-sys 0.7.7 (by Douman)

````text
/***********************************************************************
Copyright (c) 2006-2011, Skype Limited. All rights reserved.
Copyright (c) 2013       Parrot
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
- Redistributions of source code must retain the above copyright notice,
this list of conditions and the following disclaimer.
- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.
- Neither the name of Internet Society, IETF or IETF Trust, nor the
names of specific contributors, may be used to endorse or promote
products derived from this software without specific prior written
permission.
THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
***********************************************************************/

#ifndef SILK_SIGPROC_FIX_ARMv5E_H
#define SILK_SIGPROC_FIX_ARMv5E_H

#undef silk_SMULTT
static OPUS_INLINE opus_int32 silk_SMULTT_armv5e(opus_int32 a, opus_int32 b)
{
  opus_int32 res;
  __asm__(
      "#silk_SMULTT\n\t"
      "smultt %0, %1, %2\n\t"
      : "=r"(res)
      : "%r"(a), "r"(b)
  );
  return res;
}
#define silk_SMULTT(a, b) (silk_SMULTT_armv5e(a, b))

#undef silk_SMLATT
static OPUS_INLINE opus_int32 silk_SMLATT_armv5e(opus_int32 a, opus_int32 b,
 opus_int32 c)
{
  opus_int32 res;
  __asm__(
      "#silk_SMLATT\n\t"
      "smlatt %0, %1, %2, %3\n\t"
      : "=r"(res)
      : "%r"(b), "r"(c), "r"(a)
  );
  return res;
}
#define silk_SMLATT(a, b, c) (silk_SMLATT_armv5e(a, b, c))

#endif
````

#### BSD 3-Clause "New" or "Revised" License (BSD-3-Clause)

- opusic-sys 0.7.7 (by Douman)

````text
/***********************************************************************
Copyright (c) 2006-2011, Skype Limited. All rights reserved.
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
- Redistributions of source code must retain the above copyright notice,
this list of conditions and the following disclaimer.
- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.
- Neither the name of Internet Society, IETF or IETF Trust, nor the
names of specific contributors, may be used to endorse or promote
products derived from this software without specific prior written
permission.
THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
***********************************************************************/

#ifdef HAVE_CONFIG_H
#include "config.h"
#endif

#include "SigProc_FIX.h"

opus_int32 silk_inner_prod_aligned_scale(
    const opus_int16 *const     inVec1,             /*    I input vector 1                                              */
    const opus_int16 *const     inVec2,             /*    I input vector 2                                              */
    const opus_int              scale,              /*    I number of bits to shift                                     */
    const opus_int              len                 /*    I vector lengths                                              */
)
{
    opus_int   i;
    opus_int32 sum = 0;
    for( i = 0; i < len; i++ ) {
        sum = silk_ADD_RSHIFT32( sum, silk_SMULBB( inVec1[ i ], inVec2[ i ] ), scale );
    }
    return sum;
}
````

#### BSD 3-Clause "New" or "Revised" License (BSD-3-Clause)

- opusic-sys 0.7.7 (by Douman)

````text
/***********************************************************************
Copyright (c) 2006-2011, Skype Limited. All rights reserved.
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
- Redistributions of source code must retain the above copyright notice,
this list of conditions and the following disclaimer.
- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.
- Neither the name of Internet Society, IETF or IETF Trust, nor the
names of specific contributors, may be used to endorse or promote
products derived from this software without specific prior written
permission.
THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
***********************************************************************/

#ifdef HAVE_CONFIG_H
#include "config.h"
#endif

#include "SigProc_FIX.h"
#include "celt_lpc.h"

/* Compute autocorrelation */
void silk_autocorr(
    opus_int32                  *results,           /* O    Result (length correlationCount)                            */
    opus_int                    *scale,             /* O    Scaling of the correlation vector                           */
    const opus_int16            *inputData,         /* I    Input data to correlate                                     */
    const opus_int              inputDataSize,      /* I    Length of input                                             */
    const opus_int              correlationCount,   /* I    Number of correlation taps to compute                       */
    int                         arch                /* I    Run-time architecture                                       */
)
{
    opus_int   corrCount;
    corrCount = silk_min_int( inputDataSize, correlationCount );
    *scale = _celt_autocorr(inputData, results, NULL, 0, corrCount-1, inputDataSize, arch);
}
````

#### BSD 3-Clause "New" or "Revised" License (BSD-3-Clause)

- opusic-sys 0.7.7 (by Douman)

````text
/***********************************************************************
Copyright (c) 2006-2011, Skype Limited. All rights reserved.
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
- Redistributions of source code must retain the above copyright notice,
this list of conditions and the following disclaimer.
- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.
- Neither the name of Internet Society, IETF or IETF Trust, nor the
names of specific contributors, may be used to endorse or promote
products derived from this software without specific prior written
permission.
THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
***********************************************************************/

#ifdef HAVE_CONFIG_H
#include "config.h"
#endif

#include "SigProc_FIX.h"
/* Approximation of 128 * log2() (very close inverse of silk_log2lin()) */
/* Convert input to a log scale    */
opus_int32 silk_lin2log(
    const opus_int32            inLin               /* I  input in linear scale                                         */
)
{
    opus_int32 lz, frac_Q7;

    silk_CLZ_FRAC( inLin, &lz, &frac_Q7 );

    /* Piece-wise parabolic approximation */
    return silk_ADD_LSHIFT32( silk_SMLAWB( frac_Q7, silk_MUL( frac_Q7, 128 - frac_Q7 ), 179 ), 31 - lz, 7 );
}
````

#### BSD 3-Clause "New" or "Revised" License (BSD-3-Clause)

- opusic-sys 0.7.7 (by Douman)

````text
/***********************************************************************
Copyright (c) 2006-2011, Skype Limited. All rights reserved.
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
- Redistributions of source code must retain the above copyright notice,
this list of conditions and the following disclaimer.
- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.
- Neither the name of Internet Society, IETF or IETF Trust, nor the
names of specific contributors, may be used to endorse or promote
products derived from this software without specific prior written
permission.
THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
***********************************************************************/

#ifdef HAVE_CONFIG_H
#include "config.h"
#endif

#include "SigProc_FLP.h"

/* Chirp (bw expand) LP AR filter */
void silk_bwexpander_FLP(
    silk_float          *ar,                /* I/O  AR filter to be expanded (without leading 1)                */
    const opus_int      d,                  /* I    length of ar                                                */
    const silk_float    chirp               /* I    chirp factor (typically in range (0..1) )                   */
)
{
    opus_int   i;
    silk_float cfac = chirp;

    for( i = 0; i < d - 1; i++ ) {
        ar[ i ] *=  cfac;
        cfac    *=  chirp;
    }
    ar[ d - 1 ] *=  cfac;
}
````

#### BSD 3-Clause "New" or "Revised" License (BSD-3-Clause)

- opusic-sys 0.7.7 (by Douman)

````text
/***********************************************************************
Copyright (c) 2006-2011, Skype Limited. All rights reserved.
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
- Redistributions of source code must retain the above copyright notice,
this list of conditions and the following disclaimer.
- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.
- Neither the name of Internet Society, IETF or IETF Trust, nor the
names of specific contributors, may be used to endorse or promote
products derived from this software without specific prior written
permission.
THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
***********************************************************************/

#ifdef HAVE_CONFIG_H
#include "config.h"
#endif

#include "SigProc_FLP.h"

/* multiply a vector by a constant */
void silk_scale_vector_FLP(
    silk_float          *data1,
    silk_float          gain,
    opus_int            dataSize
)
{
    opus_int  i, dataSize4;

    /* 4x unrolled loop */
    dataSize4 = dataSize & 0xFFFC;
    for( i = 0; i < dataSize4; i += 4 ) {
        data1[ i + 0 ] *= gain;
        data1[ i + 1 ] *= gain;
        data1[ i + 2 ] *= gain;
        data1[ i + 3 ] *= gain;
    }

    /* any remaining elements */
    for( ; i < dataSize; i++ ) {
        data1[ i ] *= gain;
    }
}
````

#### BSD 3-Clause "New" or "Revised" License (BSD-3-Clause)

- opusic-sys 0.7.7 (by Douman)

````text
/***********************************************************************
Copyright (c) 2006-2011, Skype Limited. All rights reserved.
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
- Redistributions of source code must retain the above copyright notice,
this list of conditions and the following disclaimer.
- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.
- Neither the name of Internet Society, IETF or IETF Trust, nor the
names of specific contributors, may be used to endorse or promote
products derived from this software without specific prior written
permission.
THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
***********************************************************************/

#ifdef HAVE_CONFIG_H
#include "config.h"
#endif

#include "main_FIX.h"

/* Add noise to matrix diagonal */
void silk_regularize_correlations_FIX(
    opus_int32                      *XX,                                    /* I/O  Correlation matrices                                                        */
    opus_int32                      *xx,                                    /* I/O  Correlation values                                                          */
    opus_int32                      noise,                                  /* I    Noise to add                                                                */
    opus_int                        D                                       /* I    Dimension of XX                                                             */
)
{
    opus_int i;
    for( i = 0; i < D; i++ ) {
        matrix_ptr( &XX[ 0 ], i, i, D ) = silk_ADD32( matrix_ptr( &XX[ 0 ], i, i, D ), noise );
    }
    xx[ 0 ] += noise;
}
````

#### BSD 3-Clause "New" or "Revised" License (BSD-3-Clause)

- opusic-sys 0.7.7 (by Douman)

````text
/***********************************************************************
Copyright (c) 2006-2011, Skype Limited. All rights reserved.
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
- Redistributions of source code must retain the above copyright notice,
this list of conditions and the following disclaimer.
- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.
- Neither the name of Internet Society, IETF or IETF Trust, nor the
names of specific contributors, may be used to endorse or promote
products derived from this software without specific prior written
permission.
THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
***********************************************************************/

#ifdef HAVE_CONFIG_H
#include "config.h"
#endif

#include "main_FLP.h"

/* Add noise to matrix diagonal */
void silk_regularize_correlations_FLP(
    silk_float                      *XX,                                /* I/O  Correlation matrices                        */
    silk_float                      *xx,                                /* I/O  Correlation values                          */
    const silk_float                noise,                              /* I    Noise energy to add                         */
    const opus_int                  D                                   /* I    Dimension of XX                             */
)
{
    opus_int i;

    for( i = 0; i < D; i++ ) {
        matrix_ptr( &XX[ 0 ], i, i, D ) += noise;
    }
    xx[ 0 ] += noise;
}
````

#### BSD 3-Clause "New" or "Revised" License (BSD-3-Clause)

- opusic-sys 0.7.7 (by Douman)

````text
/***********************************************************************
Copyright (c) 2006-2011, Skype Limited. All rights reserved.
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
- Redistributions of source code must retain the above copyright notice,
this list of conditions and the following disclaimer.
- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.
- Neither the name of Internet Society, IETF or IETF Trust, nor the
names of specific contributors, may be used to endorse or promote
products derived from this software without specific prior written
permission.
THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
***********************************************************************/

#ifdef HAVE_CONFIG_H
#include "config.h"
#endif

#include "typedef.h"
#include "SigProc_FLP.h"

/* compute autocorrelation */
void silk_autocorrelation_FLP(
    silk_float          *results,           /* O    result (length correlationCount)                            */
    const silk_float    *inputData,         /* I    input data to correlate                                     */
    opus_int            inputDataSize,      /* I    length of input                                             */
    opus_int            correlationCount,    /* I    number of correlation taps to compute                       */
    int                 arch
)
{
    opus_int i;

    if( correlationCount > inputDataSize ) {
        correlationCount = inputDataSize;
    }

    for( i = 0; i < correlationCount; i++ ) {
        results[ i ] =  (silk_float)silk_inner_product_FLP( inputData, inputData + i, inputDataSize - i, arch );
    }
}
````

#### BSD 3-Clause "New" or "Revised" License (BSD-3-Clause)

- opusic-sys 0.7.7 (by Douman)

````text
/***********************************************************************
Copyright (c) 2006-2011, Skype Limited. All rights reserved.
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
- Redistributions of source code must retain the above copyright notice,
this list of conditions and the following disclaimer.
- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.
- Neither the name of Internet Society, IETF or IETF Trust, nor the
names of specific contributors, may be used to endorse or promote
products derived from this software without specific prior written
permission.
THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
***********************************************************************/

#ifndef BURG_H
#define BURG_H


float silk_burg_analysis(              /* O    returns residual energy                                     */
    float          A[],                /* O    prediction coefficients (length order)                      */
    const float    x[],                /* I    input signal, length: nb_subfr*(D+L_sub)                    */
    const float    minInvGain,         /* I    minimum inverse prediction gain                             */
    const int      subfr_length,       /* I    input signal subframe length (incl. D preceding samples)    */
    const int      nb_subfr,           /* I    number of subframes stacked in x                            */
    const int      D                   /* I    order                                                       */
);

#endif
````

#### BSD 3-Clause "New" or "Revised" License (BSD-3-Clause)

- opusic-sys 0.7.7 (by Douman)

````text
/***********************************************************************
Copyright (c) 2006-2011, Skype Limited. All rights reserved.
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
- Redistributions of source code must retain the above copyright notice,
this list of conditions and the following disclaimer.
- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.
- Neither the name of Internet Society, IETF or IETF Trust, nor the
names of specific contributors, may be used to endorse or promote
products derived from this software without specific prior written
permission.
THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
***********************************************************************/

#ifndef SILK_RESAMPLER_STRUCTS_H
#define SILK_RESAMPLER_STRUCTS_H

#define SILK_RESAMPLER_MAX_FIR_ORDER                 36
#define SILK_RESAMPLER_MAX_IIR_ORDER                 6

typedef struct _silk_resampler_state_struct{
    opus_int32       sIIR[ SILK_RESAMPLER_MAX_IIR_ORDER ]; /* this must be the first element of this struct */
    union{
        opus_int32   i32[ SILK_RESAMPLER_MAX_FIR_ORDER ];
        opus_int16   i16[ SILK_RESAMPLER_MAX_FIR_ORDER ];
    }                sFIR;
    opus_int16       delayBuf[ 96 ];
    opus_int         resampler_function;
    opus_int         batchSize;
    opus_int32       invRatio_Q16;
    opus_int         FIR_Order;
    opus_int         FIR_Fracs;
    opus_int         Fs_in_kHz;
    opus_int         Fs_out_kHz;
    opus_int         inputDelay;
    const opus_int16 *Coefs;
} silk_resampler_state_struct;

#endif /* SILK_RESAMPLER_STRUCTS_H */
````

#### BSD 3-Clause "New" or "Revised" License (BSD-3-Clause)

- opusic-sys 0.7.7 (by Douman)

````text
/***********************************************************************
Copyright (c) 2006-2011, Skype Limited. All rights reserved.
Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:
- Redistributions of source code must retain the above copyright notice,
this list of conditions and the following disclaimer.
- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.
- Neither the name of Internet Society, IETF or IETF Trust, nor the
names of specific contributors, may be used to endorse or promote
products derived from this software without specific prior written
permission.
THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
***********************************************************************/

#ifndef SILK_SIGPROC_FIX_MIPSR1_H
#define SILK_SIGPROC_FIX_MIPSR1_H

#undef silk_SAT16
static inline short int silk_SAT16(int a)
{
    int c;
    c = __builtin_mips_shll_s_w(a, 16);
    c = c>>16;

    return c;
}

#undef silk_LSHIFT_SAT32
static inline int silk_LSHIFT_SAT32(int a, int shift)
{
    int r;

    r = __builtin_mips_shll_s_w(a, shift);

    return r;
}

#undef silk_RSHIFT_ROUND
static inline int silk_RSHIFT_ROUND(int a, int shift)
{
    int r;

    r = __builtin_mips_shra_r_w(a, shift);
    return r;
}

#endif /* SILK_SIGPROC_FIX_MIPSR1_H */
````

#### BSD 3-Clause "New" or "Revised" License (BSD-3-Clause)

- opusic-sys 0.7.7 (by Douman)

````text
Copyright 2001-2023 Xiph.Org, Skype Limited, Octasic,
                    Jean-Marc Valin, Timothy B. Terriberry,
                    CSIRO, Gregory Maxwell, Mark Borgerding,
                    Erik de Castro Lopo, Mozilla, Amazon

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:

- Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.

- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.

- Neither the name of Internet Society, IETF or IETF Trust, nor the
names of specific contributors, may be used to endorse or promote
products derived from this software without specific prior written
permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
``AS IS'' AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER
OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL,
EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR
PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

Opus is subject to the royalty-free patent licenses which are
specified at:

Xiph.Org Foundation:
https://datatracker.ietf.org/ipr/1524/

Microsoft Corporation:
https://datatracker.ietf.org/ipr/1914/

Broadcom Corporation:
https://datatracker.ietf.org/ipr/1526/
````

#### MIT License (MIT)

- adler2 2.0.1 (by Jonas Schievink, oyvindln)
- anyhow 1.0.105 (by David Tolnay)
- async-executor 1.14.1 (by Stjepan Glavina, John Nunley)
- async-io 2.6.0 (by Stjepan Glavina)
- async-lock 3.5.0 (by Stjepan Glavina)
- async-task 4.7.1 (by Stjepan Glavina)
- async-trait 0.1.92 (by David Tolnay)
- atomic-waker 1.1.2 (by Stjepan Glavina, Contributors to futures-rs)
- concurrent-queue 2.5.0 (by Stjepan Glavina, Taiki Endo, John Nunley)
- cxx 1.0.206 (by David Tolnay)
- cxx-gen 0.7.206 (by Adrian Taylor)
- cxxbridge-macro 1.0.206 (by David Tolnay)
- displaydoc 0.2.7 (by Jane Lusby)
- dyn-clone 1.0.20 (by David Tolnay)
- dyn-hash 1.0.0 (by David Tolnay)
- endi 1.1.1 (by Zeeshan Ali Khan)
- erased-serde 0.4.11 (by David Tolnay)
- event-listener 5.4.2 (by Stjepan Glavina, John Nunley)
- event-listener-strategy 0.5.4 (by John Nunley)
- fastrand 2.5.0 (by Stjepan Glavina)
- futures-lite 2.6.1 (by Stjepan Glavina, Contributors to futures-rs)
- home 0.5.12 (by Brian Anderson)
- indoc 2.0.8 (by David Tolnay)
- inventory 0.3.25 (by David Tolnay)
- itoa 1.0.18 (by David Tolnay)
- lazy_static 1.5.1 (by Marvin Löbel)
- link-cplusplus 1.0.12 (by David Tolnay)
- linux-raw-sys 0.12.1 (by Dan Gohman)
- once_cell 1.21.4 (by Aleksey Kladov)
- ordered-stream 0.2.0 (by Daniel De Graaf, Zeeshan Ali Khan)
- parking 2.2.1 (by Stjepan Glavina, The Rust Project Developers)
- pastey 0.2.3 (by Aditya Kumar, David Tolnay)
- pin-project-lite 0.2.19
- polling 3.11.0 (by Stjepan Glavina, John Nunley)
- proc-macro2 1.0.107 (by David Tolnay, Alex Crichton)
- quote 1.0.47 (by David Tolnay)
- rustix 1.1.6 (by Dan Gohman, Jakub Konka)
- rustversion 1.0.23 (by David Tolnay)
- serde 1.0.230 (by Erick Tryzelaar, David Tolnay)
- serde_core 1.0.230 (by Erick Tryzelaar, David Tolnay)
- serde_derive 1.0.230 (by Erick Tryzelaar, David Tolnay)
- serde_json 1.0.157
- serde_repr 0.1.21 (by David Tolnay)
- syn 2.0.119 (by David Tolnay)
- syn 3.0.10 (by David Tolnay)
- thiserror 1.0.69 (by David Tolnay)
- thiserror 2.0.21 (by David Tolnay)
- thiserror-impl 1.0.69 (by David Tolnay)
- thiserror-impl 2.0.21 (by David Tolnay)
- tract-core 0.23.11 (by Mathieu Poumeyrol)
- tract-data 0.23.11 (by Mathieu Poumeyrol)
- tract-hir 0.23.11 (by Mathieu Poumeyrol)
- tract-linalg 0.23.11 (by Mathieu Poumeyrol)
- tract-nnef 0.23.11 (by Mathieu Poumeyrol)
- tract-onnx 0.23.11 (by Mathieu Poumeyrol)
- tract-onnx-opl 0.23.11 (by Mathieu Poumeyrol)
- typeid 1.0.3 (by David Tolnay)
- unicode-ident 1.0.27 (by David Tolnay)
- zmij 1.0.23 (by David Tolnay)

````text
Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- aes 0.9.4 (by RustCrypto Developers)

````text
Copyright (c) 2018-2024 The RustCrypto Project Developers
Copyright (c) 2018 Artyom Pavlov

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- aho-corasick 1.1.5 (by Andrew Gallant)
- byteorder 1.5.0 (by Andrew Gallant)
- jiff 1.1.1 (by Andrew Gallant)
- jiff-core 1.1.1 (by Andrew Gallant)
- memchr 2.8.3 (by Andrew Gallant, bluss)
- termcolor 1.4.1 (by Andrew Gallant)
- walkdir 2.5.0 (by Andrew Gallant)

````text
The MIT License (MIT)

Copyright (c) 2015 Andrew Gallant

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

#### MIT License (MIT)

- allocator-api2 0.2.21 (by Zakarum)

````text
Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- alsa 0.11.0 (by David Henningsson)

````text
MIT License

Copyright (c) 2015-2021 David Henningsson, and other contributors.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- alsa-sys 0.4.0 (by Pierre Krieger, David Henningsson)

````text
MIT License

Copyright (c) 2018 diwic

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- anstream 1.0.0
- anstyle 1.0.14
- anstyle-parse 1.0.0
- anstyle-query 1.1.5
- clap 4.6.10
- clap_builder 4.6.10
- clap_derive 4.6.9
- clap_lex 1.1.1
- colorchoice 1.0.5
- is_terminal_polyfill 1.70.2
- serde_spanned 1.1.2
- toml 1.2.0+spec-1.1.0
- toml_datetime 1.1.2+spec-1.1.0
- toml_parser 1.1.5+spec-1.1.0
- toml_writer 1.2.0+spec-1.1.0

````text
Copyright (c) Individual contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- anymap3 1.1.0 (by Olivier 'reivilibre' (fork maintainer), Chris Morgan (original author))
- cookie-factory 0.3.3 (by Geoffroy Couprie, Pierre Chifflier)
- cxx-qt 0.10.0
- cxx-qt-gen 0.10.0
- cxx-qt-lib 0.10.0
- cxx-qt-macro 0.10.0
- dasp_sample 0.11.0 (by mitchmindtree)
- libm 0.2.16 (by Alex Crichton, Amanieu d'Antras, Jorge Aparicio, Trevor Gross)
- nom-language 0.1.0 (by contact@geoffroycouprie.com)
- rquickjs-core 0.15.0 (by Mees Delzenne, K.)
- tract-extra 0.23.11 (by Mathieu Poumeyrol)
- tract-transformers 0.23.11 (by Mathieu Poumeyrol, Louis Chouraki)
- v4l2-sys-mit 0.3.0 (by Christopher N. Hesse)

These crates ship no licence file; the standard text applies, with the authors above as the copyright holders.

````text
MIT License

Copyright (c) <year> <copyright holders>

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
associated documentation files (the "Software"), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the
following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial
portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT
LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO
EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER
IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE
USE OR OTHER DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- arc-swap 1.9.4 (by Michal 'vorner' Vaner)

````text
Copyright (c) 2017 arc-swap developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- ashpd 0.14.3 (by Bilal Elmoussaoui)

````text
MIT License

Copyright (c) 2020 Bilal Elmoussaoui

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- atomic-waker 1.1.2 (by Stjepan Glavina, Contributors to futures-rs)
- futures-lite 2.6.1 (by Stjepan Glavina, Contributors to futures-rs)

````text
===============================================================================

Copyright (c) 2016 Alex Crichton
Copyright (c) 2017 The Tokio Authors

Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at

	http://www.apache.org/licenses/LICENSE-2.0

Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the License for the specific language governing permissions and
limitations under the License.

===============================================================================

Copyright (c) 2016 Alex Crichton
Copyright (c) 2017 The Tokio Authors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- base64 0.23.1 (by Marshall Pierce)

````text
The MIT License (MIT)

Copyright (c) 2025 Alice Maz, Marshall Pierce

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

#### MIT License (MIT)

- bit-set 0.11.1 (by Alexis Beingessner)
- bit-vec 0.10.2 (by Alexis Beingessner)

````text
Copyright (c) 2023 The Rust Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- bitflags 1.3.2 (by The Rust Project Developers)
- bitflags 2.13.2 (by The Rust Project Developers)
- log 0.4.35 (by The Rust Project Developers)
- num 0.4.3 (by The Rust Project Developers)
- num-bigint 0.4.8 (by The Rust Project Developers)
- num-complex 0.4.6 (by The Rust Project Developers)
- num-integer 0.1.47 (by The Rust Project Developers)
- num-iter 0.1.46 (by The Rust Project Developers)
- num-rational 0.4.2 (by The Rust Project Developers)
- num-traits 0.2.19 (by The Rust Project Developers)
- regex 1.13.2 (by The Rust Project Developers, Andrew Gallant)
- regex-automata 0.4.19 (by The Rust Project Developers, Andrew Gallant)
- regex-syntax 0.8.12 (by The Rust Project Developers, Andrew Gallant)

````text
Copyright (c) 2014 The Rust Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- block-buffer 0.12.1 (by RustCrypto Developers)
- block-padding 0.4.2 (by RustCrypto Developers)

````text
Copyright (c) 2018-2025 The RustCrypto Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- bytemuck 1.25.2 (by Lokathor)

````text
MIT License

Copyright (c) 2019 Daniel "Lokathor" Gee.

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice (including the next paragraph) shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- bytes 1.12.2 (by Carl Lerche, Sean McArthur)

````text
Copyright (c) 2018 Carl Lerche

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- castaway 0.2.4 (by Stephen M. Coakley)

````text
MIT License

Copyright (c) 2021 Stephen M. Coakley

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- cbc 0.2.1 (by RustCrypto Developers)
- ctr 0.10.1 (by RustCrypto Developers)

````text
Copyright (c) 2018-2022 RustCrypto Developers
Copyright (c) 2018 Artyom Pavlov

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- cfg-if 1.0.5 (by Alex Crichton)
- filetime 0.2.29 (by Alex Crichton)
- openssl-probe 0.2.2 (by Alex Crichton)
- openssl-sys 0.9.118 (by Alex Crichton, Steven Fackler)
- socket2 0.6.5 (by Alex Crichton, Thomas de Zeeuw)

````text
Copyright (c) 2014 Alex Crichton

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- chacha20 0.10.2 (by RustCrypto Developers)

````text
Copyright (c) 2019-2026 The RustCrypto Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- cipher 0.5.2 (by RustCrypto Developers)

````text
Copyright (c) 2016-2025 RustCrypto Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- clang-format 0.3.0 (by Andrew Hayzen, Gerhard de Clercq, Leon Matthes)

````text
MIT License

Copyright (c) <year> <copyright holders>

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- cmov 0.5.4 (by RustCrypto Developers)
- hybrid-array 0.4.15 (by RustCrypto Developers)

````text
Copyright (c) 2022-2026 The RustCrypto Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- compact_str 0.9.1 (by Parker Timmerman)

````text
MIT License

Copyright (c) 2021 Parker Timmerman

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- const-oid 0.10.2 (by RustCrypto Developers)
- cpufeatures 0.3.1 (by RustCrypto Developers)

````text
Copyright (c) 2020-2026 The RustCrypto Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- convert_case 0.6.0 (by Rutrum)

````text
MIT License

Copyright (c) 2020 David Purdum

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- convert_case 0.10.0 (by rutrum)

````text
MIT License

Copyright (c) 2025 rutrum

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- core_detect 1.0.0 (by Thom Chiovoloni)

````text
Copyright (c) 2017-2020 The Rust Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- cpubits 0.1.1 (by RustCrypto Developers)

````text
Copyright (c) 2023-2026 The RustCrypto Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- crc 3.4.0 (by Rui Hu, Akhil Velagapudi)

````text
MIT License

Copyright (c) 2017 crc-rs Developers

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- crc-catalog 2.5.0 (by Akhil Velagapudi)

````text
MIT License

Copyright (c) 2019 Akhil Velagapudi

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- crc32fast 1.5.4 (by Sam Rijs, Alex Crichton)

````text
MIT License

Copyright (c) 2018 Sam Rijs, Alex Crichton and contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- critical-section 1.2.0

````text
Copyright (c) 2022 The critical-section authors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- crossbeam-deque 0.8.8
- crossbeam-epoch 0.9.21
- crossbeam-queue 0.3.14
- crossbeam-utils 0.8.23

````text
The MIT License (MIT)

Copyright (c) 2019 The Crossbeam Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- crossterm 0.29.0 (by T. Post)

````text
MIT License

Copyright (c) 2019 Timon

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- crypto-common 0.2.2 (by RustCrypto Developers)

````text
Copyright (c) 2021-2026 RustCrypto Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- ctutils 0.4.8 (by RustCrypto Developers)

````text
Copyright (c) 2025-2026 The RustCrypto Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- darling 0.24.1 (by Ted Driggs)
- darling_core 0.24.1 (by Ted Driggs)
- darling_macro 0.24.1 (by Ted Driggs)

````text
MIT License

Copyright (c) 2017 Ted Driggs

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- data-encoding 2.11.1

````text
The MIT License (MIT)

Copyright (c) 2015-2020 Julien Cretin
Copyright (c) 2017-2020 Google Inc.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- deranged 0.5.9 (by Jacob Pratt)

````text
Copyright (c) 2024 Jacob Pratt et al.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- derive-new 0.7.0 (by Nick Cameron)

````text
The MIT License (MIT)

Copyright (c) 2017-2021 nrc (Nick Cameron) and the derive-new contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- derive_more 2.1.1 (by Jelte Fennema)
- derive_more-impl 2.1.1 (by Jelte Fennema)

````text
The MIT License (MIT)

Copyright (c) 2016 Jelte Fennema

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- digest 0.11.3 (by RustCrypto Developers)

````text
Copyright (c) 2017-2025 RustCrypto Developers
Copyright (c) 2017 Artyom Pavlov

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- directories 6.0.0 (by Simon Ochsenreither)

````text
Copyright (c) 2018 directories-rs contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- dirs-sys 0.5.0 (by Simon Ochsenreither)

````text
Copyright (c) 2018-2019 dirs-rs contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- document-features 0.2.12 (by Slint Developers)

````text
Copyright (c) 2020 Olivier Goffart <ogoffart@sixtyfps.io>

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- downcast-rs 2.0.2

````text
Copyright (c) 2020 Ashish Myles and contributors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- either 1.19.0
- itertools 0.14.0 (by bluss)
- itertools 0.15.0 (by bluss)
- maplit 1.0.2 (by bluss)
- rawpointer 0.2.1 (by bluss)

````text
Copyright (c) 2015

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- encoding_rs 0.8.44 (by Henri Sivonen)
- multiversion_no_op 1.0.0 (by Henri Sivonen)
- utf8_iter 1.1.0 (by Henri Sivonen)
- utf_types 1.0.0 (by Henri Sivonen)

````text
Copyright Mozilla Foundation

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- equivalent 1.0.3

````text
Copyright (c) 2016--2023

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- errno 0.3.14 (by Chris Wong, Dan Gohman)

````text
Copyright (c) 2014 Chris Wong

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- fdeflate 0.3.7 (by The image-rs Developers)

````text
MIT License

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- flate2 1.1.11 (by Alex Crichton, Josh Triplett)

````text
Copyright (c) 2014-2026 Alex Crichton

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- float-ord 0.3.2 (by Michael Howell)

````text
Copyright (c) 2015 The rust-float-ord Developers

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- fnv 1.0.7 (by Alex Crichton)

````text
Copyright (c) 2017 Contributors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- foreign-types 0.3.2 (by Steven Fackler)
- foreign-types-shared 0.1.1 (by Steven Fackler)

````text
Copyright (c) 2017 The foreign-types Developers

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- form_urlencoded 1.2.3 (by The rust-url developers)

````text
Copyright (c) 2013-2016 The rust-url developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- futures 0.3.34
- futures-channel 0.3.34
- futures-core 0.3.34
- futures-executor 0.3.34
- futures-io 0.3.34
- futures-macro 0.3.34
- futures-sink 0.3.34
- futures-task 0.3.34
- futures-util 0.3.34

````text
Copyright (c) 2016 Alex Crichton
Copyright (c) 2017 The Tokio Authors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- getrandom 0.3.4 (by The Rand Project Developers)

````text
Copyright (c) 2018-2025 The rust-random Project Developers
Copyright (c) 2014 The Rust Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- getrandom 0.4.4 (by The Rand Project Developers)

````text
Copyright (c) 2018-2026 The rust-random Project Developers
Copyright (c) 2014 The Rust Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- h2 0.4.20 (by Carl Lerche, Sean McArthur)

````text
Copyright (c) 2017 h2 authors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- half 2.7.1 (by Kathryn Long)
- ident_case 1.0.1 (by Ted Driggs)

````text
MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- hashbrown 0.16.1 (by Amanieu d'Antras)
- hashbrown 0.17.1

````text
Copyright (c) 2016 Amanieu d'Antras

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- heck 0.5.0
- unicode-segmentation 1.13.3 (by kwantam, Manish Goregaokar)
- unicode-width 0.2.3 (by kwantam, Manish Goregaokar)

````text
Copyright (c) 2015 The Rust Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- hex 0.4.3 (by KokaKiwi)

````text
Copyright (c) 2013-2014 The Rust Project Developers.
Copyright (c) 2015-2020 The rust-hex Developers

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- hkdf 0.13.0 (by RustCrypto Developers)

````text
Copyright (c) 2015-2018 Vlad Filippov
Copyright (c) 2018-2021 RustCrypto Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- hmac 0.13.0 (by RustCrypto Developers)

````text
Copyright (c) 2017 Artyom Pavlov

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- html5ever 0.40.1 (by The html5ever Project Developers)
- markup5ever 0.40.0 (by The html5ever Project Developers)
- web_atoms 0.3.0 (by The html5ever Project Developers)

````text
Copyright (c) 2014 The html5ever Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- http 1.5.0 (by Alex Crichton, Carl Lerche, Sean McArthur)

````text
Copyright (c) 2017 http-rs authors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- http-body 1.1.0 (by Carl Lerche, Lucio Franco, Sean McArthur)
- http-body-util 0.1.5 (by Carl Lerche, Lucio Franco, Sean McArthur)

````text
Copyright (c) 2019-2026 Sean McArthur & Hyper Contributors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- httparse 1.10.1 (by Sean McArthur)

````text
Copyright (c) 2015-2025 Sean McArthur

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

#### MIT License (MIT)

- hyper 1.12.0 (by Sean McArthur)

````text
Copyright (c) 2014-2026 Sean McArthur

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

#### MIT License (MIT)

- hyper-tls 0.6.0 (by Sean McArthur)

````text
Copyright (c) 2017 Sean McArthur

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

#### MIT License (MIT)

- hyper-util 0.1.21 (by Sean McArthur)

````text
Copyright (c) 2023-2025 Sean McArthur

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

#### MIT License (MIT)

- iana-time-zone 0.1.65 (by Andrew Straw, René Kijewski, Ryan Lopopolo)

````text
Copyright (c) 2020 Andrew D. Straw

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- idna 1.1.0 (by The rust-url developers)
- percent-encoding 2.3.2 (by The rust-url developers)
- url 2.5.9 (by The rust-url developers)

````text
Copyright (c) 2013-2025 The rust-url developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- idna_adapter 1.2.2 (by The rust-url developers)

````text
Copyright (c) The rust-url developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- indexmap 2.14.2

````text
Copyright (c) 2016--2017

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- inout 0.2.5 (by RustCrypto Developers)

````text
Copyright (c) 2022-2025 The RustCrypto Project Developers
Copyright (c) 2022 Artyom Pavlov

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- instability 0.3.14 (by Stephen M. Coakley, The Ratatui Developers)

````text
# MIT License

Copyright (c) 2020 Stephen M. Coakley
Copyright (c) The Ratatui Developers

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- ipnet 2.12.2 (by Kris Price)

````text
Copyright 2017 Juniper Networks, Inc.

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- kasuari 0.4.13 (by Dylan Ede, The Ratatui Developers)

````text
The MIT License (MIT)

Copyright (c) 2016 Dylan Ede
Copyright (c) 2024 Josh McKinney

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- keyring 4.2.0 (by Daniel Brotsky)
- keyring-core 1.0.1 (by Daniel Brotsky)
- zbus-secret-service-keyring-store 1.0.1 (by Daniel Brotsky)

````text
Copyright (c) 2016 keyring Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- libc 0.2.191

````text
Copyright (c) The Rust Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- libspa 0.10.1 (by Tom Wagner, Guillaume Desmottes)
- libspa-sys 0.10.1 (by Tom Wagner, Guillaume Desmottes)
- pipewire 0.10.1 (by Tom Wagner, Guillaume Desmottes)
- pipewire-sys 0.10.1 (by Tom Wagner, Guillaume Desmottes)

````text
Copyright The pipewire-rs Contributors.

Permission is hereby granted, free of charge, to any person obtaining a
copy of this software and associated documentation files (the "Software"),
to deal in the Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, sublicense,
and/or sell copies of the Software, and to permit persons to whom the
Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice (including the next
paragraph) shall be included in all copies or substantial portions of the
Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.  IN NO EVENT SHALL
THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- line-clipping 0.3.8 (by Josh McKinney)

````text
MIT License

Copyright (c) 2024 Josh McKinney

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- litrs 1.0.1 (by Lukas Kalbertodt)

````text
Copyright (c) 2020 Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- lock_api 0.4.14 (by Amanieu d'Antras)
- parking_lot 0.12.5 (by Amanieu d'Antras)
- parking_lot_core 0.9.12 (by Amanieu d'Antras)
- thread_local 1.1.10 (by Amanieu d'Antras)

````text
Copyright (c) 2016 The Rust Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- lru 0.18.5 (by Jerome Froelich)

````text
MIT License

Copyright (c) 2016 Jerome Froelich

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- matchers 0.2.0 (by Eliza Weisman)

````text
Copyright (c) 2019 Eliza Weisman

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- matrixmultiply 0.3.11 (by bluss, R. Janis Goldschmidt)

````text
Copyright (c) 2016 - 2023 Ulrik Sverdrup "bluss"
Copyirhgt (c) 2018 R. Janis Goldschmidt
Copyright (c) 2021 DutchGhost [constparse.rs]

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- md-5 0.11.0 (by RustCrypto Developers)
- sha1 0.11.0 (by RustCrypto Developers)
- sha2 0.11.3 (by RustCrypto Developers)

````text
Copyright (c) 2016-2026 The RustCrypto Project Developers
Copyright (c) 2016 Artyom Pavlov
Copyright (c) 2009-2013 Mozilla Foundation
Copyright (c) 2006-2009 Graydon Hoare

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- memmap2 0.9.12 (by Dan Burkert, Yevhenii Reizner, The Contributors)

````text
Copyright (c) 2020 Yevhenii Reizner
Copyright (c) 2015 Dan Burkert

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- metrics 0.24.6 (by Toby Lawrence)

````text
Copyright (c) 2021 Metrics Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- mime 0.3.18 (by Sean McArthur)

````text
Copyright (c) 2014 Sean McArthur

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

#### MIT License (MIT)

- miniz_oxide 0.8.9 (by Frommi, oyvindln, Rich Geldreich richgel99@gmail.com)
- miniz_oxide 0.9.1 (by Frommi, oyvindln, Rich Geldreich richgel99@gmail.com)

````text
MIT License

Copyright 2013-2014 RAD Game Tools and Valve Software
Copyright 2010-2014 Rich Geldreich and Tenacious Software LLC
Copyright (c) 2017 Frommi
Copyright (c) 2017-2024 oyvindln


Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- miniz_oxide 0.8.9 (by Frommi, oyvindln, Rich Geldreich richgel99@gmail.com)
- miniz_oxide 0.9.1 (by Frommi, oyvindln, Rich Geldreich richgel99@gmail.com)

````text
MIT License

Copyright 2013-2014 RAD Game Tools and Valve Software
Copyright 2010-2014 Rich Geldreich and Tenacious Software LLC
Copyright (c) 2017 Frommi
Copyright (c) 2017-2024 oyvindln

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- mio 1.2.4 (by Carl Lerche, Thomas de Zeeuw, Tokio Contributors)

````text
Copyright (c) 2014 Carl Lerche and other MIO contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

#### MIT License (MIT)

- native-tls 0.2.18 (by Steven Fackler)

````text
Copyright (c) 2016 The rust-native-tls Developers

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- ndarray 0.17.2 (by Ulrik Sverdrup "bluss", Jim Turner)

````text
Copyright (c) 2015 - 2021 Ulrik Sverdrup "bluss",
			  Jim Turner,
			  and ndarray developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- new_debug_unreachable 1.0.6 (by Matt Brubeck, Jonathan Reem)

````text
Copyright (c) 2015 Jonathan Reem

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- nom 8.0.0 (by contact@geoffroycouprie.com)

````text
Copyright (c) 2014-2019 Geoffroy Couprie

Permission is hereby granted, free of charge, to any person obtaining
a copy of this software and associated documentation files (the
"Software"), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to
permit persons to whom the Software is furnished to do so, subject to
the following conditions:

The above copyright notice and this permission notice shall be
included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE
LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION
WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- nu-ansi-term 0.50.3 (by ogham@bsago.me, Ryan Scheel (Havvy), Josh Triplett, The Nushell Project Developers)

````text
The MIT License (MIT)

Copyright (c) 2014 Benjamin Sago
Copyright (c) 2021-2022 The Nushell Project Developers

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- num-conv 0.2.2 (by Jacob Pratt)

````text
Copyright (c) Jacob Pratt

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- num_threads 0.1.8 (by Jacob Pratt)

````text
Copyright (c) 2021 Jacob Pratt

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- openssl-macros 0.1.1

````text
Copyright (c) 2022 Steven Fackler

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- opus 0.4.0 (by Tad Hardesty)

````text
Copyright (c) 2016 Tad Hardesty

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.  IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

#### MIT License (MIT)

- phf 0.14.0 (by Steven Fackler)
- phf_shared 0.14.0 (by Steven Fackler)

````text
The MIT License (MIT)

Copyright (c) 2014-2022 Steven Fackler, Yuki Okushi

Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the "Software"), to deal in
the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software is furnished to do so,
subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS
FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER
IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN
CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- png 0.18.1 (by The image-rs Developers)

````text
Copyright (c) 2015 nwin

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- powerfmt 0.2.1 (by Jacob Pratt)

````text
Copyright (c) 2023 Jacob Pratt et al.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- ppv-lite86 0.2.21 (by The CryptoCorrosion Contributors)

````text
Copyright (c) 2019 The CryptoCorrosion Contributors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- precomputed-hash 0.1.1 (by Emilio Cobos Álvarez)

````text
MIT License

Copyright (c) 2017 Emilio Cobos Álvarez

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- primal-check 0.3.4 (by Huon Wilson)

````text
Copyright (c) 2014 Huon Wilson

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- qrcode 0.15.0 (by kennytm)

````text
Copyright (c) 2016 kennytm

Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the "Software"), to deal in
the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software is furnished to do so,
subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS
FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER
IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN
CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- rand 0.10.3 (by The Rand Project Developers, The Rust Project Developers)
- rand 0.9.5 (by The Rand Project Developers, The Rust Project Developers)
- rand_chacha 0.9.0 (by The Rand Project Developers, The Rust Project Developers, The CryptoCorrosion Contributors)
- rand_core 0.9.5 (by The Rand Project Developers, The Rust Project Developers)

````text
Copyright 2018 Developers of the Rand project
Copyright (c) 2014 The Rust Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- rand_core 0.10.1 (by The Rand Project Developers)

````text
Copyright (c) 2018-2026 The Rand Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- rand_distr 0.6.0 (by The Rand Project Developers)

````text
Copyright 2018 Developers of the Rand project

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- rapidhash 4.5.1 (by Liam Gray)

````text
Copyright (c) 2024 Liam Gray <gmail@liamg.me>

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- ratatui 0.30.2 (by Florian Dehau, The Ratatui Developers)
- ratatui-core 0.1.2 (by Florian Dehau, The Ratatui Developers)
- ratatui-crossterm 0.1.2 (by Florian Dehau, The Ratatui Developers)
- ratatui-widgets 0.3.2 (by Florian Dehau, The Ratatui Developers)

````text
The MIT License (MIT)

Copyright (c) 2016-2022 Florian Dehau
Copyright (c) 2023-2025 The Ratatui Developers

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- ratatui-macros 0.7.2 (by The Ratatui Developers)

````text
Copyright (c) 2024 Dheepak Krishnamurthy
Copyright (c) 2025 The Ratatui Developers

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- rayon 1.12.0
- rayon-core 1.13.0

````text
Copyright (c) 2010 The Rust Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- reqwest 0.13.5 (by Sean McArthur)

````text
Copyright (c) 2016-2026 Sean McArthur

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

#### MIT License (MIT)

- rquickjs 0.15.0 (by Mees Delzenne, K.)

````text
MIT License

Copyright (c) 2020 Mees Delzenne
Copyright (c) 2025 Rquickjs Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- rquickjs-sys 0.15.0 (by Mees Delzenne)

````text
The MIT License (MIT)

Copyright (c) 2017-2026 Fabrice Bellard
Copyright (c) 2017-2024 Charlie Gordon
Copyright (c) 2023-2026 Ben Noordhuis
Copyright (c) 2023-2026 Saúl Ibarra Corretgé

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL
THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

#### MIT License (MIT)

- rustc-hash 2.1.3 (by The Rust Project Developers)

````text
Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- rustfft 6.4.1 (by Allen Welkie, Elliott Mahler)
- strength_reduce 0.2.4 (by Elliott Mahler)

````text
Copyright (c) 2015 The RustFFT Developers

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- rustls-pki-types 1.15.1

````text
Copyright (c) 2023 Dirkjan Ochtman <dirkjan@ochtman.nl>

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- safe_arch 1.2.0 (by Lokathor)

````text
MIT License

Copyright (c) 2023 Daniel "Lokathor" Gee.

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice (including the next paragraph) shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- same-file 1.0.6 (by Andrew Gallant)

````text
The MIT License (MIT)

Copyright (c) 2017 Andrew Gallant

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

#### MIT License (MIT)

- scopeguard 1.2.0 (by bluss)

````text
Copyright (c) 2016-2019 Ulrik Sverdrup "bluss" and scopeguard developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- sctp-proto 0.11.0 (by Rain Liu, Martin Algesten)

````text
MIT License

Copyright (c) 2021-2026 WebRTC.rs
Copyright (c) 2026 Martin Algesten

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- secret-service 6.0.0 (by Walther Chen)

````text
Copyright (c) 2025 secret-service Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- serde_urlencoded 0.7.1 (by Anthony Ramine)

````text
Copyright (c) 2016 Anthony Ramine

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- sharded-slab 0.1.7 (by Eliza Weisman)

````text
Copyright (c) 2019 Eliza Weisman

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

#### MIT License (MIT)

- signal-hook 0.3.18 (by Michal 'vorner' Vaner, Thomas Himmelstoss)
- signal-hook-mio 0.2.5 (by Michal 'vorner' Vaner, Thomas Himmelstoss)
- signal-hook-registry 1.4.8 (by Michal 'vorner' Vaner, Masaki Hara)

````text
Copyright (c) 2017 tokio-jsonrpc developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- simd-adler32 0.3.10 (by Marvin Countryman)

````text
MIT License

Copyright (c) [2021] [Marvin Countryman]

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- simdutf8 0.1.5 (by Hans Kratz)

````text
MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- siphasher 1.0.4 (by Frank Denis)

````text
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- slab 0.4.12 (by Carl Lerche)

````text
Copyright (c) 2019 Carl Lerche

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- smallvec 1.16.4 (by The Servo Project Developers)

````text
Copyright (c) 2018 The Servo Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- stable_deref_trait 1.2.1 (by Robert Grosse)

````text
Copyright (c) 2017 Robert Grosse

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- static_assertions 1.1.0 (by Nikolai Vazquez)

````text
MIT License

Copyright (c) 2017 Nikolai Vazquez

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- string-interner 0.20.0 (by Robbepop)

````text
MIT License

Copyright (c) 2020 by Robin Freyler

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- string_cache 0.11.0 (by The Servo Project Developers)

````text
Copyright (c) 2012-2013 Mozilla Foundation

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- strsim 0.11.1 (by Danny Guo, maxbachmann)

````text
The MIT License (MIT)

Copyright (c) 2015 Danny Guo
Copyright (c) 2016 Titus Wormer <tituswormer@gmail.com>
Copyright (c) 2018 Akash Kurdekar

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- strum 0.28.0 (by Peter Glotfelty)
- strum_macros 0.28.0 (by Peter Glotfelty)

````text
MIT License

Copyright (c) 2019 Peter Glotfelty

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- synstructure 0.14.0 (by Nika Layzell)

````text
Copyright 2016 Nika Layzell

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- tar 0.4.46 (by Alex Crichton)

````text
Copyright (c) The tar-rs Project Contributors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- task-local 0.1.1

````text
MIT License

Copyright (c) 2025 Bugen Zhao

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- tendril 0.5.1 (by Keegan McAllister, Simon Sapin, Chris Morgan)

````text
Copyright (c) 2015 Keegan McAllister

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- time 0.3.55 (by Jacob Pratt, Time contributors)
- time-core 0.1.9 (by Jacob Pratt, Time contributors)

````text
Copyright (c) Jacob Pratt et al.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- tokio 1.54.2 (by Tokio Contributors)
- tokio-stream 0.1.19 (by Tokio Contributors)
- tokio-util 0.7.20 (by Tokio Contributors)

````text
MIT License

Copyright (c) Tokio Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- tokio-macros 2.7.2 (by Tokio Contributors)

````text
MIT License

Copyright (c) 2019 Yoshua Wuyts
Copyright (c) Tokio Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- tokio-native-tls 0.3.1 (by Tokio Contributors)
- tracing 0.1.45 (by Eliza Weisman, Tokio Contributors)
- tracing-attributes 0.1.32 (by Tokio Contributors, Eliza Weisman, David Barsky)
- tracing-core 0.1.36 (by Tokio Contributors)
- tracing-log 0.2.0 (by Tokio Contributors)
- tracing-subscriber 0.3.24 (by Eliza Weisman, David Barsky, Tokio Contributors)

````text
Copyright (c) 2019 Tokio Contributors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- tokio-tungstenite 0.30.0 (by Daniel Abramov, Alexey Galakhov)

````text
Copyright (c) 2017 Daniel Abramov
Copyright (c) 2017 Alexey Galakhov

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

#### MIT License (MIT)

- tower 0.5.3 (by Tower Maintainers)
- tower-layer 0.3.3 (by Tower Maintainers)
- tower-service 0.3.3 (by Tower Maintainers)

````text
Copyright (c) 2019 Tower Contributors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- tower-http 0.6.11 (by Tower Maintainers)

````text
Copyright (c) 2019-2021 Tower Contributors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- tracing-core 0.1.36 (by Tokio Contributors)

````text
The MIT License (MIT)

Copyright (c) 2014 Mathijs van de Nes

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- transpose 0.2.3 (by Elliott Mahler)

````text
Copyright (c) 2022 The transpose Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- try-lock 0.2.5 (by Sean McArthur)

````text
Copyright (c) 2018-2023 Sean McArthur
Copyright (c) 2016 Alex Crichton

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

#### MIT License (MIT)

- tungstenite 0.30.0 (by Alexey Galakhov, Daniel Abramov)

````text
Copyright (c) 2017 Alexey Galakhov
Copyright (c) 2016 Jason Housley

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

#### MIT License (MIT)

- typenum 1.20.1

````text
The MIT License (MIT)

Copyright (c) 2014 Paho Lurie-Gregg

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- unicode-truncate 2.0.1 (by Aetf)

````text
Copyright (c) 2019 Aetf <aetf at unlimitedcodeworks dot xyz>

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- utf8parse 0.2.2 (by Joe Wilm, Christian Duerr)

````text
Copyright (c) 2016 Joe Wilm

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- uuid 1.29.3

````text
Copyright (c) 2014 The Rust Project Developers
Copyright (c) 2018 Ashley Mannix, Christopher Armstrong, Dylan DPC, Hunar Roop Kahlon

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- v4l 0.14.0 (by Christopher N. Hesse)

````text
MIT License

Copyright (c) 2020 Christopher N. Hesse.

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- want 0.3.2 (by Sean McArthur)

````text
Copyright (c) 2018-2019 Sean McArthur

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

#### MIT License (MIT)

- wide 1.7.1 (by Lokathor)

````text
MIT License

Copyright (c) 2020 Daniel "Lokathor" Gee

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### MIT License (MIT)

- winnow 1.0.5

````text
Permission is hereby granted, free of charge, to any person obtaining
a copy of this software and associated documentation files (the
"Software"), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to
permit persons to whom the Software is furnished to do so, subject to
the following conditions:

The above copyright notice and this permission notice shall be
included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE
LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION
WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- xattr 1.7.0 (by Steven Allen)

````text
Copyright (c) 2015 Steven Allen

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- zbus 6.6.0 (by Zeeshan Ali Khan)
- zbus_macros 6.6.0 (by Marc-André Lureau, Zeeshan Ali Khan)
- zbus_utils 6.2.0 (by Zeeshan Ali Khan, turbocooler)

````text
Copyright (c) 2024 Zeeshan Ali Khan & zbus contributors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- zcheapstr 1.4.0 (by Zeeshan Ali Khan)

````text
Copyright (c) 2026 Zeeshan Ali Khan & zcheapstr contributors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- zerocopy 0.8.63
- zerocopy-derive 0.8.63

````text
Copyright 2023 The Fuchsia Authors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- zeroize 1.9.1 (by The RustCrypto Project Developers)

````text
Copyright (c) 2018-2026 The RustCrypto Project Developers

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
````

#### MIT License (MIT)

- zruntime 0.2.2 (by Zeeshan Ali Khan)

````text
Copyright (c) 2026 Zeeshan Ali Khan & zruntime contributors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.

The broadcast channel (`src/broadcast.rs`), its tests (`src/tests/broadcast.rs`) and its
benchmark (`benches/broadcast.rs`) come from the async-broadcast crate
(https://github.com/smol-rs/async-broadcast), under the license above and this notice:

Copyright (c) 2020 Yoshua Wuyts, Stjepan Glavina & Zeeshan Ali Khan
````

#### MIT License (MIT)

- zune-core 0.5.6
- zune-jpeg 0.5.17 (by caleb)

````text
MIT License

Copyright (c) zune-image developers

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

#### Mozilla Public License 2.0 (MPL-2.0)

- option-ext 0.2.0 (by Simon Ochsenreither)

````text
Mozilla Public License Version 2.0
==================================

1. Definitions
--------------

1.1. "Contributor"
    means each individual or legal entity that creates, contributes to
    the creation of, or owns Covered Software.

1.2. "Contributor Version"
    means the combination of the Contributions of others (if any) used
    by a Contributor and that particular Contributor's Contribution.

1.3. "Contribution"
    means Covered Software of a particular Contributor.

1.4. "Covered Software"
    means Source Code Form to which the initial Contributor has attached
    the notice in Exhibit A, the Executable Form of such Source Code
    Form, and Modifications of such Source Code Form, in each case
    including portions thereof.

1.5. "Incompatible With Secondary Licenses"
    means

    (a) that the initial Contributor has attached the notice described
        in Exhibit B to the Covered Software; or

    (b) that the Covered Software was made available under the terms of
        version 1.1 or earlier of the License, but not also under the
        terms of a Secondary License.

1.6. "Executable Form"
    means any form of the work other than Source Code Form.

1.7. "Larger Work"
    means a work that combines Covered Software with other material, in
    a separate file or files, that is not Covered Software.

1.8. "License"
    means this document.

1.9. "Licensable"
    means having the right to grant, to the maximum extent possible,
    whether at the time of the initial grant or subsequently, any and
    all of the rights conveyed by this License.

1.10. "Modifications"
    means any of the following:

    (a) any file in Source Code Form that results from an addition to,
        deletion from, or modification of the contents of Covered
        Software; or

    (b) any new file in Source Code Form that contains any Covered
        Software.

1.11. "Patent Claims" of a Contributor
    means any patent claim(s), including without limitation, method,
    process, and apparatus claims, in any patent Licensable by such
    Contributor that would be infringed, but for the grant of the
    License, by the making, using, selling, offering for sale, having
    made, import, or transfer of either its Contributions or its
    Contributor Version.

1.12. "Secondary License"
    means either the GNU General Public License, Version 2.0, the GNU
    Lesser General Public License, Version 2.1, the GNU Affero General
    Public License, Version 3.0, or any later versions of those
    licenses.

1.13. "Source Code Form"
    means the form of the work preferred for making modifications.

1.14. "You" (or "Your")
    means an individual or a legal entity exercising rights under this
    License. For legal entities, "You" includes any entity that
    controls, is controlled by, or is under common control with You. For
    purposes of this definition, "control" means (a) the power, direct
    or indirect, to cause the direction or management of such entity,
    whether by contract or otherwise, or (b) ownership of more than
    fifty percent (50%) of the outstanding shares or beneficial
    ownership of such entity.

2. License Grants and Conditions
--------------------------------

2.1. Grants

Each Contributor hereby grants You a world-wide, royalty-free,
non-exclusive license:

(a) under intellectual property rights (other than patent or trademark)
    Licensable by such Contributor to use, reproduce, make available,
    modify, display, perform, distribute, and otherwise exploit its
    Contributions, either on an unmodified basis, with Modifications, or
    as part of a Larger Work; and

(b) under Patent Claims of such Contributor to make, use, sell, offer
    for sale, have made, import, and otherwise transfer either its
    Contributions or its Contributor Version.

2.2. Effective Date

The licenses granted in Section 2.1 with respect to any Contribution
become effective for each Contribution on the date the Contributor first
distributes such Contribution.

2.3. Limitations on Grant Scope

The licenses granted in this Section 2 are the only rights granted under
this License. No additional rights or licenses will be implied from the
distribution or licensing of Covered Software under this License.
Notwithstanding Section 2.1(b) above, no patent license is granted by a
Contributor:

(a) for any code that a Contributor has removed from Covered Software;
    or

(b) for infringements caused by: (i) Your and any other third party's
    modifications of Covered Software, or (ii) the combination of its
    Contributions with other software (except as part of its Contributor
    Version); or

(c) under Patent Claims infringed by Covered Software in the absence of
    its Contributions.

This License does not grant any rights in the trademarks, service marks,
or logos of any Contributor (except as may be necessary to comply with
the notice requirements in Section 3.4).

2.4. Subsequent Licenses

No Contributor makes additional grants as a result of Your choice to
distribute the Covered Software under a subsequent version of this
License (see Section 10.2) or under the terms of a Secondary License (if
permitted under the terms of Section 3.3).

2.5. Representation

Each Contributor represents that the Contributor believes its
Contributions are its original creation(s) or it has sufficient rights
to grant the rights to its Contributions conveyed by this License.

2.6. Fair Use

This License is not intended to limit any rights You have under
applicable copyright doctrines of fair use, fair dealing, or other
equivalents.

2.7. Conditions

Sections 3.1, 3.2, 3.3, and 3.4 are conditions of the licenses granted
in Section 2.1.

3. Responsibilities
-------------------

3.1. Distribution of Source Form

All distribution of Covered Software in Source Code Form, including any
Modifications that You create or to which You contribute, must be under
the terms of this License. You must inform recipients that the Source
Code Form of the Covered Software is governed by the terms of this
License, and how they can obtain a copy of this License. You may not
attempt to alter or restrict the recipients' rights in the Source Code
Form.

3.2. Distribution of Executable Form

If You distribute Covered Software in Executable Form then:

(a) such Covered Software must also be made available in Source Code
    Form, as described in Section 3.1, and You must inform recipients of
    the Executable Form how they can obtain a copy of such Source Code
    Form by reasonable means in a timely manner, at a charge no more
    than the cost of distribution to the recipient; and

(b) You may distribute such Executable Form under the terms of this
    License, or sublicense it under different terms, provided that the
    license for the Executable Form does not attempt to limit or alter
    the recipients' rights in the Source Code Form under this License.

3.3. Distribution of a Larger Work

You may create and distribute a Larger Work under terms of Your choice,
provided that You also comply with the requirements of this License for
the Covered Software. If the Larger Work is a combination of Covered
Software with a work governed by one or more Secondary Licenses, and the
Covered Software is not Incompatible With Secondary Licenses, this
License permits You to additionally distribute such Covered Software
under the terms of such Secondary License(s), so that the recipient of
the Larger Work may, at their option, further distribute the Covered
Software under the terms of either this License or such Secondary
License(s).

3.4. Notices

You may not remove or alter the substance of any license notices
(including copyright notices, patent notices, disclaimers of warranty,
or limitations of liability) contained within the Source Code Form of
the Covered Software, except that You may alter any license notices to
the extent required to remedy known factual inaccuracies.

3.5. Application of Additional Terms

You may choose to offer, and to charge a fee for, warranty, support,
indemnity or liability obligations to one or more recipients of Covered
Software. However, You may do so only on Your own behalf, and not on
behalf of any Contributor. You must make it absolutely clear that any
such warranty, support, indemnity, or liability obligation is offered by
You alone, and You hereby agree to indemnify every Contributor for any
liability incurred by such Contributor as a result of warranty, support,
indemnity or liability terms You offer. You may include additional
disclaimers of warranty and limitations of liability specific to any
jurisdiction.

4. Inability to Comply Due to Statute or Regulation
---------------------------------------------------

If it is impossible for You to comply with any of the terms of this
License with respect to some or all of the Covered Software due to
statute, judicial order, or regulation then You must: (a) comply with
the terms of this License to the maximum extent possible; and (b)
describe the limitations and the code they affect. Such description must
be placed in a text file included with all distributions of the Covered
Software under this License. Except to the extent prohibited by statute
or regulation, such description must be sufficiently detailed for a
recipient of ordinary skill to be able to understand it.

5. Termination
--------------

5.1. The rights granted under this License will terminate automatically
if You fail to comply with any of its terms. However, if You become
compliant, then the rights granted under this License from a particular
Contributor are reinstated (a) provisionally, unless and until such
Contributor explicitly and finally terminates Your grants, and (b) on an
ongoing basis, if such Contributor fails to notify You of the
non-compliance by some reasonable means prior to 60 days after You have
come back into compliance. Moreover, Your grants from a particular
Contributor are reinstated on an ongoing basis if such Contributor
notifies You of the non-compliance by some reasonable means, this is the
first time You have received notice of non-compliance with this License
from such Contributor, and You become compliant prior to 30 days after
Your receipt of the notice.

5.2. If You initiate litigation against any entity by asserting a patent
infringement claim (excluding declaratory judgment actions,
counter-claims, and cross-claims) alleging that a Contributor Version
directly or indirectly infringes any patent, then the rights granted to
You by any and all Contributors for the Covered Software under Section
2.1 of this License shall terminate.

5.3. In the event of termination under Sections 5.1 or 5.2 above, all
end user license agreements (excluding distributors and resellers) which
have been validly granted by You or Your distributors under this License
prior to termination shall survive termination.

************************************************************************
*                                                                      *
*  6. Disclaimer of Warranty                                           *
*  -------------------------                                           *
*                                                                      *
*  Covered Software is provided under this License on an "as is"       *
*  basis, without warranty of any kind, either expressed, implied, or  *
*  statutory, including, without limitation, warranties that the       *
*  Covered Software is free of defects, merchantable, fit for a        *
*  particular purpose or non-infringing. The entire risk as to the     *
*  quality and performance of the Covered Software is with You.        *
*  Should any Covered Software prove defective in any respect, You     *
*  (not any Contributor) assume the cost of any necessary servicing,   *
*  repair, or correction. This disclaimer of warranty constitutes an   *
*  essential part of this License. No use of any Covered Software is   *
*  authorized under this License except under this disclaimer.         *
*                                                                      *
************************************************************************

************************************************************************
*                                                                      *
*  7. Limitation of Liability                                          *
*  --------------------------                                          *
*                                                                      *
*  Under no circumstances and under no legal theory, whether tort      *
*  (including negligence), contract, or otherwise, shall any           *
*  Contributor, or anyone who distributes Covered Software as          *
*  permitted above, be liable to You for any direct, indirect,         *
*  special, incidental, or consequential damages of any character      *
*  including, without limitation, damages for lost profits, loss of    *
*  goodwill, work stoppage, computer failure or malfunction, or any    *
*  and all other commercial damages or losses, even if such party      *
*  shall have been informed of the possibility of such damages. This   *
*  limitation of liability shall not apply to liability for death or   *
*  personal injury resulting from such party's negligence to the       *
*  extent applicable law prohibits such limitation. Some               *
*  jurisdictions do not allow the exclusion or limitation of           *
*  incidental or consequential damages, so this exclusion and          *
*  limitation may not apply to You.                                    *
*                                                                      *
************************************************************************

8. Litigation
-------------

Any litigation relating to this License may be brought only in the
courts of a jurisdiction where the defendant maintains its principal
place of business and such litigation shall be governed by laws of that
jurisdiction, without reference to its conflict-of-law provisions.
Nothing in this Section shall prevent a party's ability to bring
cross-claims or counter-claims.

9. Miscellaneous
----------------

This License represents the complete agreement concerning the subject
matter hereof. If any provision of this License is held to be
unenforceable, such provision shall be reformed only to the extent
necessary to make it enforceable. Any law or regulation which provides
that the language of a contract shall be construed against the drafter
shall not be used to construe this License against a Contributor.

10. Versions of the License
---------------------------

10.1. New Versions

Mozilla Foundation is the license steward. Except as provided in Section
10.3, no one other than the license steward has the right to modify or
publish new versions of this License. Each version will be given a
distinguishing version number.

10.2. Effect of New Versions

You may distribute the Covered Software under the terms of the version
of the License under which You originally received the Covered Software,
or under the terms of any subsequent version published by the license
steward.

10.3. Modified Versions

If you create software not governed by this License, and you want to
create a new license for such software, you may create and use a
modified version of this License if you rename the license and remove
any references to the name of the license steward (except to note that
such modified license differs from this License).

10.4. Distributing Source Code Form that is Incompatible With Secondary
Licenses

If You choose to distribute Source Code Form that is Incompatible With
Secondary Licenses under the terms of this version of the License, the
notice described in Exhibit B of this License must be attached.

Exhibit A - Source Code Form License Notice
-------------------------------------------

  This Source Code Form is subject to the terms of the Mozilla Public
  License, v. 2.0. If a copy of the MPL was not distributed with this
  file, You can obtain one at https://mozilla.org/MPL/2.0/.

If it is not possible or desirable to put the notice in a particular
file, then You may include the notice in a location (such as a LICENSE
file in a relevant directory) where a recipient would be likely to look
for such a notice.

You may add additional accurate notices of copyright ownership.

Exhibit B - "Incompatible With Secondary Licenses" Notice
---------------------------------------------------------

  This Source Code Form is "Incompatible With Secondary Licenses", as
  defined by the Mozilla Public License, v. 2.0.
````

#### Unicode License v3 (Unicode-3.0)

- icu_collections 2.4.0 (by The ICU4X Project Developers)
- icu_list 2.4.0 (by The ICU4X Project Developers)
- icu_list_data 2.4.0 (by The ICU4X Project Developers)
- icu_locale_core 2.4.0 (by The ICU4X Project Developers)
- icu_locale_fallback 2.4.0 (by The ICU4X Project Developers)
- icu_locale_fallback_data 2.4.0 (by The ICU4X Project Developers)
- icu_normalizer 2.4.0 (by The ICU4X Project Developers)
- icu_normalizer_data 2.4.0 (by The ICU4X Project Developers)
- icu_properties 2.4.0 (by The ICU4X Project Developers)
- icu_properties_data 2.4.0 (by The ICU4X Project Developers)
- icu_provider 2.4.0 (by The ICU4X Project Developers)
- litemap 0.8.3 (by The ICU4X Project Developers)
- potential_utf 0.1.6 (by The ICU4X Project Developers)
- tinystr 0.8.5 (by The ICU4X Project Developers)
- writeable 0.6.4 (by The ICU4X Project Developers)
- yoke 0.8.4 (by Manish Goregaokar)
- yoke-derive 0.8.4 (by Manish Goregaokar)
- zerofrom 0.1.8 (by The ICU4X Project Developers)
- zerofrom-derive 0.1.8 (by Manish Goregaokar)
- zerotrie 0.2.5 (by The ICU4X Project Developers)
- zerovec 0.11.9 (by The ICU4X Project Developers)
- zerovec-derive 0.11.7 (by Manish Goregaokar)

````text
UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 2020-2024 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.

SPDX-License-Identifier: Unicode-3.0

—

Portions of ICU4X may have been adapted from ICU4C and/or ICU4J.
ICU 1.8.1 to ICU 57.1 © 1995-2016 International Business Machines Corporation and others.
````

#### Unicode License v3 (Unicode-3.0)

- unicode-ident 1.0.27 (by David Tolnay)

````text
UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 1991-2023 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.
````

#### The Unlicense (Unlicense)

- ksni 0.3.7 (by iovxw)

````text
This is free and unencumbered software released into the public domain.

Anyone is free to copy, modify, publish, use, compile, sell, or
distribute this software, either in source code form or as a compiled
binary, for any purpose, commercial or non-commercial, and by any
means.

In jurisdictions that recognize copyright laws, the author or authors
of this software dedicate any and all copyright interest in the
software to the public domain. We make this dedication for the benefit
of the public at large and to the detriment of our heirs and
successors. We intend this dedication to be an overt act of
relinquishment in perpetuity of all present and future rights to this
software under copyright law.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
IN NO EVENT SHALL THE AUTHORS BE LIABLE FOR ANY CLAIM, DAMAGES OR
OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE,
ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR
OTHER DEALINGS IN THE SOFTWARE.

For more information, please refer to <http://unlicense.org/>
````

#### zlib License (Zlib)

- foldhash 0.2.0 (by Orson Peters)

````text
Copyright (c) 2024 Orson Peters

This software is provided 'as-is', without any express or implied warranty. In
no event will the authors be held liable for any damages arising from the use of
this software.

Permission is granted to anyone to use this software for any purpose, including
commercial applications, and to alter it and redistribute it freely, subject to
the following restrictions:

1. The origin of this software must not be misrepresented; you must not claim
    that you wrote the original software. If you use this software in a product,
    an acknowledgment in the product documentation would be appreciated but is
    not required.

2. Altered source versions must be plainly marked as such, and must not be
    misrepresented as being the original software.

3. This notice may not be removed or altered from any source distribution.
````

#### zlib License (Zlib)

- zlib-rs 0.6.8

````text
(C) 2024 Trifecta Tech Foundation

This software is provided 'as-is', without any express or implied
warranty. In no event will the authors be held liable for any damages
arising from the use of this software.

Permission is granted to anyone to use this software for any purpose,
including commercial applications, and to alter it and redistribute it
freely, subject to the following restrictions:

1. The origin of this software must not be misrepresented; you must not
   claim that you wrote the original software. If you use this software
   in a product, an acknowledgment in the product documentation would be
   appreciated but is not required.

2. Altered source versions must be plainly marked as such, and must not be
   misrepresented as being the original software.

3. This notice may not be removed or altered from any source distribution.
````

### Licence and NOTICE files inside crates

Code or data a crate carries under its own licence (vendored C
libraries, Unicode tables) and Apache-2.0 NOTICE files.

#### openh264-sys2 0.9.10: upstream/LICENSE

````text
Copyright (c) 2013, Cisco Systems
All rights reserved.

Redistribution and use in source and binary forms, with or without modification,
are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright notice, this
  list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright notice, this
  list of conditions and the following disclaimer in the documentation and/or
  other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
````

#### opusic-sys 0.7.7: opus/COPYING

````text
Copyright 2001-2023 Xiph.Org, Skype Limited, Octasic,
                    Jean-Marc Valin, Timothy B. Terriberry,
                    CSIRO, Gregory Maxwell, Mark Borgerding,
                    Erik de Castro Lopo, Mozilla, Amazon

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:

- Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.

- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.

- Neither the name of Internet Society, IETF or IETF Trust, nor the
names of specific contributors, may be used to endorse or promote
products derived from this software without specific prior written
permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
``AS IS'' AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER
OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL,
EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO,
PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR
PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF
LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING
NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

Opus is subject to the royalty-free patent licenses which are
specified at:

Xiph.Org Foundation:
https://datatracker.ietf.org/ipr/1524/

Microsoft Corporation:
https://datatracker.ietf.org/ipr/1914/

Broadcom Corporation:
https://datatracker.ietf.org/ipr/1526/
````

#### regex-syntax 0.8.12: src/unicode_tables/LICENSE-UNICODE

````text
UNICODE, INC. LICENSE AGREEMENT - DATA FILES AND SOFTWARE

Unicode Data Files include all data files under the directories
http://www.unicode.org/Public/, http://www.unicode.org/reports/,
http://www.unicode.org/cldr/data/, http://source.icu-project.org/repos/icu/, and
http://www.unicode.org/utility/trac/browser/.

Unicode Data Files do not include PDF online code charts under the
directory http://www.unicode.org/Public/.

Software includes any source code published in the Unicode Standard
or under the directories
http://www.unicode.org/Public/, http://www.unicode.org/reports/,
http://www.unicode.org/cldr/data/, http://source.icu-project.org/repos/icu/, and
http://www.unicode.org/utility/trac/browser/.

NOTICE TO USER: Carefully read the following legal agreement.
BY DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING UNICODE INC.'S
DATA FILES ("DATA FILES"), AND/OR SOFTWARE ("SOFTWARE"),
YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT.
IF YOU DO NOT AGREE, DO NOT DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE
THE DATA FILES OR SOFTWARE.

COPYRIGHT AND PERMISSION NOTICE

Copyright © 1991-2018 Unicode, Inc. All rights reserved.
Distributed under the Terms of Use in http://www.unicode.org/copyright.html.

Permission is hereby granted, free of charge, to any person obtaining
a copy of the Unicode data files and any associated documentation
(the "Data Files") or Unicode software and any associated documentation
(the "Software") to deal in the Data Files or Software
without restriction, including without limitation the rights to use,
copy, modify, merge, publish, distribute, and/or sell copies of
the Data Files or Software, and to permit persons to whom the Data Files
or Software are furnished to do so, provided that either
(a) this copyright and permission notice appear with all copies
of the Data Files or Software, or
(b) this copyright and permission notice appear in associated
Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT OF THIRD PARTY RIGHTS.
IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS
NOTICE BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL
DAMAGES, OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE,
DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER
TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR
PERFORMANCE OF THE DATA FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder
shall not be used in advertising or otherwise to promote the sale,
use or other dealings in these Data Files or Software without prior
written authorization of the copyright holder.
````

#### rquickjs-sys 0.15.0: quickjs/LICENSE

````text
The MIT License (MIT)

Copyright (c) 2017-2026 Fabrice Bellard
Copyright (c) 2017-2024 Charlie Gordon
Copyright (c) 2023-2026 Ben Noordhuis
Copyright (c) 2023-2026 Saúl Ibarra Corretgé

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL
THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

#### rquickjs-sys 0.15.0: vendor/wasi-libc/NOTICE.md

````text
# Vendored wasi-libc

`include/` and `lib/libc.a` in this directory are vendored from the
wasi-sdk-24 release (`wasi-sysroot-24.0.tar.gz`,
sha256 `35172f7d2799485b15a46b1d87f50a585d915ec662080f005d99153a50888f08`)
by `scripts/vendor-wasm-libc.sh`. Do not hand-edit them; re-run the script.

- `lib/libc.a`: the wasm32-wasi build of wasi-libc, unmodified.
- `include/`: the subset of wasi-libc's public headers that quickjs's C
  sources need to compile against `libc.a` for `wasm32-unknown-unknown`.
  `wasi/api.h` carries one commented-out `#error` (see the patch step in
  `vendor-wasm-libc.sh`) so it can be included outside an actual wasi
  target; the rest are otherwise unmodified aside from the provenance
  comment the script prepends to each file.

wasi-libc is licensed MIT / Apache-2.0 WITH LLVM-exception / Apache-2.0
(https://github.com/WebAssembly/wasi-libc/blob/main/LICENSE); wasi-sdk,
which builds and publishes this compiled artifact, is Apache-2.0 WITH
LLVM-exception (https://github.com/WebAssembly/wasi-sdk/blob/main/LICENSE).
Both are permissive with no copyleft terms; only `libc.a`'s object code and
the headers above are vendored here, not wasi-sdk's clang/LLVM toolchain.

To update: bump `WASI_SDK_VERSION_MAJOR`/`MINOR` and `WASI_SYSROOT_SHA256`
at the top of `vendor-wasm-libc.sh` (the checksum is published on the
release page, https://github.com/WebAssembly/wasi-sdk/releases/tag/wasi-sdk-<major>),
then re-run `sh scripts/vendor-wasm-libc.sh` from the repo root.
````

#### tracing-core 0.1.36: src/spin/LICENSE

````text
The MIT License (MIT)

Copyright (c) 2014 Mathijs van de Nes

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

## JavaScript in the Loop page host

`desktop/vendor/fluid-loader/fluid-loader.js`, compiled into OST
desktop, bundles the open-source Fluid Framework packages Teams uses to
host Loop pages (the container loader, the dependency synthesizer and
ODSP's share-link URL resolver, Fluid Framework 2.118.1, Copyright (c)
Microsoft Corporation and contributors, MIT) and their dependencies.
Their licence comments are also kept at the end of the bundle. Loop's
page container and the ODSP driver it runs with are not bundled: they
are loaded from Microsoft's CDN (res.cdn.office.net) at run time, as
Teams loads them.

Written by third_party_licenses.py from package-lock.json and the
packages' own files. The packages fluid-loader.js is bundled from:

- @fluid-internal/client-utils 2.118.1 (MIT)
- @fluidframework/container-definitions 2.118.1 (MIT)
- @fluidframework/container-loader 2.118.1 (MIT)
- @fluidframework/core-interfaces 2.118.1 (MIT)
- @fluidframework/core-utils 2.118.1 (MIT)
- @fluidframework/driver-base 2.118.1 (MIT)
- @fluidframework/driver-definitions 2.118.1 (MIT)
- @fluidframework/driver-utils 2.118.1 (MIT)
- @fluidframework/odsp-doclib-utils 2.118.1 (MIT)
- @fluidframework/odsp-driver 2.118.1 (MIT)
- @fluidframework/odsp-driver-definitions 2.118.1 (MIT)
- @fluidframework/synthesize 2.118.1 (MIT)
- @fluidframework/telemetry-utils 2.118.1 (MIT)
- @socket.io/component-emitter 3.1.2 (MIT)
- @types/events_pkg 3.0.3 (MIT)
- available-typed-arrays 1.0.7 (MIT)
- base64-js 1.5.1 (MIT)
- buffer 6.0.3 (MIT)
- call-bind 1.0.9 (MIT)
- call-bind-apply-helpers 1.0.2 (MIT)
- call-bound 1.0.4 (MIT)
- debug 4.4.3 (MIT)
- define-data-property 1.1.4 (MIT)
- double-ended-queue 2.1.0-0 (MIT)
- dunder-proto 1.0.1 (MIT)
- engine.io-client 6.6.8 (MIT)
- engine.io-parser 5.2.3 (MIT)
- es-define-property 1.0.1 (MIT)
- es-errors 1.3.0 (MIT)
- es-object-atoms 1.1.2 (MIT)
- events_pkg 3.3.0 (MIT)
- for-each 0.3.5 (MIT)
- function-bind 1.1.2 (MIT)
- get-intrinsic 1.3.0 (MIT)
- get-proto 1.0.1 (MIT)
- gopd 1.2.0 (MIT)
- has-property-descriptors 1.0.2 (MIT)
- has-symbols 1.1.0 (MIT)
- has-tostringtag 1.0.2 (MIT)
- hasown 2.0.4 (MIT)
- ieee754 1.2.1 (BSD-3-Clause)
- inherits 2.0.4 (ISC)
- is-callable 1.2.7 (MIT)
- is-typed-array 1.1.15 (MIT)
- isarray 2.0.5 (MIT)
- lz4js 0.2.0 (ISC)
- math-intrinsics 1.1.0 (MIT)
- ms 2.1.3 (MIT)
- possible-typed-array-names 1.1.0 (MIT)
- safe-buffer 5.2.1 (MIT)
- set-function-length 1.2.2 (MIT)
- sha.js 2.4.12 ((MIT AND BSD-3-Clause))
- socket.io-client 4.8.4 (MIT)
- socket.io-parser 4.2.7 (MIT)
- to-buffer 1.2.2 (MIT)
- typed-array-buffer 1.0.3 (MIT)
- uuid 11.1.1 (MIT)
- which-typed-array 1.1.24 (MIT)
- ws 8.23.0 (MIT)
- xmlhttprequest-ssl 2.1.2 (see below)

### @fluid-internal/client-utils 2.118.1 (MIT), @fluidframework/container-definitions 2.118.1 (MIT), @fluidframework/container-loader 2.118.1 (MIT), @fluidframework/core-interfaces 2.118.1 (MIT), @fluidframework/core-utils 2.118.1 (MIT), @fluidframework/driver-base 2.118.1 (MIT), @fluidframework/driver-definitions 2.118.1 (MIT), @fluidframework/driver-utils 2.118.1 (MIT), @fluidframework/odsp-doclib-utils 2.118.1 (MIT), @fluidframework/odsp-driver 2.118.1 (MIT), @fluidframework/odsp-driver-definitions 2.118.1 (MIT), @fluidframework/synthesize 2.118.1 (MIT), @fluidframework/telemetry-utils 2.118.1 (MIT)

````text
Copyright (c) Microsoft Corporation and contributors. All rights reserved.

MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED *AS IS*, WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### @socket.io/component-emitter 3.1.2 (MIT)

````text
(The MIT License)

Copyright (c) 2014 Component contributors <dev@component.io>

Permission is hereby granted, free of charge, to any person
obtaining a copy of this software and associated documentation
files (the "Software"), to deal in the Software without
restriction, including without limitation the rights to use,
copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the
Software is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice shall be
included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES
OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT
HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR
OTHER DEALINGS IN THE SOFTWARE.
````

### @types/events_pkg 3.0.3 (MIT)

````text
MIT License

    Copyright (c) Microsoft Corporation.

    Permission is hereby granted, free of charge, to any person obtaining a copy
    of this software and associated documentation files (the "Software"), to deal
    in the Software without restriction, including without limitation the rights
    to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
    copies of the Software, and to permit persons to whom the Software is
    furnished to do so, subject to the following conditions:

    The above copyright notice and this permission notice shall be included in all
    copies or substantial portions of the Software.

    THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
    IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
    FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
    AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
    LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
    OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
    SOFTWARE
````

### available-typed-arrays 1.0.7 (MIT)

````text
MIT License

Copyright (c) 2020 Inspect JS

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### base64-js 1.5.1 (MIT)

````text
The MIT License (MIT)

Copyright (c) 2014 Jameson Little

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

### buffer 6.0.3 (MIT)

````text
The MIT License (MIT)

Copyright (c) Feross Aboukhadijeh, and other contributors.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

### call-bind 1.0.9 (MIT), get-intrinsic 1.3.0 (MIT)

````text
MIT License

Copyright (c) 2020 Jordan Harband

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### call-bind-apply-helpers 1.0.2 (MIT), call-bound 1.0.4 (MIT), es-define-property 1.0.1 (MIT), es-errors 1.3.0 (MIT), es-object-atoms 1.1.2 (MIT), possible-typed-array-names 1.1.0 (MIT)

````text
MIT License

Copyright (c) 2024 Jordan Harband

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### debug 4.4.3 (MIT)

````text
(The MIT License)

Copyright (c) 2014-2017 TJ Holowaychuk <tj@vision-media.ca>
Copyright (c) 2018-2021 Josh Junon

Permission is hereby granted, free of charge, to any person obtaining a copy of this software
and associated documentation files (the 'Software'), to deal in the Software without restriction,
including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense,
and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so,
subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial
portions of the Software.

THE SOFTWARE IS PROVIDED 'AS IS', WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT
LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
````

### define-data-property 1.1.4 (MIT), typed-array-buffer 1.0.3 (MIT)

````text
MIT License

Copyright (c) 2023 Jordan Harband

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### double-ended-queue 2.1.0-0 (MIT)

````text
Copyright (c) 2013 Petka Antonov

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:</p>

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.  IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

### dunder-proto 1.0.1 (MIT), math-intrinsics 1.1.0 (MIT)

````text
MIT License

Copyright (c) 2024 ECMAScript Shims

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### engine.io-client 6.6.8 (MIT), engine.io-parser 5.2.3 (MIT)

````text
(The MIT License)

Copyright (c) 2014-present Guillermo Rauch and Socket.IO contributors

Permission is hereby granted, free of charge, to any person obtaining
a copy of this software and associated documentation files (the
'Software'), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to
permit persons to whom the Software is furnished to do so, subject to
the following conditions:

The above copyright notice and this permission notice shall be
included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED 'AS IS', WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT,
TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
````

### events_pkg 3.3.0 (MIT)

````text
MIT

Copyright Joyent, Inc. and other Node contributors.

Permission is hereby granted, free of charge, to any person obtaining a
copy of this software and associated documentation files (the
"Software"), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to permit
persons to whom the Software is furnished to do so, subject to the
following conditions:

The above copyright notice and this permission notice shall be included
in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN
NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE
USE OR OTHER DEALINGS IN THE SOFTWARE.
````

### for-each 0.3.5 (MIT)

````text
The MIT License (MIT)

Copyright (c) 2012 Raynos.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### function-bind 1.1.2 (MIT)

````text
Copyright (c) 2013 Raynos.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

### get-proto 1.0.1 (MIT)

````text
MIT License

Copyright (c) 2025 Jordan Harband

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### gopd 1.2.0 (MIT)

````text
MIT License

Copyright (c) 2022 Jordan Harband

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### has-property-descriptors 1.0.2 (MIT)

````text
MIT License

Copyright (c) 2022 Inspect JS

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### has-symbols 1.1.0 (MIT)

````text
MIT License

Copyright (c) 2016 Jordan Harband

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### has-tostringtag 1.0.2 (MIT)

````text
MIT License

Copyright (c) 2021 Inspect JS

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### hasown 2.0.4 (MIT), set-function-length 1.2.2 (MIT)

````text
MIT License

Copyright (c) Jordan Harband and contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### ieee754 1.2.1 (BSD-3-Clause)

````text
Copyright 2008 Fair Oaks Labs, Inc.

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
````

### inherits 2.0.4 (ISC)

````text
The ISC License

Copyright (c) Isaac Z. Schlueter

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH
REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND
FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT,
INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM
LOSS OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR
OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR
PERFORMANCE OF THIS SOFTWARE.
````

### is-callable 1.2.7 (MIT), is-typed-array 1.1.15 (MIT), which-typed-array 1.1.24 (MIT)

````text
The MIT License (MIT)

Copyright (c) 2015 Jordan Harband

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### isarray 2.0.5 (MIT)

````text
MIT License

Copyright (c) 2013 Julian Gruber <julian@juliangruber.com>

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### lz4js 0.2.0 (ISC)

````text
lz4js ships no licence file. Its package.json gives the licence as ISC and the author as John Chadwick.
````

### ms 2.1.3 (MIT)

````text
The MIT License (MIT)

Copyright (c) 2020 Vercel, Inc.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### safe-buffer 5.2.1 (MIT)

````text
The MIT License (MIT)

Copyright (c) Feross Aboukhadijeh

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

### sha.js 2.4.12 ((MIT AND BSD-3-Clause))

````text
Copyright (c) 2013-2018 sha.js contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.


Copyright (c) 1998 - 2009, Paul Johnston & Contributors
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

Redistributions of source code must retain the above copyright notice, this
list of conditions and the following disclaimer.

Redistributions in binary form must reproduce the above copyright notice, this
list of conditions and the following disclaimer in the documentation and/or
other materials provided with the distribution.

Neither the name of the author nor the names of its contributors may be used to
endorse or promote products derived from this software without specific prior
written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
````

### socket.io-client 4.8.4 (MIT)

````text
The MIT License (MIT)

Copyright (c) 2014-present Guillermo Rauch and Socket.IO contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

### socket.io-parser 4.2.7 (MIT)

````text
(The MIT License)

Copyright (c) 2014-present Guillermo Rauch and Socket.IO contributors

Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the 'Software'), to deal in
the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software is furnished to do so,
subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED 'AS IS', WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS
FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER
IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN
CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
````

### to-buffer 1.2.2 (MIT)

````text
The MIT License (MIT)

Copyright (c) 2016 Mathias Buus

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
````

### uuid 11.1.1 (MIT)

````text
The MIT License (MIT)

Copyright (c) 2010-2020 Robert Kieffer and other contributors

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
````

### ws 8.23.0 (MIT)

````text
Copyright (c) 2011 Einar Otto Stangvik <einaros@gmail.com>
Copyright (c) 2013 Arnout Kazemier and contributors
Copyright (c) 2016 Luigi Pinca and contributors

Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the "Software"), to deal in
the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software is furnished to do so,
subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS
FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER
IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN
CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
````

### xmlhttprequest-ssl 2.1.2 (see the package)

````text
Copyright (c) 2010 passive.ly LLC

 Permission is hereby granted, free of charge, to any person
 obtaining a copy of this software and associated documentation
 files (the "Software"), to deal in the Software without
 restriction, including without limitation the rights to use,
 copy, modify, merge, publish, distribute, sublicense, and/or sell
 copies of the Software, and to permit persons to whom the
 Software is furnished to do so, subject to the following
 conditions:

 The above copyright notice and this permission notice shall be
 included in all copies or substantial portions of the Software.

 THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
 EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES
 OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
 NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT
 HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
 WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
 FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR
 OTHER DEALINGS IN THE SOFTWARE.
````

## Machine-learning model

OST desktop has MediaPipe Selfie Segmentation, landscape
(`selfie_segmentation_landscape.onnx`, the person segmentation for video
background effects) compiled in: by Google (MediaPipe), as exported to
ONNX in https://huggingface.co/onnx-community/mediapipe_selfie_segmentation_landscape,
under the Apache License 2.0 (its text is with the crates above, under
Apache-2.0). The voice isolation and sign language detection models are
not shipped: OST downloads them on first use (vfx/NOTICE.md).

## Bundled assets

Paths are relative to desktop/assets.

| Asset | Source | License |
|---|---|---|
| `icons/*.svg` named in `icons/fluent-sources.tsv` | [Fluent UI System Icons](https://github.com/microsoft/fluentui-system-icons): each one is an upstream SVG of a pinned release and commit (releases 1.1.135 to 1.1.347; most are 1.1.347), byte for byte or with only its size and viewBox or its fill colour changed, as `icons/fluent-sources.tsv` lists (`desktop/fluent_icons.py` checks every icon has a source and rebuilds them from upstream). An icon from a release before 1.1.347 is the drawing Teams still shows | MIT, see `icons/LICENSE` |
| `icons/fmt-discard.svg`, `icons/fmt-rule.svg`, `icons/call-recording-ring.svg`, `icons/flyout-mic-off-16.svg` | [Fluent UI](https://github.com/microsoft/fluentui) Northstar's TrashCan, HorizontalRule, CallRecording and MicOff icons, as Teams draws them in its formatting bar, meeting bar and device flyout: their paths are those of `@fluentui/react-icons-northstar` 0.71.4 (microsoft/fluentui commit 461eb5e4be0dd97b55fec08589048f091a2d67a8). No Fluent UI System Icons file draws them the same | MIT, see `icons/LICENSE-fluentui` (its note on fonts and icons that Fluent UI React references points to Microsoft's Fluent UI assets licence) |
| `icons/eyedropper-cursor.svg` | Green Screen's colour picker cursor as Teams draws it: an eyedropper like Fluent's, larger and with a white barrel. No Fluent UI System Icons file draws it the same; copied from the Teams client. Not covered by an open-source licence; review before redistributing | Microsoft |
| `icons/ai-copilot.svg`, `icons/ai-facilitator.svg` | The Copilot and Facilitator glyphs of Teams' "Meeting AI" menu, copied from the Teams client so the menu looks the same. The Copilot mark is Microsoft's. Not covered by an open-source licence; review before redistributing | Microsoft |
| `icons/slash-status-20.svg`, `icons/slash-meet-now-20.svg` | The status and Meet now glyphs of Teams' compose slash commands (/available, /away, /brb, /busy, /dnd, /offline, /reset and /meetnow), copied from the Teams client so the command list looks the same. No Fluent UI System Icons file draws them the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `icons/window-pop-in-20.svg` | The Pop in glyph of Teams' popped-out live captions window, copied from the Teams client so the window looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `lobby/guest-*.svg` | The eight avatars Teams gives a guest its join shield flagged, copied from the Teams web client so the lobby looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `dialogs/meeting-lock*.svg`, `dialogs/meeting-unlock.svg` | The illustration of Teams' "Lock the meeting?" / "Unlock the meeting" dialog, copied from the Teams client so the dialog looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `fonts/OSTSans-*.ttf` | OST Sans 1.1, a modified [Selawik](https://github.com/microsoft/Selawik) 1.01 (renamed; the Semibold's advance widths scaled; a missing-glyph box drawn for OST: `fonts/FONTLOG.txt`, built by `tools/fonts/build_ost_sans.py`) | SIL Open Font License 1.1, see `fonts/OFL.txt` |
| `fonts/CascadiaMono-Regular.ttf` | [Cascadia Code](https://github.com/microsoft/cascadia-code) 2407.24 (the code font Teams uses) | SIL Open Font License 1.1, see `fonts/CASCADIA-LICENSE.txt` |
| `../src/meeting_palette.rs` (code, not an asset) | The adaptive colour recipes of [FAST](https://github.com/microsoft/fast) (its RGB palette, accent fill, accent foreground and foreground-on-accent recipes), ported to Rust so a meeting theme's shades come out as Teams 26304 makes them with FAST. Copyright (c) Microsoft Corporation | MIT, see `LICENSE-fast` |
| `logo.svg`, `logo.png`, `../packaging/io.github.RandyNorthrup.ost.png`, `../../docs/logo_ost.png` | The OST app icon: a wide, centred "OST" plate in front of three people (one at each side, one in the middle), shaded with soft gradients in Fluent UI's brand purples, the people in pale lavender; drawn for this project by `make_logo.py` (the wordmark is Selawik Bold, outlined). It is OST's own mark, not Microsoft's: no Teams logo artwork, letterform or exact logo colours are used | MIT, as the rest of OST |
| `../../src/api/app_permission_strings.json`, `../../src/api/app_permission_categories.json`, `../../src/api/app_locales.json` | Teams' app permission sentences (en-us), its permission category map and its locale names table, copied from the Teams client so the app details dialog reads the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/chat-info-pane-search-keywords.svg`, `illustrations/chat-info-pane-pin.svg`, `illustrations/chat-info-pane-document-add.svg` | The pictures of Teams' chat details pane ("In this chat": Find in chat, Pin messages, Create and share content), downloaded from Teams' public asset store (`evergreen-assets/messaging/`) so the pane looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/compose-drop.svg` | The picture of Teams' "Share in this chat" drop zone (files dragged over a chat), copied from the Teams client so the drop zone looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/followed-threads.png`, `illustrations/saved-items.png`, `illustrations/mentions.png` | Teams' Followed threads, Saved and Mentions pictures (shown until an item is picked), copied from the Teams client so those quick views look the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `icons/outlook-logo-20.svg` | The Outlook logo of Teams for personal use's Settings ▸ People ▸ Synced contacts, copied from the Teams client so the page looks the same. Outlook's logo is Microsoft's. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/calendar-clock-l-standard.svg`, `illustrations/calendar-clock-d-standard.svg` | Teams' calendar-and-clock illustration (light and dark), shown by a channel's Meetings pane when it finds none, copied from the Teams client's illustration CDN so the pane looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/empty-calendar-l.svg`, `illustrations/empty-calendar-d.svg` | Outlook's empty-calendar illustration (light and dark; a calendar page with coloured dots and a check), shown at the top of the work plan's "Where are you in on office days?" page, copied from Outlook's illustration CDN (res.public.onecdn.static.microsoft, mail/illustrations/emptyCalendar/v1) so the page looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/pending-requests.svg` | Teams' empty Pending requests illustration (a door and two people), copied from the Teams client so Manage team's Pending requests tab looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/no-invites.svg` | Teams' empty Pending invites illustration (a bird and a service bell, its No_request_01 with the CSS classes written out as fills), copied from the Teams client so Your teams and channels ▸ Pending invites looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/no-matches.svg` | Teams' "We didn't find any matches" illustration (its tag_not_found), copied from the Teams client so Your teams and channels' empty search looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/shared-empty.svg` | Teams' empty Shared picture (a folder), copied from the Teams client so a chat's Shared tab with nothing shared looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/channel-apps-empty.svg` | Teams' "Apps are not available yet" picture, copied from Teams web so a private channel's Manage channel ▸ Apps with no apps looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/settings-search-no-results.svg` | Teams' Find in Settings "We didn't find any matches." illustration (pages under a magnifier, settings-app module 545306), copied from the Teams client so Settings' empty search looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/work-location-auto.png` | Teams' "Why set my work location automatically?" picture (an office building on a desk), copied from the Teams client so Privacy's automatic work location dialog looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `dialogs/premium-*.png`, `dialogs/premium-*.jpg`, `dialogs/premium-*.svg` | Teams Premium's dialog pictures (the headers, the diamond, the feature, tip, card and benefit pictures, the loading logo and the cancel warning), copied from the Teams client and its public CDN so Settings and more ▸ Unlock Teams Premium looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `dialogs/mobile-app-qr.png` | Teams' "Get the Teams mobile app" QR code (it leads to Microsoft's Teams mobile download page), copied from Teams' public CDN. Not covered by an open-source licence; review before redistributing | Microsoft |
| `dialogs/app-store-badge.png`, `dialogs/google-play-badge.png` | The "Download on the App Store" and "Get it on Google Play" badges as Teams shows them in Get the Teams mobile app (from Teams' public CDN). Apple's and Google's trademarks, used as in Teams to link to its mobile apps; review their badge guidelines before redistributing | Apple, Google |
| `illustrations/team-type-private.svg`, `illustrations/team-type-public.svg`, `illustrations/team-from-scratch.svg` | Teams' Create a team tiles (the lock, the globe and the From scratch people; the private tile's CSS class written out as a fill), copied from the Teams client so Create a team looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/default-bot.png` | Teams' default bot picture (a bot without a picture of its own, e.g. the Echo bot on the test call's stage), copied from the Teams client so the test call looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/cqf-thanks.svg` | The thumbs-up picture of Teams' call quality survey's "Thanks for the feedback!" (its inline SVG written out as a file), copied from the Teams client so the survey looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/audio-test-*.svg` | The speaker, microphone and summary pictures of Teams' "Test mic and speaker" wizard (working and not working; light, dark and high contrast; its inline SVGs written out as files), copied from the Teams client so the wizard looks the same. The wizard's test sound is fetched at run time from Teams' public CDN, as Teams does. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/chat-request.svg` | Teams' chat request picture (a person and a warning bubble, its AcceptBlockSvg written out as a file), copied from the Teams client so a chat request from someone outside your org looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/no-groups.svg` | Teams' "Please create a group first" illustration (a cactus), copied from the Teams client so Create team ▸ From group looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/join-code.svg`, `illustrations/join-create.svg` | Teams' Join a team card pictures (the # and the team), copied from the Teams client so Join a team looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/avatar-add-multiple-l-standard.svg`, `illustrations/avatar-add-multiple-d-standard.svg` | Teams' speed dial empty-state illustration (its avatar-add-multiple, light and dark), copied from Teams' public evergreen assets so the Calls app's empty Speed dial looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/search-keywords-l-standard.svg`, `illustrations/search-exclamation-l-standard.svg` | Teams' Find in chat pictures (before a search, and when nothing is found), copied from Teams' public evergreen assets so the find pane looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `icons/mo-copilot.svg`, `icons/mo-copilot-filled.svg` | The Copilot section glyph of Teams' Meeting options dialog (regular and filled), copied from the Teams client so the dialog looks the same. The Copilot mark is Microsoft's. Not covered by an open-source licence; review before redistributing | Microsoft |
| `icons/ft-*.svg` | Fluent UI's file type icons (Word, Excel, PowerPoint, PDF, OneNote, Loop, text, images, generic), from the Fluent UI CDN's item-types set as Teams shows them in Find in chat's Files and Type menu. Covered by the Fluent UI asset licence, not an open-source licence; review before redistributing | Microsoft |
| `icons/brand-*-20.svg` | Fluent UI's 20 px product brand icons (Word, Excel, PowerPoint, OneNote, Lists, Loop, Whiteboard, Power BI), from the Fluent UI CDN's brand-icons set as Teams' OneDrive app shows them on its filter pills. Covered by the Fluent UI asset licence, not an open-source licence; review before redistributing | Microsoft |
| `icons/loop-product-16.svg` | Loop's 16 px product logo (loop_16x1.svg) from the Fluent UI CDN's brand-icons set, as Teams' OneDrive app heads its For you cards of Loop files with it. Covered by the Fluent UI asset licence, not an open-source licence; review before redistributing | Microsoft |
| `icons/linkedin-logo.svg` | LinkedIn's logo as Teams' profile card draws it (Fabric MDL2 "LinkedInLogo", #1177B3), used only to link to LinkedIn. LinkedIn's trademark, used under LinkedIn's brand guidelines for links to LinkedIn | LinkedIn / Microsoft |
| `icons/attendance-report-32.svg` | The glyph of Teams' Attendance card (a meeting's attendance report), copied from the Teams client so the card looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `icons/copilot-16.svg`, `icons/copilot-color-48.svg`, `icons/copilot-filled-48.svg`, `icons/echo-mic-speaking.svg`, `icons/funnel-16.svg`, `icons/glimmer-12.svg`, `icons/loop-page-20-filled.svg`, `icons/nmc-bubbles-off.svg`, `icons/onedrive-color.svg`, `icons/scb-optimize.svg`, `icons/whiteboard-logo.svg`, `icons/workflows-20.svg` | The Copilot mark (outline, colour and filled), the test call's speaking microphone, OneDrive's column filter funnel and new-item glimmer, the Loop page mark, the meeting bar's chat bubbles off, the OneDrive and Whiteboard logos, the sharing bar's Optimize glyph and the Workflows glyph. They were under the Fluent UI System Icons row, but no Fluent UI System Icons or Northstar icon draws them; by their use, copied from the Teams client so those views look the same. The Copilot, OneDrive, Loop and Whiteboard marks are Microsoft's. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/setup-whiteboard-call-share.svg`, `illustrations/empty-sharing-document-camera.svg`, `icons/content-camera-cleanup-off.svg`, `icons/content-camera-edges-on.svg`, `icons/content-camera-edges-off.svg` | Teams' Content from camera setup dialog pictures ("Share a whiteboard", "Share a document") from Teams' public evergreen assets, and its toolbar glyphs (Overlay presenter off, Detect edges on and off) copied from the Teams client, so the dialog looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/meeting-apps-empty-light.svg`, `illustrations/meeting-apps-empty-dark.svg`, `illustrations/meeting-apps-empty-hc.svg` | Teams' in-meeting Apps pane picture ("Add some apps for this meeting."; light, dark and high contrast, its inline SVGs written out as files), copied from the Teams client so the pane looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/chat-pencil-l-standard.svg` | Teams' empty chat illustration (a speech bubble and pencil), from Teams' public evergreen assets, as its lobby chat and new chats show it. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/document-clock-l-standard.svg`, `icons/teams-attach-cloud-20.svg` | Teams' Attach popover picture ("Your recent files suggestions will show up here soon.") and its Attach cloud files glyph, from Teams' public evergreen assets and client so the popover looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/empty-shared-v3.png`, `illustrations/empty-favorites-v3.png`, `illustrations/empty-meeting-v3.png`, `illustrations/empty-files-v3.png` | OneDrive's empty-state pictures (its `odsp-media` emptyfolder WebP images, saved as PNG), as Teams' cloud file picker shows them. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/app-unreachable.svg` | Teams' "There was a problem reaching this app" picture (a person at a laptop with a warning bubble; its inline SVG written out as a file), copied from the Teams client so a tab Teams won't frame looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/screen-recording.svg` | Microsoft Stream's screen-recording picture (Teams' Record video clip, Screen mode), copied from the recorder so OST's looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/all-caught-up.svg` | Teams' empty-filter illustration ("You're all caught up!"), copied from the Teams client so the chat list's empty state looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/channel-l-standard.svg`, `illustrations/channel-d-standard.svg` | Teams' empty-channel welcome picture (light and dark), from Teams' public evergreen assets, as a channel with no posts shows it. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/tfl-chat-request-l.png`, `illustrations/tfl-chat-request-d.png`, `illustrations/tfl-requests-select-l.png`, `illustrations/tfl-requests-select-d.png` | Teams free's 3D pictures for a chat request (the chat bubbles) and its Requests pane ("Select a chat request item to accept or block."), light and dark, from Teams' public CDN (teams-modular-packages hashed assets) so a personal account's requests look the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/person-toggle-on-*-standard.png`, `illustrations/person-hint-*-standard.png` | Teams free's People pictures ("Bring your contacts with you", "No active contacts at this time"), light and dark, from Teams' public evergreen assets so the People app's empty views look the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `sounds/*.mp3` | Teams' notification sounds and ringtones (Settings ▸ Notifications ▸ Sound, Settings ▸ Calls ▸ Choose a ringtone for you), copied from Teams' public evergreen assets (and its package for teams_notification and teams_meet_up_reminder) so OST sounds as Teams does. Not covered by an open-source licence; the user chose to use them (2026-11-15); review before redistributing | Microsoft |
| `biometric/*` | Teams' face-capture guide pictures (face_forward, face_left_side, face_right_side) and its "all set" illustration for Settings ▸ Recognition, copied from Teams' web bundle and public evergreen assets so the capture looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `settings/*.svg` | The pictures on Teams' Settings choices (opening content, chat density, chat landing, combined or separate view, notification position and size; light, dark and high contrast), copied from Teams' public evergreen assets so Settings looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/breakout-rooms-empty.svg` | The picture of a meeting chat's Breakout Rooms tab before any rooms (four people), copied from the Teams client so the tab looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `icons/loop-page-20.svg`, `icons/lists-new-20.svg` | The glyphs of a channel's Add a tab menu (New page, New list), copied from the Teams client so they look the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `illustrations/meeting-notes-*-standard.svg`, `illustrations/tag-*-standard.svg`, `illustrations/warning-*-standard.svg`, `illustrations/workspace-*-standard.svg` | The pictures of a chat's Notes and Recap tabs (empty recap, no AI notes, mentions, notes loading and error; light and dark), copied from the Teams client so those tabs look the same. Not covered by an open-source licence; review before redistributing. |
| `icons/loop-commanding.json` | The glyphs of Loop's formatting toolbar (the commanding surface) by Loop's icon names (FFXCBold, FFXCMore, …), copied from the Teams client's icon map (Fabric MDL2 and Fluent System glyphs) so the toolbar looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `icons/text-bullet-list-indent-20.svg` | The description glyph of Teams' invitation page beside Activity (a bullet list whose second and third rows are indented), drawn for OST from its measured geometry (cal42, Teams 26334): three dots and three rounded bars, not Teams' own paths. No Fluent UI System Icons file draws it (none in release 1.1.347 matches) | MIT (OST's own) |
| `tray/*` | The tray icons: the OST logo with a presence badge, and the coloured presence glyphs of the tray menu, made by `tray/make.py` from the OST logo and the Fluent UI System Icons presence glyphs in `icons/` | MIT (OST's own, and Fluent UI System Icons' MIT licence) |
| `help/hero-*.png` | Help's three home cards: screenshots of OST itself | MIT, as the rest of OST |
| `illustrations/attendance-no-data.png`, `illustrations/channel-layout-*.svg`, `illustrations/content-camera-*.svg`, `illustrations/copilot-history-empty.svg`, `illustrations/discover-caught-up.svg`, `illustrations/drafts-empty.png`, `illustrations/events-insights-empty.svg`, `illustrations/personal-attendant-avatar.svg`, `illustrations/reminders.svg`, `illustrations/share-window.svg` | Teams' pictures for the attendance report without data, the channel layout choices, Content from camera's modes, the empty Copilot history, Discover's "caught up", the empty Drafts, the empty event insights, the personal attendant, Remind me and the share tray's window choice. Their source wasn't recorded when they were added; by their use, copied from the Teams client so those views look the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `funstuff/stickers.json` | Teams' sticker catalogue (packs, sticker names and captions; the pictures load from Teams' public CDN at run time), copied from Teams desktop 26276.513 so the sticker picker looks the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `../src/loop_theme_light.json`, `../src/loop_theme_dark.json`, `../src/loop_theme_contrast.json` | Teams' light, dark and high-contrast themes as Teams hands them to Loop (Fluent UI's Teams theme tokens, MIT, and Teams' `--ms-theme*` names and heading text styles), captured from Teams so Loop pages look the same. The Teams part is not covered by an open-source licence; review before redistributing | Microsoft |
| `../src/odsp_chat_configure.json` | Teams' OneDrive chat page configure options (its chat settings and Fluent theme), captured from Teams so the OneDrive Copilot pane works the same. Not covered by an open-source licence; review before redistributing | Microsoft |
| `../../src/api/store_defaults.json`, `../../src/api/editor_languages.json`, `../../src/api/regional_*.json`, `../../src/api/ka_execute_plan.json`, `../../src/api/search_requests/*.json`, `../../src/calling/ubar_layout.json` | Teams' Store defaults and their en-us titles, its spell-check and app language lists, regional formats, OneDrive's knowledge agent tool definition, its search request bodies and its meeting bar layout, captured from the Teams client (and its config service) so OST behaves the same. Mostly factual tables and settings; not covered by an open-source licence; review before redistributing | Microsoft |
| `../i18n/ids.json`, `../i18n/teams_resources.json`, `../i18n/extra_sources.json`, `../i18n/rtl_flip_icons.json` | OST's English strings keyed to Teams' string ids, and where Teams' own translations are downloaded from at run time (OST ships no Teams translations); which icons Teams mirrors right to left | MIT, as the rest of OST (the strings match Teams' English wording) |

OST is not affiliated with or endorsed by Microsoft. "Microsoft Teams" is a
trademark of Microsoft; the Teams logo is not used.

### Fluent UI System Icons: each icon's source

From https://github.com/microsoft/fluentui-system-icons (MIT, below), at
these releases and commits:

- 1.1.347: 6c2c9075cf8952ef48369b2475233b6e9761efed
- 1.1.330: bd6f721b26b04c3605e532754125aaa327cdfa86
- 1.1.310: b40964a62af5c4ff43246f3d83c106023b1705bb
- 1.1.272: f05ad51ad5fc20c7ec3ea599150bc7c5847253e6
- 1.1.231: 32b3e3d03e0922ebff8e4baa7d7acbcdfee30d0e
- 1.1.198: c4451423eaf7f72b4a0531ab3fe799717968492d
- 1.1.135: c45aafbca7bc956b4de0b308c552ac5a3840df0a

Icon: release, upstream file (and its change, if any; see icons/fluent-sources.tsv):

````text
icons/accessibility-20-filled.svg: 1.1.347 assets/Accessibility/SVG/ic_fluent_accessibility_20_filled.svg
icons/accessibility-20.svg: 1.1.347 assets/Accessibility/SVG/ic_fluent_accessibility_20_regular.svg
icons/accessibility-checkmark-20.svg: 1.1.347 assets/Accessibility Checkmark/SVG/ic_fluent_accessibility_checkmark_20_regular.svg
icons/accordion-caret.svg: 1.1.347 assets/Caret Down/SVG/ic_fluent_caret_down_12_filled.svg (frame 16 16 -2 -2 16 16)
icons/add-16.svg: 1.1.272 assets/Add/SVG/ic_fluent_add_16_regular.svg
icons/add-20-filled.svg: 1.1.347 assets/Add/SVG/ic_fluent_add_20_filled.svg
icons/add-20.svg: 1.1.347 assets/Add/SVG/ic_fluent_add_20_regular.svg
icons/add-24.svg: 1.1.347 assets/Add/SVG/ic_fluent_add_24_regular.svg
icons/add-app-filled.svg: 1.1.347 assets/Add Square/SVG/ic_fluent_add_square_24_filled.svg
icons/add-app.svg: 1.1.347 assets/Add Square/SVG/ic_fluent_add_square_24_regular.svg
icons/add-circle-20-filled.svg: 1.1.347 assets/Add Circle/SVG/ic_fluent_add_circle_20_filled.svg
icons/add-circle-20.svg: 1.1.347 assets/Add Circle/SVG/ic_fluent_add_circle_20_regular.svg
icons/add-square-16.svg: 1.1.347 assets/Add Square/SVG/ic_fluent_add_square_16_regular.svg
icons/add-square-20-filled.svg: 1.1.347 assets/Add Square/SVG/ic_fluent_add_square_20_filled.svg
icons/add-square-20.svg: 1.1.347 assets/Add Square/SVG/ic_fluent_add_square_20_regular.svg
icons/add-subtract-circle-20.svg: 1.1.347 assets/Add Subtract Circle/SVG/ic_fluent_add_subtract_circle_20_regular.svg
icons/agents-20.svg: 1.1.347 assets/Agents/SVG/ic_fluent_agents_20_regular.svg
icons/ai-recap.svg: 1.1.347 assets/Replay/SVG/ic_fluent_replay_20_regular.svg
icons/airplane-20.svg: 1.1.347 assets/Airplane/SVG/ic_fluent_airplane_20_regular.svg
icons/alert-20-filled.svg: 1.1.347 assets/Alert/SVG/ic_fluent_alert_20_filled.svg
icons/alert-20.svg: 1.1.347 assets/Alert/SVG/ic_fluent_alert_20_regular.svg
icons/alert-badge-16.svg: 1.1.347 assets/Alert Badge/SVG/ic_fluent_alert_badge_16_regular.svg
icons/alert-badge-20.svg: 1.1.347 assets/Alert Badge/SVG/ic_fluent_alert_badge_20_regular.svg
icons/alert-filled.svg: 1.1.347 assets/Alert/SVG/ic_fluent_alert_24_filled.svg
icons/alert-off-20.svg: 1.1.347 assets/Alert Off/SVG/ic_fluent_alert_off_20_regular.svg
icons/alert-on-20.svg: 1.1.347 assets/Alert On/SVG/ic_fluent_alert_on_20_regular.svg
icons/alert-snooze-20.svg: 1.1.347 assets/Alert Snooze/SVG/ic_fluent_alert_snooze_20_regular.svg
icons/alert.svg: 1.1.347 assets/Alert/SVG/ic_fluent_alert_24_regular.svg
icons/alert-urgent-20-filled.svg: 1.1.347 assets/Alert Urgent/SVG/ic_fluent_alert_urgent_20_filled.svg
icons/alert-urgent-20.svg: 1.1.347 assets/Alert Urgent/SVG/ic_fluent_alert_urgent_20_regular.svg
icons/alert-warning-16-filled.svg: 1.1.135 assets/Warning/SVG/ic_fluent_warning_20_filled.svg (frame 16 16 2 2 16 16)
icons/animal-dog-20-filled.svg: 1.1.347 assets/Animal Dog/SVG/ic_fluent_animal_dog_20_filled.svg
icons/animal-dog-20.svg: 1.1.347 assets/Animal Dog/SVG/ic_fluent_animal_dog_20_regular.svg
icons/apl-check-20.svg: 1.1.347 assets/Checkmark/SVG/ic_fluent_checkmark_20_filled.svg
icons/app-folder-20.svg: 1.1.347 assets/App Folder/SVG/ic_fluent_app_folder_20_regular.svg
icons/apps-20-filled.svg: 1.1.347 assets/Apps/SVG/ic_fluent_apps_20_filled.svg
icons/apps-20.svg: 1.1.347 assets/Apps/SVG/ic_fluent_apps_20_regular.svg
icons/apps-add.svg: 1.1.347 assets/Apps Add In/SVG/ic_fluent_apps_add_in_24_regular.svg
icons/apps-filled.svg: 1.1.347 assets/Apps/SVG/ic_fluent_apps_24_filled.svg
icons/apps-list-20.svg: 1.1.347 assets/Apps List/SVG/ic_fluent_apps_list_20_regular.svg
icons/apps.svg: 1.1.347 assets/Apps/SVG/ic_fluent_apps_24_regular.svg
icons/app-title-20.svg: 1.1.347 assets/App Title/SVG/ic_fluent_app_title_20_regular.svg
icons/archive-20.svg: 1.1.347 assets/Archive/SVG/ic_fluent_archive_20_regular.svg
icons/archive-arrow-back-20.svg: 1.1.347 assets/Archive Arrow Back/SVG/ic_fluent_archive_arrow_back_20_regular.svg
icons/arrow-autofit-height-20.svg: 1.1.347 assets/Arrow Autofit Height/SVG/ic_fluent_arrow_autofit_height_20_regular.svg
icons/arrow-clockwise-16.svg: 1.1.347 assets/Arrow Clockwise/SVG/ic_fluent_arrow_clockwise_16_regular.svg
icons/arrow-clockwise-20-filled.svg: 1.1.347 assets/Arrow Clockwise/SVG/ic_fluent_arrow_clockwise_20_filled.svg
icons/arrow-clockwise-20.svg: 1.1.347 assets/Arrow Clockwise/SVG/ic_fluent_arrow_clockwise_20_regular.svg
icons/arrow-collapse-all-20.svg: 1.1.347 assets/Arrow Collapse All/SVG/ic_fluent_arrow_collapse_all_20_regular.svg
icons/arrow-counterclockwise-20-filled.svg: 1.1.347 assets/Arrow Counterclockwise/SVG/ic_fluent_arrow_counterclockwise_20_filled.svg
icons/arrow-counterclockwise-20.svg: 1.1.347 assets/Arrow Counterclockwise/SVG/ic_fluent_arrow_counterclockwise_20_regular.svg
icons/arrow-down-12.svg: 1.1.347 assets/Arrow Down/SVG/ic_fluent_arrow_down_12_regular.svg
icons/arrow-down-16.svg: 1.1.347 assets/Arrow Down/SVG/ic_fluent_arrow_down_16_regular.svg
icons/arrow-down-20-filled.svg: 1.1.347 assets/Arrow Down/SVG/ic_fluent_arrow_down_20_filled.svg
icons/arrow-down-20.svg: 1.1.347 assets/Arrow Down/SVG/ic_fluent_arrow_down_20_regular.svg
icons/arrow-down-left-16.svg: 1.1.347 assets/Arrow Down Left/SVG/ic_fluent_arrow_down_left_16_regular.svg
icons/arrow-download-16.svg: 1.1.347 assets/Arrow Download/SVG/ic_fluent_arrow_download_16_regular.svg
icons/arrow-download-20.svg: 1.1.347 assets/Arrow Download/SVG/ic_fluent_arrow_download_20_regular.svg
icons/arrow-enter-20.svg: 1.1.347 assets/Arrow Enter/SVG/ic_fluent_arrow_enter_20_regular.svg
icons/arrow-exit-20-filled.svg: 1.1.272 assets/Arrow Exit/SVG/ic_fluent_arrow_exit_20_filled.svg
icons/arrow-forward-16.svg: 1.1.347 assets/Arrow Forward/SVG/ic_fluent_arrow_forward_16_regular.svg
icons/arrow-forward-20.svg: 1.1.347 assets/Arrow Forward/SVG/ic_fluent_arrow_forward_20_regular.svg
icons/arrow-left-20-filled.svg: 1.1.347 assets/Arrow Left/SVG/ic_fluent_arrow_left_20_filled.svg
icons/arrow-left-20.svg: 1.1.347 assets/Arrow Left/SVG/ic_fluent_arrow_left_20_regular.svg
icons/arrow-maximize-20.svg: 1.1.272 assets/Arrow Maximize/SVG/ic_fluent_arrow_maximize_20_regular.svg
icons/arrow-maximize-vertical-20.svg: 1.1.347 assets/Arrow Maximize Vertical/SVG/ic_fluent_arrow_maximize_vertical_20_regular.svg
icons/arrow-minimize-20-filled.svg: 1.1.347 assets/Arrow Minimize/SVG/ic_fluent_arrow_minimize_20_filled.svg
icons/arrow-minimize-20.svg: 1.1.347 assets/Arrow Minimize/SVG/ic_fluent_arrow_minimize_20_regular.svg
icons/arrow-minimize-vertical-20.svg: 1.1.347 assets/Arrow Minimize Vertical/SVG/ic_fluent_arrow_minimize_vertical_20_regular.svg
icons/arrow-redo-20.svg: 1.1.347 assets/Arrow Redo/SVG/ic_fluent_arrow_redo_20_regular.svg
icons/arrow-repeat-all-16.svg: 1.1.347 assets/Arrow Repeat All/SVG/ic_fluent_arrow_repeat_all_16_regular.svg
icons/arrow-repeat-all-20.svg: 1.1.347 assets/Arrow Repeat All/SVG/ic_fluent_arrow_repeat_all_20_regular.svg
icons/arrow-repeat-all-off-16.svg: 1.1.347 assets/Arrow Repeat All Off/SVG/ic_fluent_arrow_repeat_all_off_16_regular.svg
icons/arrow-reply-16.svg: 1.1.347 assets/Arrow Reply/SVG/ic_fluent_arrow_reply_16_regular.svg
icons/arrow-reply-20.svg: 1.1.347 assets/Arrow Reply/SVG/ic_fluent_arrow_reply_20_regular.svg
icons/arrow-reply-down-20.svg: 1.1.347 assets/Arrow Reply Down/SVG/ic_fluent_arrow_reply_down_20_regular.svg
icons/arrow-reset-20.svg: 1.1.347 assets/Arrow Reset/SVG/ic_fluent_arrow_reset_20_regular.svg
icons/arrow-right-20.svg: 1.1.347 assets/Arrow Right/SVG/ic_fluent_arrow_right_20_regular.svg
icons/arrow-shuffle-20.svg: 1.1.347 assets/Arrow Shuffle/SVG/ic_fluent_arrow_shuffle_20_regular.svg
icons/arrow-sort-20.svg: 1.1.347 assets/Arrow Sort/SVG/ic_fluent_arrow_sort_20_regular.svg
icons/arrow-sort-down-lines-16.svg: 1.1.347 assets/Arrow Sort Down Lines/SVG/ic_fluent_arrow_sort_down_lines_16_regular.svg
icons/arrow-sort-down-lines-20.svg: 1.1.347 assets/Arrow Sort Down Lines/SVG/ic_fluent_arrow_sort_down_lines_20_regular.svg
icons/arrow-sort-up-lines-20.svg: 1.1.347 assets/Arrow Sort Up Lines/SVG/ic_fluent_arrow_sort_up_lines_20_regular.svg
icons/arrow-square-up-right-20.svg: 1.1.347 assets/Arrow Square Up Right/SVG/ic_fluent_arrow_square_up_right_20_regular.svg
icons/arrow-swap-20.svg: 1.1.347 assets/Arrow Swap/SVG/ic_fluent_arrow_swap_20_regular.svg
icons/arrow-sync-16.svg: 1.1.347 assets/Arrow Sync/SVG/ic_fluent_arrow_sync_16_regular.svg
icons/arrow-sync-20-filled.svg: 1.1.347 assets/Arrow Sync/SVG/ic_fluent_arrow_sync_20_filled.svg
icons/arrow-sync-20.svg: 1.1.347 assets/Arrow Sync/SVG/ic_fluent_arrow_sync_20_regular.svg
icons/arrow-sync-circle-20-filled.svg: 1.1.347 assets/Arrow Sync Circle/SVG/ic_fluent_arrow_sync_circle_20_filled.svg
icons/arrow-trending-20.svg: 1.1.347 assets/Arrow Trending/SVG/ic_fluent_arrow_trending_20_regular.svg
icons/arrow-undo-16.svg: 1.1.347 assets/Arrow Undo/SVG/ic_fluent_arrow_undo_16_regular.svg
icons/arrow-undo-20.svg: 1.1.347 assets/Arrow Undo/SVG/ic_fluent_arrow_undo_20_regular.svg
icons/arrow-up-12.svg: 1.1.347 assets/Arrow Up/SVG/ic_fluent_arrow_up_12_regular.svg
icons/arrow-up-16.svg: 1.1.347 assets/Arrow Up/SVG/ic_fluent_arrow_up_16_regular.svg
icons/arrow-up-20.svg: 1.1.347 assets/Arrow Up/SVG/ic_fluent_arrow_up_20_regular.svg
icons/arrow-upload-16.svg: 1.1.347 assets/Arrow Upload/SVG/ic_fluent_arrow_upload_16_regular.svg
icons/arrow-upload-20.svg: 1.1.347 assets/Arrow Upload/SVG/ic_fluent_arrow_upload_20_regular.svg
icons/arrow-up-right-16.svg: 1.1.347 assets/Arrow Up Right/SVG/ic_fluent_arrow_up_right_16_regular.svg
icons/arrow-up-right-20.svg: 1.1.347 assets/Arrow Up Right/SVG/ic_fluent_arrow_up_right_20_regular.svg
icons/attach-20-filled.svg: 1.1.347 assets/Attach/SVG/ic_fluent_attach_20_filled.svg
icons/attach-20.svg: 1.1.347 assets/Attach/SVG/ic_fluent_attach_20_regular.svg
icons/backspace-20.svg: 1.1.347 assets/Backspace/SVG/ic_fluent_backspace_20_regular.svg
icons/badge-channel-16.svg: 1.1.347 assets/Channel/SVG/ic_fluent_channel_20_regular.svg (frame 16 16 2 2 16 16)
icons/badge-everyone-16.svg: 1.1.347 assets/People Audience/SVG/ic_fluent_people_audience_20_filled.svg (frame 16 16 2 2 16 16)
icons/badge-important-16.svg: 1.1.347 assets/Important/SVG/ic_fluent_important_20_filled.svg (frame 16 16 2 2 16 16)
icons/badge-mention-16.svg: 1.1.347 assets/Mention/SVG/ic_fluent_mention_20_filled.svg (frame 16 16 2 2 16 16)
icons/badge-pin-16.svg: 1.1.347 assets/Pin/SVG/ic_fluent_pin_20_regular.svg (frame 16 16 2 2 16 16)
icons/badge-team-16.svg: 1.1.347 assets/People Team/SVG/ic_fluent_people_team_20_regular.svg (frame 16 16 2 2 16 16)
icons/badge-urgent-16.svg: 1.1.347 assets/Alert Urgent/SVG/ic_fluent_alert_urgent_20_filled.svg (frame 16 16 2 2 16 16)
icons/balloon-20.svg: 1.1.347 assets/Balloon/SVG/ic_fluent_balloon_20_regular.svg
icons/beach-20.svg: 1.1.347 assets/Beach/SVG/ic_fluent_beach_20_regular.svg
icons/bluetooth-20.svg: 1.1.347 assets/Bluetooth/SVG/ic_fluent_bluetooth_20_regular.svg
icons/bluetooth-disabled-24.svg: 1.1.347 assets/Bluetooth Disabled/SVG/ic_fluent_bluetooth_disabled_24_regular.svg
icons/board-20-filled.svg: 1.1.347 assets/Board/SVG/ic_fluent_board_20_filled.svg
icons/board-20.svg: 1.1.347 assets/Board/SVG/ic_fluent_board_20_regular.svg
icons/board-person-20.svg: 1.1.347 assets/Chart Person/SVG/ic_fluent_chart_person_20_regular.svg
icons/book-add-20.svg: 1.1.347 assets/Book Add/SVG/ic_fluent_book_add_20_regular.svg
icons/book-contacts-32.svg: 1.1.347 assets/Book Contacts/SVG/ic_fluent_book_contacts_32_regular.svg
icons/bookmark-16-filled.svg: 1.1.347 assets/Bookmark/SVG/ic_fluent_bookmark_20_filled.svg
icons/bookmark-20-filled.svg: 1.1.347 assets/Bookmark/SVG/ic_fluent_bookmark_20_filled.svg
icons/bookmark-20.svg: 1.1.347 assets/Bookmark/SVG/ic_fluent_bookmark_20_regular.svg
icons/book-open-20.svg: 1.1.347 assets/Book Open/SVG/ic_fluent_book_open_20_regular.svg
icons/bot-20.svg: 1.1.347 assets/Bot/SVG/ic_fluent_bot_20_regular.svg
icons/bot-add-20.svg: 1.1.347 assets/Bot Add/SVG/ic_fluent_bot_add_20_regular.svg
icons/bot-sparkle-20.svg: 1.1.347 assets/Bot Sparkle/SVG/ic_fluent_bot_sparkle_20_regular.svg
icons/braces-20.svg: 1.1.347 assets/Braces/SVG/ic_fluent_braces_20_regular.svg
icons/breakout-assign-20.svg: 1.1.347 assets/People Add/SVG/ic_fluent_people_add_20_regular.svg
icons/briefcase-20.svg: 1.1.347 assets/Briefcase/SVG/ic_fluent_briefcase_20_regular.svg
icons/briefcase-medical-20.svg: 1.1.347 assets/Briefcase Medical/SVG/ic_fluent_briefcase_medical_20_regular.svg
icons/bug-20.svg: 1.1.347 assets/Bug/SVG/ic_fluent_bug_20_regular.svg
icons/building-16-filled.svg: 1.1.347 assets/Building/SVG/ic_fluent_building_16_filled.svg
icons/building-20-filled.svg: 1.1.347 assets/Building/SVG/ic_fluent_building_20_filled.svg
icons/building-20.svg: 1.1.347 assets/Building/SVG/ic_fluent_building_20_regular.svg
icons/building-checkmark-20-filled.svg: 1.1.347 assets/Building Checkmark/SVG/ic_fluent_building_checkmark_20_filled.svg
icons/building-checkmark-20.svg: 1.1.347 assets/Building Checkmark/SVG/ic_fluent_building_checkmark_20_regular.svg
icons/building-factory-20.svg: 1.1.347 assets/Building Factory/SVG/ic_fluent_building_factory_20_regular.svg
icons/building-home-20.svg: 1.1.347 assets/Building Home/SVG/ic_fluent_building_home_20_regular.svg
icons/building-multiple-20.svg: 1.1.347 assets/Building Multiple/SVG/ic_fluent_building_multiple_20_regular.svg
icons/calendar-20.svg: 1.1.347 assets/Calendar/SVG/ic_fluent_calendar_20_regular.svg
icons/calendar-3-day-20.svg: 1.1.347 assets/Calendar 3 Day/SVG/ic_fluent_calendar_3_day_20_regular.svg
icons/calendar-add-20.svg: 1.1.347 assets/Calendar Add/SVG/ic_fluent_calendar_add_20_regular.svg
icons/calendar-agenda-20.svg: 1.1.347 assets/Calendar Agenda/SVG/ic_fluent_calendar_agenda_20_regular.svg
icons/calendar-arrow-right-20.svg: 1.1.347 assets/Calendar Arrow Right/SVG/ic_fluent_calendar_arrow_right_20_regular.svg
icons/calendar-cancel-20.svg: 1.1.347 assets/Calendar Cancel/SVG/ic_fluent_calendar_cancel_20_regular.svg
icons/calendar-checkmark-16.svg: 1.1.347 assets/Calendar Checkmark/SVG/ic_fluent_calendar_checkmark_16_regular.svg
icons/calendar-clock-20-filled.svg: 1.1.347 assets/Calendar Clock/SVG/ic_fluent_calendar_clock_20_filled.svg
icons/calendar-clock-20.svg: 1.1.347 assets/Calendar Clock/SVG/ic_fluent_calendar_clock_20_regular.svg
icons/calendar-date-20.svg: 1.1.330 assets/Calendar Date/SVG/ic_fluent_calendar_date_20_regular.svg
icons/calendar-day-20.svg: 1.1.347 assets/Calendar Day/SVG/ic_fluent_calendar_day_20_regular.svg
icons/calendar-edit-20.svg: 1.1.347 assets/Calendar Edit/SVG/ic_fluent_calendar_edit_20_regular.svg
icons/calendar-empty-20-filled.svg: 1.1.347 assets/Calendar Empty/SVG/ic_fluent_calendar_empty_20_filled.svg
icons/calendar-eye-20.svg: 1.1.347 assets/Calendar Eye/SVG/ic_fluent_calendar_eye_20_regular.svg
icons/calendar-filled.svg: 1.1.347 assets/Calendar/SVG/ic_fluent_calendar_24_filled.svg
icons/calendar-lock-20.svg: 1.1.347 assets/Calendar Lock/SVG/ic_fluent_calendar_lock_20_regular.svg
icons/calendar-ltr-16.svg: 1.1.347 assets/Calendar/SVG/ic_fluent_calendar_16_regular.svg
icons/calendar-ltr-20-filled.svg: 1.1.347 assets/Calendar LTR/SVG/ic_fluent_calendar_ltr_20_filled.svg
icons/calendar-ltr-20.svg: 1.1.347 assets/Calendar/SVG/ic_fluent_calendar_20_regular.svg
icons/calendar-month-20.svg: 1.1.347 assets/Calendar Month/SVG/ic_fluent_calendar_month_20_regular.svg
icons/calendar-pattern-20.svg: 1.1.347 assets/Calendar Pattern/SVG/ic_fluent_calendar_pattern_20_regular.svg
icons/calendar-person-20.svg: 1.1.347 assets/Calendar Person/SVG/ic_fluent_calendar_person_20_regular.svg
icons/calendar-search-20.svg: 1.1.347 assets/Calendar Search/SVG/ic_fluent_calendar_search_20_regular.svg
icons/calendar-sparkle-20.svg: 1.1.347 assets/Calendar Sparkle/SVG/ic_fluent_calendar_sparkle_20_regular.svg
icons/calendar.svg: 1.1.347 assets/Calendar/SVG/ic_fluent_calendar_24_regular.svg
icons/calendar-today-20.svg: 1.1.347 assets/Calendar Today/SVG/ic_fluent_calendar_today_20_regular.svg
icons/calendar-video-20-filled.svg: 1.1.347 assets/Calendar Video/SVG/ic_fluent_calendar_video_20_filled.svg
icons/calendar-video-20.svg: 1.1.347 assets/Calendar Video/SVG/ic_fluent_calendar_video_20_regular.svg
icons/calendar-week-numbers-20.svg: 1.1.347 assets/Calendar Week Numbers/SVG/ic_fluent_calendar_week_numbers_20_regular.svg
icons/calendar-work-week-20.svg: 1.1.347 assets/Calendar Work Week/SVG/ic_fluent_calendar_work_week_20_regular.svg
icons/call-20-filled.svg: 1.1.347 assets/Call/SVG/ic_fluent_call_20_filled.svg
icons/call-20.svg: 1.1.347 assets/Call/SVG/ic_fluent_call_20_regular.svg
icons/call-apps-filled.svg: 1.1.347 assets/Add Square/SVG/ic_fluent_add_square_20_filled.svg
icons/call-apps.svg: 1.1.347 assets/Add Square/SVG/ic_fluent_add_square_20_regular.svg
icons/call-camera-filled.svg: 1.1.347 assets/Video/SVG/ic_fluent_video_20_filled.svg
icons/call-camera-off-filled.svg: 1.1.347 assets/Video Off/SVG/ic_fluent_video_off_20_filled.svg
icons/call-camera-off.svg: 1.1.347 assets/Video Off/SVG/ic_fluent_video_off_20_regular.svg
icons/call-camera.svg: 1.1.347 assets/Video/SVG/ic_fluent_video_20_regular.svg
icons/call-chat-filled.svg: 1.1.347 assets/Chat/SVG/ic_fluent_chat_20_filled.svg
icons/call-chat.svg: 1.1.347 assets/Chat/SVG/ic_fluent_chat_20_regular.svg
icons/call-chevron.svg: 1.1.347 assets/Chevron Down/SVG/ic_fluent_chevron_down_20_regular.svg
icons/call-controls-filled.svg: 1.1.347 assets/Shield Settings/SVG/ic_fluent_shield_settings_20_filled.svg
icons/call-controls.svg: 1.1.347 assets/Shield Settings/SVG/ic_fluent_shield_settings_20_regular.svg
icons/call-end-24.svg: 1.1.347 assets/Call End/SVG/ic_fluent_call_end_24_regular.svg
icons/call-end-filled.svg: 1.1.347 assets/Call End/SVG/ic_fluent_call_end_24_filled.svg
icons/call-end.svg: 1.1.347 assets/Call End/SVG/ic_fluent_call_end_24_filled.svg
icons/call-filled-24.svg: 1.1.347 assets/Call/SVG/ic_fluent_call_24_filled.svg
icons/call-filled.svg: 1.1.347 assets/Call/SVG/ic_fluent_call_24_filled.svg
icons/call-forward-20.svg: 1.1.347 assets/Call Forward/SVG/ic_fluent_call_forward_20_regular.svg
icons/call-health-20.svg: 1.1.347 assets/Pulse/SVG/ic_fluent_pulse_20_regular.svg
icons/call-inbound-16.svg: 1.1.347 assets/Call Inbound/SVG/ic_fluent_call_inbound_16_regular.svg
icons/call-inbound-20.svg: 1.1.347 assets/Call Inbound/SVG/ic_fluent_call_inbound_20_regular.svg
icons/call-leave-filled.svg: 1.1.347 assets/Call End/SVG/ic_fluent_call_end_20_filled.svg
icons/call-leave.svg: 1.1.347 assets/Call End/SVG/ic_fluent_call_end_20_regular.svg
icons/call-mic-filled.svg: 1.1.347 assets/Mic/SVG/ic_fluent_mic_20_filled.svg
icons/call-mic-off-filled.svg: 1.1.347 assets/Mic Off/SVG/ic_fluent_mic_off_20_filled.svg
icons/call-mic-off.svg: 1.1.347 assets/Mic Off/SVG/ic_fluent_mic_off_20_regular.svg
icons/call-mic.svg: 1.1.347 assets/Mic/SVG/ic_fluent_mic_20_regular.svg
icons/call-missed-16-filled.svg: 1.1.347 assets/Call Missed/SVG/ic_fluent_call_missed_16_filled.svg
icons/call-missed-16.svg: 1.1.347 assets/Call Missed/SVG/ic_fluent_call_missed_16_regular.svg
icons/call-missed-20.svg: 1.1.347 assets/Call Missed/SVG/ic_fluent_call_missed_20_regular.svg
icons/call-missed-24-filled.svg: 1.1.347 assets/Call Missed/SVG/ic_fluent_call_missed_24_filled.svg
icons/call-monitor-20.svg: 1.1.347 assets/People/SVG/ic_fluent_people_20_filled.svg
icons/call-more-filled.svg: 1.1.347 assets/More Horizontal/SVG/ic_fluent_more_horizontal_20_filled.svg
icons/call-more.svg: 1.1.347 assets/More Horizontal/SVG/ic_fluent_more_horizontal_20_regular.svg
icons/call-notes-filled.svg: 1.1.347 assets/Document One Page Multiple/SVG/ic_fluent_document_one_page_multiple_20_filled.svg
icons/call-notes.svg: 1.1.347 assets/Document One Page Multiple/SVG/ic_fluent_document_one_page_multiple_20_regular.svg
icons/call-outbound-16.svg: 1.1.347 assets/Call Outbound/SVG/ic_fluent_call_outbound_16_regular.svg
icons/call-park-20-filled.svg: 1.1.347 assets/Call Park/SVG/ic_fluent_call_park_20_filled.svg (fill #242424)
icons/call-park-20.svg: 1.1.347 assets/Call Park/SVG/ic_fluent_call_park_20_regular.svg (fill #242424)
icons/call-people-filled.svg: 1.1.347 assets/Person/SVG/ic_fluent_person_20_filled.svg
icons/call-people.svg: 1.1.347 assets/Person/SVG/ic_fluent_person_20_regular.svg
icons/call-popout.svg: 1.1.310 assets/Window New/SVG/ic_fluent_window_new_20_regular.svg
icons/call-raise-filled.svg: 1.1.347 assets/Hand Right/SVG/ic_fluent_hand_right_20_filled.svg
icons/call-raise.svg: 1.1.347 assets/Hand Right/SVG/ic_fluent_hand_right_20_regular.svg
icons/call-react-filled.svg: 1.1.347 assets/Emoji/SVG/ic_fluent_emoji_20_filled.svg
icons/call-react.svg: 1.1.347 assets/Emoji/SVG/ic_fluent_emoji_20_regular.svg
icons/call-rooms-filled.svg: 1.1.347 assets/Breakout Room/SVG/ic_fluent_breakout_room_20_filled.svg
icons/call-rooms.svg: 1.1.347 assets/Breakout Room/SVG/ic_fluent_breakout_room_20_regular.svg
icons/call-share-filled.svg: 1.1.347 assets/Share Screen Start/SVG/ic_fluent_share_screen_start_20_filled.svg
icons/call-share-stop-filled.svg: 1.1.347 assets/Share Screen Stop/SVG/ic_fluent_share_screen_stop_20_filled.svg
icons/call-share.svg: 1.1.347 assets/Share Screen Start/SVG/ic_fluent_share_screen_start_20_regular.svg
icons/call-shield-filled.svg: 1.1.347 assets/Shield/SVG/ic_fluent_shield_20_filled.svg
icons/call-shield.svg: 1.1.347 assets/Shield/SVG/ic_fluent_shield_20_regular.svg
icons/call.svg: 1.1.347 assets/Call/SVG/ic_fluent_call_24_regular.svg
icons/call-transcript-20.svg: 1.1.347 assets/Slide Text Edit/SVG/ic_fluent_slide_text_edit_20_filled.svg
icons/call-transcript-stop-20.svg: 1.1.347 assets/Slide Record/SVG/ic_fluent_slide_record_20_regular.svg
icons/call-transfer-20.svg: 1.1.347 assets/Call Transfer/SVG/ic_fluent_call_transfer_20_regular.svg
icons/call-transfer.svg: 1.1.347 assets/Call Transfer/SVG/ic_fluent_call_transfer_24_regular.svg
icons/call-view-filled.svg: 1.1.347 assets/Table Simple/SVG/ic_fluent_table_simple_20_filled.svg
icons/call-view.svg: 1.1.347 assets/Table Simple/SVG/ic_fluent_table_simple_20_regular.svg
icons/camera-20-filled.svg: 1.1.347 assets/Camera/SVG/ic_fluent_camera_20_filled.svg
icons/camera-20.svg: 1.1.347 assets/Camera/SVG/ic_fluent_camera_20_regular.svg
icons/camera-switch-20.svg: 1.1.347 assets/Camera Switch/SVG/ic_fluent_camera_switch_20_regular.svg
icons/caption-position-20.svg: 1.1.347 assets/Table Simple/SVG/ic_fluent_table_simple_20_regular.svg
icons/captions-pop-out-20.svg: 1.1.310 assets/Window New/SVG/ic_fluent_window_new_20_filled.svg
icons/caption-styles-20.svg: 1.1.330 assets/Color/SVG/ic_fluent_color_20_regular.svg
icons/caret-down-12-filled.svg: 1.1.347 assets/Caret Down/SVG/ic_fluent_caret_down_12_filled.svg
icons/caret-down-20-filled.svg: 1.1.347 assets/Caret Down/SVG/ic_fluent_caret_down_20_filled.svg
icons/caret-right-12-filled.svg: 1.1.347 assets/Caret Right/SVG/ic_fluent_caret_right_12_filled.svg
icons/caret-right-20-filled.svg: 1.1.347 assets/Caret Right/SVG/ic_fluent_caret_right_20_filled.svg
icons/cart-20.svg: 1.1.347 assets/Cart/SVG/ic_fluent_cart_20_regular.svg
icons/cast-20.svg: 1.1.347 assets/Cast/SVG/ic_fluent_cast_20_regular.svg
icons/cellular-data-1-20.svg: 1.1.347 assets/Cellular Data 1/SVG/ic_fluent_cellular_data_1_20_regular.svg
icons/cellular-data-3-20.svg: 1.1.347 assets/Cellular Data 3/SVG/ic_fluent_cellular_data_3_20_regular.svg
icons/channel-20-filled.svg: 1.1.347 assets/Channel/SVG/ic_fluent_channel_20_filled.svg
icons/channel-20.svg: 1.1.347 assets/Channel/SVG/ic_fluent_channel_20_regular.svg
icons/channel-add-20.svg: 1.1.347 assets/Channel Add/SVG/ic_fluent_channel_add_20_regular.svg
icons/channel-add-nm-20.svg: 1.1.347 assets/Channel Add/SVG/ic_fluent_channel_add_20_regular.svg
icons/channel-arrow-left-20.svg: 1.1.347 assets/Channel Arrow Left/SVG/ic_fluent_channel_arrow_left_20_regular.svg
icons/channel-posts-top-20.svg: 1.1.347 assets/Text Add Space Before/SVG/ic_fluent_text_add_space_before_20_regular.svg
icons/channel-share-20.svg: 1.1.347 assets/Channel Share/SVG/ic_fluent_channel_share_20_regular.svg
icons/chat-20-filled.svg: 1.1.347 assets/Chat/SVG/ic_fluent_chat_20_filled.svg
icons/chat-20.svg: 1.1.347 assets/Chat/SVG/ic_fluent_chat_20_regular.svg
icons/chat-24.svg: 1.1.347 assets/Chat/SVG/ic_fluent_chat_24_regular.svg
icons/chat-add-20.svg: 1.1.347 assets/Chat Add/SVG/ic_fluent_chat_add_20_regular.svg
icons/chat-bubbles-20.svg: 1.1.347 assets/Chat/SVG/ic_fluent_chat_20_regular.svg
icons/chat-bubbles-off-20.svg: 1.1.347 assets/Chat Off/SVG/ic_fluent_chat_off_20_regular.svg
icons/chat-bubbles-question-20.svg: 1.1.347 assets/Chat Bubbles Question/SVG/ic_fluent_chat_bubbles_question_20_regular.svg
icons/chat-filled.svg: 1.1.347 assets/Chat/SVG/ic_fluent_chat_24_filled.svg
icons/chat-multiple-20-filled.svg: 1.1.347 assets/Chat Multiple/SVG/ic_fluent_chat_multiple_20_filled.svg
icons/chat-multiple-20.svg: 1.1.347 assets/Chat Multiple/SVG/ic_fluent_chat_multiple_20_regular.svg
icons/chat-multiple-checkmark-20-filled.svg: 1.1.347 assets/Chat Multiple Checkmark/SVG/ic_fluent_chat_multiple_checkmark_20_filled.svg
icons/chat-multiple-minus-20.svg: 1.1.347 assets/Chat Multiple Minus/SVG/ic_fluent_chat_multiple_minus_20_regular.svg
icons/chat-sparkle-20.svg: 1.1.347 assets/Chat Sparkle/SVG/ic_fluent_chat_sparkle_20_regular.svg
icons/chat.svg: 1.1.347 assets/Chat/SVG/ic_fluent_chat_24_regular.svg
icons/checkbox-checked-20-filled.svg: 1.1.347 assets/Checkbox Checked/SVG/ic_fluent_checkbox_checked_20_filled.svg
icons/checkbox-indeterminate-20.svg: 1.1.347 assets/Checkbox Indeterminate/SVG/ic_fluent_checkbox_indeterminate_20_regular.svg
icons/checkbox-unchecked-20.svg: 1.1.347 assets/Checkbox Unchecked/SVG/ic_fluent_checkbox_unchecked_20_regular.svg
icons/checkmark-12-filled.svg: 1.1.347 assets/Checkmark/SVG/ic_fluent_checkmark_12_filled.svg
icons/checkmark-12.svg: 1.1.347 assets/Checkmark/SVG/ic_fluent_checkmark_12_regular.svg
icons/checkmark-16.svg: 1.1.347 assets/Checkmark/SVG/ic_fluent_checkmark_16_regular.svg
icons/checkmark-20-filled.svg: 1.1.347 assets/Checkmark/SVG/ic_fluent_checkmark_20_filled.svg
icons/checkmark-20.svg: 1.1.347 assets/Checkmark/SVG/ic_fluent_checkmark_20_regular.svg
icons/checkmark-circle-16-filled.svg: 1.1.347 assets/Checkmark Circle/SVG/ic_fluent_checkmark_circle_16_filled.svg
icons/checkmark-circle-16.svg: 1.1.347 assets/Checkmark Circle/SVG/ic_fluent_checkmark_circle_16_regular.svg
icons/checkmark-circle-20-filled.svg: 1.1.347 assets/Checkmark Circle/SVG/ic_fluent_checkmark_circle_20_filled.svg
icons/checkmark-circle-20.svg: 1.1.347 assets/Checkmark Circle/SVG/ic_fluent_checkmark_circle_20_regular.svg
icons/chevron-circle-down-12.svg: 1.1.347 assets/Chevron Circle Down/SVG/ic_fluent_chevron_circle_down_12_regular.svg
icons/chevron-down-12.svg: 1.1.347 assets/Chevron Down/SVG/ic_fluent_chevron_down_12_regular.svg
icons/chevron-down-16.svg: 1.1.347 assets/Chevron Down/SVG/ic_fluent_chevron_down_16_regular.svg
icons/chevron-down-20.svg: 1.1.347 assets/Chevron Down/SVG/ic_fluent_chevron_down_20_regular.svg
icons/chevron-left-12.svg: 1.1.347 assets/Chevron Left/SVG/ic_fluent_chevron_left_12_regular.svg
icons/chevron-left-16.svg: 1.1.347 assets/Chevron Left/SVG/ic_fluent_chevron_left_16_regular.svg
icons/chevron-left-20.svg: 1.1.347 assets/Chevron Left/SVG/ic_fluent_chevron_left_20_regular.svg
icons/chevron-right-12.svg: 1.1.347 assets/Chevron Right/SVG/ic_fluent_chevron_right_12_regular.svg
icons/chevron-right-16.svg: 1.1.347 assets/Chevron Right/SVG/ic_fluent_chevron_right_16_regular.svg
icons/chevron-right-20.svg: 1.1.347 assets/Chevron Right/SVG/ic_fluent_chevron_right_20_regular.svg
icons/chevron-up-16.svg: 1.1.347 assets/Chevron Up/SVG/ic_fluent_chevron_up_16_regular.svg
icons/chevron-up-20.svg: 1.1.347 assets/Chevron Up/SVG/ic_fluent_chevron_up_20_regular.svg
icons/chevron-up-down-20-filled.svg: 1.1.347 assets/Chevron Up Down/SVG/ic_fluent_chevron_up_down_20_filled.svg
icons/chevron-up-down-20.svg: 1.1.347 assets/Chevron Up Down/SVG/ic_fluent_chevron_up_down_20_regular.svg
icons/circle-12.svg: 1.1.347 assets/Circle/SVG/ic_fluent_circle_12_regular.svg
icons/circle-16.svg: 1.1.347 assets/Circle/SVG/ic_fluent_circle_16_regular.svg
icons/circle-20-filled.svg: 1.1.347 assets/Circle/SVG/ic_fluent_circle_20_filled.svg
icons/circle-20.svg: 1.1.347 assets/Radio Button/SVG/ic_fluent_radio_button_20_regular.svg
icons/city-20.svg: 1.1.347 assets/City/SVG/ic_fluent_city_20_regular.svg
icons/clipboard-20.svg: 1.1.347 assets/Clipboard/SVG/ic_fluent_clipboard_20_regular.svg
icons/clipboard-task-list-20.svg: 1.1.347 assets/Clipboard Task List/SVG/ic_fluent_clipboard_task_list_20_regular_ltr.svg
icons/clipboard-task-list-ltr-24-filled.svg: 1.1.347 assets/Clipboard Task List LTR/SVG/ic_fluent_clipboard_task_list_ltr_24_filled.svg
icons/clipboard-task-list-ltr-24.svg: 1.1.347 assets/Clipboard Task List LTR/SVG/ic_fluent_clipboard_task_list_ltr_24_regular.svg
icons/clover-20.svg: 1.1.347 assets/Clover/SVG/ic_fluent_clover_20_regular.svg
icons/clock-12-filled.svg: 1.1.347 assets/Clock/SVG/ic_fluent_clock_12_filled.svg
icons/clock-12.svg: 1.1.347 assets/Clock/SVG/ic_fluent_clock_12_regular.svg
icons/clock-16.svg: 1.1.347 assets/Clock/SVG/ic_fluent_clock_16_regular.svg
icons/clock-20.svg: 1.1.347 assets/Clock/SVG/ic_fluent_clock_20_regular.svg
icons/clock-alarm-16-filled.svg: 1.1.347 assets/Clock Alarm/SVG/ic_fluent_clock_alarm_16_filled.svg
icons/clock-alarm-16.svg: 1.1.347 assets/Clock Alarm/SVG/ic_fluent_clock_alarm_16_regular.svg
icons/clock-alarm-20.svg: 1.1.347 assets/Clock Alarm/SVG/ic_fluent_clock_alarm_20_regular.svg
icons/closed-caption-20.svg: 1.1.347 assets/Closed Caption/SVG/ic_fluent_closed_caption_20_regular.svg
icons/closed-caption-card-20.svg: 1.1.347 assets/Closed Caption/SVG/ic_fluent_closed_caption_20_filled.svg
icons/cloud-16.svg: 1.1.347 assets/Cloud/SVG/ic_fluent_cloud_16_regular.svg
icons/cloud-20.svg: 1.1.347 assets/Cloud/SVG/ic_fluent_cloud_20_regular.svg
icons/cloud-add-20.svg: 1.1.347 assets/Cloud Arrow Up/SVG/ic_fluent_cloud_arrow_up_20_regular.svg
icons/cloud-arrow-up-20.svg: 1.1.347 assets/Cloud Arrow Up/SVG/ic_fluent_cloud_arrow_up_20_regular.svg
icons/code-16.svg: 1.1.330 assets/Code/SVG/ic_fluent_code_16_regular.svg
icons/code-20.svg: 1.1.347 assets/Code/SVG/ic_fluent_code_20_regular.svg
icons/code-block-20.svg: 1.1.347 assets/Code Block/SVG/ic_fluent_code_block_20_regular.svg
icons/comment-16-filled.svg: 1.1.347 assets/Comment/SVG/ic_fluent_comment_16_filled.svg
icons/comment-16.svg: 1.1.347 assets/Comment/SVG/ic_fluent_comment_16_regular.svg
icons/compass-northwest-20-filled.svg: 1.1.347 assets/Compass Northwest/SVG/ic_fluent_compass_northwest_20_filled.svg
icons/compass-northwest-20.svg: 1.1.347 assets/Compass Northwest/SVG/ic_fluent_compass_northwest_20_regular.svg
icons/compose-20.svg: 1.1.272 assets/Compose/SVG/ic_fluent_compose_20_regular.svg
icons/conference-room-20-filled.svg: 1.1.347 assets/Conference Room/SVG/ic_fluent_conference_room_20_filled.svg
icons/conference-room-20.svg: 1.1.347 assets/Conference Room/SVG/ic_fluent_conference_room_20_regular.svg
icons/conference-room-24.svg: 1.1.347 assets/Conference Room/SVG/ic_fluent_conference_room_24_regular.svg
icons/consult.svg: 1.1.347 assets/People Call/SVG/ic_fluent_people_call_24_regular.svg
icons/contact-card-20-filled.svg: 1.1.347 assets/Contact Card/SVG/ic_fluent_contact_card_20_filled.svg
icons/contact-card-20.svg: 1.1.347 assets/Contact Card/SVG/ic_fluent_contact_card_20_regular.svg
icons/contact-card-24-filled.svg: 1.1.347 assets/Contact Card/SVG/ic_fluent_contact_card_24_filled.svg
icons/contact-card-24.svg: 1.1.347 assets/Contact Card/SVG/ic_fluent_contact_card_24_regular.svg
icons/contact-card-inline-dark.svg: 1.1.347 assets/Contact Card/SVG/ic_fluent_contact_card_20_regular.svg (fill #7F85F5)
icons/contact-card-inline-light.svg: 1.1.347 assets/Contact Card/SVG/ic_fluent_contact_card_20_regular.svg (fill #4F52B2)
icons/content-camera-cleanup-on.svg: 1.1.347 assets/InPrivate Account/SVG/ic_fluent_inprivate_account_20_filled.svg (frame 14 16 3 2 14 16)
icons/content-camera-rotate.svg: 1.1.330 assets/Arrow Rotate Clockwise/SVG/ic_fluent_arrow_rotate_clockwise_20_filled.svg (frame 16 16 2 2 16 16)
icons/cookies-20.svg: 1.1.347 assets/Cookies/SVG/ic_fluent_cookies_20_regular.svg
icons/copilot-adjust-20-filled.svg: 1.1.347 assets/More Horizontal/SVG/ic_fluent_more_horizontal_20_filled.svg
icons/copilot-adjust-20.svg: 1.1.347 assets/More Horizontal/SVG/ic_fluent_more_horizontal_20_regular.svg
icons/copilot-custom-20-filled.svg: 1.1.347 assets/Color Line/SVG/ic_fluent_color_line_20_filled.svg
icons/copilot-custom-20.svg: 1.1.347 assets/Color Line/SVG/ic_fluent_color_line_20_regular.svg
icons/copilot-dislike-20-filled.svg: 1.1.330 assets/Thumb Dislike/SVG/ic_fluent_thumb_dislike_20_filled.svg
icons/copilot-dislike-20.svg: 1.1.330 assets/Thumb Dislike/SVG/ic_fluent_thumb_dislike_20_regular.svg
icons/copilot-like-20-filled.svg: 1.1.330 assets/Thumb Like/SVG/ic_fluent_thumb_like_20_filled.svg
icons/copilot-like-20.svg: 1.1.330 assets/Thumb Like/SVG/ic_fluent_thumb_like_20_regular.svg
icons/copilot-proofread-20-filled.svg: 1.1.347 assets/Document Text Toolbox/SVG/ic_fluent_document_text_toolbox_20_filled.svg
icons/copilot-proofread-20.svg: 1.1.347 assets/Document Text Toolbox/SVG/ic_fluent_document_text_toolbox_20_regular.svg
icons/copilot-rewrite-20-filled.svg: 1.1.347 assets/Pen Sparkle/SVG/ic_fluent_pen_sparkle_20_filled.svg
icons/copilot-rewrite-20.svg: 1.1.347 assets/Pen Sparkle/SVG/ic_fluent_pen_sparkle_20_regular.svg
icons/copilot-send-16.svg: 1.1.347 assets/Arrow Right/SVG/ic_fluent_arrow_right_20_regular.svg
icons/copy-16.svg: 1.1.347 assets/Copy/SVG/ic_fluent_copy_16_regular.svg
icons/copy-20.svg: 1.1.347 assets/Copy/SVG/ic_fluent_copy_20_regular.svg
icons/copy-add-20.svg: 1.1.347 assets/Copy Add/SVG/ic_fluent_copy_add_20_regular.svg
icons/copy-select-20.svg: 1.1.347 assets/Copy Select/SVG/ic_fluent_copy_select_20_regular.svg
icons/cursor-click-20.svg: 1.1.347 assets/Cursor Click/SVG/ic_fluent_cursor_click_20_regular.svg
icons/cut-20.svg: 1.1.347 assets/Cut/SVG/ic_fluent_cut_20_regular.svg
icons/dark-theme-20.svg: 1.1.347 assets/Dark Theme/SVG/ic_fluent_dark_theme_20_regular.svg
icons/data-area-20.svg: 1.1.272 assets/Data Area/SVG/ic_fluent_data_area_20_regular.svg
icons/data-bar-vertical-20.svg: 1.1.347 assets/Data Bar Vertical/SVG/ic_fluent_data_bar_vertical_20_regular.svg
icons/data-pie-20.svg: 1.1.347 assets/Data Pie/SVG/ic_fluent_data_pie_20_regular.svg
icons/delete-16.svg: 1.1.347 assets/Delete/SVG/ic_fluent_delete_16_regular.svg
icons/delete-20-filled.svg: 1.1.347 assets/Delete/SVG/ic_fluent_delete_20_filled.svg
icons/delete-20.svg: 1.1.347 assets/Delete/SVG/ic_fluent_delete_20_regular.svg
icons/delete-menu-20.svg: 1.1.347 assets/Delete/SVG/ic_fluent_delete_20_regular.svg
icons/desktop-20.svg: 1.1.347 assets/Desktop/SVG/ic_fluent_desktop_20_regular.svg
icons/desktop-speaker-20-filled.svg: 1.1.347 assets/Desktop Speaker/SVG/ic_fluent_desktop_speaker_20_filled.svg
icons/desktop-speaker-20.svg: 1.1.347 assets/Desktop Speaker/SVG/ic_fluent_desktop_speaker_20_regular.svg
icons/desktop-speaker-off-20.svg: 1.1.347 assets/Desktop Speaker Off/SVG/ic_fluent_desktop_speaker_off_20_regular.svg
icons/device-meeting-room-20.svg: 1.1.347 assets/Device Meeting Room/SVG/ic_fluent_device_meeting_room_20_regular.svg
icons/device-meeting-room-remote-20.svg: 1.1.347 assets/Device Meeting Room Remote/SVG/ic_fluent_device_meeting_room_remote_20_regular.svg
icons/dialpad-20.svg: 1.1.347 assets/Dialpad/SVG/ic_fluent_dialpad_20_regular.svg
icons/dialpad.svg: 1.1.347 assets/Dialpad/SVG/ic_fluent_dialpad_24_regular.svg
icons/discover-hide-channel-20.svg: 1.1.347 assets/Channel Dismiss/SVG/ic_fluent_channel_dismiss_20_regular.svg
icons/discover-hide-person-20.svg: 1.1.347 assets/Person Prohibited/SVG/ic_fluent_person_prohibited_20_regular.svg
icons/dismiss-12.svg: 1.1.347 assets/Dismiss/SVG/ic_fluent_dismiss_12_regular.svg
icons/dismiss-16-filled.svg: 1.1.347 assets/Dismiss/SVG/ic_fluent_dismiss_16_filled.svg
icons/dismiss-16.svg: 1.1.347 assets/Dismiss/SVG/ic_fluent_dismiss_16_regular.svg
icons/dismiss-20-filled.svg: 1.1.347 assets/Dismiss/SVG/ic_fluent_dismiss_20_filled.svg
icons/dismiss-20.svg: 1.1.347 assets/Dismiss/SVG/ic_fluent_dismiss_20_regular.svg
icons/dismiss-circle-20-filled.svg: 1.1.347 assets/Dismiss Circle/SVG/ic_fluent_dismiss_circle_20_filled.svg
icons/dismiss-circle-20.svg: 1.1.347 assets/Dismiss Circle/SVG/ic_fluent_dismiss_circle_20_regular.svg
icons/dismiss-square-20-filled.svg: 1.1.347 assets/Dismiss Square/SVG/ic_fluent_dismiss_square_20_filled.svg
icons/dismiss-square-20.svg: 1.1.347 assets/Dismiss Square/SVG/ic_fluent_dismiss_square_20_regular.svg
icons/dismiss-square-multiple-20.svg: 1.1.347 assets/Dismiss Square Multiple/SVG/ic_fluent_dismiss_square_multiple_20_regular.svg
icons/document-16.svg: 1.1.347 assets/Document/SVG/ic_fluent_document_16_regular.svg
icons/document-20-filled.svg: 1.1.347 assets/Document/SVG/ic_fluent_document_20_filled.svg
icons/document-20.svg: 1.1.347 assets/Document/SVG/ic_fluent_document_20_regular.svg
icons/document-arrow-up-20.svg: 1.1.347 assets/Document Arrow Up/SVG/ic_fluent_document_arrow_up_20_regular.svg
icons/document-edit-20.svg: 1.1.347 assets/Document Signature/SVG/ic_fluent_document_signature_20_regular.svg
icons/document-search-20.svg: 1.1.347 assets/Document Search/SVG/ic_fluent_document_search_20_regular.svg
icons/document-text-16.svg: 1.1.347 assets/Document Text/SVG/ic_fluent_document_text_16_regular.svg
icons/document-text-20.svg: 1.1.347 assets/Document Text/SVG/ic_fluent_document_text_20_regular.svg
icons/door-20.svg: 1.1.347 assets/Door/SVG/ic_fluent_door_20_regular.svg
icons/door-arrow-left-20.svg: 1.1.347 assets/Door Arrow Left/SVG/ic_fluent_door_arrow_left_20_regular.svg
icons/download-20.svg: 1.1.347 assets/Arrow Download/SVG/ic_fluent_arrow_download_20_regular.svg
icons/drafts-20.svg: 1.1.347 assets/Drafts/SVG/ic_fluent_drafts_20_regular.svg
icons/draw-text-20.svg: 1.1.347 assets/Draw Text/SVG/ic_fluent_draw_text_20_regular.svg
icons/dumbbell-20.svg: 1.1.347 assets/Dumbbell/SVG/ic_fluent_dumbbell_20_regular.svg
icons/echo-check-20.svg: 1.1.347 assets/Presence Available/SVG/ic_fluent_presence_available_20_regular.svg
icons/echo-error-16.svg: 1.1.347 assets/Triangle Up/SVG/ic_fluent_triangle_up_20_filled.svg (frame 20 20 2 2 16 16)
icons/echo-speaker-20.svg: 1.1.347 assets/Speaker 2/SVG/ic_fluent_speaker_2_20_filled.svg
icons/echo-video-20.svg: 1.1.347 assets/Video/SVG/ic_fluent_video_20_filled.svg
icons/echo-wifi-20.svg: 1.1.347 assets/WiFi 1/SVG/ic_fluent_wifi_1_20_filled.svg
icons/edit-16-filled.svg: 1.1.347 assets/Edit/SVG/ic_fluent_edit_16_filled.svg
icons/edit-16.svg: 1.1.347 assets/Edit/SVG/ic_fluent_edit_16_regular.svg
icons/edit-20-filled.svg: 1.1.347 assets/Edit/SVG/ic_fluent_edit_20_filled.svg
icons/edit-20.svg: 1.1.347 assets/Edit/SVG/ic_fluent_edit_20_regular.svg
icons/emoji-16.svg: 1.1.347 assets/Emoji/SVG/ic_fluent_emoji_16_regular.svg
icons/emoji-20-filled.svg: 1.1.347 assets/Emoji/SVG/ic_fluent_emoji_20_filled.svg
icons/emoji-20.svg: 1.1.347 assets/Emoji/SVG/ic_fluent_emoji_20_regular.svg
icons/emoji-24.svg: 1.1.347 assets/Emoji/SVG/ic_fluent_emoji_24_regular.svg
icons/emoji-add-16-filled.svg: 1.1.347 assets/Emoji Add/SVG/ic_fluent_emoji_add_20_filled.svg
icons/emoji-add-16.svg: 1.1.347 assets/Emoji Add/SVG/ic_fluent_emoji_add_20_regular.svg
icons/emoji-add-20-filled.svg: 1.1.347 assets/Emoji Add/SVG/ic_fluent_emoji_add_20_filled.svg
icons/emoji-add-20.svg: 1.1.347 assets/Emoji Add/SVG/ic_fluent_emoji_add_20_regular.svg
icons/emoji-edit-20-filled.svg: 1.1.347 assets/Emoji Edit/SVG/ic_fluent_emoji_edit_20_filled.svg
icons/emoji-edit-20.svg: 1.1.347 assets/Emoji Edit/SVG/ic_fluent_emoji_edit_20_regular.svg
icons/emoji-hand-20.svg: 1.1.347 assets/Emoji Hand/SVG/ic_fluent_emoji_hand_20_regular.svg
icons/emoji.svg: 1.1.347 assets/Emoji/SVG/ic_fluent_emoji_24_regular.svg
icons/eraser-20.svg: 1.1.347 assets/Eraser/SVG/ic_fluent_eraser_20_regular.svg
icons/error-circle-12-filled.svg: 1.1.347 assets/Error Circle/SVG/ic_fluent_error_circle_12_filled.svg
icons/error-circle-12.svg: 1.1.347 assets/Error Circle/SVG/ic_fluent_error_circle_12_regular.svg
icons/error-circle-20-filled.svg: 1.1.347 assets/Error Circle/SVG/ic_fluent_error_circle_20_filled.svg
icons/error-circle-20.svg: 1.1.347 assets/Error Circle/SVG/ic_fluent_error_circle_20_regular.svg
icons/error-circle-24.svg: 1.1.347 assets/Error Circle/SVG/ic_fluent_error_circle_24_regular.svg
icons/eye-16.svg: 1.1.347 assets/Eye/SVG/ic_fluent_eye_16_regular.svg
icons/eye-20.svg: 1.1.347 assets/Eye/SVG/ic_fluent_eye_20_regular.svg
icons/eye-off-20.svg: 1.1.347 assets/Eye Off/SVG/ic_fluent_eye_off_20_regular.svg
icons/file-32.svg: 1.1.347 assets/Document/SVG/ic_fluent_document_32_regular.svg
icons/file-image-32.svg: 1.1.347 assets/Image/SVG/ic_fluent_image_32_regular.svg
icons/file-text-32.svg: 1.1.347 assets/Document Text/SVG/ic_fluent_document_text_32_regular.svg
icons/file-video-32.svg: 1.1.347 assets/Video/SVG/ic_fluent_video_32_regular.svg
icons/file-zip-20.svg: 1.1.347 assets/Folder Zip/SVG/ic_fluent_folder_zip_20_regular.svg
icons/filter-20.svg: 1.1.347 assets/Filter/SVG/ic_fluent_filter_20_regular.svg
icons/flag-16.svg: 1.1.347 assets/Flag/SVG/ic_fluent_flag_16_regular.svg
icons/flag-20.svg: 1.1.347 assets/Flag/SVG/ic_fluent_flag_20_regular.svg
icons/flash-20.svg: 1.1.347 assets/Flash/SVG/ic_fluent_flash_20_regular.svg
icons/flip-horizontal-20.svg: 1.1.347 assets/Flip Horizontal/SVG/ic_fluent_flip_horizontal_20_regular.svg
icons/flow-20.svg: 1.1.347 assets/Flow/SVG/ic_fluent_flow_20_regular.svg
icons/flyout-mic-16.svg: 1.1.347 assets/Mic/SVG/ic_fluent_mic_20_regular.svg (frame 16 16 2 2 16 16)
icons/flyout-speaker-20.svg: 1.1.347 assets/Speaker 2/SVG/ic_fluent_speaker_2_20_regular.svg
icons/fmt-announcement-filled.svg: 1.1.347 assets/Megaphone/SVG/ic_fluent_megaphone_20_filled.svg
icons/fmt-announcement.svg: 1.1.347 assets/Megaphone/SVG/ic_fluent_megaphone_20_regular.svg
icons/fmt-bold.svg: 1.1.347 assets/Text Bold/SVG/ic_fluent_text_bold_20_regular.svg (frame 16 16 2 2 16 16)
icons/fmt-bullets.svg: 1.1.347 assets/Text Bullet List/SVG/ic_fluent_text_bullet_list_20_regular.svg (frame 16 16 2 1 16 16)
icons/fmt-clear-format.svg: 1.1.347 assets/Text Clear Formatting/SVG/ic_fluent_text_clear_formatting_20_regular.svg (frame 16 16 2 2 16 16)
icons/fmt-code-block.svg: 1.1.347 assets/Code Block/SVG/ic_fluent_code_block_20_regular.svg
icons/fmt-font-color.svg: 1.1.347 assets/Text Color/SVG/ic_fluent_text_color_20_regular.svg (frame 16 16 2 2 16 16)
icons/fmt-font-size.svg: 1.1.347 assets/Text Font Size/SVG/ic_fluent_text_font_size_20_regular.svg (frame 16 16 2 2 16 16)
icons/fmt-highlight.svg: 1.1.347 assets/Highlight/SVG/ic_fluent_highlight_20_regular.svg
icons/fmt-indent.svg: 1.1.347 assets/Text Indent Increase LTR/SVG/ic_fluent_text_indent_increase_ltr_20_regular.svg (frame 16 16 2 2 16 16)
icons/fmt-inline-code.svg: 1.1.330 assets/Code/SVG/ic_fluent_code_20_regular.svg (frame 16 16 2 2 16 16)
icons/fmt-italic.svg: 1.1.347 assets/Text Italic/SVG/ic_fluent_text_italic_20_regular.svg (frame 16 16 2 2 16 16)
icons/fmt-link.svg: 1.1.347 assets/Link/SVG/ic_fluent_link_20_regular.svg (frame 16 16 2 2 16 16)
icons/fmt-more.svg: 1.1.347 assets/More Horizontal/SVG/ic_fluent_more_horizontal_20_regular.svg (frame 16 16 2 2 16 16)
icons/fmt-numbers.svg: 1.1.347 assets/Text Number List LTR/SVG/ic_fluent_text_number_list_ltr_20_regular.svg (frame 16 16 2 2 16 16)
icons/fmt-outdent.svg: 1.1.347 assets/Text Indent Decrease/SVG/ic_fluent_text_indent_decrease_20_regular.svg (frame 16 16 2 2 16 16)
icons/fmt-quote.svg: 1.1.347 assets/Text Quote/SVG/ic_fluent_text_quote_20_regular.svg (frame 16 16 2 2 16 16)
icons/fmt-redo.svg: 1.1.347 assets/Arrow Redo/SVG/ic_fluent_arrow_redo_20_regular.svg (frame 16 16 2 2 16 16)
icons/fmt-rich-style.svg: 1.1.347 assets/Arrow Paragraph/SVG/ic_fluent_arrow_paragraph_20_regular.svg
icons/fmt-strike.svg: 1.1.347 assets/Text Strikethrough/SVG/ic_fluent_text_strikethrough_20_regular.svg (frame 16 16 2 2 16 16)
icons/fmt-table-delete.svg: 1.1.347 assets/Table Dismiss/SVG/ic_fluent_table_dismiss_20_regular.svg
icons/fmt-table-insert.svg: 1.1.347 assets/Table Add/SVG/ic_fluent_table_add_20_regular.svg
icons/fmt-table.svg: 1.1.347 assets/Table/SVG/ic_fluent_table_20_regular.svg (frame 16 16 2 2 16 16)
icons/fmt-underline.svg: 1.1.347 assets/Text Underline/SVG/ic_fluent_text_underline_20_regular.svg (frame 16 16 2 2 16 16)
icons/fmt-undo.svg: 1.1.347 assets/Arrow Undo/SVG/ic_fluent_arrow_undo_20_regular.svg (frame 16 16 2 2 16 16)
icons/folder-16.svg: 1.1.347 assets/Folder/SVG/ic_fluent_folder_16_regular.svg
icons/folder-20-filled.svg: 1.1.347 assets/Folder/SVG/ic_fluent_folder_20_filled.svg
icons/folder-20.svg: 1.1.347 assets/Folder/SVG/ic_fluent_folder_20_regular.svg
icons/folder-32-filled.svg: 1.1.347 assets/Folder/SVG/ic_fluent_folder_32_filled.svg
icons/folder-add-20.svg: 1.1.347 assets/Folder Add/SVG/ic_fluent_folder_add_20_regular.svg
icons/folder-arrow-right-16.svg: 1.1.347 assets/Folder Arrow Right/SVG/ic_fluent_folder_arrow_right_16_regular.svg
icons/folder-arrow-up-16.svg: 1.1.347 assets/Folder Arrow Up/SVG/ic_fluent_folder_arrow_up_16_regular.svg
icons/folder-arrow-up-20.svg: 1.1.347 assets/Folder Arrow Up/SVG/ic_fluent_folder_arrow_up_20_regular.svg
icons/followed-threads-20.svg: 1.1.347 assets/Chat Multiple Checkmark/SVG/ic_fluent_chat_multiple_checkmark_20_regular.svg
icons/font-decrease-20.svg: 1.1.347 assets/Font Decrease/SVG/ic_fluent_font_decrease_20_regular.svg
icons/font-increase-20.svg: 1.1.347 assets/Font Increase/SVG/ic_fluent_font_increase_20_regular.svg
icons/food-20.svg: 1.1.347 assets/Food/SVG/ic_fluent_food_20_regular.svg
icons/food-cake-20.svg: 1.1.347 assets/Food Cake/SVG/ic_fluent_food_cake_20_regular.svg
icons/food-pizza-20-filled.svg: 1.1.347 assets/Food Pizza/SVG/ic_fluent_food_pizza_20_filled.svg
icons/food-pizza-20.svg: 1.1.347 assets/Food Pizza/SVG/ic_fluent_food_pizza_20_regular.svg
icons/form-20.svg: 1.1.347 assets/Form/SVG/ic_fluent_form_20_regular.svg
icons/format-20-filled.svg: 1.1.347 assets/Text Edit Style/SVG/ic_fluent_text_edit_style_20_filled.svg
icons/format-20.svg: 1.1.347 assets/Text Edit Style/en/SVG/ic_fluent_text_edit_style_20_regular.svg
icons/frame-20.svg: 1.1.347 assets/Frame/SVG/ic_fluent_frame_20_regular.svg
icons/full-screen-maximize-16.svg: 1.1.347 assets/Full Screen Maximize/SVG/ic_fluent_full_screen_maximize_16_regular.svg
icons/full-screen-maximize-20.svg: 1.1.347 assets/Full Screen Maximize/SVG/ic_fluent_full_screen_maximize_20_regular.svg
icons/gallery-20.svg: 1.1.347 assets/Grid/SVG/ic_fluent_grid_20_regular.svg
icons/gif-20.svg: 1.1.347 assets/GIF/SVG/ic_fluent_gif_20_regular.svg
icons/glance-20.svg: 1.1.347 assets/Glance/SVG/ic_fluent_glance_20_regular.svg
icons/glance-horizontal-20.svg: 1.1.347 assets/Glance Horizontal/SVG/ic_fluent_glance_horizontal_20_regular.svg
icons/glasses-20.svg: 1.1.347 assets/Glasses/SVG/ic_fluent_glasses_20_regular.svg
icons/glasses-off-20.svg: 1.1.347 assets/Glasses Off/SVG/ic_fluent_glasses_off_20_regular.svg
icons/globe-16.svg: 1.1.347 assets/Globe/SVG/ic_fluent_globe_16_regular.svg
icons/globe-20-filled.svg: 1.1.347 assets/Globe/SVG/ic_fluent_globe_20_filled.svg
icons/globe-20.svg: 1.1.347 assets/Globe/SVG/ic_fluent_globe_20_regular.svg
icons/grid-16.svg: 1.1.347 assets/Grid/SVG/ic_fluent_grid_16_regular.svg
icons/grid-20-filled.svg: 1.1.347 assets/Grid/SVG/ic_fluent_grid_20_filled.svg
icons/grid-20.svg: 1.1.347 assets/Grid/SVG/ic_fluent_grid_20_regular.svg
icons/grid.svg: 1.1.347 assets/Grid/SVG/ic_fluent_grid_24_regular.svg
icons/guest-16-filled.svg: 1.1.347 assets/Person Guest/SVG/ic_fluent_person_guest_16_filled.svg
icons/guest-20.svg: 1.1.347 assets/Guest/SVG/ic_fluent_guest_20_regular.svg
icons/hand-left-24.svg: 1.1.347 assets/Hand Left/SVG/ic_fluent_hand_left_24_regular.svg
icons/hand-multiple-16-filled.svg: 1.1.347 assets/Hand Multiple/SVG/ic_fluent_hand_multiple_16_filled.svg
icons/hand-multiple-stack-20-filled.svg: 1.1.347 assets/Hand Multiple Stack/SVG/ic_fluent_hand_multiple_stack_20_filled.svg
icons/hand-point-20.svg: 1.1.347 assets/Hand Point/SVG/ic_fluent_hand_point_20_regular.svg
icons/hand-right-20-filled.svg: 1.1.347 assets/Hand Right/SVG/ic_fluent_hand_right_20_filled.svg
icons/hand-right-20.svg: 1.1.347 assets/Hand Right/SVG/ic_fluent_hand_right_20_regular.svg
icons/hand-right-off-20.svg: 1.1.347 assets/Hand Right Off/SVG/ic_fluent_hand_right_off_20_regular.svg
icons/hand.svg: 1.1.347 assets/Hand Left/SVG/ic_fluent_hand_left_24_regular.svg
icons/hand-wave-16.svg: 1.1.347 assets/Hand Wave/SVG/ic_fluent_hand_wave_16_regular.svg
icons/hand-wave-20.svg: 1.1.347 assets/Hand Wave/SVG/ic_fluent_hand_wave_20_regular.svg
icons/hat-graduation-20.svg: 1.1.347 assets/Hat Graduation/SVG/ic_fluent_hat_graduation_20_regular.svg
icons/headphones-20-filled.svg: 1.1.347 assets/Headphones/SVG/ic_fluent_headphones_20_filled.svg
icons/headphones-20.svg: 1.1.347 assets/Headphones/SVG/ic_fluent_headphones_20_regular.svg
icons/headset-20-filled.svg: 1.1.347 assets/Headset/SVG/ic_fluent_headset_20_filled.svg
icons/headset-20.svg: 1.1.347 assets/Headset/SVG/ic_fluent_headset_20_regular.svg
icons/heart-20.svg: 1.1.347 assets/Heart/SVG/ic_fluent_heart_20_regular.svg
icons/highlight-20.svg: 1.1.347 assets/Highlight/SVG/ic_fluent_highlight_20_regular.svg
icons/history-16.svg: 1.1.347 assets/History/SVG/ic_fluent_history_16_regular.svg
icons/history-20-filled.svg: 1.1.347 assets/History/SVG/ic_fluent_history_20_filled.svg
icons/history-20.svg: 1.1.347 assets/History/SVG/ic_fluent_history_20_regular.svg
icons/history-copilot-20.svg: 1.1.347 assets/History/SVG/ic_fluent_history_20_regular.svg
icons/home-16-filled.svg: 1.1.347 assets/Home/SVG/ic_fluent_home_16_filled.svg
icons/home-20-filled.svg: 1.1.347 assets/Home/SVG/ic_fluent_home_20_filled.svg
icons/home-20.svg: 1.1.347 assets/Home/SVG/ic_fluent_home_20_regular.svg
icons/image-20.svg: 1.1.347 assets/Image/SVG/ic_fluent_image_20_regular.svg
icons/image-add-20.svg: 1.1.347 assets/Image Add/SVG/ic_fluent_image_add_20_regular.svg
icons/image-add-24.svg: 1.1.347 assets/Image Add/SVG/ic_fluent_image_add_24_regular.svg
icons/image-edit-20.svg: 1.1.347 assets/Image Edit/SVG/ic_fluent_image_edit_20_regular.svg
icons/image-multiple-20-filled.svg: 1.1.347 assets/Image Multiple/SVG/ic_fluent_image_multiple_20_filled.svg
icons/image-multiple-20.svg: 1.1.347 assets/Image Multiple/SVG/ic_fluent_image_multiple_20_regular.svg
icons/image-sparkle-20.svg: 1.1.347 assets/Image Sparkle/SVG/ic_fluent_image_sparkle_20_regular.svg
icons/important-20-filled.svg: 1.1.347 assets/Important/SVG/ic_fluent_important_20_filled.svg
icons/important-20.svg: 1.1.347 assets/Important/SVG/ic_fluent_important_20_regular.svg
icons/info-12.svg: 1.1.347 assets/Info/SVG/ic_fluent_info_12_regular.svg
icons/info-16-regular.svg: 1.1.347 assets/Info/SVG/ic_fluent_info_16_regular.svg
icons/info-16.svg: 1.1.347 assets/Info/SVG/ic_fluent_info_16_filled.svg
icons/info-20-filled.svg: 1.1.347 assets/Info/SVG/ic_fluent_info_20_filled.svg
icons/info-20.svg: 1.1.347 assets/Info/SVG/ic_fluent_info_20_regular.svg
icons/ink-stroke-20.svg: 1.1.347 assets/Ink Stroke/SVG/ic_fluent_ink_stroke_20_regular.svg
icons/invite-check-16.svg: 1.1.347 assets/Checkmark/SVG/ic_fluent_checkmark_20_regular.svg (frame 16 16 2 2 16 16)
icons/invite-link-16.svg: 1.1.347 assets/Link/SVG/ic_fluent_link_20_filled.svg (frame 16 16 2 2 16 16)
icons/invite-mail-16.svg: 1.1.347 assets/Mail/SVG/ic_fluent_mail_20_regular.svg (frame 16 16 2 2 16 16)
icons/keyboard-20.svg: 1.1.347 assets/Keyboard/SVG/ic_fluent_keyboard_20_regular.svg
icons/laptop-20.svg: 1.1.347 assets/Laptop/SVG/ic_fluent_laptop_20_regular.svg
icons/layer-diagonal-add-20-filled.svg: 1.1.347 assets/Layer Diagonal Add/SVG/ic_fluent_layer_diagonal_add_20_filled.svg
icons/layer-diagonal-add-20.svg: 1.1.347 assets/Layer Diagonal Add/SVG/ic_fluent_layer_diagonal_add_20_regular.svg
icons/library-20.svg: 1.1.347 assets/Library/SVG/ic_fluent_library_20_regular.svg
icons/lightbulb-20-filled.svg: 1.1.347 assets/Lightbulb/SVG/ic_fluent_lightbulb_20_filled.svg
icons/lightbulb-20.svg: 1.1.347 assets/Lightbulb/SVG/ic_fluent_lightbulb_20_regular.svg
icons/lightbulb-filament-20-filled.svg: 1.1.347 assets/Lightbulb Filament/SVG/ic_fluent_lightbulb_filament_20_filled.svg
icons/lightbulb-filament-20.svg: 1.1.347 assets/Lightbulb Filament/SVG/ic_fluent_lightbulb_filament_20_regular.svg
icons/link-16.svg: 1.1.347 assets/Link/SVG/ic_fluent_link_16_regular.svg
icons/link-20.svg: 1.1.347 assets/Link/SVG/ic_fluent_link_20_regular.svg
icons/link-square-16.svg: 1.1.347 assets/Link Square/SVG/ic_fluent_link_square_16_regular.svg
icons/list-16.svg: 1.1.347 assets/List/SVG/ic_fluent_list_16_regular.svg
icons/list-filter-search-20-filled.svg: 1.1.272 assets/Search/SVG/ic_fluent_search_20_filled.svg
icons/list-filter-search-20.svg: 1.1.272 assets/Search/SVG/ic_fluent_search_20_regular.svg
icons/live-20.svg: 1.1.310 assets/Live/SVG/ic_fluent_live_20_regular.svg
icons/live-roster-14.svg: 1.1.347 assets/Device EQ/SVG/ic_fluent_device_eq_20_regular.svg
icons/live-roster-20-filled.svg: 1.1.347 assets/Device EQ/SVG/ic_fluent_device_eq_20_filled.svg
icons/local-language-20.svg: 1.1.347 assets/Local Language/SVG/ic_fluent_local_language_20_filled.svg
icons/location-20-filled.svg: 1.1.347 assets/Location/SVG/ic_fluent_location_20_filled.svg
icons/location-20.svg: 1.1.272 assets/Location/SVG/ic_fluent_location_20_regular.svg
icons/location-add-20.svg: 1.1.347 assets/Location Add/SVG/ic_fluent_location_add_20_regular.svg
icons/location-add-20-filled.svg: 1.1.347 assets/Location Add/SVG/ic_fluent_location_add_20_filled.svg
icons/location-live-20-filled.svg: 1.1.347 assets/Location Live/SVG/ic_fluent_location_live_20_filled.svg
icons/location-settings-20.svg: 1.1.347 assets/Location Settings/SVG/ic_fluent_location_settings_20_regular.svg
icons/lock-closed-16-filled.svg: 1.1.310 assets/Lock Closed/SVG/ic_fluent_lock_closed_16_filled.svg
icons/lock-closed-16.svg: 1.1.310 assets/Lock Closed/SVG/ic_fluent_lock_closed_16_regular.svg
icons/lock-closed-20-filled.svg: 1.1.310 assets/Lock Closed/SVG/ic_fluent_lock_closed_20_filled.svg
icons/lock-closed-20.svg: 1.1.310 assets/Lock Closed/SVG/ic_fluent_lock_closed_20_regular.svg
icons/lock-open-20.svg: 1.1.347 assets/Lock Open/SVG/ic_fluent_lock_open_20_regular.svg
icons/luggage-20.svg: 1.1.347 assets/Luggage/SVG/ic_fluent_luggage_20_regular.svg
icons/mail-20.svg: 1.1.347 assets/Mail/SVG/ic_fluent_mail_20_regular.svg
icons/mail-unread-20.svg: 1.1.347 assets/Glasses Off/SVG/ic_fluent_glasses_off_20_regular.svg
icons/manage-apps-20.svg: 1.1.347 assets/App Folder/SVG/ic_fluent_app_folder_20_regular.svg
icons/map-20.svg: 1.1.347 assets/Map/SVG/ic_fluent_map_20_regular.svg
icons/meeting-chat-20.svg: 1.1.347 assets/Calendar/SVG/ic_fluent_calendar_20_regular.svg
icons/megaphone-16.svg: 1.1.347 assets/Megaphone/SVG/ic_fluent_megaphone_16_regular.svg
icons/megaphone-loud-20.svg: 1.1.347 assets/Megaphone Loud/SVG/ic_fluent_megaphone_loud_20_regular.svg
icons/mention-16.svg: 1.1.347 assets/Mention/SVG/ic_fluent_mention_16_regular.svg
icons/mention-20-filled.svg: 1.1.310 assets/Mention/SVG/ic_fluent_mention_20_filled.svg
icons/mention-20.svg: 1.1.310 assets/Mention/SVG/ic_fluent_mention_20_regular.svg
icons/merge-calls.svg: 1.1.347 assets/Merge/SVG/ic_fluent_merge_20_regular.svg
icons/mic-20-filled.svg: 1.1.347 assets/Mic/SVG/ic_fluent_mic_20_filled.svg
icons/mic-20.svg: 1.1.347 assets/Mic/SVG/ic_fluent_mic_20_regular.svg
icons/mic-24.svg: 1.1.347 assets/Mic/SVG/ic_fluent_mic_24_regular.svg
icons/mic-off-20-filled.svg: 1.1.347 assets/Mic Off/SVG/ic_fluent_mic_off_20_filled.svg
icons/mic-off-20.svg: 1.1.347 assets/Mic Off/SVG/ic_fluent_mic_off_20_regular.svg
icons/mic-off-24.svg: 1.1.347 assets/Mic Off/SVG/ic_fluent_mic_off_24_regular.svg
icons/mic-off-card-20.svg: 1.1.347 assets/Mic Off/SVG/ic_fluent_mic_off_20_filled.svg
icons/mic-off.svg: 1.1.347 assets/Mic Off/SVG/ic_fluent_mic_off_24_regular.svg
icons/mic-prohibited-20-filled.svg: 1.1.347 assets/Mic Prohibited/SVG/ic_fluent_mic_prohibited_20_filled.svg
icons/mic-prohibited-20.svg: 1.1.347 assets/Mic Prohibited/SVG/ic_fluent_mic_prohibited_20_regular.svg
icons/microscope-20.svg: 1.1.347 assets/Vote/SVG/ic_fluent_vote_20_regular.svg
icons/mic.svg: 1.1.347 assets/Mic/SVG/ic_fluent_mic_24_regular.svg
icons/mo-access-filled.svg: 1.1.347 assets/Video Person/SVG/ic_fluent_video_person_20_filled.svg
icons/mo-accessibility-filled.svg: 1.1.347 assets/Accessibility/SVG/ic_fluent_accessibility_20_filled.svg
icons/mo-accessibility.svg: 1.1.347 assets/Accessibility/SVG/ic_fluent_accessibility_20_regular.svg
icons/mo-access.svg: 1.1.347 assets/Video Person/SVG/ic_fluent_video_person_20_regular.svg
icons/mo-participation-filled.svg: 1.1.347 assets/Comment Multiple/SVG/ic_fluent_comment_multiple_20_filled.svg
icons/mo-participation.svg: 1.1.347 assets/Comment Multiple/SVG/ic_fluent_comment_multiple_20_regular.svg
icons/mo-production-filled.svg: 1.1.310 assets/Live/SVG/ic_fluent_live_20_filled.svg
icons/mo-production.svg: 1.1.310 assets/Live/SVG/ic_fluent_live_20_regular.svg
icons/more-20.svg: 1.1.347 assets/More Horizontal/SVG/ic_fluent_more_horizontal_20_regular.svg
icons/more-24.svg: 1.1.347 assets/More Horizontal/SVG/ic_fluent_more_horizontal_24_regular.svg
icons/mo-recording-filled.svg: 1.1.347 assets/Record/SVG/ic_fluent_record_20_filled.svg
icons/mo-recording.svg: 1.1.347 assets/Record/SVG/ic_fluent_record_20_regular.svg
icons/more-filled.svg: 1.1.347 assets/More Horizontal/SVG/ic_fluent_more_horizontal_24_filled.svg
icons/more-horizontal-16.svg: 1.1.347 assets/More Horizontal/SVG/ic_fluent_more_horizontal_16_regular.svg
icons/more-horizontal-20-filled.svg: 1.1.347 assets/More Horizontal/SVG/ic_fluent_more_horizontal_20_filled.svg
icons/more-horizontal-20.svg: 1.1.347 assets/More Horizontal/SVG/ic_fluent_more_horizontal_20_regular.svg
icons/more.svg: 1.1.347 assets/More Horizontal/SVG/ic_fluent_more_horizontal_24_regular.svg
icons/mo-roles-filled.svg: 1.1.347 assets/Person/SVG/ic_fluent_person_20_filled.svg
icons/mo-roles.svg: 1.1.347 assets/Person/SVG/ic_fluent_person_20_regular.svg
icons/movies-and-tv-20.svg: 1.1.347 assets/Movies and TV/SVG/ic_fluent_movies_and_tv_20_regular.svg
icons/music-note-2-20-filled.svg: 1.1.347 assets/Music Note 2/SVG/ic_fluent_music_note_2_20_filled.svg
icons/music-note-2-20.svg: 1.1.347 assets/Music Note 2/SVG/ic_fluent_music_note_2_20_regular.svg
icons/nmc-accessibility.svg: 1.1.347 assets/Accessibility/SVG/ic_fluent_accessibility_20_regular.svg
icons/nmc-audio.svg: 1.1.347 assets/Speaker Settings/SVG/ic_fluent_speaker_settings_20_regular.svg
icons/nmc-bubbles.svg: 1.1.347 assets/Chat/SVG/ic_fluent_chat_20_regular.svg
icons/nmc-callme.svg: 1.1.347 assets/Call/SVG/ic_fluent_call_20_regular.svg
icons/nmc-camera-off.svg: 1.1.347 assets/Video Off/SVG/ic_fluent_video_off_20_regular.svg
icons/nmc-camera.svg: 1.1.347 assets/Video/SVG/ic_fluent_video_20_regular.svg
icons/nmc-captions-filled.svg: 1.1.347 assets/Closed Caption/SVG/ic_fluent_closed_caption_20_filled.svg
icons/nmc-captions.svg: 1.1.347 assets/Closed Caption/SVG/ic_fluent_closed_caption_20_regular.svg
icons/nmc-chat.svg: 1.1.347 assets/Chat/SVG/ic_fluent_chat_20_regular.svg
icons/nmc-controls.svg: 1.1.347 assets/Shield Settings/SVG/ic_fluent_shield_settings_20_regular.svg
icons/nmc-effects.svg: 1.1.347 assets/Video Person Sparkle/SVG/ic_fluent_video_person_sparkle_20_regular.svg
icons/nmc-focus.svg: 1.1.347 assets/Content View/SVG/ic_fluent_content_view_20_regular.svg
icons/nmc-fullscreen.svg: 1.1.347 assets/Page Fit/SVG/ic_fluent_page_fit_20_regular.svg
icons/nmc-gallery-right.svg: 1.1.347 assets/Panel Right Gallery/SVG/ic_fluent_panel_right_gallery_20_regular.svg
icons/nmc-gallery-size.svg: 1.1.347 assets/Slide Grid/SVG/ic_fluent_slide_grid_20_regular.svg
icons/nmc-health.svg: 1.1.347 assets/Pulse/SVG/ic_fluent_pulse_20_regular.svg
icons/nmc-help.svg: 1.1.347 assets/Question Circle/SVG/ic_fluent_question_circle_20_regular.svg
icons/nmc-hide-me.svg: 1.1.347 assets/Eye Off/SVG/ic_fluent_eye_off_20_regular.svg
icons/nmc-info.svg: 1.1.347 assets/Info/SVG/ic_fluent_info_20_regular.svg
icons/nmc-leave.svg: 1.1.347 assets/Call End/SVG/ic_fluent_call_end_20_filled.svg
icons/nmc-mic-off.svg: 1.1.347 assets/Mic Off/SVG/ic_fluent_mic_off_20_regular.svg
icons/nmc-mic.svg: 1.1.347 assets/Mic/SVG/ic_fluent_mic_20_regular.svg
icons/nmc-more.svg: 1.1.347 assets/More Horizontal/SVG/ic_fluent_more_horizontal_20_regular.svg
icons/nmc-move-after.svg: 1.1.347 assets/Arrow Right/SVG/ic_fluent_arrow_right_20_regular.svg
icons/nmc-move-before.svg: 1.1.347 assets/Arrow Left/SVG/ic_fluent_arrow_left_20_regular.svg
icons/nmc-notes.svg: 1.1.347 assets/Document One Page Multiple/SVG/ic_fluent_document_one_page_multiple_20_regular.svg
icons/nmc-people.svg: 1.1.347 assets/Person/SVG/ic_fluent_person_20_regular.svg
icons/nmc-pin.svg: 1.1.347 assets/Pin/SVG/ic_fluent_pin_20_regular.svg
icons/nmc-raise.svg: 1.1.347 assets/Hand Right/SVG/ic_fluent_hand_right_20_regular.svg
icons/nmc-react-filled.svg: 1.1.347 assets/Emoji Hand/SVG/ic_fluent_emoji_hand_20_filled.svg
icons/nmc-react.svg: 1.1.347 assets/Emoji Hand/SVG/ic_fluent_emoji_hand_20_regular.svg
icons/nmc-record.svg: 1.1.347 assets/Record/SVG/ic_fluent_record_20_regular.svg
icons/nmc-report.svg: 1.1.347 assets/Shield Error/SVG/ic_fluent_shield_error_20_regular.svg
icons/nmc-reset.svg: 1.1.347 assets/Arrow Reset/SVG/ic_fluent_arrow_reset_20_regular.svg
icons/nmc-rooms.svg: 1.1.347 assets/Breakout Room/SVG/ic_fluent_breakout_room_20_regular.svg
icons/nmc-room.svg: 1.1.347 assets/Tablet Laptop/SVG/ic_fluent_tablet_laptop_20_regular.svg
icons/nmc-rtt.svg: 1.1.347 assets/Slide Text Call/SVG/ic_fluent_slide_text_call_20_regular.svg
icons/nmc-settings.svg: 1.1.347 assets/Settings/SVG/ic_fluent_settings_20_regular.svg
icons/nmc-share-stop.svg: 1.1.347 assets/Share Screen Stop/SVG/ic_fluent_share_screen_stop_20_regular.svg
icons/nmc-share.svg: 1.1.347 assets/Share Screen Start/SVG/ic_fluent_share_screen_start_20_regular.svg
icons/nmc-show-me.svg: 1.1.347 assets/Eye/SVG/ic_fluent_eye_20_regular.svg
icons/nmc-speaker.svg: 1.1.347 assets/Person Circle/SVG/ic_fluent_person_circle_20_regular.svg
icons/nmc-timer.svg: 1.1.347 assets/Timer/SVG/ic_fluent_timer_20_regular.svg
icons/nmc-transcribe.svg: 1.1.347 assets/Slide Text Edit/SVG/ic_fluent_slide_text_edit_20_regular.svg
icons/nmc-unpin.svg: 1.1.347 assets/Pin Off/SVG/ic_fluent_pin_off_20_regular.svg
icons/nmc-videos-off.svg: 1.1.347 assets/Video Person Off/SVG/ic_fluent_video_person_off_20_regular.svg
icons/nmc-view.svg: 1.1.347 assets/Table Simple/SVG/ic_fluent_table_simple_20_regular.svg
icons/note-20.svg: 1.1.347 assets/Note/SVG/ic_fluent_note_20_regular.svg
icons/notebook-20-filled.svg: 1.1.347 assets/Notebook/SVG/ic_fluent_notebook_20_filled.svg
icons/notebook-20.svg: 1.1.347 assets/Notebook/SVG/ic_fluent_notebook_20_regular.svg
icons/note-edit-20.svg: 1.1.347 assets/Note Edit/SVG/ic_fluent_note_edit_20_regular.svg
icons/notepad-20.svg: 1.1.347 assets/Notepad/SVG/ic_fluent_notepad_20_regular.svg
icons/notepad-24.svg: 1.1.272 assets/Notepad/SVG/ic_fluent_notepad_24_regular.svg
icons/notify-available-20.svg: 1.1.347 assets/Shifts Availability/SVG/ic_fluent_shifts_availability_20_regular.svg
icons/number-symbol-20.svg: 1.1.347 assets/Number Symbol/SVG/ic_fluent_number_symbol_20_regular.svg
icons/number-symbol-square-20.svg: 1.1.347 assets/Number Symbol Square/SVG/ic_fluent_number_symbol_square_20_regular.svg
icons/onedrive-filled.svg: 1.1.347 assets/Cloud/SVG/ic_fluent_cloud_24_filled.svg
icons/onedrive.svg: 1.1.347 assets/Cloud/SVG/ic_fluent_cloud_24_regular.svg
icons/open-16.svg: 1.1.347 assets/Open/SVG/ic_fluent_open_16_regular.svg
icons/open-20-filled.svg: 1.1.347 assets/Open/SVG/ic_fluent_open_20_filled.svg
icons/open-20.svg: 1.1.347 assets/Open/SVG/ic_fluent_open_20_regular.svg
icons/open-window-20.svg: 1.1.310 assets/Window New/SVG/ic_fluent_window_new_20_regular.svg
icons/options-20.svg: 1.1.347 assets/Options/SVG/ic_fluent_options_20_regular.svg
icons/org-20.svg: 1.1.347 assets/Organization/SVG/ic_fluent_organization_20_regular.svg
icons/outlook-share-20.svg: 1.1.347 assets/Mail/SVG/ic_fluent_mail_20_regular.svg
icons/page-fit-20-filled.svg: 1.1.347 assets/Page Fit/SVG/ic_fluent_page_fit_20_filled.svg
icons/page-fit-20.svg: 1.1.347 assets/Page Fit/SVG/ic_fluent_page_fit_20_regular.svg
icons/paint-brush-20.svg: 1.1.347 assets/Paint Brush/SVG/ic_fluent_paint_brush_20_regular.svg
icons/paint-bucket-16.svg: 1.1.347 assets/Paint Bucket/SVG/ic_fluent_paint_bucket_16_regular.svg
icons/panel-left-20.svg: 1.1.347 assets/Panel Left/SVG/ic_fluent_panel_left_20_regular.svg
icons/panel-left-contract-20.svg: 1.1.347 assets/Panel Left Contract/SVG/ic_fluent_panel_left_contract_20_regular.svg
icons/panel-left-expand-20.svg: 1.1.347 assets/Panel Left Expand/SVG/ic_fluent_panel_left_expand_20_regular.svg
icons/panel-left-text-20-filled.svg: 1.1.347 assets/Panel Left Text/SVG/ic_fluent_panel_left_text_20_filled.svg
icons/panel-left-text-20.svg: 1.1.272 assets/Panel Left Text/SVG/ic_fluent_panel_left_text_20_filled.svg
icons/panel-right-16.svg: 1.1.347 assets/Panel Right/SVG/ic_fluent_panel_right_16_regular.svg
icons/panel-right-20.svg: 1.1.347 assets/Panel Right/SVG/ic_fluent_panel_right_20_regular.svg
icons/panel-right-contract-20-filled.svg: 1.1.347 assets/Panel Right Contract/SVG/ic_fluent_panel_right_contract_20_filled.svg
icons/panel-right-contract-20.svg: 1.1.347 assets/Panel Right Contract/SVG/ic_fluent_panel_right_contract_20_regular.svg
icons/panel-right-expand-20-filled.svg: 1.1.347 assets/Panel Right Expand/SVG/ic_fluent_panel_right_expand_20_filled.svg
icons/panel-right-expand-20.svg: 1.1.347 assets/Panel Right Expand/SVG/ic_fluent_panel_right_expand_20_regular.svg
icons/pause-20-filled.svg: 1.1.347 assets/Pause/SVG/ic_fluent_pause_20_filled.svg
icons/pause-20.svg: 1.1.347 assets/Pause/SVG/ic_fluent_pause_20_regular.svg
icons/pause.svg: 1.1.347 assets/Pause/SVG/ic_fluent_pause_24_regular.svg
icons/payment-20.svg: 1.1.347 assets/Payment/SVG/ic_fluent_payment_20_regular.svg
icons/pen-sparkle-16.svg: 1.1.347 assets/Pen Sparkle/SVG/ic_fluent_pen_sparkle_16_regular.svg
icons/pen-sparkle-20-filled.svg: 1.1.347 assets/Pen Sparkle/SVG/ic_fluent_pen_sparkle_20_filled.svg
icons/pen-sparkle-20.svg: 1.1.347 assets/Pen Sparkle/SVG/ic_fluent_pen_sparkle_20_regular.svg
icons/people-12.svg: 1.1.272 assets/People/SVG/ic_fluent_people_12_regular.svg
icons/people-16.svg: 1.1.347 assets/People/SVG/ic_fluent_people_16_regular.svg
icons/people-20-filled.svg: 1.1.347 assets/People/SVG/ic_fluent_people_20_filled.svg
icons/people-20.svg: 1.1.347 assets/People/SVG/ic_fluent_people_20_regular.svg
icons/people-add-20-filled.svg: 1.1.347 assets/People Add/SVG/ic_fluent_people_add_20_filled.svg
icons/people-add-20.svg: 1.1.347 assets/People Add/SVG/ic_fluent_people_add_20_regular.svg
icons/people-chat-20.svg: 1.1.347 assets/People Chat/SVG/ic_fluent_people_chat_20_regular.svg
icons/people-checkmark-20.svg: 1.1.347 assets/People Checkmark/SVG/ic_fluent_people_checkmark_20_regular.svg
icons/people-community-20.svg: 1.1.231 assets/People Community/SVG/ic_fluent_people_community_20_regular.svg
icons/people-community-24-filled.svg: 1.1.347 assets/People Community/SVG/ic_fluent_people_community_24_filled.svg
icons/people-community-24.svg: 1.1.347 assets/People Community/SVG/ic_fluent_people_community_24_regular.svg
icons/people-community-join-20.svg: 1.1.347 assets/Person Add/SVG/ic_fluent_person_add_20_regular.svg
icons/people-error-16-filled.svg: 1.1.347 assets/Person Error/SVG/ic_fluent_person_error_16_filled.svg
icons/people-list-20.svg: 1.1.347 assets/People List/SVG/ic_fluent_people_list_20_regular.svg
icons/people-settings-20.svg: 1.1.347 assets/People Settings/SVG/ic_fluent_people_settings_20_regular.svg
icons/people.svg: 1.1.347 assets/People/SVG/ic_fluent_people_24_regular.svg
icons/people-sync-20.svg: 1.1.347 assets/People Sync/SVG/ic_fluent_people_sync_20_regular.svg
icons/people-team-16-filled.svg: 1.1.347 assets/People Team/SVG/ic_fluent_people_team_16_filled.svg
icons/people-team-16.svg: 1.1.347 assets/People Team/SVG/ic_fluent_people_team_16_regular.svg
icons/people-team-20-filled.svg: 1.1.347 assets/People Team/SVG/ic_fluent_people_team_20_filled.svg
icons/people-team-20.svg: 1.1.347 assets/People Team/SVG/ic_fluent_people_team_20_regular.svg
icons/people-team-add-20.svg: 1.1.347 assets/People Team Add/SVG/ic_fluent_people_team_add_20_regular.svg
icons/people-team-filled.svg: 1.1.347 assets/People Team/SVG/ic_fluent_people_team_24_filled.svg
icons/people-team-join-20.svg: 1.1.347 assets/Person Add/SVG/ic_fluent_person_add_20_regular.svg
icons/people-team-new-20.svg: 1.1.347 assets/People Add/SVG/ic_fluent_people_add_20_regular.svg
icons/people-team.svg: 1.1.347 assets/People Team/SVG/ic_fluent_people_team_24_regular.svg
icons/person-16.svg: 1.1.347 assets/Person/SVG/ic_fluent_person_16_regular.svg
icons/person-20-filled.svg: 1.1.347 assets/Person/SVG/ic_fluent_person_20_filled.svg
icons/person-20.svg: 1.1.347 assets/Person/SVG/ic_fluent_person_20_regular.svg
icons/person-add-16.svg: 1.1.347 assets/Person Add/SVG/ic_fluent_person_add_16_regular.svg
icons/person-add-20.svg: 1.1.347 assets/Person Add/SVG/ic_fluent_person_add_20_regular.svg
icons/person-alert-24-filled.svg: 1.1.347 assets/Person Alert/SVG/ic_fluent_person_alert_24_filled.svg
icons/person-alert-24.svg: 1.1.347 assets/Person Alert/SVG/ic_fluent_person_alert_24_regular.svg
icons/person-arrow-left-20.svg: 1.1.347 assets/Person Arrow Left/SVG/ic_fluent_person_arrow_left_20_regular.svg
icons/person-available-20.svg: 1.1.347 assets/Person Available/SVG/ic_fluent_person_available_20_regular.svg
icons/person-call-20.svg: 1.1.347 assets/Person Call/SVG/ic_fluent_person_call_20_regular.svg
icons/person-circle-20.svg: 1.1.347 assets/Person Circle/SVG/ic_fluent_person_circle_20_regular.svg
icons/person-edit-20.svg: 1.1.347 assets/Person Edit/SVG/ic_fluent_person_edit_20_regular.svg
icons/person-feedback-20.svg: 1.1.347 assets/Person Feedback/SVG/ic_fluent_person_feedback_20_regular.svg
icons/person-heart-20-filled.svg: 1.1.347 assets/Person Heart/SVG/ic_fluent_person_heart_20_filled.svg
icons/person-heart-20.svg: 1.1.347 assets/Person Heart/SVG/ic_fluent_person_heart_20_regular.svg
icons/person-prohibited-20.svg: 1.1.347 assets/Person Prohibited/SVG/ic_fluent_person_prohibited_20_regular.svg
icons/person-question-mark-20.svg: 1.1.347 assets/Person Question Mark/SVG/ic_fluent_person_question_mark_20_regular.svg
icons/person-remove-20.svg: 1.1.347 assets/Person Delete/SVG/ic_fluent_person_delete_20_regular.svg
icons/person-search-20.svg: 1.1.347 assets/Person Search/SVG/ic_fluent_person_search_20_regular.svg
icons/person-sound-spatial-20.svg: 1.1.347 assets/Person Sound Spatial/SVG/ic_fluent_person_sound_spatial_20_regular.svg
icons/person-support-20-filled.svg: 1.1.347 assets/Person Support/SVG/ic_fluent_person_support_20_filled.svg
icons/person-unverified-16-dark.svg: 1.1.347 assets/Person Question Mark/SVG/ic_fluent_person_question_mark_16_filled.svg (fill #ADADAD)
icons/person-unverified-16-filled.svg: 1.1.347 assets/Person Question Mark/SVG/ic_fluent_person_question_mark_16_filled.svg
icons/person-unverified-16-light.svg: 1.1.347 assets/Person Question Mark/SVG/ic_fluent_person_question_mark_16_filled.svg (fill #616161)
icons/person-unverified-16.svg: 1.1.347 assets/Person Question Mark/SVG/ic_fluent_person_question_mark_16_filled.svg
icons/person-voice-16.svg: 1.1.347 assets/Person Voice/SVG/ic_fluent_person_voice_16_regular.svg
icons/person-voice-20.svg: 1.1.347 assets/Person Voice/SVG/ic_fluent_person_voice_20_regular.svg
icons/phone-20.svg: 1.1.347 assets/Phone/SVG/ic_fluent_phone_20_regular.svg
icons/phone-desktop-20.svg: 1.1.347 assets/Phone Desktop/SVG/ic_fluent_phone_desktop_20_regular.svg
icons/phone-desktop-add-20.svg: 1.1.347 assets/Phone Desktop Add/SVG/ic_fluent_phone_desktop_add_20_regular.svg
icons/phone-mobile-20.svg: 1.1.347 assets/Phone/SVG/ic_fluent_phone_20_filled.svg (frame 20 20 2 2 16 16)
icons/photo-filter-20.svg: 1.1.347 assets/Photo Filter/SVG/ic_fluent_photo_filter_20_regular.svg
icons/picture-in-picture-exit-20-filled.svg: 1.1.347 assets/Expand Up Right/SVG/ic_fluent_expand_up_right_20_filled.svg
icons/picture-in-picture-exit-20.svg: 1.1.347 assets/Expand Up Right/SVG/ic_fluent_expand_up_right_20_regular.svg
icons/pill-20.svg: 1.1.347 assets/Pill/SVG/ic_fluent_pill_20_regular.svg
icons/pin-16-filled.svg: 1.1.347 assets/Pin/SVG/ic_fluent_pin_16_filled.svg
icons/pin-16.svg: 1.1.347 assets/Pin/SVG/ic_fluent_pin_16_regular.svg
icons/pin-20-filled.svg: 1.1.347 assets/Pin/SVG/ic_fluent_pin_20_filled.svg
icons/pin-20.svg: 1.1.347 assets/Pin/SVG/ic_fluent_pin_20_regular.svg
icons/pin-off-20.svg: 1.1.347 assets/Pin Off/SVG/ic_fluent_pin_off_20_regular.svg
icons/play-20-filled.svg: 1.1.347 assets/Play/SVG/ic_fluent_play_20_filled.svg
icons/play-20.svg: 1.1.347 assets/Play/SVG/ic_fluent_play_20_regular.svg
icons/play-circle-20-filled.svg: 1.1.347 assets/Play Circle/SVG/ic_fluent_play_circle_20_filled.svg
icons/play-circle-20.svg: 1.1.347 assets/Play Circle/SVG/ic_fluent_play_circle_20_regular.svg
icons/plug-connected-20.svg: 1.1.347 assets/Plug Connected/SVG/ic_fluent_plug_connected_24_regular.svg
icons/premium-16.svg: 1.1.347 assets/Premium/SVG/ic_fluent_premium_16_regular.svg
icons/premium-20.svg: 1.1.347 assets/Premium/SVG/ic_fluent_premium_20_regular.svg
icons/premium-24-filled.svg: 1.1.347 assets/Premium/SVG/ic_fluent_premium_24_filled.svg
icons/premium-24.svg: 1.1.347 assets/Premium/SVG/ic_fluent_premium_24_regular.svg
icons/presence-available-10.svg: 1.1.347 assets/Presence Available/SVG/ic_fluent_presence_available_10_filled.svg
icons/presence-available-12.svg: 1.1.347 assets/Presence Available/SVG/ic_fluent_presence_available_12_filled.svg
icons/presence-available-16.svg: 1.1.347 assets/Presence Available/SVG/ic_fluent_presence_available_16_filled.svg
icons/presence-available-10-regular.svg: 1.1.347 assets/Presence Available/SVG/ic_fluent_presence_available_10_regular.svg
icons/presence-available-12-regular.svg: 1.1.347 assets/Presence Available/SVG/ic_fluent_presence_available_12_regular.svg
icons/presence-available-16-regular.svg: 1.1.347 assets/Presence Available/SVG/ic_fluent_presence_available_16_regular.svg
icons/presence-available-20-regular.svg: 1.1.347 assets/Presence Available/SVG/ic_fluent_presence_available_20_regular.svg
icons/presence-available-20.svg: 1.1.347 assets/Presence Available/SVG/ic_fluent_presence_available_20_filled.svg
icons/presence-away-10.svg: 1.1.347 assets/Presence Away/SVG/ic_fluent_presence_away_10_filled.svg
icons/presence-away-12.svg: 1.1.347 assets/Presence Away/SVG/ic_fluent_presence_away_12_filled.svg
icons/presence-away-16.svg: 1.1.347 assets/Presence Away/SVG/ic_fluent_presence_away_16_filled.svg
icons/presence-away-20.svg: 1.1.347 assets/Presence Away/SVG/ic_fluent_presence_away_20_filled.svg
icons/presence-blocked-10.svg: 1.1.347 assets/Presence Blocked/SVG/ic_fluent_presence_blocked_10_regular.svg
icons/presence-blocked-12.svg: 1.1.347 assets/Presence Blocked/SVG/ic_fluent_presence_blocked_12_regular.svg
icons/presence-blocked-16.svg: 1.1.347 assets/Presence Blocked/SVG/ic_fluent_presence_blocked_16_regular.svg
icons/presence-blocked-20.svg: 1.1.347 assets/Presence Blocked/SVG/ic_fluent_presence_blocked_20_regular.svg
icons/presence-busy-10.svg: 1.1.347 assets/Presence Busy/SVG/ic_fluent_presence_busy_10_filled.svg
icons/presence-busy-12.svg: 1.1.347 assets/Presence Busy/SVG/ic_fluent_presence_busy_12_filled.svg
icons/presence-busy-16.svg: 1.1.347 assets/Presence Busy/SVG/ic_fluent_presence_busy_16_filled.svg
icons/presence-busy-20.svg: 1.1.347 assets/Presence Busy/SVG/ic_fluent_presence_busy_20_filled.svg
icons/presence-dnd-10.svg: 1.1.347 assets/Presence DND/SVG/ic_fluent_presence_dnd_10_filled.svg
icons/presence-dnd-12.svg: 1.1.347 assets/Presence DND/SVG/ic_fluent_presence_dnd_12_filled.svg
icons/presence-dnd-16.svg: 1.1.347 assets/Presence DND/SVG/ic_fluent_presence_dnd_16_filled.svg
icons/presence-dnd-20.svg: 1.1.347 assets/Presence DND/SVG/ic_fluent_presence_dnd_20_filled.svg
icons/presence-dnd-10-regular.svg: 1.1.347 assets/Presence DND/SVG/ic_fluent_presence_dnd_10_regular.svg
icons/presence-dnd-12-regular.svg: 1.1.347 assets/Presence DND/SVG/ic_fluent_presence_dnd_12_regular.svg
icons/presence-dnd-16-regular.svg: 1.1.347 assets/Presence DND/SVG/ic_fluent_presence_dnd_16_regular.svg
icons/presence-dnd-20-regular.svg: 1.1.347 assets/Presence DND/SVG/ic_fluent_presence_dnd_20_regular.svg
icons/presence-offline-10.svg: 1.1.347 assets/Presence Offline/SVG/ic_fluent_presence_offline_10_regular.svg
icons/presence-offline-12.svg: 1.1.347 assets/Presence Offline/SVG/ic_fluent_presence_offline_12_regular.svg
icons/presence-offline-16.svg: 1.1.347 assets/Presence Offline/SVG/ic_fluent_presence_offline_16_regular.svg
icons/presence-offline-20.svg: 1.1.347 assets/Presence Offline/SVG/ic_fluent_presence_offline_20_regular.svg
icons/presence-oof-10.svg: 1.1.347 assets/Presence OOF/SVG/ic_fluent_presence_oof_10_regular.svg
icons/presence-oof-12.svg: 1.1.347 assets/Presence OOF/SVG/ic_fluent_presence_oof_12_regular.svg
icons/presence-oof-16.svg: 1.1.347 assets/Presence OOF/SVG/ic_fluent_presence_oof_16_regular.svg
icons/presence-oof-20.svg: 1.1.347 assets/Presence OOF/SVG/ic_fluent_presence_oof_20_regular.svg
icons/presence-unknown-10.svg: 1.1.347 assets/Presence Unknown/SVG/ic_fluent_presence_unknown_10_regular.svg
icons/presence-unknown-12.svg: 1.1.347 assets/Presence Unknown/SVG/ic_fluent_presence_unknown_12_regular.svg
icons/presence-unknown-16.svg: 1.1.347 assets/Presence Unknown/SVG/ic_fluent_presence_unknown_16_regular.svg
icons/presence-unknown-20.svg: 1.1.347 assets/Presence Unknown/SVG/ic_fluent_presence_unknown_20_regular.svg
icons/presenter-off-20.svg: 1.1.347 assets/Presenter Off/SVG/ic_fluent_presenter_off_20_regular.svg
icons/print-20.svg: 1.1.347 assets/Print/SVG/ic_fluent_print_20_regular.svg
icons/prohibited-12.svg: 1.1.347 assets/Prohibited/SVG/ic_fluent_prohibited_12_regular.svg
icons/prohibited-20-regular.svg: 1.1.347 assets/Prohibited/SVG/ic_fluent_prohibited_20_regular.svg
icons/prohibited-20.svg: 1.1.347 assets/Prohibited/SVG/ic_fluent_prohibited_20_filled.svg
icons/pulse-20.svg: 1.1.347 assets/Pulse/SVG/ic_fluent_pulse_20_regular.svg
icons/question-20.svg: 1.1.347 assets/Question/SVG/ic_fluent_question_20_regular.svg
icons/question-circle-20-filled.svg: 1.1.347 assets/Question Circle/SVG/ic_fluent_question_circle_20_filled.svg
icons/question-circle-20.svg: 1.1.347 assets/Question Circle/SVG/ic_fluent_question_circle_20_regular.svg
icons/quote-reply-20-filled.svg: 1.1.347 assets/Text Quote/SVG/ic_fluent_text_quote_20_filled.svg
icons/quote-reply-20.svg: 1.1.347 assets/Text Quote/SVG/ic_fluent_text_quote_20_regular.svg
icons/radio-button-20-filled.svg: 1.1.347 assets/Radio Button/SVG/ic_fluent_radio_button_20_filled.svg
icons/radio-off-20.svg: 1.1.347 assets/Radio Button/SVG/ic_fluent_radio_button_20_regular.svg
icons/radio-on-20.svg: 1.1.347 assets/Radio Button/SVG/ic_fluent_radio_button_20_filled.svg
icons/read-aloud-20.svg: 1.1.347 assets/Read Aloud/SVG/ic_fluent_read_aloud_20_regular.svg
icons/read-receipt-20.svg: 1.1.347 assets/Eye/SVG/ic_fluent_eye_20_regular.svg
icons/real-time-text-20.svg: 1.1.347 assets/Slide Text Call/SVG/ic_fluent_slide_text_call_20_regular.svg
icons/record-20-filled.svg: 1.1.347 assets/Record/SVG/ic_fluent_record_20_filled.svg
icons/record-20.svg: 1.1.347 assets/Record/SVG/ic_fluent_record_20_regular.svg
icons/record-stop-20.svg: 1.1.347 assets/Record Stop/SVG/ic_fluent_record_stop_20_regular.svg
icons/rectangle-landscape-20-filled.svg: 1.1.347 assets/Rectangle Landscape/SVG/ic_fluent_rectangle_landscape_20_filled.svg
icons/rectangle-landscape-20.svg: 1.1.347 assets/Rectangle Landscape/SVG/ic_fluent_rectangle_landscape_20_regular.svg
icons/rename-16.svg: 1.1.347 assets/Rename/SVG/ic_fluent_rename_16_regular.svg
icons/rename-20.svg: 1.1.330 assets/Rename/SVG/ic_fluent_rename_20_regular.svg
icons/re-order-16.svg: 1.1.347 assets/Re Order/SVG/ic_fluent_re_order_16_regular.svg
icons/re-order-dots-horizontal-20.svg: 1.1.347 assets/Re Order Dots Horizontal/SVG/ic_fluent_re_order_dots_horizontal_20_regular.svg
icons/re-order-dots-vertical-16.svg: 1.1.347 assets/Re Order Dots Vertical/SVG/ic_fluent_re_order_dots_vertical_16_regular.svg
icons/replay-20.svg: 1.1.347 assets/Replay/SVG/ic_fluent_replay_20_regular.svg
icons/report-message-20.svg: 1.1.347 assets/Shield Error/SVG/ic_fluent_shield_error_20_regular.svg
icons/rocket-20.svg: 1.1.347 assets/Rocket/SVG/ic_fluent_rocket_20_regular.svg
icons/room-display-16.svg: 1.1.347 assets/TV/SVG/ic_fluent_tv_20_regular.svg
icons/room-remote-captions.svg: 1.1.347 assets/Closed Caption/SVG/ic_fluent_closed_caption_20_filled.svg (frame 20 20 2 2 16 16)
icons/room-remote-layout.svg: 1.1.347 assets/Table Simple/SVG/ic_fluent_table_simple_20_filled.svg (frame 20 20 2 2 16 16)
icons/room-remote-mic-off.svg: 1.1.347 assets/Mic Off/SVG/ic_fluent_mic_off_20_filled.svg (frame 20 20 2 2 16 16)
icons/room-remote-mic.svg: 1.1.347 assets/Mic/SVG/ic_fluent_mic_20_filled.svg (frame 20 20 2 2 16 16)
icons/room-remote-speaker.svg: 1.1.347 assets/Speaker 2/SVG/ic_fluent_speaker_2_20_filled.svg (frame 20 20 2 2 16 16)
icons/room-remote-video-off.svg: 1.1.198 assets/Video Off/SVG/ic_fluent_video_off_20_filled.svg (frame 20 20 2 2 16 16)
icons/room-remote-video.svg: 1.1.347 assets/Video/SVG/ic_fluent_video_20_filled.svg (frame 20 20 2 2 16 16)
icons/room-remote-volume-down.svg: 1.1.347 assets/Line Horizontal 1/SVG/ic_fluent_line_horizontal_1_16_regular.svg
icons/room-remote-volume-up.svg: 1.1.347 assets/Add/SVG/ic_fluent_add_20_filled.svg (frame 20 20 2.25 2.25 16 16)
icons/roster-mic-20.svg: 1.1.347 assets/Mic/SVG/ic_fluent_mic_20_filled.svg
icons/run-20.svg: 1.1.347 assets/Run/SVG/ic_fluent_run_20_regular.svg
icons/save-20.svg: 1.1.347 assets/Save/SVG/ic_fluent_save_20_regular.svg
icons/scale-fill-20.svg: 1.1.347 assets/Scale Fill/SVG/ic_fluent_scale_fill_20_regular.svg
icons/scale-fit-20.svg: 1.1.347 assets/Scale Fit/SVG/ic_fluent_scale_fit_20_regular.svg
icons/scb-annotate.svg: 1.1.347 assets/Pen/SVG/ic_fluent_pen_20_regular.svg
icons/scb-chat.svg: 1.1.347 assets/Chat/SVG/ic_fluent_chat_20_regular.svg
icons/scb-dragger.svg: 1.1.347 assets/Re Order Dots Vertical/SVG/ic_fluent_re_order_dots_vertical_20_regular.svg
icons/scb-give-control.svg: 1.1.347 assets/Cursor Hover/SVG/ic_fluent_cursor_hover_20_regular.svg
icons/scb-layout.svg: 1.1.347 assets/Rectangle Landscape/SVG/ic_fluent_rectangle_landscape_20_regular.svg
icons/scb-more.svg: 1.1.347 assets/More Horizontal/SVG/ic_fluent_more_horizontal_20_regular.svg
icons/scb-people.svg: 1.1.347 assets/Person/SVG/ic_fluent_person_20_regular.svg
icons/scb-pin.svg: 1.1.347 assets/Pin/SVG/ic_fluent_pin_20_filled.svg
icons/scb-share-sound.svg: 1.1.347 assets/Desktop Speaker Off/SVG/ic_fluent_desktop_speaker_off_20_regular.svg
icons/scb-stop-sharing.svg: 1.1.347 assets/Share Screen Stop/SVG/ic_fluent_share_screen_stop_20_filled.svg
icons/screenshot-20.svg: 1.1.347 assets/Screenshot/SVG/ic_fluent_screenshot_20_regular.svg
icons/search-16.svg: 1.1.347 assets/Search/SVG/ic_fluent_search_16_regular.svg
icons/search-20-filled.svg: 1.1.347 assets/Search/SVG/ic_fluent_search_20_filled.svg
icons/search-20.svg: 1.1.347 assets/Search/SVG/ic_fluent_search_20_regular.svg
icons/section-add-20.svg: 1.1.347 assets/Collections Add/SVG/ic_fluent_collections_add_20_regular.svg
icons/seen-12.svg: 1.1.347 assets/Eye/SVG/ic_fluent_eye_12_filled.svg
icons/seen-16.svg: 1.1.347 assets/Eye/SVG/ic_fluent_eye_16_filled.svg
icons/select-object-20.svg: 1.1.347 assets/Select Object/SVG/ic_fluent_select_object_20_regular.svg
icons/send-16.svg: 1.1.347 assets/Send/SVG/ic_fluent_send_16_regular.svg
icons/send-20-filled.svg: 1.1.347 assets/Send/SVG/ic_fluent_send_20_filled.svg
icons/send-20.svg: 1.1.347 assets/Send/SVG/ic_fluent_send_20_regular.svg
icons/send-clock-20.svg: 1.1.347 assets/Send Clock/SVG/ic_fluent_send_clock_20_regular.svg
icons/sent-12.svg: 1.1.347 assets/Checkmark Circle/SVG/ic_fluent_checkmark_circle_12_regular.svg
icons/sent-16.svg: 1.1.347 assets/Checkmark Circle/SVG/ic_fluent_checkmark_circle_16_regular.svg
icons/settings-16.svg: 1.1.347 assets/Settings/SVG/ic_fluent_settings_16_regular.svg
icons/settings-20-filled.svg: 1.1.347 assets/Settings/SVG/ic_fluent_settings_20_filled.svg
icons/settings-20.svg: 1.1.347 assets/Settings/SVG/ic_fluent_settings_20_regular.svg
icons/share-16.svg: 1.1.347 assets/Share/SVG/ic_fluent_share_16_regular.svg
icons/share-20.svg: 1.1.347 assets/Share/SVG/ic_fluent_share_20_regular.svg
icons/share-browse-computer.svg: 1.1.347 assets/Arrow Upload/SVG/ic_fluent_arrow_upload_20_filled.svg
icons/share-content-camera.svg: 1.1.347 assets/Scan Camera/SVG/ic_fluent_scan_camera_20_filled.svg
icons/share-forward-20.svg: 1.1.272 assets/Arrow Forward/SVG/ic_fluent_arrow_forward_20_regular.svg
icons/share-invite-20.svg: 1.1.272 assets/Share/SVG/ic_fluent_share_20_regular.svg
icons/share-layout-content-filled.svg: 1.1.347 assets/Rectangle Landscape/SVG/ic_fluent_rectangle_landscape_20_filled.svg
icons/share-layout-content.svg: 1.1.347 assets/Rectangle Landscape/SVG/ic_fluent_rectangle_landscape_20_regular.svg
icons/share-layout-reporter-filled.svg: 1.1.347 assets/Share Screen Person Overlay/SVG/ic_fluent_share_screen_person_overlay_20_filled.svg
icons/share-layout-reporter.svg: 1.1.347 assets/Share Screen Person Overlay/SVG/ic_fluent_share_screen_person_overlay_20_regular.svg
icons/share-layout-sidebyside-filled.svg: 1.1.347 assets/Share Screen Person Overlay Inside/SVG/ic_fluent_share_screen_person_overlay_inside_20_filled.svg
icons/share-layout-sidebyside.svg: 1.1.347 assets/Share Screen Person Overlay Inside/SVG/ic_fluent_share_screen_person_overlay_inside_20_regular.svg
icons/share-layout-standout-filled.svg: 1.1.347 assets/Share Screen Person/SVG/ic_fluent_share_screen_person_20_filled.svg
icons/share-layout-standout.svg: 1.1.347 assets/Share Screen Person/SVG/ic_fluent_share_screen_person_20_regular.svg
icons/share-screen-start-20.svg: 1.1.347 assets/Share Screen Start/SVG/ic_fluent_share_screen_start_20_regular.svg
icons/share-screen-stop-20-filled.svg: 1.1.347 assets/Share Screen Stop/SVG/ic_fluent_share_screen_stop_20_filled.svg
icons/share-screen-stop.svg: 1.1.347 assets/Share Screen Stop/SVG/ic_fluent_share_screen_stop_24_regular.svg
icons/share-screen.svg: 1.1.347 assets/Share Screen Start/SVG/ic_fluent_share_screen_start_24_regular.svg
icons/shield-20-filled.svg: 1.1.347 assets/Shield/SVG/ic_fluent_shield_20_filled.svg
icons/shield-20.svg: 1.1.347 assets/Shield/SVG/ic_fluent_shield_20_regular.svg
icons/shield-24.svg: 1.1.347 assets/Shield/SVG/ic_fluent_shield_24_regular.svg
icons/shield-checkmark-20.svg: 1.1.347 assets/Shield Checkmark/SVG/ic_fluent_shield_checkmark_20_regular.svg
icons/shield-error-20.svg: 1.1.347 assets/Shield Error/SVG/ic_fluent_shield_error_20_regular.svg
icons/shield-keyhole-20-filled.svg: 1.1.347 assets/Shield Keyhole/SVG/ic_fluent_shield_keyhole_20_filled.svg
icons/shield-keyhole-20.svg: 1.1.347 assets/Shield Keyhole/SVG/ic_fluent_shield_keyhole_20_regular.svg
icons/shield-task-24.svg: 1.1.347 assets/Shield Task/SVG/ic_fluent_shield_task_24_regular.svg
icons/sign-language-20.svg: 1.1.347 assets/Hand Multiple Stack/SVG/ic_fluent_hand_multiple_stack_20_filled.svg
icons/skip-back-10-20.svg: 1.1.347 assets/Skip Back 10/SVG/ic_fluent_skip_back_10_20_regular.svg
icons/skip-forward-10-20.svg: 1.1.347 assets/Skip Forward 10/SVG/ic_fluent_skip_forward_10_20_regular.svg
icons/slide-text-20-filled.svg: 1.1.347 assets/Slide Text/SVG/ic_fluent_slide_text_20_filled.svg
icons/slide-text-20.svg: 1.1.347 assets/Slide Text/SVG/ic_fluent_slide_text_20_regular.svg
icons/sound-wave-circle-20.svg: 1.1.347 assets/Sound Wave Circle/SVG/ic_fluent_sound_wave_circle_20_regular.svg
icons/sound-wave-circle-sparkle-20.svg: 1.1.347 assets/Sound Wave Circle Sparkle/SVG/ic_fluent_sound_wave_circle_sparkle_20_regular.svg
icons/sparkle-12.svg: 1.1.347 assets/Sparkle/SVG/ic_fluent_sparkle_12_regular.svg
icons/sparkle-16.svg: 1.1.347 assets/Sparkle/SVG/ic_fluent_sparkle_16_regular.svg
icons/sparkle-20-filled.svg: 1.1.347 assets/Sparkle/SVG/ic_fluent_sparkle_20_filled.svg
icons/sparkle-20.svg: 1.1.347 assets/Sparkle/SVG/ic_fluent_sparkle_20_regular.svg
icons/sparkle-off-20-regular.svg: 1.1.347 assets/Sparkle Off/SVG/ic_fluent_sparkle_off_20_regular.svg
icons/speaker-2-16.svg: 1.1.347 assets/Speaker 2/SVG/ic_fluent_speaker_2_16_regular.svg
icons/speaker-2-20.svg: 1.1.347 assets/Speaker 2/SVG/ic_fluent_speaker_2_20_regular.svg
icons/speaker-mute-20-filled.svg: 1.1.347 assets/Speaker Mute/SVG/ic_fluent_speaker_mute_20_filled.svg
icons/speaker-mute-20.svg: 1.1.347 assets/Speaker Mute/SVG/ic_fluent_speaker_mute_20_regular.svg
icons/speaker-settings-20.svg: 1.1.347 assets/Speaker Settings/SVG/ic_fluent_speaker_settings_20_regular.svg
icons/speaker.svg: 1.1.347 assets/Speaker 2/SVG/ic_fluent_speaker_2_24_regular.svg
icons/speaker-view-20.svg: 1.1.347 assets/Person Square/SVG/ic_fluent_person_square_20_regular.svg
icons/split-vertical-20.svg: 1.1.347 assets/Split Vertical/SVG/ic_fluent_split_vertical_20_regular.svg
icons/sport-soccer-20.svg: 1.1.347 assets/Sport Soccer/SVG/ic_fluent_sport_soccer_20_regular.svg
icons/spotlight-20.svg: 1.1.347 assets/Video Person Star/SVG/ic_fluent_video_person_star_20_regular.svg
icons/square-multiple-20.svg: 1.1.347 assets/Square Multiple/SVG/ic_fluent_square_multiple_20_regular.svg
icons/star-12-filled.svg: 1.1.347 assets/Star/SVG/ic_fluent_star_12_filled.svg
icons/star-16-filled.svg: 1.1.347 assets/Star/SVG/ic_fluent_star_16_filled.svg
icons/star-16.svg: 1.1.347 assets/Star/SVG/ic_fluent_star_16_regular.svg
icons/star-20-filled.svg: 1.1.347 assets/Star/SVG/ic_fluent_star_20_filled.svg
icons/star-20.svg: 1.1.347 assets/Star/SVG/ic_fluent_star_20_regular.svg
icons/star-28-filled.svg: 1.1.347 assets/Star/SVG/ic_fluent_star_28_filled.svg
icons/star-28.svg: 1.1.347 assets/Star/SVG/ic_fluent_star_28_regular.svg
icons/star-add-20.svg: 1.1.347 assets/Star Add/SVG/ic_fluent_star_add_20_regular.svg
icons/star-emphasis-20.svg: 1.1.347 assets/Star Emphasis/SVG/ic_fluent_star_emphasis_20_regular.svg
icons/star-emphasis-24.svg: 1.1.347 assets/Star Emphasis/SVG/ic_fluent_star_emphasis_24_regular.svg
icons/star-off-20.svg: 1.1.347 assets/Star Off/SVG/ic_fluent_star_off_20_regular.svg
icons/status-20.svg: 1.1.347 assets/Status/SVG/ic_fluent_status_20_regular.svg
icons/sticker-20.svg: 1.1.347 assets/Sticker/SVG/ic_fluent_sticker_20_regular.svg
icons/stop-20-filled.svg: 1.1.347 assets/Stop/SVG/ic_fluent_stop_20_filled.svg
icons/storyline-add-20.svg: 1.1.347 assets/Person Board/SVG/ic_fluent_person_board_20_regular.svg
icons/subtract-16.svg: 1.1.347 assets/Subtract/SVG/ic_fluent_subtract_16_regular.svg
icons/subtract-20-filled.svg: 1.1.347 assets/Subtract/SVG/ic_fluent_subtract_20_filled.svg
icons/subtract-20.svg: 1.1.347 assets/Subtract/SVG/ic_fluent_subtract_20_regular.svg
icons/subtract-circle-20.svg: 1.1.347 assets/Subtract Circle/SVG/ic_fluent_subtract_circle_20_regular.svg
icons/surface-hub-20.svg: 1.1.347 assets/Surface Hub/SVG/ic_fluent_surface_hub_20_regular.svg
icons/symbols-20.svg: 1.1.347 assets/Symbols/SVG/ic_fluent_symbols_20_regular.svg
icons/tab-desktop-20.svg: 1.1.347 assets/Tab Desktop/SVG/ic_fluent_tab_desktop_20_regular.svg
icons/table-20.svg: 1.1.347 assets/Table/SVG/ic_fluent_table_20_regular.svg
icons/table-arrow-up-20.svg: 1.1.347 assets/Table Arrow Up/SVG/ic_fluent_table_arrow_up_20_regular.svg
icons/table-link-20.svg: 1.1.347 assets/Table Link/SVG/ic_fluent_table_link_20_regular.svg
icons/tag-20-filled.svg: 1.1.347 assets/Tag/SVG/ic_fluent_tag_20_filled.svg
icons/tag-20.svg: 1.1.347 assets/Tag/SVG/ic_fluent_tag_20_regular.svg
icons/tag-24.svg: 1.1.347 assets/Tag/SVG/ic_fluent_tag_24_regular.svg
icons/take-control-20.svg: 1.1.347 assets/Desktop Cursor/SVG/ic_fluent_desktop_cursor_20_filled.svg
icons/target-arrow-20.svg: 1.1.347 assets/Target Arrow/SVG/ic_fluent_target_arrow_20_regular.svg
icons/task-list-ltr-20.svg: 1.1.347 assets/Task List LTR/SVG/ic_fluent_task_list_ltr_20_regular.svg
icons/task-list-square-20.svg: 1.1.347 assets/Task List Square LTR/SVG/ic_fluent_task_list_square_ltr_20_regular.svg
icons/teams-filled.svg: 1.1.347 assets/People Team/SVG/ic_fluent_people_team_24_filled.svg
icons/teams.svg: 1.1.347 assets/People Team/SVG/ic_fluent_people_team_24_regular.svg
icons/test-call-20.svg: 1.1.347 assets/Video Person Call/SVG/ic_fluent_video_person_call_20_regular.svg
icons/text-align-justify-20.svg: 1.1.347 assets/Line Horizontal 3/SVG/ic_fluent_line_horizontal_3_20_regular.svg
icons/text-align-left-16.svg: 1.1.347 assets/Text Align Left/SVG/ic_fluent_text_align_left_16_regular.svg
icons/text-align-left-20-filled.svg: 1.1.347 assets/List/SVG/ic_fluent_list_20_filled.svg
icons/text-align-left-20.svg: 1.1.347 assets/List/SVG/ic_fluent_list_20_regular.svg
icons/text-bold-20.svg: 1.1.347 assets/Text Bold/en/SVG/ic_fluent_text_bold_20_regular.svg
icons/textbox-20.svg: 1.1.347 assets/TextBox/SVG/ic_fluent_textbox_20_regular.svg
icons/text-bullet-list-20.svg: 1.1.347 assets/Text Bullet List LTR/SVG/ic_fluent_text_bullet_list_ltr_20_regular.svg
icons/text-bullets-20.svg: 1.1.347 assets/Text Bullet List/SVG/ic_fluent_text_bullet_list_20_regular.svg
icons/text-description-20.svg: 1.1.347 assets/Text Description/SVG/ic_fluent_text_description_20_regular.svg
icons/text-edit-style-20.svg: 1.1.347 assets/Text Edit Style/en/SVG/ic_fluent_text_edit_style_20_regular.svg
icons/text-font-20.svg: 1.1.347 assets/Text Font/SVG/ic_fluent_text_font_20_regular.svg
icons/text-italic-20.svg: 1.1.347 assets/Text Italic/en/SVG/ic_fluent_text_italic_20_regular.svg
icons/text-numbers-20.svg: 1.1.347 assets/Text Number List LTR/SVG/ic_fluent_text_number_list_ltr_20_regular.svg
icons/text-proofing-tools-20.svg: 1.1.347 assets/Text Proofing Tools/en/SVG/ic_fluent_text_proofing_tools_20_regular.svg
icons/text-sort-ascending-16.svg: 1.1.347 assets/Text Sort Ascending/en/SVG/ic_fluent_text_sort_ascending_16_regular.svg
icons/text-sort-ascending-20.svg: 1.1.347 assets/Text Sort Ascending/SVG/ic_fluent_text_sort_ascending_20_regular.svg
icons/text-sort-descending-16.svg: 1.1.347 assets/Text Sort Descending/en/SVG/ic_fluent_text_sort_descending_16_regular.svg
icons/text-sort-descending-20.svg: 1.1.347 assets/Text Sort Descending/SVG/ic_fluent_text_sort_descending_20_regular.svg
icons/text-strike-20.svg: 1.1.347 assets/Text Strikethrough/en/SVG/ic_fluent_text_strikethrough_20_regular.svg
icons/text-underline-20.svg: 1.1.347 assets/Text Underline/en/SVG/ic_fluent_text_underline_20_regular.svg
icons/thumb-dislike-16-filled.svg: 1.1.330 assets/Thumb Dislike/SVG/ic_fluent_thumb_dislike_16_filled.svg
icons/thumb-dislike-16.svg: 1.1.330 assets/Thumb Dislike/SVG/ic_fluent_thumb_dislike_16_regular.svg
icons/thumb-dislike-20-filled.svg: 1.1.330 assets/Thumb Dislike/SVG/ic_fluent_thumb_dislike_20_filled.svg
icons/thumb-dislike-20.svg: 1.1.330 assets/Thumb Dislike/SVG/ic_fluent_thumb_dislike_20_regular.svg
icons/thumb-like-16-filled.svg: 1.1.330 assets/Thumb Like/SVG/ic_fluent_thumb_like_16_filled.svg
icons/thumb-like-16.svg: 1.1.330 assets/Thumb Like/SVG/ic_fluent_thumb_like_16_regular.svg
icons/thumb-like-20-filled.svg: 1.1.330 assets/Thumb Like/SVG/ic_fluent_thumb_like_20_filled.svg
icons/thumb-like-20.svg: 1.1.330 assets/Thumb Like/SVG/ic_fluent_thumb_like_20_regular.svg
icons/ticket-diagonal-20-filled.svg: 1.1.347 assets/Ticket Diagonal/SVG/ic_fluent_ticket_diagonal_20_filled.svg
icons/ticket-diagonal-20.svg: 1.1.347 assets/Ticket Diagonal/SVG/ic_fluent_ticket_diagonal_20_regular.svg
icons/tile-check-filled.svg: 1.1.347 assets/Checkmark/SVG/ic_fluent_checkmark_12_filled.svg (frame 16 16 1 1 10 10)
icons/tile-check-outline.svg: 1.1.347 assets/Checkmark/SVG/ic_fluent_checkmark_12_regular.svg (frame 16 16 1 1 10 10)
icons/timer-20.svg: 1.1.347 assets/Timer/SVG/ic_fluent_timer_20_regular.svg
icons/toolbox-20.svg: 1.1.347 assets/Toolbox/SVG/ic_fluent_toolbox_20_regular.svg
icons/top-speed-20.svg: 1.1.347 assets/Top Speed/SVG/ic_fluent_top_speed_20_regular.svg
icons/transcript-panel-20.svg: 1.1.347 assets/Slide Text/SVG/ic_fluent_slide_text_20_regular.svg
icons/translate-16.svg: 1.1.347 assets/Local Language/SVG/ic_fluent_local_language_16_regular.svg
icons/translate-20-filled.svg: 1.1.347 assets/Translate/SVG/ic_fluent_translate_20_filled.svg
icons/translate-20.svg: 1.1.347 assets/Translate/SVG/ic_fluent_translate_20_regular.svg
icons/translate-auto-20.svg: 1.1.347 assets/Translate Auto/SVG/ic_fluent_translate_auto_20_regular.svg
icons/trophy-20.svg: 1.1.347 assets/Trophy/SVG/ic_fluent_trophy_20_regular.svg
icons/tv-20.svg: 1.1.347 assets/TV/SVG/ic_fluent_tv_20_regular.svg
icons/tv-arrow-right-20.svg: 1.1.347 assets/TV Arrow Right/SVG/ic_fluent_tv_arrow_right_20_regular.svg
icons/usb-plug-20.svg: 1.1.347 assets/USB Plug/SVG/ic_fluent_usb_plug_20_regular.svg
icons/vehicle-bicycle-20.svg: 1.1.347 assets/Vehicle Bicycle/SVG/ic_fluent_vehicle_bicycle_20_regular.svg
icons/vehicle-bus-20.svg: 1.1.347 assets/Vehicle Bus/SVG/ic_fluent_vehicle_bus_20_regular.svg
icons/vehicle-car-20.svg: 1.1.347 assets/Vehicle Car/SVG/ic_fluent_vehicle_car_20_regular.svg
icons/vehicle-truck-profile-16.svg: 1.1.347 assets/Vehicle Truck Profile/SVG/ic_fluent_vehicle_truck_profile_16_regular.svg
icons/vehicle-truck-profile-20.svg: 1.1.347 assets/Vehicle Truck Profile/SVG/ic_fluent_vehicle_truck_profile_20_regular.svg
icons/video-16.svg: 1.1.347 assets/Video/SVG/ic_fluent_video_16_regular.svg
icons/video-20-filled.svg: 1.1.347 assets/Video/SVG/ic_fluent_video_20_filled.svg
icons/video-20.svg: 1.1.347 assets/Video/SVG/ic_fluent_video_20_regular.svg
icons/video-24-filled.svg: 1.1.347 assets/Video/SVG/ic_fluent_video_24_filled.svg
icons/video-24.svg: 1.1.347 assets/Video/SVG/ic_fluent_video_24_regular.svg
icons/video-add-20.svg: 1.1.347 assets/Video Add/SVG/ic_fluent_video_add_20_regular.svg
icons/video-background-effect-20-filled.svg: 1.1.347 assets/Video Background Effect/SVG/ic_fluent_video_background_effect_20_filled.svg
icons/video-background-effect-20.svg: 1.1.347 assets/Video Person Sparkle/SVG/ic_fluent_video_person_sparkle_20_regular.svg
icons/video-chat-20.svg: 1.1.347 assets/Video Chat/SVG/ic_fluent_video_chat_20_regular.svg
icons/video-clip-20.svg: 1.1.347 assets/Video Clip/SVG/ic_fluent_video_clip_20_regular.svg
icons/video-clip-multiple-16.svg: 1.1.347 assets/Video Clip Multiple/SVG/ic_fluent_video_clip_multiple_16_regular.svg
icons/video-filled.svg: 1.1.347 assets/Video/SVG/ic_fluent_video_24_filled.svg
icons/video-off-20.svg: 1.1.347 assets/Video Off/SVG/ic_fluent_video_off_20_regular.svg
icons/video-off.svg: 1.1.347 assets/Video Off/SVG/ic_fluent_video_off_24_regular.svg
icons/video-person-20-filled.svg: 1.1.347 assets/Video Person/SVG/ic_fluent_video_person_20_filled.svg
icons/video-person-20.svg: 1.1.347 assets/Video Person/SVG/ic_fluent_video_person_20_regular.svg
icons/video-person-call-20.svg: 1.1.347 assets/Video Person Call/SVG/ic_fluent_video_person_call_20_regular.svg
icons/video-person-off-20.svg: 1.1.347 assets/Video Person Off/SVG/ic_fluent_video_person_off_20_regular.svg
icons/video-prohibited-20-filled.svg: 1.1.347 assets/Video Prohibited/SVG/ic_fluent_video_prohibited_20_filled.svg
icons/video-prohibited-20.svg: 1.1.310 assets/Video Prohibited/SVG/ic_fluent_video_prohibited_20_regular.svg
icons/video.svg: 1.1.347 assets/Video/SVG/ic_fluent_video_24_regular.svg
icons/view-check-16.svg: 1.1.347 assets/Checkmark/SVG/ic_fluent_checkmark_20_regular.svg
icons/view-chevron-16.svg: 1.1.347 assets/Chevron Right/SVG/ic_fluent_chevron_right_20_regular.svg
icons/view-focus-20.svg: 1.1.347 assets/Content View/SVG/ic_fluent_content_view_20_regular.svg
icons/view-gallery-20.svg: 1.1.347 assets/Table Simple/SVG/ic_fluent_table_simple_20_regular.svg
icons/view-gallery-size-20.svg: 1.1.347 assets/Slide Grid/SVG/ic_fluent_slide_grid_20_regular.svg
icons/view-speaker-20.svg: 1.1.347 assets/Person Circle/SVG/ic_fluent_person_circle_20_regular.svg
icons/view-videos-first-20.svg: 1.1.347 assets/Video Multiple/SVG/ic_fluent_video_multiple_20_regular.svg
icons/voicemail-16-filled.svg: 1.1.347 assets/Voicemail/SVG/ic_fluent_voicemail_16_filled.svg
icons/voicemail-20.svg: 1.1.347 assets/Voicemail/SVG/ic_fluent_voicemail_20_regular.svg
icons/voicemail-arrow-back-20.svg: 1.1.347 assets/Voicemail Arrow Back/SVG/ic_fluent_voicemail_arrow_back_20_regular.svg
icons/vote-20.svg: 1.1.347 assets/Vote/SVG/ic_fluent_vote_20_regular.svg
icons/waffle-20.svg: 1.1.347 assets/Grid Dots/SVG/ic_fluent_grid_dots_20_regular.svg
icons/wand-20-filled.svg: 1.1.347 assets/Wand/SVG/ic_fluent_wand_20_filled.svg
icons/wand-20.svg: 1.1.347 assets/Wand/SVG/ic_fluent_wand_20_regular.svg
icons/warning-12-filled.svg: 1.1.347 assets/Warning/SVG/ic_fluent_warning_12_filled.svg
icons/warning-16-filled.svg: 1.1.347 assets/Warning/SVG/ic_fluent_warning_16_filled.svg
icons/warning-20-filled.svg: 1.1.347 assets/Warning/SVG/ic_fluent_warning_20_filled.svg
icons/warning-20.svg: 1.1.310 assets/Warning/SVG/ic_fluent_warning_20_regular.svg
icons/weather-sunny-20.svg: 1.1.347 assets/Weather Sunny/SVG/ic_fluent_weather_sunny_20_regular.svg
icons/webhook-20.svg: 1.1.347 assets/Molecule/SVG/ic_fluent_molecule_20_regular.svg
icons/whiteboard-20.svg: 1.1.347 assets/Whiteboard/SVG/ic_fluent_whiteboard_20_regular.svg
icons/window-layout-20.svg: 1.1.347 assets/App Generic/SVG/ic_fluent_app_generic_20_filled.svg
icons/window-new-20.svg: 1.1.347 assets/Window New/SVG/ic_fluent_window_new_20_regular.svg
icons/window-new-24.svg: 1.1.310 assets/Window New/SVG/ic_fluent_window_new_24_regular.svg
icons/wrench-20.svg: 1.1.347 assets/Wrench/SVG/ic_fluent_wrench_20_regular.svg
icons/zoom-in-20.svg: 1.1.347 assets/Zoom In/SVG/ic_fluent_zoom_in_20_regular.svg
icons/zoom-out-20.svg: 1.1.272 assets/Zoom Out/SVG/ic_fluent_zoom_out_20_regular.svg
icons/location-off-20.svg: 1.1.347 assets/Location Off/SVG/ic_fluent_location_off_20_regular.svg
icons/location-off-20-filled.svg: 1.1.347 assets/Location Off/SVG/ic_fluent_location_off_20_filled.svg
icons/weather-cloudy-20.svg: 1.1.347 assets/Weather Cloudy/SVG/ic_fluent_weather_cloudy_20_regular.svg
icons/weather-rain-20.svg: 1.1.347 assets/Weather Rain/SVG/ic_fluent_weather_rain_20_regular.svg
icons/weather-rain-showers-day-20.svg: 1.1.347 assets/Weather Rain Showers Day/SVG/ic_fluent_weather_rain_showers_day_20_regular.svg
icons/weather-partly-cloudy-day-20.svg: 1.1.347 assets/Weather Partly Cloudy Day/SVG/ic_fluent_weather_partly_cloudy_day_20_regular.svg
icons/weather-snow-20.svg: 1.1.347 assets/Weather Snow/SVG/ic_fluent_weather_snow_20_regular.svg
icons/weather-fog-20.svg: 1.1.347 assets/Weather Fog/SVG/ic_fluent_weather_fog_20_regular.svg
icons/weather-thunderstorm-20.svg: 1.1.347 assets/Weather Thunderstorm/SVG/ic_fluent_weather_thunderstorm_20_regular.svg
icons/weather-drizzle-20.svg: 1.1.347 assets/Weather Drizzle/SVG/ic_fluent_weather_drizzle_20_regular.svg
icons/drop-16.svg: 1.1.347 assets/Drop/SVG/ic_fluent_drop_16_regular.svg
icons/stack-20.svg: 1.1.347 assets/Stack/SVG/ic_fluent_stack_20_regular.svg
icons/stack-off-20-filled.svg: 1.1.347 assets/Stack Off/SVG/ic_fluent_stack_off_20_filled.svg
icons/voicemail-16.svg: 1.1.347 assets/Voicemail/SVG/ic_fluent_voicemail_16_regular.svg
icons/alert-urgent-16.svg: 1.1.347 assets/Alert Urgent/SVG/ic_fluent_alert_urgent_16_regular.svg
icons/channel-16.svg: 1.1.347 assets/Channel/SVG/ic_fluent_channel_16_regular.svg
icons/people-add-16.svg: 1.1.347 assets/People Add/SVG/ic_fluent_people_add_16_regular.svg
icons/ribbon-16.svg: 1.1.347 assets/Ribbon/SVG/ic_fluent_ribbon_16_regular.svg
icons/channel-share-16.svg: 1.1.347 assets/Channel Share/SVG/ic_fluent_channel_share_16_regular.svg
icons/channel-dismiss-16.svg: 1.1.347 assets/Channel Dismiss/SVG/ic_fluent_channel_dismiss_16_regular.svg
icons/location-ripple-16.svg: 1.1.347 assets/Location Ripple/SVG/ic_fluent_location_ripple_16_regular.svg
icons/apps-16.svg: 1.1.347 assets/Apps/SVG/ic_fluent_apps_16_regular.svg
icons/chat-cursor-16.svg: 1.1.347 assets/Chat Cursor/SVG/ic_fluent_chat_cursor_16_regular.svg
````

### Fluent UI System Icons (icons/LICENSE)

````text
MIT License

Copyright (c) 2020 Microsoft Corporation

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
````

### Fluent UI, whose Northstar icons are above (icons/LICENSE-fluentui)

````text
MIT License

Copyright (c) Microsoft Corporation.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE

NOTE: Usage of the fonts and icons referenced in Fluent UI React is subject to the terms listed at https://aka.ms/fluentui-assets-license
````

### OST Sans, a modified Selawik (fonts/OFL.txt)

````text
Copyright 2015, Microsoft Corporation (www.microsoft.com), with Reserved Font Name Selawik.  All Rights Reserved.  Selawik is a trademark of Microsoft Corporation in the United States and/or other countries.
Copyright (c) 2026 Randy Northrup, for the modifications in OST Sans (see FONTLOG.txt). OST Sans uses no Reserved Font Name.

This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is copied below, and is also available with a FAQ at:
http://scripts.sil.org/OFL

-----------------------------------------------------------
SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
-----------------------------------------------------------
PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The
fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives,
however, cannot be released under any other type of license. The
requirement for fonts to remain under this license does not apply
to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may
include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting -- in part or in whole -- any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical
writer or other person who contributed to the Font Software.

PERMISSION & CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining
a copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be
included either as stand-alone text files, human-readable headers or
in the appropriate machine-readable metadata fields within text or
binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any
Modified Version, except to acknowledge the contribution(s) of the
Copyright Holder(s) and the Author(s) or with their explicit written
permission.

5) The Font Software, modified or unmodified, in part or in whole,
must be distributed entirely under this license, and must not be
distributed under any other license. The requirement for fonts to
remain under this license does not apply to any document created
using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are
not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
OTHER DEALINGS IN THE FONT SOFTWARE.
````

### OST Sans's changes from Selawik (fonts/FONTLOG.txt)

````text
FONTLOG for OST Sans
====================

OST Sans is OST's user-interface font where Segoe UI (Teams' font, which
can't be redistributed) isn't installed. It is a modified version of
Selawik 1.01 by Microsoft Corporation (https://github.com/microsoft/Selawik),
under the SIL Open Font License 1.1 (OFL.txt). "Selawik" is a Reserved Font
Name, so the modified fonts carry a new name.

Why
---
Measured over 1,200 of OST's own UI strings at 12, 14 and 16 px (TASK-0724),
Selawik's Regular and Bold advance widths match Segoe UI's to 0.1 %, as
Teams desktop 26334 lays them out. Selawik Semibold runs 1.6 to 1.9 % wide:
a 2.3-2.7 px mean difference per string. OST Sans makes that up.

Changes from Selawik 1.01 (TASK-0727)
-------------------------------------
- All five files are renamed (name IDs 1, 3, 4, 6, 16): "Selawik" becomes
  "OST Sans", "Selawik-*" becomes "OSTSans-*", and the files are
  OSTSans-{Regular,Semibold,Bold,Semilight,Light}.ttf.
- Name ID 0 keeps Microsoft's copyright notice and adds ours for the
  modifications. Name ID 5 adds "OST Sans 1.0", and name ID 10 describes the
  change. Name ID 7 (Selawik's trademark notice) is dropped, because the name
  isn't used. Name IDs 13 and 14 (the OFL) are unchanged.
- OSTSans-Semibold only: every advance width is scaled by 1/1.0165 and
  rounded to whole font units. hhea.advanceWidthMax and OS/2.xAvgCharWidth
  are recomputed. Glyph outlines, side bearings, kerning (GPOS) and
  substitutions are untouched.
- The DSIG table is dropped from every file, because Microsoft's signature
  doesn't cover modified files.
- .notdef (the missing-glyph shape) is an outlined box from the baseline to
  the cap height in every file (OST Sans 1.1, TASK-0975). Selawik's is empty,
  so where OST Sans stands in for Segoe UI in web pages, a character that no
  font on the system has drew as a blank. The box is drawn for OST: two
  rectangular contours, 160 units in from each side of Selawik's .notdef
  advance width (unchanged) with a 110-unit stroke. It is part of the
  modified Font Software, under the OFL like the rest. The build no longer
  recalculates bounding boxes or maxp, so every other glyph's bytes stay
  upstream's.
- Every other table is as upstream. Regular, Bold, Semilight and Light keep
  Selawik's advance widths byte for byte (tools/fonts/test_ost_sans.py checks
  this).

How it's built
--------------
tools/fonts/build_ost_sans.py, with fontTools pinned by hash in
tools/fonts/requirements.txt. It reads the upstream files in
tools/fonts/upstream/, checks each against its pinned SHA-256, writes the
five files here, and records their hashes in tools/fonts/ost-sans.sha256. The
build is reproducible: the same inputs give byte-identical outputs, with
head.modified kept as upstream's.

1.0 (2026-12-12): first release.
1.1 (2026-12-22): a visible missing-glyph box (.notdef); name ID 5 says
"OST Sans 1.1".
````

### Cascadia Code (fonts/CASCADIA-LICENSE.txt)

````text
Copyright (c) 2019 - Present, Microsoft Corporation,
with Reserved Font Name Cascadia Code.

This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is copied below, and is also available with a FAQ at:
http://scripts.sil.org/OFL


-----------------------------------------------------------
SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
-----------------------------------------------------------

PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The
fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives,
however, cannot be released under any other type of license. The
requirement for fonts to remain under this license does not apply
to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may
include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting -- in part or in whole -- any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical
writer or other person who contributed to the Font Software.

PERMISSION & CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining
a copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be
included either as stand-alone text files, human-readable headers or
in the appropriate machine-readable metadata fields within text or
binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any
Modified Version, except to acknowledge the contribution(s) of the
Copyright Holder(s) and the Author(s) or with their explicit written
permission.

5) The Font Software, modified or unmodified, in part or in whole,
must be distributed entirely under this license, and must not be
distributed under any other license. The requirement for fonts to
remain under this license does not apply to any document created
using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are
not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
OTHER DEALINGS IN THE FONT SOFTWARE.
````

### FAST, whose colour recipes src/meeting_palette.rs ports (LICENSE-fast)

````text
    FAST - https://www.fast.design/

    MIT License

    Copyright (c) Microsoft Corporation. All rights reserved.

    Permission is hereby granted, free of charge, to any person obtaining a copy
    of this software and associated documentation files (the "Software"), to deal
    in the Software without restriction, including without limitation the rights
    to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
    copies of the Software, and to permit persons to whom the Software is
    furnished to do so, subject to the following conditions:

    The above copyright notice and this permission notice shall be included in all
    copies or substantial portions of the Software.

    THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
    IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
    FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
    AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
    LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
    OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
    SOFTWARE
````

## GNU Lesser General Public License, version 3

````text
                   GNU LESSER GENERAL PUBLIC LICENSE
                       Version 3, 29 June 2007

 Copyright (C) 2007 Free Software Foundation, Inc. <https://fsf.org/>
 Everyone is permitted to copy and distribute verbatim copies
 of this license document, but changing it is not allowed.


  This version of the GNU Lesser General Public License incorporates
the terms and conditions of version 3 of the GNU General Public
License, supplemented by the additional permissions listed below.

  0. Additional Definitions.

  As used herein, "this License" refers to version 3 of the GNU Lesser
General Public License, and the "GNU GPL" refers to version 3 of the GNU
General Public License.

  "The Library" refers to a covered work governed by this License,
other than an Application or a Combined Work as defined below.

  An "Application" is any work that makes use of an interface provided
by the Library, but which is not otherwise based on the Library.
Defining a subclass of a class defined by the Library is deemed a mode
of using an interface provided by the Library.

  A "Combined Work" is a work produced by combining or linking an
Application with the Library.  The particular version of the Library
with which the Combined Work was made is also called the "Linked
Version".

  The "Minimal Corresponding Source" for a Combined Work means the
Corresponding Source for the Combined Work, excluding any source code
for portions of the Combined Work that, considered in isolation, are
based on the Application, and not on the Linked Version.

  The "Corresponding Application Code" for a Combined Work means the
object code and/or source code for the Application, including any data
and utility programs needed for reproducing the Combined Work from the
Application, but excluding the System Libraries of the Combined Work.

  1. Exception to Section 3 of the GNU GPL.

  You may convey a covered work under sections 3 and 4 of this License
without being bound by section 3 of the GNU GPL.

  2. Conveying Modified Versions.

  If you modify a copy of the Library, and, in your modifications, a
facility refers to a function or data to be supplied by an Application
that uses the facility (other than as an argument passed when the
facility is invoked), then you may convey a copy of the modified
version:

   a) under this License, provided that you make a good faith effort to
   ensure that, in the event an Application does not supply the
   function or data, the facility still operates, and performs
   whatever part of its purpose remains meaningful, or

   b) under the GNU GPL, with none of the additional permissions of
   this License applicable to that copy.

  3. Object Code Incorporating Material from Library Header Files.

  The object code form of an Application may incorporate material from
a header file that is part of the Library.  You may convey such object
code under terms of your choice, provided that, if the incorporated
material is not limited to numerical parameters, data structure
layouts and accessors, or small macros, inline functions and templates
(ten or fewer lines in length), you do both of the following:

   a) Give prominent notice with each copy of the object code that the
   Library is used in it and that the Library and its use are
   covered by this License.

   b) Accompany the object code with a copy of the GNU GPL and this license
   document.

  4. Combined Works.

  You may convey a Combined Work under terms of your choice that,
taken together, effectively do not restrict modification of the
portions of the Library contained in the Combined Work and reverse
engineering for debugging such modifications, if you also do each of
the following:

   a) Give prominent notice with each copy of the Combined Work that
   the Library is used in it and that the Library and its use are
   covered by this License.

   b) Accompany the Combined Work with a copy of the GNU GPL and this license
   document.

   c) For a Combined Work that displays copyright notices during
   execution, include the copyright notice for the Library among
   these notices, as well as a reference directing the user to the
   copies of the GNU GPL and this license document.

   d) Do one of the following:

       0) Convey the Minimal Corresponding Source under the terms of this
       License, and the Corresponding Application Code in a form
       suitable for, and under terms that permit, the user to
       recombine or relink the Application with a modified version of
       the Linked Version to produce a modified Combined Work, in the
       manner specified by section 6 of the GNU GPL for conveying
       Corresponding Source.

       1) Use a suitable shared library mechanism for linking with the
       Library.  A suitable mechanism is one that (a) uses at run time
       a copy of the Library already present on the user's computer
       system, and (b) will operate properly with a modified version
       of the Library that is interface-compatible with the Linked
       Version.

   e) Provide Installation Information, but only if you would otherwise
   be required to provide such information under section 6 of the
   GNU GPL, and only to the extent that such information is
   necessary to install and execute a modified version of the
   Combined Work produced by recombining or relinking the
   Application with a modified version of the Linked Version. (If
   you use option 4d0, the Installation Information must accompany
   the Minimal Corresponding Source and Corresponding Application
   Code. If you use option 4d1, you must provide the Installation
   Information in the manner specified by section 6 of the GNU GPL
   for conveying Corresponding Source.)

  5. Combined Libraries.

  You may place library facilities that are a work based on the
Library side by side in a single library together with other library
facilities that are not Applications and are not covered by this
License, and convey such a combined library under terms of your
choice, if you do both of the following:

   a) Accompany the combined library with a copy of the same work based
   on the Library, uncombined with any other library facilities,
   conveyed under the terms of this License.

   b) Give prominent notice with the combined library that part of it
   is a work based on the Library, and explaining where to find the
   accompanying uncombined form of the same work.

  6. Revised Versions of the GNU Lesser General Public License.

  The Free Software Foundation may publish revised and/or new versions
of the GNU Lesser General Public License from time to time. Such new
versions will be similar in spirit to the present version, but may
differ in detail to address new problems or concerns.

  Each version is given a distinguishing version number. If the
Library as you received it specifies that a certain numbered version
of the GNU Lesser General Public License "or any later version"
applies to it, you have the option of following the terms and
conditions either of that published version or of any later version
published by the Free Software Foundation. If the Library as you
received it does not specify a version number of the GNU Lesser
General Public License, you may choose any version of the GNU Lesser
General Public License ever published by the Free Software Foundation.

  If the Library as you received it specifies that a proxy can decide
whether future versions of the GNU Lesser General Public License shall
apply, that proxy's public statement of acceptance of any version is
permanent authorization for you to choose that version for the
Library.
````

## GNU General Public License, version 3

````text
                    GNU GENERAL PUBLIC LICENSE
                       Version 3, 29 June 2007

 Copyright (C) 2007 Free Software Foundation, Inc. <https://fsf.org/>
 Everyone is permitted to copy and distribute verbatim copies
 of this license document, but changing it is not allowed.

                            Preamble

  The GNU General Public License is a free, copyleft license for
software and other kinds of works.

  The licenses for most software and other practical works are designed
to take away your freedom to share and change the works.  By contrast,
the GNU General Public License is intended to guarantee your freedom to
share and change all versions of a program--to make sure it remains free
software for all its users.  We, the Free Software Foundation, use the
GNU General Public License for most of our software; it applies also to
any other work released this way by its authors.  You can apply it to
your programs, too.

  When we speak of free software, we are referring to freedom, not
price.  Our General Public Licenses are designed to make sure that you
have the freedom to distribute copies of free software (and charge for
them if you wish), that you receive source code or can get it if you
want it, that you can change the software or use pieces of it in new
free programs, and that you know you can do these things.

  To protect your rights, we need to prevent others from denying you
these rights or asking you to surrender the rights.  Therefore, you have
certain responsibilities if you distribute copies of the software, or if
you modify it: responsibilities to respect the freedom of others.

  For example, if you distribute copies of such a program, whether
gratis or for a fee, you must pass on to the recipients the same
freedoms that you received.  You must make sure that they, too, receive
or can get the source code.  And you must show them these terms so they
know their rights.

  Developers that use the GNU GPL protect your rights with two steps:
(1) assert copyright on the software, and (2) offer you this License
giving you legal permission to copy, distribute and/or modify it.

  For the developers' and authors' protection, the GPL clearly explains
that there is no warranty for this free software.  For both users' and
authors' sake, the GPL requires that modified versions be marked as
changed, so that their problems will not be attributed erroneously to
authors of previous versions.

  Some devices are designed to deny users access to install or run
modified versions of the software inside them, although the manufacturer
can do so.  This is fundamentally incompatible with the aim of
protecting users' freedom to change the software.  The systematic
pattern of such abuse occurs in the area of products for individuals to
use, which is precisely where it is most unacceptable.  Therefore, we
have designed this version of the GPL to prohibit the practice for those
products.  If such problems arise substantially in other domains, we
stand ready to extend this provision to those domains in future versions
of the GPL, as needed to protect the freedom of users.

  Finally, every program is threatened constantly by software patents.
States should not allow patents to restrict development and use of
software on general-purpose computers, but in those that do, we wish to
avoid the special danger that patents applied to a free program could
make it effectively proprietary.  To prevent this, the GPL assures that
patents cannot be used to render the program non-free.

  The precise terms and conditions for copying, distribution and
modification follow.

                       TERMS AND CONDITIONS

  0. Definitions.

  "This License" refers to version 3 of the GNU General Public License.

  "Copyright" also means copyright-like laws that apply to other kinds of
works, such as semiconductor masks.

  "The Program" refers to any copyrightable work licensed under this
License.  Each licensee is addressed as "you".  "Licensees" and
"recipients" may be individuals or organizations.

  To "modify" a work means to copy from or adapt all or part of the work
in a fashion requiring copyright permission, other than the making of an
exact copy.  The resulting work is called a "modified version" of the
earlier work or a work "based on" the earlier work.

  A "covered work" means either the unmodified Program or a work based
on the Program.

  To "propagate" a work means to do anything with it that, without
permission, would make you directly or secondarily liable for
infringement under applicable copyright law, except executing it on a
computer or modifying a private copy.  Propagation includes copying,
distribution (with or without modification), making available to the
public, and in some countries other activities as well.

  To "convey" a work means any kind of propagation that enables other
parties to make or receive copies.  Mere interaction with a user through
a computer network, with no transfer of a copy, is not conveying.

  An interactive user interface displays "Appropriate Legal Notices"
to the extent that it includes a convenient and prominently visible
feature that (1) displays an appropriate copyright notice, and (2)
tells the user that there is no warranty for the work (except to the
extent that warranties are provided), that licensees may convey the
work under this License, and how to view a copy of this License.  If
the interface presents a list of user commands or options, such as a
menu, a prominent item in the list meets this criterion.

  1. Source Code.

  The "source code" for a work means the preferred form of the work
for making modifications to it.  "Object code" means any non-source
form of a work.

  A "Standard Interface" means an interface that either is an official
standard defined by a recognized standards body, or, in the case of
interfaces specified for a particular programming language, one that
is widely used among developers working in that language.

  The "System Libraries" of an executable work include anything, other
than the work as a whole, that (a) is included in the normal form of
packaging a Major Component, but which is not part of that Major
Component, and (b) serves only to enable use of the work with that
Major Component, or to implement a Standard Interface for which an
implementation is available to the public in source code form.  A
"Major Component", in this context, means a major essential component
(kernel, window system, and so on) of the specific operating system
(if any) on which the executable work runs, or a compiler used to
produce the work, or an object code interpreter used to run it.

  The "Corresponding Source" for a work in object code form means all
the source code needed to generate, install, and (for an executable
work) run the object code and to modify the work, including scripts to
control those activities.  However, it does not include the work's
System Libraries, or general-purpose tools or generally available free
programs which are used unmodified in performing those activities but
which are not part of the work.  For example, Corresponding Source
includes interface definition files associated with source files for
the work, and the source code for shared libraries and dynamically
linked subprograms that the work is specifically designed to require,
such as by intimate data communication or control flow between those
subprograms and other parts of the work.

  The Corresponding Source need not include anything that users
can regenerate automatically from other parts of the Corresponding
Source.

  The Corresponding Source for a work in source code form is that
same work.

  2. Basic Permissions.

  All rights granted under this License are granted for the term of
copyright on the Program, and are irrevocable provided the stated
conditions are met.  This License explicitly affirms your unlimited
permission to run the unmodified Program.  The output from running a
covered work is covered by this License only if the output, given its
content, constitutes a covered work.  This License acknowledges your
rights of fair use or other equivalent, as provided by copyright law.

  You may make, run and propagate covered works that you do not
convey, without conditions so long as your license otherwise remains
in force.  You may convey covered works to others for the sole purpose
of having them make modifications exclusively for you, or provide you
with facilities for running those works, provided that you comply with
the terms of this License in conveying all material for which you do
not control copyright.  Those thus making or running the covered works
for you must do so exclusively on your behalf, under your direction
and control, on terms that prohibit them from making any copies of
your copyrighted material outside their relationship with you.

  Conveying under any other circumstances is permitted solely under
the conditions stated below.  Sublicensing is not allowed; section 10
makes it unnecessary.

  3. Protecting Users' Legal Rights From Anti-Circumvention Law.

  No covered work shall be deemed part of an effective technological
measure under any applicable law fulfilling obligations under article
11 of the WIPO copyright treaty adopted on 20 December 1996, or
similar laws prohibiting or restricting circumvention of such
measures.

  When you convey a covered work, you waive any legal power to forbid
circumvention of technological measures to the extent such circumvention
is effected by exercising rights under this License with respect to
the covered work, and you disclaim any intention to limit operation or
modification of the work as a means of enforcing, against the work's
users, your or third parties' legal rights to forbid circumvention of
technological measures.

  4. Conveying Verbatim Copies.

  You may convey verbatim copies of the Program's source code as you
receive it, in any medium, provided that you conspicuously and
appropriately publish on each copy an appropriate copyright notice;
keep intact all notices stating that this License and any
non-permissive terms added in accord with section 7 apply to the code;
keep intact all notices of the absence of any warranty; and give all
recipients a copy of this License along with the Program.

  You may charge any price or no price for each copy that you convey,
and you may offer support or warranty protection for a fee.

  5. Conveying Modified Source Versions.

  You may convey a work based on the Program, or the modifications to
produce it from the Program, in the form of source code under the
terms of section 4, provided that you also meet all of these conditions:

    a) The work must carry prominent notices stating that you modified
    it, and giving a relevant date.

    b) The work must carry prominent notices stating that it is
    released under this License and any conditions added under section
    7.  This requirement modifies the requirement in section 4 to
    "keep intact all notices".

    c) You must license the entire work, as a whole, under this
    License to anyone who comes into possession of a copy.  This
    License will therefore apply, along with any applicable section 7
    additional terms, to the whole of the work, and all its parts,
    regardless of how they are packaged.  This License gives no
    permission to license the work in any other way, but it does not
    invalidate such permission if you have separately received it.

    d) If the work has interactive user interfaces, each must display
    Appropriate Legal Notices; however, if the Program has interactive
    interfaces that do not display Appropriate Legal Notices, your
    work need not make them do so.

  A compilation of a covered work with other separate and independent
works, which are not by their nature extensions of the covered work,
and which are not combined with it such as to form a larger program,
in or on a volume of a storage or distribution medium, is called an
"aggregate" if the compilation and its resulting copyright are not
used to limit the access or legal rights of the compilation's users
beyond what the individual works permit.  Inclusion of a covered work
in an aggregate does not cause this License to apply to the other
parts of the aggregate.

  6. Conveying Non-Source Forms.

  You may convey a covered work in object code form under the terms
of sections 4 and 5, provided that you also convey the
machine-readable Corresponding Source under the terms of this License,
in one of these ways:

    a) Convey the object code in, or embodied in, a physical product
    (including a physical distribution medium), accompanied by the
    Corresponding Source fixed on a durable physical medium
    customarily used for software interchange.

    b) Convey the object code in, or embodied in, a physical product
    (including a physical distribution medium), accompanied by a
    written offer, valid for at least three years and valid for as
    long as you offer spare parts or customer support for that product
    model, to give anyone who possesses the object code either (1) a
    copy of the Corresponding Source for all the software in the
    product that is covered by this License, on a durable physical
    medium customarily used for software interchange, for a price no
    more than your reasonable cost of physically performing this
    conveying of source, or (2) access to copy the
    Corresponding Source from a network server at no charge.

    c) Convey individual copies of the object code with a copy of the
    written offer to provide the Corresponding Source.  This
    alternative is allowed only occasionally and noncommercially, and
    only if you received the object code with such an offer, in accord
    with subsection 6b.

    d) Convey the object code by offering access from a designated
    place (gratis or for a charge), and offer equivalent access to the
    Corresponding Source in the same way through the same place at no
    further charge.  You need not require recipients to copy the
    Corresponding Source along with the object code.  If the place to
    copy the object code is a network server, the Corresponding Source
    may be on a different server (operated by you or a third party)
    that supports equivalent copying facilities, provided you maintain
    clear directions next to the object code saying where to find the
    Corresponding Source.  Regardless of what server hosts the
    Corresponding Source, you remain obligated to ensure that it is
    available for as long as needed to satisfy these requirements.

    e) Convey the object code using peer-to-peer transmission, provided
    you inform other peers where the object code and Corresponding
    Source of the work are being offered to the general public at no
    charge under subsection 6d.

  A separable portion of the object code, whose source code is excluded
from the Corresponding Source as a System Library, need not be
included in conveying the object code work.

  A "User Product" is either (1) a "consumer product", which means any
tangible personal property which is normally used for personal, family,
or household purposes, or (2) anything designed or sold for incorporation
into a dwelling.  In determining whether a product is a consumer product,
doubtful cases shall be resolved in favor of coverage.  For a particular
product received by a particular user, "normally used" refers to a
typical or common use of that class of product, regardless of the status
of the particular user or of the way in which the particular user
actually uses, or expects or is expected to use, the product.  A product
is a consumer product regardless of whether the product has substantial
commercial, industrial or non-consumer uses, unless such uses represent
the only significant mode of use of the product.

  "Installation Information" for a User Product means any methods,
procedures, authorization keys, or other information required to install
and execute modified versions of a covered work in that User Product from
a modified version of its Corresponding Source.  The information must
suffice to ensure that the continued functioning of the modified object
code is in no case prevented or interfered with solely because
modification has been made.

  If you convey an object code work under this section in, or with, or
specifically for use in, a User Product, and the conveying occurs as
part of a transaction in which the right of possession and use of the
User Product is transferred to the recipient in perpetuity or for a
fixed term (regardless of how the transaction is characterized), the
Corresponding Source conveyed under this section must be accompanied
by the Installation Information.  But this requirement does not apply
if neither you nor any third party retains the ability to install
modified object code on the User Product (for example, the work has
been installed in ROM).

  The requirement to provide Installation Information does not include a
requirement to continue to provide support service, warranty, or updates
for a work that has been modified or installed by the recipient, or for
the User Product in which it has been modified or installed.  Access to a
network may be denied when the modification itself materially and
adversely affects the operation of the network or violates the rules and
protocols for communication across the network.

  Corresponding Source conveyed, and Installation Information provided,
in accord with this section must be in a format that is publicly
documented (and with an implementation available to the public in
source code form), and must require no special password or key for
unpacking, reading or copying.

  7. Additional Terms.

  "Additional permissions" are terms that supplement the terms of this
License by making exceptions from one or more of its conditions.
Additional permissions that are applicable to the entire Program shall
be treated as though they were included in this License, to the extent
that they are valid under applicable law.  If additional permissions
apply only to part of the Program, that part may be used separately
under those permissions, but the entire Program remains governed by
this License without regard to the additional permissions.

  When you convey a copy of a covered work, you may at your option
remove any additional permissions from that copy, or from any part of
it.  (Additional permissions may be written to require their own
removal in certain cases when you modify the work.)  You may place
additional permissions on material, added by you to a covered work,
for which you have or can give appropriate copyright permission.

  Notwithstanding any other provision of this License, for material you
add to a covered work, you may (if authorized by the copyright holders of
that material) supplement the terms of this License with terms:

    a) Disclaiming warranty or limiting liability differently from the
    terms of sections 15 and 16 of this License; or

    b) Requiring preservation of specified reasonable legal notices or
    author attributions in that material or in the Appropriate Legal
    Notices displayed by works containing it; or

    c) Prohibiting misrepresentation of the origin of that material, or
    requiring that modified versions of such material be marked in
    reasonable ways as different from the original version; or

    d) Limiting the use for publicity purposes of names of licensors or
    authors of the material; or

    e) Declining to grant rights under trademark law for use of some
    trade names, trademarks, or service marks; or

    f) Requiring indemnification of licensors and authors of that
    material by anyone who conveys the material (or modified versions of
    it) with contractual assumptions of liability to the recipient, for
    any liability that these contractual assumptions directly impose on
    those licensors and authors.

  All other non-permissive additional terms are considered "further
restrictions" within the meaning of section 10.  If the Program as you
received it, or any part of it, contains a notice stating that it is
governed by this License along with a term that is a further
restriction, you may remove that term.  If a license document contains
a further restriction but permits relicensing or conveying under this
License, you may add to a covered work material governed by the terms
of that license document, provided that the further restriction does
not survive such relicensing or conveying.

  If you add terms to a covered work in accord with this section, you
must place, in the relevant source files, a statement of the
additional terms that apply to those files, or a notice indicating
where to find the applicable terms.

  Additional terms, permissive or non-permissive, may be stated in the
form of a separately written license, or stated as exceptions;
the above requirements apply either way.

  8. Termination.

  You may not propagate or modify a covered work except as expressly
provided under this License.  Any attempt otherwise to propagate or
modify it is void, and will automatically terminate your rights under
this License (including any patent licenses granted under the third
paragraph of section 11).

  However, if you cease all violation of this License, then your
license from a particular copyright holder is reinstated (a)
provisionally, unless and until the copyright holder explicitly and
finally terminates your license, and (b) permanently, if the copyright
holder fails to notify you of the violation by some reasonable means
prior to 60 days after the cessation.

  Moreover, your license from a particular copyright holder is
reinstated permanently if the copyright holder notifies you of the
violation by some reasonable means, this is the first time you have
received notice of violation of this License (for any work) from that
copyright holder, and you cure the violation prior to 30 days after
your receipt of the notice.

  Termination of your rights under this section does not terminate the
licenses of parties who have received copies or rights from you under
this License.  If your rights have been terminated and not permanently
reinstated, you do not qualify to receive new licenses for the same
material under section 10.

  9. Acceptance Not Required for Having Copies.

  You are not required to accept this License in order to receive or
run a copy of the Program.  Ancillary propagation of a covered work
occurring solely as a consequence of using peer-to-peer transmission
to receive a copy likewise does not require acceptance.  However,
nothing other than this License grants you permission to propagate or
modify any covered work.  These actions infringe copyright if you do
not accept this License.  Therefore, by modifying or propagating a
covered work, you indicate your acceptance of this License to do so.

  10. Automatic Licensing of Downstream Recipients.

  Each time you convey a covered work, the recipient automatically
receives a license from the original licensors, to run, modify and
propagate that work, subject to this License.  You are not responsible
for enforcing compliance by third parties with this License.

  An "entity transaction" is a transaction transferring control of an
organization, or substantially all assets of one, or subdividing an
organization, or merging organizations.  If propagation of a covered
work results from an entity transaction, each party to that
transaction who receives a copy of the work also receives whatever
licenses to the work the party's predecessor in interest had or could
give under the previous paragraph, plus a right to possession of the
Corresponding Source of the work from the predecessor in interest, if
the predecessor has it or can get it with reasonable efforts.

  You may not impose any further restrictions on the exercise of the
rights granted or affirmed under this License.  For example, you may
not impose a license fee, royalty, or other charge for exercise of
rights granted under this License, and you may not initiate litigation
(including a cross-claim or counterclaim in a lawsuit) alleging that
any patent claim is infringed by making, using, selling, offering for
sale, or importing the Program or any portion of it.

  11. Patents.

  A "contributor" is a copyright holder who authorizes use under this
License of the Program or a work on which the Program is based.  The
work thus licensed is called the contributor's "contributor version".

  A contributor's "essential patent claims" are all patent claims
owned or controlled by the contributor, whether already acquired or
hereafter acquired, that would be infringed by some manner, permitted
by this License, of making, using, or selling its contributor version,
but do not include claims that would be infringed only as a
consequence of further modification of the contributor version.  For
purposes of this definition, "control" includes the right to grant
patent sublicenses in a manner consistent with the requirements of
this License.

  Each contributor grants you a non-exclusive, worldwide, royalty-free
patent license under the contributor's essential patent claims, to
make, use, sell, offer for sale, import and otherwise run, modify and
propagate the contents of its contributor version.

  In the following three paragraphs, a "patent license" is any express
agreement or commitment, however denominated, not to enforce a patent
(such as an express permission to practice a patent or covenant not to
sue for patent infringement).  To "grant" such a patent license to a
party means to make such an agreement or commitment not to enforce a
patent against the party.

  If you convey a covered work, knowingly relying on a patent license,
and the Corresponding Source of the work is not available for anyone
to copy, free of charge and under the terms of this License, through a
publicly available network server or other readily accessible means,
then you must either (1) cause the Corresponding Source to be so
available, or (2) arrange to deprive yourself of the benefit of the
patent license for this particular work, or (3) arrange, in a manner
consistent with the requirements of this License, to extend the patent
license to downstream recipients.  "Knowingly relying" means you have
actual knowledge that, but for the patent license, your conveying the
covered work in a country, or your recipient's use of the covered work
in a country, would infringe one or more identifiable patents in that
country that you have reason to believe are valid.

  If, pursuant to or in connection with a single transaction or
arrangement, you convey, or propagate by procuring conveyance of, a
covered work, and grant a patent license to some of the parties
receiving the covered work authorizing them to use, propagate, modify
or convey a specific copy of the covered work, then the patent license
you grant is automatically extended to all recipients of the covered
work and works based on it.

  A patent license is "discriminatory" if it does not include within
the scope of its coverage, prohibits the exercise of, or is
conditioned on the non-exercise of one or more of the rights that are
specifically granted under this License.  You may not convey a covered
work if you are a party to an arrangement with a third party that is
in the business of distributing software, under which you make payment
to the third party based on the extent of your activity of conveying
the work, and under which the third party grants, to any of the
parties who would receive the covered work from you, a discriminatory
patent license (a) in connection with copies of the covered work
conveyed by you (or copies made from those copies), or (b) primarily
for and in connection with specific products or compilations that
contain the covered work, unless you entered into that arrangement,
or that patent license was granted, prior to 28 March 2007.

  Nothing in this License shall be construed as excluding or limiting
any implied license or other defenses to infringement that may
otherwise be available to you under applicable patent law.

  12. No Surrender of Others' Freedom.

  If conditions are imposed on you (whether by court order, agreement or
otherwise) that contradict the conditions of this License, they do not
excuse you from the conditions of this License.  If you cannot convey a
covered work so as to satisfy simultaneously your obligations under this
License and any other pertinent obligations, then as a consequence you may
not convey it at all.  For example, if you agree to terms that obligate you
to collect a royalty for further conveying from those to whom you convey
the Program, the only way you could satisfy both those terms and this
License would be to refrain entirely from conveying the Program.

  13. Use with the GNU Affero General Public License.

  Notwithstanding any other provision of this License, you have
permission to link or combine any covered work with a work licensed
under version 3 of the GNU Affero General Public License into a single
combined work, and to convey the resulting work.  The terms of this
License will continue to apply to the part which is the covered work,
but the special requirements of the GNU Affero General Public License,
section 13, concerning interaction through a network will apply to the
combination as such.

  14. Revised Versions of this License.

  The Free Software Foundation may publish revised and/or new versions of
the GNU General Public License from time to time.  Such new versions will
be similar in spirit to the present version, but may differ in detail to
address new problems or concerns.

  Each version is given a distinguishing version number.  If the
Program specifies that a certain numbered version of the GNU General
Public License "or any later version" applies to it, you have the
option of following the terms and conditions either of that numbered
version or of any later version published by the Free Software
Foundation.  If the Program does not specify a version number of the
GNU General Public License, you may choose any version ever published
by the Free Software Foundation.

  If the Program specifies that a proxy can decide which future
versions of the GNU General Public License can be used, that proxy's
public statement of acceptance of a version permanently authorizes you
to choose that version for the Program.

  Later license versions may give you additional or different
permissions.  However, no additional obligations are imposed on any
author or copyright holder as a result of your choosing to follow a
later version.

  15. Disclaimer of Warranty.

  THERE IS NO WARRANTY FOR THE PROGRAM, TO THE EXTENT PERMITTED BY
APPLICABLE LAW.  EXCEPT WHEN OTHERWISE STATED IN WRITING THE COPYRIGHT
HOLDERS AND/OR OTHER PARTIES PROVIDE THE PROGRAM "AS IS" WITHOUT WARRANTY
OF ANY KIND, EITHER EXPRESSED OR IMPLIED, INCLUDING, BUT NOT LIMITED TO,
THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR
PURPOSE.  THE ENTIRE RISK AS TO THE QUALITY AND PERFORMANCE OF THE PROGRAM
IS WITH YOU.  SHOULD THE PROGRAM PROVE DEFECTIVE, YOU ASSUME THE COST OF
ALL NECESSARY SERVICING, REPAIR OR CORRECTION.

  16. Limitation of Liability.

  IN NO EVENT UNLESS REQUIRED BY APPLICABLE LAW OR AGREED TO IN WRITING
WILL ANY COPYRIGHT HOLDER, OR ANY OTHER PARTY WHO MODIFIES AND/OR CONVEYS
THE PROGRAM AS PERMITTED ABOVE, BE LIABLE TO YOU FOR DAMAGES, INCLUDING ANY
GENERAL, SPECIAL, INCIDENTAL OR CONSEQUENTIAL DAMAGES ARISING OUT OF THE
USE OR INABILITY TO USE THE PROGRAM (INCLUDING BUT NOT LIMITED TO LOSS OF
DATA OR DATA BEING RENDERED INACCURATE OR LOSSES SUSTAINED BY YOU OR THIRD
PARTIES OR A FAILURE OF THE PROGRAM TO OPERATE WITH ANY OTHER PROGRAMS),
EVEN IF SUCH HOLDER OR OTHER PARTY HAS BEEN ADVISED OF THE POSSIBILITY OF
SUCH DAMAGES.

  17. Interpretation of Sections 15 and 16.

  If the disclaimer of warranty and limitation of liability provided
above cannot be given local legal effect according to their terms,
reviewing courts shall apply local law that most closely approximates
an absolute waiver of all civil liability in connection with the
Program, unless a warranty or assumption of liability accompanies a
copy of the Program in return for a fee.

                     END OF TERMS AND CONDITIONS

            How to Apply These Terms to Your New Programs

  If you develop a new program, and you want it to be of the greatest
possible use to the public, the best way to achieve this is to make it
free software which everyone can redistribute and change under these terms.

  To do so, attach the following notices to the program.  It is safest
to attach them to the start of each source file to most effectively
state the exclusion of warranty; and each file should have at least
the "copyright" line and a pointer to where the full notice is found.

    <one line to give the program's name and a brief idea of what it does.>
    Copyright (C) <year>  <name of author>

    This program is free software: you can redistribute it and/or modify
    it under the terms of the GNU General Public License as published by
    the Free Software Foundation, either version 3 of the License, or
    (at your option) any later version.

    This program is distributed in the hope that it will be useful,
    but WITHOUT ANY WARRANTY; without even the implied warranty of
    MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
    GNU General Public License for more details.

    You should have received a copy of the GNU General Public License
    along with this program.  If not, see <https://www.gnu.org/licenses/>.

Also add information on how to contact you by electronic and paper mail.

  If the program does terminal interaction, make it output a short
notice like this when it starts in an interactive mode:

    <program>  Copyright (C) <year>  <name of author>
    This program comes with ABSOLUTELY NO WARRANTY; for details type `show w'.
    This is free software, and you are welcome to redistribute it
    under certain conditions; type `show c' for details.

The hypothetical commands `show w' and `show c' should show the appropriate
parts of the General Public License.  Of course, your program's commands
might be different; for a GUI interface, you would use an "about box".

  You should also get your employer (if you work as a programmer) or school,
if any, to sign a "copyright disclaimer" for the program, if necessary.
For more information on this, and how to apply and follow the GNU GPL, see
<https://www.gnu.org/licenses/>.

  The GNU General Public License does not permit incorporating your program
into proprietary programs.  If your program is a subroutine library, you
may consider it more useful to permit linking proprietary applications with
the library.  If this is what you want to do, use the GNU Lesser General
Public License instead of this License.  But first, please read
<https://www.gnu.org/licenses/why-not-lgpl.html>.
````
