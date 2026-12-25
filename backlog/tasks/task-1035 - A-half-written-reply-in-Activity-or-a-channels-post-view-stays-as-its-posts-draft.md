---
id: TASK-1035
title: >-
  A half-written reply in Activity or a channel's post view stays as its post's
  draft
status: To Do
assignee: []
created_date: '2026-12-23T16:58:00Z'
updated_date: '2026-12-24T03:59:00Z'
labels:
  - compose
  - drafts
dependencies: []
priority: medium
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
In the views that keep one reply box for the next post (Activity, Followed threads, a channel's post view), everything typed, attached or recorded for a post is emptied when another post opens (0.6.4, TASK-1014: emptyReply); only a reply that couldn't be sent is kept, as its post's draft. Measure first what Teams desktop does with a half-written reply there: in Activity, in Followed threads and in a channel's post view, type a reply (with a quote, Important and a time if the box offers them), open another post, come back. If Teams keeps it as that post's draft, OST should too: the reply keys ({channel};messageid={post}) and takeKept already exist, so resetCompose would save the box under the last post's key before emptying it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Teams desktop's behaviour recorded for Activity, Followed threads and a channel's post view (text, quote, Important, time, files, clip)
- [ ] #2 Where Teams keeps it, OST keeps the reply as its post's draft and gives it back on return, with its options
- [ ] #3 Where Teams doesn't, OST matches and the task says so
- [ ] #4 Tests and red drills for each view changed
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Live 2026-12-24 03:51-03:54 UTC (testpc1, Teams desktop as OST Test 1; nothing sent, every draft discarded and read back):
- A half-written reply stays as its post's draft wherever it was typed: the channel's inline "Reply in thread" box, the post view opened from Activity, and a post opened from Chat > Followed threads. Leaving (another chat or app) and coming back shows the text again in each.
- One draft per post, shared by every view: Teams keeps it in 48:drafts (IndexedDB streams-replychain-manager, store drafts) under reply chain -4.<post id>, clientDraftId "draft.<channel id>.-4.<post id>", draftType RegularDraft, isExpanded false.
- Chat > Quick views > Drafts lists them: the channel name, the post's title (its subject or first line; "Thread" for a deleted post), "You: <text>", and the time; picking one opens the post view with the box filled. Each row's ... menu has Discard (confirm "Discard draft"), Go to conversation, Open in new window. When none: "You have no draft messages."
- Followed threads' list itself shows no draft mark on the thread.
<!-- SECTION:NOTES:END -->
