---
id: TASK-0851
title: >-
  Headset call controls: a narrow uaccess udev rule for Telephony HID devices,
  and a hint when the headset can't be read
status: Done
assignee:
  - '@claude'
created_date: '2026-12-17T00:49:00Z'
updated_date: '2026-12-24T03:52:00Z'
labels:
  - calls
  - linux
  - packaging
  - security
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Field report (Randy's own device, Arch, OST 0.6.0): teams_cli::calling::hid_telephony logs Permission denied (os error 13) on /dev/usb/hiddev6, /dev/bus/usb/001/014 and /dev/hidraw7 for a GN Netcom A/S Jabra EVOLVE 20, so the headset's call controls (mute, answer, hang up; Settings > Devices > Sync device buttons) can't work: hidraw nodes are root-only unless a udev rule grants the logged-in user access. Browsers (WebHID) and FIDO keys solve this with narrow TAG+="uaccess" rules (systemd's 70-uaccess, libfido2's 70-u2f.rules). Ship such a rule, scoped to USB HID devices that expose the Telephony usage page (0x0B), in our packages, with a security note; and say in the app when a headset is there but can't be read. Note: our security docs currently say the packages ship no udev rules (docs/security/assurance-case.md CWE-269 row, docs/security/hardening.md, docs/security/threat-model.md); they change with this.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A udev rule (e.g. 70-ost-hid-telephony.rules) grants TAG+="uaccess" only to hidraw nodes of USB HID devices whose report descriptor has the Telephony usage page (0x0B), not to every HID device; how it detects the page (a helper or hwdb match) is written down
- [x] #2 The .deb and .rpm install it (udev reloaded or a reboot note), the AUR PKGBUILD installs it, and docs cover AppImage and the Flatpak (what to install by hand, and the Flatpak's device permission)
- [x] #3 A security note: what uaccess exposes (the active local session's user reads and writes the headset's HID reports, as browsers' WebHID and FIDO rules allow), why the scope is safe, and the assurance case, hardening and threat-model docs updated
- [x] #4 When a Telephony HID device is present but can't be opened (EACCES), Settings > Devices and the log say so in plain words, naming the rule or the fix, instead of a silent failure
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. A udev helper, desktop/packaging/udev/ost-hid-telephony (POSIX sh, no other dependency): it walks a hidraw node's report descriptor item by item (short and long items) and exits 0 only when a Usage Page item names Telephony (0x0B), as systemd's fido_id does for FIDO. Unit-tested with real descriptors (Jabra, a mouse, a keyboard, a FIDO key, long items, truncated ones).
2. 70-ost-hid-telephony.rules: SUBSYSTEM=="hidraw", a USB device (SUBSYSTEMS=="usb"), PROGRAM=="ost-hid-telephony %S%p/device/report_descriptor" then TAG+="uaccess" (before 73-seat-late). Nothing for other HID devices.
3. Packaging: the .deb, .rpm and AUR (ost) install both to /usr/lib/udev (udev's own reload trigger, then replug); the AppImage and tarball get packaging/install-hid-uaccess.sh (sudo, lists the change, --uninstall), and the docs give the Flatpak's --device=all override plus that script.
4. Security note: what uaccess grants and why the scope is safe; assurance case (CWE-269), hardening and threat model updated.
5. In-app: hid_telephony keeps "a Telephony device was found but can't be opened (EACCES)"; Settings > Devices shows a hint naming the fix, and the log says it once.
6. Live check: an emulated Telephony HID device (uhid) on linuxlt, without the rule (hint, EACCES), then with it (opened, the session user's ACL); a real headset if one is on a test machine.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Live check on linuxlt, 2026-12-17 20:29–20:32 UTC (after three runs that set up nothing testable: the rig's dummy_hcd was for an older kernel, rebuilt for 7.0.0-44; then the mic choice).
  - USB-gadget headset, Jabra 0b0e:2400, Telephony descriptor; the rig's own rule removed.
  - Without OST's rule:
    - /dev/hidraw0 was crw------- root, tags :seat:, no ACL;
    - the helper said yes for its descriptor under sh and dash;
    - OST logged once at warn "headset: can't read its buttons: Permission denied (os error 13); OST's udev rule (70-ost-hid-telephony.rules) gives …";
    - Settings ▸ Devices showed the hint (status unreadable "Jabra Jabra Headset (emulated)", why "permission").
  - With OST's rule (install-hid-uaccess.sh --yes, replugged):
    - crw-rw----+ with user:randy:rw-, tags :uaccess:seat:;
    - OST opened it (device "Jabra Jabra Headset (emulated)", driver HookProtect, no hint).
  - Everything undone by the EXIT trap, with a root systemd backstop timer armed: no rule, no gadget, modules unloaded, the device settings' mic restored.
- AC #5 stays open: no real headset on any test machine (coordinator, 2026-12-17). The gadget is a real USB device to udev, so the run certifies the rule and the hint.

- 2026-12-24 (test-infra, coordinator): AC #5 ("Checked on a real headset (a Jabra or similar) on a test machine: without the rule the hint shows; with it, mute, answer and hang up work") is split off into a low task of its own (a real USB Telephony headset on a test machine), unchanged in substance: no test machine has a USB Telephony headset (checked 2026-12-24: the laptop, linuxlt, testpc1 and winpc by lsusb / Get-PnpDevice). #1-#4 rest on the code on main and the 2026-12-17 USB-gadget run above (the gadget is a real USB device to udev).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Headset call controls on Linux: a narrow udev rule lets the logged-in user open Telephony HID devices, and OST says plainly when it can't.

- desktop/packaging/udev/ost-hid-telephony (POSIX sh) walks a hidraw node's report descriptor and accepts only a Telephony usage page (0x0B); 70-ost-hid-telephony.rules tags only those nodes (USB, hidraw) uaccess.
- The .deb, .rpm and AUR packages install both; the AppImage and tarball have install-hid-uaccess.sh (--uninstall too); the docs give the Flatpak's device override.
- Security note, assurance case (CWE-269), hardening and threat model updated: the active session's user reads and writes that headset's HID reports, as WebHID and FIDO rules allow, and nothing else.
- A headset that can't be opened (EACCES) gets a hint in Settings > Devices and one plain log line naming the rule.
- Checked on linuxlt with a USB gadget headset (2026-12-17): the hint without the rule; rw for the session user and the device opened with it. A physical headset's buttons: a task of its own, waiting for a USB Telephony headset on a test machine.
<!-- SECTION:FINAL_SUMMARY:END -->
