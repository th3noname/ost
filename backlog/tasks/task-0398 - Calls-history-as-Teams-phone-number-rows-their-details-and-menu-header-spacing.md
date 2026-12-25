---
id: TASK-0398
title: >-
  Calls history as Teams: phone-number rows, their details and menu, header
  spacing
status: Done
assignee:
  - '@t398'
created_date: '2026-11-30T05:43:00Z'
updated_date: '2026-12-24T06:25:00Z'
labels: []
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the 2026-11-29 parity audit (scope D), which compared Teams desktop 26304 on winpc (ost-test1, read over CDP) with OST main 6fea3bae on linuxlt (ost-test1). Each acceptance criterion is one verified gap. The full entry for each (what Teams does, what OST does, severity, evidence) is in /home/randy/.local/share/ost-remaining/audit/auditD.md, under its D-number, with screenshots and text dumps in audit/shots-D/ (t-* Teams, o-* OST).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 D-01: Calls history: phone-number calls show the formatted number, the "External unfamiliar" badge and Teams' person avatar (Details: number, External badge, only Call enabled, no quick message) instead of "Unknown user", as Teams desktop does it, checked side by side
- [x] #2 D-02: Calls history: a phone-number row's ··· menu is Call back, Remove from view, Add to speed dial, Add contact, Block, Report call (no Chat), as Teams desktop does it, checked side by side
- [x] #3 D-03: Calls app header: the "Calls" title 16 px right of its icon, and the History toggle's filled triangle, as Teams desktop does it, checked side by side
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Research (done in bundles 26304): history row menu jt() = Call back, Chat (canChat), Remove from view, speed dial, Add contact, Block/Unblock (isPstn), Report call; Block posts the blocklist (userSettings/blocklist/manage {add}); a PSTN person is trust UNFAMILIAR/PSTN ("External unfamiliar" PersonWarning16Filled after the name; Details badge "External" on NeutralForeground3, 24 tall, radius 4); header emblem 28 px, title padding; History toggle CaretDown/Right12Filled.
2. Engine: call log rows name a 4: peer by its formatted number (libphonenumber-style display, as the dial pad shows it) and mark it pstn; unit tests.
3. QML CallsView: phone rows (number, trust glyph, Teams' picture for the number), Call button and Call back dial the number, menu without Chat and with Block/Unblock from the blocklist, Details (number, External badge, only Call enabled, no quick message), header spacing and caret.
4. Harness --calls-pstn-test (rows, menu, Details, block/unblock round trip) and spec docs/spec/calls-history.md.
5. Live side by side with Teams (ost-test1) on a test PC; PR, CI, Codex.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built so far: TASK-0355 built the history rows, Details pane, row menus and filters for Teams users and group calls; TASK-0354 places the phone call itself (its connected PSTN call waits on ost-test1's phone number) and shows "+1 805-555-0100" in the call window. Nothing names a 4: (phone) peer in CallsView.qml (names(), faces(), the Details pane and the row menu), so phone rows fall back to "Unknown user".

Research (2026-11-29, Teams 26304 bundles; the Teams web client as ost-test1 in t398's own headless Chrome over CDP; the winpc Teams desktop Calls pop-out captured with PrintWindow, no clicks):
- Call log: targetParticipant {id: "4:+18055550100", displayName: null}; Teams names it "+1 805-555-0100", trust UNFAMILIAR/PSTN.
- Row: picture = a data: SVG, Person20Regular white on mediumturquoise (#48D1CC), the same for every number; trust glyph PersonWarning16Filled (#616161) 4 after the name; aria "+1 805-555-0100 External unfamiliar, Outgoing, ...".
- Menu jt(): Call back, Remove from view, Add to speed dial, Add contact, Block (Unblock when blocked), Report call; Block = blocklist/manage {add:[mri]}, failures only logged.
- Details: picture 70 at 20,61; name 14/700 at 113; External badge (24, radius 4, NeutralForeground3, padding 4/6); buttons 32 at 20,141 with only Audio call enabled; no quick message.
- Report a concern for a phone number adds a Block checkbox (showBlockCheckbox); ticked, Report then blocks.
- Header: emblem 28 x 28 radius 3 at 20; the title's text 16 after it; the History toggle is CaretDown/CaretRight 20 filled drawn at 12.

Live checks (2026-11-29, OST harness build of this branch on linuxlt in its own Xvfb :98, a throwaway config signed in as ost-test1, the virtual mic ost_t398_mic; Teams 26304: the web client as ost-test1 in t398's own headless Chrome, and winpc's Teams desktop Calls window captured with PrintWindow):
- --calls-pstn-test: header emblem [20,16,28,28,r3], title x 64, caret-down-20-filled at 22. Pixel compare with Teams (same 1x layout): emblem 88-115 = 88-115, tab indicator 207-257 = 207-257, caret 473-478 vs 473-477, title text top 107 vs 106.
- Row: "+1 805-555-0100 | Outgoing | 4:52 PM", teal picture at the same pixels as Teams (467-496), trust glyph after the name.
- Menu: Call back, Remove from view, Add to speed dial, Add contact, Block, Report call (= Teams, read the same minute).
- Details: name, External badge, buttons chat- org- video- call+, no quick message, picture 70.
- Report a concern offers Block (not once blocked).
- --calls-pstn-block: Block -> menu reads Unblock (blocked true) -> Unblock -> Block. OST's block showed in the service list; Teams web's Block/Unblock changed the same list (read by OST: ["4:+18055550100"], then []). The number was left unblocked.
- --calls-pstn-contact: Add contact opens the form with the number (Teams: "+1 805-555-0100" in Phone, so OST passes the shown number).
Not checked live: Call back and the hover Call placing a real PSTN call (no number given for this task); a phone row in dark or high-contrast theme; a non-US number's formatting (Teams' libphonenumber grouping isn't reproduced for other countries: OST shows the E.164 form).
- (Here the test line's number is written as the reserved example 805-555-0100, digit for digit in each form; the real number stays out of the repository.)
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Phone-number calls in the Calls history now look and behave as in Teams desktop 26304. The header and History heading are placed as Teams places them.

Changes:
- Engine (src/api/chat.rs): CallRecord.pstn for a 4: person. Such a call is named by the number as Teams shows it (phone_audio::phone_display: "+1 805-555-0100"); a caller-ID name in the log is kept.
- Rows (CallsView.qml): Teams' picture for a number (Avatar.phone: Person 20, white on mediumturquoise) and the External-unfamiliar trust glyph after the name. The accessible name carries "External unfamiliar". Hover Call and Call back dial the number, and only with PSTN calling.
- Menu: Call back | Remove from view | Add to speed dial | Add contact | Block | Report call (Teams' jt order, no Chat).
  - Block and Unblock change Teams' block list (userSettings/blocklist/manage), updated locally on success as Teams does.
  - Add contact opens the form with the number; speed dial dials a saved number.
- Details:
  - picture 70 at 20,61; name 14/700 at 113;
  - the External badge (right padding fixed to 6, accessible name "External unfamiliar");
  - buttons 32 at 20,141, with only Audio call enabled for a number and no quick message;
  - the box, divider and card placed as Teams places them.
- Report a concern: Teams' Block checkbox for a number not yet blocked; ticked, it blocks after the report is sent.
- Header: emblem 28 x 28 (radius 3) at 20, the title's text 16 after it, the Personal tab 75 wide from 127. History uses CaretDown/CaretRight 20 filled at 12.
- Settings ▸ Privacy no longer toasts for block-list changes made elsewhere.
- docs/spec/calls-history.md; i18n ids for Block, Unblock and External unfamiliar.

Tests:
- Unit tests phone_calls_are_named_by_their_number and shows_a_held_number_as_teams (cargo test --lib phone: 12 passed).
- Harness --calls-pstn-test (with --calls-pstn-block, -block-only, -unblock, -contact), run live on linuxlt as ost-test1 and compared with Teams web (CDP) and winpc's Teams desktop Calls window.

Not verified live: placing a real PSTN call from Call back; dark and high-contrast themes for phone rows; formatting of non-US numbers (shown in E.164).
<!-- SECTION:FINAL_SUMMARY:END -->
