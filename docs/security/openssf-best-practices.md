# OpenSSF Best Practices and Scorecard

Where OST stands against the [OpenSSF Best Practices badge](https://www.bestpractices.dev/)
criteria at the **passing**, **silver** and **gold** levels, and what
[OpenSSF Scorecard](https://scorecard.dev/) reports. The badge is a
self-certification: the maintainer answers each criterion on
bestpractices.dev, and this page is the evidence to answer it with. It was
checked against the criteria in
[criteria.yml](https://github.com/coreinfrastructure/best-practices-badge/blob/main/criteria/criteria.yml)
(as of 2026-12-03; the Baseline controls as of 2026-12-08); the form's levels are as it read on 2026-12-22.

**Status:** OST is project
[17461](https://www.bestpractices.dev/projects/17461) on bestpractices.dev
and has the **passing** badge (2026-12-03). **Silver** stops at 98%: its
one unmet MUST is `crypto_weaknesses`, because Teams' media relays require
MD5 for TURN authentication ([below](#security-and-analysis)). The badge
team answered [ossf/best-practices-badge#3181](https://github.com/ossf/best-practices-badge/issues/3181):
under today's text Unmet is right, but not what they meant; [PR 3192](https://github.com/ossf/best-practices-badge/pull/3192) gives
`crypto_weaknesses` the interoperable-protocol exception `crypto_working`
has, and they don't count HMAC-SHA1 as a known serious weakness. Agreed in
principle, waiting for [PR 3192](https://github.com/ossf/best-practices-badge/pull/3192): the answer stays Unmet until it is merged and
live. The risks and mitigations its new text asks for are in
[cryptography.md, "MD5 in TURN and HMAC-SHA1 in STUN"](cryptography.md#md5-in-turn-and-hmac-sha1-in-stun-risks-and-what-limits-them).
**Gold** stands at 74% on the form (2026-12-22). Of its 6 unmet MUSTs:
- **2 can't be met by a one-person project**, and stay **No**: a second
  maintainer (`bus_factor`) and review by a person other than the author on
  half of the changes (`two_person_review`). Automated reviews aren't
  people, so they aren't stretched to count.
- **1 hasn't been done yet**: `security_review`. No human security review
  has been done; the December 2026 review was by an AI tool, which doesn't
  count. The criterion allows the project's own members to do it.
- **1 waits on the badge team**: `achieve_silver`, through
  `crypto_weaknesses`: agreed in principle, waiting for PR 3192 (above).
- **2 are work in progress**: 90% of lines (`test_statement_coverage90`, at
  89.04%) and 80% of branches (`test_branch_coverage80`, at 78.06%), TASK-0657.

Every other gold criterion is answered with its evidence. The
[OpenSSF Baseline](#openssf-baseline) controls are answered as well: level
1 and level 2 are at 100% on the form (2026-12-22).
[What's missing](#whats-missing-for-silver-and-gold) lists each gap and who
can close it. A few criteria are statements about the
maintainers themselves (secure-design knowledge, response times, 2FA),
marked **maintainer confirms** below.

Links are to `main`; "the form" means the bestpractices.dev questionnaire.

## Passing

### Basics

| Criterion | Level | Met | Evidence |
|---|---|---|---|
| `description_good`: what the software does | MUST | Yes | [README.md](../../README.md), first paragraph ("a native Linux clone of the Microsoft Teams desktop app") |
| `interact`: how to get it, give feedback, contribute | MUST | Yes | README ("Install", "Contributing"); [releases](https://github.com/RandyNorthrup/ost/releases); [issues](https://github.com/RandyNorthrup/ost/issues) |
| `contribution`: contribution process | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/CONTRIBUTING.md |
| `contribution_requirements`: requirements for acceptable contributions | SHOULD | Yes | [CONTRIBUTING.md](../../CONTRIBUTING.md) "Code style", "Test", "Pull requests" (fmt, clippy `-D warnings`, tests, dependency policy) |
| `floss_license` | MUST | Yes | MIT ([LICENSE](../../LICENSE)) |
| `floss_license_osi` | SUGGESTED | Yes | MIT is OSI-approved |
| `license_location`: licence in a standard place | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/LICENSE |
| `documentation_basics` | MUST | Yes | README, [docs/desktop.md](../desktop.md) (build, run, harness), the [wiki](https://github.com/RandyNorthrup/ost/wiki) (installation, building, usage) |
| `documentation_interface`: the external interface | MUST | Yes | `teams-cli --help` and its subcommands' help; [docs/desktop.md](../desktop.md) (launch options, environment variables); [hardening guide](hardening.md#environment-variables) |
| `sites_https` | MUST | Yes | Everything is on github.com (repository, releases, wiki, discussions), HTTPS only |
| `discussion`: searchable, URL-addressable discussion | MUST | Yes | [Issues](https://github.com/RandyNorthrup/ost/issues), [Discussions](https://github.com/RandyNorthrup/ost/discussions) |
| `english` | SHOULD | Yes | Documentation and issues in English |
| `maintained` | MUST | Yes | Commits and releases every week (0.4.0–0.6.6 in November–December 2026) |

### Change control

| Criterion | Level | Met | Evidence |
|---|---|---|---|
| `repo_public` | MUST | Yes | https://github.com/RandyNorthrup/ost |
| `repo_track`: who changed what, when | MUST | Yes | Git history; every change through a pull request |
| `repo_interim`: interim versions, not only releases | MUST | Yes | `main` and the pull request branches are public |
| `repo_distributed` | SUGGESTED | Yes | Git |
| `version_unique` | MUST | Yes | Every release has its own version (`Cargo.toml`; the release workflow refuses a tag that doesn't match it) |
| `version_semver` | SUGGESTED | Yes | [CHANGELOG.md](../../CHANGELOG.md) states Semantic Versioning |
| `version_tags` | SUGGESTED | Yes | `vX.Y.Z` tags; each release is built from its tag |
| `release_notes` | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/CHANGELOG.md (Keep a Changelog) and each [release page](https://github.com/RandyNorthrup/ost/releases) |
| `release_notes_vulns`: fixed public vulnerabilities named | MUST | Yes | CHANGELOG's "Security" section per release (0.5.0, 0.4.2, 0.4.1); SECURITY.md "Reporting a vulnerability" step 3 (advisory and CVE named in the release notes). No release so far fixed a vulnerability that had a CVE. |

### Reporting

| Criterion | Level | Met | Evidence |
|---|---|---|---|
| `report_process`: how to report bugs | MUST | Yes | https://github.com/RandyNorthrup/ost/issues/new/choose (the "Report a problem" form); CONTRIBUTING "Where to ask"; in the app, Settings and more ▸ Feedback ▸ Report a problem |
| `report_tracker` | SHOULD | Yes | GitHub Issues |
| `report_responses`: most bug reports in the last 2–12 months acknowledged | MUST | Yes, **maintainer confirms** | e.g. [#34](https://github.com/RandyNorthrup/ost/issues/34), [#35](https://github.com/RandyNorthrup/ost/issues/35), [#1](https://github.com/RandyNorthrup/ost/issues/1) were answered |
| `enhancement_responses` | SHOULD | Yes, **maintainer confirms** | Ideas in [Discussions](https://github.com/RandyNorthrup/ost/discussions/categories/ideas) and issues are answered |
| `report_archive`: public archive of reports | MUST | Yes | https://github.com/RandyNorthrup/ost/issues?q=is%3Aissue |
| `vulnerability_report_process` | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/SECURITY.md#reporting-a-vulnerability |
| `vulnerability_report_private` | MUST | Yes | GitHub private vulnerability reporting is on: https://github.com/RandyNorthrup/ost/security/advisories/new |
| `vulnerability_report_response`: initial response within 14 days | MUST | Yes, **maintainer confirms** | SECURITY.md commits to acknowledging within 14 days. The security reports so far all arrived on 2026-11-26 and 27 (#34 and #35 were answered the same week); every private advisory needs a first reply in the advisory within 14 days of being opened |

### Quality

| Criterion | Level | Met | Evidence |
|---|---|---|---|
| `build`: a working build system | MUST | Yes | Cargo (`cargo build -p ost-desktop`, `cargo build --bin teams-cli`); [docs/desktop.md](../desktop.md#build); packages: `desktop/packaging/build-*.sh` |
| `build_common_tools` | SUGGESTED | Yes | Cargo, CMake (Qt), `just` |
| `build_floss_tools` | SHOULD | Yes | Rust, Qt, GCC/Clang, CMake: all FLOSS |
| `test`: an automated test suite, documented | MUST | Yes | `cargo test` (engine, desktop backend, video effects), `node --test desktop/tests/*.test.mjs`; [CONTRIBUTING.md "Test"](../../CONTRIBUTING.md#test) |
| `test_invocation`: the standard way | SHOULD | Yes | `cargo test`, `node --test` |
| `test_most`: most of the code | SUGGESTED | Partly | The Rust code mostly is: the unit tests cover 89.04% of the lines of app code that can run in CI and 73.93% of all of its app code; the tests themselves aren't counted (cargo-llvm-cov, the Coverage workflow, 2026-12-22, main 38f7350fc, Coverage run 50943343108; [coverage.md](../testing/coverage.md)). The QML interface (about 172k lines) is not yet measured: FLOSS QML coverage tools exist ([qoverage](https://github.com/SanderVocke/qoverage)) but are immature, and a qoverage trial found them unable to measure OST's QML ([coverage.md](../testing/coverage.md#qml)). Until then QML is checked with the test harness, much of it by hand rather than in CI, and its JavaScript modules by Node tests. So the code as a whole isn't mostly covered by automated tests yet |
| `test_continuous_integration` | SUGGESTED | Yes | [.github/workflows/ci.yml](../../.github/workflows/ci.yml): every push and pull request |
| `test_policy`: tests added with new functionality | MUST | Yes | [CONTRIBUTING.md "Test"](../../CONTRIBUTING.md#test): "Tests come with the change" |
| `tests_are_added`: evidence the policy is followed | MUST | Yes | Changes land with their tests, e.g. TASK-0462 (12b79502: app host hardening, `desktop/tests/media_gate.test.mjs`), TASK-0483 (e451434a), TASK-0470 (420a5663); `git log --diff-filter=A -- desktop/tests` lists more, and the Rust tests sit in each module's `#[cfg(test)]` |
| `tests_documented_added`: the policy is in the contribution instructions | SUGGESTED | Yes | CONTRIBUTING.md "Test" and "Pull requests" |
| `warnings`: compiler warnings or a linter enabled | MUST | Yes | `cargo clippy --workspace --all-targets -- -D warnings` in CI (ci.yml "Clippy"), with the desktop test harness linted too |
| `warnings_fixed` | MUST | Yes | CI fails on any warning, so none are merged |
| `warnings_strict`: maximally strict where practical | SUGGESTED | Yes | Warnings are errors in CI; `clippy.toml` documents its one relaxed threshold |

### Security

| Criterion | Level | Met | Evidence |
|---|---|---|---|
| `know_secure_design` | MUST | Yes, **maintainer confirms** | The design documents applied in the code: [threat model](threat-model.md) (STRIDE per trust boundary), [data flows](data-flows.md), [hardening guide](hardening.md); least privilege (Flatpak permissions, token host allowlists), fail-safe defaults (release builds refuse test hooks) |
| `know_common_errors` | MUST | Yes, **maintainer confirms** | Mitigations for the common classes are in the threat model: injection into embedded pages (serialized values), URI-scheme links (#34), origin checks (#35), path traversal, log redaction of credentials, untrusted HTML sanitized |
| `crypto_published`: only published algorithms and protocols | MUST | Yes | TLS (system OpenSSL through `native-tls`), DTLS-SRTP and SRTP (RFC 5764/3711: AES-CM, HMAC-SHA1), STUN/TURN message integrity (RFC 5389/5766), OAuth 2.0 with PKCE for sign-in, ML-DSA-87 (FIPS 204) for release signatures; no home-grown cryptography. Every use is inventoried in [cryptography.md](cryptography.md) and the CBOM ([cbom.cdx.json](cbom.cdx.json)); [crypto-agility.md](crypto-agility.md) is the policy for choosing and replacing algorithms |
| `crypto_call`: call dedicated crypto libraries | SHOULD | Yes | OpenSSL for TLS; RustCrypto's `aes`, `ctr`, `hmac`, `sha1`, `sha2`, `md-5` crates for SRTP and STUN/TURN; the keyring through the Secret Service |
| `crypto_floss` | MUST | Yes | OpenSSL (Apache-2.0), RustCrypto (MIT/Apache-2.0) |
| `crypto_keylength`: NIST minimum key lengths by default | MUST | Yes | TLS keys and suites from the system OpenSSL's defaults (which meet NIST 2030 minimums; Microsoft's endpoints pick P-384/P-521 and AES-256-GCM); call media uses AEAD_AES_256_GCM SRTP with ECDSA P-384 DTLS certificates and P-384 ECDHE, as Teams accepts, with AES-128-CM only for a peer without it; release signatures are ML-DSA-87 ([cryptography.md](cryptography.md)) |
| `crypto_working`: no broken algorithms by default | MUST | Yes | MD5 and HMAC-SHA1 appear only where the protocol requires them: TURN's long-term credential key (RFC 5766: MD5 of user, realm and password, a key derivation, not a signature) and STUN/SRTP message authentication (HMAC-SHA1, still unbroken as a MAC). Neither is used for anything else. |
| `crypto_weaknesses`: no algorithms with known serious weaknesses | SHOULD | Partly | As in [silver](#security-and-analysis): MD5 (TURN's credential key) and HMAC-SHA1 (STUN) are required by the protocols Microsoft's media servers use; OST can't choose others. Agreed in principle, waiting for [PR 3192](https://github.com/ossf/best-practices-badge/pull/3192) (the interoperable-protocol exception, from [ossf/best-practices-badge#3181](https://github.com/ossf/best-practices-badge/issues/3181)); risks and mitigations in [cryptography.md, "MD5 in TURN and HMAC-SHA1 in STUN"](cryptography.md#md5-in-turn-and-hmac-sha1-in-stun-risks-and-what-limits-them) |
| `crypto_pfs`: perfect forward secrecy for key agreement | SHOULD | Partly | TLS 1.2/1.3 with ECDHE for every service connection, offering the post-quantum hybrid X25519MLKEM768 first ([cryptography.md](cryptography.md#measured-tls-key-exchange)); WebRTC call media with DTLS-SRTP (ECDHE). Media keyed by SDES (Teams' desktop dialect) carries its keys in the TLS-protected signalling, which has no forward secrecy of its own. |
| `crypto_password_storage` | MUST | N/A | OST never stores user passwords: sign-in is OAuth 2.0 in Microsoft's page; only tokens are kept, in the system keyring (SECURITY.md "Token storage") |
| `crypto_random`: a cryptographically secure RNG for keys and nonces | MUST | Yes | `getrandom` (the OS CSPRNG) for SRTP keys, SDP crypto keys and other secrets (`src/calling/srtp.rs`, `src/calling/sdp.rs`) |
| `delivery_mitm`: delivery resists MITM | MUST | Yes | Releases from GitHub over HTTPS, with Sigstore-signed build-provenance attestations (SECURITY.md "Verifying a download") |
| `delivery_unsigned`: no hashes over HTTP | MUST | Yes | `SHA256SUMS` is served over HTTPS and is itself attested |
| `vulnerabilities_fixed_60_days` | MUST | Yes | No open Dependabot or code scanning alert (2026-12-03). The open findings in the threat model's [risk register](threat-model.md#residual-risk-register) became public on 2026-12-03 (#166); see the note below |
| `vulnerabilities_critical_fixed` | SHOULD | Yes | Critical issues are fixed in the next release (SECURITY.md "Dependency policy") |
| `no_leaked_credentials` | MUST | Yes | Secret scanning and push protection are on; CONTRIBUTING forbids committing tokens; logs redact credentials |

Note on `vulnerabilities_fixed_60_days`: the residual risk register's open
medium items were published on 2026-12-03, so the 60-day window ends on
**2027-02-01**. They each have a fix task; the maintainer re-checks this
criterion against the register before answering it.

### Analysis

| Criterion | Level | Met | Evidence |
|---|---|---|---|
| `static_analysis`: a static analysis tool on every release | MUST | Yes | CodeQL (`.github/workflows/codeql.yml`, as GitHub's default setup ran it until TASK-0720: Rust, C/C++, JavaScript/TypeScript, Python, GitHub Actions) on every push and pull request; Clippy with warnings as errors in CI. Justification for the form: "CodeQL default setup and cargo clippy -D warnings run on every pull request and push to main (ci.yml)." |
| `static_analysis_common_vulnerabilities` | SUGGESTED | Yes | CodeQL's security queries; `cargo deny`/`cargo audit` for dependencies |
| `static_analysis_fixed`: medium+ findings fixed promptly | MUST | Yes | No open code scanning alert (2026-12-03); alerts are fixed, never dismissed without the maintainer's review |
| `static_analysis_often` | SUGGESTED | Yes | Every push and pull request |
| `dynamic_analysis`: a dynamic analysis tool before releases | SUGGESTED | Yes | Fuzzing of every parser of network input every week ([docs/fuzzing.md](../fuzzing.md), [.github/workflows/fuzz.yml](../../.github/workflows/fuzz.yml)); the test suites |
| `dynamic_analysis_unsafe`: memory-unsafe code checked with e.g. sanitizers | SUGGESTED | Yes | The engine's and the desktop's tests run under AddressSanitizer (the C++ glue also under UBSan) and the pure-Rust modules under Miri every week ([sanitizers.yml](../../.github/workflows/sanitizers.yml), [unsafe audit](unsafe-audit.md)); the fuzz targets run under AddressSanitizer (cargo-fuzz's default) |
| `dynamic_analysis_enable_assertions` | SUGGESTED | Yes | Tests and fuzzing run with debug assertions on |
| `dynamic_analysis_fixed`: medium+ findings fixed promptly | MUST | Yes | Fuzz findings fail the weekly run and are fixed with a regression input in `fuzz/regressions` |

## Silver

Silver needs every passing criterion plus these. **Not met yet**: the
rows marked **No** below are MUST criteria that don't hold today.

### Basics

| Criterion | Level | Met | Evidence |
|---|---|---|---|
| `achieve_passing` | MUST | Yes | https://www.bestpractices.dev/projects/17461 |
| `contribution_requirements` | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/CONTRIBUTING.md ("Code style", "Test", "Code review", "Pull requests") |
| `dco`: a legal mechanism for contributions | SHOULD | Yes | https://github.com/RandyNorthrup/ost/blob/main/CONTRIBUTING.md#developer-certificate-of-origin (DCO 1.1, `git commit -s`) |
| `governance` | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/GOVERNANCE.md (single-maintainer model, how decisions and disputes are settled) |
| `code_of_conduct` | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/CODE_OF_CONDUCT.md (Contributor Covenant) |
| `roles_responsibilities` | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/GOVERNANCE.md#roles (who holds each role) |
| `access_continuity`: the project continues if one person can't | MUST | Yes, **maintainer confirms** | https://github.com/RandyNorthrup/ost/blob/main/GOVERNANCE.md#continuity: a trusted person holds the owner's credentials (the maintainer confirmed this on 2026-12-03); releases need no private keys (Sigstore, keyless); everything is on GitHub |
| `bus_factor` ≥ 2 | SHOULD | No | One maintainer. [GOVERNANCE.md](../../GOVERNANCE.md#becoming-a-maintainer) says how more are added |
| `documentation_roadmap` | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/ROADMAP.md (next year: planned and not planned) |
| `documentation_architecture` | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/docs/architecture.md (engine and protocols) and the threat model's [system overview](threat-model.md#system-overview) (engine, desktop backend, QML UI, QtWebEngine) |
| `documentation_security`: what users can expect | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/SECURITY.md ("How OST protects your account", "Data, tokens and system changes"), [threat model](threat-model.md) (assumptions and scope, residual risks) |
| `documentation_quick_start` | MUST | Yes | https://github.com/RandyNorthrup/ost#install (one command per distribution, then sign in); the wiki's [Installation](https://github.com/RandyNorthrup/ost/wiki/Installation) |
| `documentation_current` | MUST | Yes | Documentation changes with the code in the same pull request ([CONTRIBUTING.md "Code review"](../../CONTRIBUTING.md#code-review)); version-stamped documents (the threat model) say what they were checked against |
| `documentation_achievements` | MUST | Yes | The README links the Best Practices badge and the Scorecard score |
| `accessibility_best_practices` | SHOULD | Yes | https://github.com/RandyNorthrup/ost/blob/main/docs/accessibility-and-i18n.md (accessible names and roles, keyboard, high contrast, captions, TTY mode); not yet tested end to end with Orca |
| `internationalization` | SHOULD | Yes | https://github.com/RandyNorthrup/ost/blob/main/docs/accessibility-and-i18n.md#internationalization: every string in `qsTr()`/`tr()`, Teams' own translations in 100+ languages, plurals, right-to-left |
| `sites_password_security` | MUST | Yes | All project sites are GitHub's |

### Change control and reporting

| Criterion | Level | Met | Evidence |
|---|---|---|---|
| `maintenance_or_update`: an upgrade path | MUST | Yes | Each release installs over the previous one with the package manager and keeps the settings and sign-in; [SECURITY.md "Supported versions"](../../SECURITY.md#supported-versions) (the newest release); each release's CHANGELOG entry ("Changed") says what behaves differently |
| `report_tracker` | MUST | Yes | https://github.com/RandyNorthrup/ost/issues |
| `vulnerability_report_credit` | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/SECURITY.md#acknowledgements |
| `vulnerability_response_process` | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/SECURITY.md#reporting-a-vulnerability (acknowledge and triage, fix in a private advisory, release and disclose) |

### Quality

| Criterion | Level | Met | Evidence |
|---|---|---|---|
| `coding_standards`: style guides named | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/CONTRIBUTING.md#code-style (Rust Style Guide and Clippy; Qt's QML Coding Conventions; C++ Core Guidelines and Qt's style) |
| `coding_standards_enforced`: enforced automatically where a FLOSS tool exists | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/CONTRIBUTING.md#code-style names each language's style guide and checker; CI ([ci.yml](../../.github/workflows/ci.yml) "Format", "Clippy", "Lint") runs them on every push and pull request: rustfmt and Clippy (`-D warnings`) for Rust; [qmllint](../../tools/lint/qmllint.py) for QML (no new findings over a [baseline](../../tools/lint/qmllint-baseline.json) of the older code, which only goes down); [clang-format](../../.clang-format) and [clang-tidy](../../desktop/src/.clang-tidy) for the C++; [ESLint](../../eslint.config.mjs) for JavaScript; ShellCheck for shell scripts; [Ruff](../../ruff.toml) for Python. `just lint` runs the same ([tools/lint/lint.sh](../../tools/lint/lint.sh)). Exceptions are per finding with a reason, or per rule with the reason in the configuration. `qmlformat` isn't run: reformatting 170,000 lines of QML would rewrite nearly every line for no finding, and the conventions it doesn't cover are qmllint's and review's |
| `build_standard_variables`: honours CC, CFLAGS, CXXFLAGS, LDFLAGS | MUST | Yes | Cargo and the `cc` crate (which builds the C++ glue for CXX-Qt) take `CC`, `CXX`, `CFLAGS`, `CXXFLAGS` and `RUSTFLAGS` from the environment and add to them; `debian/rules` takes dpkg's build flags |
| `build_preserve_debug` | SHOULD | Yes | Every build keeps debugging information when asked with its usual switch: cargo's profile variables, `DEB_BUILD_OPTIONS=nostrip`, `rpmbuild --with debuginfo`, `NO_STRIP=1` for `build-appimage.sh`, makepkg's `debug`, flatpak-builder's `.Debug` extension ([docs/desktop.md](../desktop.md#debugging-information)). The released packages leave it out to stay small |
| `build_non_recursive` | MUST | Yes | One Cargo workspace with a single dependency graph |
| `build_repeatable`: bit-for-bit the same result | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/docs/security/reproducible-builds.md: the Ubuntu 26.04 release files (both .debs, the AppImage, the tarball) are built twice every week and on every change to the release scripts, on two runners, in folders of different names with different file times, and compared by SHA-256 ([reproducible.yml](../../.github/workflows/reproducible.yml); diffoscope on a difference). `SOURCE_DATE_EPOCH` is the tagged commit's time, rustc's `--remap-path-prefix` and GCC's `-ffile-prefix-map` remove build paths, rcc's timestamps are fixed, archives are sorted with fixed times and owners. The page says how to rebuild a release and compare it, and which formats aren't verified (the Flatpak bundle, other distributions' packages) and why |
| `installation_common` | MUST | Yes | .deb, .rpm, Flatpak, AppImage and AUR packages, installed and removed with the system's package manager (README "Install") |
| `installation_standard_variables`: DESTDIR | MUST | Yes | The packages install through dpkg, rpm and Flatpak; `desktop/packaging/install-user.sh` honours `PREFIX` and `DESTDIR` ([docs/desktop.md](../desktop.md#install-and-run)) |
| `installation_development_quick` | MUST | Yes | `sh desktop/packaging/build-deb.sh --deps-only` installs every build and test dependency on Ubuntu; `shell.nix` for Nix; then `cargo build`/`cargo test` ([CONTRIBUTING.md "Build"](../../CONTRIBUTING.md#build)) |
| `external_dependencies`: machine-readable | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/Cargo.lock, `Cargo.toml`, `desktop/packaging/debian/control`, `desktop/packaging/rpm/ost-desktop.spec`; release.yml also generates CycloneDX SBOMs, attached to releases after v0.4.2 |
| `dependency_monitoring` | MUST | Yes | `cargo deny`/`cargo audit` on every change and daily, Dependabot alerts and updates ([SECURITY.md "Dependency policy"](../../SECURITY.md#dependency-policy)) |
| `updateable_reused_components` | MUST | Yes | Crates through Cargo; Qt, OpenSSL, FFmpeg and the rest are the system's (the AppImage and tarball list what they bundle in `BUNDLED-LIBRARIES.md`); the one vendored JavaScript bundle is locked by `package-lock.json` |
| `interfaces_current`: no deprecated APIs | SHOULD | Yes | Rust deprecation warnings fail CI (`-D warnings`) |
| `automated_integration_testing` | MUST | Yes | CI's "Build and test" on every push and pull request, with a pass/fail report per job |
| `regression_tests_added50`: regression tests for ≥ 50% of bug fixes in 6 months | MUST | Yes | The policy ([CONTRIBUTING.md "Test"](../../CONTRIBUTING.md#test)) asks for a test with every bug fix. Merged pull requests titled as fixes (2026-11-25 to 2026-12-03): #164, #181, #185, #191 and #194 added automated tests; #198 (a C++ shutdown crash) and #180 (remote control) were checked live; #2 was a formatting fix |
| `test_statement_coverage80` | MUST | Yes | Rust statement (line) coverage of app code by the unit tests, measured with cargo-llvm-cov by the [Coverage workflow](../../.github/workflows/coverage.yml) on every push to `main`: **89.04%** of the app code that can run in CI, **73.93%** of all app code (2026-12-22, main 38f7350fc, Coverage run 50943343108). Left out: the tests themselves (every `#[cfg(test)]` item, marked `coverage(off)` and checked by CI's Lint job, the `*_tests.rs` files and the test server); by the glue rule, the desktop's QObject and Qt-thread files whose decisions moved into measured `*_logic.rs` files; and by the hardware rule, the camera, audio-device, headset, Bluetooth, portal, live-call, scene-graph and logind files. [docs/testing/coverage.md](../testing/coverage.md) lists each file with its size and reason. The workflow fails below its floor (88.9%, on the first figure). QML (about 172k lines) is not measured ([coverage.md](../testing/coverage.md#qml)) |
| `test_policy_mandated` | MUST | Yes | [CONTRIBUTING.md "Test"](../../CONTRIBUTING.md#test): "Tests come with the change" |
| `tests_documented_added` | MUST | Yes | CONTRIBUTING.md "Test" and "Pull requests" |
| `warnings_strict` | MUST | Yes | `-D warnings` in CI |

### Security and analysis

| Criterion | Level | Met | Evidence |
|---|---|---|---|
| `implement_secure_design` | MUST | Yes | [assurance-case.md "Secure design principles"](assurance-case.md#secure-design-principles) |
| `crypto_weaknesses`: no algorithms with known serious weaknesses | MUST | **No** | Call media through Microsoft's relays depends on MD5: TURN's long-term credential key is MD5(username:realm:password) (RFC 5389/5766), and Teams' relays offer nothing else. On 2026-12-08 an unauthenticated Allocate to `worldaz.relay.teams.microsoft.com:3478` was answered with REALM `rtcmedia` and a NONCE, but no PASSWORD-ALGORITHMS attribute and no RFC 8489 nonce cookie, so the SHA-256 alternative isn't available. STUN's MESSAGE-INTEGRITY is HMAC-SHA1 by protocol (ICE, RFC 8445/8489). SRTP now uses AEAD_AES_256_GCM with Teams; HMAC-SHA1-80 remains only as the fallback for a peer without it ([cryptography.md](cryptography.md)). None of these uses depends on collision resistance, the property that is broken, but MD5 and SHA-1 are the algorithms the criterion names, so the answer stays **No** under today's text. The badge team agreed in [ossf/best-practices-badge#3181](https://github.com/ossf/best-practices-badge/issues/3181) that this isn't what the criterion means, and [PR 3192](https://github.com/ossf/best-practices-badge/pull/3192) gives it `crypto_working`'s interoperable-protocol exception; they don't count HMAC-SHA1 as a known serious weakness. Agreed in principle, waiting for [PR 3192](https://github.com/ossf/best-practices-badge/pull/3192): Met only once it is merged and live, citing [cryptography.md, "MD5 in TURN and HMAC-SHA1 in STUN"](cryptography.md#md5-in-turn-and-hmac-sha1-in-stun-risks-and-what-limits-them), which describes the risks and mitigations the new text requires. Everything OST chooses itself (TLS, its own hashes, token sealing, release signing) uses SHA-2 or stronger |
| `crypto_algorithm_agility` | SHOULD | Partly | TLS negotiates among OpenSSL's suites; SRTP and TURN algorithms are fixed by Teams' protocols |
| `crypto_credential_agility` | MUST | Yes | Tokens live in the system keyring (or a separate 0600 file, or the Flatpak's sealed file), apart from configuration and logs; signing out and in replaces them, no rebuild needed |
| `crypto_used_network`: secure protocols only by default | SHOULD | Yes | Only encrypted protocols on the network: HTTPS for every service and Graph request (the shared client in [token_hosts.rs](../../src/auth/token_hosts.rs) is `https_only`), WSS for the Trouter socket, and SRTP (keys exchanged in the TLS signalling) for call media, which STUN/TURN only carry. The last plain-text path, Trouter turning an `http://` socket address from Microsoft's negotiate reply into `ws://`, is gone: `secure_ws_url` ([websocket.rs](../../src/trouter/websocket.rs)) opens the socket only as `wss://` at a Microsoft host and refuses `http://` and `ws://` (TASK-0467, [threat model TB1](threat-model.md#tb1-microsoft-services-over-tls)). OST's only HTTP listeners are bound to 127.0.0.1, for its own in-app pages |
| `crypto_tls12` | SHOULD | Yes | System OpenSSL; TLS 1.2 and 1.3 |
| `crypto_certificate_verification` | MUST | Yes | reqwest with `native-tls`; nothing turns verification off ([threat model TB1](threat-model.md#tb1-microsoft-services-over-tls)); QtWebEngine verifies as Chromium does |
| `crypto_verification_private` | MUST | Yes | Certificates are verified during the TLS handshake, before any request header (tokens) is sent |
| `signed_releases` | MUST | Yes | Every release file and `SHA256SUMS` carry a Sigstore-signed build-provenance attestation; [SECURITY.md "Verifying a download"](../../SECURITY.md#verifying-a-download) says how to verify them (`gh attestation verify`). Signing is keyless (GitHub's workflow identity), so no private key sits on the download site |
| `version_tags_signed` | SUGGESTED | Yes, since v0.6.0 | Release tags are signed with an SSH key, and release.yml refuses a `v*` tag that isn't signed by a key in `.github/release-tag-signers` on `main` ([release-signing.md](release-signing.md#signed-tags)). v0.6.0 is the first signed tag; v0.5.0 and older were annotated but not signed and can't be re-tagged |
| `input_validation`: allowlists for untrusted input | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/docs/security/input-validation.md lists every external input (service and Graph JSON, message and card HTML, card JSON and pictures, Trouter frames, call signalling, SDP and media, web-app `postMessage`, links and `msteams:` deep links, launch arguments, files, clipboard, drag and drop) with the allowlist or size, depth or time limit that checks it, the function that does, and its tests and fuzz targets. Every confirmed input-validation finding in the threat model's [risk register](threat-model.md#residual-risk-register) is fixed with tests (re-checked on 65c74e6f, TASK-0528); the parsers of network input are fuzzed weekly, and a CI lint keeps untrusted text out of QML rich text |
| `hardening` | SHOULD | Yes | [hardening.md](hardening.md); the Flatpak sandbox; the Chromium sandbox stays on; release builds drop test hooks and debugging switches; distribution compiler hardening flags |
| `assurance_case` | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/docs/security/assurance-case.md (threat model, trust boundaries, design principles, CWE Top 25) |
| `static_analysis_common_vulnerabilities` | MUST | Yes | CodeQL's security queries |
| `dynamic_analysis_unsafe` | MUST | Yes | ASan and UBSan over the C++ glue and the tests, Miri over unsafe Rust, fuzzing under ASan ([sanitizers.yml](../../.github/workflows/sanitizers.yml), [fuzzing.md](../fuzzing.md)) |

## Gold

Gold needs silver plus these. **Not reachable today**: the form reads 74%
(2026-12-22), with 6 MUSTs unmet.
- **Not possible for a one-person project**: a second maintainer
  (`bus_factor`) and review by a second person (`two_person_review`).
  Automated tools can't stand in for a person, so they're marked **No**
  rather than stretched.
- **Not done yet**: a human security review (`security_review`). It may be
  done by the project's own members; the December 2026 review was by an AI
  tool, which doesn't count.
- **Waiting on the badge team**: `achieve_silver`, blocked by `crypto_weaknesses` (agreed in principle, waiting for PR 3192)
  ([ossf/best-practices-badge#3181](https://github.com/ossf/best-practices-badge/issues/3181)).
- **In progress**: 90% of lines and 80% of branches (TASK-0657).

| Criterion | Level | Met | Evidence |
|---|---|---|---|
| `achieve_silver` | MUST | No | See [Silver](#silver) |
| `bus_factor` ≥ 2 | MUST | **No** | One maintainer |
| `contributors_unassociated`: two unassociated significant contributors in the past year | MUST | Yes, **maintainer confirms**, until February 2027 | Randy Northrup and Mark Ruvald Pedersen (the original eisbaw/ost, about 29,000 lines in February 2026) have no affiliation of any kind (the maintainer confirmed this on 2026-12-03). Mark's contributions fall out of the one-year window in February 2027; unless another unassociated contributor has made significant contributions by then, this becomes **No** |
| `copyright_per_file` | MUST | Yes | Every source file of OST's own starts with `SPDX-FileCopyrightText: Copyright the OST contributors`; CI's Lint job fails on one without it ([tools/ci/spdx_headers.py](../../tools/ci/spdx_headers.py)). Third-party code in `vendor/` and `desktop/vendor/` keeps its own notices |
| `license_per_file` | MUST | Yes | The same files carry `SPDX-License-Identifier: MIT`, checked by the same job |
| `repo_distributed` | MUST | Yes | Git |
| `small_tasks`: small tasks labelled for newcomers | MUST | Yes | Issues labelled [good first issue](https://github.com/RandyNorthrup/ost/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22), each saying what to change, where and how to check it (#321, #322, #323); [CONTRIBUTING.md, "Small tasks for newcomers"](../../CONTRIBUTING.md#small-tasks-for-newcomers) points to them |
| `require_2FA` | MUST | Yes, **maintainer confirms** | [GOVERNANCE.md](../../GOVERNANCE.md#two-factor-authentication) requires it for write access; the maintainer is the only one with write access |
| `secure_2FA`: not SMS | SHOULD | Yes, **maintainer confirms** | GOVERNANCE.md requires TOTP, a security key or a passkey; the maintainer uses an authenticator app (confirmed on 2026-12-03) |
| `code_review_standards` | MUST | Yes | https://github.com/RandyNorthrup/ost/blob/main/CONTRIBUTING.md#code-review : how review is done, what is checked, and what a pull request needs to merge |
| `two_person_review`: ≥ 50% of changes reviewed by a person other than the author | MUST | **No** | Changes are reviewed by the maintainer, who is their author (with AI coding assistants), plus automated reviews (Codex, Claude). Automated review isn't a person, so it doesn't count |
| `build_reproducible` | MUST | Yes | As `build_repeatable`: [reproducible-builds.md](reproducible-builds.md), checked weekly by [reproducible.yml](../../.github/workflows/reproducible.yml) |
| `test_invocation` | MUST | Yes | `cargo test` and `node --test`, the standard runners: https://github.com/RandyNorthrup/ost/blob/main/CONTRIBUTING.md#test |
| `test_continuous_integration` | MUST | Yes | [ci.yml](../../.github/workflows/ci.yml) |
| `test_statement_coverage90` | MUST | **No** | 89.04% of the lines of app code with the files in [coverage.md](../testing/coverage.md) left out (16,179 of 147,647 lines missed), 73.93% of all app code; the tests themselves aren't counted (2026-12-22, main 38f7350fc, Coverage run 50943343108). With test code counted, as before 2026-12-11, the code then read 90.15%; that figure isn't claimed. TASK-0657 adds tests toward 90% of app code, and TASK-0943 moves backend.rs's call-event decisions, its largest uncovered part, into tested functions |
| `test_branch_coverage80` | MUST | **No** | Measured every night with nightly Rust: 78.06% of the branches of app code with the same files left out (6,031 of 27,485 missed), 63.03% of all app code; the tests' own branches (their `assert!`s' failure arms) aren't counted (2026-12-22, main 38f7350fc, Coverage run 50944804516). About 535 more branches are needed; TASK-0657 plans them with the lines |
| `crypto_used_network` | MUST | Yes | As silver: no plain-text protocol remains (TASK-0467 removed the `ws://` fallback) |
| `crypto_tls12` | MUST | Yes | As silver |
| `hardened_site` | MUST | Yes | The site is github.com (repository, releases, wiki): it sends CSP, HSTS, `X-Content-Type-Options: nosniff` and `X-Frame-Options: deny` (re-checked 2026-12-08 on https://github.com/RandyNorthrup/ost) |
| `security_review` within 5 years | MUST | **No** | The criterion needs human review that finds problems tools can't. In December 2026 an independent AI review (Google Antigravity CLI, Gemini) covered security, performance and the code overall; every finding was verified against the code, the confirmed ones were fixed (#159 to #213) and the [threat model](threat-model.md) was updated. No human security review has been done; that review was by an AI tool, which doesn't count. The criterion allows the project's members to do it, so a human review by the maintainer would meet it |
| `hardening` | MUST | Yes | As silver |
| `dynamic_analysis` before every major release | MUST | Yes | release.yml fuzzes every target on the tagged commit (two minutes each, no cache) and publishes nothing unless that passes ([fuzzing.md](../fuzzing.md#in-ci)); fuzzing and sanitizers also run weekly. The gate exists since 2026-12-09; v0.5.0 was covered by the weekly fuzzing run on `main` the day before its tag |
| `dynamic_analysis_enable_assertions` | SHOULD | Yes | Tests and fuzzing run with debug assertions |

## OpenSSF Baseline

The form also asks the [OpenSSF Baseline](https://baseline.openssf.org/)
controls (version 2026-08-28), in three levels, each its own badge. They
were checked against
[baseline_criteria.yml](https://github.com/coreinfrastructure/best-practices-badge/blob/main/criteria/baseline_criteria.yml)
on 2026-12-08. "Branch rules" means `main`'s branch protection and its code
scanning ruleset: a pull request is required; ten checks must pass
(Changed files, Format, Clippy, Build and test, Dependency audit,
JavaScript tests, the linters, Release build refuses test-harness flags,
Ubuntu 26.10 package and CodeQL); CodeQL's results must have no new
security alert of any severity and no error; force pushes and deletion are
blocked. Only the repository owner can bypass them.

### Level 1

| Control | Met | Evidence |
|---|---|---|
| OSPS-AC-01.01 MFA for sensitive resources | Yes, **maintainer confirms** | GitHub requires two-factor authentication of everyone who contributes code; [GOVERNANCE.md](../../GOVERNANCE.md#two-factor-authentication) requires a cryptographic second factor for anyone with access, and the maintainer, the only one, uses an authenticator app |
| OSPS-AC-02.01 new collaborators get least privilege | Yes | A personal repository has collaborators only when the owner invites them; there are none. [GOVERNANCE.md, "Granting access"](../../GOVERNANCE.md#granting-access): the lowest role that does the job |
| OSPS-AC-03.01 direct commits to `main` prevented | Yes | Branch rules: changes reach `main` only through a pull request whose required checks passed |
| OSPS-AC-03.02 deleting `main` prevented | Yes | Branch rules: deletion is blocked |
| OSPS-BR-01.01 untrusted CI metadata sanitized | Yes | No workflow runs on `pull_request_target`; titles, branch names and inputs reach scripts only through environment variables, and dispatch inputs are checked against a pattern ([SECURITY.md](../../SECURITY.md#how-the-releases-are-built)) |
| OSPS-BR-01.03 untrusted code gets no privileged credentials | Yes | Pull request runs get a read-only token and no secrets; the only secret is in the `release` environment, which runs on `v*` tags only ([secrets.md](secrets.md)) |
| OSPS-BR-03.01 official channels encrypted | Yes | Every official URI is HTTPS on github.com: the repository, issues, discussions, the wiki and releases |
| OSPS-BR-03.02 distribution channels authenticated | Yes | Releases download over HTTPS from GitHub, with a Sigstore attestation for every file and an ML-DSA-87 signature over the checksums ([SECURITY.md](../../SECURITY.md#verifying-a-download)) |
| OSPS-BR-07.01 no secrets stored in the repository | Yes | Secret scanning with push protection is on; [secrets.md](secrets.md) |
| OSPS-DO-01.01 user guides | Yes | The [wiki](https://github.com/RandyNorthrup/ost/wiki): installation and every feature |
| OSPS-DO-02.01 guide for reporting defects | Yes | [CONTRIBUTING.md, "Where to ask"](../../CONTRIBUTING.md#where-to-ask) and the [Report a problem](https://github.com/RandyNorthrup/ost/issues/new/choose) issue form |
| OSPS-GV-02.01 public discussion | Yes | [Discussions](https://github.com/RandyNorthrup/ost/discussions), issues and pull requests |
| OSPS-GV-03.01 contribution process | Yes | [CONTRIBUTING.md](../../CONTRIBUTING.md) |
| OSPS-LE-02.01, LE-02.02 OSI licence for source and releases | Yes | MIT ([LICENSE](../../LICENSE)) |
| OSPS-LE-03.01 licence in a LICENSE file | Yes | [LICENSE](../../LICENSE) |
| OSPS-LE-03.02 licence with released assets | Yes | In the released source (`ost-<version>-source.tar.gz`) and installed with every package (`/usr/share/doc/…/LICENSE`) |
| OSPS-QA-01.01, QA-01.02 public repository and history | Yes | https://github.com/RandyNorthrup/ost (Git) |
| OSPS-QA-02.01 dependency list | Yes | `Cargo.toml` and `Cargo.lock` (Rust), `package.json` and `package-lock.json` (the Loop host and the linters) |
| OSPS-QA-04.01 list of codebases | Yes | [GOVERNANCE.md, "Codebases"](../../GOVERNANCE.md#codebases): one repository |
| OSPS-QA-05.01 no generated executables in the repository | Yes | None: packages are built by CI and attached to releases |
| OSPS-QA-05.02 no unreviewable binaries | Yes | The binary files are media (images, sounds, fonts), fuzzing inputs and one machine-learning model, a data file whose source and SHA-256 are in [vfx/NOTICE.md](../../vfx/NOTICE.md) |
| OSPS-VM-02.01 security contacts | Yes | [SECURITY.md](../../SECURITY.md#reporting-a-vulnerability) |

### Level 2

| Control | Met | Evidence |
|---|---|---|
| OSPS-AC-04.01 CI defaults to the lowest permissions | Yes | The repository's default workflow token is read-only, and every workflow sets read-only permissions at its top |
| OSPS-BR-02.01 unique version per release | Yes | The release workflow refuses a tag that doesn't match Cargo.toml's version |
| OSPS-BR-04.01 change log per release | Yes | [CHANGELOG.md](../../CHANGELOG.md), with a Security section, and each release's notes |
| OSPS-BR-05.01 standardized dependency tooling | Yes | Cargo (`--locked`) and npm (`npm ci` with integrity hashes); pip `--require-hashes` |
| OSPS-BR-06.01 signed releases or signed manifest | Yes | Sigstore attestations for every file and `SHA512SUMS.mldsa87.sig` ([SECURITY.md](../../SECURITY.md#verifying-a-download)) |
| OSPS-DO-06.01 how dependencies are selected and tracked | Yes | [SECURITY.md, "Dependency policy"](../../SECURITY.md#dependency-policy) |
| OSPS-DO-07.01 build instructions | Yes | [CONTRIBUTING.md, "Build"](../../CONTRIBUTING.md#build) and [docs/desktop.md](../desktop.md#build) |
| OSPS-GV-01.01 people with access to sensitive resources | Yes | [GOVERNANCE.md, "Access to sensitive resources"](../../GOVERNANCE.md#access-to-sensitive-resources) |
| OSPS-GV-01.02 roles and responsibilities | Yes | [GOVERNANCE.md, "Roles"](../../GOVERNANCE.md#roles) |
| OSPS-GV-03.02 requirements for acceptable contributions | Yes | [CONTRIBUTING.md](../../CONTRIBUTING.md#pull-requests) ("Pull requests", "Code review") |
| OSPS-LE-01.01 contributors assert their right on every commit | Yes | [CONTRIBUTING.md](../../CONTRIBUTING.md#developer-certificate-of-origin): every commit is signed off under the DCO, and the DCO check, a required check on `main`, fails a pull request with a commit that isn't |
| OSPS-QA-03.01 status checks pass before merging | Yes | Branch rules: every CI check is required |
| OSPS-QA-06.01 CI runs tests before a change is accepted | Yes | Build and test (the unit tests) and JavaScript tests are required checks |
| OSPS-SA-01.01 design documentation | Yes | [architecture.md](../architecture.md) and the threat model's [system overview](threat-model.md#system-overview) |
| OSPS-SA-02.01 external interfaces | Yes | `teams-cli --help`, the desktop app's options and environment variables ([docs/desktop.md](../desktop.md), [hardening.md](hardening.md#environment-variables)), the inputs it accepts ([input-validation.md](input-validation.md)) |
| OSPS-SA-03.01 security assessment | Yes | [threat-model.md](threat-model.md), with its risk register |
| OSPS-VM-01.01 disclosure policy with a timeframe | Yes | [SECURITY.md](../../SECURITY.md#reporting-a-vulnerability): acknowledged within 14 days; medium and higher fixed within 60 days |
| OSPS-VM-03.01 private reporting | Yes | GitHub private vulnerability reporting |
| OSPS-VM-04.01 published vulnerability data | Yes | [Security advisories](https://github.com/RandyNorthrup/ost/security/advisories), with affected and fixed versions, and the release notes' Security section |

### Level 3

| Control | Met | Evidence |
|---|---|---|
| OSPS-AC-04.02 least privilege per CI job | Yes | Each job asks only for the permission it uses ([SECURITY.md](../../SECURITY.md#how-the-releases-are-built)) |
| OSPS-BR-01.04 trusted collaborator input sanitized | Yes | Dispatch inputs are checked against a pattern and passed through environment variables |
| OSPS-BR-02.02 assets tied to the release | Yes | Every file name carries the version, and its attestation names the tag |
| OSPS-BR-07.02 secrets policy | Yes | [secrets.md](secrets.md) |
| OSPS-DO-03.01 verifying integrity and authenticity | Yes | [SECURITY.md, "Verifying a download"](../../SECURITY.md#verifying-a-download) |
| OSPS-DO-03.02 verifying the author's identity | Yes | The same: `--signer-workflow` and `--source-ref` pin the workflow and tag, and the ML-DSA key's fingerprint is published |
| OSPS-DO-04.01 support scope and duration | Yes | [SECURITY.md, "Supported versions"](../../SECURITY.md#supported-versions) |
| OSPS-DO-05.01 end of security updates | Yes | The same: a release stops getting security fixes when the next one is published |
| OSPS-GV-04.01 vetting before escalated access | Yes | [GOVERNANCE.md, "Granting access"](../../GOVERNANCE.md#granting-access) |
| OSPS-QA-02.02 SBOM with compiled releases | Yes | Three CycloneDX SBOMs per release, attested ([SECURITY.md](../../SECURITY.md#software-bill-of-materials)) |
| OSPS-QA-04.02 subprojects as strict as the main one | Not applicable | There is one repository |
| OSPS-QA-06.02 when and how tests run | Yes | [CONTRIBUTING.md, "Test"](../../CONTRIBUTING.md#test) |
| OSPS-QA-06.03 major changes add tests | Yes | [CONTRIBUTING.md, "Test"](../../CONTRIBUTING.md#test): "Tests come with the change" |
| OSPS-QA-07.01 a non-author human approves every change | **No** | One maintainer, who is the author; automated reviews aren't people. Needs a second maintainer |
| OSPS-SA-03.02 threat model and attack surface | Yes | [threat-model.md](threat-model.md): trust boundaries, entry points, threats and mitigations |
| OSPS-VM-04.02 VEX for vulnerabilities that don't affect OST | Yes | [docs/security/vex](vex/README.md): an OpenVEX document triaging every known vulnerability in the bundled libraries (OSV.dev's Ubuntu records and the Chromium fixes QtWebEngine lacks), each `not_affected` with its evidence; releases after 0.5.0 attach it as `ost-<version>.openvex.json` ([SECURITY.md](../../SECURITY.md#vulnerability-exploitability-vex)). No Rust advisory is accepted (Dependency audit) |
| OSPS-VM-05.01 SCA remediation thresholds | Yes | [SECURITY.md, "Remediation thresholds"](../../SECURITY.md#remediation-thresholds) |
| OSPS-VM-05.02 SCA violations fixed before release | Yes | The same: the release runs the Dependency audit on the tagged commit and publishes nothing if it fails |
| OSPS-VM-05.03 changes blocked on known-vulnerable or malicious dependencies | Yes | Dependency audit (cargo deny and cargo audit against RustSec, which also lists malicious crates; sources limited to crates.io) is a required check |
| OSPS-VM-06.01 SAST remediation thresholds | Yes | [SECURITY.md, "Remediation thresholds"](../../SECURITY.md#remediation-thresholds) |
| OSPS-VM-06.02 changes blocked on SAST findings | Yes | Branch rules: CodeQL's results are required, blocking any new security alert and any error |

## What's missing for silver and gold

| Gap | Level | Who can close it |
|---|---|---|
| Statement coverage to 80% (`test_statement_coverage80`) | Silver | Done 2026-12-05 (TASK-0529..0537); on app code only (test code left out since 2026-12-11), 89.04% with the files in docs/testing/coverage.md left out and 73.93% of all app code (2026-12-22, Coverage run 50943343108); the Coverage workflow's floor (88.9%) keeps it |
| MD5 in TURN and HMAC-SHA1 in STUN (`crypto_weaknesses`) | Silver | Not OST's choice: Teams' relays require them (re-checked 2026-12-08: no RFC 8489 SHA-256 offered). Agreed in principle, waiting for [PR 3192](https://github.com/ossf/best-practices-badge/pull/3192) (the interoperable-protocol exception); stays **No** until it is merged and live, then Met with [cryptography.md, "MD5 in TURN and HMAC-SHA1 in STUN"](cryptography.md#md5-in-turn-and-hmac-sha1-in-stun-risks-and-what-limits-them). Silver stays at 98% until then |
| A second maintainer (`bus_factor`) | Silver (SHOULD), gold | The maintainer, per [GOVERNANCE.md](../../GOVERNANCE.md#becoming-a-maintainer) |
| Review by a second person on half of the changes (`two_person_review`) | Gold | Needs a second human reviewer |
| A non-author human approval of every change (OSPS-QA-07.01) | Baseline 3 | The same |
| A VEX document (OSPS-VM-04.02) | Baseline 3 | Done 2026-12-09 (TASK-0653): [docs/security/vex](vex/README.md), attached to each release |
| A human security review (`security_review`) | Gold | The maintainer (project members may do it) reviews the security requirements and boundaries; no human review has been done yet (the December 2026 review was by an AI tool, which doesn't count) |
| Copyright and SPDX lines in every source file | Gold | Done (TASK-0648) |
| "Good first issue" labels (`small_tasks`) | Gold | Done 2026-12-08: #321, #322, #323 |
| 90% statement and 80% branch coverage | Gold | Contributors (TASK-0657), on app code only (test code left out): 89.04% of lines with the files in docs/testing/coverage.md left out and 73.93% of all app code (Coverage run 50943343108); 78.06% and 63.03% of branches (Coverage run 50944804516), 2026-12-22, main 38f7350fc. About 1,400 lines and 535 branches to go |
| Fuzzing as a release gate (`dynamic_analysis`) | Gold | Done 2026-12-09: release.yml needs a fuzzing run on the tagged commit |

## OpenSSF Scorecard

[`.github/workflows/scorecard.yml`](../../.github/workflows/scorecard.yml)
runs Scorecard every week, on every push to `main` and when branch
protection changes, publishes the score (the README's badge) and puts the
findings in code scanning. Before it existed, Scorecard 5.7.0 was run by
hand against `main` (294dd1b9, 2026-12-03): **5.8 / 10**.

| Check | Before | What was done | Expected |
|---|---|---|---|
| Binary-Artifacts | 10 | — | 10 |
| Branch-Protection | 3 | Needs required approvals and code-owner review on `main` ([below](#repository-settings-for-the-maintainer)). The maintainer decided on 2026-12-06 to keep merging on automated review (CI, CodeQL, Codex) without a required human approval, so these settings stay off | stays 3 |
| CI-Tests | 10 | The published run (2026-12-03) scored 3: "1 out of 3 merged PRs checked by a CI test". Scorecard looks for a successful GitHub Actions check suite on each merged PR's final head commit, and prune-runs.yml deleted every run of a merged PR, which deletes its check suite. It now keeps each merged PR's newest passing run per workflow at that commit (TASK-0516) | 10 as new PRs merge |
| CII-Best-Practices | 0 | Registered as project 17461 with the passing badge (2026-12-03) | 5 (passing badge) |
| Code-Review | 0 | Needs approving human reviews on merged pull requests. Pull requests are reviewed by CI, CodeQL and Codex, which Scorecard doesn't count; by the same 2026-12-06 decision there is no required human approval | stays 0 |
| Contributors | 6 | Not something the repository can change | 6 |
| Dangerous-Workflow | 10 | Checked: no `pull_request_target`, untrusted input only through environment variables | 10 |
| Dependency-Update-Tool | 10 | `.github/dependabot.yml` added (cargo, Actions, npm, pip) | 10 |
| Fuzzing | 10 | — | 10 |
| License | 10 | — | 10 |
| Maintained | 0 | The repository is under 90 days old; rises by itself after 2027-02-02 | 10 |
| Packaging | ? | Detects publishing to package registries; OST publishes GitHub releases and the AUR | ? |
| Pinned-Dependencies | 9 | fuzz.yml (and later sanitizers.yml) piped the rustup installer into `sh`; both now run a pinned rustup-init checked against its SHA-256. Every action in every workflow is pinned by full SHA. | 10 |
| SAST | 10 | — | 10 |
| Security-Policy | 10 | — | 10 |
| Signed-Releases | 0 | Releases now attach their Sigstore attestation bundles as `ost-<version>.intoto.jsonl`, which Scorecard counts as provenance; the score rises with each new release (it looks at the last 5). Immutable releases need a setting ([below](#repository-settings-for-the-maintainer)). | 10 after 5 releases |
| Token-Permissions | 0 | prune-runs.yml had `actions: write` at the top level; moved to its job. Every workflow's top level is read-only or empty. | 10 |
| Vulnerabilities | 6 | `ws` 8.21.3 (GHSA-37g9-w4hg-h9qr) in the Loop host's npm lock file: overridden to 8.23.0 (not in the browser bundle, which is byte-for-byte unchanged). The other three were RustSec "unmaintained" notices for zbus 5's dependencies (zvariant, zbus_names, zvariant_derive); OST, the tray (ksni) and keyring's Secret Service store moved to zbus 6 (TASK-0516) | 10 |

Scorecard 5.7.0 run with `--local` on the branch afterwards:
Token-Permissions 10, Pinned-Dependencies 10, Dangerous-Workflow 10,
Dependency-Update-Tool 10 (with sanitizers.yml included, after #196).

## Repository settings for the maintainer

These need the repository owner and can't be changed from a pull request.

1. **Required checks:** done 2026-12-09. Every CI job is required
   (Changed files, Format, Clippy, Build and test, Dependency audit,
   JavaScript tests, the linters, Release build refuses test-harness flags,
   Ubuntu 26.10 package) and CodeQL, with a pull request required (no
   approvals) and a code scanning ruleset that blocks on any new security
   alert. **DCO** is required too.
   **Require branches to be up to date before merging** is still off.
   (CI's `changes` job skips these on a docs-only push after a passing run,
   and GitHub counts a skipped required check as passing, so this doesn't
   block documentation commits.)
2. **One approval** on the pull request (a pull request is already
   required, with none),
   **Dismiss stale approvals when new commits are pushed**, **Require
   approval of the most recent reviewable push** and **Require review from
   Code Owners** (add a `.github/CODEOWNERS`, e.g. `* @RandyNorthrup`).
   Scorecard's Code-Review and Branch-Protection checks want these. With a
   single maintainer, approvals have to come from a second account or a
   trusted reviewer.
3. **Do not allow bypassing the above settings** (include administrators).
4. **Require conversation resolution before merging** (the coordinator's
   merge gate already asks for it).
5. **Immutable releases** (Settings ▸ General ▸ Releases ▸ Enable release
   immutability): a published release's files and tag can't be changed.
   Scorecard's Signed-Releases check looks for it. The release workflow
   already creates a new release as a draft, attaches every file and only
   then publishes it, as immutable releases need. Two things stop working
   on a published release once it's on, so do them first or not at all:
   the bundled-source backfill (`-f source_for_tag=...`, which attaches to
   an existing release; run the outstanding Q26 backfills before turning
   it on) and redoing a tag's release with `-f dry_run=false`. A release
   drafted by hand before its tag is pushed still works: the workflow
   attaches the files to the draft, and publishing it is the last step.
6. **Tag protection** (Settings ▸ Rules ▸ Rulesets ▸ a tag ruleset for
   `v*`): restrict creation, update and deletion of release tags to the
   maintainer, since a pushed tag starts a release.
7. Optional: **secret scanning for non-provider patterns** and **validity
   checks** (Settings ▸ Code security).

Already on: private vulnerability reporting, Dependabot alerts and security
updates, secret scanning with push protection, CodeQL (since TASK-0720 a
workflow, `.github/workflows/codeql.yml`, in place of default setup), force
pushes and deletion of `main` blocked.

## The badge entry

OST is [project 17461](https://www.bestpractices.dev/projects/17461) on
bestpractices.dev, registered on 2026-12-03 from the GitHub account that
owns the repository (anyone who can push to the repository can edit it).
The README shows its badge:
`[![OpenSSF Best Practices](https://www.bestpractices.dev/projects/17461/badge)](https://www.bestpractices.dev/projects/17461)`;
Scorecard's CII-Best-Practices check reads it. When this page changes,
update the answers on the form to match (the URL column is what the form
asks for where a URL is required).
