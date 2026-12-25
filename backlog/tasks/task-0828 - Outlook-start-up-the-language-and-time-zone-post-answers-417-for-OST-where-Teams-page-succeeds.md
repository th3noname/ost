---
id: TASK-0828
title: >-
  Outlook start-up: the language and time zone post answers 417 for OST, where
  Teams' page succeeds
status: To Do
assignee: []
created_date: '2026-12-15T12:21:00Z'
updated_date: '2026-12-25T02:54:00Z'
labels:
  - calendar
  - outlook
  - bug
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
#597 (TASK-0809) makes Outlook's start-up before OST's first Outlook request, as Teams' hosted calendar boots: StartupData, and when it names a language/time-zone error, the language and time zone post (owa/lang.owa?app=Calendar, saveLanguageAndTimezone=1), then StartupData again. On OST Test 5's first run (2026-12-14 08:13 UTC) StartupData answered 204 with OwaInvalidUserLanguageException and OST's post answered 417 Expectation Failed (no X-OWA-Error); the mailbox worked all the same (every action 200 after it). The post on its own (the harness's --cal-outlook-language=1, 2026-12-15 12:04 UTC, test5, cal33 = #597 at e3e54eeb7) answered 417 again, with the start-up's cookies (ClientId, OIDC, SuiteServiceProxyKey, UC), the body as the page writes it (localeName=en-US&tzid=America/Los_Angeles&saveLanguageAndTimezone=1), Accept, Accept-Language and the page's canary placeholder (no X-OWA-CANARY cookie was set). Graph's mailboxSettings now read the same for test5 and for OST Test 6 (set up by Teams on the web): timeZone Pacific Standard Time, language en-US (English (United States)), so the 417 left nothing visibly unset. Teams' own post was never captured (the hosted calendar's first boot happens as Teams on the web loads, before a capture attached); OST Test PK (never opened in Outlook) couldn't be used: OST's sign-in for it needs its MFA, and ost-signin's run didn't complete (2026-12-14 and 2026-12-15).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Teams' own lang.owa request (headers, cookies, body) captured on a mailbox never opened in Outlook, from before Teams on the web loads
- [ ] #2 OST's post matches it and answers 2xx on a fresh mailbox
- [ ] #3 Graph's mailboxSettings show the time zone and language saved after OST's first run
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
What the 417 costs (calendar agent, 2026-12-23, from main's outlook_boot and the runs above):
- Seen so far: nothing. On OST Test 5 the post answered 417 twice, yet every Outlook action after it answered 200, and Graph's mailboxSettings read the same time zone and language as OST Test 6's (set up by Teams on the web). OST logs a warning ("Outlook refused the language and time zone post"), asks StartupData again and carries on.
- The cost if a mailbox really stays without them (not seen yet): StartupData keeps naming the language error, the start-up gives up after its four tries (about 6 s), and the first Outlook request waits for it (never more than 15 s), again every 5 minutes. Every Outlook action then answers an empty 204, which OST shows as "Outlook gave no answer (204)": an event's Outlook details (GetCalendarEvent), the week from Outlook (GetCalendarView), Accept/Tentative/Decline (RespondToCalendarEvent), saving an event (UpdateCalendarEvent), Cancel meeting (CancelCalendarEvent), the charm and categories (UpdateItem, UpdateMasterCategoryList), removing an attachment (DeleteAttachment), the groups list (GetUserUnifiedGroups) and Outlook's settings (GetOwaUserConfiguration). That lasts until the mailbox is opened once in Outlook on the web or in Teams' own calendar. This is TASK-0809's symptom on OST Test 3, 4 and 6 before their start-up was made.
- So the open question is the live one (AC #1): Teams' own post on a mailbox never opened in Outlook, to see what OST's lacks (417 is "Expectation Failed"; no X-OWA-Error said why). It needs a fresh test mailbox whose sign-in OST can complete (OST Test PK's needs its MFA). No code changes until that capture exists.

Left as it is: no code until Teams' own post is captured (coordinator, 2026-12-23).
What that capture needs is a fresh mailbox: a test account whose mailbox has never been opened in Outlook on the web, in Teams' calendar or in OST (so its StartupData still names the language error). OST must also be able to sign in to it without anyone's help: no MFA prompt, its password in creds.md for ost-signin. Teams' first boot of the hosted calendar for it must be captured from the very start, with the capture attached before Teams opens the Calendar app for the first time, so that lang.owa's request (headers, cookies, body) and answer are seen. OST Test 5 and 6 are spent (their settings are saved), and OST Test PK needs its MFA. So a new mailbox, or PK without MFA, is the prerequisite.

2026-12-24 (calendar agent), t0828b 19:18 UTC, one read-only Graph GET as ost-test-room through graph-as on testpc1 (winpc's WSL had no Chrome at 19:00): /v1.0/me/mailboxSettings answered HTTP 200 with timeZone null, language.locale null, dateFormat "", timeFormat "", workingHours.timeZone null, userPurpose "room". The room's mailbox still has no saved time zone or language: it is the fresh mailbox TASK-0828's capture needs (never opened in Outlook). Nothing written.

2026-12-24 (calendar agent), on paper before any slot (no sign-in tried; known and guessed kept apart):
1. Can ost-test-room open Teams? Known: creds.md says a Teams Rooms resource account, licence Microsoft Teams Rooms Basic, MFA by an authenticator app (TOTP) whose secret ost-signin reads, so no prompt for a person and no new licence; OST has signed in as the room for calls (the brief's #535 and TASK-0492 slots). Nothing shows the room ever in Teams on the web or desktop. Guessed: that Teams on the web opens for a Rooms-Basic resource account as for a user, and whether that use fits the licence terms.
2. Order and reset. Teams first: AC #1's capture is the reference; OST first would spend the one opening on a post already known to answer 417. Known: Graph's mailboxSettings PATCH writes values. Guessed: that Graph can't write "nothing"; that Exchange PowerShell's Set-MailboxRegionalConfiguration takes $null for Language and TimeZone; that clearing them brings StartupData's OwaInvalidUserLanguageException back. OST Test 5's 417 is no guide (it later read the same settings as Test 6, cause unknown).
3. A capture from before the first page. Exists: graph-as.sh (headless Chrome, fresh profile, in a test PC's WSL, CDP over ssh), ost-signin and cdp-signin.mjs (sign-in with TOTP, stop at any unusual page), netall.mjs (every target, child auto-attach with waitForDebuggerOnStart, so a new frame's first request is seen). Missing: every request and response header and cookies (Network.*ExtraInfo; cookie values reduced to names, Authorization masked, before anything is written), the response body, browser-level attach for new windows, and attaching at about:blank before the first navigation.

Decision (coordinator, 2026-12-24):
1. First the reset on a spent mailbox, OST Test 5: read in Microsoft's docs whether $null is allowed for Language and TimeZone (no slot); write down the old values; clear both with Exchange PowerShell; read back with Graph; one look at StartupData; put the old values back if it doesn't work.
2. If StartupData names the language error again, everything happens on Test 5 (or 6): Teams' capture (AC #1), reset, OST's first run (AC #2, #3). The room isn't needed and stays the reserve, off limits (parity-brief.md: no Outlook, no Teams calendar and no OST calendar as ost-test-room).
3. If the reset doesn't work: stop and tell the coordinator; no new account and no licence without Randy.
4. The netall variant is built beforehand, locally and without an account, against a small test page with an iframe and a pop-up.
The Test 5 slot comes after 0.6.5 and the release after it.
<!-- SECTION:NOTES:END -->
