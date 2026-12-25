---
id: TASK-0981
title: >-
  QtWebEngine: build Qt's next 6.140 release for the AppImage (the 14 Chromium
  fixes after 6.140.1)
status: To Do
assignee: []
created_date: '2026-12-22T11:18:00Z'
labels:
  - security
  - packaging
  - qtwebengine
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Qt WebEngine 6.140.1 (OST's build 1, ost-deps qtwebengine-6.140.1-1, bundled from 0.6.2) carries Chromium security fixes up to 158.0.8127.89. Qt's 140-based qtwebengine-chromium branch has 14 more CVE backports after the 6.140.1 pointer (06cf2ce69114), landed 2026-12-21/22: CVE-2026-155412 and -155413 (Maglev/V8 heap), CVE-2026-147933 (ANGLE, Critical, Chrome 159.0.8154.58) and eleven High from Chrome 158.0.8127.107 (CVE-2026-141680 SiteIsolation, -141684 DOM, -141693/-141695/-141697 V8, -141682 Sources, -141699/-141704/-141706 Skia, -141705 Selection, -141788 Storage). Checked 2026-12-22: Google's release posts state none of them as exploited in the wild, and none is in CISA's KEV catalog (2026.12.18), so the plan is to follow Qt's next release instead of an own patched build. If Google or CISA later report one as exploited, an own build with those patches for a hotfix is the fallback (coordinator, 2026-12-22).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 When Qt publishes the next Qt WebEngine 6.140.x (or 6.14x) release, it is built twice on different hosts with desktop/packaging/qtwebengine/build-qtwebengine.sh and both builds match byte for byte
- [ ] #2 The matched build is published on ost-deps with its recipe, inputs and source, read back by download, and pinned in fetch-qt.sh
- [ ] #3 SECURITY.md and docs/security/vex/triage.json get the new Chromium security level, and the VEX is regenerated
- [ ] #4 Until then, the daily Advisories check (tools/ci/upstream-releases.sh) and the CVEs above are re-checked for in-the-wild reports; one reported as exploited starts an own build with those patches at once
<!-- AC:END -->
