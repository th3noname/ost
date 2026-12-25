# Cryptography inventory

This page lists every cryptographic algorithm, protocol and key OST uses.
For each one it gives:

- where it is used;
- the library that implements it;
- who chooses it: OST, or Microsoft's service and protocols;
- whether a cryptographically relevant quantum computer would break it.

The machine-readable copy is the CBOM, [`cbom.cdx.json`](cbom.cdx.json).
It is a CycloneDX 1.6 file with one `cryptographic-asset` component per
entry. CI checks it, and every release attaches it as
`ost-<version>.cbom.cdx.json`, signed with ML-DSA-87
([release-signing.md](release-signing.md)).
[crypto-agility.md](crypto-agility.md) says how these choices are made and
reviewed.

Last measured: **2026-12-03** (TASK-0519 to TASK-0522).

## Why now

On 2026-12-02 NSA published *Immediate Actions to Push Toward
Post-Quantum* (Cybersecurity Advisory PP-26-4956, December 2026). Its
press release advises "National Security Systems (NSS) owners, operators,
and vendors to immediately accelerate the transition to post-quantum
cryptography (PQC)", because "Frontier SI companies have engaged with the
U.S. government to responsibly disclose recent discoveries that impact the
security of some cryptographic systems currently in use".

The advisory's first action is an inventory:

> Record which algorithms each system uses for key establishment,
> signatures, and certificates, particularly checking for algorithms not
> approved in CNSA 2.0 or CNSA 1.0 (e.g., DSA, elliptic curves other than
> P-384 or P-521 for ECDH or ECDSA, EdDSA, deprecated Diffie-Hellman
> groups, pairing-based cryptography).
> — PP-26-4956, section 1

For TLS it says:

> Upgrade and configure them, where possible, to use TLS 1.3. This
> includes: Enabling PQC settings where available; otherwise configure to
> the strongest approved classical options. [...] If needing a hybrid key
> exchange, configure according to IETF RFC 10024 specifications.
> [...] Where TLS 1.3 is not possible, ensure use of TLS 1.2 and follow
> CNSA suite 1.0 guidelines.
> — PP-26-4956, section 2

The joint ONCD, NSA and CISA statement of the same day adds that "recent
SI advances do not present an immediate and widespread threat to that
cryptography". Executive Order 14412 (91 FR 38483) requires agencies'
high-value and high-impact systems to "use PQC for key establishment by
December 31, 2030" and "for digital signatures by December 31, 2031".

The primary texts were read from the Internet Archive's copies of
media.defense.gov and nsa.gov (both refuse automated fetchers) and from
whitehouse.gov's Federal Register print of the order.

OST isn't an NSS product. This inventory and the changes beside it are
there so enterprises that must account for their cryptography can do so.

## Platforms and libraries

OST ships for Linux only: AppImage, tarball, .deb, .rpm, Flatpak and AUR.
On Windows 11, OST runs as the same Linux build under WSL. There is no
native Windows or macOS build, so SChannel and Security.framework are never
used. See "Windows and macOS" below.

| What | Library | Version in the packages (2026-12-03) |
|---|---|---|
| HTTPS (reqwest 0.13) and WebSockets (tokio-tungstenite 0.30) | native-tls 0.2.18 → the **system OpenSSL**, never bundled (build-appimage.sh excludes libssl and libcrypto) | Ubuntu 26.04: 3.5.5. Ubuntu 26.10: 3.5 or later. Debian testing: 3.6.5. Fedora 45: 4.0.3 (crypto-policies). openSUSE Tumbleweed: 3.5.3 from 0.6.3 (0.2.1 to 0.6.2 linked LibreSSL 4.4 instead: "openSUSE before 0.6.3" below). Arch: 4.1.0. Flatpak (freedesktop 25.08 base): 3.5.7 |
| Call media DTLS, the E2EE security code | `openssl` crate 0.10.82 → the same system OpenSSL | as above |
| SRTP, STUN and TURN integrity, Flatpak token sealing, hashes | RustCrypto: `aes` 0.9, `ctr` 0.10, `hmac` 0.13, `sha1` 0.11, `sha2` 0.11, `md-5` 0.11 | Cargo.lock |
| Random numbers | `getrandom` 0.4 (Linux `getrandom(2)`); OpenSSL's DRBG for DTLS keys | |
| Embedded web pages (sign-in, apps, Loop, Whiteboard) | QtWebEngine (Chromium with BoringSSL) | Ubuntu 26.04: QtWebEngine 6.10.2, Chromium 134 |
| Token storage | `keyring` 4 → Secret Service (gnome-keyring or KWallet); the Flatpak uses the Secret portal plus `portal_secret.rs` | |

## Measured TLS key exchange

Each endpoint below was measured three ways:

- `openssl s_client -brief` with the system defaults;
- `openssl s_client -groups X25519MLKEM768` (ML-KEM only);
- OST's own `teams-cli tls-check`, which makes the handshake the way OST's
  clients do.

### What OST offers

On every supported distribution, OST's ClientHello offers
`X25519MLKEM768, X25519, secp256r1, X448, secp384r1, secp521r1, ffdhe2048, ffdhe3072`
(OpenSSL 3.5's default). The key shares are X25519MLKEM768 and X25519.
Fedora's crypto-policies add `SecP256r1MLKEM768` and
`SecP384r1MLKEM1024` after the first one.

The same ClientHello was captured on Arch (OpenSSL 3.6.4) and in Ubuntu
26.04 under WSL on testpc1 (Windows 11 25H2, build 26200, OpenSSL 3.5.5).
The desktop app logs the list at startup, for example:

```
TLS: OpenSSL 3.5.5 27 Jan 2026; key exchange offered: X25519MLKEM768, X25519, secp256r1, X448, secp384r1, secp521r1, ffdhe2048, ffdhe3072; post-quantum hybrid first: yes
```

### What Microsoft's endpoints pick

| Endpoint (what OST uses it for) | Negotiated with OST's defaults | Accepts X25519MLKEM768? | Server certificate |
|---|---|---|---|
| login.microsoftonline.com (sign-in, tokens) | TLS 1.3, **secp384r1**, TLS_AES_256_GCM_SHA384 | no | RSA-2048, RSA-PSS-SHA256 |
| teams.microsoft.com / teams.cloud.microsoft (Teams APIs) | TLS 1.3, **secp521r1**, AES-256-GCM | no | RSA-2048 |
| amer.ng.msg.teams.microsoft.com (chat) | TLS 1.3, secp384r1, AES-256-GCM | no | RSA-2048 |
| us-api.asm.skype.com, us-prod.asyncgw.teams.microsoft.com (files, images) | TLS 1.3, secp521r1, AES-256-GCM | no | RSA-2048 |
| go.trouter.teams.microsoft.com, pub-ent-*.trouter (push, WebSocket) | TLS 1.3, secp384r1, AES-256-GCM | no | RSA-2048 |
| graph.microsoft.com (Graph) | TLS 1.3, secp384r1, AES-256-GCM | no | RSA-2048 |
| substrate.office.com (search, Copilot) | TLS 1.3, secp384r1, AES-256-GCM | no | RSA-2048 |
| microsoft.sharepoint.com, *-my.sharepoint.com (files) | TLS 1.3, secp521r1, AES-256-GCM | no | RSA-2048 |
| api.flightproxy.teams.microsoft.com (call signalling) | **TLS 1.2**, secp384r1, ECDHE-RSA-AES256-GCM-SHA384 | no (no TLS 1.3) | RSA-2048 |
| statics.teams.cdn.office.net (Teams CDN) | TLS 1.3, X25519MLKEM768 from one CDN edge (Arch, 2026-12-03), secp521r1 from another (testpc1) | depends on the edge | RSA-2048 |

What this shows:

- **No Microsoft Teams endpoint negotiates post-quantum key exchange
  yet.**
- They don't accept X25519 at all. With OST's default offer, each one
  answers with a HelloRetryRequest for P-384 or P-521, which costs one
  extra round trip per new connection.
- They do accept secp256r1, and neither SecP384r1MLKEM1024 nor pure
  ML-KEM-1024.
- P-384 and P-521 are the CNSA 1.0 curves, so the negotiated key exchange
  is the "strongest approved classical option".
- The server certificates are RSA-2048, below CNSA 1.0's RSA-3072.
- All of this is Microsoft's choice. OST already offers the hybrid first,
  so each connection becomes post-quantum the day its endpoint accepts it,
  with no OST change.

TLS versions:

- TLS 1.3 is negotiated everywhere except api.flightproxy, which offers
  only TLS 1.2. That is why TLS 1.2 stays as the fallback.
- TLS 1.0 and 1.1 are refused. native-tls defaults to TLS 1.2 as the
  minimum, and OST now sets it explicitly for every HTTP client and every
  WebSocket: `tls::MIN_VERSION`, `token_hosts::shared_builder` and
  `trouter::websocket::tls_connector`.
- OpenSSL 3's security level 1 also rejects TLS 1.0 and 1.1.
- The tests in `src/tls.rs` check all three behaviours against local
  OpenSSL servers:
  - a server that accepts only X25519MLKEM768 negotiates it with OST's
    HTTP client;
  - a TLS 1.2, P-384 server still works;
  - a TLS 1.1 server is refused.

### Before and after this change, per platform

| Platform | TLS stack | Before (OST 0.4.2) | After |
|---|---|---|---|
| Linux, OpenSSL 3.5+ (all packages) | native-tls → OpenSSL | Offers X25519MLKEM768 first. Microsoft picks P-384 or P-521, TLS 1.3. Minimum TLS 1.2 (native-tls default). | Unchanged on the wire. The minimum is now explicit in OST's code, the startup log records the offered groups, `teams-cli tls-check` records what each endpoint negotiates, and calls log their DTLS parameters. |
| Windows 11 (testpc1) | OST runs in WSL (Ubuntu 26.04, OpenSSL 3.5.5) | Same as Linux. Measured live with `teams-cli tls-check` in testpc1's WSL. | Same as Linux |
| Windows 11, native SChannel (reference only: OST doesn't use it) | Windows 11 25H2 build 26200, `curl.exe` (SChannel) | Offers x25519, secp256r1, secp384r1, with TLS 1.3. **No ML-KEM**; Cloudflare's trace shows `kex=X25519`. | n/a |
| macOS 15.7.9 (reference only: no macOS build) | URLSession and Security.framework; `curl` (LibreSSL 3.3.6) | `kex=X25519`, TLS 1.3. **No ML-KEM** (Apple adds it in macOS 26). | n/a |
| QtWebEngine 6.10.2 (Chromium 134) | BoringSSL, not configurable by OST | `kex=X25519MLKEM768`, TLS 1.3 (Cloudflare's trace, from a QtWebEngine page under WSL on testpc1). Microsoft's servers pick classical groups as above. | Unchanged |

### openSUSE before 0.6.3

The openSUSE Tumbleweed .rpm of every release from 0.2.1 to 0.6.2 linked
**LibreSSL 4.4** (`libssl.so.60`, `libcrypto.so.57`), not OpenSSL. Nobody
chose it. The spec asked for `pkgconfig(openssl)`, which Tumbleweed's
`libressl-devel`, `libopenssl-3-devel`, `libopenssl-devel` and
`aws-lc-devel` all provide, and zypper picked `libressl-devel` (a dry run
in opensuse/tumbleweed, 2026-12-22). So on openSUSE, OST's HTTPS,
WebSockets and call DTLS ran on LibreSSL.

From 0.6.3 the spec names `libopenssl-3-devel` and conflicts with
`libressl-devel`. Every release now checks the TLS library each package
links (`desktop/packaging/check-tls-library.sh`); the 0.6.1 Tumbleweed
rpms fail that check. An update from 0.6.2 or earlier leaves
`libssl60` and `libcrypto57` installed; OST no longer uses them.

Measured with LibreSSL 4.4.1 in opensuse/tumbleweed (2026-12-22), OST's
own tests plus HTTPS requests made the way OST makes them (reqwest). The
same run with OpenSSL 3.5.3 passes all 77 tests and refuses every bad host:

| What | With LibreSSL 4.4.1 |
|---|---|
| Calls | DTLS-SRTP works: a full call over DTLS-SRTP carrying Opus both ways, the DTLS server role against an OpenSSL client, the data channel and AEAD-GCM SRTP all pass. An echo call from the 0.6.1 Tumbleweed rpm connected. |
| Certificate checks | Expired, self-signed, wrong-host, untrusted-root and incomplete-chain certificates are refused. |
| Protocol versions and ciphers | TLS 1.0, TLS 1.1, RC4, 3DES and NULL ciphers are refused; TLS 1.2 works. |
| Post-quantum key exchange | Offered: Cloudflare's trace shows `kex=X25519MLKEM768`. |
| 1024-bit Diffie-Hellman | Accepted (dh1024.badssl.com). OpenSSL 3.5.3 in the same container refuses it ("dh key too small"). Microsoft's endpoints use ECDHE, not DHE. |
| OST's own reports | Empty. LibreSSL has no `SSL_CTRL_GET_GROUPS` (90) or `SSL_CTRL_GET_NEGOTIATED_GROUP` (134), so the startup log's "key exchange offered" list was empty and said "post-quantum hybrid first: no", and calls' DTLS logs had no group. |
| `teams-cli tls-check` | Failed every host with "unable to get local issuer certificate": its own connector found no CA bundle under LibreSSL. OST's HTTPS finds openSUSE's bundle itself, so it wasn't affected. With OpenSSL 3.5.3 in the same container, every host passes. |

### Windows and macOS: SChannel, Security.framework and rustls

OST has no native Windows or macOS build today, so neither SChannel nor
Security.framework handles any OST traffic. If OST is ever ported, the
measurements above settle the TLS choice:

- **SChannel** on current Windows 11 (build 26200) doesn't offer ML-KEM in
  TLS.
- **native-tls on macOS** uses the deprecated SecureTransport API, which
  stops at TLS 1.2 with no ML-KEM at all. Even Network.framework on macOS
  15 offers only X25519.
- **rustls with aws-lc-rs** offers X25519MLKEM768 by default on every
  platform. The costs:
  - It brings its own crypto library: aws-lc, a C and assembly build with
    cmake. That adds a second TLS stack next to the OpenSSL that DTLS
    still needs.
  - It needs `rustls-platform-verifier` so that the OS trust store, and
    with it enterprise TLS-inspection roots, keeps working.
  - It no longer follows a Linux distribution's crypto policy or FIPS
    provider. That is why OST keeps OpenSSL on Linux, where those policies
    are what enterprises audit.

**Decision:** Linux stays on the system OpenSSL. A Windows or macOS port
should use rustls with aws-lc-rs and rustls-platform-verifier, not
native-tls. This is recorded in crypto-agility.md.

## Call media

Teams decides the media crypto, not OST. OST has to speak what Teams
desktop and Teams' media servers speak, or calls fail.

### What Teams negotiates

These were measured live on 2026-12-03 with OST's test harness. OST Test 2
ran on linuxlt and called ost-test1 in Teams desktop on testpc1 (Windows
11), which answered with "Accept with audio". The Echo test call checked
Teams' media servers. Each handshake's parameters come from OST's new
`DTLS-SRTP negotiated` log line and from the certificate dump of the
test-harness `OST_TROUTER_DUMP_DIR`.

| | Teams desktop (1:1, peer to peer) | Teams' media servers (Echo test call; meetings use the same servers) |
|---|---|---|
| Role | Teams is the DTLS server (`a=setup:passive`) and OST the client (`active`) | Same |
| DTLS | DTLS 1.2, ECDHE-ECDSA-AES256-GCM-SHA384 | DTLS 1.2, ECDHE-ECDSA-AES256-GCM-SHA384 |
| Teams' certificate | **ECDSA P-384**, `CN=Skypert Self-Signed`, signed ecdsa-with-SHA256, valid about 26 hours | ECDSA P-384 |
| SDP fingerprint | `sha-256` | `sha-256` |
| SRTP profiles Teams accepts in `use_srtp` | **SRTP_AEAD_AES_256_GCM**, picked over SRTP_AEAD_AES_128_GCM and SRTP_AES128_CM_SHA1_80 when all three are offered; SRTP_AES128_CM_SHA1_80 when it is the only one | **SRTP_AEAD_AES_256_GCM**, picked over the others |
| Accepts an ECDSA P-384 certificate from OST | **yes** | **yes** |
| ECDHE group | X25519 with OpenSSL's default offer; **P-384** when OST offers it first (accepted) | X25519 by default; **P-384** when offered first (accepted) |
| SDES `a=crypto` suites in Teams' own offers (media servers' offers, and re-offers relayed to OST) | AES_CM_128_HMAC_SHA1_32, AES_CM_128_HMAC_SHA1_80, **AEAD_AES_256_GCM**, each with and without `|1:1` | same |

DTLS 1.3 isn't offered by either side: Teams' stacks speak DTLS 1.2, and
OpenSSL 3.5 has no DTLS 1.3. So no post-quantum key exchange is possible
for call media today. It's Microsoft's to add.

### What OST does now

| | Before (0.4.2) | After |
|---|---|---|
| SRTP profiles offered | SRTP_AES128_CM_SHA1_80 only | **SRTP_AEAD_AES_256_GCM** first, then SRTP_AES128_CM_SHA1_80 for peers without it (`webrtc_audio::SRTP_PROFILES`) |
| SRTP and SRTCP | AES-128-CM + HMAC-SHA1-80 | **AEAD_AES_256_GCM** (RFC 7714) with Teams: AES-256 as CNSA 2.0 asks. AES-128-CM stays as the fallback. The implementation is `srtp.rs`, on OpenSSL's AES-256-GCM, checked against libsrtp's output in the tests |
| DTLS certificate | ECDSA P-256 with SHA-256 | **ECDSA P-384 with SHA-384** (CNSA 1.0), like Teams' own |
| DTLS ECDHE groups offered | OpenSSL's default (X25519 first) | **P-384 first**, then X25519 and P-256 (`webrtc_audio::DTLS_GROUPS`) |
| Negotiated with Teams desktop | DTLSv1.2 x25519, OST's certificate P-256 and Teams' P-384, SRTP_AES128_CM_SHA1_80 | **DTLSv1.2 secp384r1 ECDHE-ECDSA-AES256-GCM-SHA384, both certificates P-384, SRTP_AEAD_AES_256_GCM** |
| Negotiated with Teams' media servers | DTLSv1.2 x25519, SRTP_AES128_CM_SHA1_80 | **DTLSv1.2 secp384r1 ECDHE-ECDSA-AES256-GCM-SHA384, P-384 certificates, SRTP_AEAD_AES_256_GCM**. Teams' voicemail server presents an **RSA-2048** certificate: ECDHE-RSA-AES256-GCM-SHA384 over P-384, with AEAD_AES_256_GCM |

Live check after the change (OST Test 2 calling ost-test1 on testpc1):

- **1:1 with Teams desktop.** It connects with the parameters above,
  and OST sent 1,002 Opus packets in 20 s. testpc1 has no microphone, so
  Teams desktop sends no audio and the receive direction can't be shown
  there.
- **Echo test call (Teams' media servers).** It connects with
  AEAD_AES_256_GCM:
  - It received 1,261 packets in 35 s, with **0 undecryptable**.
  - The bot's prompt and the playback of OST's recording played, with
    speaker peaks of 30 to 66.
  - Measured by levels only; the speakers stay muted.
- **Voicemail** (a call that rang out). It connects with
  AEAD_AES_256_GCM as above.
- **The fallback.** A peer offering only SRTP_AES128_CM_SHA1_80 still
  gets it. This is tested in `webrtc_audio::tests::dtls_server_role_against_an_openssl_client`.
- **Not tested live:**
  - a call Teams places to OST (OST is the DTLS client there too, by
    answering `a=setup:active`);
  - Teams web, where a browser's WebRTC is the peer. Browsers normally
    support the GCM profiles too, and a peer without them gets
    AES-128-CM.

The test-harness switches `OST_DTLS_SRTP_PROFILES`, `OST_DTLS_GROUPS`
and `OST_DTLS_CERT_CURVE=P-256` bring back any of the old choices, for
testing a peer that refuses the new ones. Release builds ignore them.

Not changed:

- **OST's own SDES offers** (the `teams-cli call-test` media in `sdp.rs`
  and `call_test.rs`) still offer AES_CM_128_HMAC_SHA1_80 only. The
  desktop app's calls use DTLS-SRTP (above).

Changed since (TASK-0523 branch, 2026-12-04):

- **SDES answers** (`incoming.rs`, for an offer without a DTLS
  fingerprint) take the strongest suite offered: AEAD_AES_256_GCM on the
  offer's tag without an MKI (RFC 7714 keys: 32-byte key, 12-byte salt),
  else AES_CM_128_HMAC_SHA1_80 as before (`srtp::sdes_answer_line`,
  `srtp::sdes_remote_keys`, `srtp::sdes_context`). Live, Teams desktop
  26334's offer (tags 4 and 5 AEAD_AES_256_GCM) got tag 4 in OST's answer
  (`aes256gcm=true`). Teams desktop itself refuses that legacy answer
  (FinalAnswerError, whatever the suite) and is answered with DTLS-SRTP;
  the SDES keying is covered by unit tests
  (docs/qa/remote-control/1to1-teams-26334-26304-live.txt, run 5).
- **The E2EE security code** (SHA-512 and PBKDF2-HMAC-SHA-512 over both
  certificates' SHA-256 fingerprints). It is Teams' formula and works the
  same with P-384 certificates.

## The inventory

Columns:

- **QV**: quantum-vulnerable (yes: Shor's algorithm breaks it; no:
  symmetric or hash-based, where Grover at most halves the strength).
- **Who**: who chooses it. OST; Microsoft (its service or protocol);
  platform (the OS, keyring or browser engine); GitHub; distribution.

### Network

| Use | Algorithm and size | Library | Who | QV |
|---|---|---|---|---|
| TLS key exchange to Microsoft | Offered: X25519MLKEM768 (ML-KEM-768 + X25519), then X25519, P-256, X448, P-384, P-521, ffdhe2048/3072. Negotiated: ECDHE P-384 or P-521 | System OpenSSL via native-tls | Offer: OST (system policy). Pick: **Microsoft** | **yes** (negotiated); no (the hybrid) |
| TLS server authentication | RSA-2048 certificates, RSA-PSS-SHA256 handshake signatures, SHA-384 chain signatures | System OpenSSL, system trust store | **Microsoft** | **yes** |
| TLS bulk encryption | AES-256-GCM, SHA-384 (TLS_AES_256_GCM_SHA384). TLS 1.2: ECDHE-RSA-AES256-GCM-SHA384 | System OpenSSL | Microsoft (from OST's offer) | no |
| TLS versions | 1.3 preferred, 1.2 minimum, 1.0 and 1.1 refused | OST (`tls::MIN_VERSION`) | OST | n/a |
| WebSockets (Trouter, Augloop, Substrate, Copilot) | As TLS above | native-tls connector (`trouter::websocket::tls_connector`) | OST / Microsoft | as above |
| Embedded web pages (sign-in page, apps, Loop) | TLS 1.3. X25519MLKEM768 offered; the server's pick | QtWebEngine (BoringSSL) | platform / Microsoft | as above |
| Update check (api.github.com) | TLS 1.3 (GitHub's choice of group) | native-tls | GitHub | yes |

### Sign-in and tokens

| Use | Algorithm and size | Library | Who | QV |
|---|---|---|---|---|
| OAuth 2.0 PKCE | S256: SHA-256 of a 43 to 128 character verifier from the OS CSPRNG | `sha2`, `getrandom` | Microsoft (protocol); S256 is the strongest PKCE method | no |
| Access and refresh tokens | Entra ID JWTs signed RS256 (RSA-2048). OST forwards them and never verifies them | n/a | **Microsoft** | **yes** (Microsoft's signatures) |
| Token storage outside the Flatpak | Secret Service: the keyring daemon's own encryption at rest, for example gnome-keyring's AES-128 under the login password | `keyring` 4 → gnome-keyring or KWallet | platform | no |
| Token storage in the Flatpak | AES-256-CTR, then HMAC-SHA-256 over the profile, IV and ciphertext. Keys come from the Secret portal's per-app secret via HMAC-SHA-256 (`src/config/portal_secret.rs`) | RustCrypto `aes`, `ctr`, `hmac`, `sha2` | OST | no |
| Opt-in token file (no keyring) | None: a 0600 file, protected only by file permissions | n/a | OST (the user opts in) | n/a |

### Call media

| Use | Algorithm and size | Library | Who | QV |
|---|---|---|---|---|
| DTLS-SRTP handshake (WebRTC media: 1:1 calls and meetings) | DTLS 1.2. ECDHE: P-384 offered first, which Teams accepts (X25519 and P-256 as fallbacks). Cipher: ECDHE-ECDSA-AES256-GCM-SHA384. Profiles: SRTP_AEAD_AES_256_GCM, then SRTP_AES128_CM_SHA1_80 | OpenSSL | **Microsoft** (Teams interop) | **yes** |
| DTLS certificates | OST: self-signed **ECDSA P-384 with SHA-384** (P-256 before this change), 30 days, made fresh in memory per process. Teams desktop and media servers: ECDSA P-384, `CN=Skypert Self-Signed`. Teams' voicemail: RSA-2048. Trust comes from the SHA-256 `a=fingerprint` in the TLS-protected SDP | OpenSSL | **Microsoft** (Teams interop) | **yes** |
| SRTP and SRTCP | **AEAD_AES_256_GCM** (RFC 7714) with Teams. The fallback is SRTP_AES128_CM_SHA1_80: AES-128 in counter mode, HMAC-SHA1 with an 80-bit tag | OpenSSL AES-256-GCM; RustCrypto `aes`, `ctr`, `hmac`, `sha1` (`src/calling/srtp.rs`) | OST's offer; Microsoft's pick | no. AES-256 meets CNSA 2.0. The AES-128 fallback has 64-bit quantum strength |
| SDES keys (Teams' desktop dialect, `teams-cli call-test`; the SDES answers of `incoming.rs`) | `a=crypto` AES_CM_128_HMAC_SHA1_80, a 30-byte key and salt from `getrandom`, carried in TLS-protected signalling. The answers take **AEAD_AES_256_GCM** (a 44-byte key and salt) when the offer has it | `getrandom` | **Microsoft** | yes (through the signalling's TLS key exchange) |
| Data channel (remote control, meeting control) | SCTP inside the same DTLS session | `sctp-proto` over OpenSSL DTLS | Microsoft | as DTLS |
| E2EE security code | SHA-512 of the sorted DTLS fingerprints, then PBKDF2-HMAC-SHA-512 (16384 iterations, empty salt, 64 bytes); the last 16 bytes are shown | OpenSSL | **Microsoft** (Teams' formula) | no |
| ICE connectivity checks | STUN MESSAGE-INTEGRITY HMAC-SHA1 (ICE password). FINGERPRINT is CRC-32, which isn't cryptographic | RustCrypto | Microsoft (RFC 8445/8489) | no |
| TURN relays | Long-term credential key MD5(user:realm:password), then HMAC-SHA1 per message | RustCrypto `md-5`, `hmac`, `sha1` | **Microsoft** (RFC 8656, Teams' relays) | no (MD5 is a protocol-mandated key derivation, not a signature). Risks and limits: [below](#md5-in-turn-and-hmac-sha1-in-stun-risks-and-what-limits-them) |

### Hashes and random numbers inside OST

| Use | Algorithm | Library | Who | QV |
|---|---|---|---|---|
| Downloaded model integrity (sign-language detection, voice isolation) | SHA-256, pinned in the code | `sha2` | OST | no |
| Cache file names (pictures, file previews, Drive speed, meeting Copilot keys) | SHA-256, not a security boundary | `sha2` | OST | no |
| Every secret OST generates: PKCE verifier and state, SRTP and SDES keys, sealed-token IVs, ids | OS CSPRNG (`getrandom(2)`); OpenSSL's CTR-DRBG for DTLS keys and certificate serials | `getrandom` 0.4, OpenSSL | OST | n/a |

### Releases and packages

| Use | Algorithm | Where | Who | QV |
|---|---|---|---|---|
| Checksums | SHA256SUMS and **SHA512SUMS (new)** over every released file | release.yml | OST | no |
| Post-quantum signature | **ML-DSA-87 (new)** over SHA512SUMS and the CBOM. Key: `OST_RELEASE_MLDSA87_KEY` | release.yml, [release-signing.md](release-signing.md), `tools/verify-release.sh` | OST | no |
| Build provenance and SBOM attestations | Sigstore: a Fulcio certificate and DSSE signature with ECDSA P-256 and SHA-256, logged in Rekor | actions/attest-build-provenance, actions/attest-sbom | **GitHub** | **yes** |
| AUR packages | PKGBUILD `sha256sums`, checked against the release's SHA256SUMS. Pushed over SSH with an Ed25519 deploy key, to a host key pinned in update-aur.sh | update-aur.sh | distribution (AUR) | yes (Ed25519 authentication; no stored data to harvest) |
| Flatpak | The bundle is unsigned and is checked through SHA256SUMS, SHA512SUMS and the attestations. Runtimes come from Flathub, verified with Flathub's OpenPGP key, pinned by SHA-256 in release.yml | flatpak job | distribution (Flathub) | yes |
| .deb and .rpm packages, build containers | The distributions' signed archives (OpenPGP, RSA) for every build dependency. OST's packages are verified through the release files above | release.yml | distribution | yes |
| Updates | OST doesn't install updates. It only asks api.github.com for the newest release version (HTTPS). Packages update through the distribution, Flatpak or AUR | `src/api/updates.rs` | OST, then the package manager | as TLS |

## MD5 in TURN and HMAC-SHA1 in STUN: risks and what limits them

**Where they are used.**

- *TURN (Teams' media relays).* A call that goes through a relay
  allocates there (`src/calling/turn.rs`). The relay checks each request
  with MESSAGE-INTEGRITY: HMAC-SHA1 under the long-term key
  MD5(username:realm:password). The username and password are the relays'
  TRAP token (`src/calling/relays.rs`), and the realm is `rtcmedia`.
- *STUN in ICE.* ICE connectivity checks carry MESSAGE-INTEGRITY, HMAC-SHA1
  keyed with the ICE password (`a=ice-pwd`) from the call's SDP
  (RFC 8445).

**Why OST can't choose anything else.**

- TURN's specification (RFC 8656, with STUN in RFC 8489) keeps the MD5
  long-term key as the default. Its SHA-256 alternative is an option the
  server must offer, through a PASSWORD-ALGORITHMS attribute and a nonce
  cookie.
- On 2026-12-08, an unauthenticated Allocate to
  `worldaz.relay.teams.microsoft.com:3478` was answered with REALM
  `rtcmedia` and a NONCE, but with neither of those. So Teams' relays
  accept only the MD5 key.
- RFC 8656 is the TURN that Teams' relays and WebRTC clients speak. OST
  has to speak it to use Microsoft's relays at all.
- Whether Teams' peers accept STUN's MESSAGE-INTEGRITY-SHA256 in ICE
  checks has not been tested.

**What someone could do.**

- *Guess the relay password offline.* OST allocates on UDP, TCP and TLS
  at once and keeps one (`relays::allocate`). So each relayed call sends
  a signed Allocate in the clear over UDP and TCP, even when TLS works.
  - Someone on the network path who captures one has the username, realm,
    nonce and HMAC, and can test password guesses against them offline.
  - How hard that is depends on the password's length and randomness.
    Microsoft generates the password, and its length and randomness have
    not been measured, so how hard the guess is isn't known.
- *Use the relays as this account.* With a recovered password, someone
  could allocate on Teams' relays as this account until the token
  expires. That uses Microsoft's relay capacity under the account's name.
  - Per RFC 8656 an allocation belongs to the client's own address and
    port. So someone at another address can't refresh or delete OST's
    allocation.
  - Allocations of their own could reach a per-account quota, if the
    relays have one, and keep a call from getting a relay. This has not
    been tried against Teams' relays.
- *What they could **not** do: read or change call media.*
  - The relay only forwards packets. Media is SRTP, with keys that never
    touch TURN.
  - With DTLS-SRTP, the keys come from a DTLS handshake whose certificate
    fingerprint arrives in TLS-protected signalling. With SDES, the keys
    are sent in that signalling.
  - The TURN password gives no access to either.
- *HMAC-SHA1 itself.* HMAC's security doesn't rest on SHA-1's collision
  resistance, which is what is broken. No practical forgery of HMAC-SHA1
  is known.
  - For ICE, the key is the ICE password, which only the two ends see, in
    TLS-protected signalling.
  - An on-path attacker without it can't forge a connectivity check that
    OST accepts.

**What limits the risk.**

- *Where the credentials come from.* OST fetches the TRAP token from
  `https://teams.microsoft.com/trap/tokens` over HTTPS. The request
  carries the account's calling token, which is marked sensitive in the
  request headers. The username and password are Microsoft's; OST never
  chooses or stores them on disk. They are kept in memory only, for the
  account.
- *How long they last.* The TRAP answer gives the token's lifetime
  (`expires`). A capture of a personal account's answer showed 604800
  seconds (7 days). A work account's lifetime hasn't been recorded here.
- *When OST renews them.* OST fetches the token again after
  max(expires − 9720 min, expires × 4 %), which is Teams' own rule
  (`relays::refresh_after`). For a 7-day token that is about 6.7 hours.
  Microsoft decides whether a new token also means a new password. That
  isn't known.
- *TURN over TLS.* OST tries `turns:` on TLS 443 for every relayed call,
  alongside UDP 3478 and TCP 443.
  - TLS is at least 1.2, and the relay's certificate is checked against
    the system's roots (native-tls).
  - UDP is kept when it works, as Teams does. So the TLS connection
    protects the messages it carries, but not the UDP and TCP Allocates
    sent at the same time.
- *The log masks them.* `Credentials`' debug output shows only the realm
  and expiry. OST logs the token's lifetime, never the username or
  password. The log scrubber (`src/redact.rs`) removes any `…password`
  or `credential` field.

## What's quantum-vulnerable and dictated by Microsoft

Only Microsoft can change these. They are tracked under
[crypto-agility.md](crypto-agility.md), "Following Microsoft's post-quantum
rollout".

1. The **TLS key exchange** every Microsoft endpoint picks: ECDHE P-384 or
   P-521, with no ML-KEM accepted.
2. Microsoft's **RSA-2048 server certificates** and RSA-PSS handshake
   signatures.
3. **Entra ID token signatures** (RS256).
4. **Call media key exchange.** DTLS 1.2 with ECDHE, now P-384, and ECDSA P-384 certificates, or RSA-2048 from voicemail. Neither Teams nor OpenSSL has DTLS 1.3, so call media can't have post-quantum key exchange until Microsoft adds it. The media encryption is AES-256-GCM, which a quantum computer doesn't break; it is only as safe as the key exchange that set it up.
5. **SDES media keys** inherit the call signalling's TLS key exchange
   (item 1).

Also quantum-vulnerable, but chosen by others:

- GitHub's Sigstore attestations (ECDSA P-256). OST's ML-DSA-87 signature
  now covers releases independently.
- The AUR deploy key (Ed25519).
- The distributions' and Flathub's OpenPGP repository keys.

## Keeping this page current

- A pull request that adds, removes or changes any cryptography must
  update this page and `cbom.cdx.json` in the same change.
- `tools/ci/check-cbom.sh` runs in CI.
- Re-measure with `teams-cli tls-check` monthly, as set out in
  [crypto-agility.md](crypto-agility.md).
