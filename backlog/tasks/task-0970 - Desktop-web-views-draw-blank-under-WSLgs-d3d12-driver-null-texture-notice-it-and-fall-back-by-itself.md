---
id: TASK-0970
title: >-
  Desktop: web views draw blank under WSLg's d3d12 driver (null texture); notice
  it and fall back by itself
status: To Do
assignee: []
created_date: '2026-12-22T04:46:00Z'
labels:
  - desktop
  - webengine
  - wsl
  - bug
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found on the test PCs (TASK-0936's notes, the calendar agent; confirmed by test-infra 2026-12-22). In WSLg with Mesa's d3d12 driver (GALLIUM_DRIVER=d3d12, or a Mesa that picks it by itself), every Qt WebEngine view in OST draws nothing: the page loads, runs and reports rendered, but the view stays the pane's colour. After each frame the log says "Failed to get native pixmap due to dma_buf acquisition failure. Backend texture is not a Vulkan texture. Compositor returned null texture".

Why (Qt WebEngine's source, src/core): RhiGpuInfo::determineGbmSupport() says yes for the D3D12 renderer (it only turns GBM off for NVIDIA, a forced QTWEBENGINE_FORCE_USE_GBM=0 or GLX), so Chromium renders into dma_buf native pixmaps. Under WSL there is no GBM device to export them (the GPU is /dev/dxg, not a DRM render node), and NativeSkiaOutputDeviceOpenGL::texture() can't fall back on an OpenGL context: it returns no texture, so the view is blank. llvmpipe works (the 0.6.x packages under WSLg's default Mesa 26 on Ubuntu 26.04 get llvmpipe). Release builds already accept --disable-gpu and --disable-gpu-compositing from QTWEBENGINE_CHROMIUM_FLAGS (RELEASE_CHROMIUM_FLAGS in desktop/src/main.rs), but a user has to know.

Built so far: nothing. Neither v0.6.0 nor main (2df99ca6e) looks for WSLg, d3d12 or this message (git grep GALLIUM, d3d12, FORCE_USE_GBM, "null texture": no hits in desktop/src or src). v0.6.0's AppImage bundles Qt 6.10.2 and Chromium 134 and takes the same Qt WebEngine path; its live result is in the notes once measured.

What OST should do, as a real WSLg user would need it: notice the case before the first web view and fall back by itself (the smallest setting that gives web views a picture while Qt Quick keeps the GPU; test-infra's 2026-12-22 measurement in the notes says which), and log one line saying so. A user's own QTWEBENGINE_CHROMIUM_FLAGS / QTWEBENGINE_FORCE_USE_GBM win.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Under WSLg with GALLIUM_DRIVER=d3d12, OST's web views (the sign-in page, Loop, web apps) show their pages without any setting from the user, and the log has no "Compositor returned null texture"
- [ ] #2 The case is told apart before the first web view: only WSLg on d3d12 (or wherever GBM can't export) changes; llvmpipe, native Linux GPUs and NVIDIA keep what they have today
- [ ] #3 One log line says which fallback OST chose and why; a QTWEBENGINE_CHROMIUM_FLAGS or QTWEBENGINE_FORCE_USE_GBM the user set is kept and wins
- [ ] #4 Checked live on a test PC under d3d12 (a grab with the page's picture, measured) and under llvmpipe, with the release package (AppImage) as well as a harness build
- [ ] #5 docs/desktop.md's troubleshooting says what OST does under WSLg and how to override it
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-22 (test-infra), measured on testpc1 (WSLg, Mesa 26.0.8, Intel UHD 630), 05:22–05:30 UTC: Microsoft's sign-in page with a fresh profile and no account, one window grab per variant (testinfra/wv936/run.sh and measure.py in the shared test folder; picture share = pixels differing from the grab's main colour, below OST's title bar). A Windows firewall dialog sat over the middle of every grab, so the shares include it; the null-texture count is the sure sign.
- Harness build of main's tree (Ubuntu's Qt 6.10.2): d3d12 31 % (blank page around the dialog), 6 null textures; llvmpipe 83 %, none; d3d12 + `QTWEBENGINE_CHROMIUM_FLAGS=--disable-gpu-compositing` 83 %, none, Qt Quick still on D3D12; d3d12 + `--disable-gpu` the same.
- d3d12 + `QTWEBENGINE_FORCE_USE_GBM=0`: Qt WebEngine falls back to Vulkan ("GBM is not supported ... Fallback to Vulkan rendering in Chromium") and OST crashes inside Mesa's libgallium. Not a fix.
- v0.6.0's AppImage (its own Qt 6.10.2, Chromium 134): d3d12 blank with 6 null textures, llvmpipe 83 %, d3d12 + --disable-gpu-compositing 83 %. So 0.6.0 has it too.
- OST's own title bar (native Qt Quick) under d3d12 with and without --disable-gpu-compositing: the same but for one pixel one level apart.
- So the likely fix is to add `--disable-gpu-compositing` (already in RELEASE_CHROMIUM_FLAGS) to QTWEBENGINE_CHROMIUM_FLAGS when Qt Quick's renderer is Mesa's D3D12 driver (WSLg) and the user set no flags of their own.
- The test PCs carry it in ~/.config/environment.d/90-wslg-d3d12.conf (testpc1 since 05:42 UTC).

2026-12-22 (the calendar agent, cal46, via the coordinator): OST on testpc1, harness from a6ce7cec9, the same Loop page each time, 2026-12-22 06:07–06:29 UTC. GALLIUM_DRIVER=d3d12: 20 "Compositor returned null texture" lines, each with "Failed to get native pixmap due to dma_buf acquisition failure" and "Backend texture is not a Vulkan texture"; the frame shows only the card's colour. GALLIUM_DRIVER=llvmpipe: none, all drawn. The page's text was complete both ways, so the page loads and only compositing fails. The null textures start in the agents' logs on 2026-12-17, the day the test PCs switched to d3d12.

Open question for the fix: can a real Linux desktop hit the same path, a driver that renders with GBM on but can't export a dma_buf (a GPU without a DRM render node, a sandbox that hides /dev/dri, some virtual GPUs)? If so, AC #2's "only WSLg on d3d12" is too narrow: OST should notice the failure itself (the first null texture, or a dma_buf export probe before the first web view) and fall back to --disable-gpu-compositing wherever it happens, not just under WSLg. Answer it from Qt WebEngine's source and one non-WSL case before building.
<!-- SECTION:NOTES:END -->
