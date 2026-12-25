---
id: TASK-1123
title: >-
  A silent sign-in renewal that never answers ends, keeps the sign-in, and is
  tried again
status: In Progress
assignee:
  - '@claude-shell'
created_date: '2026-12-24T22:19:00Z'
updated_date: '2026-12-25T04:23:00Z'
labels:
  - desktop
  - auth
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found reviewing TASK-0838 (2026-12-24, from the code at main 111d9f645): RenewWeb.qml has no onLoadingChanged, so when the renewal's page can't load (offline, DNS, a hotel Wi-Fi's sign-in page, the renderer gone) signInNavigated never comes. Then `renewing` stays true and `renew_page` stays set: renew_sign_in returns early at every ten-minute check until OST is restarted, and a load whose token was refused returns quietly ("overview waits for the sign-in renewal"). The default log shows a renewal's start without an end. In the refused case at start the window shows the chat list kept from the last run (or none), not busy, with nothing saying why and nothing that tries again.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A renewal whose page doesn't load (the main frame's failed load) ends at once, and one that loaded but gives no answer ends after 60 s; an answer after that is ignored
- [x] #2 Such an ending clears the renewal (under way, its page, its pending sign-in), keeps the credentials (being offline never signs anybody out), and logs one WARN outcome line: not renewed (the sign-in page didn't load, or no answer in 60 s)
- [ ] #3 The next ten-minute check starts a renewal again; in the refused case the window says the sign-in couldn't be renewed and is tried again, never an endless load
- [x] #4 A unit test: the page fails, then the next check starts a renewal again; red with the failure ignored (as on main)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
The retry after a refusal, checked in the code (2026-12-24): the refusal's sign-out (end_stored_sign_in: clear_tokens, then Config::forget_account) keeps auth_flow and clears refresh_token_ends, so browser_session() still gives Some and browser_renewal_due() is true (renewal_due(None) is due): the ten-minute check starts a silent renewal again. A unit test pins it on the config as saved and read back after forget_account (config::sign_out_tests, both browser flows).

Since v0.5.0 (renew_page.is_empty() and no failure handler); the coordinator puts it in the next bug-fix release too.

For later, not in this change: OST already watches NetworkManager (desktop/src/net_state.rs, Teams' offline banner through Backend.networkOffline, connectivity over D-Bus). When it goes from offline to online after a renewal ended unanswered, the renewal could be tried at once instead of at the next ten-minute check: a call to renew_sign_in_if_due from that watcher's offline-to-online change.

- Live, 2026-12-25 00:40-00:47 UTC (slot s0040, linuxlt, OST Test 3, a throwaway profile, OST_NO_KEYRING; branch task-0838-renewal-log at 2b5e13af1 against 43003d73c, both release harness builds). The profile's refresh_token_ends set 2 h in the past, OST started with Microsoft's sign-in hosts refused by a local proxy, let through after 25 s, the ten-minute check run by hand 75 s later. New build: 'silent sign-in renewal started (the refresh token ends soon)' at 00:44:03.389, 'not renewed (the sign-in page didn't load: error -111); the sign-in kept, tried again at the next check' 0.2 s later; nothing in the default log from the unblocking to the check; before the check the token's end was still 7305 s past (the check due); the check started a renewal at 00:45:44 and it was renewed at 00:45:46 (refresh_token_ends 86344 s ahead after; signed in, credentials kept, the renewal page gone). Old build, the same steps: one start line, then nothing, also after the due check; its renewal page still open at the end (renewPage true), no renewal through the open hosts. #1 (the page that doesn't load ends at once; the 60 s limit and a late answer ignored by the unit tests) and #2 (cleared, credentials kept, one WARN outcome line) checked. #3: the ten-minute check starts it again, measured; the refused case's window text not measured live. #4 waits for the red drill's run.

- The release line: feaee5fde..8cd80c43a and main's 43003d73c + 2b5e13af1 have the same added and removed lines in all seven app files (compared 2026-12-25 by the coordinator), so s0040's live run counts for the release line too; with winpc's unfiltered run on 8cd80c43a (4,605 tests, 0 filtered), the fix is ready for the next bug-fix release. Main: PR #959.

- #4 checked, 2026-12-25 (PR #959 comments): red drill on GitHub run 51699130771, with Renewal::unanswered ignoring the page's failed load (as before this change): a_page_that_doesnt_load_ends_the_renewal_and_the_next_check_starts_again FAILED at renewal_log_tests.rs:154 (the failed load must end the renewal). Without the mutation it passes in main's unfiltered run 51692322786 and in the release line's unfiltered run on winpc. A second drill (run 51695925054, forget_account clearing auth_flow) turns a_refused_sign_in_still_renews_at_the_next_check red: that backs #3's refused case.

Built so far (#959): a renewal whose page doesn't load ends at once and an unanswered one after 60 s, keeping the sign-in with one WARN outcome line (#1, #2), and the next ten-minute check starts it again, measured live in s0040 and covered by a unit test with its red drill (#4). Left: #3's refused case, the window's text that the sign-in couldn't be renewed and is tried again, seen live.
<!-- SECTION:NOTES:END -->
