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
  { file: "AdaptiveCard.qml", id: "1bd6e4871c", why: "card.markdown()/theme.esc() escape the card's text; links only through backend.linkHref" }, // theme.linkCss(linkColor) + card.markdown(e.text)
  { file: "AdaptiveCard.qml", id: "7de1ab5e2a", why: "card.markdown()/theme.esc() escape the card's text; links only through backend.linkHref" }, // theme.linkCss(linkColor) + (e.inlines || []).map(r => { if (typeof r =
  { file: "AdaptiveCard.qml", id: "e6ac2df186", why: "card.markdown()/theme.esc() escape the card's text; links only through backend.linkHref" }, // card.markdown(modelData.title)
  { file: "AdaptiveCard.qml", id: "0c1deda4da", why: "card.markdown()/theme.esc() escape the card's text; links only through backend.linkHref" }, // theme.linkCss(linkColor) + card.markdown(modelData.value)
  // AddMembersDialog.qml
  { file: "AddMembersDialog.qml", id: "6b7a681b0b", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // opt.candidate ? dlg.marked(opt.candidate.name) : qsTr("Add %1 as a gue
  { file: "AddMembersDialog.qml", id: "971865a2e7", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // opt.candidate ? dlg.marked(opt.candidate.detail) : ""
  // AgentStore.qml
  { file: "AgentStore.qml", id: "401e153fbb", why: "every outside string in it is escaped in QML first" }, // "<b>" + theme.esc(card.app.average_text) + "</b> (" + theme.esc(card.a
  // AnalyticsChart.qml
  { file: "AnalyticsChart.qml", id: "9cfd42485c", why: "every outside string in it is escaped in QML first" }, // "<font color=\"" + chart.colors[index % chart.colors.length] + "\">●</
  // AnalyticsView.qml
  { file: "AnalyticsView.qml", id: "1783372eb3", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // av.result ? "<b>" + av.dateLabel(av.result.start) + "</b> - <b>" + av.
  // AppDetailsDialog.qml
  { file: "AppDetailsDialog.qml", id: "57708b7e1f", why: "description from Rust tabs::description_html (escapes, then adds its own tags)" }, // root.d ? theme.linkCss(linkColor) + root.d.description : ""
  { file: "AppDetailsDialog.qml", id: "2d786b99ce", why: "agreement(): the app name escaped, links through backend.linkHref" }, // root.agreement(true)
  { file: "AppDetailsDialog.qml", id: "23b169e991", why: "agreement(): the app name escaped, links through backend.linkHref" }, // root.agreement(false)
  // AppLinkCard.qml
  { file: "AppLinkCard.qml", id: "ef11cc30b8", why: "card HTML through the engine's sanitizer (backend.safeCardHtml, html_safe::CARD)" }, // text: "<style>a { text-decoration: none; color: " + theme.brandForegro
  { file: "AppLinkCard.qml", id: "ca3d5fa206", why: "card HTML through the engine's sanitizer (backend.safeCardHtml, html_safe::CARD)" }, // backend.safeCardHtml(body.content.subtitle || "")
  { file: "AppLinkCard.qml", id: "9d493fac43", why: "card HTML through the engine's sanitizer (backend.safeCardHtml, html_safe::CARD)" }, // backend.safeCardHtml(body.content.text || "")
  { file: "AppLinkCard.qml", id: "5fd29d6106", why: "every outside string in it is escaped in QML first" }, // card.appCard ? "<style>a { text-decoration: none; color: " + theme.bra
  // AppPermissionsDialog.qml
  { file: "AppPermissionsDialog.qml", id: "eac6ef2ca2", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // "<style>a { color: " + theme.brandForeground1 + "; text-decoration: no
  // AttendanceView.qml
  { file: "AttendanceView.qml", id: "98fa365691", why: "numbers and local times only" }, // parent.modelData.value
  // AudioSettingsPane.qml
  { file: "AudioSettingsPane.qml", id: "45f3fde6ed", why: "the info text is OST's own translation with a fixed link" }, // "<style>a { color: " + theme.brandLink + "; text-decoration: none; }</
  // AvailabilityBox.qml
  { file: "AvailabilityBox.qml", id: "7b90cdec40", why: "noteHtml from Rust presence::sanitize_note_html; the plain note is escaped" }, // box.noteHtml || theme.esc(box.note)
  // BreakoutCsvDialog.qml
  { file: "BreakoutCsvDialog.qml", id: "b54234efcc", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("Your CSV should include one column for breakout room names and o
  // CalendarView.qml
  { file: "CalendarView.qml", id: "61b6671faa", why: "every outside string in it is escaped in QML first" }, // (mb.allDay ? "" : theme.time(root.evStart(mb.ev)).replace(":00", "") +
  // CallAlert.qml
  { file: "CallAlert.qml", id: "7856bbdbfa", why: "rich only for CallWindow's fixed sign-language alert; every other alert is plain" }, // root.richText ? "<style>a { color: " + theme.brandLink + "; text-decor
  // CallQualitySurvey.qml
  { file: "CallQualitySurvey.qml", id: "3becf19899", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("By pressing \"Send feedback\", Report a problem opens with your 
  // CallWindow.qml
  { file: "CallWindow.qml", id: "53688e7226", why: "every outside string in it is escaped in QML first" }, // (win.controlValue("IsRecapEnabled") !== false ? qsTr("Copilot uses you
  { file: "CallWindow.qml", id: "60e6c299ba", why: "every outside string in it is escaped in QML first" }, // qsTr("Last updated by <0>%1</0>").replace("<0>", "<b>").replace("</0>"
  { file: "CallWindow.qml", id: "058b6da145", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // (!win.e2ee ? (win.meeting ? qsTr("This meeting is secured by OST data 
  // CaptionsWindow.qml
  { file: "CaptionsWindow.qml", id: "86bc3dd738", why: "every outside string in it is escaped in QML first" }, // (root.isMeeting ? (root.rttInitiator ? qsTr("RTT (Real-time text) has 
  // ChannelEditDialog.qml
  { file: "ChannelEditDialog.qml", id: "eb46e53624", why: "every outside string in it is escaped in QML first" }, // qsTr("Edit the <b>%1</b> channel").arg(theme.esc(dlg.channel.name || "
  // ChannelMeetingsPane.qml
  { file: "ChannelMeetingsPane.qml", id: "4c5a62e345", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // personRow.me ? ("%1 " + qsTr("(You)", "autosuggest:k9m83y7y2")).arg(pa
  { file: "ChannelMeetingsPane.qml", id: "99a836d1de", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // pane.boldPrefix(personRow.modelData.mail || "", who.text)
  // ChannelMenu.qml
  { file: "ChannelMenu.qml", id: "342079b4d3", why: "the channel name escaped; the files link URI-encoded, the site address with quotes and angle brackets percent-encoded" }, // deleteDialog.channel.channel_type === 1 ? qsTr("Are you sure you want 
  // ChannelNotifyDialog.qml
  { file: "ChannelNotifyDialog.qml", id: "e7d79279f6", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // (dlg.chat ? ((dlg.loaded && dlg.loaded.desktop_off) ? qsTr("Desktop no
  // ChannelPosts.qml
  { file: "ChannelPosts.qml", id: "0a9a084db5", why: "every outside string in it is escaped in QML first" }, // card.subjectText ? theme.markText(card.subjectText, root.markFor(card.
  // ChatRequestView.qml
  { file: "ChatRequestView.qml", id: "2199380fc6", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // (root.mailPrivate ? "<b>" + qsTr("Note: ", "messaging:k6f4shg5b").trim
  { file: "ChatRequestView.qml", id: "2cae8d53d5", why: "every outside string in it is escaped in QML first" }, // theme.linkCss(theme.brandForeground1, true) + theme.esc(qsTr("By selec
  // CloudPicker.qml
  { file: "CloudPicker.qml", id: "9d5152b9e8", why: "every outside string in it is escaped in QML first" }, // dlg.activityText(hr.modelData)
  // ComposeBox.qml
  { file: "ComposeBox.qml", id: "897f3099b9", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // root.bannerText ? root.bannerText : qsTr("There's a draft saved from a
  { file: "ComposeBox.qml", id: "1468a8f050", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("Uploading a copy because a file with the same name is shared %1"
  { file: "ComposeBox.qml", id: "5299751816", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // root.scheduleText(root.editing ? qsTr("Select <strong>Done</strong> to
  { file: "ComposeBox.qml", id: "79773493c4", why: "every outside string in it is escaped in QML first" }, // sug.modelData.count > 0 ? "<b>" + theme.esc(sug.modelData.averageText)
  { file: "ComposeBox.qml", id: "4c0ddd2602", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // prow.action ? prow.modelData.name : root.boldMatch(prow.modelData.name
  { file: "ComposeBox.qml", id: "4233a12bb2", why: "your own roamed draft: edit_html from the engine's sanitizer, else its text escaped" }, // root.conflictDraft ? theme.messageHtml(String(root.conflictDraft.editH
  // ConnectorCard.qml
  { file: "ConnectorCard.qml", id: "d39a1aef77", why: "connector HTML through the engine's sanitizer (backend.safeCardHtml); markdown and plain text escaped by inline()" }, // parent.modelData.para ? theme.linkCss(linkColor) + parent.modelData.pa
  { file: "ConnectorCard.qml", id: "17581d698c", why: "connector HTML through the engine's sanitizer (backend.safeCardHtml); markdown and plain text escaped by inline()" }, // theme.linkCss(linkColor) + parent.modelData
  // ContentCameraDialog.qml
  { file: "ContentCameraDialog.qml", id: "ba13beca6c", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("%1 (only you can see this)").arg("<b>" + qsTr("Preview") + "</b>
  // Conversation.qml
  { file: "Conversation.qml", id: "702ba76cc2", why: "every outside string in it is escaped in QML first (names by html_text.mjs afterNames)" }, // { if (msg.recordingRow) { const e = msg.modelData.event const t = root
  { file: "Conversation.qml", id: "81e841bf77", why: "every outside string in it is escaped in QML first" }, // agentTag || externalTag ? root.senderLabel(msg.modelData) : root.compa
  { file: "Conversation.qml", id: "a744aa1aed", why: "every outside string in it is escaped in QML first" }, // msg.sharedHead === "thread" ? qsTr("Replied in thread: <0>%1</0>").rep
  { file: "Conversation.qml", id: "885f9f0437", why: "message HTML from the engine's sanitizer; a message with no HTML shows its text escaped" }, // part.isQuote ? bubble.textStyle + theme.messageHtml(part.modelData.flo
  { file: "Conversation.qml", id: "1f26bb9052", why: "message HTML from the engine's sanitizer; a message with no HTML shows its text escaped" }, // part.isText ? bubble.textStyle + root.marked(msg.modelData.id, theme.m
  { file: "Conversation.qml", id: "eb56c6c278", why: "message HTML from the engine's sanitizer; a message with no HTML shows its text escaped" }, // msg.modelData.deleted ? qsTr("This message has been deleted.") : bubbl
  { file: "Conversation.qml", id: "7d3cbacbfc", why: "every outside string in it is escaped in QML first" }, // theme.linkCss(theme.brandForeground1, true) + theme.esc(externalBanner
  // CopilotPopover.qml
  { file: "CopilotPopover.qml", id: "d7fb88c983", why: "Copilot's answer sanitized by the engine (compose_copilot -> html_safe::sanitize) before it reaches QML" }, // !pop.shown ? "" : pop.shown.error ? qsTr("Something went wrong. Please
  // DetailsPane.qml
  { file: "DetailsPane.qml", id: "b5e7d8ad78", why: "Rust item_details escapes the comment and activity text and the names in it" }, // ccard.c.text
  { file: "DetailsPane.qml", id: "d6271fac7d", why: "Rust item_details escapes the comment and activity text and the names in it" }, // parent.modelData.text
  { file: "DetailsPane.qml", id: "350441c160", why: "Rust item_details escapes the comment and activity text and the names in it" }, // parent.parent.modelData.text
  // DiscoverView.qml
  { file: "DiscoverView.qml", id: "336f77ac11", why: "every outside string in it is escaped in QML first" }, // !card.hiddenAs ? "" : card.hiddenAs.kind === "AUTHOR" ? qsTr("You won'
  // EnrollmentDone.qml
  { file: "EnrollmentDone.qml", id: "be10bd25ae", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // sec.body + (sec.enrolled ? "" : " <a href=\"privacy\">" + qsTr("Privac
  // EventPeoplePicker.qml
  { file: "EventPeoplePicker.qml", id: "0630dd7b24", why: "every outside string in it is escaped in QML first" }, // root.bolden(row.modelData.name)
  { file: "EventPeoplePicker.qml", id: "1263f0a500", why: "every outside string in it is escaped in QML first" }, // root.kind === "rooms" ? "<font color=\"" + (row.modelData.availability
  // EventsView.qml
  { file: "EventsView.qml", id: "08d95215ae", why: "every outside string in it is escaped in QML first" }, // theme.esc(qc.text) + (qc.required ? " <font color=\"#D13438\">*</font>
  { file: "EventsView.qml", id: "0cb5254e8a", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("They'll be invited when the event is published. Customize your i
  { file: "EventsView.qml", id: "847bf1e7ca", why: "event description sanitized by the engine (events.rs safe_html -> html_safe::sanitize)" }, // eventPage.ev.description ? theme.linkCss(theme.link) + eventPage.ev.de
  { file: "EventsView.qml", id: "e5a2ab99a4", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // { const b = s => "<b>" + s + "</b> " switch (hlBar.k) { case "generati
  { file: "EventsView.qml", id: "7d02982962", why: "the template sanitized by the engine, its tokens filled with escaped values, then sanitized again (TASK-0582)" }, // backend.safeRichHtml(emailEditor.sample(emailEditor.t ? emailEditor.t.body : ""))
  { file: "EventsView.qml", id: "a926355c1e", why: "email template footer sanitized by the engine (events.rs safe_templates)" }, // emailEditor.t ? (emailEditor.t.footer || "") : ""
  // FeedbackWindow.qml
  { file: "FeedbackWindow.qml", id: "c6200adfe6", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // (win.compliment ? qsTr("What did you like?") : qsTr("What did you disl
  { file: "FeedbackWindow.qml", id: "edf093f0a3", why: "every outside string in it is escaped in QML first" }, // (backend.userMail ? qsTr("Signed in as %1.").arg(theme.esc(backend.use
  // FileActions.qml
  { file: "FileActions.qml", id: "94ce07a7f2", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // retry ? message + " <a href=\"retry\" style=\"color:" + theme.brand + 
  // FilePreview.qml
  { file: "FilePreview.qml", id: "fe4edd7709", why: "Rust item_details escapes the comment text and the names in it" }, // cc.modelData.text
  // FindPane.qml
  { file: "FindPane.qml", id: "66d3fea2b4", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // prow.me ? ("%1 " + qsTr("(You)", "autosuggest:k9m83y7y2")).arg(pane.bo
  { file: "FindPane.qml", id: "09ed372618", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // pane.boldPrefix(prow.modelData.mail || "", who.text)
  { file: "FindPane.qml", id: "1093b8733e", why: "every outside string in it is escaped in QML first" }, // hitRow.hasSubject ? theme.markText(hitRow.modelData.subject, pane.term
  { file: "FindPane.qml", id: "090d8da701", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // pane.clamped(hitRow.modelData.text, width)
  { file: "FindPane.qml", id: "de78754675", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // pane.bolded((hitRow.modelData.sender_name || "") + ", " + pane.when(hi
  // ForwardCard.qml
  { file: "ForwardCard.qml", id: "539f7e6a8a", why: "message HTML from the engine's sanitizer; a message with no HTML shows its text escaped" }, // !root.forward ? "" : root.forward.deleted ? "<i>" + qsTr("This message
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
  { file: "KeyboardShortcuts.qml", id: "c6038ba0a8", why: "every outside string in it is escaped in QML first" }, // srow.marked ? root.keysOf(srow.modelData).split("+").map(k => "<span s
  // LobbyToast.qml
  { file: "LobbyToast.qml", id: "a9c7ecf9e6", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("Lobby notifications are muted for the rest of the meeting.") + "
  // Main.qml
  { file: "Main.qml", id: "2576c1fe3e", why: "rich only for the fixed threads and work-location banners (escaped); meeting subjects show as plain text" }, // appBanner.kind === "live" ? (window.liveMeetings.length > 1 ? qsTr("Me
  // MeetingFileShareDialog.qml
  { file: "MeetingFileShareDialog.qml", id: "83d62f6a78", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // "<style>a { color: " + theme.brandForeground1 + "; }</style>" + qsTr("
  // MeetingInfoPane.qml
  { file: "MeetingInfoPane.qml", id: "84d6c6b3ae", why: "meeting body from meeting_info::body_for_display (html_safe::sanitize)" }, // root.info ? "<html><head><style>a { color: " + theme.brandLink + "; te
  // MeetingRecapsView.qml
  { file: "MeetingRecapsView.qml", id: "9176ea3263", why: "every outside string in it is escaped in QML first" }, // chipPop.mode === "task" ? root.taskLine(clip.modelData) : root.mention
  // MentionsView.qml
  { file: "MentionsView.qml", id: "3b1331d82a", why: "every outside string in it is escaped in QML first" }, // (row.dm ? "" : "<span>&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;&nbsp;</span
  // MessageText.qml
  { file: "MessageText.qml", id: "be630c5cc7", why: "message HTML from the engine's sanitizer; a message with no HTML shows its text escaped" }, // !message ? "" : message.deleted ? qsTr("This message has been deleted.
  // NewChat.qml
  { file: "NewChat.qml", id: "f2bbcfe1ce", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.marked(person.modelData.name)
  { file: "NewChat.qml", id: "8c29470363", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.marked(person.second)
  // OdslCards.qml
  { file: "OdslCards.qml", id: "eeff383aa7", why: "every outside string in it is escaped in QML first" }, // (index + 1) + ". " + theme.esc(modelData.question) + (who ? " <font co
  // OneDriveShare.qml
  { file: "OneDriveShare.qml", id: "c08712b346", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // "<b>" + qsTr("Link copied.") + "</b> " + root.copied
  { file: "OneDriveShare.qml", id: "3b1a4f9499", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("This file has not been shared with a group yet.") + " <a href=\"
  { file: "OneDriveShare.qml", id: "7ef8813573", why: "every outside string in it is escaped in QML first" }, // root.person ? theme.esc(root.person.name || "") + " <b>" + (root.perso
  { file: "OneDriveShare.qml", id: "75a58d120d", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // (direct.expanded ? "<b>" + qsTr("Direct Access") + "</b>" : qsTr("Dire
  // OneDriveView.qml
  { file: "OneDriveView.qml", id: "7eb4557eee", why: "every outside string in it is escaped in QML first" }, // (fc.modelData.actor ? "<b>" + theme.esc(fc.modelData.actor) + "</b> " 
  { file: "OneDriveView.qml", id: "0f87b3c62d", why: "every outside string in it is escaped in QML first" }, // (a.lead ? "<b>" + theme.esc(a.lead) + "</b> " + theme.esc(a.rest) : th
  // PeoplePane.qml
  { file: "PeoplePane.qml", id: "697048a6e4", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.boldedPrefix(opt.modelData.name || "", root.query)
  { file: "PeoplePane.qml", id: "edfa5e34f8", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.boldedPrefix(opt.modelData.detail || "", root.query)
  // PeopleTagPicker.qml
  { file: "PeopleTagPicker.qml", id: "2c2914514b", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(parent.modelData.name, root.query)
  { file: "PeopleTagPicker.qml", id: "b05ecc54f9", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(parent.modelData.sub, root.query)
  // PeopleView.qml
  { file: "PeopleView.qml", id: "f5c51d1bed", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // so.modelData.phone ? theme.esc(so.modelData.phone) : root.bolded(so.mo
  { file: "PeopleView.qml", id: "ed267167be", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.boldedPrefix(so.modelData.detail || "", pickInput.text)
  { file: "PeopleView.qml", id: "510651edac", why: "every outside string in it is escaped in QML first" }, // qsTr("Do you want to delete the contact %1?").arg("<b>" + theme.esc(de
  // PersonalEventPage.qml
  { file: "PersonalEventPage.qml", id: "9ad2021051", why: "event body sanitized by the engine (calendar.rs body_html -> html_safe::sanitize)" }, // root.ownDetails(root.detail.body_html)
  // PostThread.qml
  { file: "PostThread.qml", id: "dee0551312", why: "every outside string in it is escaped in QML first" }, // win.postSubject ? theme.markText(win.postSubject, win.markFor(postItem
  { file: "PostThread.qml", id: "4738be4990", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // { if (!rep.callRow) return "" const m = rep.modelData, s = m.call_seco
  // PremiumDialog.qml
  { file: "PremiumDialog.qml", id: "30d2e7b298", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("You’ve got %1 left to enjoy your free trial of Teams Premium").a
  // ProfileCard.qml
  { file: "ProfileCard.qml", id: "f037097823", why: "every outside string in it is escaped in QML first" }, // qsTr("%1 is using Teams with an account managed by an organization.").
  { file: "ProfileCard.qml", id: "b89befbf9c", why: "every outside string in it is escaped in QML first" }, // theme.esc(rule.lead) + "<b>" + theme.esc(rule.bold) + "</b>" + theme.e
  { file: "ProfileCard.qml", id: "378fd82efc", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("If your contact is based in the European Economic Area or Switze
  // QuickListView.qml
  { file: "QuickListView.qml", id: "a1b04a21da", why: "every outside string in it is escaped in QML first" }, // row.dm && !row.rem && row.modelData.sender_mri !== backend.userMri ? t
  // ReasoningBlock.qml
  { file: "ReasoningBlock.qml", id: "f4bbf54262", why: "every outside string in it is escaped in QML first" }, // step.modelData.title
  // RecapTemplateEditor.qml
  { file: "RecapTemplateEditor.qml", id: "80ed4d3b71", why: "suggestion labels are OST's own translations" }, // sugg.all[i].label.replace("<0>", "<font>").replace("</0>", "</font>")
  { file: "RecapTemplateEditor.qml", id: "2e62a218db", why: "suggestion labels are OST's own translations" }, // pillBtn.modelData.label.replace("<0>", "<font color=\"" + theme.brandF
  { file: "RecapTemplateEditor.qml", id: "58fde0f59c", why: "Copilot's Markdown through theme.safeMarkdown (no images, no HTML)" }, // theme.safeMarkdown(root.previewText)
  // RecapWindow.qml
  { file: "RecapWindow.qml", id: "954c66594e", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // (win.leftPill === "Topics" ? qsTr("In some situations, AI isn't able t
  { file: "RecapWindow.qml", id: "86affab4a8", why: "every outside string in it is escaped in QML first" }, // (topic.modelData.title ? "<b>" + theme.esc(topic.modelData.title) + ":
  { file: "RecapWindow.qml", id: "730c4d57ee", why: "every outside string in it is escaped in QML first" }, // "<b>" + theme.esc(parent.modelData.topic) + ":</b> " + theme.esc(paren
  { file: "RecapWindow.qml", id: "e14a72850d", why: "every outside string in it is escaped in QML first" }, // (parent.modelData.title ? "<b>" + theme.esc(parent.modelData.title) + 
  { file: "RecapWindow.qml", id: "964ca717e6", why: "every outside string in it is escaped in QML first" }, // "<b>" + theme.esc(modelData.speaker || "") + "</b> " + qsTr("mentioned
  { file: "RecapWindow.qml", id: "f4a60e60c1", why: "every outside string in it is escaped in QML first" }, // { const t = raw, a = modelData.nameStart, n = modelData.nameLength con
  { file: "RecapWindow.qml", id: "93dce16039", why: "Copilot's Markdown through theme.safeMarkdown (no images, no HTML)" }, // theme.safeMarkdown(win.summaryText)
  // RecordingConsent.qml
  { file: "RecordingConsent.qml", id: "42885699c7", why: "the notice's HTML is built in Rust (recording_consent::notice), which escapes the starters' names and the privacy link" }, // root.failure ? root.failure.text : theme.linkCss(theme.brandLink) + (root.info ? root.info.
  { file: "RecordingConsent.qml", id: "9d871569b0", why: "translations plus the privacy link, escaped with theme.esc" }, // theme.linkCss(theme.brandLink, true) + dlg.text
  // ReportDialog.qml
  { file: "ReportDialog.qml", id: "9074292fcf", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("Information about this message will be shared with your IT admin
  // ReportUserDialog.qml
  { file: "ReportUserDialog.qml", id: "0e23f637b3", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("Thank you for reporting a concern to Microsoft. We take your saf
  // SearchSuggest.qml
  { file: "SearchSuggest.qml", id: "00cc6b6671", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // pr.kind === "pcs" ? qsTr("%1 in all results").arg("<b>" + theme.esc(pr
  { file: "SearchSuggest.qml", id: "76f3adf293", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // pr.kind === "person" || (pr.kind === "chat" && root.mode === "goto") ?
  { file: "SearchSuggest.qml", id: "b7f32de664", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(er.it.title)
  { file: "SearchSuggest.qml", id: "bb9982ef35", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.eventTime(er.it)
  { file: "SearchSuggest.qml", id: "cc69ad3af4", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // theme.esc(mr.it.prefix) + root.bold(String(mr.it.title || "").replace(
  { file: "SearchSuggest.qml", id: "8586d5c39d", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(mr.it.topic || "")
  { file: "SearchSuggest.qml", id: "42f62f1931", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(parent.place)
  { file: "SearchSuggest.qml", id: "c106efa2f3", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // qsTr("Ask Copilot about") + " <b>" + theme.esc(cr.it.title) + "</b>"
  // SearchView.qml
  { file: "SearchView.qml", id: "678a33f160", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // mc.place ? root.bold(mc.place.team.name) + " &nbsp;›&nbsp; " + root.bo
  { file: "SearchView.qml", id: "2fd8cc6152", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // (root.isMe(mc.h.sender_mri) ? ("%1 " + qsTr("(You)", "autosuggest:k9m8
  { file: "SearchView.qml", id: "83bcf2ce18", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.marked(mc.h.text || "")
  { file: "SearchView.qml", id: "e79e1895ad", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(parent.parent.c.name)
  { file: "SearchView.qml", id: "196c93e7f7", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(parent.modelData.name)
  { file: "SearchView.qml", id: "e15741641f", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(parent.parent.parent.parent.f.file_name)
  { file: "SearchView.qml", id: "06939b491a", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.marked(parent.parent.parent.f.text)
  { file: "SearchView.qml", id: "a1194392e4", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // (root.isMe(parent.parent.p.mri) ? ("%1 " + qsTr("(You)", "autosuggest:
  { file: "SearchView.qml", id: "2df683def4", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(parent.parent.e.subject)
  { file: "SearchView.qml", id: "62983acd71", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(root.chatName(parent.modelData.thread) || parent.modelData.f
  { file: "SearchView.qml", id: "6ca9493412", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(parent.modelData.text || "")
  { file: "SearchView.qml", id: "93a984acae", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bold(gcard.modelData.file_name || "")
  // SettingsParts.qml
  { file: "SettingsParts.qml", id: "3e040b89e1", why: "rich only for SettingsView's own subtitles (their link escaped)" }, // card.subtitle
  { file: "SettingsParts.qml", id: "04272db255", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // sr.link ? sr.sublabel + " <a href=\"link\">" + sr.link + "</a>" : sr.s
  // SettingsView.qml
  { file: "SettingsView.qml", id: "a144ba08cf", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // lead.replace("<a>", "<a href=\"learn\">") + " <a href=\"privacy\">" + 
  { file: "SettingsView.qml", id: "ea56362af2", why: "every outside string in it is escaped in QML first" }, // workLocationCard.outlookNote
  { file: "SettingsView.qml", id: "05346e4225", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("Blocking a user prevents you from seeing their messages. They wi
  { file: "SettingsView.qml", id: "5a4cc37841", why: "every outside string in it is escaped in QML first" }, // theme.esc(sug.modelData.text).replace(/\[([^\]]*)\]/g, "<b><font color
  { file: "SettingsView.qml", id: "6bb63a4f7d", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("Control what your apps can access when using Teams. Some apps ha
  { file: "SettingsView.qml", id: "134df694ea", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("You have OST version <0>%1</0>.").arg(Qt.application.version).re
  { file: "SettingsView.qml", id: "a2f4d9396d", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("<0>Early Access</0> through").replace("<0>", "<b>").replace("</0
  // ShareFileDialog.qml
  { file: "ShareFileDialog.qml", id: "cd8be50b85", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bolded(sug.modelData.name)
  { file: "ShareFileDialog.qml", id: "8d89ac4c97", why: "search highlight: the helper escapes the text, then adds its own <b>/<span>" }, // root.bolded(sug.modelData.sub)
  // StoreView.qml
  { file: "StoreView.qml", id: "401e153fbb", why: "every outside string in it is escaped in QML first" }, // "<b>" + theme.esc(card.app.average_text) + "</b> (" + theme.esc(card.a
  // TabAboutDialog.qml
  { file: "TabAboutDialog.qml", id: "a6f7ae4859", why: "description from Rust tabs::description_html (escapes, then adds its own tags)" }, // aboutDialog.about ? theme.linkCss(linkColor) + aboutDialog.about.descr
  { file: "TabAboutDialog.qml", id: "dcee393279", why: "the developer name escaped, links through backend.linkHref" }, // aboutDialog.about ? "<a href=\"" + backend.linkHref(aboutDialog.about.
  { file: "TabAboutDialog.qml", id: "d8a1caa0ba", why: "the developer name escaped, links through backend.linkHref" }, // aboutDialog.about ? qsTr("By using this tab, you agree to the develope
  // TeamActionDialog.qml
  { file: "TeamActionDialog.qml", id: "cd83249b84", why: "the body's team name is escaped (dlg.esc)" }, // dlg.spec.body
  // TeamAppsView.qml
  { file: "TeamAppsView.qml", id: "2bba7e6eab", why: "only OST's own strings: translations, theme colours, numbers, fixed links" }, // qsTr("Outgoing webhooks allow you to send commands to services that re
  // TitleBar.qml
  { file: "TitleBar.qml", id: "250645379e", why: "every outside string in it is escaped in QML first" }, // root.boxStyled
  { file: "TitleBar.qml", id: "ad8e573957", why: "your own status note: Rust presence::note_html, else escaped" }, // "<style>.mention, .mention-me { color: " + theme.brandForeground1 + ";
  // TranscriptPane.qml
  { file: "TranscriptPane.qml", id: "3f7c315e84", why: "every outside string in it is escaped in QML first" }, // row.speech ? "<style>p { line-height: 20px; -qt-line-height-type: fixe
  // VideoClipRecorder.qml
  { file: "VideoClipRecorder.qml", id: "71d7e0abe5", why: "your own teleprompter script, escaped" }, // { const esc = w => theme.esc(w) let k = 0 const lines = rec.script.spl
  // VoicemailTransferPicker.qml
  { file: "VoicemailTransferPicker.qml", id: "4324a73e44", why: "every outside string in it is escaped in QML first" }, // row.modelData.kind === "pstn" ? theme.esc(row.modelData.name) : root.m
];
