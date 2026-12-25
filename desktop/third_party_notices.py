#!/usr/bin/env python3
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
"""Write OST's third-party notices, with every licence text they need:

- desktop/THIRD-PARTY-NOTICES.md: OST desktop (ost-desktop). Settings ▸
  About OST ▸ Third party notice ▸ Desktop shows it, as Teams shows its own
  notices, and every package installs it.
- THIRD-PARTY-NOTICES-teams-cli.md: the terminal client (teams-cli).

Each lists every Rust crate compiled into that binary with the crate's own
licence files (copyright lines included), any licence or NOTICE files
inside the crate (vendored C code, Apache NOTICE files), and, for the
desktop, Qt and the libraries the packages bundle (with the LGPL and GPL
texts, where their source is and how to replace them), the JavaScript and
model compiled in, and the bundled assets (desktop/assets/NOTICE.md, and
each Fluent UI System Icon's source from desktop/assets/icons/fluent-sources.tsv).

    python3 desktop/third_party_notices.py          # rewrite both files
    python3 desktop/third_party_notices.py --check  # fail if either is stale

`just notices` runs the first; CI runs --check (the "Dependency audit"
job), so a Cargo.lock change without fresh notices fails. Needs cargo and
cargo-about at CARGO_ABOUT_VERSION (on PATH, or CARGO_ABOUT=<path>);
about.toml has its settings. cargo-about reads the crates' sources offline
(`cargo fetch` first), so the output depends only on Cargo.lock.
"""
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

import fluent_icons

ROOT = pathlib.Path(__file__).resolve().parent.parent
CARGO_ABOUT_VERSION = "0.9.3"
DESKTOP_OUT = ROOT / "desktop" / "THIRD-PARTY-NOTICES.md"
CLI_OUT = ROOT / "THIRD-PARTY-NOTICES-teams-cli.md"
ASSETS = ROOT / "desktop" / "assets"
FLUID = ROOT / "desktop" / "vendor" / "fluid-loader"
LICENSES = ROOT / "desktop" / "packaging" / "licenses"
# Licence and NOTICE files inside a crate besides its top-level licence:
# vendored C or data under their own licence, Apache-2.0 NOTICE files.
EXTRA_FILE = re.compile(r"^(licen[cs]e|copying|notice)([-_.].*)?$", re.I)
SKIP_DIRS = {"tests", "benches", "examples", "docs", "doc", ".github", "target"}

DISCLAIMER = (
    "OST is an independent project, not affiliated with, endorsed by or\n"
    "supported by Microsoft. Microsoft, Microsoft Teams, Microsoft 365,\n"
    "OneDrive, Outlook, Loop and Copilot are trademarks of the Microsoft group\n"
    "of companies."
)


def cargo_about():
    exe = os.environ.get("CARGO_ABOUT") or shutil.which("cargo-about")
    if not exe:
        sys.exit(
            f"cargo-about {CARGO_ABOUT_VERSION} is needed: "
            f"cargo install --locked cargo-about@{CARGO_ABOUT_VERSION} (or set CARGO_ABOUT)"
        )
    version = subprocess.run([exe, "--version"], check=True, capture_output=True, text=True).stdout.split()
    if version[-1] != CARGO_ABOUT_VERSION:
        sys.exit(f"cargo-about {version[-1]} found, {CARGO_ABOUT_VERSION} needed (its output differs between versions)")
    return exe


def about_json(exe, manifest, features):
    """cargo-about's licence data for one binary's crate graph."""
    with tempfile.TemporaryDirectory() as tmp:
        out = pathlib.Path(tmp) / "about.json"
        cmd = [exe, "generate", "--frozen", "--fail", "--format", "json",
               "-m", str(manifest), "-c", str(ROOT / "about.toml"), "-o", str(out)]
        if features:
            cmd += ["--features", features]
        subprocess.run(cmd, check=True, cwd=ROOT)
        return json.loads(out.read_text())


def names(authors):
    """Cargo.toml authors without their e-mail addresses."""
    return ", ".join(re.sub(r"\s*<[^>]*>", "", a).strip() for a in authors or [])


def fence(text):
    """A fenced block that the text itself can't close (with Unix line
    ends: some licence files have CRLF, and trailing spaces dropped)."""
    text = "\n".join(line.rstrip() for line in text.replace("\r\n", "\n").replace("\r", "\n").split("\n"))
    ticks = "````"
    while ticks in text:
        ticks += "`"
    return [ticks + "text", text.strip("\n"), ticks]


def extra_files(manifest_path):
    """(relative path, text) of the licence and NOTICE files in a crate that
    aren't its top-level licence files (cargo-about covers those)."""
    root = pathlib.Path(manifest_path).parent
    found = []
    for dirpath, dirs, files in os.walk(root):
        dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
        rel_dir = pathlib.Path(dirpath).relative_to(root)
        for f in sorted(files):
            if not EXTRA_FILE.match(f):
                continue
            top_level_licence = rel_dir == pathlib.Path(".") and not f.upper().startswith("NOTICE")
            if top_level_licence:
                continue
            found.append(((rel_dir / f).as_posix(), (pathlib.Path(dirpath) / f).read_text(errors="replace")))
    return found


def crate_sections(data):
    """The Rust crates part: a table, then each licence text with the
    crates it applies to."""
    crates = sorted(data["crates"], key=lambda c: (c["package"]["name"].lower(), c["package"]["version"]))
    out = [
        "| Crate | Version | Licence | Source |",
        "|---|---|---|---|",
    ]
    for c in crates:
        p = c["package"]
        source = p.get("repository") or p.get("homepage") or f"https://crates.io/crates/{p['name']}"
        out.append(f"| {p['name']} | {p['version']} | {c['license']} | {source} |")
    out += [
        "",
        "### Licence texts",
        "",
        "Each text below is the licence file a crate ships (with its copyright",
        "lines), followed by the crates it applies to. For a crate offered under",
        "a choice of licences (\"MIT OR Apache-2.0\"), OST uses the first of",
        "MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, Unicode-3.0 it",
        "offers. A crate that ships no licence file gets the licence's standard",
        "text; its authors, from its Cargo.toml, are named with it.",
    ]
    groups = []
    for lic in data["licenses"]:
        users = sorted(
            {(u["crate"]["name"], u["crate"]["version"], names(u["crate"].get("authors"))) for u in lic["used_by"]},
            key=lambda u: (u[0].lower(), u[1]),
        )
        groups.append((lic["id"], users[0][0].lower(), lic, users))
    for lic_id, _, lic, users in sorted(groups, key=lambda g: (g[0], g[1], g[2]["text"])):
        synthesized = not lic.get("source_path")
        out += ["", f"#### {lic['name']} ({lic_id})", ""]
        for name, version, authors in users:
            line = f"- {name} {version}"
            if authors:
                line += f" (by {authors})"
            out.append(line)
        if synthesized:
            out += [
                "",
                "These crates ship no licence file; the standard text applies, "
                "with the authors above as the copyright holders.",
            ]
        out += [""] + fence(lic["text"])
    extras = []
    for c in crates:
        for rel, text in extra_files(c["package"]["manifest_path"]):
            extras.append((c["package"]["name"], c["package"]["version"], rel, text))
    if extras:
        out += [
            "",
            "### Licence and NOTICE files inside crates",
            "",
            "Code or data a crate carries under its own licence (vendored C",
            "libraries, Unicode tables) and Apache-2.0 NOTICE files.",
        ]
        for name, version, rel, text in extras:
            out += ["", f"#### {name} {version}: {rel}", ""] + fence(text)
    return out


def bundled_libraries_section():
    return [
        "## Qt and the other libraries OST runs on",
        "",
        "OST desktop is a Qt 6 application (Qt Quick, Qt Quick Controls, Qt",
        "Multimedia, Qt WebEngine, Qt WebChannel, Qt PDF, Qt SVG, Qt Wayland and",
        "their modules), by The Qt Company Ltd. and other contributors, used",
        "under the GNU Lesser General Public License version 3 (LGPL-3.0; some",
        "Qt modules are under LGPL-3.0 or GPL-2.0/GPL-3.0, and Qt WebEngine",
        "includes Chromium, whose components carry their own licences). The",
        "LGPL-3.0 is a set of additional permissions on the GNU General Public",
        "License version 3; both texts are at the end of this file. OST links",
        "Qt dynamically, as shared libraries (libQt6*.so.6), never statically,",
        "so you can use OST with a Qt you build or modify yourself. OST's",
        "binary also contains code from Qt's header files (inline functions and",
        "templates, through cxx-qt), which the LGPL-3.0 (section 3) allows with",
        "this notice. Qt's source: https://code.qt.io/ and",
        "https://download.qt.io/official_releases/qt/. Qt WebEngine's",
        "third-party components and their licences:",
        "https://doc.qt.io/qt-6/qtwebengine-licensing.html.",
        "",
        "The other libraries OST links at run time are likewise shared",
        "libraries: FFmpeg (libavcodec, libavformat, libavutil, libavfilter,",
        "libswscale; LGPL-2.1-or-later, or GPL-2.0-or-later where a",
        "distribution builds it with GPL parts), webrtc-audio-processing",
        "(BSD-3-Clause), LayerShellQt (LGPL-3.0-or-later, loaded as a Qt",
        "plugin), OpenSSL (Apache-2.0), PipeWire (MIT), ALSA (LGPL-2.1-or-later)",
        "and the C and C++ runtimes, each with its own licence. libopus and",
        "OpenH264 are compiled in from their sources (opusic-sys, openh264-sys2;",
        "their licences are with the crates below).",
        "",
        "The FFmpeg the AppImage, the release tarball and AUR `ost-bin` bundle",
        "is built with x264, a GPL part, and OpenSSL (desktop/packaging/build-ffmpeg.sh),",
        "so it and those libraries are under the GNU GPL version 3 or later;",
        "distributions build theirs with GPL parts too (version 2 or later, or 3",
        "or later). OST's own code stays",
        "under the MIT License, which the GPL allows it to be combined with; the GPL's terms",
        "(its texts are in usr/share/common-licenses) apply to that combination",
        "as distributed, and OST's complete source is at",
        "https://github.com/RandyNorthrup/ost.",
        "",
        "Where they come from depends on the package:",
        "",
        "- **.deb, .rpm and the AUR `ost` package:** the distribution's own Qt and",
        "  libraries, installed as separate packages with their licences",
        "  (/usr/share/doc/<package>/copyright or /usr/share/licenses/<package>).",
        "  OST bundles none of them.",
        "- **AppImage, release tarball and the AUR `ost-bin` package:** these",
        "  bundle Qt (with Qt WebEngine), LayerShellQt, webrtc-audio-processing",
        "  and the libraries those need, unmodified, as Ubuntu 26.04 builds",
        "  them, and FFmpeg built from its upstream release with only what OST",
        "  uses (usr/share/doc/ffmpeg: its licence, BUILD-INFO with its",
        "  configure line, and SOURCES; its release tarball and build script are",
        "  in the source archive below). The AppImage and the tarball also carry",
        "  Ubuntu 26.04's OpenSSL 3 (libssl3t64, Apache-2.0; usr/lib/openssl3),",
        "  which AppRun uses only on a system without OpenSSL 3 of its own;",
        "  everywhere else, and always with ost-bin, OpenSSL is the system's.",
        "  Inside the AppImage (or /usr/lib/ost for",
        "  ost-bin), usr/share/doc/ost/BUNDLED-LIBRARIES.md lists every bundled",
        "  library with its Ubuntu package, version and source package,",
        "  usr/share/doc/<package>/copyright has each package's copyright and",
        "  licence terms, and usr/share/common-licenses has the licence texts",
        "  those files refer to. The complete corresponding source of every",
        "  bundled library, its Ubuntu source package at the version",
        "  BUNDLED-LIBRARIES.md lists (the .dsc, the original tarballs and",
        "  Debian's changes), is attached to the same GitHub release as the",
        "  AppImage and the tarball: ost-<version>-bundled-libraries-source.tar",
        "  on https://github.com/RandyNorthrup/ost/releases/tag/v<version> (over",
        "  2 GB, in pieces, .tar.part00, .tar.part01, ..., to join with cat; its",
        "  SHA-256 is in that release's SHA256SUMS). ost-bin installs the same",
        "  release's tarball.",
        "  To use OST with another build of a bundled library, extract the",
        "  AppImage (`./OST-<version>-x86_64.AppImage --appimage-extract`),",
        "  replace the library in squashfs-root/usr/lib (for example",
        "  libQt6Core.so.6) with your own build of the same major version, and",
        "  run squashfs-root/AppRun (or repack it with appimagetool). With",
        "  ost-bin, replace the file in /usr/lib/ost/lib.",
        "- **Flatpak:** Qt comes from the KDE runtime (org.kde.Platform 6.11),",
        "  which Flathub distributes separately; the bundle includes Qt",
        "  WebEngine from Qt's io.qt.qtwebengine.BaseApp 6.11 (source:",
        "  https://github.com/flathub/io.qt.qtwebengine.BaseApp and Qt's",
        "  source above) and LayerShellQt 6.8.3, built from",
        "  https://download.kde.org/stable/plasma/6.8.3/layer-shell-qt-6.8.3.tar.xz.",
        "  To use another build, rebuild the Flatpak from",
        "  desktop/packaging/flatpak/io.github.RandyNorthrup.ost.yml with it, or",
        "  run OST with your libraries first on the library path",
        "  (`flatpak run --filesystem=<dir> --env=LD_LIBRARY_PATH=<dir>",
        "  io.github.RandyNorthrup.ost`).",
        "",
        "OST also builds Cisco's OpenH264 from source (openh264-sys2, BSD-2-Clause,",
        "below) for H.264 video. Cisco's patent licence covers only the binaries",
        "Cisco distributes, not this build.",
    ]


def js_section():
    lic = (FLUID / "THIRD-PARTY-LICENSES.md").read_text()
    lock = json.loads((FLUID / "package-lock.json").read_text())
    listed = set(re.findall(r"^- (\S+) (\S+) \(", lic, re.M))
    wanted = {
        (path.split("node_modules/")[-1], info["version"])
        for path, info in lock["packages"].items()
        if path and not info.get("dev")
    }
    if listed != wanted:
        sys.exit(
            "desktop/vendor/fluid-loader/THIRD-PARTY-LICENSES.md doesn't match its package-lock.json: "
            "run `npm ci && python3 third_party_licenses.py` there"
        )
    body = lic.split("\n", 1)[1]  # without its own title
    body = re.sub(r"^## ", "### ", body, flags=re.M)
    return [
        "## JavaScript in the Loop page host",
        "",
        "`desktop/vendor/fluid-loader/fluid-loader.js`, compiled into OST",
        "desktop, bundles the open-source Fluid Framework packages Teams uses to",
        "host Loop pages (the container loader, the dependency synthesizer and",
        "ODSP's share-link URL resolver, Fluid Framework 2.118.1, Copyright (c)",
        "Microsoft Corporation and contributors, MIT) and their dependencies.",
        "Their licence comments are also kept at the end of the bundle. Loop's",
        "page container and the ODSP driver it runs with are not bundled: they",
        "are loaded from Microsoft's CDN (res.cdn.office.net) at run time, as",
        "Teams loads them.",
        body.rstrip(),
    ]


def model_section():
    return [
        "## Machine-learning model",
        "",
        "OST desktop has MediaPipe Selfie Segmentation, landscape",
        "(`selfie_segmentation_landscape.onnx`, the person segmentation for video",
        "background effects) compiled in: by Google (MediaPipe), as exported to",
        "ONNX in https://huggingface.co/onnx-community/mediapipe_selfie_segmentation_landscape,",
        "under the Apache License 2.0 (its text is with the crates above, under",
        "Apache-2.0). The voice isolation and sign language detection models are",
        "not shipped: OST downloads them on first use (vfx/NOTICE.md).",
    ]


def fluent_icons_list():
    """Each Fluent UI System Icon's upstream file, from icons/fluent-sources.tsv
    (fluent_icons.py --check first: every icon must have a source)."""
    problems = fluent_icons.check()
    if problems:
        sys.exit("\n".join(problems))
    commits, rows = fluent_icons.manifest()
    out = [
        "",
        "### Fluent UI System Icons: each icon's source",
        "",
        "From https://github.com/microsoft/fluentui-system-icons (MIT, below), at",
        "these releases and commits:",
        "",
    ]
    out += [f"- {release}: {commit}" for release, commit in commits.items()]
    out += ["", "Icon: release, upstream file (and its change, if any; see icons/fluent-sources.tsv):", ""]
    lines = [
        f"icons/{icon}: {release} {upstream}" + ("" if change == "-" else f" ({change})")
        for icon, release, upstream, change in rows
    ]
    return out + fence("\n".join(lines))


def assets_section():
    notice = (ASSETS / "NOTICE.md").read_text().splitlines()
    out = ["## Bundled assets", "", "Paths are relative to desktop/assets."]
    out += [line for line in notice if not line.startswith("# ")]
    out += fluent_icons_list()
    for title, path in [
        ("Fluent UI System Icons (icons/LICENSE)", ASSETS / "icons" / "LICENSE"),
        ("Fluent UI, whose Northstar icons are above (icons/LICENSE-fluentui)", ASSETS / "icons" / "LICENSE-fluentui"),
        ("OST Sans, a modified Selawik (fonts/OFL.txt)", ASSETS / "fonts" / "OFL.txt"),
        ("OST Sans's changes from Selawik (fonts/FONTLOG.txt)", ASSETS / "fonts" / "FONTLOG.txt"),
        ("Cascadia Code (fonts/CASCADIA-LICENSE.txt)", ASSETS / "fonts" / "CASCADIA-LICENSE.txt"),
        ("FAST, whose colour recipes src/meeting_palette.rs ports (LICENSE-fast)", ASSETS / "LICENSE-fast"),
    ]:
        out += ["", f"### {title}", ""] + fence(path.read_text())
    return out


def gnu_section():
    out = []
    for title, name in [
        ("GNU Lesser General Public License, version 3", "LGPL-3.0.txt"),
        ("GNU General Public License, version 3", "GPL-3.0.txt"),
    ]:
        out += ["", f"## {title}", ""] + fence((LICENSES / name).read_text())
    return out


def desktop_notices(data):
    out = [
        "# Third-party notices: OST desktop",
        "",
        "OST desktop (ost-desktop) is open source under the MIT License (see",
        "LICENSE). OST grew out of Mark Ruvald Pedersen's eisbaw/ost",
        "(https://github.com/eisbaw/ost). It is built with the software below,",
        "each under its own licence.",
        "",
        DISCLAIMER,
        "",
        "Written by desktop/third_party_notices.py (`just notices`) from",
        "Cargo.lock and the files it names; don't edit it by hand.",
        "",
    ]
    out += bundled_libraries_section()
    out += ["", "## Rust crates", "", "Every crate compiled into ost-desktop:", ""]
    out += crate_sections(data)
    out += [""] + js_section()
    out += [""] + model_section()
    out += [""] + assets_section()
    out += gnu_section()
    return "\n".join(out).rstrip() + "\n"


def cli_notices(data):
    out = [
        "# Third-party notices: teams-cli",
        "",
        "teams-cli, OST's terminal client, is open source under the MIT License",
        "(see LICENSE). OST grew out of Mark Ruvald Pedersen's eisbaw/ost",
        "(https://github.com/eisbaw/ost). It is built with the software below,",
        "each under its own licence. It links the system's OpenSSL, PipeWire,",
        "ALSA, webrtc-audio-processing and C/C++ runtimes as shared libraries,",
        "under their own licences; libopus and OpenH264 are compiled in from",
        "their sources (opusic-sys, openh264-sys2; their licences are below).",
        "",
        DISCLAIMER,
        "",
        "Written by desktop/third_party_notices.py (`just notices`) from",
        "Cargo.lock and the files it names; don't edit it by hand.",
        "",
        "## Rust crates",
        "",
        "Every crate compiled into teams-cli (built with its audio feature, as",
        "the packages build it):",
        "",
    ]
    out += crate_sections(data)
    return "\n".join(out).rstrip() + "\n"


def main():
    check = "--check" in sys.argv[1:]
    exe = cargo_about()
    subprocess.run(["cargo", "fetch", "--locked", "--manifest-path", str(ROOT / "Cargo.toml")], check=True, cwd=ROOT)
    results = {
        DESKTOP_OUT: desktop_notices(about_json(exe, ROOT / "desktop" / "Cargo.toml", None)),
        CLI_OUT: cli_notices(about_json(exe, ROOT / "Cargo.toml", "audio")),
    }
    stale = []
    for path, text in results.items():
        # Unix line ends, no trailing spaces (git diff --check stays quiet).
        text = "\n".join(line.rstrip() for line in text.replace("\r\n", "\n").replace("\r", "\n").split("\n"))
        current = path.read_bytes().decode() if path.exists() else None
        if current == text:
            continue
        if check:
            stale.append(path.relative_to(ROOT).as_posix())
        else:
            path.write_text(text)
            print(f"wrote {path.relative_to(ROOT)}")
    if stale:
        sys.exit(
            "out of date with Cargo.lock (or the files they're written from): "
            + ", ".join(stale)
            + "\nrun `just notices` (python3 desktop/third_party_notices.py) and commit the result"
        )


if __name__ == "__main__":
    main()
