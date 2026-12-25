---
id: TASK-1049
title: Tests, code and docs use a reserved example phone number, not a dialable one
status: Done
assignee:
  - '@shell-agent'
created_date: '2026-12-24T02:51:00Z'
updated_date: '2026-12-24T09:08:00Z'
labels:
  - tests
  - hygiene
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Tests, doc comments, specs, mocks and task notes use a real line's number (in its +1, 4:+1, ten-digit and other forms) as their example phone number. It is a dialable number. Replace it everywhere with a reserved example number (+1 805-555-0100 and the 555-0100 to 555-0199 range, which are not assigned), keeping each test what it tests (the same digit counts and forms: with and without +1, extensions, *67, a trailing x). Found 2026-12-24 in TASK-0610's new test, which already uses +1 805-555-0100. At the time: src/identity.rs, src/calling/{roster,phone_audio,outgoing}.rs, src/api/chat.rs, desktop/src/backend_helper_tests.rs, desktop/tests/people_picker.test.mjs, desktop/qml/CallsView.qml and PeoplePane.qml, docs/spec/calls-history.md, and the notes of several tasks.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 No file in the repository holds the dialable number in any form; the forms are listed only in the local note ~/.cache/ost-agents/shell/1049-number-forms.txt
- [x] #2 Every changed test still passes and still covers the same input forms
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- 2026-12-24 shell: code, tests and docs (branch task-1049-reserved-number, b81b5ea9b): every form replaced digit for digit with +1 805-555-0100 (4:+18055550100, 8055550100, (805) 555-0100, 805 555 0100, 555-0100, 5550100, the *67, ext and trailing-x forms, the nine-digit +1805555010 and 805555010 prefixes). 10 files.
- Task notes (in the same pull request): seven tasks' notes, one description and one final summary hold it in the same forms, through the CLI; each of those notes now says the number is written as the reserved example. This task's own description no longer names it.
- AC #2 evidence: GitHub harness-tests 51521007933 at b81b5ea9b green (781 + 128 + 4209 + 10 pass, 0 fail); node people_picker.test.mjs passes; rustfmt clean. Clippy: run 51524528164.

- 2026-12-24 (collection): #927 merged at 07:47 UTC (a58c58d7b). AC #1: a count of the listed forms over main's whole tree (git grep -lFf the local list, origin/main ad9543e80) finds 0 files. AC #2: the evidence above (harness-tests 51521007933, node people_picker.test.mjs).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Every test, code comment, doc and task note that held a dialable phone number now uses the reserved example +1 805-555-0100, digit for digit in each form, so tests still cover the same inputs (#927). A count of the forms over main's tree finds none; the forms are listed only in a local file, never in the repository.
<!-- SECTION:FINAL_SUMMARY:END -->
