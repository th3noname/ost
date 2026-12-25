---
id: TASK-0969
title: >-
  A message with a Loop component whose pictures cannot upload comes back with
  the component as a link, not the live component
status: To Do
assignee: []
created_date: '2026-12-22T04:20:00Z'
labels:
  - compose
  - send
  - loop
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the 0.6.1 send-path hotfix (#851, Codex). A rich message with pasted pictures and a Loop component whose picture upload fails comes back to its chat (0.6.1). The box cannot take the component back: its compose LoopCard always makes a new component (componentUrl "" in compose mode, onCreated replaces url and itemId), so 0.6.1 returns the component as its sharing link after the text, on its own line, with the status "Couldn't send the picture. Your Loop component is in the message as a link." The link is the component's own sharing link, made when the component was (composeLink, or Link settings via composeRelink); the message send grants nothing more, so whoever could open the component can open the link. Sending it again therefore posts a link, not the live component card (properties.cards). Restore the live component instead: a returned state for the box's Loop card that shows the existing component by its URL (as the edit box's mode "edit" does) and sends that URL and card id; a loop field on the kept draft (Draft, saved_draft, setDraftOptions so a removal sticks, loadDraft) for a chat that is not open. Parity target: what Teams desktop 26334.1703.5459.7547 does when an upload fails with a Loop component in the box; check that first (needs a Teams slot).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Teams 26334's behaviour when a picture upload fails with a Loop component in the box is recorded
- [ ] #2 A message whose pictures cannot upload comes back with its Loop component as a live component in its box (or its kept draft when the chat is not open), and sending it again sends the component card, as Teams does
- [ ] #3 A component removed from the returned box stays removed through draft saves
- [ ] #4 Tests, red-drilled
<!-- AC:END -->
