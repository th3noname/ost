---
id: TASK-0883
title: 'User properties: one shared read, kept for a minute, instead of one per reader'
status: To Do
assignee:
  - '@compose-agent'
created_date: '2026-12-18T16:04:00Z'
updated_date: '2026-12-25T01:01:00Z'
labels:
  - performance
dependencies: []
references:
  - src/api/client.rs
  - src/api/preferences.rs
  - src/api/messages.rs
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-0849's re-measures (2026-12-17, OST Test 2): OST read GET /v1/users/ME/properties 10 times at start (9 of them within a second, one per reader: favorites, personal settings, call accessibility, all properties, reaction preferences, teams order, read receipts, channels layout) and once more with every chat list read (16 times in the 19:05 run). That endpoint drew the run's only HTTP 429 (Retry-After 180 s, 19:08:58 UTC), which held every chat-service call for 144 s. Teams 26304's start-up reads it 0 times.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Readers of the whole user properties (GET /v1/users/ME/properties) asking at once share one request, and a read within a minute of the last one uses its answer
- [x] #2 Changing a user property here (a PUT or DELETE of /v1/users/ME/properties?name=...) makes the next read ask the service again, also when a read was on its way meanwhile
- [x] #3 An account with no properties (404 UserProperties not found) reads as before for every reader; a throttle, a server error or a failed connection isn't kept
- [x] #4 A test holds start-up's readers together to one request, and covers the minute, a write, and the 404
- [ ] #5 A 400 or 403 refusal of the user properties isn't kept: only the 404 (UserProperties not found) is, as in the release-line version (93c482730)
- [ ] #6 A write of the team order or of the recent reactions starts from a fresh read just before it (one request per deliberate action); for the team order the move is applied to the fresh list, both together or neither
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- api::user_props::user_properties: one GET /v1/users/ME/properties for every reader asking while it is on its way, its answer used for a minute (KEPT_FOR); a write through chat_request or chat_request_with of …/users/ME/properties?name=… (counted per account, before sending and when answered) makes the next read ask again; a 4xx refusal (404 UserProperties not found) is kept as its HttpError, a 429, 5xx or failed connection isn't.
- Readers moved: favorites, read_receipts_enabled, personal settings, call accessibility, all_properties, reaction preferences, teams order, the channels layout.
- Tests with their own mock server read each time unless they keep answers (keep_in_this_test), so six existing tests that change a mock between reads stay as they were.
- Tests: start_ups_readers_share_one_read_kept_for_a_minute; no_properties_reads_as_before_and_a_server_error_isnt_kept; only_a_write_of_a_user_property_counts. GitHub: clippy clean, 4434 tests pass.

- 2026-12-24: the 0.6.1 label is removed: this change is in no release (not in release/0.6.4); it is on main since 2026-12-18.

- 2026-12-24 (shell agent): TASK-0883 stays on main only, not in the release line (coordinator, after the winpc measurement: a 0.6.3 start reads the properties 9 times, 1 at about 3 s and 8 within half a second at about 19 s; 4 starts 10 minutes apart and 20 reads 1.4 s apart drew no 429). Main's version takes over from the release-line branch (93c482730): 400/403 not kept, the write count, the fresh read before merged writes. Unexplained: the 09:34 UTC 0.6.5 run's 429 on its 11th properties read (54 chat-service requests in its first minute, against 40 now); a guess, not verified: the limit counts all chat-service requests of the account.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The user properties (GET /v1/users/ME/properties) are read once for every reader asking at once and kept for a minute; a property written here makes the next read ask again. Start-up's readers (favorites, settings, call accessibility, reactions, teams order, read receipts, the channels layout) share one request, and list loads within the minute read none.

Why: TASK-0849's re-measures read the endpoint 10 times at start and once per list read, and it drew the 2026-12-17 run's only 429 (Retry-After 180 s, every chat-service call held 144 s); Teams 26304's start-up reads it 0 times.

Tests: start_ups_readers_share_one_read_kept_for_a_minute, no_properties_reads_as_before_and_a_server_error_isnt_kept, only_a_write_of_a_user_property_counts. GitHub: clippy clean, 4434 tests pass.
<!-- SECTION:FINAL_SUMMARY:END -->
