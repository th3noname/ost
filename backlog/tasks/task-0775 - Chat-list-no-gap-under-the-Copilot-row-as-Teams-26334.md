---
id: TASK-0775
title: 'Chat list: no gap under the Copilot row, as Teams 26334'
status: To Do
assignee: []
created_date: '2026-12-13T17:21:00Z'
updated_date: '2026-12-24T06:06:00Z'
labels:
  - parity
  - desktop
  - chat
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Gold-polish audit, 2026-12-12/13, Teams desktop 26334 on testpc2 (OST Test 2, Light, Chats pill on) beside OST at the same window size.

Teams: Copilot (list-item-metaos-copilot) is 32 tall at y 154 and the next section header (Favorites) starts at 186, right under it. Between sections there is 8 (Favorites ends at 250, Chats starts at 258), and each section's group has padding-top 4, as in OST.
OST: ChatList.qml puts a 4 px spacer under the Copilot row, so Favorites starts at 190 and every section and row below sits 4 px lower than Teams'.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The first section starts right under the Copilot row, as Teams 26334 (no spacer)
- [ ] #2 Compared side by side with Teams desktop 26334 on testpc2
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built so far: the spacer under Copilot is gone. In Teams 26334 (2026-12-15) Quick views starts right under Copilot (y 154 + 32 = 186); OST's matching position wasn't read in the same session, so #1 and #2 wait for the next look.

Closing sweep 2026-12-24: spacer removed on main (f09bcee2c), not proven: #1 OST's first section y never read against the Copilot row's bottom, no test; #2 no recorded side-by-side with Teams 26334.
<!-- SECTION:NOTES:END -->
