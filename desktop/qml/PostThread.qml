// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Window
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import "hover_bar.js" as HoverPlace
import "keyed_rows.js" as KeyedRows
import "draft_keys.mjs" as DraftKeys

// A channel post's conversation: Teams' post view. It fills the channel's
// pane ("See details", inPane) or a window of its own (ThreadWindow,
// Teams' "Open conversation in new window"), measured on winpc
// (2026-11-09 window, 2026-11-10 pane, OST Test Team > General).
// - Header (entity-header: 61 tall, a 0.67 px #E0E0E0 line under it,
//   padding 0 7 0 20): the team's picture (32) at 20; the channel's name
//   (14/20 semibold) at 62, 9.7 down; "Post by {author}" (12/16, #616161)
//   under it, 31.7 down. At the right, in the pane: Go to channel (a text
//   button, 31.3 tall) and Open in new window (32), then a 1 px #F0F0F0 line
//   (from 18 down), Find in post (32) and More (32); in the window only the
//   line and More: Find in post (Ctrl+F), then Follow / Unfollow thread.
//   While finding, Find in post's toggle is brand.
// - Open Copilot (Teams' channel-copilot-button in its channel L2 header,
//   measured on winpc 2026-11-23, TASK-0263, OST Test Team > General and
//   OST test channel): after the line, before Find in post (pane: Go to
//   channel, Open in new window, line, Copilot W-107, Find W-75, More
//   W-43). Find in post shows only where the header is at least 640 wide,
//   else it is More's first item (a 588 wide window; the pane with
//   Copilot open). Open, Copilot's 360 pane (CopilotPane) sits at the
//   right and the post narrows beside it (a window too narrow for both:
//   the pane covers it); the button turns brand and filled ("Close
//   Copilot"), Alt+C toggles it, and Go to channel closes both. The app is
//   told the post as a channel thread (ChannelL2) whose reference names
//   the team, the channel and the post.
// - The thread on the channel page, 7 from the top: in the pane the post
//   and its replies centred at the channel's card width, in the window one
//   card 30 in (radius 8, Fluent shadow 4). The post: the author's 32 px
//   picture at (18, 16), the name (14/20) at 60, 13.4 down, the time
//   (12/17.14, #616161) under it at 33.4 (then "Edited"), the subject
//   (18/25.7 semibold) and text at (18, 64), its reactions 17 under the
//   text with the add button. A 0.67 px #F0F0F0 line, then each reply: a
//   20 px picture at (18, 8), the name (12/17.14) at 50, 8 down, the time
//   under it (25.1 down, then "Edited"), the text at (50, 42.2), 8 below
//   it. A channel meeting's post is its call start (subject `Meeting in
//   "<channel>"`, "… ended" once over); its call ends show as Teams' rows:
//   the video glyph (20, #616161) at (18, 16), the time and "Meeting ended:
//   <b>duration</b>" (12/16) at 54, 14 down.
// - "Reply in thread": Teams' compose at the bottom.
// - From Followed threads (`slice`, measured on winpc 2026-11-24, TASK-0265)
//   the view is the 512 wide place beside the list: no Find in post, and
//   Copilot is More's first item ("Copilot", Alt+C) until it is open (then
//   the button, brand, before More); More is Copilot and Follow/Unfollow
//   thread. Elsewhere More is Find in post (when it isn't inline), Follow
//   / Unfollow thread and View Copilot history (Teams' viewSummaryHistory:
//   its own Copilot's history for the post, in the Copilot pane's place),
//   with no divider. The header's second line is the post's subject
//   ("Post by {author}" without one). Under 720 wide the card is 30 in;
//   a window from 720 wide is the pane's wide layout, the card at most 910.
// - Followed Threads channel (chatThread, winpc 2026-11-24): first message
//   in header over Main's followedChat. More adds Mark as unread and Copy link.
// - Channel meetings show the title and a ScheduledMeetingCard above the text.
Item {
    id: win
    readonly property Theme th: theme
    readonly property var chatApi: Backends.chat
    readonly property var appApi: Backends.core
    BotCardActions { id: botCards; threadId: win.channelId; chatApi: win.chatApi; appApi: win.appApi }
    property string channelId: ""
    property string rootId: ""
    property string teamId: ""
    property string teamName: ""
    property string channelName: ""
    property string myName: ""
    /// In the channel's pane (Teams' post view) rather than a window.
    property bool inPane: false
    /// Opened from Followed threads.
    property bool slice: false
    /// A Threads-layout channel's thread (from Followed threads): only the
    /// header here; Main shows the thread as a chat under it (Teams'
    /// message pane with the "Send to" compose).
    property bool chatThread: false
    /// Opening a threads channel's thread here reads it too (Activity's,
    /// as ThreadsPane does: the bookmark cleared, read to the newest).
    property bool readsChatThread: false
    /// The message the view was opened at (Teams' deep link, from an
    /// Activity item, TASK-0409): once the thread is loaded it is scrolled
    /// to the middle of the view; one that is gone gets Teams' banner over
    /// the thread instead (MessagePane _handleDeepLinking: "This message
    /// has been deleted." for a deleted one, "Unable to find the message"
    /// for one that isn't there), until its close button is pressed.
    property string deeplinkId: ""
    /// "", "shown", "deleted" or "notfound".
    property string deeplinkState: ""
    property bool deeplinkBannerClosed: false
    onDeeplinkIdChanged: { deeplinkState = ""; deeplinkBannerClosed = false; Qt.callLater(resolveDeeplink) }
    function resolveDeeplink() {
        if (!deeplinkId || chatThread || !post) return
        const m = thread.find(x => x.id === deeplinkId)
        const was = deeplinkState
        deeplinkState = !m ? "notfound" : m.deleted ? "deleted" : "shown"
        if (deeplinkState === "shown" && was !== "shown") centerOn(deeplinkId)
        else if (deeplinkState !== "shown") centeredId = ""
        console.info("POSTVIEW deeplink", deeplinkId, deeplinkState)
    }
    readonly property string deeplinkBanner: deeplinkBannerClosed || chatThread ? ""
        : deeplinkState === "deleted" ? qsTr("This message has been deleted.", "messaging:k7ybb74l7")
        : deeplinkState === "notfound" ? qsTr("Unable to find the message")
        : ""
    /// Teams scrolls a deep-linked message to the middle (scrollToIndex
    /// "center") and keeps it there while the thread settles; scrolling by
    /// hand lets go.
    property string centeredId: ""
    function centerOn(id) { centeredId = id; Qt.callLater(placeCentered) }
    function placeCentered() {
        if (!centeredId) return
        let item = null
        if (centeredId === rootId) item = postItem
        else {
            const i = replies.findIndex(m => m.id === centeredId)
            item = i >= 0 ? replyRepeater.itemAt(i) : null
        }
        if (!item) return
        const y = item.mapToItem(card, 0, 0).y + card.y
        flick.contentY = Math.max(0, Math.min(flick.contentHeight - flick.height, y + item.height / 2 - flick.height / 2))
    }
    signal goToChannel()
    /// A channel meeting's calendar card: Join, and its details.
    signal joinMeeting(string url, string title)
    signal openMeetingDetails(string url, string start)
    signal popOut()
    /// A post's or reply's file card was opened: Teams' file viewer (when
    /// `canOpenFiles`; else the browser opens it).
    signal openFileRequested(var file)
    property bool canOpenFiles: false
    /// A meeting end's Attendance card: the meeting's organizer, its post
    /// and the call.
    signal openAttendance(string organizer, string message, string call)
    readonly property string threadKey: channelId + ";messageid=" + rootId
    /// The post and its replies, oldest first.
    // A thread the harness gives (--outer-win-test, TASK-0972) instead of the backend's.
    property var threadForTest: null
    readonly property var thread: {
        if (win.threadForTest) return win.threadForTest
        const all = win.chatApi.threadWindowsJson ? JSON.parse(win.chatApi.threadWindowsJson) : {}
        return all[threadKey] || []
    }
    readonly property var post: thread.find(m => m.id === rootId) || null
    // Opening a post's conversation reads its replies, as Teams does: the
    // reply chain's read state (rcmetadata `ch`) moves to its newest
    // message and a Mark as unread bookmark (`chb`) is cleared, so the
    // channel's replies line is no longer bold.
    readonly property string newestId: {
        const ms = thread.filter(m => m.kind === "message" && !m.deleted && /^[0-9]+$/.test(String(m.id)))
        return ms.length ? ms[ms.length - 1].id : ""
    }
    property string markedTo: ""
    // (Only while you can see it: in the active window; it catches up when
    // the window is active again, as Teams' own read marking does.)
    readonly property bool windowActive: Window.active
    onWindowActiveChanged: if (windowActive) Qt.callLater(markRead)
    function markRead() {
        if ((chatThread && !readsChatThread) || !post || !visible || !windowActive || !rootId) return
        if ((Number(post.thread_bookmark) || 0) > 0 && markedTo !== "clear:" + rootId) {
            markedTo = "clear:" + rootId
            win.chatApi.setThreadRead(rootId, "clear", "")
        }
        if (newestId && Number(newestId) > (Number(post.thread_read_to) || 0) && markedTo !== newestId) {
            markedTo = newestId
            win.chatApi.setThreadRead(rootId, "read", newestId)
        }
    }
    onNewestIdChanged: Qt.callLater(markRead)
    onVisibleChanged: if (visible) Qt.callLater(markRead)
    /// The header's second line, as Teams' channelDrillDownHeaderBaseData
    /// takes it: a meeting's title (`properties.meeting`), else the post's
    /// title or subject; a Threads channel's thread names its first
    /// message; otherwise "Post by {author}".
    readonly property string headerTitle: {
        if (!post) return ""
        const t = post.meeting_title || post.subject || ""
        if (t) return t
        if (chatThread) return String(post.text || "").split("\n")[0]
        return qsTr("Post by %1").arg(senderOf(post))
    }
    readonly property var scheduledMeeting: post ? post.scheduled_meeting || null : null
    readonly property bool copilotAvailable: { try { return !!JSON.parse(Backends.chat.composeCopilotJson || "{}").channelPost } catch (e) { return false } }
    property bool copilotOpen: false
    onRootIdChanged: { copilotOpen = false; psel.stop(); centeredId = ""; readAtOpen = -1 }
    // Teams' "Last read" line (last-read-line) before the first reply that
    // came after where the thread was read to when it opened; it stays
    // there while the view is open (opening marks the thread read).
    property real readAtOpen: -1
    readonly property string lastReadBefore: {
        if (readAtOpen <= 0 || selecting) return ""
        const r = replies.find(m => m.kind === "message" && !m.mine && Number(m.id) > readAtOpen)
        return r ? r.id : ""
    }
    onCopilotAvailableChanged: if (!copilotAvailable) copilotOpen = false
    onCopilotOpenChanged: if (copilotOpen) { finding = false; viewingFound = false; historyOpen = false }
    /// View Copilot history's pane (in Copilot's place).
    property bool historyOpen: false
    onHistoryOpenChanged: if (historyOpen) { copilotOpen = false; finding = false; viewingFound = false }
    function toggleCopilot() {
        if (!copilotAvailable) return
        copilotOpen = !copilotOpen
        console.info("COPILOT post view", copilotOpen)
    }
    /// The post as Copilot's pane names it: the team's thread, the channel,
    /// the post, the team's group.
    readonly property var copilotRequest: {
        if (!copilotOpen || !rootId) return null
        const teams = Backends.chat.teamsJson ? JSON.parse(Backends.chat.teamsJson) : []
        const t = teams.find(t => t.id === win.teamId) || teams.find(t => (t.channels || []).some(c => c.id === win.channelId)) || {}
        return { kind: "channel", thread: { teamId: t.thread_id || "", channelId: win.channelId, replyChainId: win.rootId, groupId: t.id || win.teamId,
                                            tenantId: Backends.core.tenantId(), teamInReference: true } }
    }
    // Copilot's pane beside the post, or over all of it when there is no
    // room for both.
    readonly property bool copilotCovers: (copilotOpen || historyOpen) && width - 360 < 320
    readonly property real paneW: (copilotOpen || historyOpen) && !copilotCovers ? 360 : 0
    readonly property real viewW: width - paneW
    readonly property bool findInline: viewW >= 640
    // Teams shows a channel meeting's Attendance card to its organizer
    // (the join link's Oid).
    readonly property string meetingOrganizer: {
        const u = post ? (post.meeting_join_url || "") : ""
        let d = u
        try { d = decodeURIComponent(u) } catch (e) {}
        const m = d.match(/"Oid"\s*:\s*"([0-9a-fA-F-]{36})"/)
        return m ? m[1].toLowerCase() : ""
    }
    readonly property bool canSeeAttendance: meetingOrganizer !== "" && meetingOrganizer === Backends.core.userOid
    // Replies: messages, and a meeting's call starts and ends where they
    // came, as Teams' post view lists them (a reply Meet Now's
    // "Meeting started" rows, winpc 2026-12-01, TASK-0431). A channel
    // meeting's own start is the post, so it shows no row of its own.
    // Your scheduled replies wait at the end ("Sending on {day} at {time}",
    // Edit and ··· Delete), as in the posts list (TASK-0424). The window's
    // channel's list (windowScheduledJson), and the open channel's.
    readonly property var scheduledReplies: {
        const seen = {}, out = []
        for (const j of [Backends.chat.windowScheduledJson, Backends.chat.scheduledJson]) {
            let list = []
            try { list = JSON.parse(j || "[]") } catch (e) {}
            for (const s of list) {
                if (s.conversation !== threadKey || seen[s.id]) continue
                seen[s.id] = true
                out.push(Object.assign({}, s.message, { id: "scheduled:" + s.id, draft_id: s.id, scheduled_at: s.send_at_ms, mine: true, kind: "message", reactions: [], root_id: rootId }))
            }
        }
        return out.sort((a, b) => a.scheduled_at - b.scheduled_at)
    }
    readonly property var replies: thread.filter(m => m.id !== rootId && !(meetingPost && m.kind === "call" && m.call_state === "started" && !!m.call_id && m.call_id === post.call_id)).concat(chatThread ? [] : scheduledReplies)
    // The replies' rows, kept by id and changed in place (keyed_rows.js,
    // as Conversation's rows, TASK-0457): a new reply, a reaction or the
    // scheduled list read again leaves the other rows' delegates as they
    // are, so a reply being edited keeps what was typed in it (TASK-0918).
    ListModel { id: replyModel }
    readonly property var replyStore: new Map()
    readonly property var replyRows: ({})
    function syncReplies() { KeyedRows.sync(replyModel, win.replyStore, win.replyRows, win.replies, win.channelId + ";" + win.rootId) }
    onRepliesChanged: syncReplies()
    // A channel meeting's post: live while a start has no end.
    readonly property bool meetingPost: !!post && post.kind === "call"
    readonly property bool meetingLive: meetingPost && thread.some(m => m.kind === "call" && m.call_state === "started" && m.call_active)
    readonly property string postSubject: !post ? "" : meetingPost
        ? (meetingLive ? (post.meeting_title || qsTr("Meeting in \"%1\"").arg(channelName)) : qsTr("%1 ended").arg(post.meeting_title || qsTr("Meeting in \"%1\"").arg(channelName)))
        : (post.subject || "")
    // Call events name people only by MRI.
    readonly property var peopleNames: win.appApi.peopleNamesJson ? JSON.parse(win.appApi.peopleNamesJson) : ({})
    function senderOf(m) { return !m ? "" : m.sender || peopleNames[m.sender_mri] || "" }
    // Author pictures show presence from the same poll as ChannelPosts.
    readonly property var presences: {
        const out = {}
        try { const m = JSON.parse(win.chatApi.peoplePresenceJson || "{}"); for (const k in m) out[k.toLowerCase()] = m[k] } catch (e) {}
        return out
    }
    function presenceOf(m) {
        const mri = String((m && !m.sender_app && m.sender_mri) || "").toLowerCase()
        return mri.indexOf("8:orgid:") === 0 ? (presences[mri] || "") : ""
    }
    onThreadChanged: {
        const ask = Array.from(new Set(thread.filter(m => !m.sender_app && String(m.sender_mri || "").toLowerCase().indexOf("8:orgid:") === 0 && !(String(m.sender_mri).toLowerCase() in presences)).map(m => m.sender_mri)))
        if (ask.length) win.chatApi.loadPresences(JSON.stringify(ask))
        if (deeplinkId && (deeplinkState === "" || deeplinkState === "notfound")) Qt.callLater(resolveDeeplink)
    }
    onPostChanged: {
        if (post && readAtOpen < 0) readAtOpen = Number(post.thread_read_to) || 0
        if (post && !post.sender && post.sender_mri && !peopleNames[post.sender_mri]) win.appApi.resolveNames(JSON.stringify([post.sender_mri]))
        Qt.callLater(markRead)
    }
    // The card: the channel's width in the pane, 30 in in the window.
    // In the pane, Teams' channel-replies-runway (14 in) pads the card
    // 16 in and 7 down, or 74 in and 20 down where the view (its
    // slot-container) is at least 720 wide (measured on winpc
    // 2026-11-30: 666 and 832 wide). There the post's time sits on its
    // name's line. A window from 720 wide too (winpc 2026-12-01,
    // TASK-0423): the card at most 910 (91rem), centred in the window less
    // its 2 px edge, 20 down; the reply box 76 into a footer of at most
    // 1056 (78 at the right).
    readonly property bool wide: viewW >= 720
    readonly property real cardW: inPane ? Math.min(1100, viewW - 2 * (wide ? 88 : 30)) : wide ? Math.min(910, viewW - 178) : viewW - 62
    readonly property real cardX: inPane ? (viewW - cardW) / 2 : wide ? (viewW - 2 - cardW) / 2 : 30
    readonly property real footerX: !inPane && wide ? Math.max(0, (viewW - 2 - 1056) / 2) : 0
    readonly property real cardY: wide ? 20 : 7
    // Find in post: Teams' find pane over the window (under its title
    // row). A result opens in the thread with the terms marked; Escape goes
    // back to the results.
    property bool finding: false
    property bool viewingFound: false
    property var findMark: ({ id: "", terms: [] })
    function markFor(id) { return id && findMark.id === id ? findMark.terms : [] }
    /// A Threads channel's thread is shown as a chat by Main (Activity's
    /// activityChat): a found message or a Copilot source goes there.
    signal showInChat(string id, var terms)
    function showFound(id, terms) {
        if (chatThread) { findMark = { id: id, terms: terms || [] }; viewingFound = true; showInChat(id, terms || []); return }
        findMark = { id: id, terms: terms || [] }
        viewingFound = true
        Qt.callLater(() => {
            if (id === rootId) { flick.contentY = 0; return }
            var i = replies.findIndex(m => m.id === id)
            var item = i >= 0 ? replyRepeater.itemAt(i) : null
            if (item) flick.contentY = Math.max(0, Math.min(flick.contentHeight - flick.height, item.mapToItem(card, 0, 0).y + card.y - flick.height / 3))
        })
    }
    Rectangle { anchors.fill: parent; color: win.th.channelPage }
    property string openedKey: ""
    function reopen() {
        const key = channelId && rootId ? threadKey : ""
        if (key === openedKey) return
        if (openedKey) { const p = openedKey.split(";messageid="); Backends.chat.closeThreadWindow(p[0], p[1]) }
        openedKey = key
        if (openedKey) Backends.chat.openThreadWindow(channelId, rootId)
        // The post's kept reply draft into the (empty) reply box; a threads
        // channel's thread is a Conversation, which keeps its own (TASK-1014).
        if (openedKey && !win.chatThread) DraftKeys.takeKept(Backends.chat, compose, openedKey)
    }
    // Opening the thread changes threadWindowsJson, which `thread` reads.
    // threadKey can change while `thread` itself is being worked out (the
    // view's first read of it evaluates channelId and rootId), so opening
    // there re-entered `thread`: "Binding loop detected for property
    // thread" (TASK-0432). It opens just after instead; the timer is the
    // view's own, so nothing opens once the view is gone.
    Timer { id: reopenLater; interval: 0; onTriggered: win.reopen() }
    // Another post in the same view (Activity's): the reply box starts
    // empty, so nothing typed or attached for one post goes to another.
    onThreadKeyChanged: { resetCompose(); reopenLater.restart() }
    function resetCompose() {
        // (The last post's kept draft stays kept: not emptied by the person.)
        compose.keptDraftKey = ""
        emptyReply()
    }
    /// The reply box emptied of all a reply sends (sendAsReply): its text,
    /// pictures, Loop component and previews, quote, delivery option and
    /// schedule, files, cloud files and clip. Discard, and another post in
    /// a view that keeps its box (Activity, Followed threads, a channel's
    /// post view): the last post's Important or time went with the next
    /// one's reply (0.6.3), as a clip recorded for it did.
    function emptyReply() {
        compose.quote = null
        compose.importance = ""
        compose.scheduleAt = 0
        compose.clear()
        win.pendingFiles = []
        cloudAttach.clear()
        // (Its recording deleted, one still being stored too: its upload
        // finds no box. A view with no recorder has none to drop.)
        if (compose.videoClip) win.clipDropRequested(compose)
        compose.videoClip = null
    }
    Component.onCompleted: { syncReplies(); reopen() }
    Component.onDestruction: if (openedKey) { const p = openedKey.split(";messageid="); Backends.chat.closeThreadWindow(p[0], p[1]) }

    // Test hooks.
    function composeForTest() { return compose }
    function hostForTest() { return thost }
    function postItemForTest() { return postItem }
    // (--undo-mention-test, TASK-0418: the Undo buttons shown are in it.)
    function undoRootForTest() { return card }
    function flickForTest() { return flick }
    /// Each reply's row as drawn: its place in the card and how it shows.
    function replyRowsForTest() {
        const out = []
        for (let i = 0; i < replyRepeater.count; i++) {
            const slot = replyRepeater.itemAt(i)
            const r = slot ? slot.repForTest : null
            if (!r) continue
            const p = r.mapToItem(card, 0, 0)
            out.push({ id: r.modelData.id, deleted: !!r.modelData.deleted, tomb: r.tomb, scheduled: r.scheduled, kind: r.modelData.kind,
                       y: Math.round(p.y * 10) / 10, h: Math.round(r.height * 10) / 10, bodyY: r.bodyY, text: String(r.modelData.text || "").slice(0, 50) })
        }
        return out
    }
    function findPaneForTest() { return findPane }
    function moreMenuForTest() { moreMenu.parent = moreButton; moreMenu.x = moreButton.width - moreMenu.implicitWidth; moreMenu.y = moreButton.height; moreMenu.open() }

    // The thread's message actions: its own menus and pickers, here.
    MessageHost {
        id: thost
        messages: win.thread
        isChannel: true
        // (Share to Outlook names the conversation the view shows.)
        chatId: win.channelId
        teamId: win.teamId; teamName: win.teamName; chatName: win.channelName
        defaultBox: compose
        onQuoteRequested: m => { compose.quote = { message_id: m.id, sender_mri: m.sender_mri || "", sender_name: m.sender || "", preview: m.quote_text || m.text || "" }; compose.focusEditor() }
        onReactRequested: (id, key, on) => Backends.chat.toggleReaction(id, key, on)
        onDeleteRequested: id => Backends.chat.deleteMessage(id)
        // Forward ▸ Multiple messages: the post and its replies (Teams'
        // channel L2, enableForwardMultiselectChannelPane).
        multiselectContexts: win.chatThread ? [] : ["post", "reply"]
        onMultiselectRequested: (m, context) => win.startSelecting(m)
        onForwarded: if (win.selecting) win.stopSelecting()
        // Ask Copilot (Teams' canAskCopilot in a channel's L2 view, where
        // its Copilot is: CopilotFromChannelsL2Header): the post view's
        // Copilot pane, asked about the message.
        canAskCopilot: win.copilotAvailable && !win.chatThread && !!win.rootId
        onAskCopilotRequested: m => win.askCopilot(m)
    }
    // Ask Copilot (629737 `da` for a channel: the post's Copilot pane gets
    // Teams' prompt and the message as a Channel annotation).
    property var copilotAsk: null
    function askCopilot(m) {
        const text = thost.askableText(m)
        if (!text || !copilotAvailable) return
        const prompt = qsTr("Search for more context and explain this in more detail")
        const brief = text.split(/\s+/).filter(w => w).length <= 3 && text.length <= 40
        const teams = Backends.chat.teamsJson ? JSON.parse(Backends.chat.teamsJson) : []
        const t = teams.find(t => t.id === win.teamId) || teams.find(t => (t.channels || []).some(c => c.id === win.channelId)) || {}
        copilotAsk = { id: Date.now(), promptText: brief ? prompt + " \"" + text + "\"" : prompt, text: text, chatId: win.channelId,
                       channel: { channelId: win.channelId, teamId: t.thread_id || "", groupId: t.id || win.teamId, replyChainId: win.rootId, tenantId: Backends.core.tenantId() } }
        if (!copilotOpen) toggleCopilot()
        console.info("COPILOT ask on post-view message", m.id)
    }

    // Forward ▸ Multiple messages in the post view (seen on Teams desktop
    // 26304 as OST Test 2, 2026-11-27): the post and each reply become
    // cards of their own, 12 apart (shadow 2, radius 4), with no pictures,
    // reactions or day lines; the checkbox 13 in, centred; the content 52
    // in (a reply: its name and time 7 down on one line, the text 24 down;
    // a grouped one's text 5 down); the compose gives way to the selection
    // bar. Leaving (Go to channel, Open in new window) asks Discard and
    // leave first.
    ForwardSelection { id: psel; messages: win.thread; channel: true }
    property alias selecting: psel.selecting
    readonly property var forwardSelection: psel
    function startSelecting(m) { thost.editingId = ""; psel.start(m) }
    function stopSelecting() { psel.stop() }
    function guardLeave(go) {
        if (!psel.selecting) { go(); return }
        leaveDialog.go = go
        leaveDialog.open()
    }
    LeaveSelectionDialog {
        id: leaveDialog
        onConfirmed: { psel.stop(); const g = go; go = null; if (g) g() }
    }


    // Header
    Rectangle {
        id: header
        anchors.top: parent.top
        width: win.viewW; height: 61
        color: win.th.channelPage
        Avatar {
            x: 20; y: 14.2
            size: 32; square: true; squareRadius: 2
            name: win.teamName
            initialsText: win.teamName.split(/\s+/).filter(w => w).slice(0, 2).map(w => w[0]).join("").toUpperCase()
            photoId: win.teamId ? "team:" + win.teamId : ""
        }
        Text {
            x: 62; y: 9.7
            width: toolbar.x - x - 8; elide: Text.ElideRight
            textFormat: Text.PlainText
            text: win.channelName
            font.family: win.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
            lineHeight: 20; lineHeightMode: Text.FixedHeight
            color: win.th.text
            // In the pane the name is Teams' channel title button
            // (onClickChannelTitle): a pointer over it, and a click goes to
            // the channel as Go to channel does.
            Item {
                id: channelTitle
                enabled: win.inPane
                width: Math.min(parent.implicitWidth, parent.width); height: parent.height
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: win.guardLeave(() => win.goToChannel()) }
            }
        }
        Text {
            x: 62; y: 31.7
            width: toolbar.x - x - 8; elide: Text.ElideRight
            textFormat: Text.PlainText
            text: win.headerTitle
            font.family: win.th.font; font.pixelSize: 12
            lineHeight: 16; lineHeightMode: Text.FixedHeight
            color: win.th.textSecondary
        }
        Row {
            id: toolbar
            anchors.right: parent.right; anchors.rightMargin: 11
            y: 14.2
            spacing: 0
            // The pane's Go to channel (close-l2-view-button: 14/20
            // #424242, padding 12) and Open in new window (btn-l2-popout).
            Rectangle {
                id: hcFill1
                visible: win.inPane
                width: goText.implicitWidth + 24; height: 31.3; radius: 4
                color: goHover.hovered ? win.th.hover : "transparent"
                Text { id: goText; anchors.centerIn: parent; text: qsTr("Go to channel"); font.family: win.th.font; font.pixelSize: 14; color: win.th.onFill(hcFill1, win.th.textStrong) }
                HoverHandler { id: goHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: win.guardLeave(() => win.goToChannel()) }
                Accessible.role: Accessible.Button; Accessible.name: qsTr("Go to channel")
            }
            Rectangle {
                id: hcFill2
                visible: win.inPane
                width: 32; height: 31.3; radius: 4
                color: popHover.hovered ? win.th.hover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "open-window-20"; size: 20; color: win.th.onFill(hcFill2, win.th.textStrong) }
                HoverHandler { id: popHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: win.guardLeave(() => win.popOut()) }
                ToolTip.visible: popHover.hovered; ToolTip.delay: 500; ToolTip.text: qsTr("Open in new window")
                Accessible.role: Accessible.Button; Accessible.name: qsTr("Open in new window")
            }
            Item { visible: win.inPane; width: 8; height: 1 }
            Rectangle {
                width: 1; height: 61 - 18; y: 18 - 14.2
                color: win.th.pick("#F0F0F0", "#3D3D3D", "#000000")
            }
            Item { width: 7; height: 1 }
            // Open / Close Copilot (channel-copilot-button).
            Rectangle {
                id: copilotButton
                visible: win.copilotAvailable && (!win.slice || win.copilotOpen)
                width: 32; height: 32; radius: 4
                color: copilotHover.hovered ? win.th.hover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: win.copilotOpen ? "copilot-filled-48" : "ai-copilot"; size: 20; color: win.th.onFill(copilotButton, win.copilotOpen ? win.th.brand : win.th.textStrong) }
                HoverHandler { id: copilotHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: win.toggleCopilot() }
                ToolTip.visible: copilotHover.hovered; ToolTip.delay: 500
                ToolTip.text: (win.copilotOpen ? qsTr("Close Copilot") : qsTr("Open Copilot")) + " (Alt+C)"
                Accessible.role: Accessible.Button; Accessible.name: win.copilotOpen ? qsTr("Close Copilot") : qsTr("Open Copilot")
            }
            // Find in post: where the header is wide enough; otherwise
            // only while finding (brand, as the side pane's toggle).
            Rectangle {
                id: hcFill3
                visible: !win.slice && (win.finding || win.findInline)
                width: 32; height: 32; radius: 4
                color: findToggleHover.hovered ? win.th.hover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "search-20"; size: 20; color: win.th.onFill(hcFill3, win.finding ? win.th.brand : win.th.textStrong) }
                HoverHandler { id: findToggleHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: win.toggleFind() }
                ToolTip.visible: findToggleHover.hovered; ToolTip.delay: 500; ToolTip.text: qsTr("Find in post")
                Accessible.role: Accessible.Button; Accessible.name: qsTr("Find in post")
            }
            Rectangle {
                id: moreButton
                width: 32; height: 31.3; radius: 4
                color: moreHover.hovered || moreMenu.opened ? win.th.hover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: win.th.onFill(moreButton, moreMenu.opened ? win.th.brand : win.th.textStrong) }
                HoverHandler { id: moreHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: win.moreMenuForTest() }
                ToolTip.visible: moreHover.hovered; ToolTip.delay: 500; ToolTip.text: qsTr("More channel options")
                Accessible.role: Accessible.Button; Accessible.name: qsTr("More channel options")
            }
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: win.th.tableBorder; color: win.th.divider }
    }
    MenuPopup {
        id: moreMenu
        margins: 8
        // (A Threads channel's thread adds Mark as unread and Copy link.)
        items: (win.slice ? (win.copilotAvailable && !win.copilotOpen ? [{ key: "copilot", label: qsTr("Copilot"), icon: "ai-copilot", keys: "Alt+C" }] : [])
                : win.findInline ? [] : [{ key: "find", label: qsTr("Find in post"), icon: "search-20", keys: "Ctrl+F" }]).concat([
            win.post && (win.post.following || (win.slice && win.post.follow_explicit !== false))
                ? { key: "unfollow", label: qsTr("Unfollow thread"), icon: "chat-multiple-minus-20" }
                : { key: "follow", label: qsTr("Follow thread"), icon: "chat-multiple-20" }
        ]).concat(win.chatThread ? [{ key: "unread", label: qsTr("Mark as unread"), icon: "glasses-off-20" }, { key: "link", label: qsTr("Copy link"), icon: "link-20" }] : [])
          .concat(win.slice || !win.copilotAvailable ? [] : [{ key: "history", label: qsTr("View Copilot history"), icon: "history-20" }])
        onPicked: i => {
            const k = items[i].key
            if (k === "find") win.toggleFind()
            else if (k === "copilot") win.toggleCopilot()
            else if (k === "history") win.historyOpen = true
            else if (k === "unread") { const last = win.thread.filter(m => m.kind === "message" && !m.deleted).pop(); if (last) Backends.chat.setThreadRead(win.rootId, "unread", last.id) }
            else if (k === "link") { if (win.post) Backends.chat.copyMessageLink(JSON.stringify({ id: win.post.id, sender: win.post.sender || "", text: win.post.text || "", root_id: win.post.id }), JSON.stringify({ team_id: win.teamId, team_name: win.teamName, channel_name: win.channelName })) }
            else if (win.post) Backends.chat.setThreadFollowing(win.post.id, k === "follow")
        }
    }
    Shortcut { sequence: "Ctrl+F"; enabled: !win.slice && win.visible; onActivated: win.toggleFind() }
    Shortcut { sequence: "Alt+C"; enabled: win.visible && win.copilotAvailable && !!win.rootId; onActivated: win.toggleCopilot() }
    function toggleFind() { if (finding && viewingFound) { viewingFound = false; return } finding = !finding; viewingFound = false; if (finding) { copilotOpen = false; historyOpen = false } if (!finding) findMark = { id: "", terms: [] } }
    function copilotForTest() { return copilotPane }
    function moreItemsForTest() { const r = moreMenu.opened ? moreMenu.items.map(i => [i.label, i.keys || ""]) : null; moreMenu.close(); return r }
    CopilotPane {
        id: copilotPane
        z: 6
        open: win.copilotOpen && !!win.rootId
        request: win.copilotRequest
        ask: win.copilotAsk
        x: win.copilotCovers ? 0 : win.width - width; y: 0
        width: !open ? 0 : win.copilotCovers ? win.width : 360
        height: win.height
        onClosed: win.copilotOpen = false
        onOpenLink: url => win.openCopilotLink(url)
    }
    CopilotHistoryPane {
        id: historyPane
        z: 6
        visible: win.historyOpen && !!win.rootId
        x: win.copilotCovers ? 0 : win.width - width; y: 0
        width: !visible ? 0 : win.copilotCovers ? win.width : 360
        height: win.height
        onClosed: win.historyOpen = false
    }
    function historyForTest() { return historyPane }
    /// A Source the app opened: a message of this post scrolls to it (the
    /// pane stays); anything else goes where the window's links go.
    function openCopilotLink(url) {
        const m = /^https:\/\/teams\.microsoft\.com\/l\/message\/([^/?#]+)\/([0-9]+)/.exec(url)
        const id = m && decodeURIComponent(m[1]) === win.channelId ? m[2] : ""
        const here = !!id && (id === win.rootId || win.replies.some(r => r.id === id))
        console.info("COPILOT post source", here ? "here" : "elsewhere", m ? m[2] : "")
        if (here) { win.showFound(id, []); return }
        if (typeof window !== "undefined" && window.openCopilotLink) window.openCopilotLink(url)
        else Backends.core.openExternal(url)
    }

    FindPane {
        id: findPane
        z: 5
        visible: win.finding && !win.viewingFound
        anchors { top: parent.top; left: parent.left; right: parent.right; bottom: parent.bottom }
        windowed: true
        isChannel: true
        chatId: win.channelId
        postRoot: win.rootId
        channelGroup: win.teamId
        onVisibleChanged: if (visible) focusField()
        onClosed: { win.finding = false; win.viewingFound = false; win.findMark = { id: "", terms: [] } }
        onJumpTo: (hit, terms) => win.showFound(hit.id, terms)
    }
    Shortcut { sequence: "Escape"; enabled: win.finding && win.viewingFound; onActivated: win.viewingFound = false }

    // A deep link's banner (Teams' message-pane banner: 39.3 tall on
    // #F0F0F0 between 0.67 #E0E0E0 lines, the text 12/17.14 #424242 16 in
    // and 11 down, Close notification 28 square at the end, 5.7 down).
    Rectangle {
        id: deeplinkBar
        visible: win.deeplinkBanner !== "" && !win.chatThread
        anchors.top: header.bottom
        width: win.viewW; height: visible ? 39.3 : 0
        color: win.th.pick("#F0F0F0", "#1F1F1F", "#000000")
        Rectangle { width: parent.width; height: win.th.tableBorder; color: win.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF") }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: win.th.tableBorder; color: win.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF") }
        Text {
            x: 16.7; y: 11.1
            width: parent.width - x - 36; elide: Text.ElideRight
            textFormat: Text.PlainText
            text: win.deeplinkBanner
            font.family: win.th.font; font.pixelSize: 12
            lineHeight: 17.14; lineHeightMode: Text.FixedHeight
            color: win.th.textStrong
        }
        Rectangle {
            id: bannerClose
            x: parent.width - 28.7; y: 5.7
            width: 28; height: 28; radius: 4
            color: bannerCloseHover.hovered ? win.th.hover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "dismiss-16"; size: 16; color: win.th.onFill(bannerClose, win.th.textStrong) }
            HoverHandler { id: bannerCloseHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: win.deeplinkBannerClosed = true }
            Accessible.role: Accessible.Button; Accessible.name: qsTr("Close notification")
        }
        Accessible.role: Accessible.AlertMessage
        Accessible.name: win.deeplinkBanner
    }
    function deeplinkBarForTest() { return deeplinkBar }
    /// A reply's row (its slot's reply item), for the harness to hover.
    function replyRowForTest(i) { const s = replyRepeater.itemAt(i); return s ? s.repForTest : null }    /// The harness's look at the view: header, card, deep link, replies.
    function stateForTest() {
        return { channel: win.channelName, title: win.headerTitle, goToChannel: win.inPane, wide: win.wide,
                 viewW: Math.round(win.viewW), card: [Math.round(win.cardX), win.cardY, Math.round(win.cardW)],
                 post: win.post ? win.post.id : "", replies: win.replies.length,
                 deleted: win.replies.map((m, i) => m.deleted ? i : -1).filter(i => i >= 0),
                 deeplink: win.deeplinkId, state: win.deeplinkState, banner: win.deeplinkBanner,
                 bannerShown: deeplinkBar.visible, contentY: Math.round(flick.contentY), centered: win.centeredId,
                 name: [postName.x, postName.y], time: [Math.round(postTime.x * 10) / 10, postTime.y],
                 lastReadBefore: win.lastReadBefore, readAtOpen: win.readAtOpen,
                 rows: win.replies.map((m, i) => { var r = replyRepeater.itemAt(i); return [m.id, r ? Math.round(r.y * 10) / 10 : -1, r ? Math.round(r.height * 10) / 10 : -1, !!m.deleted, r ? r.lastRead : false, m.kind === "call" ? m.call_state : m.kind] }),
                 // Each file card: post or reply index, name, size, preview.
                 files: win.filesForTest() }
    }
    function filesForTest() {
        const out = []
        const add = (where, f) => { for (var c of f.cardsForTest()) out.push([where, c.name, Math.round(c.width * 10) / 10, Math.round(c.height * 10) / 10, c.hasPreview, c.previewArea, c.thumbnail !== ""]) }
        add("post", postFiles)
        for (let i = 0; i < win.replies.length; i++) { const r = replyRepeater.itemAt(i); if (r) add("reply " + i, r.filesForTest) }
        return out
    }

    // The thread
    Flickable {
        id: flick
        visible: !win.chatThread
        anchors { top: deeplinkBar.visible ? deeplinkBar.bottom : header.bottom; left: parent.left; right: parent.right; bottom: win.selecting ? selectBar.top : compose.top; bottomMargin: win.selecting ? 12 : 38.8; rightMargin: win.paneW }
        clip: true
        contentHeight: card.height + win.cardY + 3
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        // Opens at the newest reply (a deep-linked message: at it).
        onContentHeightChanged: if (win.centeredId) win.placeCentered(); else if (contentHeight > height) contentY = contentHeight - height
        onHeightChanged: if (win.centeredId) win.placeCentered()
        onMovementStarted: win.centeredId = ""
        FluentSurface {
            id: card
            objectName: "postCard"
            x: win.cardX; y: win.cardY
            width: win.cardW
            height: col.height
            // (Picking: each item draws its own card.)
            depth: win.selecting ? 0 : 4; radius: 8
            borderColor: win.selecting ? "transparent" : win.th.transparentStroke
            color: win.selecting ? "transparent" : win.th.surface
            Column {
                id: col
                width: parent.width
                spacing: win.selecting ? 12 : 0
                // The post
                Item {
                    id: postItem
                    width: parent.width
                    readonly property var m: win.post
                    readonly property bool editing: !!m && thost.editingId === m.id
                    readonly property var mark: editing ? null : thost.highlight(m)
                    // A deleted post keeps its picture, name and time; as
                    // in the channel's list, Teams' tombstone takes its
                    // subject, text and reactions: the trash can 18 in and
                    // 76 down, the italic text 58 in beside it, the post
                    // ending 108 down (winpc 2026-12-01, OST test channel's
                    // post view).
                    readonly property bool tomb: !!m && m.deleted === true && !win.meetingPost && !editing
                    height: !m ? 64 : editing ? (postEdit.item ? (postEdit.item as Item).height : 0) + 8 : tomb ? postBody.y + postBody.height + 12 : win.selecting ? postBody.y + postBody.height + postFiles.height + 20 : postBody.y + postBody.height + postFiles.height + 17 + 26 + 8.7
                    // Picking: the content 52 in, no picture.
                    readonly property real cx: win.selecting ? 52 : 18
                    FluentSurface { visible: win.selecting; anchors.fill: parent; z: -1; depth: 2; radius: 4; color: win.th.surface }
                    SelectCheck { anchors.fill: parent; selection: psel; message: postItem.m }
                    Rectangle {
                        visible: !!postItem.mark && !win.selecting
                        x: 4; y: 16; width: 4; height: 32; radius: 2
                        color: postItem.mark ? postItem.mark.color : "transparent"
                    }
                    // Its badge, inside the card here (24 px, 12 from the end).
                    Item {
                        visible: !!postItem.mark && postItem.mark.icon !== ""
                        x: card.width - 36; y: 20; z: 6
                        width: 24; height: 24
                        FluentSurface { anchors.fill: parent; depth: 4; radius: 12; color: postItem.mark ? postItem.mark.color : "transparent" }
                        FluentIcon { x: 4; y: 4.5; size: 16; name: postItem.mark ? postItem.mark.icon : ""; color: "white" }
                        Accessible.role: Accessible.StaticText
                        Accessible.name: postItem.mark ? postItem.mark.tip : ""
                    }
                    Avatar {
                        visible: !!postItem.m && !postItem.editing && !win.selecting
                        x: 18; y: 16; size: 32
                        name: postItem.m ? win.senderOf(postItem.m) : ""
                        photoId: postItem.m ? postItem.m.sender_mri : ""
                        presence: win.presenceOf(postItem.m)
                    }
                    // (Wide, Teams' status bar joins the name's line: the
                    // name 21.8 down, the time 10 after it, 25.1 down.)
                    Text {
                        id: postName
                        visible: !postItem.editing
                        x: win.selecting ? postItem.cx : 60; y: win.wide && !win.selecting ? 21.8 : 13.4
                        textFormat: Text.PlainText
                        text: postItem.m ? win.senderOf(postItem.m) : (win.thread.length ? "" : qsTr("Loading…"))
                        font.family: win.th.font; font.pixelSize: 14
                        lineHeight: 20; lineHeightMode: Text.FixedHeight
                        color: postItem.m ? win.th.text : win.th.textSecondary
                    }
                    Row {
                        id: postTime
                        visible: !!postItem.m && !postItem.editing
                        x: win.selecting ? postItem.cx : win.wide ? 60 + postName.implicitWidth + 10 : 60
                        y: win.wide && !win.selecting ? 25.1 : 33.4
                        spacing: 8
                        Text {
                            textFormat: Text.PlainText
                            text: postItem.m ? thost.conversationStamp(postItem.m.time) : ""
                            font.family: win.th.font; font.pixelSize: 12
                            lineHeight: 17.14; lineHeightMode: Text.FixedHeight
                            color: win.th.textSecondary
                        }
                        Text {
                            visible: !!postItem.m && postItem.m.edited === true
                            y: 0.5
                            text: qsTr("Edited")
                            font.family: win.th.font; font.pixelSize: 12
                            lineHeight: 16; lineHeightMode: Text.FixedHeight
                            color: win.th.textSecondary
                        }
                        // Saved by you and your reminder (Teams' channel
                        // status bar, after Edited).
                        MessageStatusIcons { y: 0.5; message: postItem.m || ({}) }
                    }
                    // The post's subject (as in the channel: 18/600, 16 under).
                    Text {
                        id: postSubject
                        visible: !!postItem.m && !postItem.editing && !!win.postSubject && !postItem.tomb
                        x: postItem.cx; y: 64; width: card.width - 18 - postItem.cx
                        wrapMode: Text.Wrap; bottomPadding: 16
                        textFormat: Text.RichText
                        text: win.postSubject ? win.th.markText(win.postSubject, win.markFor(postItem.m ? postItem.m.id : "")) : ""
                        font.family: win.th.font; font.pixelSize: 18; font.weight: Font.DemiBold
                        lineHeight: 25.7; lineHeightMode: Text.FixedHeight
                        color: win.th.text
                        Accessible.role: Accessible.Heading
                    }
                    // A channel meeting's calendar card (2 left of the text,
                    // 4 wider, 12 above it).
                    ScheduledMeetingCard {
                        id: meetingCard
                        visible: !!win.scheduledMeeting && !postItem.editing && !win.selecting && !postItem.tomb
                        x: postItem.cx - 2; y: 64 + (postSubject.visible ? postSubject.height : 0)
                        width: card.width - 16 - postItem.cx; height: visible ? implicitHeight : 0
                        meeting: win.scheduledMeeting
                        organizer: !!win.scheduledMeeting && !!win.scheduledMeeting.organizer_id && (Backends.core.userMri || "").toLowerCase().indexOf(win.scheduledMeeting.organizer_id.toLowerCase()) >= 0
                        onJoin: win.joinMeeting(win.scheduledMeeting.join_url, win.scheduledMeeting.title)
                        onOpenDetails: win.openMeetingDetails(win.scheduledMeeting.join_url, win.scheduledMeeting.start)
                    }
                    PostBody {
                        id: postBody
                        actions: botCards; postId: win.rootId
                        visible: !!postItem.m && !postItem.editing && !win.meetingPost
                        height: win.meetingPost ? 0 : implicitHeight
                        x: postItem.tomb ? 58 : postItem.cx
                        y: postItem.tomb ? 76 : 64 + (postSubject.visible ? postSubject.height : 0) + (meetingCard.visible ? meetingCard.height + 12 : 0)
                        width: card.width - 18 - x - (postUndo.visible ? postUndo.reserve : 0)
                        message: postItem.m
                        mark: win.markFor(postItem.m ? postItem.m.id : "")
                    }
                    FluentIcon {
                        visible: postItem.tomb
                        x: 18; y: 76; size: 20; name: "delete-20"; color: win.th.textSecondary
                    }
                    // Your post deleted here: Undo after the tombstone (TASK-0418).
                    UndoDeleteButton {
                        id: postUndo
                        room: card.width - 18 - postBody.x
                        visible: postItem.tomb && postItem.m.undoable === true
                        tombX: postBody.x; y: postBody.y
                        messageId: postItem.m ? postItem.m.id : ""
                    }
                    // Its files (Teams' file-attachment-grid), under the text.
                    PostFiles {
                        id: postFiles
                        x: postBody.x; y: postBody.y + postBody.height; width: postBody.width
                        files: postBody.visible && postItem.m ? postItem.m.files || [] : []
                        canOpenInViewer: win.canOpenFiles
                        onOpenFileRequested: f => win.openFileRequested(f)
                    }
                    ReactionSummary {
                        visible: !!postItem.m && !postItem.editing && !win.selecting && !postItem.tomb
                        x: 18; y: postBody.y + postBody.height + postFiles.height + 17
                        host: thost
                        messageId: postItem.m ? postItem.m.id : ""
                        reactions: postItem.m ? (postItem.m.reactions || []) : []
                    }
                    Loader {
                        id: postEdit
                        active: postItem.editing
                        x: 0; y: 0; width: card.width
                        // (A post: Teams' post composer.)
                        sourceComponent: win.meetingPost ? editComponent : postEditComponent
                        onLoaded: item.message = postItem.m
                    }
                    HoverHandler { id: postHover }
                    // (Made the first time it's wanted, then kept: most posts
                    // are never hovered, as Conversation's bars.)
                    Loader {
                        id: postBar
                        readonly property bool hovered: !!item && (item as HoverBar).hovered
                        readonly property bool wanted: !!postItem.m && !postItem.m.deleted && !postItem.editing && !win.selecting
                            && (postHover.hovered || hovered || thost.menuOpenFor(postItem.m.id, "post"))
                        property bool made: false
                        onWantedChanged: if (wanted) made = true
                        active: made || wanted
                        x: item ? HoverPlace.barX(0, card.width - 10, (item as HoverBar).width, card.width) : 0; y: 11; z: 5
                        sourceComponent: HoverBar {
                            visible: postBar.wanted
                            host: thost
                            message: postItem.m || ({})
                            context: "post"
                            acts: postItem.m && postItem.m.mine
                                ? [{ key: "edit", icon: "edit-20", tip: qsTr("Edit") }]
                                : [{ key: "reply", icon: "quote-reply-20", tip: qsTr("Reply with quote") }]
                        }
                    }
                    TapHandler {
                        acceptedButtons: Qt.RightButton
                        // (No menu on a tombstone, as Teams.)
                        enabled: !!postItem.m && !win.selecting && !postItem.tomb
                        onTapped: point => thost.openMessageMenu(postItem.m, postItem, true, point.position.x, point.position.y, "post")
                    }
                }
                Rectangle {
                    visible: win.replies.length > 0 && !win.selecting
                    width: parent.width; height: win.th.tableBorder
                    color: win.th.pick("#F0F0F0", "#3D3D3D", "#000000")
                }
                // The replies
                Repeater {
                    id: replyRepeater
                    model: replyModel
                    // A reply, under a day divider where the day changes
                    // (Teams' timestamp-divider: 16 tall, the day 12/16
                    // #424242 in the middle).
                    Column {
                        id: repSlot
                        required property string rowKey
                        required property int rowRev
                        required property int index
                        // Its reply, read again when it changes (rowRev).
                        readonly property var modelData: { rowRev; return win.replyStore.get(rowKey) || ({}) }
                        readonly property var prev: index === 0 ? win.post : win.replies[index - 1]
                        // (None over a tombstone, as Teams: winpc 2026-11-30.)
                        // (Nor over a scheduled reply, which shows when it goes.)
                        readonly property string divider: prev && !modelData.deleted && !modelData.scheduled_at && new Date(prev.time).toDateString() !== new Date(modelData.time).toDateString() ? thost.dayLabel(modelData.time) : ""
                        readonly property bool lastRead: win.lastReadBefore !== "" && win.lastReadBefore === modelData.id
                        readonly property Item filesForTest: repFiles
                        readonly property Item repForTest: rep
                        width: card.width
                        z: rep.z
                        // Teams' last-read-line: 16 tall, "Last read" 12/16
                        // bold brand in the middle between 0.67 brand lines
                        // 20 from it (measured on winpc 2026-11-30).
                        Item {
                            visible: repSlot.lastRead
                            width: card.width; height: visible ? 16 : 0
                            Rectangle { anchors.verticalCenter: parent.verticalCenter; width: lastReadText.x - 20; height: win.th.tableBorder; color: win.th.brand }
                            Text {
                                id: lastReadText
                                anchors.centerIn: parent
                                text: qsTr("Last read")
                                font.family: win.th.font; font.pixelSize: 12; font.weight: Font.Bold
                                lineHeight: 16; lineHeightMode: Text.FixedHeight
                                color: win.th.brand
                            }
                            Rectangle { anchors.verticalCenter: parent.verticalCenter; x: lastReadText.x + lastReadText.width + 20; width: parent.width - x; height: win.th.tableBorder; color: win.th.brand }
                            Accessible.role: Accessible.Separator
                            Accessible.name: qsTr("Last read")
                        }
                        // (After the "Last read" line the day divider has 8
                        // more at its top: timestampDividerWithExtraTopPadding.)
                        Item {
                            visible: repSlot.divider !== "" && !win.selecting
                            width: card.width; height: visible ? (repSlot.lastRead ? 24 : 16) : 0
                            Text {
                                anchors.horizontalCenter: parent.horizontalCenter
                                anchors.bottom: parent.bottom
                                textFormat: Text.PlainText
                                text: repSlot.divider
                                font.family: win.th.font; font.pixelSize: 12
                                lineHeight: 16; lineHeightMode: Text.FixedHeight
                                color: win.th.textStrong
                            }
                            Accessible.role: Accessible.Separator
                            Accessible.name: repSlot.divider
                        }
                    Item {
                        id: rep
                        readonly property var modelData: repSlot.modelData
                        readonly property bool editing: thost.editingId === modelData.id
                        // Teams groups a person's replies sent minutes apart
                        // (MessageHost.replyAttached): the later ones drop
                        // the avatar, the indicator bar and the name and
                        // time lines; the text sits at the reply's top
                        // padding. A day divider starts a new group.
                        readonly property bool grouped: repSlot.divider === "" && !modelData.scheduled_at && thost.replyAttached(win.replies, repSlot.index)
                        // A scheduled reply (as the posts list's, Teams on
                        // winpc 2026-12-01): its row on #FAFAFA across the
                        // card, "Sending on {day} at {time}" for its time.
                        readonly property bool scheduled: !!modelData.scheduled_at && !editing
                        // A grouped reply keeps its status bar: "Edited"
                        // on the name's line, the text under it.
                        readonly property bool groupedEdited: grouped && modelData.edited === true && !modelData.deleted
                        // (And its Saved and reminder icons.)
                        readonly property bool groupedStatus: grouped && !modelData.deleted && (modelData.edited === true || modelData.saved === true || (modelData.reminder_due || 0) > 0)
                        // A deleted reply is only Teams' tombstone: its
                        // italic "This message has been deleted." 48 in and
                        // 9 down, with no picture, name or time (38 tall).
                        readonly property bool tomb: modelData.deleted === true && !callRow && !editing
                        // Wide, the time sits on the name's line (the name
                        // 9.4 down, the time 8 after it) and the text 28
                        // down (winpc 2026-11-30, 832 wide).
                        readonly property real bodyY: tomb ? 9 : win.selecting ? (grouped ? 5 : 24) : grouped ? (groupedStatus ? 25.1 : 8) : win.wide ? 28 : 42.2
                        // (A call's row is Teams' control message: no
                        // message chrome, so no mark beside it either.)
                        readonly property var mark: editing || grouped || callRow ? null : thost.highlight(modelData)
                        width: card.width
                        readonly property bool callRow: modelData.kind === "call"
                        // Teams' Attendance card under the end, at the text (54), 32 down.
                        readonly property bool attendanceCard: callRow && win.canSeeAttendance && modelData.call_state !== "missed" && modelData.call_state !== "started" && !!modelData.call_id
                        // (A start's row is 48 tall, an end's 52.)
                        readonly property bool callStart: callRow && modelData.call_state === "started"
                        height: callRow ? (attendanceCard ? 32 + 49.3 + 12 : callStart ? 48 : 52) : editing ? (repEdit.item ? (repEdit.item as Item).height : 0) + 8
                            : tomb ? bodyY + repBody.height + 9
                            : win.selecting ? bodyY + repBody.height + repFiles.height + (grouped ? 5 : 6)
                            : bodyY + repBody.height + repFiles.height + ((modelData.reactions || []).length > 0 ? 8 + 26 : 0) + (win.wide && !grouped ? 8 : 8.1) + (scheduled ? 1.3 : 0)
                        FluentSurface { visible: win.selecting; anchors.fill: parent; z: -1; depth: 2; radius: 4; color: win.th.surface }
                        // (Teams' scheduled row, measured in its post view on
                        // winpc 2026-12-01: padded 8 18 where a reply has 4 18
                        // and a 4 margin, inside a 0.67 line above and below,
                        // so its content sits 0.7 lower and the row is 1.3
                        // taller. A 588 wide window is the same: the name 8.7
                        // down, "Sending on" 25.8, the text 42.9, 71.6 tall.)
                        transform: Translate { y: rep.scheduled && !win.selecting ? 0.7 : 0 }
                        Item {
                            visible: rep.scheduled && !win.selecting
                            y: -0.7; z: -1
                            width: parent.width; height: parent.height
                            // Its 0.67 px NeutralStroke1 lines above and
                            // below (the border inside Teams' 8 18 padding),
                            // square at the card's end too (winpc
                            // 2026-12-02, 588 and 900 wide, TASK-0448).
                            Rectangle { anchors.fill: parent; color: win.th.pick("#FAFAFA", "#1F1F1F", "#000000") }
                            // (At least a device pixel, as Chromium draws a
                            // thin border: a 0.67 line on a row at a fractional
                            // y could miss every pixel.)
                            Rectangle { width: parent.width; height: win.th.tableBorder; color: win.th.stroke }
                            Rectangle { y: parent.height - height; width: parent.width; height: win.th.tableBorder; color: win.th.stroke }
                        }
                        SelectCheck { anchors.fill: parent; selection: psel; message: rep.modelData }
                        // Picking: the name and time on one line, 52 in.
                        Row {
                            visible: win.selecting && !rep.grouped && !rep.callRow
                            x: 52; y: 7; spacing: 8
                            Text { textFormat: Text.PlainText; text: rep.modelData.sender; font.family: win.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: win.th.text }
                            Text { textFormat: Text.PlainText; text: thost.conversationStamp(rep.modelData.time); font.family: win.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: win.th.textSecondary }
                            Text { visible: rep.modelData.edited === true; text: qsTr("Edited"); font.family: win.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: win.th.textSecondary }
                        }
                        // A call's start or end (Teams' call rows): a start
                        // has the filled video glyph in the brand colour,
                        // an end the outline one in #616161.
                        FluentIcon {
                            visible: rep.callRow
                            x: 18; y: 16; size: 20; name: rep.callStart ? "video-20-filled" : "video-20"
                            color: rep.callStart ? win.th.brand : win.th.textSecondary
                        }
                        Text {
                            visible: rep.callRow
                            x: 54; y: 14
                            textFormat: Text.StyledText
                            text: {
                                if (!rep.callRow) return ""
                                const m = rep.modelData, s = m.call_seconds || 0
                                const parts = Backends.core.durationText("call", s)
                                // (Its time as a reply's header writes it:
                                // "Yesterday 9:23 AM", winpc 2026-12-02,
                                // TASK-0450.)
                                return thost.conversationStamp(m.time) + "&nbsp;&nbsp;&nbsp;" + (rep.callStart ? qsTr("Meeting started", "messaging:k3eqdu5b0") : m.call_state === "missed" ? qsTr("Call missed") : qsTr("Meeting ended:") + "&nbsp;<b>" + parts + "</b>")
                            }
                            font.family: win.th.font; font.pixelSize: 12
                            lineHeight: 16; lineHeightMode: Text.FixedHeight
                            color: win.th.text
                        }
                        AttendanceCard {
                            visible: rep.attendanceCard
                            x: 54; y: 32
                            onClicked: win.openAttendance(win.meetingOrganizer, win.rootId, rep.modelData.call_id)
                        }
                        z: repHover.hovered || repBar.hovered ? 2 : 1
                        Rectangle {
                            visible: !!rep.mark && !win.selecting && !rep.tomb
                            x: 4; y: 8; width: 4; height: 20; radius: 2
                            color: rep.mark ? rep.mark.color : "transparent"
                        }
                        Avatar {
                            visible: !rep.editing && !rep.callRow && !rep.grouped && !win.selecting && !rep.tomb
                            x: 18; y: 8; size: 20
                            name: rep.modelData.sender; photoId: rep.modelData.sender_mri
                            presence: win.presenceOf(rep.modelData)
                        }
                        Text {
                            id: repName
                            visible: !rep.editing && !rep.callRow && !rep.grouped && !win.selecting && !rep.tomb
                            x: 50; y: win.wide ? 9.4 : 8
                            textFormat: Text.PlainText
                            text: rep.modelData.sender
                            font.family: win.th.font; font.pixelSize: 12
                            lineHeight: 17.14; lineHeightMode: Text.FixedHeight
                            color: win.th.text
                        }
                        Row {
                            visible: rep.groupedStatus && !rep.editing && !rep.callRow && !win.selecting
                            x: 50; y: 8; spacing: 8
                            Text {
                                visible: rep.groupedEdited
                                text: qsTr("Edited")
                                font.family: win.th.font; font.pixelSize: 12
                                lineHeight: 17.14; lineHeightMode: Text.FixedHeight
                                color: win.th.textSecondary
                            }
                            MessageStatusIcons { y: 0.5; message: rep.modelData }
                        }
                        Row {
                            visible: !rep.editing && !rep.callRow && !rep.grouped && !win.selecting && !rep.tomb
                            x: win.wide ? 50 + repName.implicitWidth + 8 : 50; y: win.wide ? 9.4 : 25.1
                            spacing: 8
                            Text {
                                textFormat: Text.PlainText
                                text: rep.modelData.scheduled_at ? qsTr("Sending on %1 at %2").arg(win.th.fmtDate(new Date(rep.modelData.scheduled_at), "dddd, MMM d")).arg(win.th.time(new Date(rep.modelData.scheduled_at))) : thost.conversationStamp(rep.modelData.time)
                                font.family: win.th.font; font.pixelSize: 12
                                lineHeight: 17.14; lineHeightMode: Text.FixedHeight
                                color: win.th.textSecondary
                            }
                            Text {
                                visible: rep.modelData.edited === true
                                y: 0.5
                                text: qsTr("Edited")
                                font.family: win.th.font; font.pixelSize: 12
                                lineHeight: 16; lineHeightMode: Text.FixedHeight
                                color: win.th.textSecondary
                            }
                            MessageStatusIcons { y: 0.5; message: rep.modelData }
                        }
                        PostBody {
                            id: repBody
                            actions: botCards; postId: win.rootId
                            visible: !rep.editing && !rep.callRow
                            x: rep.tomb ? 48 : win.selecting ? 52 : 50; y: rep.bodyY; width: card.width - 20 - x - (repUndo.visible ? repUndo.reserve : 0)
                            message: rep.modelData
                            mark: win.markFor(rep.modelData ? rep.modelData.id : "")
                        }
                        // Your reply deleted here: Undo after its tombstone
                        // (TASK-0418).
                        UndoDeleteButton {
                            id: repUndo
                            room: card.width - 20 - repBody.x
                            visible: rep.tomb && !win.selecting && rep.modelData.undoable === true
                            tombX: repBody.x; y: repBody.y
                            messageId: rep.modelData.id
                        }
                        PostFiles {
                            id: repFiles
                            x: repBody.x; y: repBody.y + repBody.height; width: repBody.width
                            files: repBody.visible ? rep.modelData.files || [] : []
                            canOpenInViewer: win.canOpenFiles
                            onOpenFileRequested: f => win.openFileRequested(f)
                        }
                        ReactionSummary {
                            visible: !rep.editing && (rep.modelData.reactions || []).length > 0 && !win.selecting
                            x: 50; y: repBody.y + repBody.height + repFiles.height + 8
                            host: thost
                            messageId: rep.modelData.id
                            reactions: rep.modelData.reactions || []
                        }
                        Loader {
                            id: repEdit
                            active: rep.editing
                            x: 0; y: 0; width: card.width
                            sourceComponent: editComponent
                            onLoaded: item.message = rep.modelData
                        }
                        HoverHandler { id: repHover }
                        // (Made the first time it's wanted, then kept.)
                        Loader {
                            id: repBar
                            readonly property bool hovered: !!item && (item as HoverBar).hovered
                            readonly property bool wanted: !rep.modelData.deleted && !rep.editing && !rep.callRow && !win.selecting
                                && (repHover.hovered || hovered || thost.menuOpenFor(rep.modelData.id, "reply"))
                            property bool made: false
                            onWantedChanged: if (wanted) made = true
                            active: made || wanted
                            // Flush with the card's end, 28 above the reply
                            // (its bottom 4 into it), as measured.
                            x: item ? HoverPlace.barX(0, rep.width, (item as HoverBar).width, rep.width) : 0; y: -28; z: 5
                            sourceComponent: HoverBar {
                                visible: repBar.wanted
                                host: thost
                                message: rep.modelData
                                context: "reply"
                                acts: rep.modelData.mine
                                    ? [{ key: "edit", icon: "edit-20", tip: qsTr("Edit") }]
                                    : [{ key: "reply", icon: "quote-reply-20", tip: qsTr("Reply with quote") }]
                            }
                        }
                        TapHandler {
                            acceptedButtons: Qt.RightButton
                            enabled: !win.selecting
                            onTapped: point => thost.openMessageMenu(rep.modelData, rep, true, point.position.x, point.position.y, "reply")
                        }
                    }
                    }
                }
            }
            Accessible.role: Accessible.Grouping
            Accessible.name: win.post ? qsTr("Post by %1").arg(win.senderOf(win.post)) : qsTr("Post")
        }
    }

    // The in-place editor for the post or a reply (Teams' compose).
    Component {
        id: editComponent
        ComposeBox {
            id: box
            property var message: null
            editing: true
            onMessageChanged: if (message) { quote = message.quote || null; setMessage(message); focusEditor() }
            onQuoteDismissed: quote = null
            onEmojiRequested: a => thost.openEmojiFor(box)
            // (Teams' edit box: Attach files and Actions and apps too,
            // TASK-0263.)
            chatId: win.channelId
            chatTitle: win.channelName
            editTeamId: win.teamId; editTeamName: win.teamName
            // A scheduled reply keeps its time, which can be changed here,
            // as in the posts list (TASK-0424).
            readonly property bool scheduledReply: !!message && !!message.scheduled_at
            scheduleAt: scheduledReply ? message.scheduled_at : 0
            deliveryOptions: !scheduledReply
            urgentOffered: false
            onSubmit: {
                if (scheduledReply) Backends.chat.editScheduled(message.draft_id, message.client_message_id || "", formattedText(), JSON.stringify(mediaInUse()), String(Math.round(scheduleAt)), quote ? JSON.stringify(quote) : "", editExtras())
                else {
                    Backends.chat.editMessageWith(message.id, formattedText(), quote ? JSON.stringify(quote) : "", JSON.stringify(mediaInUse()), editExtras())
                    editSent()
                }
                thost.editingId = ""
            }
            onCancelled: thost.editingId = ""
        }
    }

    // A post's edit: Teams' post composer (TASK-0265).
    Component {
        id: postEditComponent
        ComposeBox {
            id: pbox
            property var message: null
            editing: true
            post: true
            onMessageChanged: if (message) { setMessage(message); focusEditor() }
            onEmojiRequested: a => thost.openEmojiFor(pbox)
            chatId: win.channelId
            chatTitle: win.channelName
            editTeamId: win.teamId; editTeamName: win.teamName
            onSubmit: {
                Backends.chat.editMessageWith(message.id, formattedText(), "", JSON.stringify(mediaInUse()), editExtras())
                editSent()
                thost.editingId = ""
            }
            onCancelled: thost.editingId = ""
        }
    }

    // Reply in thread
    ForwardSelectBar {
        id: selectBar
        visible: win.selecting && !win.chatThread
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; rightMargin: win.paneW }
        count: psel.selectedIds.length
        onCancelled: win.stopSelecting()
        onNext: thost.forwardMany(psel.picked())
    }
    ComposeBox {
        id: compose
        visible: !win.chatThread && !win.selecting
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        anchors.leftMargin: win.inPane ? Math.max(28, win.cardX - 12) : win.wide ? win.footerX + 76 : 28; anchors.rightMargin: win.paneW + (win.inPane ? Math.max(30, win.cardX - 12) : win.wide ? win.footerX + 78 : 30)
        anchors.bottomMargin: 8.7 // its box 26.7 above the bottom (the hint row is 18)
        placeholder: qsTr("Reply in thread")
        // Teams' reply compose (winpc 2026-12-01, TASK-0420): Loop
        // components, and the + menu's Schedule message, Set delivery
        // options (Standard and Important), Record video clip (where this
        // view's host records clips) and Meet Now.
        chatTitle: win.channelName
        scheduleAllowed: true
        urgentOffered: false
        meetNowInReply: Backends.call.callState === "" && typeof window !== "undefined" && !!window.replyMeetNow && win.channelId.endsWith("@thread.tacv2")
        onMeetNowRequested: window.replyMeetNow(win.channelId, win.channelName, win.rootId)
        canRecordClip: win.canRecordClip
        onRecordClipRequested: win.recordClipRequested(compose)
        onClipRemoved: win.clipDropRequested(compose)
        onClipRetry: win.clipRetryRequested(compose)
        mentionDirectory: false
        mentionChannel: win.channelId
        channelMention: ({ id: win.channelId, name: win.channelName })
        canAddAgent: true
        onAddAgentRequested: win.agentStoreRequested(win.channelId)
        teamMention: {
            if (!win.teamId) return null
            const t = (Backends.chat.teamsJson ? JSON.parse(Backends.chat.teamsJson) : []).find(t => t.id === win.teamId)
            const general = t ? (t.channels.find(c => c.name === "General") || t.channels[0]) : null
            return general ? { id: general.id, name: win.teamName, groupId: win.teamId } : null
        }
        tagMentions: {
            const tags = Backends.chat.teamTagsJson
            const all = tags ? JSON.parse(tags) : {}
            return teamMention ? (all[teamMention.id] || []) : []
        }
        files: win.pendingFiles
        onFileRemoved: path => win.pendingFiles = win.pendingFiles.filter(p => p !== path)
        // Teams' Attach popover, as in the channel (its suggestions, Attach
        // cloud files, Browse Teams and Channels, Upload from this device).
        chatId: win.channelId
        cloudFiles: cloudAttach.pending
        onCloudRemoved: key => cloudAttach.remove(key)
        onCloudLinkRequested: key => cloudAttach.openLink(key)
        onQuoteDismissed: quote = null
        onEmojiRequested: a => thost.openEmojiFor(compose)
        onAttachRequested: a => win.openAttach(a)
        onSubmit: win.send()
        // Discard: its delivery option and scheduled time go too.
        onCancelled: win.emptyReply()
        onLoopLinkRequested: (fileRef, fileName, scope, edit) => cloudAttach.openLoopLink(compose, fileRef, fileName, scope, edit)
        Component.onCompleted: if (!win.inPane) focusEditor()
    }
    signal agentStoreRequested(string channelId)
    /// Record video clip in the reply box: the view's host has the
    /// recorder (the channel's post view), and fills the box it's given.
    property bool canRecordClip: false
    signal recordClipRequested(Item box)
    signal clipDropRequested(Item box)
    signal clipRetryRequested(Item box)
    property var pendingFiles: []
    CloudAttach {
        id: cloudAttach
        chatId: win.channelId
        channel: true
        teamName: win.teamName
        teamId: win.teamId
        onUploadRequested: filePicker.open()
        onFailed: text => compose.showBanner(text, false, 3000)
    }
    function openAttach(anchor) {
        cloudAttach.context = win.thread.filter(m => m.kind !== "call" && !m.deleted).slice(-3).reverse()
            .map(m => ({ id: m.id, text: m.text || "", sender: String(m.sender_mri || "").replace(/^8:orgid:/, ""), time: m.time }))
        cloudAttach.openMenu(anchor || compose)
    }
    function cloudAttachForTest() { return cloudAttach }
    function send() {
        // The box's text and pictures, quote, files, link preview or app
        // card, delivery option, Loop component, scheduled time and clip,
        // as Teams' reply compose sends them (TASK-0420). (A clip still
        // being stored holds it.)
        if (!compose.sendAsReply(channelId, rootId, win.pendingFiles.concat(cloudAttach.lines()))) return
        compose.quote = null
        win.pendingFiles = []
        cloudAttach.clear()
    }
    FileDialog {
        id: filePicker
        title: qsTr("Upload from this device")
        fileMode: FileDialog.OpenFiles
        onAccepted: win.pendingFiles = win.pendingFiles.concat(selectedFiles.map(u => decodeURIComponent(u.toString().replace(/^file:\/\//, ""))))
    }
}
