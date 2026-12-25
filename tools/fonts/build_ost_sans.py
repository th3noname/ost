#!/usr/bin/env python3
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
"""Build OST Sans, OST's UI font, from Microsoft's Selawik 1.01 (TASK-0727).

Selawik (SIL Open Font License 1.1, Reserved Font Name "Selawik") was made to
stand in for Segoe UI, Teams' font, which OST can't ship. Measured over 1,200
of the app's own strings (TASK-0724: OST's Qt layout against Teams desktop
26334's), its Regular and Bold match Segoe UI to 0.1 %, but its Semibold runs
1.6-1.9 % wide. OST Sans is Selawik with:

- every file renamed "OST Sans" (the OFL forbids the Reserved Font Name on a
  modified version), the original copyright notices kept and ours added;
- the Semibold file's advance widths scaled by 1 / 1.0165 (rounded to whole
  font units), its outlines, side bearings and kerning untouched;
- the DSIG table dropped (a modified font's signature no longer holds);
- a visible missing-glyph box. Selawik's .notdef is empty, so where OST
  Sans stands in for Segoe UI in web pages (TASK-0975), a character that no
  font on the system has drew as a blank, and the reader couldn't tell that
  something was missing. It is now an outlined box up to the cap height,
  with its advance width unchanged.

Every other glyph keeps Selawik's metrics and outlines byte for byte.

Usage (from the repository root, with fontTools from requirements.txt):

    python3 -m venv .venv-fonts
    .venv-fonts/bin/pip install --require-hashes -r tools/fonts/requirements.txt
    .venv-fonts/bin/python tools/fonts/build_ost_sans.py

It checks the upstream files against their SHA-256 below, writes
desktop/assets/fonts/OSTSans-*.ttf and tools/fonts/ost-sans.sha256 (the
outputs' hashes, which test_ost_sans.py checks the shipped files against).
The output is reproducible: head.modified is kept at upstream's value.
"""

from __future__ import annotations

import hashlib
import io
import sys
from pathlib import Path

from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parents[2]
UPSTREAM = ROOT / "tools" / "fonts" / "upstream"
OUT = ROOT / "desktop" / "assets" / "fonts"
MANIFEST = ROOT / "tools" / "fonts" / "ost-sans.sha256"

# Selawik 1.01 (https://github.com/microsoft/Selawik), as OST shipped it.
UPSTREAM_SHA256 = {
    "selawk.ttf": "e9d98518d8ac2817782a9a382430463a2e0793ea68350b695bb727d9a830ee1c",
    "selawksb.ttf": "0a9e9d0549a10f24bef9b3a29e06fe6e0b5c21e7a784c503b048a307841a7783",
    "selawkb.ttf": "f0db5e174a90e0956ad7d2844bdca1d5e6da92ec65b2c04e57ba9b180668c904",
    "selawksl.ttf": "8620960344f12093482cded984a1aafa5a57d24cbf7e9299da125ccf0e9d4102",
    "selawkl.ttf": "8e19d073091a1e869b5b0d48b925e605c0a4c6ece7df7b22a364fb065314c4c5",
}
# upstream file -> (output file, PostScript style)
FILES = {
    "selawk.ttf": ("OSTSans-Regular.ttf", "Regular"),
    "selawksb.ttf": ("OSTSans-Semibold.ttf", "Semibold"),
    "selawkb.ttf": ("OSTSans-Bold.ttf", "Bold"),
    "selawksl.ttf": ("OSTSans-Semilight.ttf", "Semilight"),
    "selawkl.ttf": ("OSTSans-Light.ttf", "Light"),
}
# Selawik Semibold's width over Segoe UI Semibold's (TASK-0724: 1.0188, 1.0161
# and 1.0171 at 12, 14 and 16 px).
SEMIBOLD_SCALE = 1 / 1.0165
VERSION = "OST Sans 1.1"
COPYRIGHT_ADD = (
    " Modifications (OST Sans: renamed, Semibold advance widths scaled, "
    "a missing-glyph box) "
    "copyright (c) 2026 Randy Northrup."
)
DESCRIPTION = (
    "OST Sans is a modified version of Selawik 1.01 by Microsoft Corporation, "
    "made for OST (https://github.com/RandyNorthrup/ost). The Semibold's advance "
    "widths are scaled by 1/1.0165 to match Segoe UI Semibold, and .notdef is a "
    "visible box; other outlines are unchanged. Not affiliated with Microsoft."
)


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def rename(font: TTFont, style: str) -> None:
    """The OFL's renaming: no "Selawik" in any name; notices kept and added."""
    name = font["name"]
    for rec in list(name.names):
        text = rec.toUnicode()
        nid = rec.nameID
        if nid == 0:
            rec.string = text + COPYRIGHT_ADD
        elif nid == 5:
            rec.string = text + "; " + VERSION
        elif nid == 6:
            rec.string = text.replace("Selawik-", "OSTSans-")
        elif nid == 7:
            # Selawik's trademark notice: the name isn't used any more.
            name.removeNames(nameID=7)
        elif nid in (1, 3, 4, 16, 18, 21):
            rec.string = text.replace("Selawik", "OST Sans")
    for rec in name.names:
        if "Selawik" in rec.toUnicode() and rec.nameID not in (0, 13, 14):
            raise SystemExit(f"{style}: name {rec.nameID} still says Selawik: {rec.toUnicode()!r}")
    name.setName(DESCRIPTION, 10, 3, 1, 0x409)
    name.setName(DESCRIPTION, 10, 1, 0, 0)


def scale_advances(font: TTFont, factor: float) -> None:
    hmtx = font["hmtx"].metrics
    for glyph, (adv, lsb) in hmtx.items():
        hmtx[glyph] = (round(adv * factor), lsb)
    font["hhea"].advanceWidthMax = max(adv for adv, _ in hmtx.values())
    font["OS/2"].recalcAvgCharWidth(font)


# The missing-glyph box, in font units of a 2048 em: its side bearings and
# its stroke, from the baseline to the cap height (OS/2 sCapHeight).
NOTDEF_SIDE = 160
NOTDEF_STROKE = 110


def notdef_box(font: TTFont) -> None:
    """An outlined box for .notdef, in its advance width (unchanged)."""
    adv, _ = font["hmtx"].metrics[".notdef"]
    top = font["OS/2"].sCapHeight
    x0, x1, s = NOTDEF_SIDE, adv - NOTDEF_SIDE, NOTDEF_STROKE
    pen = TTGlyphPen(None)
    # The outer contour clockwise, the inner one counter-clockwise: a
    # hollow box.
    for pts in (
        [(x0, 0), (x0, top), (x1, top), (x1, 0)],
        [(x0 + s, s), (x1 - s, s), (x1 - s, top - s), (x0 + s, top - s)],
    ):
        pen.moveTo(pts[0])
        for pt in pts[1:]:
            pen.lineTo(pt)
        pen.closePath()
    glyph = pen.glyph()
    glyph.recalcBounds(font["glyf"])
    font["glyf"][".notdef"] = glyph
    font["hmtx"].metrics[".notdef"] = (adv, glyph.xMin)


def build() -> dict[str, str]:
    out: dict[str, str] = {}
    for src, (dst, style) in FILES.items():
        data = (UPSTREAM / src).read_bytes()
        if sha256(data) != UPSTREAM_SHA256[src]:
            raise SystemExit(f"{src}: SHA-256 {sha256(data)} isn't the pinned upstream file")
        # (No bounding box or maxp recalculation: that would recompile every
        # glyph. The box is inside the head bbox and under maxp's limits.)
        font = TTFont(io.BytesIO(data), recalcTimestamp=False, recalcBBoxes=False)
        if "DSIG" in font:
            del font["DSIG"]
        rename(font, style)
        notdef_box(font)
        if style == "Semibold":
            scale_advances(font, SEMIBOLD_SCALE)
        buf = io.BytesIO()
        font.save(buf)
        (OUT / dst).write_bytes(buf.getvalue())
        out[dst] = sha256(buf.getvalue())
    return out


def main() -> int:
    hashes = build()
    MANIFEST.write_text("".join(f"{h}  {name}\n" for name, h in sorted(hashes.items())))
    for name, h in sorted(hashes.items()):
        print(f"{h}  {name}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
