# OST threat model

This is a STRIDE threat model of OST, built from the code. It covers eight
trust boundaries. For each one it lists what an attacker would want, the
threats, the mitigations that exist today (cited as `path:line`), and the
risk that remains.

- **Version:** OST 0.4.2. Written against commit `6a611f67`; the
  residual-risk column of each table and the
  [register](#residual-risk-register) were re-checked on `65c74e6f`
  (2026-12-03, TASK-0528). Line numbers are as of `6a611f67` and drift as
  the code changes; search for the named function if a line has moved.
- **Inputs:** the code itself, and an independent security, performance and
  code-quality review of snapshot `7b54ab60` (the parent of the 0.4.2
  version bump, so the same code). The review's findings were verified by
  hand; their IDs (H-05, M-06.2…) are used below.
- **Status words:**
  - **Fixed (TASK-xxxx):** closed by that task, with its tests.
  - **Being fixed (TASK-xxxx):** a fix task exists and is in progress.
  - **Open:** confirmed, with no fix task yet.
  - **Accepted:** a known limit that OST keeps on purpose, with the reason.
- **No certifications.** OST is an independent open-source client, not a
  Microsoft product. It has no security certification (no SOC 2, ISO 27001,
  Common Criteria or FIPS validation) and has had no paid third-party
  audit. Microsoft's certifications for Teams and Microsoft 365 cover
  Microsoft's services, not OST.

Related documents: [input-validation.md](input-validation.md) (every
external input and what validates it), [data-flows.md](data-flows.md) (what
personal data OST keeps and sends), [hardening.md](hardening.md) (settings for organizations),
[SECURITY.md](../../SECURITY.md) (reporting and release verification) and
[PRIVACY.md](../../PRIVACY.md).

## System overview

```mermaid
flowchart LR
  subgraph Device["User's Linux session (same Unix user)"]
    UI["Qt/QML UI<br/>desktop/qml"]
    BE["Desktop backend<br/>desktop/src (Rust, C++)"]
    ENG["Engine: teams-cli crate<br/>src/ (API, auth, calling, Trouter)"]
    WE["QtWebEngine views<br/>web apps, tabs, sign-in, Loop"]
    FS[("Config, state, cache, log<br/>keyring / Secret portal")]
    UI <--> BE <--> ENG
    BE <--> WE
    BE --- FS
    ENG --- FS
  end
  MS["Microsoft services<br/>Teams, Graph, Trouter, call controller, media relays"]
  PEERS["Other Teams users, bots, webhooks,<br/>federated and personal accounts"]
  APPS["App publishers' sites<br/>(tabs, task modules, NAA)"]
  MEET["Meeting participants<br/>roster, recorder bot, room, phones"]
  LOCAL["Other local software<br/>D-Bus, portals, KWin, PipeWire, BlueZ"]
  ENG <-->|"TB1: HTTPS, WSS, DTLS-SRTP"| MS
  PEERS -->|"TB2: via Microsoft"| MS
  WE <-->|"TB3: HTTPS"| APPS
  MEET -->|"TB4: via Microsoft, media direct or relayed"| MS
  BE <-->|"TB5: local IPC"| LOCAL
```

OST has three parts:
- **Engine** (`src/`, the `teams-cli` crate): the Teams, Graph and calling
  protocols.
- **Desktop app** (`desktop/`): Rust and C++ behind a Qt Quick (QML)
  interface.
- **QtWebEngine:** hosts the sign-in page, Microsoft 365 and third-party
  Teams apps, Loop components and a few Microsoft pages.

Chat messages are drawn by QML `Text` items, not by a web view, and no
message content is run as script. The only `runJavaScript` path is the
test harness, which release builds don't contain (`desktop/qml/Main.qml:524-530`).

Boundaries TB6 (local files), TB7 (Flatpak versus native packages) and TB8
(build and release supply chain) aren't network flows, so they aren't
drawn.

### Assumptions and scope

- **Microsoft's services are trusted** for what they assert themselves:
  sign-in, routing, roster roles and policies. OST can't check those, and
  Teams desktop trusts them the same way. Data that Microsoft only relays
  from other people is *not* trusted (TB2, TB4).
- **Same-user local malware is out of scope.** Code that already runs as the
  signed-in Unix user can read the keyring, attach a debugger or replace the
  binary. This model only counts local threats from *other* users, from
  sandboxed apps, and from files or sockets that cross the user boundary.
- **The OS, Qt, OpenSSL and the desktop's portals** are trusted as
  installed. Their flaws go to their own projects (SECURITY.md, Scope).

## TB1: Microsoft services over TLS

**Assets:**
- The sign-in: refresh, access, Skype, IC3 and Graph tokens.
- The integrity of what Teams sends: messages, call invitations, Trouter
  pushes.
- Call media.

| STRIDE | Threat | Mitigations in the code | Residual risk |
|---|---|---|---|
| S | A network attacker impersonates a Microsoft host | HTTPS through reqwest with `native-tls` (system OpenSSL and trust store) (`Cargo.toml:15-16`). No code turns certificate checks off: no `danger_accept_invalid*` and no custom verifier in `src/` or `desktop/src`. The Trouter WebSocket uses the same TLS connector (`src/trouter/websocket.rs:32`). | No certificate pinning; OST trusts the system CA store, like a browser does (accepted). The Trouter socket's address comes from Microsoft's negotiate reply; `secure_ws_url` (`src/trouter/websocket.rs`) opens it only as `wss://` at a Microsoft service host and refuses `http://` and `ws://` (fixed, TASK-0467). |
| I | A token is sent to a host that isn't the service it's for | `token_hosts::allowed`/`ensure` (`src/auth/token_hosts.rs:104-127`): https only, no user info, no IP literals, host matched on whole labels against per-audience lists (`src/auth/token_hosts.rs:33-49`). `service_url` percent-encodes each path segment (`src/auth/token_hosts.rs:134-155`). `http_client()` is https-only and refuses redirects off Microsoft's domains (`src/auth/token_hosts.rs:159-203`). It is the main API client (`src/api/client.rs:129`). | Fixed: the recorder `commandUrl` is taken only from a `28:` bot at a Teams service address, and the call controller's links get tokens only when they pass `is_service_link` (H-03.1, H-03.2: TASK-0460). The ad-hoc clients that send tokens use the shared clients (`token_hosts::http_client`, `transfer_client`, `plain_client`; 72 sites, TASK-0458), and SharePoint addresses pass `ensure_sharepoint` (H-12: TASK-0500). The Trouter session and registrar requests pass `token_hosts::ensure` first (`src/trouter/session.rs` `get_session_id`; TASK-0467). The calling code's last default clients (the conversation-join and call signalling in `src/calling/outgoing.rs`, the content-sharing join and `CallAuth` in `incoming.rs`, the live roster and `teams-cli`'s call test) use `token_hosts::http_client` too, and the echo bot's invite checks its controller link with `is_service_link` first (TASK-0497). |
| S | Sign-in is hijacked (code injection, CSRF) | The browser sign-in is an auth-code flow with PKCE S256 and a random `state` (`src/auth/spa.rs:91-131,280-282`). The code redemption sends the verifier (`src/auth/aad.rs:143-163`) to a fixed `login.microsoftonline.com` endpoint (`src/auth/aad.rs:117-118`). The pending sign-in is taken once (`desktop/src/backend.rs:12935-12939`). | Fixed (L-03, TASK-0464): `code_from` checks `state` before it reads an `error`, and only main-frame navigations answer the sign-in (`desktop/qml/sign_in_nav.mjs`, tested in `desktop/tests/sign_in_nav.test.mjs`). |
| S | Admins can't tell OST from Teams | — | OST signs in with Microsoft's own first-party Teams client IDs: Teams desktop `1fec8e78…` (`src/auth/mod.rs:42`), Teams on the web `5e3ce6c0…` (`src/auth/spa.rs:39`), and the personal-account clients (`src/auth/spa.rs:50`, `src/auth/mod.rs:106`). It sends Teams' `Origin` (`src/auth/spa.rs:45,55`). Entra ID sign-in logs and Conditional Access therefore see "Microsoft Teams", not OST (accepted: Microsoft offers no third-party Teams client registration; see [hardening.md](hardening.md#microsoft-365-side-controls)). |
| T | A Trouter push is forged or altered | Pushes arrive only on the TLS WebSocket opened with a negotiated session (`src/trouter/session.rs:118-146`). | Pushes carry no per-message signature, so trust rests on TLS (the same as Teams). A push from the network naming one of OST's internal `ost/` paths is dropped (`src/trouter/mod.rs` `is_internal_call_event`; H-02, fixed: TASK-0460). |
| D | Oversized or malformed service data stalls or crashes OST | Bounded `msteams:` links (`desktop/src/teams_link.rs` `parse`, 8 KiB). Gunzipped Trouter payloads are capped at 16 MiB and `chat_event_json` unwraps at most two levels (`src/trouter/mod.rs` `MAX_GUNZIPPED`, `MAX_WRAPPING`; TASK-0460). Service text is sliced on character boundaries (`src/text.rs` `truncate_utf8`, `percent_decode`; TASK-0456). Every parser of network input is fuzzed weekly ([fuzzing.md](../fuzzing.md); TASK-0466). | Fixed. What validates each input is listed in [input-validation.md](input-validation.md). |
| I | Session ids leak through the log | The log masks credentials and personal data before writing (`desktop/src/main.rs`, `src/redact.rs`). | Fixed (TASK-0460): the Trouter session id and WebSocket URL are logged only at DEBUG. |
| E | A malicious update | OST doesn't download or install updates. The check only reports a version and opens the release page (`src/api/updates.rs:21-49`, `desktop/src/backend.rs:36005-36053`). | Accepted; updates come from your package manager or a verified download (TB8). |

## TB2: Other Teams users and their messages, cards and files

**Who can cross this boundary:** any chat or channel member, a meeting chat,
a federated or personal account in a chat, a bot, or anyone who has an
incoming-webhook URL.

**Assets:**
- The user's IP address and read state (a remote image load gives both away).
- OST's availability.
- The user's files.
- The user's trust in links.

| STRIDE | Threat | Mitigations in the code | Residual risk |
|---|---|---|---|
| I | Message markup makes OST fetch a remote image (tracking pixel, IP leak) | Messages shown as rich text pass `sanitize_core`: a 24-tag allowlist, `script` and `style` dropped with their content, only `href` kept and only for http, https and mailto (`src/api/messages.rs:3627-3696,3872-3874,4800-4803`). The sanitized HTML is drawn by `desktop/qml/MessageText.qml:14-21`. Card images: https only, Microsoft hosts get a token, everyone else the anonymous client with no cookies (`src/api/emoticons.rs:424-467`). | Fixed. **H-05 (high):** message text in banners, the chat list and every other plain view is shown as plain text: every Text/Label with a non-literal binding sets `textFormat`, and a CI lint (`desktop/tests/qml_text_format.mjs`, with a reviewed allowlist of rich-text views) fails on one that doesn't (TASK-0459). **H-04, C-03 (Rust side):** every other remote HTML field (calendar and event bodies, event descriptions and email templates, meeting details, status notes, Copilot's text, app link and connector cards) goes through one allowlist sanitizer, `src/html_safe.rs` (html5ever's tokenizer; no remote or `file:` pictures, no event handlers, styles without `url()`), and `strip_html` is parser-based (TASK-0508). Defence in depth that isn't there: OST installs no network-access filter for QML rich text, so a future view that skipped both the sanitizer and the lint could load an image (low; the lint is what guards it). |
| I | Card images fetched with no limits | https only and no credentials (above). | Fixed (M-01, TASK-0500 and TASK-0508): pictures stop at 10 MB and 30 s and are kept only when their magic bytes are a raster format (`src/api/emoticons.rs` `remote_image_file`, `raster_kind`); SVG only from the app catalog or Microsoft's static content; `data:` pictures only as base64 raster images (`raster_data_url`); link-preview thumbnails only through `thumbnail_allowed` (`src/api/url_preview.rs`, `backend.previewPictureAllowed`). |
| T/S | A link opens something other than a web page | Link gate: only https, http, mailto and tel; http(s) needs a host; control characters are refused (`desktop/src/link_gate.rs:31,51-91`). Every QML link goes through `open_external`/`open_web_link` (`desktop/src/backend.rs:33092-33173`). Qt's own URL opener is routed through the gate (`desktop/src/native.cpp:192-198`). A unit test fails the build if QML calls `openUrlExternally` (`desktop/src/link_gate.rs:401-423`). | Fixed (M-02.1, TASK-0464): an `msteams:` link without `//` must be empty or start with `/` or `?`, so `msteams:.evil.com/x` is refused (`desktop/src/teams_link.rs`). |
| E | A shared file is used to run code | Downloads keep only the last path component and reject `.` and `..` (`src/api/files.rs` `create_unique`). OST only opens local files that resolve, after symlinks, under its cache or the Downloads folder (`desktop/src/link_gate.rs` `local_path`). Downloads aren't opened automatically and aren't marked executable. A file someone else put in Teams is handed to the desktop's app for its type only when its type is on an allowlist of documents and viewers' kinds (`link_gate::previewable_locally`: Office files, PDF, pictures, text, sound and video; never programs, scripts, `.desktop` entries, HTML or SVG): a meeting attachment's **Preview** (TASK-0477) and a OneDrive or SharePoint file's **Open in app** (TASK-0528). Chat files open locally only when they are Office files (`is_office_file`). | A file the user downloaded on purpose and then opens from Downloads goes to `xdg-open` whatever its type, as a browser's download does (accepted). |
| T | A bot's card acts without the user | Card actions that reach a bot (`invoke`, `messageBack`, `Action.Execute`) are sent only when the sender is a bot (`28:`) (`desktop/qml/Conversation.qml:5565-5579`). | A card with `refresh` calls its bot when shown, with no click (`desktop/qml/Conversation.qml:5580-5589`), as Teams does (accepted). |
| D | Crafted text crashes or hangs OST | — | Fixed: slicing panics (unclosed `<blockquote>`, `%`-decoding) by the shared `src/text.rs` helpers (TASK-0456); a code block's `lang` is allow-listed in `desktop/src/richtext.cpp` and `compose_blocks` (M-06, TASK-0472 and TASK-0508). The chat message, HTML, card and link parsers are fuzzed weekly (TASK-0466). |
| S | Spoofed notifications | — | Fixed (TASK-0459): the desktop notification's body is XML-escaped whenever the notification server reads markup, or doesn't say (`desktop/src/notify_bus.rs`, `backend::notify_body_for`); the summary is plain text by the specification. |

## TB3: Embedded web apps, tabs and NAA

**Who can cross this boundary:** any page loaded in an app's frame (the
app's own domains and anything they frame), task-module and dialog URLs,
and pop-ups.

**Assets:**
- Brokered tokens (NAA, `getAuthToken`).
- Identity in the TeamsJS context (UPN, object id, tenant id).
- Camera, microphone and location.
- The shared web profile's cookies (the Microsoft sign-in session).

| STRIDE | Threat | Mitigations in the code | Residual risk |
|---|---|---|---|
| S | A page that isn't the app calls TeamsJS | Messages must come from the app's frame (`e.source`) or a nested frame under OST's page (`desktop/src/app_host.js:638-669`). They must be https. Direct frames must be on the app's first origin or a declared valid domain (`desktop/src/app_host.js:72-77,154-159`; `src/api/app_host.rs:291-313`). Nested frames may only call `nestedAppAuth.execute` (`desktop/src/app_host.js:53,657`). Replies go to the sender's origin only (`desktop/src/app_host.js:164,173-174`). | Fixed (M-02.2/.3, TASK-0462 and TASK-0477): `startTask` dialog URLs, saved tab addresses and a configuration page's `setSettings` content URL must be on the app's valid domains, in JavaScript and again in Rust (`tab_add::ensure_app_content_url`); `teams.fullTrust.joinedTeams` is offered only to full-trust or Microsoft-owned apps (`app_host::joined_teams_allowed`). |
| I | Token theft through NAA or `getAuthToken` | `getAuthToken` re-checks the origin against valid domains, and the resource must match the origin (`desktop/src/backend.rs:28608-28610`; `src/api/app_host.rs:566-599`). Brokered tokens are cached in memory only (`src/auth/broker.rs:29-31`). The NAA redirect URI is `brk-multihub://<caller origin>` (`src/auth/spa.rs:257-263`), so Entra ID only issues to clients registered for that origin. | Fixed (H-01, TASK-0462): frames nested in an app get NAA tokens only from a trusted origin (`app_host::nested_naa_tokens_allowed`, `broker::execute`), and `deepNaa` defaults off. Entra ID's redirect check still bounds the rest: a nested frame only gets tokens for its own consented app. |
| I | Camera, microphone or location without consent | `decidePermission` grants media, geolocation and notifications only when the requesting origin passes `device_origin_allowed` and the user's **App permissions** allow it; everything else is denied (`desktop/qml/WebApp.qml:717-731`; `desktop/src/backend.rs:28010-28078`; `src/api/app_host.rs:627-635`). The default is off unless the tenant pre-approves the app (`src/api/app_details.rs:2404-2410`). Pop-ups deny everything (`desktop/qml/WebApp.qml:759`). | The camera pre-gate opens only with a per-run key baked into OST's scripts, not a global a page can set (L-03, fixed: TASK-0462; `desktop/tests/media_gate.test.mjs`). AppAuthWindow's views and VideoFilterHost deny every permission request (TASK-0483); the recap and event players have no permission handler and depend on QtWebEngine's default of denying requests (not verified). |
| T | Script or HTML injection into pages OST builds | App config goes over WebChannel as data (`desktop/qml/WebApp.qml:246-251`; `desktop/src/app_host.js:92`). Values put into script are serialized with `script_json`, which escapes `<`, `>`, `&`, U+2028 and U+2029 (`src/api/app_host.rs:605-621`). The host page title is HTML-escaped (`desktop/src/backend.rs:28358-28369`). | None known. |
| T/I | Print abuse | The printer view runs with JavaScript off and no local file access (`desktop/qml/WebApp.qml:542-549`). | Fixed (H-06, TASK-0462): `ostPrint` is taken only from the app's own pages, at most once every 3 s and under at most `PRINT_MAX_CHARS`, with the sender's own origin as the base (`desktop/src/app_host.js`); the printer view has its own off-the-record profile and can't navigate, and the PDF is offered, not opened. |
| S | App sign-in pop-up result is forged | Results are only taken from the auth window's own host page: console messages count only when their source is that page, and the host view refuses every navigation once it has loaded, so the sign-in page (its opener's script) can't send it elsewhere. Addresses and message origins are matched on the parsed URL, label by label (`desktop/qml/AppAuthWindow.qml`, `desktop/qml/app_auth_domain.mjs`; TASK-0483). | Fixed (H-07, TASK-0483; `desktop/tests/app_auth_domain.test.mjs`). |
| I | Token posted to the wrong frame | Immersive Reader and the OneDrive Copilot pane check `e.source` (`desktop/qml/ImmersiveReader.qml:59-62`; `desktop/qml/OdspCopilotPane.qml:164-167`). Copilot tokens are limited to Microsoft hosts (`src/api/app_host.rs:831-859`). | Fixed (H-08, TASK-0462): both post to an explicit target origin and check the sender's; the ODSP token resource is limited to the tenant's SharePoint hosts. |
| I | Cookie persistence and cross-account leaks | Each account has its own web profile, `ost-apps[-<profile>]` (`desktop/src/backend.rs:8952-8991`). Desktop sign-out writes a marker, and the profile is deleted before WebEngine next starts (`desktop/src/backend.rs:9006-9025,13382-13402`; `desktop/src/main.rs:380,455`). | Fixed (TASK-0483, M-03): session cookies stay in memory (`AllowPersistentCookies`, `desktop/qml/Main.qml`); `teams-cli logout` writes the same wipe marker (`src/config/mod.rs` `request_web_storage_wipe`); VideoFilterHost keeps its page on the app's origin, denies permissions and gives the effects socket's URL only to that origin; the recap and event players keep their page on the player's origin (`desktop/qml/pinned_nav.mjs`); Loop's clipboard goes only to Loop's own sites and the host page (`src/auth/token_hosts.rs` `loop_clipboard_allowed`). |
| E | Chromium sandbox escape | OST doesn't turn the Chromium sandbox off at run time. `QTWEBENGINE_DISABLE_SANDBOX` is set only in the Flatpak *build* environment (`desktop/packaging/flatpak/io.github.RandyNorthrup.ost.yml:152`). `desktop/src/main.rs` only adds throttling flags. Release builds drop `QTWEBENGINE_REMOTE_DEBUGGING` and every `QTWEBENGINE_CHROMIUM_FLAGS` switch but a few GPU workarounds before Qt WebEngine starts (`webengine_env`, TASK-0483); test-harness builds keep both for the test tooling. | Whoever controls OST's environment in a test-harness build can still open a DevTools port onto the signed-in profile (low; see [hardening.md](hardening.md#environment-variables)). Chromium's own bugs are patched through Qt WebEngine updates: the distribution's Qt for native packages, the KDE runtime for the Flatpak. |
| E | Third-party apps the organization blocked still run | — | OST applies no app permission or app setup policy locally. `isBlocked` only labels Store filters (`src/api/store_content.rs:569-577`), and apps run from the middle tier's definition (`src/api/app_host.rs:68-87`). Whether the middle tier enforces the policy is not verified (open; see [hardening.md](hardening.md#web-apps-and-tabs)). An organization can block apps on its machines with the admin policy's app allow and block lists, which the app bar, tabs, the app host, link unfurling and card invokes apply (`src/policy.rs`; TASK-0501). |

## TB4: Meeting participants

**Who can cross this boundary:** anyone admitted to a meeting, including
anonymous and federated users, bots (recorder, captions), Teams Rooms
devices, and phones paired through Better Together.

**Assets:**
- The recorder and Skype tokens.
- The user's keyboard and mouse (remote control).
- The screen contents.
- Call media.
- Meeting control (roles, lobby).

| STRIDE | Threat | Mitigations in the code | Residual risk |
|---|---|---|---|
| I | A participant gets the user's tokens through the recorder | The Skype token is attached only to caption and Copilot commands (`src/calling/recorder.rs:104-112`). | Fixed (H-03.1, TASK-0460): `recorder::command_url` takes `commandUrl` only from a `28:` bot participant's endpoint and only at a Teams service address, and `recorder::send` refuses any other address before it attaches a token. |
| E | A participant takes control of the keyboard and mouse | Control needs the sharer's accept or give in the UI (`desktop/src/presenting.rs:362-381`) and is offered only for a whole-screen share (`desktop/src/presenting.rs:309`). The RemoteDesktop portal asks the user each session, with no persistence (`src/calling/remote_input.rs:56-90`). Input from the data channel is forwarded only from the granted controller (`src/calling/meeting_media.rs:666-675`; `src/calling/screen_control.rs:474`). | Fixed (H-02, TASK-0460): input is injected only while control is granted, and take-back or release stops the injector and lets go of held keys and buttons; Trouter frames on OST's internal `ost/` paths are dropped (TB1); the viewer side accepts control messages only from the sharer it views. |
| I | Remote-control keystrokes in logs | The file log is INFO only (`desktop/src/main.rs`). | Fixed (M-07.2, TASK-0460): remote-control key bytes are never logged, on either side. |
| I | The screen share shows more than intended | Sharing goes through the ScreenCast portal, which asks each time (`src/calling/screencast.rs:59-87`). A restore token is only used when `OST_SCREENCAST_RESTORE` names a file (`src/calling/screencast.rs:72-76,184-203`). On KDE, OST's annotation window is kept out of the share (`desktop/src/backend.rs:37994-38041`). | `OST_SCREENCAST_RESTORE` is a test hook read through `dev_env`, so release builds ignore it, and the token file is written 0600 (M-09): **fixed** (TASK-0479). The KWin script goes to OST's own 0700 runtime folder, created new, and the Flatpak doesn't ask KWin at all (C-01, H-09: **fixed**, TASK-0482). |
| T/D | Media tampering or call disruption | DTLS-SRTP. The peer certificate's SHA-256 must match the SDP fingerprint (`src/calling/webrtc_audio.rs:3562-3571`), and the SRTP profile is checked (`src/calling/webrtc_audio.rs:3573-3577`). | Fixed (M-06.2, M-04, TASK-0454): a 64-entry SRTP and SRTCP replay window checked before the MAC; constant-time tag checks; only `AES_CM_128_HMAC_SHA1_80` crypto lines; STUN Binding responses name a path only when they answer one of OST's transactions and verify with the peer's ice-pwd; TWCC is recorded only after authentication and is bounded; `raw_inflate` fails on no progress and stops at 256 KiB (`src/calling/sdp_compress.rs` `MAX_INFLATED`). The SDP, SRTP, STUN, RTP, RTCP and call-signalling parsers are fuzzed weekly (TASK-0466). |
| R | Recording without the user's knowledge | A recording indicator follows the roster's recording state (`desktop/qml/CallWindow.qml`; `src/calling/roster.rs`). Teams' recording notice and explicit recording consent (`ExplicitRecordingConsent`): mic, camera and Share wait for the user's Yes (`src/calling/recording_consent.rs`, `desktop/qml/RecordingConsent.qml`; TASK-0513). | Fixed. |
| S | A participant hides from the roster | Hidden flags are honoured as Teams honours them (`src/calling/roster.rs`). | Fixed (TASK-0501): only `28:` bots can be hidden from People and the stage; a person's own endpoint metadata can't hide them. |
| E | Meeting controls beyond the user's role | The UI offers mute-all and remove to organizers and presenters only (`desktop/qml/CallWindow.qml:269,4100`). | The service enforces roles; OST's gate is cosmetic (accepted). |
| S/E | A Teams Rooms remote or a Better Together phone drives OST | Room-remote sessions are accepted only in room mode and only for the connected meeting (`desktop/src/room_remote.rs:173-189`). Room mode needs `--room`, `OST_ROOM=1` or a room licence (`desktop/src/room_host.rs:21-33`). Better Together pairing always asks the user (Connect / Cancel) (`desktop/src/better_together.rs:456-463`). | Fixed (H-10, M-08.4, TASK-0464): room-remote sessions are bound to their meeting and dropped when it ends, and three wrong pairing salts drop a session; Better Together ignores a phone's own `wired` claim and a salt of 0. Better Together has no user switch; the admin policy (`"betterTogether": false`, hardening.md "Admin policy") turns it off (TASK-0501). |
| D | Live-event stream abuse | The local HLS proxy binds `127.0.0.1:0` behind a secret path (`src/calling/live_stream.rs`). Key and site tokens go only to the expected hosts. | Fixed (M-08.1/.3, TASK-0500): upstream addresses must be https at a public IP address (a literal check, a filtering resolver and a redirect policy), and each body stops at 32 MiB (`MAX_UPSTREAM_BYTES`). |
| T/E | A participant sends a crafted H.264 stream that reaches the graphics driver (received video decoded on the GPU, VA-API) | The stream is parsed in Rust before anything goes to the driver (`src/calling/vaapi_h264_dec.rs`): parameter set ids, `num_ref_frames` (16), `log2_max_frame_num`, the QPs, filter offsets, weights, `cabac_init_idc`, a slice's first macroblock, list modifications and memory management operations are range-checked (the driver never gets a value cut short), the order counts wrap instead of overflowing, pictures larger than 2560 x 1600 (16000 macroblocks), interlaced video, other profiles, chroma formats and bit depths, FMO, data partitioning and SVC/MVC NAL units are refused, and the stream then goes to OpenH264 as before. The decoded picture buffer is bounded by the SPS (at most 16 references, at most 16 pictures waiting for output) and a slice that refers to a missing picture counts as damage: the decoder gives the picture's surface back and waits for the next keyframe; a stream the GPU keeps failing on for 3 s goes to OpenH264. The driver gets libva's parameter structs and the slice data; it reads the slice data itself, as with a browser's hardware decoding. The GPU path for received streams is off by default and opt-in with `OST_VAAPI_DECODE=1` until the fuzz target has run in CI for a while and the decoder has had a security review; `OST_VAAPI=0` turns every GPU path off. | The driver's own bitstream handling is outside OST (as for Chrome and Firefox, which hand peers' video to the same drivers). The header parsers and the picture buffer (order counts, reference lists, marking, output; no surface lost or used twice) are fuzzed (`h264_headers`) and unit-tested without a GPU; the driver calls need one and are covered by the bit-exact tests against OpenH264 on recorded streams. |
| T | A crafted background or avatar file | The user picks the file. | Fixed (M-05, TASK-0472 and TASK-0474): `vfxplayer.cpp` refuses 1-bit bitstream formats and checks its allocations; frame sizes go through the checked `ost_vfx::yuv420_len` (8192 cap) at every NV12 site, including the avatar's `put_output`; `fit_cover` refuses pictures with less data than their size. The C++ glue runs under AddressSanitizer and UBSan weekly ([unsafe-audit.md](unsafe-audit.md), TASK-0509). |

## TB5: Local IPC

**Who can cross this boundary:**
- Other processes on the user's D-Bus session bus.
- Other local users, through world-reachable loopback ports and `/tmp`.
- The system bus.
- Sandboxed apps.

**Assets:**
- OST's window and account actions.
- Unread counts and call state.
- The KWin scripting interface.
- The system-bus ModemManager name.

| STRIDE | Threat | Mitigations in the code | Residual risk |
|---|---|---|---|
| S/E | Another process drives OST through the single-instance socket | The socket sits in `$XDG_RUNTIME_DIR` (mode 0700), or in the Flatpak's own runtime folder. There is no `/tmp` fallback (`desktop/src/backend.rs:87-102`). A second instance forwards only `activate` or one Teams link, and the link is re-parsed (`desktop/src/main.rs:131-166`). Release builds refuse every argument except `--help`, `--version`, `--room`, Qt's options and one Teams link (`desktop/src/main.rs:215-287`). | There is no peer-credential check; the folder's mode is the only guard (accepted: same user). |
| I/E | Other local users reach OST's loopback listeners | The avatar, cameo, video-effects and live-event WebSockets bind `127.0.0.1:0` and require a random UUID path (`desktop/src/avatars.rs:100-124`, `desktop/src/cameo_feed.rs:24-48`, `desktop/src/video_effects.rs:379-441`, `src/calling/live_stream.rs:427-441`). | Accepted: guessing a 122-bit path isn't practical. The path does reach pages in VideoFilterHost (TB3, M-03). |
| S | Session-bus clients call OST's exported objects | The tray's StatusNotifierItem (`desktop/src/tray.rs:139-189`) and the Unity launcher entry, whose `Query` returns the unread count (`desktop/src/launcher_badge.rs:51-68`), are exported as the desktop specs require. | Any session-bus client can trigger the tray's menu actions (show, set status, Collect Support Files, Quit) and read the unread count (accepted: same user; the Flatpak can't reach other apps' names). |
| E | Abuse of the KWin scripting interface | Used only to keep OST's annotation window out of screen shares (`desktop/src/backend.rs:37994-38041`). | The Flatpak has no `--talk-name=org.kde.KWin`, so the sandbox can't load KWin scripts (C-01); the script is written to a 0700 runtime folder with `create_new` (H-09). Both **fixed** (TASK-0482). |
| S/E | The headset-call helper (fake ModemManager) | Only with the optional `install-hfp-calls.sh`, which asks before each change (`desktop/packaging/install-hfp-calls.sh:15-23`). Callers must have the user's uid and a known gateway process name (`desktop/src/hfp_calls.rs:93-148`). The bus policy covers only the user's own name (`desktop/packaging/ost-hfp-calls.dbus.conf:18-35`). | `--uninstall` reads its state file without running it and restores only a root-owned backup from `/var/lib/ost-hfp-calls`; a backup an earlier version left in the user's folder is shown, not installed as root (C-02: **fixed**, TASK-0482). |
| S | Bluetooth beacon and scan | Scanning happens only during proximity checks and room features (`desktop/src/better_together.rs:281,296`; `desktop/src/room_remote.rs:643,659`). A beacon is advertised only in room mode (`desktop/src/room_host.rs:113-123`; `desktop/src/room_ble.rs:349-374`). | The Flatpak's BlueZ grant covers the scan and the room-mode advertisement, and, as Flatpak grants a whole service, every other BlueZ method polkit allows the user; the manifest says so (`desktop/packaging/flatpak/io.github.RandyNorthrup.ost.yml:89-111`; Q25). |
| T | The autostart entry runs something else | — | Fixed (L-03, TASK-0464): `Exec=` is escaped as the Desktop Entry specification says, and a path with control characters is refused. The launcher entry OST writes for itself escapes correctly (`desktop/src/launcher_badge.rs:200-233`). |

## TB6: The local file system

**Assets:**
- Tokens.
- Message text in drafts and the outbox.
- Other people's names, pictures and files in caches.
- Logs.
- Downloads.

| STRIDE | Threat | Mitigations in the code | Residual risk |
|---|---|---|---|
| I | Token theft from disk | Tokens go to the Secret Service as one entry, service `ost` (`src/config/mod.rs:113-147,171-182`). Without a keyring they stay in memory (`src/config/mod.rs:580-591`). The 0600 file is used only with **Stay signed in without a keyring** or `OST_NO_KEYRING` (`src/config/mod.rs:46-50,151-153,293-299`). The Flatpak seals tokens with AES-256-CTR plus HMAC-SHA-256 (encrypt-then-MAC), using a key derived from a Secret-portal secret, into a 0600 `tokens.sealed` (`src/config/portal_secret.rs:97-202`). | Any process of the same user that can unlock the keyring reads the entry (accepted; out of scope). |
| I | Other local users read personal files | `write_private` creates a new 0600 temp file, syncs it and renames it (`src/config/mod.rs:756-784`). It is used for `config.toml`, `accounts.json`, `hub.json`, `hub-pins.json` and `tokens.sealed`. `desktop.json` and `drafts.json` are written 0600 in folders set to 0700 (`desktop/src/backend.rs:12124-12179`). The log is 0600 (`desktop/src/main.rs:302-322`). `~/.cache/ost` is set to 0700 (`desktop/src/backend.rs:11665-11678`). | `outbox.json`, `ddv.json`, `downloads.json`, `chat-requests.json`, `topn-people.json` and `calling-endpoint-id` used the umask's mode (0644), and `~/.local/state/ost` was made 0700 only when drafts were first saved. They are now written by `private_fs::write_private` (0600, atomic), and `~/.local/state/ost`, `~/.config/ost` and `~/.cache/ost` are made 0700 at start-up (`desktop/src/main.rs` `prepare_private_folders`). M-09, extended while writing this model: **fixed** (TASK-0479). |
| I | `/tmp` files | Event branding crops go to `~/.cache/ost/capture/`, stock event pictures to `$XDG_RUNTIME_DIR/ost/graphics/` and the headset control file to `$XDG_RUNTIME_DIR/ost/` (else `~/.local/state/ost/run/`), all owner-only. Without `HOME`, OST reads the home folder from the password database, or doesn't start (`desktop/src/main.rs` `prepare_private_folders`; TASK-0479). | The KWin script is covered under TB5. The `teams-cli call-test` command's call audio and Trouter frames are written only with `OST_CALL_DUMPS` in dev-hooks builds, to OST's 0700 runtime folder, created new (H-09: **fixed**, TASK-0482). |
| I | Credentials or personal data in logs | Every line is redacted before it is written. The file uses the Personal level: credentials, names, addresses, phone numbers and message text are removed (`desktop/src/main.rs:328-341`; `src/redact.rs`). stderr uses the Personal level when it isn't a terminal (`desktop/src/main.rs:73-83`). The file level is fixed at `info` (`desktop/src/main.rs:341`). Feedback log tails also run `mask_line` (`src/feedback.rs:196`; `desktop/src/backend.rs:22714-22715`). | Fixed (M-07.1/.3/.4/.5, L-02, TASK-0500): the support bundle is masked again with `mask_line`, header values and compound token, secret and verifier parameters are redacted whole, redaction happens before the file lock, and the log rotates at 64 MB. `RUST_LOG` raises stderr's level in release builds (`desktop/src/main.rs:327`). |
| I | Data left behind after sign-out | Sign-out deletes the tokens, the account's `accounts.json` entry and its web profile (TB3), and the chat list and group chat names kept for the next start. A sign-in that ends on its own (its refresh token refused) sets those two aside for the same account for 15 minutes, as Teams keeps its local store across token renewals; another account's sign-in, the 15 minutes passing or the next start after them deletes them (`src/auth/kept_aside.rs`, TASK-0886). Removing an added profile also deletes its folder and state files (`desktop/src/backend.rs:9031-9059`). | `~/.cache/ost`, drafts, the outbox, the download history, `hub.json`, `topn-people.json`, the log and support bundles stay (see [data-flows.md](data-flows.md#retention-and-deletion)). The picture, video and music caches are swept down to 512 MiB (`src/api/disk_cache.rs` `CAP_BYTES`; TASK-0468); they have no expiry otherwise. |
| T | Race or corruption of state files | Atomic renames for config, drafts and the outbox (`private_fs::write_private`). | Fixed (overall review H6.1a, TASK-0479). |

## TB7: Flatpak versus native packages

| Aspect | Flatpak | .deb, .rpm, AppImage, AUR |
|---|---|---|
| Sandbox | Yes (`desktop/packaging/flatpak/io.github.RandyNorthrup.ost.yml:35-113`) | None; OST runs with the user's full rights |
| Tokens | Sealed with a Secret-portal secret. No Secret Service access, so it can't read other apps' secrets (`yml:75-81`) | Secret Service entry |
| Files | Downloads folder only (`yml:71`) | The whole home folder |
| Devices | GPU (`yml:51`). Cameras through the Camera portal (`src/calling/camera_pw.rs:228-231`). Sound through `pipewire-0` (shared read-only) and PulseAudio (`yml:64-65`) | Everything the user can open, including `/dev/video*` and `/dev/hidraw*` (headset buttons, `src/calling/hid_telephony.rs:1536`) |
| Session bus | Notifications, StatusNotifierWatcher, Unity launcher (`yml:74-84`); no KWin | Everything |
| System bus | logind, NetworkManager, BlueZ (`yml:109-111`): each whole service, every method (Flatpak can't narrow a bus name), as polkit allows the user; OST reads logind's lock state and NetworkManager's Wi-Fi name and runs BlueZ LE discovery and the room beacon (reviewed in Q25) | Everything the bus policy allows |
| Updates | Flatpak bundle from the release page; no repository yet | The distribution's package manager, or a manual download; AUR builds |

**Residual risks:**
- The Flatpak has no KWin grant, so a compromised sandbox can't run
  scripts in the compositor (C-01: **fixed**, TASK-0482). Inside it OST
  skips the KWin screen-share exclusion of its annotation window
  (`/.flatpak-info`); the native packages keep it.
- The `pipewire-0` socket gives the sandbox a PipeWire connection, as
  PipeWire's access rules allow a Flatpak client (accepted; the camera
  goes through the portal). It is shared read-only, so the sandbox can't
  replace or remove the socket (Q25).
- Native packages have no maintainer scripts or setuid binaries.
  Grepping `desktop/packaging` finds no `postinst`, `%post` or `setcap`.
  They install one udev rule, `desktop/packaging/udev/70-ost-hid-telephony.rules`:
  `uaccess` (the active local session's user) on the hidraw nodes of USB
  HID interfaces with Telephony input reports and no keyboard or keypad,
  checked by its helper `ost-hid-telephony` (TASK-0851; hardening.md,
  Headset access). Other HID devices, keyboards and FIDO keys included,
  keep their permissions. Residual: a node kept open past a user switch
  shows the next user's headset button presses.

## TB8: Build and release supply chain

**Assets:** the integrity of the binaries users install, the release
workflow's credentials, and the AUR SSH key.

| STRIDE | Threat | Mitigations in the code | Residual risk |
|---|---|---|---|
| T | A tampered release artifact | Every release file, `SHA256SUMS` included, gets a GitHub build-provenance attestation signed through Sigstore (`actions/attest-build-provenance`, `.github/workflows/release.yml:340-343`). It runs in the `release` job, which holds the only `id-token`/`attestations` write permissions (`.github/workflows/release.yml:295-300`); the top level is `contents: read` (`.github/workflows/release.yml:43-44`). Each package is built in its distribution's container (`.github/workflows/release.yml:93,154-157,188-191`), and the Flatpak builder image is pinned by digest (`.github/workflows/release.yml:220`). The Ubuntu release files (both .debs, the AppImage, the tarball) are reproducible: `.github/workflows/reproducible.yml` builds them twice every week, on two runners in different folders, and compares the bytes, so anyone can check a download against their own rebuild ([reproducible-builds.md](reproducible-builds.md), TASK-0527). | Release packages aren't GPG-signed, and there is no Flatpak repository or apt/dnf repository with signed metadata. Verification relies on `gh attestation verify` (SECURITY.md) (accepted for now). The provenance is SLSA Build Level 2: the attestation step runs in the same workflow as the build, so a compromised workflow could attest what it didn't build; Level 3 needs the build and signing in a reusable workflow (SECURITY.md, "Build provenance") (open, low). Each release carries CycloneDX SBOMs bound to its packages by SBOM attestations. The distribution containers are tags, not digests, except the release key's signing container (ubuntu:26.04 by digest, Q25). The bundled libraries' source always comes through apt and the Ubuntu archive's signed indexes (snapshot.ubuntu.com for replaced versions; Launchpad only gives the publication time). |
| T | A compromised dependency | Every crate comes from crates.io at the `Cargo.lock` checksum (`--locked`), except the zbus 6 ports of ksni and keyring's Secret Service store, copied into `vendor/` at a fixed upstream commit (`Cargo.toml` `[patch.crates-io]`) until they are released. `cargo deny` checks advisories, licences, sources and bans, and `cargo audit` runs too (`.github/workflows/ci.yml:118-121`). Unknown registries and git sources are denied (`deny.toml` `[sources]`). Yanked crates are denied (`deny.toml:19`). The tool binaries are pinned by version and SHA-256 (`.github/workflows/ci.yml:91-111`). | Dependabot proposes weekly updates (cargo, Actions, npm, pip; 7-day cooldown) and security updates (`.github/dependabot.yml`); the Advisories workflow re-runs the audit on `main` daily, and an accepted advisory past its review date fails it (`tools/ci/dependency-audit.sh`). CodeQL runs on every push and pull request (Rust, C/C++, JavaScript, Python, Actions; `.github/workflows/codeql.yml`), and OpenSSF Scorecard weekly (`.github/workflows/scorecard.yml`). |
| T | A compromised GitHub Action | Every `uses:` is pinned to a 40-character commit SHA. The release workflow's checkouts set `persist-credentials: false`. | Fixed (L-01, TASK-0482): every checkout sets `persist-credentials: false`. |
| E | Test hooks shipped in a release | The harness is compiled only with `test-harness` (`desktop/Cargo.toml:43-51`). `dev_env` returns nothing without `dev-hooks` (`src/lib.rs:31-42`). Release builds refuse harness flags with exit code 2, and CI checks this along with the absence of the harness QML (`.github/workflows/ci.yml:215-260`; `desktop/src/main.rs:215-287`). | About 30 other `OST_*` variables are read directly in release builds. Most select devices or profiles, but `OST_NO_KEYRING` and the room variables change security behaviour (`OST_SCREENCAST_RESTORE` is read through `dev_env` since TASK-0479, so release builds ignore it) (see [hardening.md](hardening.md#environment-variables)) (open, low). |
| T | The AUR package is updated from a tampered source | `ost` builds the release's own source archive of the tag (`ost-<version>-source.tar.gz`, in the attested `SHA256SUMS`), and `ost-bin` pins the AppImage's SHA-256. | `update-aur.sh` pins AUR's ed25519 host key (from the Arch wiki, with a written rotation procedure) and refuses any other key before anything is pushed; both packages' sums are checked against the release's `SHA256SUMS`, whose attestation must come from release.yml on that tag, and a source not in it fails the update (L-01, TASK-0482, TASK-0525; Q25 TASK-0572): fixed. |
| T | A release published from a commit that failed its tests, or a published release's files replaced | The release workflow runs CI (ci.yml, as a called workflow) on the tag's exact commit and attaches nothing unless every job passed; `tools/ci/release-gate.mjs` refuses to attach to a published release, and the bundled-source backfill only adds new files with their own checksum file. Every file has a build-provenance attestation. | Immutable releases and a tag ruleset for `v*` are repository settings for the maintainer ([openssf-best-practices.md](openssf-best-practices.md#repository-settings-for-the-maintainer)); tags are not signed (TASK-0525). |
| S | A fake OST build | — | Anyone can repackage OST. Only artifacts that pass `gh attestation verify` against `RandyNorthrup/ost` and its `release.yml` come from this project (accepted). |

## Residual risk register

Each confirmed item, its review ID and its status, re-checked against the
code on `65c74e6f` (2026-12-03, TASK-0528). Each fix task's own notes
record what it closed and how it was tested. What validates each kind of
input today is listed in [input-validation.md](input-validation.md).

| Review ID | Boundary | Severity | Status |
|---|---|---|---|
| H-05 (message text as rich text, notification markup) | TB2 | high | Fixed (TASK-0459: plain text everywhere, `textFormat` lint in CI, escaped notification body) |
| H-03.1, H-03.2 (recorder command URL, signalling links) | TB1, TB4 | high, low | Fixed (TASK-0460: `28:` bot endpoint at a Teams service address only; `is_service_link` before any token) |
| M-06.2 (`raw_inflate`), M-04, TWCC, STUN | TB4 | medium–low | Fixed (TASK-0454: inflate progress check and 256 KiB cap, SRTP replay window, constant-time tags, TWCC after authentication, STUN transaction match) |
| H-02, M-07.2, Trouter caps, session id at INFO | TB1, TB4 | medium–low | Fixed (TASK-0460: `ost/` paths from the network dropped, control only while granted, sharer-only control messages, no key bytes logged, 16 MiB gunzip cap, two-level unwrap) |
| H1a, H1b, H1c, H1d (UTF-8 and slice panics) | TB1, TB2 | high–low | Fixed (TASK-0456: `src/text.rs` `percent_decode`, `truncate_utf8`) |
| H-01, H-06, H-08, M-02.2/.3, media gate | TB3 | medium–low | Fixed (TASK-0462; config pages' `setSettings` in TASK-0477) |
| H-10, M-08.4, M-02.1, L-03 (sign-in, autostart, portal, `open_file`) | TB1, TB4, TB5 | low | Fixed (TASK-0464) |
| H-12, perf C-6 (shared token-safe HTTP client) | TB1 | low | Fixed (TASK-0458 shared clients; TASK-0500 SharePoint checks; TASK-0497: the calling code's last default clients, in the conversation-join, call and content-sharing signalling, the live roster and `teams-cli`'s call test) |
| Fuzzing of network and peer parsers | TB1, TB2, TB4 | — | Done (TASK-0466: 18 targets, weekly, [fuzzing.md](../fuzzing.md)) |
| H-04, C-03 (Rust side), M-06 `lang` | TB2 | medium | Fixed (TASK-0508: one allowlist HTML sanitizer, `src/html_safe.rs`; code-block languages allow-listed, TASK-0472) |
| M-01 (card image caps, SVG, `data:`, `thumbnail_allowed`) | TB2 | medium | Fixed (TASK-0500: 10 MB and 30 s, raster by magic bytes, SVG only from Microsoft, raster-only `data:`; TASK-0508: every preview thumbnail through `thumbnail_allowed`) |
| H-07, M-03 (auth window, cookies, CLI logout, VideoFilterHost, players, Loop clipboard) | TB3 | low | Fixed (TASK-0483) |
| C-01, H-09 (KWin grant, `/tmp` files) | TB5, TB6, TB7 | medium | Fixed (TASK-0482: no KWin grant; KWin script and call-test dumps in a 0700 runtime folder, created new; dumps only with `OST_CALL_DUMPS` in dev-hooks builds) |
| C-02 (headset helper uninstall) | TB5 | low | Fixed (TASK-0482: root-owned backup in `/var/lib/ost-hfp-calls`; state read, not sourced) |
| M-09 (file modes, restore token, `$TMPDIR` fallback) | TB4, TB6 | low | Fixed (TASK-0479) |
| M-05, H-11, clipedit (native media code) | TB4 | low | Fixed (TASK-0472: 1-bit formats refused, checked allocations and `yuv420_len`, clip recorder teardown; TASK-0474: `fit_cover` size check; TASK-0509: ASan, UBSan and Miri weekly) |
| M-08.1/.3, M-07.1/.3/.4/.5, L-02 | TB1, TB4, TB6 | low | Fixed (TASK-0500: HLS upstream https and public IPs only, 32 MiB cap; support bundle masked, header and compound-parameter redaction, log rotation) |
| L-01 (AUR host key and checksum, `persist-credentials`) | TB8 | low | Fixed (TASK-0482: pinned host key; ost-bin's sums checked against the attested SHA256SUMS; every checkout `persist-credentials: false`) |
| Overall H6.1a (outbox write race) | TB6 | medium | Fixed (TASK-0479) |
| Trouter session request to an unchecked `socketio` host; `http://` socket turned into `ws://` | TB1 | low | Fixed (TASK-0467: `token_hosts::ensure` on the session and registrar URLs; `secure_ws_url` opens only `wss://` at Microsoft) |
| `QTWEBENGINE_REMOTE_DEBUGGING` and `QTWEBENGINE_CHROMIUM_FLAGS` honoured | TB3 | low | Fixed in release builds (TASK-0483: `webengine_env`); test-harness builds keep both (accepted, see TB3) |
| Meeting attachment Preview opens any file type | TB2 | low | Fixed (TASK-0477: `link_gate::previewable_locally` allowlist) |
| OneDrive and SharePoint **Open in app** hands any file type to `xdg-open` | TB2 | low | Fixed (TASK-0528: the same allowlist; found while re-checking this register) |
| No explicit recording-consent prompt | TB4 | not rated | Fixed (TASK-0513: Teams' recording notice and `ExplicitRecordingConsent`) |
| No off switch for Better Together or the update check | TB4, TB1 | not rated | Fixed (TASK-0501: the admin policy turns both off) |
| Participant hides from the roster through its own endpoint metadata | TB4 | not rated | Fixed (TASK-0501: only `28:` bots can be hidden) |
| Images in HTML pasted into the compose box are loaded by Qt for display | TB2 (local) | low | Accepted: the user chose to paste it, and a browser shows pasted HTML the same way; nothing from another person reaches the box this way |
| No network-access filter for QML rich text (defence in depth) | TB2 | low | Accepted: remote HTML only reaches rich text through `html_safe` or `sanitize_core`, and the `textFormat` lint in CI keeps every other view plain |
| Third-party apps blocked by the tenant's app policy still run | TB3 | not rated | Open (the middle tier's enforcement isn't verified; the admin policy's app lists block apps locally, TASK-0501) |
