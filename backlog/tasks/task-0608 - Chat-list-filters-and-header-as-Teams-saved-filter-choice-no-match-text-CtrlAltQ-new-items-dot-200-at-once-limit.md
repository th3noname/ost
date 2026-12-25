---
id: TASK-0608
title: >-
  Chat list filters and header as Teams: saved filter choice, no-match text,
  Ctrl+Alt+Q, new-items dot, 200-at-once limit
status: Done
assignee:
  - '@claude'
created_date: '2026-12-09T01:02:00Z'
updated_date: '2026-12-24T21:24:00Z'
labels:
  - parity
  - desktop
  - chat
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teams (docs/spec/chat-list-and-header.md §1, §2.1, §2.2, §4):
- The chosen pills are saved (updateSimpleCollabStickyFilter, enableSimpleCollabFilterUserPreferences live on) and restored next session.
- A text filter with no match shows "We didn't find any matches." with Clear filters; screen readers hear "Filter active" ("You're all caught up!" is the Unread empty state only).
- Ctrl+Alt+Q toggles the Unmuted pill (its tooltip already names it).
- ··· More list options: aria "More list options. New items to try" and a dot badge while showDotAndBadge is on (first run, at most 7 days).
- New chat / Add people: at most 200 people added at once (250 per group already enforced).

Gap items: docs/parity/gaps-chat-messages.md §A2 (1), §A3 (1), §A4 (2), §A5 (1).

Built so far: pills, combination and overflow (TASK-0045, ChatList.qml:925-1016); Clear filters under the empty result (ChatList.qml:1193-1212); the 250-member checks (NewChat.qml:607-622).

Priority from the gap list: P2. Created by the 2026-12-08 parity audit of docs/parity/gaps-chat-messages.md.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The pill choice is saved where Teams saves it (clientPreferences simpleCollabStickyFilter, on the device: Teams 26304 doesn't roam it between clients, measured 2026-12-09) and restored on the next start
- [x] #2 A text filter with no match shows Teams' "We didn't find any matches." with Clear filters and announces "Filter active"
- [x] #3 Ctrl+Alt+Q toggles Unmuted
- [x] #4 The new-items dot and aria label follow Teams' first-run rule
- [x] #5 Adding people at once follows Teams 26304: it has no 200-at-once check or message, only the 250-member group limit, which OST already enforces (bundles and live config, 2026-12-09)
- [x] #6 Compared side by side with Teams desktop on testpc1/testpc2
- [x] #7 These gaps, reopened from Done in the 2026-12-08 recheck, are closed and checked against Teams desktop: tags aren't searched (result kinds person/chat/channel/team/dl, NewChat.qml:691-699)
- [x] #8 New items ▾ has New community where Teams shows it (enableCreateEngageCommunityEntryPoint; check the live flag)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Measure Teams 26304 (Teams web as OST Test 3, Teams desktop on testpc2 as OST Test 2, the bundles and live config)
2. Sticky pills as Teams' clientPreferences simpleCollabStickyFilter, restored at start
3. No-match state, "Filter active", results announced; Ctrl+Alt+Q
4. New-items dot and "Try it" badge by Teams' first-run rule
5. The 200-at-once limit: check the bundles
6. Tags in New message's To; New community where Teams shows it
7. --chat-filters-check harness, spec, live runs
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- Measured on Teams web (OST Test 3), Teams desktop 26304 on testpc2 (OST Test 2) and in Teams 26304's bundles and live config; written up in docs/spec/chat-list-and-header.md §2.1, §2.2 and §4.
- 2026-12-09: AC #1 and #5 were reworded to match Teams 26304 as measured (the coordinator's rule for AC text that contradicts Teams). Teams keeps the sticky filter on the device (localStorage on the web, its local preferences on desktop), so a choice doesn't show in another client. Teams has no 200-at-once check, string or setting; only the 250-member roster limit exists (NewChat.qml already enforces it).
- AC #8: on Teams desktop 26304 as OST Test 2 (2026-12-09), New items ▾ lists New message, New message in new window, New channel, New storyline post, Join team, New team, Join communities and New section, with no New community (enableCreateEngageCommunityEntryPoint is off here). OST shows none either.
- AC #7 (tags in To) is still open: it needs Teams measured with a tag; both Teams PCs were busy.

- AC #7: New message's To finds tags. Live on testpc1 as OST Test 3 (2026-12-10, --chat-sections-check): "OST test" lists "OST test tag (OST Test Team)" with "1 person will be added", and picking it puts OST Test 1 on the To line, as on Teams desktop 26304 (testpc2, OST Test 2, 2026-12-09).

- 2026-12-15 04:49 UTC, live (testpc2 WSL, OST Test 2, --chat-filters-check, 0 failures):
  - a text with no match shows "We didn't find any matches.", the list is named "Filter active" and "0 results" is announced (#2);
  - Unread is kept on the device and restored (#1);
  - Ctrl+Alt+Q toggles Unmuted and back (#3).
  - The new-items dot (#4) was only logged: false for OST Test 2, which has visited Settings, as Teams' first-run rule says. The dot's first-run case wasn't seen, so the task stays In Progress until a fresh profile shows it.

- 2026-12-24 (test-infra, closing check on main c086318e5): AC #4 unticked. The rule is built (ChatList.qml newItemsToTry: firstTimeOptedInAt within 7 days and Settings not visited gives the dot and "More list options. New items to try"), but no test exercises it and live only the no-dot case was seen (OST Test 2 has visited Settings), as the 2026-12-15 note says. It needs a fresh profile inside its first 7 days, or a QML test that sets firstTimeOptedInAt and hasUserVisitedSettings and checks the dot and the name. ACs #1-3 and #5-8 have their evidence above.

- 2026-12-24 (test-infra, on main 8372797ac): AC #4 has its test now. desktop/tests/tst_chat_list_new_items.qml (63afd8d28, on main) sets simpleCollabUserSettings and checks the ··· button's dot and its name, as Teams 26304's first-run rule (firstTimeOptedInAt within 7 days and Customize view not yet opened): within 2 days and not visited, the dot shows and the name is "More list options. New items to try"; visited, after 8 days, or never opted in (no value, "0", null), no dot and "More list options".
  - Base (GitHub, qml-tests chat_list_new_items), run 51669069810: drill-verdict "BASE OK: 4 ran, 0 failed".
  - Drill: ChatList.qml's newItemsToTry with 9 days instead of 7, run 51669077275: "RED: qmltestrunner::ChatListNewItems::test_after_7_days_no_dot" (5 passed, 1 failed).
  - Live, only the no-dot case was seen (OST Test 2 has opened Customize view, 2026-12-15); the dot's own case is covered by the test, as the 2026-12-24 note asked.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The chat list's filters and header behave as Teams 26304's: the pill choice is kept on the device where Teams keeps it, a filter with no match shows Teams' text with Clear filters and announces Filter active, Ctrl+Alt+Q toggles Unmuted, adding people follows Teams' 250-member limit with no 200-at-once message, New items has New community where Teams shows it, and the earlier gaps (tags, result kinds) are closed and compared with Teams desktop on the test PCs. The ··· button's new-items dot and its name follow Teams' first-run rule (7 days from opting in, until Customize view is opened), with a QML test and a red drill (runs 51669069810 and 51669077275).
<!-- SECTION:FINAL_SUMMARY:END -->
