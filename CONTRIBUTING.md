# Contributing to OST

Thanks for helping. OST is a native Linux client for Microsoft Teams: the
desktop app (`ost-desktop`, Rust and Qt Quick through CXX-Qt in `desktop/`),
the terminal client (`teams-cli`) and the engine they share (`src/`), plus the
video effects crate (`vfx/`). By taking part you agree to the
[Code of Conduct](CODE_OF_CONDUCT.md).

## Where to ask

- Questions: [Q&A](https://github.com/RandyNorthrup/ost/discussions/categories/q-a) in Discussions.
- Ideas: [Ideas](https://github.com/RandyNorthrup/ost/discussions/categories/ideas).
- Bugs: [open an issue](https://github.com/RandyNorthrup/ost/issues/new?template=report-a-problem.yml),
  or Settings and more ▸ Feedback ▸ Report a problem in OST.
- Security problems: privately, as [SECURITY.md](SECURITY.md) describes,
  never in a public issue.

For a larger change, open an issue or discussion first so the approach can
be agreed before you write it.

## Small tasks for newcomers

Issues labelled
[**good first issue**](https://github.com/RandyNorthrup/ost/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)
are small, self-contained tasks for new or occasional contributors: a
missing test, a documentation fix, a small bug. Each one says what to
change, where, and how to check it. Comment on the issue to say you're
taking it, then follow the rest of this page. Issues labelled
[**help wanted**](https://github.com/RandyNorthrup/ost/issues?q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22)
are larger but welcome too.

## Build

The dependencies and commands are in [docs/desktop.md](docs/desktop.md#build)
(and the wiki's
[Building from source](https://github.com/RandyNorthrup/ost/wiki/Building-from-source)):
Rust stable (edition 2024), Qt 6.9 or newer, FFmpeg, PipeWire, ALSA, Opus,
D-Bus, OpenSSL, webrtc-audio-processing, clang, lld, CMake and NASM. CI builds on Ubuntu 26.04 with the packages listed in
[desktop/packaging/debian/control](desktop/packaging/debian/control)
(`sudo sh desktop/packaging/build-deb.sh --deps-only` installs them there).

```bash
cargo build -p ost-desktop                  # the desktop app
cargo build --bin teams-cli --features audio  # the terminal client, with call audio
```

The C++ parts are heavy; on machines with little memory use `-j 2`.

## Test

```bash
cargo test --features audio,video --lib   # engine
cargo test -p ost-desktop                 # desktop backend
cargo test -p ost-vfx                     # video effects
node --test desktop/tests/*.test.mjs      # the desktop app's page scripts (Node 20+, no packages)
sh tools/ci/qml-tests.sh                  # the QML unit tests (qmltestrunner, offscreen)
```

**Tests come with the change.** New functionality, and every bug fix, comes
with automated tests that fail without it: Rust unit tests next to the code
(`#[cfg(test)]`), Node tests in `desktop/tests` for the desktop app's page
scripts and other JavaScript, QML unit tests (`desktop/tests/tst_*.qml`,
[docs/testing/qml-tests.md](docs/testing/qml-tests.md)) for a QML
component's keys, focus and bindings, and for UI behaviour a test-harness
check ([docs/desktop.md](docs/desktop.md#test-harness)) described in the
pull request. CI runs the unit, QML and JavaScript tests on every pull
request; a change to a parser of network input also adds its fuzz target
or seeds ([docs/fuzzing.md](docs/fuzzing.md)).

**Coverage target: 80% of statements** in the Rust code (the engine, the
desktop backend and the video effects), measured with
[cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) over the unit
tests above. The [Coverage workflow](.github/workflows/coverage.yml)
reports it for every push to `main` and every week (the run's summary,
plus an `lcov.info` artifact); run it locally with

```bash
RUSTFLAGS="--cfg ost_coverage" RUSTC_BOOTSTRAP=teams_cli,ost_desktop,ost_vfx \
cargo llvm-cov --lib --bins -p teams-cli -p ost-desktop -p ost-vfx \
  --features teams-cli/audio,teams-cli/video,teams-cli/screencast --summary-only \
  --ignore-filename-regex '(_tests|/src/test_support|desktop/src/call_slot_scopes)\.rs$'
```

Only app code is measured: the tests themselves aren't counted. On
2026-12-21 it was 88.95% of the lines of app code with the device, portal
and Qt-thread files left out, and 73.78% of all app code
([docs/testing/coverage.md](docs/testing/coverage.md) lists the files and
why). The workflow fails below its floor (88.9%, on the first figure); a
change shouldn't lower the coverage of the files it touches.

**When the tests run.** Every suite runs on GitHub Actions; the workflow
files in [.github/workflows](.github/workflows) are the source of truth.

| When | What runs | Workflow |
|---|---|---|
| Every pull request and every push to `main` | Format, Clippy, the build and the Rust unit tests, the JavaScript tests, the linters and the QML unit tests (qmltestrunner, offscreen, in the Lint job; failing when none is found), the dependency audit, the release-build checks and the Ubuntu 26.10 package; CodeQL | `ci.yml`, `codeql.yml` |
| A pull request that changes code a fuzz target reaches, and `main` after one merges | Each fuzz target's seeds and fixed crashes, replayed | `fuzz-replay.yml` |
| A pull request that changes the packaging, the build settings or the dependencies, and every Monday | The release packages built twice and compared byte for byte | `reproducible.yml` |
| Every push to `main` and every Monday | The unit tests under coverage, failing below the floor | `coverage.yml` |
| Every night | The same unit tests under branch coverage (nightly Rust), reported | `coverage.yml` |
| Every day | The dependency audit against the newest advisories | `advisories.yml` |
| Every Sunday | Fuzzing with new inputs; ASan, UBSan and Miri | `fuzz.yml`, `sanitizers.yml` |
| A release tag | The whole of `ci.yml` and fuzzing (every target, two minutes) on the tagged commit, before anything is published | `release.yml`, `fuzz.yml` |

Run them locally with the commands above before you open a pull request.

`just e2e` runs the terminal client's end-to-end tests, and the desktop app
drives itself with test flags
([docs/desktop.md](docs/desktop.md#test-harness)). Both work on the
signed-in account and send real messages, so use a test account, never your
work account or other people's chats.

## Code style

The style guides, by language:

| Language | Style guide | Checked by |
|---|---|---|
| Rust | The [Rust Style Guide](https://doc.rust-lang.org/style-guide/) as rustfmt applies it (defaults), and [Clippy](https://doc.rust-lang.org/clippy/)'s default lints; every `unsafe` block has a `// SAFETY:` comment ([unsafe audit](docs/security/unsafe-audit.md)); every `#[cfg(test)]` module, function and `impl` carries `#[cfg_attr(ost_coverage, coverage(off))]`, or the tests live in a `*_tests.rs` file ([coverage](docs/testing/coverage.md): test code isn't measured) | CI: `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `tools/lint/lint.sh cov` |
| QML | Qt's [QML Coding Conventions](https://doc.qt.io/qt-6/qml-codingconventions.html); every user-visible string in `qsTr()` | CI: [qmllint](https://doc.qt.io/qt-6/qtqml-tooling-qmllint.html) against [its baseline](tools/lint/qmllint-baseline.json) (no new findings); `qmlcachegen` compiles the QML at build time |
| JavaScript | ESLint's recommended rules ([eslint.config.mjs](eslint.config.mjs)); the style of the surrounding file (ES modules, `const`/`let`, no dependencies) | CI: [ESLint](https://eslint.org/) (pinned in `tools/lint/package-lock.json`); `node --test` |
| C++ (the Qt glue in `desktop/src/*.cpp`) | The [C++ Core Guidelines](https://isocpp.github.io/CppCoreGuidelines/), Qt's [coding style](https://wiki.qt.io/Qt_Coding_Style) ([.clang-format](.clang-format), 120 columns) | CI: clang-format, clang-tidy's bugprone, analyzer and performance checks ([desktop/src/.clang-tidy](desktop/src/.clang-tidy)); AddressSanitizer and UBSan every week ([sanitizers.yml](.github/workflows/sanitizers.yml)) |
| Shell | POSIX `sh` unless the script says otherwise | CI: [ShellCheck](https://www.shellcheck.net/) |
| Python (tools) | [PEP 8](https://peps.python.org/pep-0008/), 120 columns ([ruff.toml](ruff.toml)) | CI: [Ruff](https://docs.astral.sh/ruff/) (pinned in `tools/lint/requirements.txt`) |

`just lint` runs every linter CI runs ([tools/lint/lint.sh](tools/lint/lint.sh);
ESLint needs `npm ci --prefix tools/lint` once), `just fmt` applies rustfmt
and clang-format. An exception to a lint rule is made where the finding is
(`#[allow(clippy::…)]`, `// NOLINT(check)`, `# shellcheck disable=SC…`,
`# noqa: …`) and says why in a comment next to it; a rule isn't turned off
for the whole project without a reason in its configuration file. The
qmllint baseline only ever goes down: QML that adds a finding fails CI, and
after fixing findings `just lint-qml-baseline` lowers it (with Ubuntu
26.04's Qt, as CI uses; another Qt's qmllint only reports). A file whose
analysis qmllint cuts short fails too: Qt 6.10/6.11's qmllint silently stops
at a `let` or `const` in a function nested in a QML function or binding (an
arrow callback), so declare those with `var`, or move the function into a
`.pragma library` .js/.mjs file. An Item made into a button with a
TapHandler or a MouseArea, rather than a Control, must work by keyboard too:
Tab focus (`activeFocusOnTab`), Enter and Space, and an `Accessible.role` and
`Accessible.name` ([tools/lint/qml_keyboard.py](tools/lint/qml_keyboard.py);
its [per-file baseline](tools/lint/qml-keyboard-baseline.json) may only
shrink: a file above it fails, one below it gets a notice, and `--update`
lowers it). Buttons in a toolbar, the app bar or a tab list take no Tab stop
each: the Row or Column that holds them becomes a
[RovingRow](desktop/qml/RovingRow.qml) or a
[RovingColumn](desktop/qml/RovingColumn.qml), one Tab stop with the arrow
keys moving through its items, as Teams' toolbars are (they keep their role
and name). A decorative or pointer-only one says so
with `// keyboard: <why>` on or above its handler. CI also starts the app (offscreen, with a
fresh profile) and fails on any Qt or QML warning or error at start-up that
main doesn't have ([tools/perf/startup-warnings.txt](tools/perf/startup-warnings.txt),
which may only shrink), so a type that won't load or an import cycle that
stops Main.qml can't merge.

Every source file starts with its copyright and licence, in the file's
comment syntax, after a `#!` line if there is one:

```
SPDX-FileCopyrightText: Copyright the OST contributors
SPDX-License-Identifier: MIT
```

CI's Lint job fails on a source file without them, and
`python3 tools/ci/spdx_headers.py --fix` adds them. Third-party code under
`vendor/` and `desktop/vendor/` keeps its own notices.

- `cargo fmt --all` (rustfmt defaults) and
  `cargo clippy --workspace --all-targets -- -D warnings` must be clean; CI
  checks both. `just check` runs them locally. An exception
  (`#[allow(clippy::…)]`) is rare and says why in a comment next to it.
- Keep changes focused, and follow the patterns of the code around them.
  Comments say why, not what.
- Don't commit secrets, tokens, logs with personal data, Microsoft's
  translated strings (OST downloads them at run time) or large binaries such
  as models (download them on first use with a pinned SHA-256).
- After changing dependencies (Cargo.lock) or bundled assets, regenerate
  the third-party notices with `just notices` (needs
  `cargo install --locked cargo-about@0.9.3`) and commit them; CI fails
  when they're out of date. A new asset needs its row in
  `desktop/assets/NOTICE.md` first. A new Fluent UI System Icon instead
  goes in `desktop/assets/icons/fluent-sources.tsv` (release, upstream
  file); `python3 desktop/fluent_icons.py --write` copies it from upstream
  and `--check` (part of the notices check) fails on an icon with no
  source.

## How features are matched to Teams

OST aims to look and work like the Teams desktop app, natively, with only
the name and logo different. Features aren't designed from screenshots:

1. Find out exactly what Teams does: its behavior in the live Windows app
   and its own code and service calls. The results are written up in
   [docs/spec](docs/spec), which is authoritative. The inventories in
   [docs/parity](docs/parity) list what exists, from Microsoft's documentation.
2. Build it with the same services and protocols Teams uses
   ([docs/architecture.md](docs/architecture.md)), as native Qt Quick, not
   web views. Microsoft's own embedded web apps (Whiteboard, Loop and so on)
   are hosted as Teams hosts them.
3. Check the result side by side with Teams on a test account.

If something deliberately works differently from Teams, say so in the pull
request and in [docs/desktop.md](docs/desktop.md).

## Backlog

Work is tracked as tasks in [backlog/tasks](backlog/tasks), managed with
the [Backlog.md](https://github.com/MrLesk/Backlog.md) CLI
(`backlog task list --plain`, `backlog task 42 --plain`). Each task has a
description and acceptance criteria; add or update tasks with the CLI, not by
editing the files. Reference the task (for example `TASK-0285`) in your
commits and pull request.

## Pull requests

- Base them on `main`. CI (format, clippy with warnings as errors, build,
  tests and the dependency audit) must pass before merging.
- Include tests for what changed (see [Test](#test)).
- A dependency change follows the
  [dependency policy](SECURITY.md#dependency-policy): crates.io only,
  allowed licences, and the notices regenerated.
- Describe what changed, why, and how you tested it; include screenshots for
  UI changes.
- A change users will notice gets a changelog entry as a file of its own,
  `changelog.d/<pull request or task>.<added|changed|fixed|security|removed>.md`
  ([changelog.d](changelog.d/README.md)), not a line in CHANGELOG.md, whose
  Unreleased section CI keeps empty: every pull request editing the same
  spot conflicted with all the others. A release assembles the fragments
  ([releasing](docs/releasing.md)).
- Contributions are licensed under the project's [MIT License](LICENSE).
- Sign off your commits ([below](#developer-certificate-of-origin)).

## Code review

Every pull request is reviewed before it's merged. The maintainer
([GOVERNANCE.md](GOVERNANCE.md)) reviews it, helped by automated checks and
an automated review; a pull request merges when:

- CI passes: format, Clippy with warnings as errors, the build, the unit,
  QML and JavaScript tests, the dependency audit and the package builds;
  CodeQL reports nothing new;
- every review comment is answered and its thread resolved;
- the change does what its description says, and nothing else, and is
  worth having: it matches Teams ([below](#how-features-are-matched-to-teams))
  or fixes a real problem;
- it comes with tests ([Test](#test)), and the pull request says how it was
  checked by hand where tests can't reach (UI behaviour, calls);
- it doesn't weaken security: input from the network, other users, web
  pages or files is validated; no secrets or personal data in code, logs or
  tests; new dependencies follow the
  [dependency policy](SECURITY.md#dependency-policy); a change to a
  [trust boundary](docs/security/threat-model.md) updates the threat model;
- the documentation is updated, and a changelog fragment added
  ([changelog.d](changelog.d/README.md)), where users will notice the
  change.

## Developer Certificate of Origin

Contributions are accepted under the
[Developer Certificate of Origin 1.1](https://developercertificate.org/)
(DCO): by signing off a commit you state that you wrote it, or otherwise
have the right to submit it under the project's licence. Sign off with
`git commit -s`, which adds a line with your name and email:

```
Signed-off-by: Your Name <you@example.com>
```

Every commit in a pull request needs one, the maintainer's included, with
the same name and email as the commit's author: use your real name, and an
email you use on GitHub. CI's **DCO** check
([tools/ci/check-dco.sh](tools/ci/check-dco.sh)) fails a pull request with a
commit that lacks it (it checks the pull request's own commits only, never
`main`'s history). If
you forgot, `git rebase --signoff origin/main` adds it to every commit on your
branch; then force-push.
