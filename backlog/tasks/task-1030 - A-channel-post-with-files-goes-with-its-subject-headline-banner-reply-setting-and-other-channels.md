---
id: TASK-1030
title: >-
  A channel post with files goes with its subject, headline, banner, reply
  setting and other channels
status: To Do
assignee: []
created_date: '2026-12-23T14:06:00Z'
updated_date: '2026-12-24T04:00:00Z'
labels:
  - compose
  - channels
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
OST's files message (api::files::send_*) carries no post fields, so a new channel post with files can't have a subject, headline, announcement banner, reply setting or other channels: 0.6.4 says so at Send and sends nothing (TASK-1024). Teams posts them together. First measure what Teams sends for one (a post with a subject, a headline and banner, and a file; and one cross-posted), then send the same: the post fields on the files message, the banner picture uploaded first, as the outbox's post path does.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Measured: what Teams sends for a post with a subject, an announcement banner (colour and picture) and a file, and one posted in other channels too
- [ ] #2 OST sends a post with files the same way, its fields kept, and Send no longer refuses it
- [ ] #3 A post with files that can't go comes back to its box whole (fields and files)
- [ ] #4 Tests and a red drill; checked live in a test team's channel
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Live 2026-12-24 03:46-03:50 UTC (testpc1, Teams desktop as OST Test 1, OST Test Team > OST test channel; all posts deleted and read back, files recycled and purged):
- A file from this device uploads when it is attached, before Post: SharePoint addStub, StartUpload, FinishUpload into "Shared Documents/<channel>/", then a v2.1 shares read. Post then sends properties.files with that item (itemid, fileUrl, objectUrl, siteUrl, baseUrl, fileChicletState active, version 2).
- Announcement, colour banner: POST chatsvc .../conversations/<channel>/messages, postType "Announcement", properties.subject (the subheading), properties.title (the headline), properties.cards = [{appId "announcement-card", cardClientId "announcement-card-<32 hex>", contentType "application/vnd.microsoft.teams.messaging-announcementBanner", content {colorTheme "5"}}] (Teal = "5"). Answer 201 {"OriginalArrivalTime"}.
- Announcement, picture banner: the picture goes to AMS at Post time, not when the dialog's Done is pressed: POST asyncgw /v1/objects/ {type "pish/image", permissions {<channel>: ["read"]}, sharingMode "Inline"}, PUT .../content/imgpsh (the bytes), then the message POST ~0.5 s later with amsreferences [<object id>] and the card content {imageData {origImage, croppedImage}: {src https://us-api.asm.skype.com/v1/objects/<id>/views/imgpsh_fullsize, imageWidth, imageHeight, imageAltText "", id}}, appName "AnnouncementBanner". subject "" when no subheading.
- Other channels: composer + (Actions and apps) > "Post in other channels" > Post in: This channel / Multiple channels; the + chip opens "Choose channels" (source ticked and greyed, Update). The send is NOT a chatsvc POST: POST csa/amer/api/v1/teams/users/me/crossposts {message (the same message body, postType Standard, no crossPostChannels field inside), parentChannelId, channelIds [<others>], amsStorageLocations {}}, answer 201 {crossPostId, parentMessageId, parentMessageOriginalArrivalTime, failedChannelIds {}}. The file stays in the source channel's folder only (nothing copied to the other channel's folder); the copy in the other channel has its own id.
- Deleting a cross-post asks "Delete this message?" with "Delete it from all 2 channels"; ticked, Teams sends DELETE csa/.../crossposts/<crossPostId> (204) and the post leaves both channels (the source's parent is gone from the list, not "deleted"). A normal post's delete has no confirm (softDelete, "This message has been deleted." + Undo).
<!-- SECTION:NOTES:END -->
