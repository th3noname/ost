# Reproducible builds

OST's Ubuntu release files build reproducibly: the same source, built with
the same distribution packages, gives the same bytes whoever builds it, in
whatever folder, at whatever time. Anyone can rebuild a release and check
that the files on the release page come from the tagged source, without
trusting the GitHub runner that built them (the build-provenance
attestations in [SECURITY.md](../../SECURITY.md#verifying-a-download) tell
you *where* a file was built; a rebuild tells you *what* went into it).

This is the evidence for the OpenSSF Best Practices criteria
`build_repeatable` (silver) and `build_reproducible` (gold).

## What is checked, and how

[`.github/workflows/reproducible.yml`](../../.github/workflows/reproducible.yml)
builds the Ubuntu 26.04 release files twice, every Monday and whenever the
release workflow, itself, the package scripts, how the binaries are compiled
and linked, or the crates compiled in (`Cargo.lock`, `vendor/`) change:

- `ost-desktop_<version>-1~ubuntu26.04_amd64.deb` and
  `teams-cli_<version>-1~ubuntu26.04_amd64.deb`,
- `OST-<version>-x86_64.AppImage`,
- `ost-<version>-linux-x86_64.tar.gz`,

exactly as [release.yml](../../.github/workflows/release.yml)'s `ubuntu`
job builds them (the same scripts, container and steps; installing the
.debs between them brings the Qt plugins the AppImage bundles), on two different
runners, from two checkouts in folders of different names and depths, the
second with every file's time changed. Nothing is cached between the two.
[`compare-builds.sh`](../../desktop/packaging/compare-builds.sh) then
compares every file by SHA-256 and fails the run unless all are the same;
on a difference it runs [diffoscope](https://diffoscope.org/) and keeps its
report as the run's `diffoscope` artifact.

## What makes them reproducible

[`desktop/packaging/reproducible.sh`](../../desktop/packaging/reproducible.sh),
sourced by every package script, sets up the build:

| Source of difference | What fixes it |
|---|---|
| Timestamps (the .deb's changelog and file times, rpm's build time, the AppImage's squashfs, the tarball) | `SOURCE_DATE_EPOCH` is the tagged commit's time (`git log -1 --format=%ct`). release.yml's `version` job reads it once and every package job builds with it (the distribution containers check out without git). debhelper and dpkg-deb, rpmbuild (`use_source_date_epoch_as_buildtime`, `clamp_mtime_to_source_date_epoch`), mksquashfs and tar take every time from it |
| Build paths in the binaries (panic locations, `file!()`, debug information, `__FILE__`) | rustc's `--remap-path-prefix` and GCC's `-ffile-prefix-map` turn the source folder, the cargo target folder and `CARGO_HOME` (the crates' unpacked sources) into `/build/ost`, `/build/target` and `/build/cargo`. dpkg-buildpackage gets the C++ flags through `DEB_CFLAGS_APPEND` and `DEB_CXXFLAGS_APPEND` |
| Qt's resource compiler stamping each file's modification time | Resource format 1, without times (below); `desktop/build.rs` sorts the resource list |
| Archive order, owners and modes | dpkg-deb and mksquashfs sort entries; the tarball is written with `tar --sort=name --mtime=@$SOURCE_DATE_EPOCH --owner=0 --group=0 --numeric-owner` and `gzip -n` (no name or time in the gzip header); file modes are normalized (`chmod -R u+rwX,go+rX,go-w`) and the umask is 022 |
| Locale and time zone (sort order, dates) | `LC_ALL=C.UTF-8`, `TZ=UTC` |
| Dependencies | `cargo build --locked` (every crate at its `Cargo.lock` checksum); the build scripts embed no date, host or git state; the AppImage's tools are pinned by version and SHA-256 |
| The build machine's name | rpm's `_buildhost` is fixed to `reproducible` |
| Qt's link order | cxx-qt-build keeps the Qt modules in a hash set, so it names their libraries to the linker in a random order, and the binary's `NEEDED` entries and symbol versions follow it. `desktop/build.rs` names them all again afterwards in a fixed order (rustc keeps a library's last `-l`) |
| Qt's resource timestamps | cxx-qt-build runs rcc with an empty environment, so `SOURCE_DATE_EPOCH` can't reach it; `CXX_QT_AUTORCC_OPTIONS=--format-version:1` makes it write resources without times |
| Local symbol names | rustc's ThinLTO names promoted local symbols with a hash that differs between build folders. They only live in the symbol table, which the packages strip, but the GNU build ID is a hash of the whole linked file, so it differed. Release builds strip symbols when linking (`CARGO_PROFILE_RELEASE_STRIP=symbols`), so the build ID is computed over what ships |
| Directory order | openh264-sys2's build script compiles openh264's C files in the order the file system lists them, which on a disk depends on that file system's hash seed. The crates are unpacked on tmpfs (`CARGO_HOME` on a tmpfs mount), which lists files in the order they were made, the order of the `.crate` archive. Release and check builds both do this; a rebuild must too |

## Verifying a release yourself

You need Docker or Podman and the tag. The result only matches when the
build uses the same Ubuntu packages (Rust, Qt, GCC, FFmpeg…) as the release
did, because they are compiled or bundled into the files. Ubuntu keeps every
past state of its archive at [snapshot.ubuntu.com](https://snapshot.ubuntu.com/),
and apt can install from it, so pin the archive to the time the release was
built (the time of its release run, shown on the release page).

```sh
V=0.6.6                       # the release
SNAPSHOT=20261210T120000Z     # the release run's time, UTC
git clone https://github.com/RandyNorthrup/ost && cd ost && git checkout "v$V"
export SOURCE_DATE_EPOCH=$(git log -1 --format=%ct)
docker run --rm -it -v "$PWD:/src" -w /src -e V -e SOURCE_DATE_EPOCH -e SNAPSHOT \
  --tmpfs /cargo:exec,size=4g -e CARGO_HOME=/cargo ubuntu:26.04 sh -c '
  apt-get update --snapshot "$SNAPSHOT" &&
  echo "APT::Snapshot \"$SNAPSHOT\";" > /etc/apt/apt.conf.d/50snapshot &&
  sh desktop/packaging/build-deb.sh --deps-only &&
  apt-get install -y -q --no-install-recommends curl file 7zip \
    patchelf nlohmann-json3-dev cimg-dev libpng-dev libjpeg-dev \
    nasm libx264-dev libdav1d-dev libva-dev libdrm-dev libssl-dev zlib1g-dev libffmpeg-nvenc-dev \
    libwayland-dev wayland-protocols libxkbcommon-dev libgl-dev libegl-dev \
    weston libegl-mesa0 libgl1-mesa-dri &&
  CARGO_TARGET_DIR=$PWD/target sh desktop/packaging/build-deb.sh "$V" out &&
  apt-get install -y -q ./out/ost-desktop_*.deb ./out/teams-cli_*.deb &&
  sh desktop/packaging/build-appimage.sh "$V" "$PWD/appimage" &&
  mv appimage/OST-"$V"-x86_64.AppImage out/ &&
  sh desktop/packaging/build-tarball.sh "$V" out/OST-"$V"-x86_64.AppImage out'
```

Then download the same files from the release page into a folder of their
own (say `release/`), check them against the attested `SHA256SUMS`
([SECURITY.md](../../SECURITY.md#verifying-a-download)), and compare:

```sh
sh desktop/packaging/compare-builds.sh release out
```

Every file should print `SAME`, with none `MISSING` or `EXTRA`. The
release's `.deb` names have `.` where your build's have `~` (GitHub
publishes `1~ubuntu26.04` as `1.ubuntu26.04`); the script matches them.
With `diffoscope` installed, a file that differs gets a report of what
differs in `./diffoscope/`.

The folder you build in, its file times and your user name don't matter.
`CARGO_HOME` must be on tmpfs, as above (see "Directory order"). What does: the version string (`$V` must be the release's,
since it is in the package names and metadata), `SOURCE_DATE_EPOCH` (the
tag's commit time) and the Ubuntu packages.

## What isn't verified, and why

| Files | Status |
|---|---|
| Ubuntu 26.04 .debs, the AppImage, the tarball | **Verified** every week and on every change to the release scripts, as above |
| .debs for Debian testing and Ubuntu 26.10 | Built by the same script with the same settings, so reproducible in the same way, but not rebuilt and compared in CI. Debian testing is a rolling distribution, so a later rebuild only matches while its packages haven't moved on (use [snapshot.debian.org](https://snapshot.debian.org/)) |
| .rpms for Fedora and openSUSE Tumbleweed | `build-rpm.sh` and the spec set `SOURCE_DATE_EPOCH`, the build time, clamped file times, a fixed build host and the same path remapping, which is what rpm needs to be reproducible. Not rebuilt and compared in CI; Tumbleweed is rolling and has no public snapshot service, so an old Tumbleweed .rpm can't be rebuilt later |
| The Flatpak bundle | Built by flatpak-builder in its own sandbox (always the same build path, `/run/build/ost`) against the KDE runtime pinned by digest, with the same Cargo.lock. A `.flatpak` bundle wraps an OSTree commit, and the commit records the time it was made, so two bundles of the same files differ. Not verified; to check one, compare the files it installs (`flatpak run --command=sh` and `sha256sum`) with your own build's |
| `SHA256SUMS`, the attestation bundles (`ost-<version>.intoto.jsonl`) | Not reproducible by design: each attestation is a fresh Sigstore signature, with its own certificate and timestamp. Compare the packages, not these |
| The SBOMs (`*.cdx.json`) | Describe the packages; cargo-cyclonedx gives each SBOM a fresh serial number and timestamp. Not compared |
| The bundled libraries' source archive | Ubuntu's own source packages, packed with `tar --sort=name --mtime=@$SOURCE_DATE_EPOCH --owner=0 --group=0 --numeric-owner` (desktop/packaging/fetch-bundled-sources.sh) |
| Signed installers (Windows, macOS) | OST has none: it is a Linux app, and its packages carry no embedded signature (they're signed by detached Sigstore attestations, which don't change the files) |
