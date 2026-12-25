# VEX: which known vulnerabilities in the bundled libraries affect OST

[`ost.openvex.json`](ost.openvex.json) is an [OpenVEX](https://openvex.dev/)
0.2.0 document (OpenSSF OSPS-VM-04.02). For each known vulnerability in a
library OST's packages bundle, it says whether OST is affected:

- `affected`: OST reaches the vulnerable code, or we can't rule it out. The
  `action_statement` says what Ubuntu offers (a fix in the public archive,
  one only in Ubuntu Pro, or none) and which backlog task replaces the
  library.
- `not_affected`, with an OpenVEX justification and the evidence in
  `impact_statement`: the code isn't in the build
  (`vulnerable_code_not_present`), OST never runs it
  (`vulnerable_code_not_in_execute_path`), or nobody but the user's own
  system controls its input (`vulnerable_code_cannot_be_controlled_by_adversary`).
- `fixed`: the bundled version already has the upstream fix (Ubuntu's
  tracker still lists some long-fixed Qt CVEs).
- `under_investigation`: reachability isn't settled; the note says what's
  open.

`not_affected` is used only with concrete evidence: what the bundled
binaries load and import (`readelf -d` NEEDED entries and `nm -D` imports
across the extracted AppImage), what Ubuntu's FFmpeg is built with (its
configure line and the codecs, formats, protocols and filters the bundled
libraries list through `av_codec_iterate`, `av_demuxer_iterate`,
`av_muxer_iterate`, `av_filter_iterate` and `avio_enum_protocols`), the
versions a fix landed in, and OST's own code (its media sources, encoders
and filter graph).

## What it covers

| Package | Covered | Not covered, and why |
|---|---|---|
| AppImage, tarball, AUR `ost-bin` | The Ubuntu 26.04 packages they bundle, exactly as the release's `ost-<version>-bundled-libraries.cdx.json` lists them, the FFmpeg they build from its upstream release (`pkg:generic/ffmpeg@<version>`, [`build-ffmpeg.sh`](../../../desktop/packaging/build-ffmpeg.sh)), Qt's own binaries (`pkg:generic/qtbase@<version>` and the other modules, [`fetch-qt.sh`](../../../desktop/packaging/fetch-qt.sh)), and the Chromium in their QtWebEngine. That includes the OpenSSL 3 they carry for systems without one (`libssl3t64`), which AppRun uses only there | The runtime's own components (no known vulnerabilities in OSV) |
| Flatpak | The Chromium in the QtWebEngine it bundles (Flathub's `io.qt.qtwebengine.BaseApp`; `pkg:generic/qt/qtwebengine` purls) | The KDE runtime, which Flathub ships and updates apart from OST |
| .deb, .rpm | Nothing: they use the distribution's libraries, which the distribution's own security tracker covers | |
| The crates in `ost-desktop` and `teams-cli` | Nothing here: the Dependency audit (cargo deny and cargo audit against RustSec) blocks any known-vulnerable crate, and OSV.dev listed none of the 508 crates in 0.5.0's SBOMs on 2026-12-09 | |

The statements name OST (`pkg:github/RandyNorthrup/ost@v<version>`) as the
product and the bundled library by the exact Package URL the SBOM gives it,
so a scanner can match them: `grype sbom:ost-<version>-bundled-libraries.cdx.json --vex ost-<version>.openvex.json`.

FFmpeg isn't Ubuntu's: the AppImage builds it from FFmpeg's latest point
release with only the components OST uses (TASK-0655,
[`desktop/packaging/build-ffmpeg.sh`](../../../desktop/packaging/build-ffmpeg.sh);
the AppImage's `usr/share/doc/ffmpeg/BUILD-INFO` has its configure line and
`SOURCES` every source file compiled into it). Its vulnerabilities are every
record Ubuntu 26.04's tracker has for `ffmpeg` (the CVEs known against
FFmpeg 8) and every Debian record still open at that upstream version,
triaged in `triage.json`'s `upstream.ffmpeg`:

- `ffmpeg-upstream-not-built` (`not_affected`, `vulnerable_code_not_present`):
  every C or assembly file the fix changes is one the build doesn't compile;
- `ffmpeg-upstream-fixed` (`fixed`): the release has every fix commit (an
  ancestor of its `n<version>` tag, or cherry-picked onto its branch), or
  the record says the branch fixed it in an earlier point release;
- `ffmpeg-upstream-affected`, or another reason with its evidence, for the
  rest, decided by a person (`"manual": true`).

[`tools/vex/ffmpeg-triage.mjs`](../../../tools/vex/ffmpeg-triage.mjs) makes the
first two from FFmpeg's git history and `SOURCES`, and lists what's left:

```sh
git clone --filter=blob:none https://github.com/FFmpeg/FFmpeg /tmp/FFmpeg
node tools/vex/ffmpeg-triage.mjs --repo /tmp/FFmpeg \
  --sources squashfs-root/usr/share/doc/ffmpeg/SOURCES --cache /tmp/osv-cache --write
```

Run it whenever `build-ffmpeg.sh` moves to a new FFmpeg release, before the
generator below.

Qt isn't Ubuntu's either: the AppImage bundles The Qt Company's binaries of
a Qt release (TASK-0654) and OST's build of that release's QtWebEngine
source, with proprietary codecs and OST's patches (TASK-0795, published on
[RandyNorthrup/ost-deps](https://github.com/RandyNorthrup/ost-deps); both
[`desktop/packaging/fetch-qt.sh`](../../../desktop/packaging/fetch-qt.sh)),
each Qt module, QtWebEngine (with QtPdf), ICU and LayerShellQt a
`pkg:generic/<name>@<version>` component of its own. OSV has no records for
upstream Qt, so `triage.json`'s `upstream.<module>` lists the CVEs by hand:
Qt's list of known vulnerabilities
([wiki.qt.io/List_of_known_vulnerabilities_in_Qt_products](https://wiki.qt.io/List_of_known_vulnerabilities_in_Qt_products))
and the patches Qt publishes for a branch after a release
(`download.qt.io/official_releases/qt/<x.y>/CVE-*`,
`download.qt.io/official_releases/qtwebengine/<x.y>/CVE-*`), each decision
with the `versions` it was triaged for (a new Qt release needs a new look).
The AppImage's Chromium vulnerabilities are counted against its
QtWebEngine's security level like the Flatpak's.

Chromium vulnerabilities come from OSV.dev's Debian `chromium` records: every
CVE Chrome fixed after the Chromium security level of the bundled QtWebEngine
([wiki.qt.io/QtWebEngine/ChromiumVersions](https://wiki.qt.io/QtWebEngine/ChromiumVersions);
6.10.2 in the AppImage: 144.0.7559.96, 6.11.3 in 0.5.0's Flatpak:
155.0.8059.85). They're triaged by what their description names: another
platform, a Chrome browser component QtWebEngine doesn't build, a malicious
extension (OST loads none) or DevTools (OST never opens it) is
`not_affected`; everything else is `affected`.

## The state on 2026-12-11 (TASK-0654: Qt 6.12.1 and QtWebEngine 6.140.0)

Made from release dry run 48829674249's SBOM (`--version 0.5.0+main`), with
Qt, QtWebEngine, ICU, LayerShellQt and FFmpeg built or taken from their
upstream releases:

- **Ubuntu packages:** 26 OSV records, none affected: 21 not affected, 5
  under investigation. Main's AppImage before this (Ubuntu's Qt) had 101
  records, 22 of them affected.
- **QtWebEngine 6.140.0 (Chromium 157 security level):** it lacks 470
  Chromium fixes, and 345 of them affect OST. QtWebEngine 6.10.2 lacked
  4,332 and 2,725 affected OST.
- **The Flatpak's QtWebEngine 6.11.3** (Flathub's BaseApp 6.11): 1,105
  records, 774 affected. tools/ci/upstream-releases.sh flags a newer BaseApp
  every day.
- **Qt 6.12.1:** 42 records for its modules: 3 affected (qtbase 1, qtsvg 2),
  28 fixed in the release, 11 not affected. ICU 73.2: 1 under
  investigation.
- **FFmpeg 9.1, built from upstream source:** 254 records, 6 affected, 50
  fixed in the release, 198 not affected (most of them in code the build
  doesn't compile).

### The QtWebEngine part on 2026-12-22 (QtWebEngine 6.140.1, for 0.6.2)

Only the QtWebEngine statements were regenerated, from v0.6.1's published SBOM
with its QtWebEngine component moved to 6.140.1 (the one library this update
changes; compared in its PR with the release dry run's own SBOM):
the statements on the AppImage's QtWebEngine and on the Flatpak's were
replaced by the new run's, and the rest (Ubuntu packages, Qt's other modules,
FFmpeg) kept as above. A full run that day also found 92 new OSV records,
88 of them FFmpeg's, not yet triaged; they wait for the next full refresh.

- **QtWebEngine 6.140.1 (Chromium 158.0.8127.89 security level):** it lacks
  190 Chromium fixes, and 171 of them affect OST (6.140.0: 458 and 341
  then). Qt's own records: 8 not affected, CVE-2026-124750 fixed.
- **The Flatpak's QtWebEngine 6.11.3:** 934 statements of its own (620
  affected), besides the ones it shares with the AppImage's.

## How it's made and kept current

The document is generated; edit [`triage.json`](triage.json), not the
output. `triage.json` holds the reasons (status, justification, evidence)
and, per Ubuntu source package, which reason each vulnerability gets (or a
package-wide default, used only where the reason holds for the whole
library, such as "nothing loads it"); `chromium` holds QtWebEngine's
Chromium security levels and the component lists.

1. Download the release's bundled-libraries SBOM (between releases: a
   release dry run's, with `--version <Cargo.toml version>+main` below, as
   the statements are then about what the next release bundles), and read the Flatpak's
   QtWebEngine version from the release run's flatpak job log
   (`Installing app/io.qt.qtwebengine.BaseApp`, then the `6.x.y` in its
   include paths).
2. Run the generator. It sends OSV.dev only package names and versions:

   ```sh
   node tools/vex/build-vex.mjs --sbom ost-<version>-bundled-libraries.cdx.json \
     --flatpak-qtwebengine <6.x.y> [--version <version>] [--cache /tmp/osv-cache]
   ```

3. It lists the vulnerabilities `triage.json` has no decision for (and
   writes them as `under_investigation`, exiting 1), and those decided by a
   package default. Triage the new ones: find whether the bundled binaries
   contain and load the vulnerable code and whether OST's inputs reach it,
   add the decision with its evidence, run it again. Add a QtWebEngine
   version's Chromium security level to `chromium.levels` when it changes.
4. Run `node --test desktop/tests/vex.test.mjs`, and commit `triage.json`
   and `ost.openvex.json` together.

Refresh it for each release, and when an `under_investigation` item is
settled. Each release attaches `ost-<version>.openvex.json`
(`desktop/packaging/vex-release.mjs`, in release.yml's sbom job): the
statements on the library versions that release bundles, about that
release's version. The job warns when some statements name versions the
release no longer bundles, which means the document needs refreshing, and
fails when none of them names a library the release bundles.

A USN covers several CVEs that each have their own statement, so a USN's
statement lists them in its `description`, not as `aliases` (a scanner
applies a statement to every alias).
