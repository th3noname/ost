---
id: TASK-0812
title: >-
  Event page in Dark and High contrast: Teams 26334 draws its cards #292929 on
  #1F1F1F, its pressed Event #333333
status: Done
assignee: []
created_date: '2026-12-15T04:12:00Z'
updated_date: '2026-12-24T03:52:00Z'
labels:
  - calendar
  - theme
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
An opened event's page (Outlook's event page in its window, OST's outlookPage form) doesn't take Teams 26334's colours in Dark and High contrast. Measured from captures at 1600 x 852 as OST Test 2 on testpc2 (Teams: t3d_page / t3h_page, 2026-12-12; OST: #527's build cal16, o6d_page_page / o6c_page_page, 2026-12-14 11:36-11:43 UTC / 03:36-03:43 PT), the dominant colours of the same areas:
- Dark, Teams: the page #1F1F1F; its cards (the command bar strip, the form's sections, the Tracking pane, the body box) #292929; the pressed Event toggle #333333; Join and Chat #292929 with a #666666 edge; Cancel's icon #DC5F63; links #BA7CFF; the time row's text #ADADAD. OST: everything #1F1F1F (no cards), Event #383838, Join's edge #373737, Cancel's icon #A4262C, links #8D61BE.
- High contrast, Teams: the page #1F1F1F; the command bar strip and the form's sections #292929; the Tracking pane and the body box #000000; Event #333333 with white text; Join #292929 with a #777777 edge; Cancel's icon #DC5F63; links #BA7CFF. OST: everything #000000 with white outlines, Event cyan #1AEBFF with black text, Join's edge #555555, links #8458B5.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 In Dark the event page draws its command bar strip, form sections, Tracking pane and body box as #292929 cards on #1F1F1F, as Teams 26334
- [x] #2 In High contrast the command bar strip and form sections are #292929, the Tracking pane and the body box #000000, as Teams 26334
- [x] #3 The pressed Event/Series toggle, Join and Chat, Cancel's icon and links take Teams' colours in Dark and High contrast
- [x] #4 Compared side by side with Teams desktop 26334 in Light, Dark and High contrast (Teams' theme only through teams_theme.sh), screenshots in the notes
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Live (2026-12-15 12:13-12:17 UTC / 04:13-04:17 PT, cal28 = this branch, testpc2 WSL, OST Test 2, an invitation from OST Test 6, its page in Light, Dark and High contrast; f20l/f20d/f20h_812_page): Dark: the command bar strip, the form card, Tracking and the body card #292929 (the page itself #141414 here, as this branch's page fills the calendar; #527's window page is #1F1F1F); High contrast: the strip and the form card #292929, Tracking and the body card #000000, no white outlines; Join #292929 in both. Light unchanged (#FFFFFF cards on #FAFAFA). Left: AC #3's pressed Event toggle and Cancel's icon (an organizer's page: the 2026-12-15 14:35 UTC window) and AC #4's side by side with them. Found in this check, filed apart in #642: a body's own dark text (Teams' meeting template) unreadable in Dark and High contrast, and High contrast's disabled controls green where Teams' are grey. Organizer's page live (2026-12-15 14:53-14:56 UTC / 06:53-06:56 PT, cal28, testpc2 WSL, OST Test 2, its "OST audit meeting"; f23_p812d_page / f23_p812h_page) against Teams 26334's t3d_page / t3h_page (2026-12-12): Cancel's icon #DC5F63 and the pressed Event toggle's #333333 fill as Teams' in both; three differences, fixed in 7caaeaacc: the pressed toggle's icon #D6D6D6 where Teams' is #FFFFFF, no separator between Series and Cancel (Teams: 1 px #666666; OST's 0.67 px fell between pixel centres and drew nothing), and High contrast's labels and outlines white where Teams' hosted page keeps Dark's (#D6D6D6 labels, #666666 outlines, #ADADAD pressed outline). Left for AC #3: the body's links (#8D61BE in OST, #BA7CFF in Teams' Dark and High contrast) and a live check of 7caaeaacc; AC #4 after it. Also seen: the attendee box's placeholder cut to "Invite required atter" (the 120 px input clips it), and the body's text smaller than Teams' 11 pt.

Live (2026-12-15 23:16-23:19 UTC / 15:16-15:19 PT, cal36 = 56748fd85, testpc2 WSL, OST Test 2, the organizer's "OST audit meeting"; f26_p616d_page / f26_p616h_page): the pressed Event toggle's icon #FFFFFF in Dark and High contrast, its outline #ADADAD; the Series | Cancel separator drawn (#666666 in Dark; white in High contrast, made #666666 as Teams' in c19ca14f7); High contrast's labels #D6D6D6 and Join's outline #666666 as Dark's, as Teams 26334's hosted page. Left for AC #3: the body's links (#8D61BE; Teams #BA7CFF).

Built so far: Dark and High contrast's event page as Teams 26334's hosted page draws it: the command bar strip, form sections, Tracking pane and body box as #292929 cards (High contrast: Tracking and the body box #000000, no white outlines) (AC #1, #2); the page bar's pressed Event/Series toggle #333333 with a white icon and an #ADADAD outline, Cancel's icon #DC5F63, outlined buttons #292929 with a #666666 outline, the Series | Cancel separator drawn (#666666 in Dark and High contrast), and High contrast's labels #D6D6D6 as Dark's; checked live 2026-12-15 23:16-23:19 UTC. Open: AC #3's body links (#8D61BE where Teams draws #BA7CFF) and AC #4's full side-by-side.

Built so far (cal-room-chip, 2026-12-17; Teams 26304 on testpc2, cal30b's bar dumps in Light, Dark and High contrast): the Event / Series toggle's icons are NeutralForeground1 pressed or not (#242424, #FFFFFF in Dark and High contrast); Share's icon #0078D4 / #3595DE. Already matching from #616: the pressed toggle (#EBEBEB, 1 px #616161; #333333, #ADADAD), Join and Chat (#FFFFFF, #D1D1D1; #292929, #666666), Cancel's icon (#A4262C / #DC5F63), the labels (#424242 / #D6D6D6) and the details' links (#0000EE / #BA7CFF). Inside Outlook's hosted form High contrast draws as Dark (Teams' own shell is the black and yellow one).

Side by side (cal33, 2026-12-18: OST's organizer page in Light, Dark and High contrast against Teams 26304's cal30 captures of the same page, Teams' theme set only through teams_theme.sh): the command bar matches in all three, the pressed Event toggle, Join and Chat, Cancel's red icon, Forward's blue arrow and the bar's grey icons in Teams' colours. Left over: from Series on, Teams' items sit 3 to 5 px further right (its Event toggle is a little wider), and its Duplicate glyph differs slightly.

- 2026-12-24 (test-infra, closing check on main c086318e5): on main from 25897cffa on (MeetingForm.qml pageCard / pageCardHcBlack, the pressed toggle's #333333, Cancel's #DC5F63, the links' #BA7CFF). The cal33 side by side's Duplicate glyph difference wasn't filed then; it is now a task of its own (the event page command bar's Duplicate glyph).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
An event's page takes Teams 26334's colours in Dark and High contrast.

- Dark: the command bar strip, form sections, Tracking pane and body box are #292929 cards on #1F1F1F. High contrast: the strip and form sections #292929, Tracking and the body box #000000, no white outlines; labels and outlines as Dark's (Teams' hosted page).
- The pressed Event/Series toggle #333333 with a white icon and an #ADADAD outline; Join and Chat #292929 with a #666666 outline; Cancel's icon #DC5F63; the Series | Cancel separator drawn; the details' links #BA7CFF.
- Checked live on testpc2 (cal28, cal36, cal-room-chip) and side by side with Teams 26304 in Light, Dark and High contrast (cal33 against cal30, Teams' theme set only through teams_theme.sh).
- Left over: Teams' items from Series on sit 3 to 5 px further right (text widths, filed with the task for an invitations page beside Activity), and its Duplicate glyph differs slightly (a task of its own, the event page command bar's Duplicate glyph).
<!-- SECTION:FINAL_SUMMARY:END -->
