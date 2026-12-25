---
id: TASK-0975
title: >-
  Web views: OST Sans under the name Segoe UI where Segoe UI is not installed
  (process-only fontconfig)
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-22T07:10:00Z'
updated_date: '2026-12-22T10:20:00Z'
labels:
  - desktop
  - fonts
  - webengine
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in TASK-0936. Web pages ask for "Segoe UI" first: Loop's tokens, OneDrive's chat configuration (desktop/src/odsp_chat_configure.json) and Microsoft's other pages. Where Segoe UI isn't installed, Qt WebEngine falls back to the system's sans font. cal46 (2026-12-21, testpc1) measured Loop's text in OST's invitation card at about 1.2x the width of the same text in Teams. OST's own UI already avoids this: it ships OST Sans, which has Segoe UI's widths (TASK-0727; Theme.qml uses Segoe UI where installed, TASK-0197). Its web views don't get it.

Built so far: nothing for web views. Main.qml loads OST Sans with FontLoader from the app's resources. Qt registers those faces in fontconfig with a resource path, which Chromium can't open, and no fontconfig rule maps "Segoe UI" to OST Sans.

What the code shows (Chromium ui/gfx/linux/fontconfig_util.cc, main): Chromium's GlobalFontConfig uses fontconfig's *current* config (FcConfigGetCurrent plus a reference). It doesn't load its own, and it checks later that the current config is still that one. In Qt WebEngine the browser side runs in OST's process, and renderers ask it for fonts. So fonts and rules added to the current config in OST's process before the first web view should reach every web view. Nothing is written to the user's fontconfig files, and no FONTCONFIG_FILE is exported to child processes (xdg-open, browsers, players).

Two routes, to be compared:
(a) In-process fontconfig (preferred). At start-up, only on Linux and only when Segoe UI isn't installed:
  - write OST Sans's faces from the resources to OST's cache folder (only when missing or changed);
  - add them with FcConfigAppFontAddFile;
  - load an alias rule with FcConfigParseAndLoadFromMemory: family "Segoe UI" (and "Segoe UI Web (West European)", where Microsoft's pages name it), binding "same", prefer OST Sans.
  All of this runs before the first web view. The config is never replaced with FcConfigSetCurrent (Chromium checks it).
(b) An @font-face in the page: a user script in every frame, src local('OST Sans') or a data: URL. It reaches only pages we script, and page CSPs (font-src, style-src; Loop is cross-origin in an iframe) can block it. local() still needs (a)'s file registration. Kept only as a fallback if (a) fails.

First check: whether Loop loads its own web font. If Loop's CSS has an @font-face for "Segoe UI Web (West European)" (Fabric's CDN font), Chromium would already download the real Segoe UI for those pages, and the alias must not take precedence over a page's own web font. Fontconfig aliases only affect system font lookup, so an @font-face still wins. The TASK-0936 harness dump (document.fonts, @font-face rules, computed font-family) answers this in OST and Teams.

macOS (Core Text) and Windows (Segoe UI installed) are out of scope; note what macOS would need.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Checked and noted first: whether Loop (and OneDrive) load their own Segoe UI web font, from document.fonts and @font-face in OST and in Teams
- [x] #2 On Linux without Segoe UI, a web view rendering font-family "Segoe UI" uses OST Sans: the computed font and the measured width of a fixed string match OST Sans in a page and in Loop, live on a test box
- [ ] #3 A page with its own @font-face keeps it; with Segoe UI installed nothing changes
- [x] #4 Nothing outside OST changes: no file under ~/.config/fontconfig or /etc/fonts, no FONTCONFIG_FILE or FONTCONFIG_PATH in child processes, fc-match "Segoe UI" in a shell unchanged before and after an OST run
- [ ] #5 Start-up cost measured before and after (the font files written once, the cache folder reused)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. In-process fontconfig (route a): webengine.cpp's ost_webengine_fonts(), called from main.rs right after the QGuiApplication, Linux only: Segoe UI installed -> nothing; else OST Sans's five faces copied from the resources to $XDG_CACHE_HOME/ost/fonts (atomic, only when changed), FcConfigAppFontAddFile, and a binding=same alias preferring OST Sans for "Segoe UI" and "Segoe UI Web (West European)". Fontconfig looked up with dlsym (the copy Qt loaded), never linked; the config added to, never replaced.
2. Live check on a test box with llvmpipe: a data page and Loop, computed font and measured width of a fixed string; document.fonts / @font-face for Loop's own web font; fc-match "Segoe UI" in a shell before and after; the child processes' environment; the start-up line's ms.
3. Route (b) only if (a) fails.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Code reading before the change (2026-12-22): Chromium's GlobalFontConfig (ui/gfx/linux/fontconfig_util.cc, main) takes FcConfigGetCurrent() and DCHECKs later that it is still current, so it shares the process's config; Skia's direct fontconfig interface accepts a substitute only when it is the config's first family after substitution (or a metric-compatible pair), which is why an alias with <prefer> works and the plain fallback was refused (the page then fell to its next family and finally sans-serif). Qt's FontLoader faces sit in the same config's application set with a resource path as FC_FILE; the cached files are added before QML loads, so for an equal match fontconfig takes them first (to confirm live: no failed font opens in Chromium's log). clang-format and clang-tidy (desktop/src/.clang-tidy) clean on webengine.cpp locally; rustfmt clean.

Coordinator's review points (2026-12-22):
- Theme.qml's Segoe UI test (Qt.fontFamilies()) lists real families: a fontconfig alias adds none, and Qt registers only its own generic aliases. To confirm live: the TASK-0936 harness logs whether Qt.fontFamilies() has Segoe UI, with the alias on and off.
- Non-Latin text: the harness shows and measures fixed Chinese, Arabic and emoji strings in 14px "Segoe UI", with the alias on and off. Fontconfig's fallback for glyphs OST Sans lacks is the same list as before, after OST Sans.
- Failures: each case is one log line and OST starts as before: no fontconfig (-1), cache folder not writable (-2), fontconfig refused the faces or the alias (-3).
- A before and after in one build: test-harness builds take --no-web-segoe-alias, which leaves the change off. Release builds refuse it, like every harness flag (release_argument_error).
- Same fontconfig in the packages: Qt WebEngine's build sets use_bundled_fontconfig=false (its src/core/CMakeLists.txt, visible in desktop/packaging/qtwebengine/patches/0001), so Chromium uses the libfontconfig.so.1 that Qt uses.
  - AppImage: the pinned pkg2appimage exclude list has libfontconfig.so.1 and libfreetype.so.6, so the system's copy serves both.
  - Flatpak: the KDE 6.11 runtime's single copy serves both the runtime's Qt and the qtwebengine BaseApp.
  - To confirm on a running package: one libfontconfig in /proc/<pid>/maps.

cal47 (testpc2, 2026-12-22, Teams 26334.1703.5459.7547):
- Loop's web font: Loop's own frame in Teams has no @font-face and document.fonts is empty. Its font-family is the system "Segoe UI" (-apple-system, BlinkMacSystemFont, "Segoe UI", ...). Teams' outer page declares Fabric CDN "Segoe UI Web (...)" faces, all unloaded. So Loop loads no web font of its own, and the alias is the way.
- Widths at 14px "Segoe UI":
  - Latin line: 310.4 with the alias off, 272.8 with it on; Teams 272.8 (exact).
  - Arabic: 80.2 off, 79.5 on; Teams 76.3.
  - Emoji: 52.4 in both; Teams 57.7.
  - Chinese: 75.6 off, 81.3 on; Teams 126. testpc2's WSL has no CJK font: with the alias off the Chinese line draws as boxes, and with it on it draws blank (OST Sans' empty .notdef).
  - Agenda heading: 76.9x21 off, 63x22 on; Teams 63.3x24.
- Log line: "web views' Segoe UI: OST Sans faces=5 ms=32". With --no-web-segoe-alias: "left as it is".
- Qt.fontFamilies() still has no Segoe UI with the alias on (ACTCAL fonts no Segoe UI true).
- fc-match "Segoe UI" outside OST is unchanged before and after (DejaVu Sans).
- /proc check: the main process and all 4 web engine processes map only /usr/lib/x86_64-linux-gnu/libfontconfig.so.1.16.1, and none has FONTCONFIG_* in its environment.
- Unwritable cache (XDG_CACHE_HOME=/proc/...): OST starts and logs "the cache folder can't be written; pages fall back as before".
- The cache folder was removed afterwards (it wasn't there before).
- Open: run the Chinese check again with a CJK font installed (fonts-noto-cjk), to show that fallback picks it with the alias on. Also decide whether blank instead of boxes for a missing glyph is acceptable.

cal48 (testpc2, 2026-12-22 09:49-10:04 UTC, Teams 26334.1708.5530.6563, updated since cal47; build sha256 cbdae2eb, integ + e91f06db2; fonts-noto-cjk installed in the WSL):
- With the alias on, Chinese falls back to Noto CJK: 126 px, exactly Teams' 126. The picture shows the characters.
- Code points no font has (U+0378 U+0379 U+E0FF) draw as OST Sans' new box: 150.4 px, the same as Teams' 150.4.
- Latin is 272.8 px and Arabic 79.5 px (Teams 76.3), the same as cal47. Start-up: faces=5 in 59 ms.
- fc-match "Segoe UI" outside OST is unchanged (DejaVu Sans). The cache folder was removed afterwards.
- tools/fonts/test_ost_sans.py: 7 tests OK. test_missing_glyph_is_a_visible_box checks two contours, the baseline to the cap height, inside the advance and head's bbox; every other glyph and advance is still Selawik's.

AC status (2026-12-22):
- #1, #2 and #4 are checked: cal47 and cal48 above.
- #3 is not live-checked yet. A page's own @font-face is untouched by design: the alias only acts on fontconfig's family lookup, and @font-face faces never reach fontconfig. With Segoe UI installed, ost_webengine_fonts returns 0 before adding anything. There is no Linux box with Segoe UI to show it.
- #5: about 32-59 ms at start with the alias on, against nothing with it off. The files are rewritten only when they differ (QSaveFile after comparing). A second start reusing the folder isn't measured separately.
<!-- SECTION:NOTES:END -->
