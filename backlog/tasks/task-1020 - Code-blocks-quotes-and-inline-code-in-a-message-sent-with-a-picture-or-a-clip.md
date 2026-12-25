---
id: TASK-1020
title: Code blocks, quotes and inline code in a message sent with a picture or a clip
status: To Do
assignee: []
created_date: '2026-12-23T04:55:00Z'
updated_date: '2026-12-24T06:05:00Z'
labels:
  - compose
dependencies: []
priority: high
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A message with picked or pasted pictures, or with a recorded clip, is sent from Qt's own HTML of the box (ComposeBox.editorHtml, input.getFormattedText; ComposeSend.plan's rich-with-media and clip paths), not RichText's export, which is what carries Teams' code block (CodeBlockEditor marker and <pre class=language-…>), quotes and inline code. They may be lost or changed on the wire. If so, the message is altered in every version: rate it high.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Measured: what goes over the wire and what Teams shows for a message with a code block, a quote and inline code sent together with a picture, and together with a clip
- [x] #2 If anything is lost or changed, such a message goes as the box had it (as a message without pictures does), with a test on the sent HTML
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Prepared 2026-12-23 (read of the send path on 0.6.3's #896 head, nothing run):
- With pictures or a clip the main box sends Qt's own HTML (ComposeSend.qml: clip and pictures send box.editorHtml; text without media sends box.formatted). Both go through teams_html_with_media (backend_chat.rs finish_rich and send_clip), so a picture and a clip behave the same.
- The box marks a code block (CodeBlockP, BlockLang), a quote (QuoteBlock) and inline code (InlineCode) with Qt user properties (richtext.cpp). Qt's HTML never writes them: every block is a <p style="margin-top:...">, code text a Cascadia Mono span.
- The converter (src/api/messages.rs) then finds no itemtype for the CodeBlockEditor <p>, no <pre>, <blockquote> or <code>; it drops font-family, keeps background-color, and drops empty paragraphs.
- Expected: code block LOST (plain lines, language and blank lines gone) and quote LOST (plain paragraph), with a picture and with a clip; inline code CHANGED (a white background span, not <code>).
- Also affected: a picture message that comes back to its box (qtHtml) loses the markers there too; FirstMessageClip keeps box.editorHtml(). Not affected: thread replies (sendAsReply uses formattedText) and the pop-out window (box.formatted).
- No test covers these formats with media: formatting_bar_output_is_sent_as_teams_sends_it has no media; picked_items_are_sent_as_teams_sends_them and editor_html_becomes_teams_html have no code, quote or inline code.
- Short live check: inline code + a code block (an indented line, a blank line) + a quoted line, sent once with a picture, once with a clip, once with neither. Read the sent content for <pre class="language-", CodeBlockEditor, <blockquote>, <code>.
- Likely fix if confirmed: send box.formatted (RichText's export already writes <img src> and mention links) on both media paths and in FirstMessageClip, and update tst_compose_send's two editorHtml tests.

Live check 2026-12-23 10:32 UTC (testpc1, test3, harness 301fda550 + live timer): with a picture, the message OST posted had <span style="background-color:#ffffff">cargo test</span> where the box had <code>cargo test</code>, and the box's code block (CodeBlockEditor paragraph + pre) was gone. The clip and quote cases weren't shown cleanly (the test typed the lines as one paragraph); the send path is the same. Read the server's edit_html in the next check.

Fix (local-1020 c4a7e5c14, stacked on the post banner fixes): the picture and clip paths and a first message held for its clip send RichText's export (box.formatted), as without media; a message that comes back (rich_back, back_draft, the held clip message) is that export, read back by the importer (richExport). Tests: teams-cli formats_go_out_the_same_with_a_picture_as_without (pasted, uploaded, GIF, sticker: the same HTML apart from the picture, in its place and at its size; mention and custom emoji kept), desktop a_clips_message_keeps_the_texts_formats, tst_compose_send's each-format test, tst_compose_box_returned, tst_first_message_clip. QML red drills q1-q4 red locally; Rust drills e1-e5 in the box run. AC #1 for the clip and the fixed build: the 13:20 UTC slot (G0 without media, G1 picture, G2 clip; edit_html compared).

- Live, 2026-12-23 15:36 UTC (0.6.4 build, test1 on testpc1): G0 plain, G1 with a pasted picture and G2 with a clip read back with the same code block, quote and inline code; G1's picture in its own paragraph as Teams sends it. All deleted.

Closing sweep 2026-12-24: in v0.6.4 (release/0.6.4), main with the merge-back. #2 by ae641a9a8 (src/api/messages_compose_media_tests.rs::formats_go_out_the_same_with_a_picture_as_without, desktop/src/backend_helper_tests.rs::a_clips_message_keeps_the_texts_formats). Not proven: #1, no record of what Teams' own client shows; the 10:32 and 15:36 UTC runs read back from the service only.
<!-- SECTION:NOTES:END -->
