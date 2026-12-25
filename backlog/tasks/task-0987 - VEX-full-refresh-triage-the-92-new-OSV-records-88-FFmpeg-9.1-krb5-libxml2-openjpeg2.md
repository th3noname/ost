---
id: TASK-0987
title: >-
  VEX: full refresh; triage the 92 new OSV records (88 FFmpeg 9.1, krb5,
  libxml2, openjpeg2)
status: To Do
assignee: []
created_date: '2026-12-22T12:00:00Z'
labels:
  - security
  - vex
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
docs/security/vex/ost.openvex.json's library part is the 2026-12-11 snapshot (TASK-0654). On 2026-12-22, build-vex.mjs on v0.6.1's bundled-libraries SBOM (QtWebEngine moved to 6.140.1, #871) found 92 OSV records triage.json has no decision for, all new since the snapshot: FFmpeg 9.1 88, krb5 2 (CVE-2026-131917, CVE-2026-155441), libxml2 1 (CVE-2026-156182), openjpeg2 1 (CVE-2026-147812). #871 regenerated only the QtWebEngine part, so these aren't in the VEX yet; a release's VEX (vex-release.mjs) says nothing about them. Order (coordinator): first the FFmpeg records a call or a recording can reach (decoders and demuxers for media other people send: H.264, AAC, Opus, VP8/VP9, AV1, MP4/MOV, WebM/Matroska, RTP/SRTP paths), since those play other people's data; tools/vex/ffmpeg-triage.mjs decides most from FFmpeg's fix commits and the build's sources. FFmpeg IDs: CVE-2026-73681 CVE-2026-141533 CVE-2026-150003 CVE-2026-150646 CVE-2026-151018 CVE-2026-151019 CVE-2026-151020 CVE-2026-151021 CVE-2026-151022 CVE-2026-151023 CVE-2026-151024 CVE-2026-151025 CVE-2026-151026 CVE-2026-151027 CVE-2026-151028 CVE-2026-151029 CVE-2026-151030 CVE-2026-151031 CVE-2026-151032 CVE-2026-151033 CVE-2026-151034 CVE-2026-151035 CVE-2026-151036 CVE-2026-151037 CVE-2026-151038 CVE-2026-151039 CVE-2026-151040 CVE-2026-151041 CVE-2026-151042 CVE-2026-151043 CVE-2026-151044 CVE-2026-151045 CVE-2026-154743 CVE-2026-154744 CVE-2026-154745 CVE-2026-154746 CVE-2026-154747 CVE-2026-154748 CVE-2026-154749 CVE-2026-154750 CVE-2026-154751 CVE-2026-154752 CVE-2026-154753 CVE-2026-154754 CVE-2026-154755 CVE-2026-154756 CVE-2026-154757 CVE-2026-154758 CVE-2026-154759 CVE-2026-154760 CVE-2026-154761 CVE-2026-154762 CVE-2026-154763 CVE-2026-154764 CVE-2026-154765 CVE-2026-154766 CVE-2026-154767 CVE-2026-154768 CVE-2026-154769 CVE-2026-154770 CVE-2026-155675 CVE-2026-156392 CVE-2026-156393 CVE-2026-156394 CVE-2026-156395 CVE-2026-156396 CVE-2026-156397 CVE-2026-156398 CVE-2026-156399 CVE-2026-156400 CVE-2026-156401 CVE-2026-156402 CVE-2026-156403 CVE-2026-156404 CVE-2026-156405 CVE-2026-156406 CVE-2026-156407 CVE-2026-156408 CVE-2026-156409 CVE-2026-156410 CVE-2026-156411 CVE-2026-156412 CVE-2026-156413 CVE-2026-156414 CVE-2026-156415 CVE-2026-156416 CVE-2026-156417 CVE-2026-156418
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 triage.json has a decision for each of the 92 records, FFmpeg's reachable-by-calls-and-recordings ones first, each with its evidence
- [ ] #2 ost.openvex.json is regenerated in full from a current release dry run's SBOM, with no record under investigation for lack of a decision, and node --test desktop/tests/vex.test.mjs passes
- [ ] #3 Any record found affected and reachable gets its own fix task (an FFmpeg or package update) and a note for the next release
<!-- AC:END -->
