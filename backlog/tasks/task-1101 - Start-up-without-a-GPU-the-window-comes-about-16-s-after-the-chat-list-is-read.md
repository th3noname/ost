---
id: TASK-1101
title: >-
  Start-up without a GPU: the window comes about 16 s after the chat list is
  read
status: Done
assignee:
  - '@claude-shell'
created_date: '2026-12-24T13:58:00Z'
updated_date: '2026-12-25T04:23:00Z'
labels:
  - performance
  - desktop
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Measured 2026-12-24 13:21-13:54 UTC on winpc's WSL (Ubuntu 26.04 under WSLg, no usable GPU), OST 0.6.3 release, four ordinary signed-in starts (OST Test 4): the chat list is read 2.7-3.0 s after start, and the next thing (push session, the readers after the window is built) comes at 19 s, every start. In between, stderr has only libEGL warnings (failed to get driver name for fd -1, MESA-LOADER: failed to retrieve device information), MESA: error: ZINK: failed to choose pdev, and egl: failed to create dri2 screen. On linuxlt the same start shows the chat list in 1.9-2.0 s (docs/perf/benchmarks.md), so it is this machine without a GPU. People try OST in virtual machines without one, and 19 s looks like it doesn't start. desktop/src/webengine.cpp sets QQuickWindow::setGraphicsApi(OpenGL).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Where the time between the chat list read and the window goes is measured on a machine without a GPU (QSG_INFO=1, QT_LOGGING_RULES for qt.scenegraph.* and qt.rhi.*, a stack sample of the main thread every second): drivers failing one after another, or drawing with llvmpipe
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Priority: medium; high if it is more than 5 s on any ordinary VM (coordinator, 2026-12-24).

- 2026-12-24 15:15-15:18 UTC, winpc WSL (no usable GPU), 0.6.3 release, signed out, 3 starts with nothing set and 1 with QML_DISABLE_DISK_CACHE=1 (QSG_INFO=1, QT_LOGGING_RULES qt.scenegraph.*/qt.rhi.*, Qt's process time in each message): the 16 s were the measuring setup, not the GPU. QML_DISABLE_DISK_CACHE=1 makes Qt compile every QML file from source at each start (the brief has said not to use it since 2026-12-22; linuxlt: 18.7 s against 2.7 s). The QML was loaded (its first backend call) 1.48, 1.13 and 1.05 s after exec with nothing set, and 18.77 s with the variable. With nothing set the main window was created, its OpenGL context made on llvmpipe within 0.1 s (Mesa 26.0.8; Vulkan's only device is llvmpipe too), and it was exposed 0.5-0.6 s after the scene graph's render loop started; the libEGL and ZINK lines (10 per start) cost no measurable time. So no slow driver search: AC #2 (QT_QUICK_BACKEND=software, LIBGL_ALWAYS_SOFTWARE=1) and #3 weren't run, as agreed with the coordinator for a clean start under 3 s.

- 2026-12-25 (test-infra, backlog collection): AC #2 (QT_QUICK_BACKEND=software, LIBGL_ALWAYS_SOFTWARE=1) and #3 (noticing a missing GPU in under a second) removed: the 16 s gap was the measuring setup (QML_DISABLE_DISK_CACHE=1), not a driver search, so there is nothing for them to measure or change (see the final summary).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Not a problem in OST: the 16 s gap between the chat list read and the window on winpc came from QML_DISABLE_DISK_CACHE=1 in the measuring setup (every QML file compiled from source at each start). Without it, on the same machine without a GPU, OST 0.6.3 had loaded its QML 1.05-1.48 s after exec, made its OpenGL context on llvmpipe in about 0.1 s and exposed its window about half a second later. Nothing changed in the code.
<!-- SECTION:FINAL_SUMMARY:END -->
