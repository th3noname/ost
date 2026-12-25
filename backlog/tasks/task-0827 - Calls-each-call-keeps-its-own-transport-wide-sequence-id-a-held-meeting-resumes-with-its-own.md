---
id: TASK-0827
title: >-
  Calls: each call keeps its own transport-wide sequence id (a held meeting
  resumes with its own)
status: Done
assignee:
  - '@calls-agent'
created_date: '2026-12-15T11:57:00Z'
updated_date: '2026-12-24T07:17:00Z'
labels:
  - calls
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The id of the transport-wide sequence extension, which our RTP packets are stamped with and the processor's are read by, is process-wide (twcc::CURRENT_ID). A session sets it when it starts, and every session's end resets it to 3. A meeting answered after a lobby move uses id 5. If a 1:1 call is answered while that meeting is on hold and then ends, the meeting resumes stamping and reading id 3. The processor then finds no sequence numbers to give feedback on, and we record none of its packets, so our send-side estimate starves and the processor can't size the video it sends us. Found while reviewing #640, which has 1:1 calls set the id too.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each call session stamps its RTP packets and reads the peer's transport-wide sequence with the id it negotiated, whatever other calls start or end meanwhile
- [x] #2 The process-wide id and its reset when a call ends are gone
- [x] #3 Tests: a second call with another id, started and ended, leaves the first call's id alone; a 1:1 call that ends while a meeting is held leaves the meeting stamping and reading its own id
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. twcc::sequence_number and send_bwe::add_extension take the call's id; SendSide carries it (send_bwe::shared(id)); the receive loop's RecvCtx carries twcc_id.
2. Remove twcc::CURRENT_ID, extension_id/set_extension_id, the set at session start and the reset in Drop.
3. Tests: two calls at once each stamp/read their own id; a 1:1 call answered and ended while a meeting is held leaves the meeting stamping and reading its id; fuzz harness and seeds follow the new signatures.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Closing sweep 2026-12-24: on main (1ae3038bc). Proved by src/calling/webrtc_audio_tests.rs::a_second_call_leaves_the_first_calls_transport_wide_id_alone and ::a_one_to_one_call_ending_while_a_meeting_is_held_leaves_the_meetings_id (audio feature, CI's TEST_FEATURES); no CURRENT_ID, set_extension_id or extension_id() left in src or fuzz.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Each call keeps its own transport-wide sequence id, so a second call or a 1:1 ending while a meeting is held leaves the meeting's id alone (1ae3038bc). The global CURRENT_ID and set_extension_id are gone from src and fuzz. Proved by two webrtc_audio_tests in CI's audio feature run.
<!-- SECTION:FINAL_SUMMARY:END -->
