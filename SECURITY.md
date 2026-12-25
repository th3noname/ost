# Security policy

## Supported versions

| Version | Supported |
| --- | --- |
| 0.6.6 (the newest release) | Yes |
| 0.6.5 and older | No |

Security fixes go into the newest release only; older releases aren't
patched. Update to the newest
[release](https://github.com/RandyNorthrup/ost/releases/latest) before you
report a problem, and check that it still happens there.

**How long a release is supported.** OST has no long-term-support
branches. Each release is supported, with bug fixes and security fixes,
until the next release is published; from that day on it gets no more
security updates, and the fix ships only in the new release. Releases
come every few days to few weeks (see the
[releases page](https://github.com/RandyNorthrup/ost/releases)). A security
fix that can't wait for the next planned release gets a release of its
own. Help with using OST is in [SUPPORT.md](SUPPORT.md); bug reports go to
the [issue tracker](https://github.com/RandyNorthrup/ost/issues).

## Security documents

- [Threat model](docs/security/threat-model.md): OST's trust boundaries,
  threats, mitigations (cited in the code) and the risks that remain,
  with the status of every confirmed issue.
- [Assurance case](docs/security/assurance-case.md): why OST meets its
  security requirements: the trust boundaries, the secure design
  principles it applies and how it counters the common weaknesses (CWE
  Top 25).
- [Input validation](docs/security/input-validation.md): every kind of
  input OST takes from outside, the allowlist or limit that checks it, and
  its tests and fuzz targets.
- [Data flows](docs/security/data-flows.md): what personal data OST keeps
  on the device (where, with which file permissions, for how long) and what
  it sends where.
- [Hardening guide](docs/security/hardening.md): recommended settings for
  organizations deploying OST.
- [PRIVACY.md](PRIVACY.md): the same facts for users.
- [Cryptography inventory](docs/security/cryptography.md): every
  algorithm, protocol and key OST uses, who controls it (OST or
  Microsoft's service) and whether it is quantum-vulnerable, with the
  negotiated TLS groups measured per platform. The machine-readable copy
  is the CBOM ([cbom.cdx.json](docs/security/cbom.cdx.json), attached to
  each release).
- [Cryptographic agility policy](docs/security/crypto-agility.md): how
  algorithms are chosen, how OST follows Microsoft's post-quantum rollout,
  and how often it is reviewed.
- [Release signing](docs/security/release-signing.md): the post-quantum
  (ML-DSA-87) signature over each release's SHA512SUMS and CBOM.
- [Secrets and credentials](docs/security/secrets.md): which secrets the
  project uses to build and release OST, where they're stored, who can use
  them and how they're rotated.

OST is an independent open-source client, not a Microsoft product. It
holds no security certification and hasn't had a paid third-party audit;
Microsoft's certifications cover Microsoft's services, not OST.

## Reporting a vulnerability

Please report security problems privately, not in a public issue or
discussion. Use GitHub's private vulnerability reporting:

1. Open the repository's [Security tab](https://github.com/RandyNorthrup/ost/security).
2. Choose **Report a vulnerability**
   ([direct link](https://github.com/RandyNorthrup/ost/security/advisories/new)).
3. Describe the problem: the OST version (Settings ▸ About, or
   `ost-desktop --version`), your distribution, the steps to reproduce it, and
   what an attacker could do with it.

Only the maintainers can see the report. What happens next:

1. **Acknowledgement and triage.** We reply in the report, confirm whether
   we can reproduce it, and rate it by its impact on users (who can trigger
   it, what they gain, and what has to be true first), the same way as the
   ratings in the [threat model](docs/security/threat-model.md).
2. **Fix.** We work on the fix privately in the advisory (GitHub lets us
   use a temporary private fork for it), and ask you to check it if you
   can.
3. **Release and disclosure.** The fix ships in a new release. The advisory
   is published with it, with a CVE requested through GitHub when the
   issue warrants one, and the release notes' Security section names it.
   Please keep the details private until then; tell us if you plan to
   publish on a date of your own.

You're credited unless you'd rather not be. OST is maintained by a small
team; we aim to acknowledge every report within 14 days. If you hear
nothing in the report by then, it's fine to add a comment there.

Please don't put sign-in tokens, passwords, or other people's messages and
data in a report. If a log is needed, remove personal details first (OST's
logs don't hold tokens, but check anyway).

## How OST protects your account

- **Tokens go only where they belong.** A request carries a Teams, Skype,
  IC3 or Graph token only when its address is HTTPS and its host is one of
  the Microsoft services that token is for (an exact allowlist matched on
  whole host labels); the main API client doesn't follow redirects off
  those services. Card and preview pictures from other sites load without
  any credentials. The meeting recorder's command address, the
  call-controller links and Trouter's session request are checked the
  same way, and message text is shown as plain text. The
  [threat model](docs/security/threat-model.md#tb1-microsoft-services-over-tls)
  lists what is still open.
- **Token storage.** Tokens live in the system keyring (Secret Service).
  Without one OST keeps them in memory only; a file (0600, written
  atomically) is used only if you opt in (Settings ▸ Accounts and orgs ▸
  Stay signed in without a keyring, or `OST_NO_KEYRING=1`). Tokens an older
  OST wrote to the file move to the keyring once it works.
- **Embedded pages.** Camera, microphone, location and notifications go
  only to a hosted app's own pages (its declared valid domains) and only as
  its App permissions allow; any other origin is refused. Values OST puts
  into the pages it builds are serialized so they can't break out of their
  script. Each profile has its own web storage, and signing out of the
  desktop app clears it (`teams-cli logout` doesn't yet).
- **Logs and feedback.** Tokens, cookies and signed-address parameters are
  removed from every log line before it is written. Report a problem opens
  the issue form with only your text; logs are saved to a file you review
  and attach yourself.
- **No test hooks in releases.** A release build refuses the desktop test
  harness's launch flags before anything starts, and CI checks it. The
  harness's own code (the script runners that inject JavaScript, the
  timers that drive the scripted steps, the QtTest checks) is compiled
  only with the `test-harness` cargo feature, which release packages don't
  enable. The views keep small `…ForTest` helpers and checks of those flags,
  which nothing in a release build calls or sets. Release builds also
  ignore Qt's `QTWEBENGINE_REMOTE_DEBUGGING` and keep only a few GPU
  workarounds from `QTWEBENGINE_CHROMIUM_FLAGS` (`desktop/src/main.rs`
  `webengine_env`); the
  [hardening guide](docs/security/hardening.md#environment-variables) lists
  the variables a managed session shouldn't set.

## Verifying a download

Every file on a release (the AppImage, the tarball, the .deb, .rpm and
.flatpak packages, the SBOMs and `SHA256SUMS`) has a GitHub
build-provenance attestation, signed through Sigstore and recorded in its
public transparency log. It proves the file was built by this repository's
release workflow (`.github/workflows/release.yml`) on GitHub's hosted
runners from the tagged commit, and that it hasn't changed since. Check one
with the [GitHub CLI](https://cli.github.com/) (2.49 or newer):

```sh
gh attestation verify OST-0.6.6-x86_64.AppImage -R RandyNorthrup/ost
```

To also pin the workflow, the tag and the kind of attestation:

```sh
gh attestation verify OST-0.6.6-x86_64.AppImage -R RandyNorthrup/ost \
  --signer-workflow RandyNorthrup/ost/.github/workflows/release.yml \
  --source-ref refs/tags/v0.6.6 --deny-self-hosted-runners \
  --predicate-type https://slsa.dev/provenance/v1
```

`sha256sum -c SHA256SUMS --ignore-missing` in the download folder checks the
files against the checksums; on its own that only shows they weren't
damaged, so verify `SHA256SUMS` itself with `gh attestation verify` first:

```sh
gh attestation verify SHA256SUMS -R RandyNorthrup/ost \
  --signer-workflow RandyNorthrup/ost/.github/workflows/release.yml \
  --source-ref refs/tags/v0.6.6 --deny-self-hosted-runners
sha256sum -c SHA256SUMS --ignore-missing
```

The Ubuntu release files (the .debs, the AppImage and the tarball) are also
reproducible: rebuilding the tag with the same Ubuntu packages gives the
same bytes, so you can check a download against your own build rather than
trust the runner that made it.
[docs/security/reproducible-builds.md](docs/security/reproducible-builds.md)
says how; CI rebuilds them twice and compares every week.

From 0.5.0 on, each release also carries its signed attestations as
`ost-<version>.intoto.jsonl` (one Sigstore bundle per line: the build
provenance and the three SBOM attestations), so a machine without network
access to GitHub's attestation API can verify against it:

```sh
gh attestation verify OST-0.6.6-x86_64.AppImage -R RandyNorthrup/ost \
  --bundle ost-0.6.6.intoto.jsonl \
  --signer-workflow RandyNorthrup/ost/.github/workflows/release.yml \
  --source-ref refs/tags/v0.6.6
```

For an older release, download the attestations once with
`gh attestation download <file> -R RandyNorthrup/ost` (it saves a
`<digest>.jsonl` bundle) and pass that file to `--bundle`. Organizations
that mirror releases internally should verify each file before publishing
it (see the [hardening guide](docs/security/hardening.md#updates)).

From 0.5.0 on, `SHA512SUMS` sits beside `SHA256SUMS`, and `SHA512SUMS`
and the CBOM carry a post-quantum ML-DSA-87 signature
(`SHA512SUMS.mldsa87.sig`) by OST's release key, whose SHA-256
fingerprint is
`dec8d6e10c462bd18e7ad2dc7c0d0c4dd1fc56a41af4c9d377ff8a5b9aa36088`
([release signing](docs/security/release-signing.md)). The Sigstore
attestations use ECDSA P-256, which a quantum computer could forge; the
ML-DSA-87 signature can't be. With OpenSSL 3.5 or later:

```sh
sh tools/verify-release.sh <download folder> [<file> ...]
```

It checks every file in the folder (or only the files named) and fails on
a file `SHA512SUMS` doesn't list.

The packages themselves aren't GPG-signed, and there is no signed apt, dnf
or Flatpak repository yet; the attestation and the ML-DSA-87 signature are
the signatures to check.
Releases before 0.3.0 have checksums only.

## Build provenance (SLSA)

The build-provenance attestations are [SLSA](https://slsa.dev/spec/v1.0/)
v1.0 provenance (`predicateType` `https://slsa.dev/provenance/v1`), made by
[`actions/attest-build-provenance`](https://github.com/actions/attest-build-provenance)
in the release workflow's `release` job. Their `buildDefinition` names the
workflow file, the repository, the tag and its commit, and the event that
started the run; `runDetails` names the run (its log is public on the
Actions tab). To read one:

```sh
gh attestation verify OST-0.6.6-x86_64.AppImage -R RandyNorthrup/ost --format json \
  | jq '.[0].verificationResult.statement.predicate'
```

What that amounts to, against the
[SLSA v1.0 build track](https://slsa.dev/spec/v1.0/levels):

| Level | Requirement | OST |
| --- | --- | --- |
| Build L1 | Provenance exists, describing how the package was built | Yes: every released file has it |
| Build L2 | Hosted build platform; provenance signed by it | Yes: GitHub-hosted runners only (`--deny-self-hosted-runners` checks it); signed with a short-lived Sigstore certificate bound to the workflow's OIDC identity, logged in Rekor |
| Build L3 | Hardened builds: the provenance can't be forged by the build's own steps; runs isolated from each other | **Not yet.** The attestation step runs in the same workflow (and job) as steps the repository controls, so a compromised workflow could attest a file it didn't build. Caches are keyed by `Cargo.lock` and checked by cargo's checksums, but not isolated per run. |

So OST's releases are **SLSA Build Level 2**. Reaching Level 3 needs the
build and the signing moved into a reusable workflow that the release
workflow calls (GitHub's documented path to L3 for artifact attestations),
verified with `--signer-workflow` pointing at that reusable workflow, and no
caches shared between runs. Until then, check `--signer-workflow`,
`--source-ref` and `--deny-self-hosted-runners` as shown above.

## Software bill of materials

Each release (from 0.5.0 on) has three [CycloneDX](https://cyclonedx.org/)
1.6 SBOMs, listed in `SHA256SUMS` and attested like every other file:

- `ost-desktop-<version>.cdx.json`: every crate compiled into the desktop
  app (the engine and video effects included), with its version, licence,
  Package URL and the crates.io SHA-256 from `Cargo.lock`
  ([cargo-cyclonedx](https://github.com/CycloneDX/cyclonedx-rust-cargo)).
- `teams-cli-<version>.cdx.json`: the same for the terminal client.
- `ost-<version>-bundled-libraries.cdx.json`: the Ubuntu 26.04 packages
  (Qt and what it needs, and OpenSSL 3 for systems without it, below) the
  AppImage and the tarball bundle, at
  their exact versions with their source packages (`pkg:deb` Package URLs),
  and the AppImage runtime's components. The .deb, .rpm and Flatpak
  packages use the distribution's or Flathub's own libraries instead, which
  those publish.

OpenSSL comes from the system wherever it has OpenSSL 3, with the
system's fixes and configuration. Since 0.6.3 the AppImage and the
tarball also carry Ubuntu 26.04's OpenSSL 3 (libssl3t64, its
`libssl.so.3` and `libcrypto.so.3` only, in `usr/lib/openssl3`), which
AppRun uses only on a system that has no OpenSSL 3 of its own, such as a
fresh Fedora 45 or Ubuntu 26.10 (OpenSSL 4 by default); it says so in
one line on stderr. That copy is the version each release was built
with, listed in the bundled-libraries SBOM and covered by the VEX, so
its security fixes come with OST's updates, not the system's. To use the
system's instead, install its OpenSSL 3 package (`openssl3-libs` on
Fedora, `libssl3t64` on Ubuntu).

Each package also has SBOM attestations (`predicateType`
`https://cyclonedx.org/bom`) that bind it to the SBOMs of what it contains,
so a scanner can trust which SBOM describes which file:

```sh
gh attestation verify OST-0.6.6-x86_64.AppImage -R RandyNorthrup/ost \
  --predicate-type https://cyclonedx.org/bom \
  --signer-workflow RandyNorthrup/ost/.github/workflows/release.yml \
  --source-ref refs/tags/v0.6.6
```

Feed the SBOMs to a scanner such as `grype sbom:ost-desktop-0.6.6.cdx.json`
or `osv-scanner --sbom ost-desktop-0.6.6.cdx.json` to check a release you
run against today's advisories.

## Vulnerability exploitability (VEX)

Releases after 0.5.0 also carry `ost-<version>.openvex.json`, an
[OpenVEX](https://openvex.dev/) document that says, for each known
vulnerability in a library the AppImage or the tarball
bundles (and in the Flatpak's QtWebEngine), whether it affects OST:
`affected` with what we're doing about it, `not_affected` with the reason
(for example, the code isn't built or OST never runs it), `fixed` or
`under_investigation`. Scanners that read OpenVEX can use it to filter
their findings, e.g. `grype sbom:ost-0.6.6-bundled-libraries.cdx.json
--vex ost-0.6.6.openvex.json`. How it is made and kept current:
[docs/security/vex](docs/security/vex/README.md).

## Embedded web content

OST shows Microsoft's web pages (sign-in, apps and tabs, Loop, Whiteboard)
and PDF previews in QtWebEngine, which is Chromium. How current its
Chromium security fixes are depends on the package (each release's notes
say it for that release; the levels are from
[wiki.qt.io/QtWebEngine/ChromiumVersions](https://wiki.qt.io/QtWebEngine/ChromiumVersions)):

| Package | QtWebEngine | Chromium security fixes up to |
|---|---|---|
| AppImage, tarball | OST's build of Qt's QtWebEngine source release (6.140.1) with proprietary codecs (H.264, AAC) and OST's patches, against The Qt Company's own Qt release, bundled (`desktop/packaging/fetch-qt.sh` pins its SHA-256; its recipe, inputs and source are in [RandyNorthrup/ost-deps](https://github.com/RandyNorthrup/ost-deps)) | Qt's level for that release (158.0.8127.89 for 6.140.1) |
| Flatpak | Flathub's `io.qt.qtwebengine.BaseApp` for the KDE runtime the Flatpak uses (6.11, at 6.11.3 plus Flathub's backports on 2026-12-10), taken at build time | 155.0.8059.85 for 6.11.3, plus the CVE fixes Flathub backports. Not yet the fix for CVE-2026-125350 (a flaw in XML handling that Google reported as exploited in the wild, fixed in Chromium 157.0.8103.50): it is [proposed to Flathub](https://github.com/flathub/io.qt.qtwebengine.BaseApp/pull/413), and the Flatpak is rebuilt once Flathub publishes it. Use the AppImage meanwhile. |
| .deb, .rpm | The distribution's own QtWebEngine package | Whatever the distribution ships and updates. Ubuntu 26.04 doesn't update `qt6-webengine` (6.10.2: 144.0.7559.96); Debian testing, Ubuntu 26.10, Fedora and openSUSE Tumbleweed move to Qt's newer releases on their own schedules. OST can't change it: install your distribution's updates, or use the AppImage for a current Chromium. |

Where this table says to use the AppImage: on Fedora 45 and Ubuntu 26.10,
which moved to OpenSSL 4, the AppImage and tarball use their own copy of
OpenSSL 3 when the system has none (since 0.6.3; 0.6.2 needed
`openssl3-libs` or `libssl3t64` installed first).

A daily check (`tools/ci/upstream-releases.sh`, in the Advisories workflow)
fails when Qt publishes a newer Qt or QtWebEngine release than the AppImage
bundles, or when Flathub publishes a newer BaseApp branch (6.12) than the
Flatpak uses, so each moves as soon as it can; the same check covers the
AppImage's FFmpeg. A new QtWebEngine release for the AppImage is a new
build of OST's QtWebEngine (`desktop/packaging/qtwebengine/build-qtwebengine.sh`),
published on ost-deps and pinned in `fetch-qt.sh`.

## How the releases are built

- Each package is built in a container of the distribution it is for, from
  that distribution's signed package repositories, on GitHub-hosted runners.
- The workflows' GitHub Actions are pinned to full commit SHAs (with the
  version in a comment), the Flatpak builder image to its digest. Every
  workflow starts with read-only token permissions; a job that writes (the
  release upload, the attestations, the code scanning upload) asks for that
  permission itself. No workflow runs on `pull_request_target` or puts
  untrusted input (titles, branch names, inputs) into a script except
  through environment variables. Checkouts don't keep the token
  (`persist-credentials: false`).
- Every tool the build downloads is pinned to an exact version and checked
  against its SHA-256 before it runs: linuxdeploy, appimagetool and the
  AppImage runtime; linuxdeploy-plugin-qt is built from an exact commit
  (`desktop/packaging/build-appimage.sh`); `flatpak-cargo-generator.py` is
  fetched at an exact commit (`desktop/packaging/flatpak/cargo-sources.sh`),
  and its Python dependencies are installed with
  `pip --require-hashes` from
  `desktop/packaging/flatpak/cargo-generator-requirements.txt`; cargo-deny,
  cargo-audit, cargo-about, cargo-cyclonedx and rustup-init likewise. The
  Flatpak runtimes come from Flathub, checked against Flathub's signing key,
  whose hash the workflow pins.
- Every crate comes from crates.io at the version and checksum in
  `Cargo.lock` (`--locked`), except three kept in the tree under
  `vendor/` (zbus 6 ports of ksni and zbus-secret-service-keyring-store,
  and qt-build-utils with its QML compile step changed, each a copy of a
  fixed upstream version; see `Cargo.toml`); `cargo deny` refuses any
  other source.
- [OpenSSF Scorecard](https://scorecard.dev/viewer/?uri=github.com/RandyNorthrup/ost)
  checks these practices every week and on every push to `main`
  (`.github/workflows/scorecard.yml`); its findings are in the repository's
  code scanning alerts. CodeQL scans the Rust, C++, JavaScript, Python and
  workflow code, and the parsers of network input are fuzzed every week
  and on every release's commit before it's published
  ([docs/fuzzing.md](docs/fuzzing.md)).
- Release tags are signed with the maintainer's SSH key, and the release
  workflow refuses a tag that isn't signed by a key in
  `.github/release-tag-signers` on `main`
  ([release signing](docs/security/release-signing.md#signed-tags)).
- [docs/security/openssf-best-practices.md](docs/security/openssf-best-practices.md)
  maps the OpenSSF Best Practices criteria to where the project meets them.

## Dependency policy

- **What's allowed.** Crates only from crates.io, under the permissive
  licences `deny.toml` allows (with its per-crate exceptions), no git or
  other registries, no wildcard versions. The Loop host's bundled
  JavaScript (`desktop/vendor/fluid-loader`) is locked with integrity hashes
  in its `package-lock.json`.
- **Checked on every change.** CI's **Dependency audit** job
  (`tools/ci/dependency-audit.sh`) runs `cargo deny` (advisories, licences,
  sources, bans), `cargo audit` and, for the Loop host's bundled npm
  packages, `npm audit` on every push and pull request, and fails
  with a message saying what failed and how to fix it. It's one of the
  checks a pull request must pass before it merges.
- **Checked every day.** The **Advisories** workflow runs the same check on
  `main` every day against the newest RustSec database, so a new advisory
  for a crate OST already ships fails a run (and notifies the maintainers)
  without waiting for the next change. GitHub's Dependabot alerts cover the
  same crates, the npm packages, the Python tools and the Actions from the
  GitHub Advisory Database.
- **Updates.** Dependabot proposes version updates once a week (cargo,
  GitHub Actions, npm; monthly for the fuzz targets and the Flatpak
  generator's Python tools), grouped into one pull request per ecosystem
  for minor and patch updates, and only for releases at least 7 days old.
  Security updates open as soon as an advisory is published. Every update
  goes through the same CI as any other change (`.github/dependabot.yml`).
- **When an advisory affects OST.** A vulnerability in a crate OST uses is
  fixed by updating the crate (or the crate that pulls it in) or replacing
  it, and released as soon as possible; the release notes' Security section
  names the advisory. If no fixed version exists yet, the advisory may be
  accepted only with its reason and a review date at most three months out,
  in both `deny.toml` and `.cargo/audit.toml`; the audit fails again on
  that date until someone looks at it again. Accepted advisories today are
  "unmaintained" notices, not vulnerabilities (`deny.toml` lists them).
- **Vulnerabilities reported to OST** follow
  [Reporting a vulnerability](#reporting-a-vulnerability). The aim is to
  fix every known vulnerability of medium or higher severity within 60
  days of it becoming public.

## Remediation thresholds

How quickly findings from the automated checks must be dealt with. The
severity is the one the tool or advisory gives (CVSS for advisories,
CodeQL's `security-severity` for code scanning).

### Dependencies (software composition analysis)

The tools are CI's **Dependency audit** job (on every push and pull
request, and every day on `main`), which checks everything that ships:
`cargo deny` and `cargo audit` for every crate in `Cargo.lock`, and
`npm audit` for the npm packages in the Loop host's bundle
(`desktop/vendor/fluid-loader`). GitHub's Dependabot alerts cover the
same, plus what never ships: the linters' npm and Python packages, the fuzz
targets' crates and the Actions.

| Finding | Threshold |
|---|---|
| A vulnerability advisory (any severity) in a dependency that ships (a crate in `Cargo.lock`, or an npm package in the Loop host's bundle), found on a pull request | The pull request doesn't merge until it's fixed: the Dependency audit job fails on any advisory |
| A new advisory for a dependency already on `main` | Critical or high: fixed and released within 14 days. Medium: within 60 days. Low: in the next release |
| A licence `deny.toml` doesn't allow, an unknown source, or a yanked crate | Fails the Dependency audit job; fixed before the pull request merges |
| An advisory that has no fixed version, or doesn't affect OST | May be accepted only as [Dependency policy](#dependency-policy) says: its reason and a review date at most three months out, in `deny.toml` and `.cargo/audit.toml` |

**Before a release.** The release workflow runs the whole CI, the
Dependency audit included, on the exact commit being released, and
publishes nothing if any of it fails. So no release ships a crate or npm
package with a known advisory, or a crate with a licence violation, that
hasn't been accepted as above. Dependabot alerts for what doesn't ship
follow the thresholds for dependencies already on `main`.

### Code (static application security testing)

The tools are CodeQL (Rust, C++, JavaScript and TypeScript, Python and the
workflows; on every pull request and push to `main`), Clippy with warnings
as errors, and the linters in [CONTRIBUTING.md](CONTRIBUTING.md#code-style).

| Finding | Threshold |
|---|---|
| A new CodeQL alert on a pull request (any severity) | Fixed before the pull request merges, or dismissed by the maintainer with a written reason (a false positive, or code that can't be reached by untrusted input); see [Code review](CONTRIBUTING.md#code-review). The branch rules on `main` require CodeQL's code scanning results, so a pull request with an open new security alert can't merge |
| A Clippy warning or linter finding | Fails CI; fixed before merging, or allowed for that one finding with its reason in the code |
| An alert found on `main` (a new query, or a finding missed earlier) | Critical or high: fixed within 14 days. Medium: within 60 days. Low or note: within 90 days or dismissed with a reason |

Only the maintainer dismisses an alert, and every dismissal carries its
reason in the alert. A finding that turns out to be a vulnerability in a
release is handled as a reported one: fixed, released, and published as a
security advisory.

## Data, tokens and system changes

[PRIVACY.md](PRIVACY.md) lists what OST stores and where, where the sign-in
tokens live, which hosts it talks to, what the log keeps and masks, the
Flatpak's permissions, and the optional system changes of the Bluetooth
headset call setup.

- **Sign-out** in the desktop app deletes the account's tokens and its web
  profile (cookies, local storage, IndexedDB, cache and service workers of
  the sign-in page and every embedded Microsoft 365 app); other signed-in
  accounts keep theirs, since each account has its own web profile.
  `teams-cli logout` deletes the tokens but not yet the web profile. Caches,
  drafts and the log stay until you delete them
  ([data flows](docs/security/data-flows.md#retention-and-deletion)).
- **Release builds have no test hooks.** The desktop test harness (launch
  flags that drive the app, take screenshots or run JavaScript, and the
  engine's traffic-dump variables) is compiled only with the `test-harness`
  cargo feature, which CI's test jobs and development builds turn on and
  no package does. A release build refuses those flags before anything
  starts, and the harness's script runners, the timers that drive its runs
  (`HarnessTimers.qml`) and its QtTest checks aren't in its QML at all; CI
  checks both on every pull request. What stays in every build is small:
  the views' `…ForTest` helpers and checks of the (refused) flags.
- **Logs never hold credentials**, and the log file doesn't hold names,
  addresses, phone numbers or message text either: JSON fields are
  redacted by name (any `…token`, `…secret`, `…password`, `Authorization`,
  `sig`…), and patterns catch the rest (headers, JWTs, refresh tokens,
  signed addresses, meeting passcodes, sharing links). Trouter's session
  id isn't written to the log file (debug output in a terminal showed it
  until TASK-0565).
- **The Flatpak** has no access to the Secret Service, your home folder
  (except Downloads) or devices other than the GPU and sound (cameras come
  through the camera portal); the sign-in is sealed
  with a secret from the Secret portal.
- **The Bluetooth headset call setup** (`install-hfp-calls.sh`) is never
  run by a package or by OST. It lists every system change first, asks
  before making any, asks separately before touching ModemManager, and
  undoes all of it with `--uninstall` (PRIVACY.md also has the steps by
  hand).

## Scope

This policy covers OST's own code: the desktop app (`ost-desktop`), the
terminal client (`teams-cli`), the engine, and the packages published on
this repository's releases page. Vulnerabilities in Microsoft Teams or
Microsoft 365 services go to Microsoft through the
[Microsoft Security Response Center](https://msrc.microsoft.com/report).
Problems in a distribution's Qt, OpenSSL or other system libraries go to
that project or distribution.

## Acknowledgements

Thank you to the people who reported security problems and helped fix them:

- **[Serph91P](https://github.com/Serph91P)** reported that links in message
  cards could open any URI scheme
  ([#34](https://github.com/RandyNorthrup/ost/issues/34)), then hardened local
  file opening and the live event key token
  ([#45](https://github.com/RandyNorthrup/ost/pull/45)). They also reported
  that the TeamsJS app host answered token and context calls from any https
  page in an app's frame
  ([#35](https://github.com/RandyNorthrup/ost/issues/35), fixed in
  [#59](https://github.com/RandyNorthrup/ost/pull/59)). Their private
  reports also led to hardening of the token-file opt-in
  (`OST_NO_KEYRING`), log file permissions, sign-out cleanup of web
  storage, release publishing (CI on the exact commit, no replaced release
  files) and the AUR publisher's pinned host key.
