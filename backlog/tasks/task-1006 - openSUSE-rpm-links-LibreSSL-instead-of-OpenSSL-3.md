---
id: TASK-1006
title: openSUSE rpm links LibreSSL instead of OpenSSL 3
status: Done
assignee:
  - '@test-infra'
created_date: '2026-12-22T17:08:00Z'
updated_date: '2026-12-24T07:17:00Z'
labels: []
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The Tumbleweed .rpm of every release since the first (0.2.1 to 0.6.2) links LibreSSL (libssl.so.60, libcrypto.so.57, LIBRESSL symbol versions), not OpenSSL 3. Its log says 'TLS: LibreSSL 4.4.1; key exchange offered: ; post-quantum hybrid first: no'. Nobody chose it: the spec asks for pkgconfig(openssl), and in the release's opensuse/tumbleweed container zypper resolves that to libressl-devel. ost-desktop and teams-cli then do all their TLS through LibreSSL: HTTP (reqwest native-tls), WebSockets, and calls' DTLS-SRTP. Priority: high if calls or certificate checks are broken there (then the fix goes into 0.6.3), else medium.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Why the release container picks LibreSSL is recorded (which package provides pkgconfig(openssl), and why zypper chose it)
- [x] #2 What LibreSSL costs openSUSE users is recorded: post-quantum key exchange, the empty list of offered groups, TLS minimum version, refusal of expired, self-signed, wrong-host and untrusted certificates, and calls (DTLS-SRTP loopback tests, then an echo call from the Tumbleweed rpm)
- [x] #3 The build container and the spec's BuildRequires name OpenSSL 3's devel package on openSUSE, and the Tumbleweed rpm links libssl.so.3 and libcrypto.so.3
- [x] #4 A release check fails when any package (deb, rpm, AppImage, tarball, Flatpak, AUR) links a TLS library other than the one expected for it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- 2026-12-22 cause, from both sides: in opensuse/tumbleweed, `pkgconfig(openssl)` is provided by libressl-devel 4.4.1, libopenssl-3-devel 3.5.3, libopenssl-devel (noarch) and aws-lc-devel; zypper's dry run picks libressl-devel (+ libssl60, libcrypto57). Of the spec's BuildRequires, only pkgconfig(openssl) pulls a TLS -devel package, so BuildConflicts: libressl-devel breaks nothing.
- Fixed spec built in Tumbleweed (linuxlt, 20:43-21:27 UTC): only libopenssl-3-devel in the build container; both rpms require libssl.so.3/libcrypto.so.3 (OPENSSL_3.0.0); check-tls-library.sh ok. Clean install: no LibreSSL package, ldd libssl.so.3, app starts headless, --check-web ok. Upgrade over 0.6.1's release rpms: rc 0, app starts; libssl60/libcrypto57 stay installed. Red drill: check-tls-library.sh fails both 0.6.1 Tumbleweed rpms.
- LibreSSL 4.4.1 (Mac mini, 21:14-21:44): 73/77 tls+calling tests pass; the 4 failures are the group report (SSL_ctrl 90/134 don't exist in LibreSSL). DTLS-SRTP calls work. reqwest refuses expired/self-signed/wrong-host/untrusted/incomplete-chain, TLS 1.0/1.1, RC4, 3DES, NULL; Cloudflare kex=X25519MLKEM768; dh1024 accepted; tls::probe fails every host (no CA bundle). Priority stays medium (calls and certificate checks work).

- 22:40 UTC slot (testpc1, test2): the fixed-spec teams-cli rpm installed by zypper in a clean Tumbleweed, no LibreSSL package, maps libssl.so.3.5.3/libcrypto.so.3.5.3, test2 token refreshed (no device code), echo call recv 767 / sent 1251. PASS. OpenSSL 3.5.3 comparison in the same container: 77/77 tests, dh1024 refused, tls-check probes every host.

Closing sweep 2026-12-24: on main since #886 (ca2ebf376; 29e2c082f). Proved by desktop/packaging/check-tls-library.sh, run for every package in ci.yml (packaging job) and release.yml (deb, rpm, AppImage, tarball, Flatpak), and by the 22:40 UTC testpc1 slot recorded above.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The openSUSE rpm links OpenSSL 3 instead of LibreSSL (#886). packaging/check-tls-library.sh checks every package in CI and in releases. A clean Tumbleweed install on testpc1 maps libssl 3.5.3, and an echo call works with TLS refusals as expected.
<!-- SECTION:FINAL_SUMMARY:END -->
