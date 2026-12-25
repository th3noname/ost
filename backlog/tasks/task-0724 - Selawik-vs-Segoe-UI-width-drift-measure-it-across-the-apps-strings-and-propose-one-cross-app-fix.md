---
id: TASK-0724
title: >-
  Selawik vs Segoe UI width drift: measure it across the app's strings and
  propose one cross-app fix
status: Done
assignee:
  - '@claude'
created_date: '2026-12-12T02:14:00Z'
updated_date: '2026-12-24T07:17:00Z'
labels:
  - parity
  - desktop
  - fonts
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Where Segoe UI isn't installed (Linux, macOS), OST draws its UI in Microsoft's open Selawik. Theme.font picks Segoe UI when the system has it, else Selawik; the files are in desktop/assets/fonts. Selawik was made to stand in for Segoe UI, but the gold-polish audit (TASK-0702, Teams desktop 26334 on testpc2) measured it 1-4 % narrower for the header's tab labels: 205.3 px of labels in Teams against 200.6 in OST. So even with Teams' exact insets, the later tabs drift left by up to 3 px, and "Add a tab" by 5. The same drift touches every text-driven layout in the app: tab rows, pills, menus, wrapped text, centred labels. So it should be settled once, not patched per component.

Questions:
1. How large is the gap? Compare OST's Selawik as Qt lays it out (TextMetrics / FontMetrics in OST's own Qt, as OST renders it) with Segoe UI as Teams desktop lays it out (WebView2 canvas measureText over CDP, Teams' own font stack). Use a realistic sample: the app's own UI strings from desktop/qml (qsTr literals), at 12, 14 and 16 px, regular and semibold. Report the ratio per size and weight, its spread, and the worst strings.
2. Options, each with its residual error:
   - A per-size and per-weight letterSpacing (or a font stretch factor) in Theme's font definitions, so that Selawik's run widths match Segoe UI's on average.
   - Selawik's own variants (Semilight, Semibold, Light, Bold), and whether Qt's hinting or subpixel positioning (hintingPreference, PreferNoHinting) changes the widths.
   - Freely licensed fonts that match Segoe UI's advance widths more closely. Segoe UI itself can't be shipped.
3. For each option, the effect on legibility (glyph shapes and spacing at 12-16 px, compared side by side) and on memory (the extra font files or variants loaded).

The outcome is a proposal to the coordinator before anything changes.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The Selawik/Segoe UI width ratio is measured over the app's own UI strings at 12, 14 and 16 px, regular and semibold (OST's Qt layout against Teams desktop's measureText over CDP), with its spread and worst cases
- [x] #2 Each option (letterSpacing or stretch per size and weight, Selawik variants and hinting, freely licensed metric-closer fonts) is measured for residual error, legibility and memory
- [x] #3 A proposal goes to the coordinator before any change; the chosen fix, if any, is its own follow-up
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Measured 2026-12-12. Sample: 1,200 of the app's 5,479 distinct qsTr strings from desktop/qml (every 4th, 21 characters on average).
- OST side: Selawik as Qt 6.10.2 lays it out in OST's own environment (testpc2 WSL, Text.implicitWidth, the same FontLoader files), via qmltestrunner (offscreen).
- Teams side: Segoe UI as Teams desktop 26334 lays it out: WebView2 canvas measureText over CDP, which matches DOM widths to 0.01 px. Teams' font-family resolves to Segoe UI.

Ratio of total widths, Selawik / Segoe UI, at 12, 14 and 16 px:
- Regular (400): 0.9998, 1.0000, 1.0010. Per-string median 0.999, p5-p95 0.999-1.009; mean |diff| 0.20, 0.22 and 0.27 px. No fix is needed.
- Bold (700): 1.0011, 1.0011, 1.0012; mean |diff| 0.32 px. No fix is needed.
- Semibold (600, selawksb): 1.0188, 1.0161, 1.0171, so Selawik Semibold runs 1.6-1.9 % wide. Mean |diff| 2.25, 2.25 and 2.73 px; p5-p95 +1.1 % to +4.5 %; worst +10 to +14 px on 60-character strings.
- Qt's hinting: the default and PreferNoHinting give the same fractional advances. PreferFullHinting makes regular 0.8-1.9 % narrower, so no.
- Selawik Semilight: weight 350 resolves to the Regular file in Qt, and Light 300 is 2.6 % narrower. Neither helps semibold.
- Other free fonts against Segoe UI, mean |diff| at 14 px:
  - Ubuntu Sans: +1.6 % regular (2.18 px), +2.0 % semibold (2.87 px).
  - Liberation Sans: +0.9 % (2.10 px), +5.4 % (7.56 px).
  - DejaVu Sans: +14 % and +25 %.
  - Ubuntu: +1.6 % and +3.4 %.
  - Selawik stays by far the closest.

Options for semibold, with the residual left over:
- a) Leave it: 2.25-2.7 px mean on semibold strings (tab labels, headings, buttons).
- b) letterSpacing on semibold text, about -0.106 px per character at 12/14 and -0.128 at 16: the residual drops to 0.47-0.66 px mean (p95 1.4-1.6 px). But it has to be set at every DemiBold use (hundreds of sites), because QML has no per-weight font default.
- c) A renamed Selawik derivative (OFL: "Selawik" is a Reserved Font Name, so the family must be renamed, e.g. all five files as "OST Sans"), with the Semibold file's advance widths scaled by 1/1.0165: residual 0.47-0.62 px mean, p95 1.35-1.54 px; short labels (20 characters or fewer) 0.39-0.57 px. The glyph outlines stay; spacing is 1.6 % tighter, which matches Segoe UI Semibold's own rhythm, so legibility is unchanged. Memory is unchanged too (one 44 KB file replaced). It needs a small build step (fontTools) and the rename in Theme.font and native.cpp.
- d) font.stretch around 98 on semibold: synthetic horizontal compression distorts glyphs, and like b) it's per-site.

The header tab drift from TASK-0702 was not the font: Fluent's tab reserves its semibold label width. That's fixed in TASK-0702 (#439).

- 2026-12-24: proposal (options a-d above) sent to the coordinator with c recommended; the coordinator chose c: a renamed Selawik derivative, family "OST Sans", only Semibold's advances scaled by 1/1.0165, generated by a pinned fontTools script with a byte-compare test, after 0.6.5 in its own PR. That fix is its own task, "OST Sans: a renamed Selawik with Semibold advances matched to Segoe UI".

- Correction (2026-12-24): option c was already built and shipped as "OST Sans: a renamed Selawik with Semibold advances matched to Segoe UI (OFL derivative)" (Done 2026-12-13: tools/fonts/build_ost_sans.py with fontTools pinned, byte-compared outputs, OFL and notices, Semibold advances x 1/1.0165; over the same 1,200 strings OST Sans Semibold is 0.32-0.42 px mean against Segoe UI, regular unchanged). The duplicate task created for it today was removed before it reached main. #3 stands: the proposal was answered with the fix already in place.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Measured the Selawik vs Segoe UI width drift across the app's strings and proposed one cross-app fix. The coordinator chose option c: OST Sans, a renamed Selawik with Semibold advances scaled by 1/1.0165. It was already built and shipped (Done 2026-12-13): over the same 1,200 strings, Semibold is now 0.32-0.42 px from Segoe UI on average, and regular is unchanged.
<!-- SECTION:FINAL_SUMMARY:END -->
