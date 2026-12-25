---
id: TASK-1045
title: VA-API's GPU tests run on a machine with a GPU
status: To Do
assignee: []
created_date: '2026-12-24T01:44:00Z'
labels:
  - calling
  - testing
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The VA-API H.264 decoder, the H.264 encoder and the JPEG decoder (src/calling/vaapi_h264_dec.rs, vaapi_h264.rs, vaapi_jpeg.rs) have GPU tests (bit-exact against OpenH264 and the CPU JPEG decoder, a surface given back after a failed picture, decoding from an I picture after a loss) that skip on CI's runners, which have no VA-API device. Their GPU session code (docs/testing/coverage.md, 'Measured, but run only with a GPU') is therefore never run by CI. Our Linux laptop and test PCs have Intel GPUs: the release test binary (tools/ci ghbuild tests-bin) can run these tests there, alongside the device fixtures.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The VA-API tests run on at least one of our machines with an Intel GPU (VA-API iHD) from a release test binary, with the device and driver named in the output, and a run that skips for want of a device fails instead of passing
- [ ] #2 How to run them, and where, is in docs/testing (with the device fixtures), and a scheduled or per-merge run on that machine reports a failure to the coordinator
- [ ] #3 Their coverage there (llvm-cov's profile from the box) is reported next to CI's figure for the three files
<!-- AC:END -->
