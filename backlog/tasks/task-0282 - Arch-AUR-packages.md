---
id: TASK-0282
title: Arch AUR packages
status: In Progress
assignee: []
created_date: '2026-11-25T01:16:00Z'
updated_date: '2026-12-22T20:08:00Z'
labels:
  - packaging
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Offer OST on the Arch User Repository: ost-bin (from the release AppImage/tarball) and ost (built from source against Arch's Qt and libraries).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The installed app starts and signs in on Arch (this PC for ost-bin; a clean Arch build environment for ost)
- [ ] #2 Both packages are published on the AUR under an account owned by the user
- [x] #3 PKGBUILDs and .SRCINFO for ost-bin and ost build and install with makepkg on current Arch; namcap is clean on both PKGBUILDs and on the ost package, and ost-bin's remaining warnings are only about libraries and QML bundled inside the AppImage
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- PKGBUILDs: desktop/packaging/aur/ost (source tag, Arch Qt/FFmpeg/webrtc-audio-processing-1) and desktop/packaging/aur/ost-bin (release AppImage unpacked to /usr/lib/ost, symlinks in /usr/bin). Both target 0.2.1; CI (desktop/packaging/update-aur.sh) sets pkgver/sums and pushes.
- ost-bin verified on this Arch PC with the 0.2.0 AppImage: makepkg, pacman -U, OST started signed in (OST Test 1, chats loaded), pacman -Rns clean.
- ost built in a clean archlinux:latest container on linuxlt (Qt 6.12.0, FFmpeg 9.1, rust 1.100): no source changes needed. Needed options=(!lto) (makepkg LTO makes the C++ objects GCC bitcode the Rust link cannot resolve). Installed in a fresh container, started on linuxlt's Wayland desktop, signed in fresh as OST Test 3 (chats loaded), removed.
- namcap: PKGBUILDs clean. ost package: only false positives left (compiled-in QML module com.ost.desktop, sh for the optional HFP script, ld-linux, qt6-svg/qt6-wayland which Qt loads as plugins). ost-bin: warnings and QML-module errors come from the bundled Ubuntu libraries and QML (namcap maps QML imports only to /usr/lib/qt6/qml), inherent to a bundled -bin.
- AUR account: registration closed (HTTP 503, temporarily closed, no date). SSH key ready at ~/.ssh/aur_ost; ~/.ssh/config has Host aur.archlinux.org.

- 2026-12-05 (@limits0550): Known limit, blocked outside our control: AUR account registration is still closed, so the ost/ost-bin PKGBUILDs (built and tested) can't be published. Documented in CHANGELOG [Unreleased] Known limits and README Install. AC #2 stays open until registration reopens.
Built so far: both PKGBUILDs build, install and start on Arch (AC #1, #3); publishing waits on an AUR account.

- 2026-12-22 (test-infra, coordinator): until an AUR package is published, user-facing text leaves the AUR out. When `ost`/`ost-bin` are on the AUR, put back:
  - release.yml's release notes: "the AppImage, the tarball and AUR ost-bin bundle" (the web-engine note and both bundled-libraries-source notes) and "(AUR's ost package builds from it)" after ost-$V-source.tar.gz;
  - SECURITY.md: the paragraph "The AUR packages are updated from the same release files…" (before "Build provenance"), "AUR `ost-bin`" in the bundled-libraries SBOM item, the VEX paragraph and the "Embedded web content" table (rows "AppImage, tarball, AUR `ost-bin`" and ".deb, .rpm, AUR `ost`"), and "AUR `ost-bin` depends on the system's OpenSSL 3 and doesn't install the copy.";
  - wiki Meeting-links: "AUR" in the package list; README line 54 and the wiki's Installation/FAQ notes say "not published" and need rewording;
  - the changelog's next entry: say ost-bin and ost are available.
  Removed in 0.6.3 by the PR for the AppImage's OpenSSL 3 change (#883) and the wiki commit e847b02.
<!-- SECTION:NOTES:END -->
