---
id: TASK-1120
title: The form says before Send when a kept series' new repeat will be refused again
status: To Do
assignee:
  - '@calendar-agent'
created_date: '2026-12-24T21:10:00Z'
labels:
  - calendar
  - recurrence
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the 0.6.5 merge-back (coordinator, 2026-12-24): a series read from Graph keeps its own rule while its unit and weekdays stay (SeriesKept.marked, TASK-1065), so after KEPT_REPEAT_REFUSED ("OST can't make this change and keep the series' repeat as it is. Choose a different kind of repeat here, or make the change in Outlook. Nothing was sent.") picking the same kind again is refused a second time. Example: a yearly series (e.g. the fourth Thursday of November) with a count other than 1 on the Outlook path (Outlook's yearly repeats have no count, kept_ews returns None): choosing Yearly again in the form (Custom, or another count) keeps the rule and Send is refused again; Monthly or Weekly is accepted. The form could say so before Send (e.g. in Set recurrence or beside the repeat), instead of the user finding out from a second refusal. Not part of the merge.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Before Send, the form tells that a repeat of the same kind on such a series can't be sent, in words that name what will work (a different kind of repeat, or Outlook)
- [ ] #2 A QML test: a yearly series read with interval 2, Yearly again with another count, the form shows the note before Send; with a different kind no note
<!-- AC:END -->
