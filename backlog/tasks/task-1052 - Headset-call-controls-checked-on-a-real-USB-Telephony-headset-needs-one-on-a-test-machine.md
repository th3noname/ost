---
id: TASK-1052
title: >-
  Headset call controls checked on a real USB Telephony headset (needs one on a
  test machine)
status: To Do
assignee: []
created_date: '2026-12-24T03:25:00Z'
labels:
  - calls
  - linux
  - packaging
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Split from TASK-0851 #5 (2026-12-24, coordinator). TASK-0851 built the narrow uaccess udev rule for Telephony HID devices and the hint when a headset can't be read, and certified both on linuxlt with a USB gadget headset (Jabra 0b0e:2400, a Telephony report descriptor, 2026-12-17): without the rule the hint showed and the node was root-only; with it the session user had rw and OST opened the device. What no run has shown is a physical headset's buttons: no test machine has a USB Telephony headset (checked 2026-12-24: the laptop, linuxlt, testpc1, winpc). Waits until one is on a test machine; Randy is not asked to bring one, and minidt is not used.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 On a test machine with a physical USB headset that has the Telephony usage page: without OST's udev rule Settings > Devices shows the hint and the log names the rule
- [ ] #2 With the rule installed and the headset replugged, the headset's mute, answer and hang-up buttons act on an OST call, and OST's mute follows to the headset
<!-- AC:END -->
