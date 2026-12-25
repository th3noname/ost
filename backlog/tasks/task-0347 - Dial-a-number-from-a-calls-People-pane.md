---
id: TASK-0347
title: Dial a number from a call's People pane
status: Done
assignee:
  - '@claude'
created_date: '2026-11-27T07:35:00Z'
updated_date: '2026-12-24T06:25:00Z'
labels:
  - calls
dependencies: []
priority: low
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up to TASK-0345. Teams' 'Invite someone or dial a number' picker lists the number the typed text reads as (e.g. '+167883782', External) first and rings that number into the call (a 4:+number participant). OST's call People pane lists people only. Calling real phone numbers in tests is allowed (user, 2026-11-27). Ringing a number out needs PSTN calling for the test account: Teams Phone Standard is on (trial, Enterprise Voice), but the tenant has no calling plan, Operator Connect or Direct Routing yet.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Typing a number in a call's People pane shows Teams' number row and picking it rings that number into the call, verified with a test phone number
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Research Teams 26304 bundles (people picker PSTN source 869978/r_data-resolvers-people-picker pstnUser, 830060 PhoneNumber, 8286 normalizer) and Teams desktop 26334 on testpc1 / Teams web as ost-test1: which rows the picker lists for typed text, and the request when a number is picked.
2. teams-cli: DialPlan::picker_number (keypad letters, extension, dial plan, libphonenumber display for North American numbers) with the measured cases as tests.
3. Desktop: PeoplePane number row first (phone picture, number, External badge) when PSTN calling is allowed; placeholder "Type a name" otherwise; invite_to_call takes 4: ids (teamsidentity lookup first; escalation chat includes the number; never added to an existing chat); roster/tile phone picture and number name.
4. Live: OST (ost-test1) in a 1:1 call with OST Test 2 dials the coordinator-approved test number from People; compare request and rows with Teams.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- 2026-11-27: the user corrected an earlier note: real phone numbers are NOT off limits for tests. Open question to the user: which number to ring, and whether to add a calling plan (purchase/trial) so the test account can dial out.

- 2026-11-27: calling plan bought (Teams Domestic Calling Plan 120 min, assigned to ost-test1). ost-test1 still needs a phone number assigned (in progress).

- 2026-12-05 (@limits0550): Known limit, blocked outside our control: a connected call to a number needs ost-test1's phone number, still pending Microsoft's identity (KYC) check (see TASK-0354). The People pane number row isn't built yet either. Documented in CHANGELOG [Unreleased] Known limits and docs/help/calls-and-devices/make-a-call.md.

- 2026-12-06 research (Teams desktop 26334 on testpc1 with WebView2 CDP, Teams on the web in a headless Chrome on linuxlt, both as ost-test1 in a 1:1 call with OST Test 2 on testpc2's Teams; Teams 26304 bundles):
  - The call's people picker (calling-roster Xo, addToCall filters) includes the Pstn source only when isPSTNEnabled; then the placeholder is calling meeting_add_people_or_dial_placeholder ("Invite someone or dial a number"), else search_filterPlaceholderFromText ("Type a name", k1lrv3fdh).
  - The PSTN row (869978 pstnLookupHelper, then the pstnUser resolver: PhoneNumber.tryParse with the dial plan normalizer, toMRI / toString INTERNATIONAL) comes first for ANY typed text: letters become keypad digits ("OST Test 2" is 4:+167883782, the task's example), the dial plan normalizes ("8055550100" is +18055550100, "1" is +11, "011441234567" is +441234567), an extension stays apart without normalization ("8055550100 ext 5" is 4:8055550100;ext=5, shown "(805) 555-0100 ext. 5"), text that isn't a number stays as typed ("john.doe" is 4:5646.363 shown "564-6363"; "a@b.com" is 4:2@2.266). 41 typed texts were recorded with their data-tid ids and texts; they are the unit test.
  - The row (Teams web DOM): 50 tall, the phone picture (person glyph, white on mediumturquoise, viewBox -6 -6 32 32) 32 px at 12,9, the number 14/400 #424242 at 60,11.5, Teams' External trust badge (24 tall, #616161, person-warning 16 filled, "External", aria "External unfamiliar") 4 after it; no second line.
  - Picking it: GET {mt}/beta/phone/numbers/{E.164}/teamsidentity (404 "Phone is not found"), then POST {conv}/add with the same body as a person's invite (TASK-0345) with to [{id: "4:+18055550100", participantId}] and groupChat {threadId: 19:cf0fbb1a40c54d228be1567bbf0b0bf2@thread.v2}: the group chat with ost-test1, OST Test 2 and the number as a member (Teams desktop made it, Teams web reused it). CallingAddParticipantService never adds a number to an existing chat (g = !isPstn && ...). The number joined ("Currently in this call (3)": OST Test 1 Organizer, +1 805-555-0100, OST Test 2).
- Implemented: teams-cli DialPlan::picker_number (keypad letters, extension, dial plan, North American display; another country's grouping needs libphonenumber metadata, so it shows as E.164; the phonenumber crate was tried and dropped because it pulls in unmaintained crates the advisory gate refuses), api::directory::phone_teams_identity, group chats with 4: members, a 4: participant's roster name; desktop picker_phone_number, invite_to_call for 4: ids (teamsidentity first), the escalation chat with the number, no chat add for a number in a group call; PeoplePane number row and "Type a name" without PSTN calling; phone picture in roster rows and tiles; a group call's roster stays one list with an attendee in it (the number joins as one; Teams keeps "Currently in this call").
- Found live: a 1:1 call placed from its chat had no peer id or thread at invite time, so the escalation had no peer (a person invite would hit it too); the peer now comes from the placed call's 1:1 chat (one_to_one_peer).
- Live on linuxlt (OST harness as ost-test1, profile spatest; OST Test 2 answering on testpc2's Teams): --invite-test=8055550100 --invite-first gave the row "phone 4:+18055550100 +1 805-555-0100" and the placeholder "Invite someone or dial a number"; the probes match Teams for "OST Test 2", "ost test", "john.doe", "8055550100 ext 5", "805.555.0100", "abc", "1" and "*123#" ("+44 20 7946 0000" shows +442079460000: the known grouping gap). Picking it: teamsidentity none, OST reused Teams' chat 19:cf0fbb1a..., POST add 202 Accepted, the "Calling..." row and tile with the phone picture, then "the person invited joined the call" and the roster "Currently in this call (3)" in Teams' order.
- Calls went only to the coordinator-approved test number ((805) 555-0100): twice from Teams (desktop, web) and twice from OST, each ended within about a minute (the number removed or every Teams user left).
- Dial pad recheck (--call-number=8055550100, a QML-only harness): a 1:1 call to the number still gets 403 "Get Outbound routing - No viable path", since ost-test1 still has no number of its own (the dial pad task's known limit stays). Ringing a number into a call doesn't need it. CHANGELOG Known limits and docs/help make-a-call updated.
- (Here the test line's number is written as the reserved example 805-555-0100, digit for digit in each form; the real number stays out of the repository.)
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
A call's People pane dials numbers as Teams does: "Invite someone or dial a number" lists the number the typed text reads as first, and picking it rings that number into the call.

**Research** (Teams 26304 bundles; Teams desktop 26334 on testpc1 and Teams on the web as ost-test1, network captured): the picker's PSTN source shows a number row for any text when PSTN calling is allowed (keypad letters, dial plan, extensions, libphonenumber display; "OST Test 2" is +167883782); otherwise Teams says "Type a name". Picking it asks the number's Teams identity (teamsidentity), then POSTs the conversation's add with the person invite body and the number's 4: id; a 1:1 call escalates into the group chat that has the number in it; a number is never added to an existing chat.

**Changes**
- teams-cli: `DialPlan::picker_number` (the row's id and text), `api::directory::phone_teams_identity`, group chats with `4:` members, a `4:` participant's roster name.
- Desktop: `pickerPhoneNumber`; `inviteToCall` takes numbers (Teams user lookup first); escalation finds or makes the chat with the number; PeoplePane's number row (phone picture, number, External badge) and "Type a name" without PSTN calling; phone picture in roster rows and tiles; a group call's roster stays "Currently in this call" with an attendee in it.
- Fixed on the way: a 1:1 call placed from its chat had no peer id at invite time, so escalation failed; the peer now comes from the call's 1:1 chat.
- Harness: `--invite-first`, `--invite-probe=…`, `--call-number=…`.

**Live** (OST as ost-test1 on linuxlt, OST Test 2 on testpc2's Teams, the coordinator-approved test number): the row and 9 probes match Teams; picking it reused Teams' chat, the add returned 202, "Calling..." showed, the number joined and the roster read "Currently in this call (3)" in Teams' order. Side-by-side screenshots of the row in OST and Teams on the web.

**Tests**: phone_audio `the_people_pickers_number_row_is_teams` (41 cases measured in Teams), outgoing `invitations_are_teams` (the captured number request), chat `group_chats_need_two_distinct_members`, directory `a_numbers_teams_identity_is_its_users_mri`, roster `a_phone_number_is_named_as_teams_names_it`, desktop `a_number_invited_into_a_call_is_a_chat_target_as_teams`, `a_one_to_one_calls_peer_comes_from_its_chat_when_it_has_no_id`.

**Left as is**: a number outside North America shows as E.164 ("+442079460000"), where Teams groups it with libphonenumber's metadata ("+44 20 7946 0000"); the id and the call are the same. A 1:1 call to a number from the dial pad still gets "No viable path" until ost-test1's own number clears Microsoft's identity check (TASK-0354); ringing a number into a call doesn't need it.
<!-- SECTION:FINAL_SUMMARY:END -->
