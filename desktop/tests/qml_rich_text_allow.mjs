// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// Rich-text bindings the QML text-format lint (qml_text_format.mjs) accepts:
// Text/Label/TextEdit whose non-literal text renders as StyledText, RichText
// or Markdown. Each was read and either takes only sanitized HTML or escapes
// everything that comes from elsewhere. `id` is a hash of the binding, so
// editing one makes the lint ask for a fresh look (run
// `node desktop/tests/qml_text_format.mjs` for the new id).
//
// HTML from outside goes through the engine's one sanitizer (src/html_safe.rs,
// security review H-04) before it reaches a rich-text binding.
export const RICH_TEXT_ALLOW = [
  // ActivityView.qml
  { file: "ActivityView.qml", id: "9856607831", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // marks ? root.marked(it.modelData.title) : it.modelData.title
  { file: "ActivityView.qml", id: "8e6ae83643", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // marks ? root.marked(plain) : plain
  { file: "ActivityView.qml", id: "3d6a2689f5", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // marks ? root.marked(it.modelData.channel || "") : (it.modelData.channe
  // AdaptiveCard.qml
  { file: "AdaptiveCard.qml", id: "4575d7b058", why: "card.markdown()/theme.esc() escape the card's text; links only through backend.linkHref; a one-line block cut by truncateHtml on whole tags and entities (styled text when maxLines clamps it)" }, // (clamp ? "" : card.th.linkCss(linkColor)) + (cutShort ? CardMd.truncateHtml(html, fitCount) : html)
  { file: "AdaptiveCard.qml", id: "0e7fbfb2d1", why: "card.markdown()/theme.esc() escape the card's text; links only through backend.linkHref" }, // card.th.linkCss(linkColor) + (e.inlines || []).map(r => { if (typeof r =
  { file: "AdaptiveCard.qml", id: "6c5ab5a68d", why: "card.markdown()/theme.esc() escape the card's text; links only through backend.linkHref" }, // card.markdown(factRow.modelData.title)
  { file: "AdaptiveCard.qml", id: "190532d8d9", why: "card.markdown()/theme.esc() escape the card's text; links only through backend.linkHref" }, // card.th.linkCss(linkColor) + card.markdown(factRow.modelData.value)
  // AddMembersDialog.qml
  { file: "AddMembersDialog.qml", id: "6b7a681b0b", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // opt.candidate ? dlg.marked(opt.candidate.name) : qsTr("Add %1 as a gue
  { file: "AddMembersDialog.qml", id: "971865a2e7", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // opt.candidate ? dlg.marked(opt.candidate.detail) : ""
  // AgentStore.qml
  { file: "AgentStore.qml", id: "9830b43cc5", why: "every outside string in it is escaped in QML first" }, // "<b>" + root.th.esc(card.app.average_text) + "</b> (" + root.th.esc(card.a
  // AnalyticsChart.qml
  { file: "AnalyticsChart.qml", id: "be0180123f", why: "every outside string in it is escaped in QML first" }, // "<font color=\"" + chart.colors[index % chart.colors.length] + "\">●</
  // AnalyticsView.qml
  { file: "AnalyticsView.qml", id: "1783372eb3", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // av.result ? "<b>" + av.dateLabel(av.result.start) + "</b> - <b>" + av.
  // AppDetailsDialog.qml
  { file: "AppDetailsDialog.qml", id: "a06b89a2e5", why: "description from Rust tabs::description_html (escapes, then adds its own tags)" }, // root.d ? root.ui.linkCss(linkColor) + root.d.description : ""
  { file: "AppDetailsDialog.qml", id: "2d786b99ce", why: "agreement(): the app name escaped, links through backend.linkHref" }, // root.agreement(true)
  { file: "AppDetailsDialog.qml", id: "23b169e991", why: "agreement(): the app name escaped, links through backend.linkHref" }, // root.agreement(false)
  // AppLinkCard.qml
  { file: "AppLinkCard.qml", id: "6463edc0e0", why: "card HTML through the engine's sanitizer (backend.safeCardHtml, html_safe::CARD)" }, // "<style>a { text-decoration: none; color: " + card.th.brandForeground1
  { file: "AppLinkCard.qml", id: "e33f4cf68d", why: "card HTML through the engine's sanitizer (backend.safeCardHtml, html_safe::CARD)" }, // Backends.core.safeCardHtml(body.content.subtitle || "")
  { file: "AppLinkCard.qml", id: "f97d6cdaf7", why: "card HTML through the engine's sanitizer (backend.safeCardHtml, html_safe::CARD)" }, // Backends.core.safeCardHtml(body.content.text || "")
  { file: "AppLinkCard.qml", id: "ef41b528ad", why: "every outside string in it is escaped in QML first" }, // card.appCard ? "<style>a { text-decoration: none; color: " + card.th.bra
  // AppPermissionsDialog.qml
  { file: "AppPermissionsDialog.qml", id: "c07f1bf1b5", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // "<style>a { color: " + root.th.brandForeground1 + "; text-decoration: no
  // AttendanceView.qml
  { file: "AttendanceView.qml", id: "98fa365691", why: "numbers and local times only" }, // parent.modelData.value
  // AudioSettingsPane.qml
  { file: "AudioSettingsPane.qml", id: "91480bea6e", why: "the info text is OST's own translation with a fixed link" }, // "<style>a { color: " + root.th.brandLink + "; text-decoration: none; }</
  // AvailabilityBox.qml
  { file: "AvailabilityBox.qml", id: "28573f190b", why: "noteHtml from Rust presence::sanitize_note_html; the plain note is escaped" }, // box.noteHtml || box.th.esc(box.note)
  // BreakoutCsvDialog.qml
  { file: "BreakoutCsvDialog.qml", id: "78cf9e1069", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("Your CSV should include one column for breakout room names and o
  // CalendarView.qml
  // CallAlert.qml
  { file: "CallAlert.qml", id: "d4b7f32a9b", why: "rich only for CallWindow's fixed sign-language alert; every other alert is plain" }, // root.richText ? "<style>a { color: " + root.th.brandLink + "; text-dec
  // CallQualitySurvey.qml
  { file: "CallQualitySurvey.qml", id: "46eebb176d", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("By pressing \"Send feedback\", Report a problem opens with your 
  // CallWindow.qml
  { file: "CallWindow.qml", id: "990d80e687", why: "the spoken-language alert: a translated string, the language name escaped with theme.esc" }, // qsTr("Change meeting spoken language to <strong>%1</strong> for everyone
  { file: "CallWindow.qml", id: "53688e7226", why: "every outside string in it is escaped in QML first" }, // (win.controlValue("IsRecapEnabled") !== false ? qsTr("Copilot uses you
  { file: "CallWindow.qml", id: "60e6c299ba", why: "every outside string in it is escaped in QML first" }, // qsTr("Last updated by <0>%1</0>").replace("<0>", "<b>").replace("</0>"
  { file: "CallWindow.qml", id: "058b6da145", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // (!win.e2ee ? (win.meeting ? qsTr("This meeting is secured by OST data 
  // CaptionsWindow.qml
  { file: "CaptionsWindow.qml", id: "4f504f97d4", why: "every outside string in it is escaped in QML first" }, // (root.isMeeting ? (root.rttInitiator ? qsTr("RTT (Real-time text) has 
  // ChannelEditDialog.qml
  { file: "ChannelEditDialog.qml", id: "34f2ebfdca", why: "every outside string in it is escaped in QML first" }, // qsTr("Edit the <b>%1</b> channel").arg(dlg.th.esc(dlg.channel.name || "
  // ChannelMeetingsPane.qml
  { file: "ChannelMeetingsPane.qml", id: "4c5a62e345", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // personRow.me ? ("%1 " + qsTr("(You)", "autosuggest:k9m83y7y2")).arg(pa
  { file: "ChannelMeetingsPane.qml", id: "99a836d1de", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // pane.boldPrefix(personRow.modelData.mail || "", who.text)
  // ChannelMenu.qml
  { file: "ChannelMenu.qml", id: "1af354f73d", why: "the channel name escaped; the files link URI-encoded, the site address with quotes and angle brackets percent-encoded" }, // deleteDialog.channel.channel_type === 1 ? qsTr("Are you sure you want 
  // ChannelNotifyDialog.qml
  { file: "ChannelNotifyDialog.qml", id: "e7d79279f6", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // (dlg.chat ? ((dlg.loaded && dlg.loaded.desktop_off) ? qsTr("Desktop no
  // ChannelPosts.qml
  { file: "ChannelPosts.qml", id: "d139197ecf", why: "every outside string in it is escaped in QML first" }, // card.subjectText ? root.th.markText(card.subjectText, root.markFor(card.
  // ChatRequestView.qml
  { file: "ChatRequestView.qml", id: "2199380fc6", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // (root.mailPrivate ? "<b>" + qsTr("Note: ", "messaging:k6f4shg5b").trim
  { file: "ChatRequestView.qml", id: "e1ccb85883", why: "every outside string in it is escaped in QML first" }, // root.th.linkCss(root.th.brandForeground1, true) + root.th.esc(qsTr("By selec
  // CloudPicker.qml
  { file: "CloudPicker.qml", id: "9d5152b9e8", why: "every outside string in it is escaped in QML first" }, // dlg.activityText(hr.modelData)
  // ComposeBox.qml
  { file: "ComposeBox.qml", id: "897f3099b9", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // root.bannerText ? root.bannerText : qsTr("There's a draft saved from a
  { file: "ComposeBox.qml", id: "1468a8f050", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("Uploading a copy because a file with the same name is shared %1"
  { file: "ComposeBox.qml", id: "5299751816", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // root.scheduleText(root.editing ? qsTr("Select <strong>Done</strong> to
  { file: "ComposeBox.qml", id: "568fcc7f19", why: "every outside string in it is escaped in QML first" }, // sug.modelData.count > 0 ? "<b>" + root.th.esc(sug.modelData.averageText)
  { file: "ComposeBox.qml", id: "11f2c86021", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>; the (You)/(External) postfix is a translation" }, // prow.action ? prow.modelData.name : root.boldMatch(prow.modelData.name
  { file: "ComposeBox.qml", id: "bc79f805f6", why: "your own roamed draft: edit_html from the engine's sanitizer, else its text escaped" }, // root.conflictDraft ? root.th.messageHtml(String(root.conflictDraft.editH
  { file: "ComposeBox.qml", id: "6d11efc422", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.gotoBold(grow.title, gotoField.text)
  // ComposeSuggest.qml
  { file: "ComposeSuggest.qml", id: "5d1105fa75", why: "every outside string in it is escaped in QML first" }, // at < 0 ? root.th.esc(label) : root.th.esc(label.slice(0, at)) + "<b>" + t
  // ConnectorCard.qml
  { file: "ConnectorCard.qml", id: "506f93c29e", why: "connector HTML through the engine's sanitizer (backend.safeCardHtml); markdown and plain text escaped by inline()" }, // parent.modelData.para ? card.th.linkCss(linkColor) + parent.modelData.pa
  { file: "ConnectorCard.qml", id: "7b023941ef", why: "connector HTML through the engine's sanitizer (backend.safeCardHtml); markdown and plain text escaped by inline()" }, // card.th.linkCss(linkColor) + parent.modelData
  // ContentCameraDialog.qml
  { file: "ContentCameraDialog.qml", id: "ba13beca6c", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("%1 (only you can see this)").arg("<b>" + qsTr("Preview") + "</b>
  // Conversation.qml
  { file: "Conversation.qml", id: "f6e74c723e", why: "rowLabel's rowText: every outside string in it is escaped in QML first (names by html_text.mjs afterNames and personLinks, whose links carry only an index); the retention notice and Show hidden chat history are translated text and fixed links; the meeting pane wraps it in a literal line-height div" }, // root.paneRows && textFormat === Text.RichText ? "<div style=\"line-height: 20px\">" + rowText + "</div>" : rowText
  { file: "Conversation.qml", id: "27e33a634a", why: "every outside string in it is escaped in QML first" }, // agentTag || externalTag ? root.senderLabel(msg.modelData) : root.compa
  { file: "Conversation.qml", id: "5e733cf600", why: "every outside string in it is escaped in QML first" }, // msg.sharedHead === "thread" ? qsTr("Replied in thread: <0>%1</0>").rep
  { file: "Conversation.qml", id: "2f481c2ebf", why: "message HTML from the engine's sanitizer; a message with no HTML shows its text escaped" }, // part.isQuote ? bubble.textStyle + root.th.messageHtml(part.modelData.flo
  { file: "Conversation.qml", id: "ca2c479555", why: "message HTML from the engine's sanitizer; a message with no HTML shows its text escaped" }, // part.isText ? bubble.textStyle + root.marked(msg.modelData.id, root.th.m
  { file: "Conversation.qml", id: "14811a612b", why: "message HTML from the engine's sanitizer; plain message text and the deletion notice are escaped" }, // msg.modelData.deleted ? root.th.esc(qsTr("This message has been deleted."))
  { file: "Conversation.qml", id: "5d3a64cbce", why: "every outside string in it is escaped in QML first" }, // root.th.linkCss(root.th.brandForeground1, true) + root.th.esc(externalBanner
  // CopilotPopover.qml
  { file: "CopilotPopover.qml", id: "d7fb88c983", why: "Copilot's answer sanitized by the engine (compose_copilot -> html_safe::sanitize) before it reaches QML" }, // !pop.shown ? "" : pop.shown.error ? qsTr("Something went wrong. Please
  // DetailsPane.qml
  { file: "DetailsPane.qml", id: "b5e7d8ad78", why: "Rust item_details escapes the comment and activity text and the names in it" }, // ccard.c.text
  { file: "DetailsPane.qml", id: "d6271fac7d", why: "Rust item_details escapes the comment and activity text and the names in it" }, // parent.modelData.text
  { file: "DetailsPane.qml", id: "690e8d8d5d", why: "Rust item_details escapes the comment and activity text and the names in it" }, // activityRow.modelData.text
  // DiscoverView.qml
  { file: "DiscoverView.qml", id: "336f77ac11", why: "every outside string in it is escaped in QML first" }, // !card.hiddenAs ? "" : card.hiddenAs.kind === "AUTHOR" ? qsTr("You won'
  // EnrollmentDone.qml
  { file: "EnrollmentDone.qml", id: "be10bd25ae", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // sec.body + (sec.enrolled ? "" : " <a href=\"privacy\">" + qsTr("Privac
  // EventPeoplePicker.qml
  { file: "EventPeoplePicker.qml", id: "0630dd7b24", why: "every outside string in it is escaped in QML first" }, // root.bolden(row.modelData.name)
  { file: "EventPeoplePicker.qml", id: "70508d4886", why: "every outside string in it is escaped in QML first" }, // root.kind === "rooms" ? "<font color=\"" + (row.modelData.availability
  // EventsView.qml
  { file: "EventsView.qml", id: "ab7d83557f", why: "every outside string in it is escaped in QML first" }, // root.th.esc(qc.text) + (qc.required ? " <font color=\"#D13438\">*</font>
  { file: "EventsView.qml", id: "b38ef42e38", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("They'll be invited when the event is published. Customize your i
  { file: "EventsView.qml", id: "d29e795c12", why: "event description sanitized by the engine (events.rs safe_html -> html_safe::sanitize)" }, // eventPage.ev.description ? root.th.linkCss(root.th.link) + eventPage.ev.de
  { file: "EventsView.qml", id: "e5a2ab99a4", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // { const b = s => "<b>" + s + "</b> " switch (hlBar.k) { case "generati
  { file: "EventsView.qml", id: "9b513a29eb", why: "the template sanitized by the engine, its tokens filled with escaped values, then sanitized again (TASK-0582)" }, // Backends.core.safeRichHtml(emailEditor.sample(emailEditor.t ? emailEdi
  { file: "EventsView.qml", id: "a926355c1e", why: "email template footer sanitized by the engine (events.rs safe_templates)" }, // emailEditor.t ? (emailEditor.t.footer || "") : ""
  // FeedbackWindow.qml
  { file: "FeedbackWindow.qml", id: "c6200adfe6", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // (win.compliment ? qsTr("What did you like?") : qsTr("What did you disl
  { file: "FeedbackWindow.qml", id: "4f7d9acb20", why: "every outside string in it is escaped in QML first" }, // (Backends.core.userMail ? qsTr("Signed in as %1.").arg(win.th.esc(Back
  // FileActions.qml
  { file: "FileActions.qml", id: "2b256c245e", why: "the notice's title, always escaped with theme.esc (toast.th); an upload's file name between escaped parts in OST's own <b>" }, // toast.boldPart && toast.title.indexOf(toast.boldPart) >= 0 ? toast.th.esc(
  { file: "FileActions.qml", id: "f0bdf0c248", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // retry ? message + " <a href=\"retry\" style=\"color:" + root.th.brand + 
  // FilePreview.qml
  { file: "FilePreview.qml", id: "fe4edd7709", why: "Rust item_details escapes the comment text and the names in it" }, // cc.modelData.text
  // FindPane.qml
  { file: "FindPane.qml", id: "66d3fea2b4", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // prow.me ? ("%1 " + qsTr("(You)", "autosuggest:k9m83y7y2")).arg(pane.bo
  { file: "FindPane.qml", id: "09ed372618", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // pane.boldPrefix(prow.modelData.mail || "", who.text)
  { file: "FindPane.qml", id: "fc9fc856a5", why: "every outside string in it is escaped in QML first" }, // hitRow.hasSubject ? pane.th.markText(hitRow.modelData.subject, pane.term
  { file: "FindPane.qml", id: "090d8da701", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // pane.clamped(hitRow.modelData.text, width)
  { file: "FindPane.qml", id: "de78754675", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // pane.bolded((hitRow.modelData.sender_name || "") + ", " + pane.when(hi
  // ForwardCard.qml
  { file: "ForwardCard.qml", id: "fbc1b4cb3f", why: "message HTML from the engine's sanitizer; a message with no HTML shows its text escaped" }, // !root.forward ? "" : root.forward.deleted ? "<i>" + qsTr("This message
  // ForwardDialog.qml
  { file: "ForwardDialog.qml", id: "82cfd82791", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bolded(opt.modelData.name)
  { file: "ForwardDialog.qml", id: "b575768d43", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bolded(opt.modelData.sub)
  // FunPicker.qml
  { file: "FunPicker.qml", id: "4a5047c23a", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("When you search for images, your search terms are sent to GIPHY.
  // HelpView.qml
  { file: "HelpView.qml", id: "7b1563bc09", why: "help article titles shipped with OST" }, // "<a href=\"home\">" + qsTr("Help") + "</a> &nbsp;›&nbsp; <a href=\"cat
  { file: "HelpView.qml", id: "4288869e4d", why: "help article Markdown shipped with OST" }, // parent.art ? parent.art.body : ""
  { file: "HelpView.qml", id: "fe17c867e2", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("Help articles for OST, built into the app so they work offline. 
  // KeyboardShortcuts.qml
  { file: "KeyboardShortcuts.qml", id: "f5d925c81f", why: "OST's own shortcut table" }, // srow.marked ? "<span style=\"background-color:" + srow.markFill + "\">
  { file: "KeyboardShortcuts.qml", id: "95f182a463", why: "every outside string in it is escaped in QML first" }, // srow.marked ? root.keysOf(srow.modelData).split("+").map(k => "<span s
  // LobbyToast.qml
  { file: "LobbyToast.qml", id: "ee201da12d", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("Lobby notifications are muted for the rest of the meeting.") + "
  // Main.qml
  { file: "Main.qml", id: "16b5214417", why: "rich only for the fixed threads, work-location and offline banners (escaped); meeting subjects show as plain text" }, // appBanner.kind === "live" ? (window.liveMeetings.length > 1 ? qsTr("Me
  // MeetingFileShareDialog.qml
  { file: "MeetingFileShareDialog.qml", id: "515d4ee295", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // "<style>a { color: " + root.th.brandForeground1 + "; }</style>" + qsTr("
  // MeetingForm.qml
  { file: "MeetingForm.qml", id: "52458e1d0c", why: "time-change banner: both times escaped (theme.esc), then its own &nbsp; and <s>" }, // root.timeChanged ? root.th.esc(root.bannerNew()) + "&nbsp;".repeat(Math.max(1, Math.r
  // MeetingInfoPane.qml
  { file: "MeetingInfoPane.qml", id: "aa14c291ac", why: "meeting body from meeting_info::body_for_display (html_safe::sanitize)" }, // root.info ? "<html><head><style>a { color: " + root.th.brandLink + "; te
  // MeetingOptionsDialog.qml
  { file: "MeetingOptionsDialog.qml", id: "c986117168", why: "an option's AlertMessage from the meeting options reply, escaped with theme.esc, and its Learn more link: https:// plus the reply's LearnMore host path, escaped" }, // root.th.esc(alert.msg) + (alert.more ? "&nbsp;<a href=\\"https://" + root.th.esc(alert.more) + "\\">" + qsTr("Learn more") + "</a>" : "")
  // MeetingRecapsView.qml
  { file: "MeetingRecapsView.qml", id: "9176ea3263", why: "every outside string in it is escaped in QML first" }, // chipPop.mode === "task" ? root.taskLine(clip.modelData) : root.mention
  // MentionsView.qml
  { file: "MentionsView.qml", id: "becd5be9d1", why: "every outside string in it is escaped in QML first" }, // (row.dm ? "" : "<span>&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;</span
  // MessageText.qml
  { file: "MessageText.qml", id: "bcf3a88d5d", why: "message HTML from the engine's sanitizer; a message with no HTML shows its text escaped" }, // !message ? "" : message.deleted ? qsTr("This message has been deleted.
  // NewChat.qml
  { file: "NewChat.qml", id: "f2bbcfe1ce", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.marked(person.modelData.name)
  { file: "NewChat.qml", id: "8c29470363", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.marked(person.second)
  // OdslCards.qml
  { file: "OdslCards.qml", id: "104c534f5d", why: "every outside string in it is escaped in QML first" }, // (index + 1) + ". " + root.th.esc(modelData.question) + (who ? " <font 
  // OneDriveShare.qml
  { file: "OneDriveShare.qml", id: "c08712b346", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // "<b>" + qsTr("Link copied.") + "</b> " + root.copied
  { file: "OneDriveShare.qml", id: "3b1a4f9499", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("This file has not been shared with a group yet.") + " <a href=\"
  { file: "OneDriveShare.qml", id: "d054960469", why: "every outside string in it is escaped in QML first" }, // root.person ? root.th.esc(root.person.name || "") + " <b>" + (root.perso
  { file: "OneDriveShare.qml", id: "75a58d120d", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // (direct.expanded ? "<b>" + qsTr("Direct Access") + "</b>" : qsTr("Dire
  // OneDriveView.qml
  { file: "OneDriveView.qml", id: "3b0be3867f", why: "every outside string in it is escaped in QML first" }, // (fc.modelData.actor ? "<b>" + root.th.esc(fc.modelData.actor) + "</b> " 
  { file: "OneDriveView.qml", id: "2a6d0d0942", why: "every outside string in it is escaped in QML first" }, // (a.lead ? "<b>" + root.th.esc(a.lead) + "</b> " + root.th.esc(a.rest) : th
  // PeoplePane.qml
  { file: "PeoplePane.qml", id: "697048a6e4", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.boldedPrefix(opt.modelData.name || "", root.query)
  { file: "PeoplePane.qml", id: "edfa5e34f8", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.boldedPrefix(opt.modelData.detail || "", root.query)
  // PeopleTagPicker.qml
  { file: "PeopleTagPicker.qml", id: "2c2914514b", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(parent.modelData.name, root.query)
  { file: "PeopleTagPicker.qml", id: "b05ecc54f9", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(parent.modelData.sub, root.query)
  // PeopleView.qml
  { file: "PeopleView.qml", id: "bc77efe6e1", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // so.modelData.phone ? root.th.esc(so.modelData.phone) : root.bolded(so.mo
  { file: "PeopleView.qml", id: "ed267167be", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.boldedPrefix(so.modelData.detail || "", pickInput.text)
  { file: "PeopleView.qml", id: "356aafdb00", why: "every outside string in it is escaped in QML first" }, // qsTr("Do you want to delete the contact %1?").arg("<b>" + root.th.esc(de
  // PersonalEventPage.qml
  { file: "PersonalEventPage.qml", id: "9ad2021051", why: "event body sanitized by the engine (calendar.rs body_html -> html_safe::sanitize)" }, // root.ownDetails(root.detail.body_html)
  // PostThread.qml
  { file: "PostThread.qml", id: "16d4cd3d1e", why: "every outside string in it is escaped in QML first" }, // win.postSubject ? win.th.markText(win.postSubject, win.markFor(postItem
  { file: "PostThread.qml", id: "622a830065", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // { if (!rep.callRow) return "" const m = rep.modelData, s = m.call_seco
  // PreJoin.qml
  { file: "PreJoin.qml", id: "05e9ebcf44", why: "only OST's own strings: escaped translations and a fixed Microsoft link" },
  { file: "PreJoin.qml", id: "b79c1cb78c", why: "only OST's own escaped translations and a fixed link name; the ECS link opens from code, never from the markup" },
  // PreMeetingConsentDialog.qml
  { file: "PreMeetingConsentDialog.qml", id: "69117de53f", why: "the meeting's consent Markdown goes through theme.safeMarkdown; otherwise OST's own translations as plain text" },
  // PremiumDialog.qml
  { file: "PremiumDialog.qml", id: "30d2e7b298", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("You’ve got %1 left to enjoy your free trial of Teams Premium").a
  // ProfileCard.qml
  { file: "ProfileCard.qml", id: "11bd003b59", why: "every outside string in it is escaped in QML first" }, // qsTr("%1 is using Teams with an account managed by an organization.").
  { file: "ProfileCard.qml", id: "5845c4125e", why: "every outside string in it is escaped in QML first" }, // root.th.esc(rule.lead) + "<b>" + root.th.esc(rule.bold) + "</b>" + root.th.e
  { file: "ProfileCard.qml", id: "378fd82efc", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("If your contact is based in the European Economic Area or Switze
  // QuickListView.qml
  { file: "QuickListView.qml", id: "c54354b894", why: "every outside string in it is escaped in QML first" }, // row.dm && !row.rem && row.modelData.sender_mri !== Backends.core.userM
  // ReasoningBlock.qml
  { file: "ReasoningBlock.qml", id: "f4bbf54262", why: "every outside string in it is escaped in QML first" }, // step.modelData.title
  // RecapTemplateEditor.qml
  { file: "RecapTemplateEditor.qml", id: "80ed4d3b71", why: "suggestion labels are OST's own translations" }, // sugg.all[i].label.replace("<0>", "<font>").replace("</0>", "</font>")
  { file: "RecapTemplateEditor.qml", id: "7efdfbdaaf", why: "suggestion labels are OST's own translations" }, // pillBtn.modelData.label.replace("<0>", "<font color=\"" + root.th.brandF
  { file: "RecapTemplateEditor.qml", id: "32af64f7ce", why: "Copilot's Markdown through theme.safeMarkdown (no images, no HTML)" }, // root.th.safeMarkdown(root.previewText)
  // RecapWindow.qml
  { file: "RecapWindow.qml", id: "98d9e92b5f", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // (win.leftPill === "Topics" ? qsTr("In some situations, AI isn't able t
  { file: "RecapWindow.qml", id: "058e5ac014", why: "every outside string in it is escaped in QML first" }, // (topic.modelData.title ? "<b>" + win.th.esc(topic.modelData.title) + ":
  { file: "RecapWindow.qml", id: "18be8c644c", why: "every outside string in it is escaped in QML first" }, // "<b>" + win.th.esc(parent.modelData.topic) + ":</b> " + win.th.esc(paren
  { file: "RecapWindow.qml", id: "d91db3c918", why: "every outside string in it is escaped in QML first" }, // (parent.modelData.title ? "<b>" + win.th.esc(parent.modelData.title) + 
  { file: "RecapWindow.qml", id: "18d63cf920", why: "every outside string in it is escaped in QML first" }, // "<b>" + win.th.esc(mentionItem.modelData.speaker || "") + "</b> " + qsTr("mentioned
  { file: "RecapWindow.qml", id: "13055472af", why: "every outside string in it is escaped in QML first" }, // { const t = raw, a = mentionItem.modelData.nameStart, n = mentionItem.modelData.nameLength con
  { file: "RecapWindow.qml", id: "82ab686df1", why: "Copilot's Markdown through theme.safeMarkdown (no images, no HTML)" }, // win.th.safeMarkdown(win.summaryText)
  // RecordingConsent.qml
  { file: "RecordingConsent.qml", id: "9b9e997a62", why: "the notice's HTML is built in Rust (recording_consent::notice), which escapes the starters' names and the privacy link" }, // root.failure ? root.failure.text : root.th.linkCss(root.th.brandLink) + (root.info ? root.info.
  { file: "RecordingConsent.qml", id: "ca70823dd2", why: "translations plus the privacy link, escaped with theme.esc" }, // root.th.linkCss(root.th.brandLink, true) + dlg.text
  // RenameMyselfDialog.qml
  { file: "RenameMyselfDialog.qml", id: "cb040d3057", why: "only OST's own strings: escaped translations and a fixed Microsoft link" },
  // ReportDialog.qml
  { file: "ReportDialog.qml", id: "9074292fcf", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("Information about this message will be shared with your IT admin
  // ReportUserDialog.qml
  { file: "ReportUserDialog.qml", id: "0e23f637b3", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("Thank you for reporting a concern to Microsoft. We take your saf
  // SearchSuggest.qml
  { file: "SearchSuggest.qml", id: "6afa324eef", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // pr.kind === "pcs" ? qsTr("%1 in all results").arg("<b>" + root.th.esc(pr
  { file: "SearchSuggest.qml", id: "1c79e2e587", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // pr.kind === "person" || (pr.kind === "chat" && root.mode === "goto") ?
  { file: "SearchSuggest.qml", id: "b7f32de664", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(er.it.title)
  { file: "SearchSuggest.qml", id: "bb9982ef35", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.eventTime(er.it)
  { file: "SearchSuggest.qml", id: "1677e1b433", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.th.esc(mr.it.prefix) + root.bold(String(mr.it.title || "").replace(
  { file: "SearchSuggest.qml", id: "8586d5c39d", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(mr.it.topic || "")
  { file: "SearchSuggest.qml", id: "42f62f1931", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(parent.place)
  { file: "SearchSuggest.qml", id: "cd75be8662", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // qsTr("Ask Copilot about") + " <b>" + root.th.esc(cr.it.title) + "</b>"
  // SearchCarousel.qml
  { file: "SearchCarousel.qml", id: "05ed62ca5a", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // cr.view.isMe(pt.modelData.mri) ? ("%1 " + qsTr("(You)", "autosuggest:k9m83y")).arg(cr.view.bold(pt.
  { file: "SearchCarousel.qml", id: "a9788698c0", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // cr.view.bold(ct.modelData.name)
  { file: "SearchCarousel.qml", id: "26ed157a0c", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // cr.view.bold(cht.modelData.name)
  // SearchView.qml
  { file: "SearchView.qml", id: "1b07c416c0", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // mc.place ? root.bold(mc.place.team.name) + " &nbsp;›&nbsp; " + root.bo
  { file: "SearchView.qml", id: "2fd8cc6152", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // (root.isMe(mc.h.sender_mri) ? ("%1 " + qsTr("(You)", "autosuggest:k9m8
  { file: "SearchView.qml", id: "83bcf2ce18", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.marked(mc.h.text || "")
  { file: "SearchView.qml", id: "d30b3e59b2", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(chatCardItem.c.name)
  { file: "SearchView.qml", id: "79ad94088a", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(communityCardItem.c.name)
  { file: "SearchView.qml", id: "404f2dbf0f", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(channelCardItem.c.name)
  { file: "SearchView.qml", id: "0f99ab8595", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(fileCardItem.f.file_name)
  { file: "SearchView.qml", id: "b27a462147", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.marked(fileCardItem.f.text)
  { file: "SearchView.qml", id: "d9b25001d0", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // (root.isMe(personCardItem.p.mri) ? ("%1 " + qsTr("(You)", "autosuggest
  { file: "SearchView.qml", id: "37c27d7b64", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(eventCardItem.e.subject)
  { file: "SearchView.qml", id: "4a0e54349c", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(root.chatName(gridTile.modelData.thread) || gridTile.modelDa
  { file: "SearchView.qml", id: "5b953ac9a7", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(gridTile.modelData.text || "")
  { file: "SearchView.qml", id: "93a984acae", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(gcard.modelData.file_name || "")
  // SettingsParts.qml
  { file: "SettingsParts.qml", id: "3e040b89e1", why: "rich only for SettingsView's own subtitles (their link escaped)" }, // card.subtitle
  { file: "SettingsParts.qml", id: "04272db255", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // sr.link ? sr.sublabel + " <a href=\"link\">" + sr.link + "</a>" : sr.s
  // SettingsView.qml
  { file: "SettingsView.qml", id: "a144ba08cf", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // lead.replace("<a>", "<a href=\"learn\">") + " <a href=\"privacy\">" + 
  { file: "SettingsView.qml", id: "ea56362af2", why: "every outside string in it is escaped in QML first" }, // workLocationCard.outlookNote
  { file: "SettingsView.qml", id: "05346e4225", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("Blocking a user prevents you from seeing their messages. They wi
  { file: "SettingsView.qml", id: "ed45229599", why: "every outside string in it is escaped in QML first" }, // root.th.esc(sug.modelData.text).replace(/\[([^\]]*)\]/g, "<b><font color
  { file: "SettingsView.qml", id: "0358269067", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("Control what your apps can access when using Teams. Some apps ha
  { file: "SettingsView.qml", id: "134df694ea", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("You have OST version <0>%1</0>.").arg(Qt.application.version).re
  { file: "SettingsView.qml", id: "a2f4d9396d", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("<0>Early Access</0> through").replace("<0>", "<b>").replace("</0
  // ShareFileDialog.qml
  { file: "ShareFileDialog.qml", id: "cd8be50b85", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bolded(sug.modelData.name)
  { file: "ShareFileDialog.qml", id: "8d89ac4c97", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bolded(sug.modelData.sub)
  // StoreView.qml
  { file: "StoreView.qml", id: "9830b43cc5", why: "every outside string in it is escaped in QML first" }, // "<b>" + root.th.esc(card.app.average_text) + "</b> (" + root.th.esc(card.a
  // TabAboutDialog.qml
  { file: "TabAboutDialog.qml", id: "f597b04b85", why: "description from Rust tabs::description_html (escapes, then adds its own tags)" }, // aboutDialog.about ? aboutDialog.th.linkCss(linkColor) + aboutDialog.about.descr
  { file: "TabAboutDialog.qml", id: "27545bdb93", why: "the developer name escaped, links through backend.linkHref" }, // aboutDialog.about ? "<a href=\"" + Backends.core.linkHref(aboutDialog.
  { file: "TabAboutDialog.qml", id: "f982fd5159", why: "the developer name escaped, links through backend.linkHref" }, // aboutDialog.about ? qsTr("By using this tab, you agree to the develope
  // TeamActionDialog.qml
  { file: "TeamActionDialog.qml", id: "cd83249b84", why: "the body's team name is escaped (dlg.esc)" }, // dlg.spec.body
  // TeamAppsView.qml
  { file: "TeamAppsView.qml", id: "2bba7e6eab", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("Outgoing webhooks allow you to send commands to services that re
  // TitleBar.qml
  { file: "TitleBar.qml", id: "250645379e", why: "every outside string in it is escaped in QML first" }, // root.boxStyled
  { file: "TitleBar.qml", id: "24396680b3", why: "your own status note: Rust presence::note_html, else escaped" }, // "<style>.mention, .mention-me { color: " + root.th.brandForeground1 + ";
  // TranscriptPane.qml
  { file: "TranscriptPane.qml", id: "535285a6cd", why: "every outside string in it is escaped in QML first" }, // row.speech ? "<style>p { line-height: 20px; -qt-line-height-type: fixe
  // VideoClipRecorder.qml
  { file: "VideoClipRecorder.qml", id: "316777b47d", why: "your own teleprompter script, escaped" }, // { const esc = w => rec.th.esc(w) let k = 0 const lines = rec.script.spl
  // VoicemailTransferPicker.qml
  { file: "VoicemailTransferPicker.qml", id: "9ccf91c4c8", why: "every outside string in it is escaped in QML first" }, // row.modelData.kind === "pstn" ? root.th.esc(row.modelData.name) : root.m
];
