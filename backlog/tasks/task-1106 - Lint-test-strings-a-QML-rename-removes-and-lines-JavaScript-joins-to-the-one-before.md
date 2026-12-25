---
id: TASK-1106
title: >-
  Lint: test strings a QML rename removes, and lines JavaScript joins to the one
  before
status: Done
assignee:
  - '@claude'
created_date: '2026-12-24T15:25:00Z'
updated_date: '2026-12-24T15:36:00Z'
labels:
  - lint
  - ci
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Two kinds of breakage that qmllint and the QML tests miss, both found late in the registry lint rounds:

- Rust and node tests read QML files as text (include_str!, readFileSync). A rename that changes no behaviour fails them, and only harness-tests or the node tests show it, late (#929: account_files.rs; lint round 3c: draft_keys.test.mjs).
- A line starting with "(", "[" or a backtick joins the line before it in JavaScript: `copilotSent = true` then `(host.item as WebApp).send(...)` calls true(...), with no qmllint finding (Codex on #929).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 tools/lint/qml_text_strings.py lists each string a Rust or node test reads that a QML file it names had at the base and no longer has; a string still in another QML file the test names is a notice only; exit 1 on a hit
- [x] #2 tools/lint/asi_paren.py lists each QML/JS line that JavaScript joins to the line before; exit 1 on a hit
- [x] #3 Both have unit tests with the real red examples (#929's link_gate.rs and SearchView.qml lines, round 3c's draft_keys.test.mjs), and the checker flags round 3c's broken state
- [x] #4 lint.sh runs them (asi_paren in qml; qml_text_strings as the new qmltext part, in CI's Changed files job, which has the base's history)
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Two lint checks for breakage that qmllint and the QML tests miss.

- tools/lint/qml_text_strings.py: for each Rust or node test that names QML files, every string literal (8+ characters) that one of those files had at the base and no longer has. A string still in another QML file the test names is a notice only. Rust lexer: comments, char literals, lifetimes, raw strings. JavaScript lexer: comments, template parts, regular expression literals. Base as task_refs.py: the merge commit's first parent in CI, else the merge base with origin/main.
- tools/lint/asi_paren.py: each QML/JS line starting with "(", "[" or a backtick right after a line that ends an expression, which JavaScript joins to it.
- lint.sh: asi_paren in the qml part; qml_text_strings as the new qmltext part, run in CI's Changed files job, which has the full history.

Tests: test_qml_text_strings.py (8) and test_asi_paren.py (5), using the real red examples: #929's link_gate.rs assert and SearchView.qml line, and round 3c's draft_keys.test.mjs. On round 3c's broken state (b847e190c against 2015da0ac), the checker flags draft_keys.test.mjs:119, :125 and :191. Main and round 3c's final tree are clean. Limit: a test that names more than one QML file gets only a notice when the string is still in another of them (meeting_chat_open.test.mjs names Main.qml too). A hash of binding text, such as qml_rich_text_allow.mjs's ids, is not a string that can be checked this way.

desktop/tests/tst_search_copilot_send.qml: Search's Copilot sends its context and capabilities, then its prompt, each once. Red with #929's first form ("true is not a function").
<!-- SECTION:FINAL_SUMMARY:END -->
