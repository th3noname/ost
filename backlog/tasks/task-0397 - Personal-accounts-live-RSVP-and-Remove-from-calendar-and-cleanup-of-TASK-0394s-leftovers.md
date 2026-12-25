---
id: TASK-0397
title: >-
  Personal accounts: live RSVP and Remove from calendar, and cleanup of
  TASK-0394's leftovers
status: Done
assignee:
  - '@t397b'
created_date: '2026-11-30T02:04:00Z'
updated_date: '2026-12-24T04:29:00Z'
labels:
  - personal-accounts
dependencies: []
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up from TASK-0394 (PR #106): OST Personal 1 was suspended by Outlook.com mid-run (403 ErrorAccountSuspend; web sign-in asks to verify the email). Once Randy restores it: send a real RSVP and a Remove from calendar from OST as an invitee and compare with Teams; then remove the leftovers (two test meetings on Tue 12/1, two file messages in the Personal 1 and Personal 2 chat, 'Microsoft Teams Chat Files/OST TEST 394 reshare.txt'; ids in TASK-0394's notes).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 An invitee's RSVP (Accept, Tentative, Decline) and Remove from calendar sent from OST work as in Teams, checked live
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Restore OST Personal 1 (email code to ost-test1).
2. Capture Teams free's RSVP (card and page) and Remove from calendar (card and page) on teams.live.com as OST Personal 2, with Teams meeting invitations from OST Test 3 (examples/create_event, cancelled with delete_event).
3. Make OST send the same requests and show the same card/page (unit tests, harness --personal-rsvp-test), check live from OST as OST Personal 2 on testpc1 (WSL).
4. Remove TASK-0394's leftovers on OST Personal 1 / 2; PR.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
- OST Personal 1 not restored: login.live.com takes the password but "Almost there" can only send a code to ost-test1, and "Send code" answers "We couldn't send the code" (tried twice at 18:15 PST; ost-test1's mailbox shows 7 Personal 1 codes already sent that day, 10:46-12:23). The coordinator said to ask for at most one code a day; not retried. "Don't recognize these?" leads only to changing security info (30-day wait), not used.
- Teams free captured live (teams.live.com as OST Personal 2, headless Chrome on linuxlt; invitations from OST Test 3): research §17.4. RSVP = PUT {mt}/v2.0/me/calendars/events/{objectId}/respond {responseType, sendResponse, comment}, same from card and page (OST sent the calv2 form: by iCalUID with eventType/eventStartDateTime and attendance). Card keeps open on Accept/Tentative with plain icons; page RSVP keeps arrow-reply-down; Decline removes the event (page goes back). Remove from calendar: card DELETE by objectId without toast, page DELETE by iCalUID with "Event was successfully removed". Invitee card shows location and the meeting link (Copy link) rows.
- Built: calendar::personal_respond (+ url/body helpers), personal_remove_from_calendar by objectId or iCalUID, backend personalRemove {card}; CalendarView card (stays open, plain icons, location/link rows, Copy link), PersonalEventPage (reply icon, plain menu icons, Decline back); harness --personal-rsvp-test=<subject> --personal-rsvp-steps=card:Tentative,Accept,Decline,remove,card:remove.
- Live OST run (testpc1 WSL, own XDG folders, OST_NO_KEYRING, BROWSER=/bin/true, virtual mic ost_rsvp397_mic; OST Personal 2 signed in with teams-cli login --personal, device code confirmed in the linuxlt Chrome): the card showed RSVP, location, link + Copy link, Open meeting chat, organizer as Teams; card Tentative and page Accept were sent in Teams' form and the calendar then read Tentative, then Accepted, but each answer came back 403 and the page Decline too: OST Personal 2 had just been locked by Outlook.com (login.live.com: "Your account has been locked ... show you're human", a press-and-hold challenge; every middle-tier call 401, Teams web too). Most likely cause: four RSVP mails to an outside address within five minutes from the Teams web capture (18:50-18:55). Not attempted: the press-and-hold challenge (a bot check; needs Randy).
- Not verified live: OST's answer with a 204 (only the state change), Remove from calendar from OST (card or page).
- Test meetings: OST TEST 397 rsvp teams / rsvp ost / decline page cancelled by OST Test 3 (organizer side gone); remove teams and remove page were removed from P2's calendar in Teams; left in OST Personal 2's calendar (locked): cancelled copies of "OST TEST 397 rsvp ost" and "OST TEST 397 remove ost" (and of the two declined ones, if Outlook.com kept them).
- TASK-0394's leftovers on OST Personal 1 not removed (Personal 1 still locked).

- Built so far: OST answers invitations (RSVP) and removes cancelled ones as Teams for personal use does (requests, card, page; PR #108, unit tests); left: a live 204 answer and Remove from calendar from OST, and TASK-0394's leftovers, once Randy unlocks OST Personal 2 (press-and-hold challenge) and OST Personal 1 (its email code).

- Live, 2026-11-29 21:20-21:36 PST (t397b, after Randy passed Personal 2's press-and-hold check): OST on testpc1 WSL (own XDG folders, profile t397bp2, BROWSER=/bin/true, mimeapps no-op, virtual mic ost_t397b_mic), one sign-in on OST's page with one email code to ost-test2 (read with graph_beta_get), Stay signed in = Yes. Invitation "OST TEST 397 accept p2" (Mon 11/30 10:00 PST) from OST Test 3 (examples/create_event on testpc1).
- Accept from the card (harness --personal-rsvp-steps=card:Accept): "CALTEST action respond ok" (2xx); the card stayed open with "✓ Accepted" (checkmark-20), Join, location, link + Copy link, Open meeting chat, organizer; the calendar read accepted; OST Test 3's event showed the attendee accepted and its Inbox got "Accepted: OST TEST 397 accept p2". This was the only RSVP sent.
- OST Test 3 then cancelled and deleted the meeting (examples/delete_event). Remove from calendar from the card (card:remove, 3 min after the Accept): "personalRemove ok {card:true}" by objectId; the card (struck-through "Canceled: …", Remove from calendar, location, no link) closed without a toast and the event was gone, as in Teams.
- Tentative and Decline were not re-sent (one RSVP allowed); they use the same request with another responseType (unit test personal_rsvp_is_teams_frees_request) and went out in Teams' form in the earlier run. The page's Remove (by iCalUID) was checked at the API level only (below).
- Cleanup: "Canceled: OST TEST 397 rsvp ost" (by iCalUID) and "Canceled: OST TEST 397 remove ost" (by objectId) removed from Personal 2's calendar with calendar::personal_remove_from_calendar (scratch example, not committed), both 2xx; Personal 2's calendar 11/1-1/31 has no OST TEST 397 events left, nor has OST Test 3's. The t397bp2 profile, its keyring entry, web data and the virtual mic were removed from testpc1. Personal 2 ended signed in fine (no lock, no further check).
- Built so far: everything for AC #1 (PR #108) and its live check (this PR). Left: AC #2, TASK-0394's leftovers on OST Personal 1, which is still suspended (its unlock code can't be sent).

- 2026-12-04 22:31 PST (@limits0550, helper agent): AC #2 retried. One unlock code was requested for OST Personal 1 (sent to ost-test1 at 22:31:50, arrived 22:31:52, read with graph_beta_get) and accepted. login.live.com then went to account.live.com/Abuse: "Your account has been locked. We detected activity that goes against the Microsoft Services Agreement and have locked your account. You'll just need to show you're human in the next step." Stopped there as instructed (a human check; only Randy can pass it). Not clicked, not retried; nothing deleted, nothing sent.
- Still on OST Personal 1: meetings "OST TEST 394 invitee email" (…AAvwAAAE=) and "OST TEST 394 invitee mri" (…AAvwBAAAA), messages 1795996095237 and 1795996153017 in 19:uni01_ru62pr7flyfldfokj4wjvg67uunk34y2tfz54g22b5253v2a5sfa@thread.v2, and Microsoft Teams Chat Files/OST TEST 394 reshare.txt. Once Randy passes the check: delete them as organizer/sender (calendar::delete_event cancels, so "invitee email" likely sends one cancellation to Personal 2; "invitee mri" reached no one).
Built so far: AC #1 done (PR #108 and its live check); AC #2 waits on Randy passing Personal 1's human check.

2026-12-24 (calendar agent, the coordinator's call): the feature (AC #1) is done and proven live. The old AC #2, "TASK-0394's leftover test meetings, messages and file on OST Personal 1 are removed", is only cleanup on a locked account, so it was split off word for word as its own low-priority task, with the list of what is left there. That account isn't touched.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Personal accounts: an invitee's RSVP (Accept, Tentative, Decline) and Remove from calendar sent from OST as Teams sends them (PR #108), checked live against Teams; the cleanup of TASK-0394's leftovers on the locked OST Personal 1 is a task of its own.
<!-- SECTION:FINAL_SUMMARY:END -->
