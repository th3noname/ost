// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import "hover_bar.js" as HoverPlace
import "request_ids.mjs" as RequestIds
import "html_text.mjs" as HtmlText
import "bot_menu.mjs" as BotMenu
import "timeline_nav.mjs" as TimelineNav
import "message_group.mjs" as MessageGroup
import "audio_dropin.mjs" as AudioDropIn
import "returned_files.mjs" as ReturnedFiles
import "box_card.mjs" as BoxCard
import "chat_session.mjs" as ChatSession

// The open chat: header with tabs and actions, message list, compose box.
Rectangle {
    id: root

    // Qt WebEngine loaded ahead of this file's first web page, as soon as
    // the intent is known (TASK-0492): loading WebAppWeb.qml by its address
    // in the background imports QtWebEngine, which the open then finds
    // loaded. Nothing is made: no profile, no web processes.
    property var webWarm: null
    function warmWeb() { if (!root.webWarm) root.webWarm = ["WebProfile.qml", "WebAppWeb.qml"].map(f => Qt.createComponent(f, Component.Asynchronous)) }
    property string chatName
    property var messages: []
    property bool busy
    signal send(string text)
    signal call()
    signal videoCall()
    property string chatPresence: ""
    /// Your own presence (the roster shows it on your row).
    property string myPresence: ""
    property string typingText: ""
    /// The typer whose avatar the typing indicator shows.
    property string typingAvatar: ""
    property string typingAvatarId: ""
    /// Channel conversations (posts) look different from chats in Teams.
    property bool isChannel: false
    property string teamName: ""
    /// The channel's team (its picture is the header's).
    property string teamId: ""
    /// The other person's id in a 1:1 chat, for the header picture.
    property string chatPhotoId: ""
    /// A group chat (a grey people picture, as in Teams).
    property bool isGroup: false
    /// Your name, for the participants list.
    property string myName: ""
    /// The open chat's id; unsent text is kept per chat as a draft.
    property string chatId: ""
    /// A chat (or a new chat's form) is open: its messages show, never the
    /// empty view's "Select a chat to start messaging" over them. A chat
    /// can open before its name is known (TASK-0785).
    readonly property bool chatOpen: chatId.length > 0 || chatName.length > 0
    property string draftChat: ""
    /// Shown as a side pane (in the call window): a plain "Chat" header
    /// with a close button instead of the title, tabs and actions.
    property bool pane: false
    /// A pane whose compose offers Loop components (Teams' in-meeting
    /// chat pane).
    property bool paneLoop: false
    /// A chat in its own window (the chat menu's Open in new window): no
    /// tab row, and the compose sends to this chat rather than the open one.
    property bool popout: false
    /// A pop-out that keeps the tabs row (Teams' Chat app window).
    property bool windowTabs: false
    /// The chat menu's Manage apps: the chat's apps in place of its
    /// messages (Teams keeps the Chat tab chosen) until a tab is picked.
    property bool manageApps: false
    signal getMoreApps()
    /// The side pane's title ("Chat"; a tab's conversation says
    /// "Conversation").
    property string paneTitle: qsTr("Chat")
    /// The pane header's measures: the call window's chat (title 16 bold at
    /// 16, close 44 from the end) or a tab's conversation (16/22 semibold
    /// at 20, close 32 x 21.3 at 20 from the end).
    property bool paneTitleSemibold: false
    property real paneTitleX: 16
    property real paneCloseRight: 44
    property int paneTitleSize: 16
    /// The pane header's buttons before Close, left to right, 32 apart
    /// (Teams' meeting chat: Add a chat as a tab, Open in new window, More
    /// meeting chat options): [{key, icon, tip}]; those in
    /// `paneActionsOn` (their menu open) show in brand.
    property var paneActions: []
    property var paneActionsOn: []
    signal paneAction(string key, Item button)
    /// Press a pane header button (test harness).
    function paneActionForTest(key) {
        for (let i = 0; i < paneActRepeater.count; i++) if (paneActions[i].key === key) paneAction(key, paneActRepeater.itemAt(i))
    }
    /// A channel post's thread shown as a chat (a tab's conversation): its
    /// root post. Sends reply in that thread; no draft or typing is kept.
    property string threadRoot: ""
    /// A Threads-layout channel's thread pane: "{N} replies" under the
    /// first message, and the compose's "Send to:".
    property bool threadPane: false
    /// The thread pane's "Last read" line: before the first reply after
    /// this id (where the thread was read to when it
    /// opened; 0 for none).
    property real threadLastReadAfter: 0
    property string threadChannel: ""
    /// The channel's layout: "PostReply" (Posts) or "Conversational"
    /// (Threads: a chat of thread starters, each thread in the side pane).
    property string channelLayout: ""
    readonly property bool threadsLayout: isChannel && channelLayout === "Conversational" && !threadRoot
    readonly property bool postsLayout: isChannel && !threadsLayout
    signal openThread(string rootId)
    /// A bot message's suggested action picked (Action.Compose: its text
    /// goes to the compose box; in a threads channel, the message's thread).
    signal suggestedAction(var message, var action)
    /// A picture clicked (Teams' viewer).
    signal openImageViewer(var images, int index, var message)
    /// The harness: the posts list's picture cut ({id, limit, full, ranges}).
    function postImagesForTest() { return channelPosts.imagesForTest() }
    function postRepliesForTest(rootId) { return channelPosts.repliesForTest(rootId) }
    // The rename box as shown: open, the name in it, its notice (TASK-1013).
    function renameBoxForTest() { return { open: renamePopup.opened, text: nameField.text, notice: renameError.visible ? renameError.text : "" } }
    function openRenameForTest() { renamePopup.open() }
    function channelPeopleForTest() { return { welcome: channelPosts.welcomeForTest(), people: channelPosts.presenceForTest() } }
    /// An agent's meeting (createMeeting): "schedule" or "edit".
    signal agentMeeting(string op, var message, var entry, var command)
    function scheduleAgentMeeting(m, e, c) { root.agentMeeting("schedule", m, e, c) }
    function editAgentMeeting(m, c) { root.agentMeeting("edit", m, null, c) }
    /// Like / dislike picked on bot messages, by message id.
    property var botFeedback: ({})
    function composeReady() { return compose.visible }
    /// The harness: the newest bot message's suggested actions and
    /// feedback, then (pick) its first action as a click would.
    function suggestionsForTest(pick) {
        const m = (root.messages || []).filter(x => (x.suggested || []).length > 0 || x.feedback_loop).pop()
        if (!m) return { found: false }
        const pickable = (m.suggested || []).filter(a => a.kind !== "odsl")
        if (pick && pickable.length) root.suggestedAction(m, pickable[0])
        return { found: true, id: m.id, sender: m.sender, app: m.sender_app || "", ai: !!m.ai_agent, actions: (m.suggested || []).map(a => a.title), feedback: !!m.feedback_loop }
    }
    // Teams' "see more" (SeeMoreRules): in chats and threads only an
    // agent's long message is cut; in a posts channel's list every long
    // post and reply (ChannelPosts).
    readonly property SeeMoreRules seeMore: SeeMoreRules {}
    property var seeMoreOpen: ({})
    /// The harness: the message whose reasoning shows opened.
    property string reasoningOpenForTest: ""
    /// The cut content's full heights seen (the harness's report).
    property var seeMoreFull: Object.create(null)
    readonly property string threadKind: isChannel ? "channel" : isMeetingChat ? "meeting" : "chat"
    function seeMoreForTest() {
        if (postsLayout) return { layout: "posts", items: channelPosts.seeMoreStateForTest() }
        return { layout: threadsLayout ? "threads" : "chat", items: (root.messages || []).filter(m => !m.event && m.kind === "message").map(m => {
            var limit = seeMore.chatLimit(m, threadKind, !m.root_id || m.root_id === m.id), full = root.seeMoreFull[m.id] || 0
            return { id: m.id, sender: m.sender, text: String(m.text || "").slice(0, 40), limit: limit, full: full, cut: limit > 0 && full > limit, open: root.seeMoreOpen[m.id] === true }
        }) }
    }
    /// See more / See less: Teams keeps the button where it is on the
    /// screen (its scroll compensation), so the list moves by the change.
    function toggleSeeMore(id, button) {
        const before = button.mapToItem(list.contentItem, 0, 0).y
        const o = Object.assign({}, root.seeMoreOpen)
        if (o[id]) delete o[id]; else o[id] = true
        root.seeMoreOpen = o
        list.forceLayout()
        const after = button.mapToItem(list.contentItem, 0, 0).y
        list.contentY = list.contentY + after - before
        list.returnToBounds()
    }
    function seeMoreShowForTest(id) { if (postsLayout) channelPosts.seeMoreShowByIdForTest(id); else jumpToMessage(id) }
    function seeMoreToggleForTest(id) {
        if (postsLayout) return channelPosts.seeMoreToggleByIdForTest(id)
        const o = Object.assign({}, root.seeMoreOpen)
        if (o[id]) delete o[id]; else o[id] = true
        root.seeMoreOpen = o
        Qt.callLater(() => jumpToMessage(id))
        return true
    }
    function composeTextForTest() { return compose.visible ? compose.exportForTest() : "" }
    // In a posts channel Teams opens the post's reply with the mention.
    function applyPostSuggestion(m, action) { channelPosts.applySuggestion(m.root_id || m.id, action) }
    function postReplyForTest() { return channelPosts.replyStateForTest }
    function postAskForTest(text) { channelPosts.askForTest(text) }
    function clearPostReplyForTest() { channelPosts.clearReplies() }
    function applySuggestion(action) {
        compose.focusEditor()
        if (action.quote) root.replyWithQuote(action.quote)
        for (const m of (action.mentions || [])) compose.insertMentionOf({ mri: m.mri, name: m.name, whole: true, appId: m.appId || "" })
        if (action.text) compose.insertText(root.th.esc(action.text))
    }
    // Threads layout (measured on winpc 2026-11-10): the conversation shows
    // each thread's first message as a chat bubble; under one with replies
    // "{N} reply/replies  Last reply {time}" with the last replier's 20 px
    // picture, opening the thread beside it.
    // A reply also sent to the channel shows there too, in its place, with
    // "Replied in thread: {first message}".
    function threadStarters(all) {
        const byRoot = {}
        for (const m of all) {
            const r = m.root_id || m.id
            if (!byRoot[r]) byRoot[r] = { root: null, replies: [] }
            if (m.id === r) byRoot[r].root = m; else byRoot[r].replies.push(m)
        }
        const out = []
        for (const m of all) {
            const r = m.root_id || m.id
            const g = byRoot[r]
            // A Channel Agent's own add: Teams shows no row in a threads
            // channel (its posts layout says "… has been added to the
            // channel.").
            if (m.event && m.event.kind === "AgentAdded") continue
            if (m.id === r) {
                const last = g.replies.length ? g.replies[g.replies.length - 1] : null
                // Unread: replies after the bookmark (Mark as unread) or,
                // without one, after where you read to (yours count too, as
                // in Teams).
                const after = m.thread_bookmark > 0 ? m.thread_bookmark : (m.thread_read_to || 0)
                const unread = after > 0 ? g.replies.filter(x => Number(x.id) > after).length : 0
                out.push(Object.assign({}, m, { thread_unread: unread, thread_replies: g.replies.length, thread_last: last ? last.time : "", thread_last_sender: last ? last.sender : "", thread_last_mri: last ? last.sender_mri : "", thread_last_text: last ? last.text : "", thread_last_id: last ? last.id : "", thread_last_mine: last ? !!last.mine : false, thread_repliers: g.replies.map(x => ({ name: x.sender, mri: x.sender_mri })) }))
            } else if (m.shared_in_main) {
                out.push(Object.assign({}, m, { thread_title: g.root ? (g.root.text || "").split("\n")[0] : "" }))
            }
        }
        return out
    }
    /// Channel tabs a message may link (a tab conversation's first post
    /// links its tab): [{id, name, icon}].
    /// (By default the conversation's own tabs: "I added a tab" posts.)
    property var linkedTabs: channelTabs
    signal openLinkedTab(string tabId)
    signal closePane()
    /// The call chat pane's tabs ([{key, label, badge, count, tip}]) and the
    /// one shown; picking one asks the call window to switch.
    property var paneTabs: []
    property string paneTab: ""
    signal paneTabPicked(string key)
    /// A standing note on the compose box and whether you can type (Teams'
    /// lobby chat banners).
    property string composeNote: ""
    /// A 1:1 peer's status: {text, html, pinned, ooo} (null when none).
    property var peerNote: null
    property var dismissedPeerNotes: ({})
    // Teams' banner over the compose box of a 1:1 (measured on winpc
    // 2026-11-11): the peer's status message when they set it to show when
    // people message them ("Status of {name}: {message}"), else "{name} is
    // out of office and may not respond".
    readonly property string peerNoteText: {
        const n = peerNote
        if (!n || isGroup || isChannel || isSelf) return ""
        // Teams' banner messages for one member (their =1 forms).
        if (n.pinned && n.text) return qsTr("3 or more members are out of office or have a status message.", "messaging:k5uuqna1t_mf", 1).arg(chatName).arg(n.text)
        if (n.ooo) return qsTr("3 or more chat members are out of office and may not respond", "messaging:k6ffnk3uq_mf", 1).arg(chatName)
        return ""
    }
    readonly property bool peerNoteShown: peerNoteText !== "" && compose.visible && !dismissedPeerNotes[chatId + "|" + peerNoteText]
    property bool composeNoteMuted: false
    property bool composeDisabled: false
    /// The box takes no messages (a notification-only bot's chat): no
    /// drops, Attach or clips either.
    readonly property bool composeBlocked: !!compose.blockedText
    /// What the disabled box says (Teams, a chat you left: "You can't send
    /// messages because you are not a member of the chat.").
    property string composeDisabledText: ""
    /// Only Format and Send in the compose (Teams' lobby chat).
    property bool composeTextOnly: false
    /// No compose at all (people waiting read the lobby chat only).
    property bool readOnly: false
    /// No pictures beside others' messages.
    property bool noAvatars: false
    /// No header (the host draws its own).
    property bool hideHeader: false
    /// The compose's gutter in a pane (Followed threads' thread: 32). Teams
    /// 26334's meeting chat pane: its compose box 14 in from each side of
    /// the pane's 359 px footer (x 663..994 at 1008 x 712, testpc2,
    /// 2026-12-13).
    property real paneComposeGut: 14
    /// A thread pane's "{N} replies" divider under the first message
    /// (Followed threads' thread has none).
    property bool threadRepliesDivider: true
    /// The thread compose's "Send to" over a one-row compose.
    property bool composeSendToInline: false
    /// Teams' empty chat header (chat-pencil illustration and a title),
    /// shown while there are no messages; "" for none.
    property string emptyTitle: ""
    /// In a channel: reply to a post, and whether a new post is being written.
    signal sendReply(string rootId, string text)
    property bool posting: false
    // Keyboard shortcuts (Ctrl+R, Ctrl+F, Ctrl+J, Alt+P, Alt+1-9, Alt+Shift+O).
    // The chat's compose editor.
    readonly property TextEdit input: compose.editor
    readonly property Item composeBox: compose
    /// The header (Teams' Ctrl+F6 section after the list) and its first
    /// button.
    readonly property Item headerItem: header
    function focusHeader() { (root.isChannel ? channelAvatar : headerAvatar).forceActiveFocus(Qt.TabFocusReason) }
    // (Theme through one property: qmllint's baseline counts each bare use.)
    readonly property Theme th: theme
    // The window and its backends (Main.qml's), each read once here.
    readonly property var app: Backends.core
    readonly property var chats: Backends.chat
    readonly property var filesApi: Backends.files
    readonly property var callApi: Backends.call
    // (Not win, as in ComposeBox: a window that is id: win and makes this in
    // an unbound Component would reach this instead of its own, TASK-0972.)
    readonly property var mainWindow: window
    function focusCompose() { if (compose.visible) input.forceActiveFocus() }
    /// Teams' Move focus to message pane (Ctrl+M): the newest messages.
    function focusMessages() {
        root.tab = ""
        // (A Posts-layout channel's pane is its posts.)
        if (root.postsLayout) { channelPosts.toEnd(); channelPosts.forceActiveFocus(Qt.ShortcutFocusReason); return }
        list.positionViewAtBeginning(); list.forceActiveFocus(Qt.ShortcutFocusReason)
    }
    function openFind() { finding = true; tab = "" }
    function jumpToNewest() { tab = ""; list.positionViewAtBeginning(); channelPosts.toEnd() }
    // Teams' "React to the last message" (Ctrl+Alt+R; 74041 ca): the
    // newest message is focused and its hover bar shown with the first
    // quick reaction focused. Returns the message's id ("" for none).
    function reactToLatest() {
        rowsNow()
        if (!list.visible) return ""
        const i = root.listRows.findIndex(m => m.kind !== "call" && m.kind !== "event" && !m.deleted && !m.scheduled_at)
        if (i < 0) return ""
        list.positionViewAtIndex(i, ListView.Contain)
        const id = root.listRows[i].id
        // (No reacting in an archived team: no bar to hold open.)
        if (!msgHost.canReact) return id
        forceBarId = id
        Qt.callLater(() => { var it = list.itemAtIndex(i); if (it && it.focusReactions) it.focusReactions() })
        return id
    }
    // ---- The message list's keyboard (Teams: each message takes the
    // focus and shows its hover bar while it has it; docs/spec/
    // messages-and-composer.md §11, §20; measured on Teams web 2026-12-09
    // as OST Test 3, whose message pane is Teams desktop's) ----
    // Shift+Tab from the message box (or Tab into the list) lands on the
    // newest message, with Fluent's ring (2 px, 2 outside the bubble,
    // radius 4). Up / Down go to the older / newer one (control and call
    // rows too), Home / End to the oldest / newest loaded, Tab back to the
    // message box, Esc to the chat list's open row. Enter goes to the
    // message's first quick reaction (Esc there comes back to the message).
    // Teams' letter keys act where the message's menu offers the same: E
    // edit (yours), Del delete (yours), P pin / unpin, S save / unsave, U
    // mark as unread, F forward, T open its thread (a threaded channel), R
    // the reactions, Q reply with quote. Shift+F10 opens its menu (the
    // right-click one). Shift+Up / Down do nothing here (Teams desktop
    // 26304 on testpc2, 2026-12-09: its SelectPrevious / SelectNext left a
    // focused message, and a triple-clicked one's selection, as they were).
    signal leaveToList()
    function messageIndex(id) { return root.listRows.findIndex(m => m.id === id) }
    function focusMessageAt(i) {
        rowsNow()
        if (!list.visible || i < 0 || i >= root.listRows.length) return false
        list.positionViewAtIndex(i, ListView.Contain)
        const it = list.itemAtIndex(i)
        if (!it) return false
        it.forceActiveFocus(Qt.TabFocusReason)
        return true
    }
    /// Space on a chat in the list (Teams: MessagePaneLatest): the newest
    /// message takes the focus, once the chat's messages are in.
    // (For the chat it was asked for, until the message box or another
    // chat takes over; never in a Posts channel, which has no such list.)
    property bool focusLatestPending: false
    property string focusLatestChat: ""
    function focusLatestMessage() {
        if (root.postsLayout) { focusLatestPending = false; return }
        if (focusLatestPending && focusLatestChat !== root.chatId) { focusLatestPending = false; return }
        rowsNow()
        if (!list.visible || root.listRows.length === 0 || root.rowsChat !== root.chatId) { focusLatestPending = true; focusLatestChat = root.chatId; latestWait.restart(); return }
        focusLatestPending = false
        focusMessageAt(0)
    }
    Connections { target: root.input; function onActiveFocusChanged() { if (root.input.activeFocus) root.focusLatestPending = false } }
    Timer { id: latestWait; interval: 8000; onTriggered: root.focusLatestPending = false }
    /// What a letter key does on message m (null: nothing, as Teams where
    /// its menu wouldn't offer it).
    function messageKeyAction(m, k) {
        if (!m || m.deleted || m.kind === "call" || m.kind === "event" || m.send_state) return null
        const items = []
        for (const it of msgHost.messageMenuItems(m, true, "chat")) { if (!it || it.separator) continue; items.push(it); for (const x of (it.more || [])) items.push(x) }
        const has = key => items.some(it => it.key === key && it.enabled !== false)
        switch (k) {
        case "e": return has("edit") ? () => msgHost.startEdit(m) : null
        case "del":
            if (has("delete-scheduled")) return () => Backends.chat.cancelScheduled(m.draft_id)
            return has("delete") ? () => { root.deleteMessage(m.id); root.listAnnounce(qsTr("Message deleted. Press enter to activate the undo button section.")) } : null
        case "p": return has("pin") || has("unpin") ? () => { var pin = has("pin"); root.chats.setMessagePinned(m.id, pin); if (pin) root.openDetailsOnPin() } : null
        case "s": return has("save") || has("unsave") ? () => msgHost.saveMessage(m, has("save")) : null
        case "u": return has("unread") ? () => { Backends.chat.markMessageUnread(m.id, m.client_message_id || ""); root.listAnnounce(qsTr("Message marked as unread", "messaging:k2g4wb4oj")) } : null
        case "f": return has("forward") && !root.selecting ? () => msgHost.forwardOne(m) : null
        case "t": return root.threadsLayout && !m.scheduled_at ? () => root.openThread(m.root_id || m.id) : null
        case "q": return has("reply") ? () => msgHost.replyWithQuote(m) : null
        }
        return null
    }
    function listAnnounce(t) { list.Accessible.announce(t); console.warn("CONV announce", t) }
    function messageKey(msg, e) {
        const m = msg.modelData
        // Only the message's own keys: its bar keeps Tab (Teams' bar is a
        // modalizer); keys an edit box, the bar or a body let through don't
        // act on the message.
        const fi = msg.Window.activeFocusItem
        if (fi !== msg) {
            if ((e.key === Qt.Key_Tab || e.key === Qt.Key_Backtab) && msg.barFocused) e.accepted = true
            return
        }
        // A deleted, unsent or failed message, or one being edited, only
        // moves the focus (no bar, menu or actions, as its bar and menu
        // don't show).
        const live = !msg.isRow && !m.deleted && !msg.sendPending && !msg.sendFailed && !msg.editingThis
        const ctrl = (e.modifiers & Qt.ControlModifier) !== 0, alt = (e.modifiers & Qt.AltModifier) !== 0
        const shift = (e.modifiers & Qt.ShiftModifier) !== 0, meta = (e.modifiers & Qt.MetaModifier) !== 0
        const i = root.messageIndex(m.id)
        if ((e.key === Qt.Key_F10 && shift && !ctrl && !alt) || e.key === Qt.Key_Menu) { e.accepted = true; if (live && !root.selecting) msg.openKeyMenu(); return }
        if (e.key === Qt.Key_Backtab) {
            e.accepted = true
            const p = list.nextItemInFocusChain(false)
            if (p) p.forceActiveFocus(Qt.BacktabFocusReason)
            return
        }
        if (ctrl || alt || meta) return
        // (Shift+Up / Down: nothing, as in Teams.)
        if (shift && (e.key === Qt.Key_Up || e.key === Qt.Key_Down)) return
        switch (e.key) {
        case Qt.Key_Up: e.accepted = true; root.focusMessageAt(i + 1); return
        case Qt.Key_Down: e.accepted = true; root.focusMessageAt(i - 1); return
        case Qt.Key_Home: e.accepted = true; root.focusMessageAt(root.listRows.length - 1); return
        case Qt.Key_End: e.accepted = true; root.focusMessageAt(0); return
        case Qt.Key_Tab: e.accepted = true; root.focusCompose(); return
        case Qt.Key_Escape: e.accepted = true; root.leaveToList(); return
        case Qt.Key_Return: case Qt.Key_Enter: e.accepted = true; if (live && !root.selecting) msg.focusReactions(); return
        // Picking messages (Forward ▸ Multiple messages): Space picks or
        // drops the focused one (Teams' multiselect list).
        case Qt.Key_Space: if (root.selecting) { e.accepted = true; if (root.selectableReason(m) === "" || root.selectedIds.indexOf(m.id) >= 0) root.toggleSelected(m) } return
        }
        if (shift || !live || root.selecting) return
        if (e.key === Qt.Key_R) { e.accepted = true; msg.focusReactions(); return }
        const act = root.messageKeyAction(m, e.key === Qt.Key_Delete ? "del" : (e.text || "").toLowerCase())
        if (act) { e.accepted = true; act() }
    }
    /// Teams' "Reply to message" (Alt+Shift+R, ReplyToMessage): the
    /// chat's last message quoted into the message box, unless it was
    /// deleted or is a control message.
    function replyToLatest() {
        rowsNow()
        if (!list.visible || root.listRows.length === 0) return false
        const m = root.listRows.find(x => !x.scheduled_at && x.send_state !== "sending")
        if (!m || m.deleted || m.kind === "call" || m.kind === "event") return false
        msgHost.replyWithQuote(m)
        return true
    }
    // A chat's details pane ("In this chat", Main's ChatDetailsPane: Teams'
    // chat info pane, TASK-0612); a channel keeps its people flyout.
    property bool detailsPaneOpen: false
    onDetailsPaneOpenChanged: if (detailsPaneOpen) { finding = false; copilotOpen = false; copilotHistoryOpen = false; participants.visible = false; loadDetailsShared() }
    // A Loop component's Pin (its embed's menu): pinned, and the details
    // pane opens as for a message's Pin.
    function pinEmbedded(id) { root.chats.setMessagePinned(id, true); root.openDetailsOnPin() }
    function openGroupPictureForTest() { groupPictureDialog.start(root.chatId, root.chatName) }
    function closeGroupPictureForTest() { groupPictureDialog.close() }
    function openGroupPictureEmojiForTest() { groupPictureDialog.emojiPage = true }
    /// The pinned banner's See all: the details pane's Pinned view (Main).
    signal pinnedSeeAll()
    function openDetailsOnPin() { if (!root.isChannel && !root.pane && !root.popout) root.detailsPaneOpen = true }
    // (The details pane lives in the main window: a pop-out or side chat
    // shows its people as a channel does.)
    function toggleDetails() { if (root.isChannel || root.popout || root.pane) participants.visible = !participants.visible; else root.detailsPaneOpen = !root.detailsPaneOpen }
    function openParticipants() { participants.visible = true }
    /// The pane's people (you first), pinned messages (newest first, 10)
    /// and files (newest first).
    // (Your own row has your presence, as the participants list shows it.)
    function detailsMembers() { return participants.rosterMembers().map(m => m.me ? Object.assign({}, m, { presence: root.myPresence }) : m) }
    // (The chat's pins as the backend gathered them, older than the loaded
    // page too; the loaded page's own until it has.)
    function detailsPinned() {
        const items = root.pinnedBanner && root.pinnedBanner.items ? root.pinnedBanner.items : root.messages.filter(m => m.pinned && !m.deleted).slice().reverse().slice(0, 10)
        return items.map(m => ({ id: m.id, text: m.text || "", sender: m.mine ? root.myName : (m.sender || ""), sender_mri: m.mine ? root.app.userMri : (m.sender_mri || ""), time: m.time }))
    }
    // Shared: the chat's files as Teams' service lists them (api::chat_shared,
    // the Shared tab's), older than the loaded page too, with the loaded
    // page's (one just sent is there first), newest first.
    property var detailsShared: ({ chat: "", items: [] })
    property int detailsSharedReq: 0
    property string detailsSharedChat: ""
    readonly property string detailsSharedTag: "conv-details-shared-" + Math.floor(Math.random() * 1e9) + ":"
    function loadDetailsShared() {
        if (!root.chatId || root.isChannel) return
        root.detailsSharedReq++
        root.detailsSharedChat = root.chatId
        root.filesApi.driveAction(root.detailsSharedTag + "s" + root.detailsSharedReq + ":chat_shared", "{}", JSON.stringify({ chat: root.chatId }))
    }
    function detailsFiles() {
        const loaded = root.messages.reduce((a, m) => a.concat((m.files || []).map(f => Object.assign({ from: m.mine ? root.myName : m.sender, time: m.time, message_id: m.id }, f))), []).reverse()
        if (root.detailsShared.chat !== root.chatId) return loaded
        const seen = {}
        for (const f of loaded) seen[(f.message_id || "") + "/" + (f.name || "")] = true
        const more = root.detailsShared.items.filter(i => i.kind === "file" && !seen[(i.message_id || "") + "/" + (i.name || "")])
            .map(i => ({ name: i.name, file_type: i.ext, object_url: i.file_url || i.url, share_url: i.url, site_url: i.site_url, from: i.by_name, time: i.shared, message_id: i.message_id }))
        return loaded.concat(more).sort((a, b) => (Date.parse(String(b.time)) || 0) - (Date.parse(String(a.time)) || 0))
    }
    function copyLinkOf(id) {
        // (A pin older than the loaded page: from the pins gathered.)
        const m = root.messages.find(x => x.id === id) || (root.pinnedBanner && root.pinnedBanner.items || []).find(x => x.id === id)
        if (m) root.chats.copyMessageLink(JSON.stringify({ id: m.id, sender: m.sender || "", text: m.text || "", root_id: m.root_id || "" }), JSON.stringify({ team_id: root.teamId, team_name: root.teamName, channel_name: "", conversation: "" }))
    }
    /// Alt+Shift+E: the video clip recorder for this conversation's box.
    function recordClipShortcut() { if (compose.visible && compose.canRecordClip && !root.composeDisabled && !root.composeBlocked) clips.recordFor(compose) }
    // A channel's tabs, as Teams lists them: Posts, Shared (its Files
    // tab), then the channel's own tabs in order (Page, Notes, apps).
    // A chat's own tabs (its `tab::` thread properties, after Teams' built-in
    // ones) come the same way, keyed by the chat.
    readonly property var channelTabs: {
        if (!Backends.appHost.channelTabsJson) return []
        const r = JSON.parse(Backends.appHost.channelTabsJson)
        if (r.channel !== chatId || !r.tabs) return []
        // Only a chat's own tabs in a chat, a channel's in a channel.
        if ((r.kind === "channel") !== isChannel) return []
        if (!isChannel) return r.tabs
        // In the channel's own order (Graph's sortOrderIndex); a dropped
        // tab shows in its new place until the list reloads. (Teams hides a
        // Page tab without a page that someone else made, and shows its
        // stand-in Page when none is left: the list comes so from
        // api::tabs.)
        const tabs = r.tabs.filter(t => t.app !== "Files" && t.name !== "Files")
        const p = tabOrderPending
        if (p && p.channel === chatId) tabs.sort((a, b) => p.ids.indexOf(a.id) - p.ids.indexOf(b.id))
        return tabs
    }
    // Dragging a channel tab into a new place, as Teams (dnd-kit sortable;
    // measured on winpc 2026-11-09):
    // - only tabs that can move (not Posts or Shared) can be picked up;
    // - the tab leaves an empty slot and a card follows the pointer: white,
    //   radius 4, Fluent shadow8, padding 10, its name 14/20, 48 tall,
    //   from the tab's top;
    // - the movable tabs between slide aside (250 ms); fixed tabs stay;
    // - over a fixed tab the card shows Prohibited (12) at the press point
    //   + (10, 22), and a drop there does nothing; Esc cancels;
    // - a drop saves only the moved tab's order (as Move left/right).
    // Screen readers hear Teams' "Grabbed …", "Moved after … and before …",
    // "Tab dropped" and "Cancelled".
    property var tabOrderPending: null
    Connections { target: Backends.appHost; function onChannelTabsJsonChanged() { root.tabOrderPending = null } }
    property int tabDragFrom: -1
    property int tabDragOver: -1
    property bool tabDragAnimate: false
    property bool tabDragCancelled: false
    property real tabDragX: 0
    property real tabDragY: 0
    property point tabDragPress: Qt.point(0, 0)
    readonly property bool tabDragCanDrop: tabDragOver < 0 || tabIsDraggable(tabDragOver)
    function tabIsDraggable(i) { const t = channelTabs[i]; return !!t && !!t.draggable && tabNames[i] === t.name }
    function tabW(i) { const it = tabRepeater.itemAt(i); return it && it.visible ? it.width : 0 }
    function tabShift(i) {
        const f = tabDragFrom, o = tabDragOver
        if (f < 0 || o < 0 || o === f) return 0
        if (i === f) {
            let s = 0
            if (o > f) for (let k = f + 1; k <= o; k++) s += tabW(k)
            else for (let k = o; k < f; k++) s -= tabW(k)
            return s
        }
        if (!tabIsDraggable(i)) return 0
        if (f < o && i > f && i <= o) return -tabW(f)
        if (o < f && i >= o && i < f) return tabW(f)
        return 0
    }
    function tabAnnounce(text) { tabs.Accessible.announce(text) }
    function tabDragStart(i, press) {
        tabDragCancelled = false
        tabDragPress = press
        tabDragAnimate = true
        tabDragFrom = i; tabDragOver = i
        const it = tabRepeater.itemAt(i)
        tabDragX = it.x; tabDragY = 0
        const movable = tabNames.map((n, k) => k).filter(k => tabIsDraggable(k))
        const name = tabLabel(i)
        tabAnnounce(i === 0 || movable.indexOf(i) === 0 ? qsTr("Grabbed %1. First draggable tab.").arg(name)
            : i === tabNames.length - 1 ? qsTr("Grabbed %1. Last draggable tab.").arg(name) : qsTr("Grabbed %1").arg(name))
    }
    function tabDragMove(i, t) {
        if (tabDragCancelled || tabDragFrom < 0) return
        const it = tabRepeater.itemAt(i)
        tabDragX = it.x + t.x; tabDragY = t.y
        // Over: the tab (where it was laid out) under the pointer.
        const px = it.x + tabDragPress.x + t.x
        let over = -1
        for (let k = 0; k < tabNames.length; k++) {
            const o = tabRepeater.itemAt(k)
            if (o && o.visible && px >= o.x && px < o.x + o.width) { over = k; break }
        }
        if (over === tabDragOver) return
        tabDragOver = over
        if (over < 0) return
        const n = tabNames.length
        if (over === 0) tabAnnounce(qsTr("Moved to beginning of draggable tabs"))
        else if (over === n - 1) tabAnnounce(qsTr("Moved to end of draggable tabs"))
        else {
            const rest = tabNames.map((x, k) => tabLabel(k)).filter((x, k) => k !== over), right = i < over
            tabAnnounce(qsTr("Moved after %1 and before %2").arg(right ? rest[i] : rest[over - 1]).arg(right ? rest[i + 1] : rest[over]))
        }
    }
    function tabDragEnd() {
        const f = tabDragFrom, o = tabDragOver
        if (tabDragCancelled || f < 0) { tabDragCancelled = false; return }
        tabDragAnimate = false
        if (o >= 0 && o !== f && tabIsDraggable(o) && tabIsDraggable(f)) {
            const ids = channelTabs.map(t => t.id)
            const moved = ids.splice(f, 1)[0]
            ids.splice(o, 0, moved)
            tabOrderPending = { channel: chatId, ids: ids }
            // The place among the channel's stored movable tabs (Teams'
            // stand-in Page isn't stored, so it doesn't count).
            const stored = ids.filter(id => { var t = channelTabs.find(x => x.id === id); return !!t && !!t.draggable && !t.lie })
            Backends.appHost.channelTabChange("to", teamId, chatId, moved, String(stored.indexOf(moved)))
        }
        tabDragFrom = -1; tabDragOver = -1
        tabAnnounce(qsTr("Tab dropped"))
    }
    function tabDragCancel() {
        tabDragCancelled = true
        tabDragAnimate = false
        tabDragFrom = -1; tabDragOver = -1
        tabAnnounce(qsTr("Cancelled", "framework:k6wkmzkga"))
    }
    Shortcut { sequence: "Escape"; enabled: root.tabDragFrom >= 0; onActivated: root.tabDragCancel() }
    // The tabs' names are keys (`tab` holds one, and tests and the tab
    // checks compare them); OST's own tabs show in the app language, a
    // channel's or chat's own tabs by their name.
    readonly property int builtInTabCount: isChannel ? (channelTabs.length ? (threadsLayout ? 1 : 0) : 2) : tabNames.length - channelTabs.length
    function tabLabel(i) {
        const n = tabNames[i] || ""
        if (i < 0 || i >= builtInTabCount) return n
        return builtInTabLabels[n] || n
    }
    // (Made once, not per call: a switch measured thousands of calls;
    // TASK-0484.)
    readonly property var builtInTabLabels: ({ Conversation: qsTr("Conversation"), Posts: qsTr("Posts"), Shared: qsTr("Shared"), Chat: qsTr("Chat"), Notes: qsTr("Notes"),
                  Recap: qsTr("Recap"), Storyline: qsTr("Storyline"), Attendance: qsTr("Attendance"), "Breakout Rooms": qsTr("Breakout Rooms"),
                  "Q&A": qsTr("Q&A"), "Meeting Whiteboard": qsTr("Meeting Whiteboard"), Files: qsTr("Files"), Photos: qsTr("Photos") })
    function tabLabelOf(name) { const i = tabNames.indexOf(name); return i >= 0 ? tabLabel(i) : name }
    readonly property var tabNames: isChannel ? (channelTabs.length ? channelTabs.map((t, i) => i === 0 && threadsLayout ? "Conversation" : t.name) : [threadsLayout ? "Conversation" : "Posts", "Shared"])
        // Teams (worker Ct): Storyline only in 1:1 chats (and your own
        // notes chat, which has Notes but no Recap; Teams on the web,
        // 2026-11-16). Then the chat's own tabs (its thread properties),
        // in their order.
        // A personal account's chats (Teams free): Chat, Files and Photos;
        // none with a work user.
        : personal && !isMeetingChat ? (externalOneOnOne ? [] : ["Chat", "Files", "Photos"])
        : (isSelf ? ["Chat", "Shared", "Notes", "Storyline"] : isMeetingChat ? meetingTabNames : isGroup ? ["Chat", "Shared", "Notes", "Recap"] : ["Chat", "Shared", "Notes", "Recap", "Storyline"])
            .concat(channelTabs.map(t => t.name))
    readonly property bool isMeetingChat: chatId.indexOf("19:meeting_") === 0
    /// The meeting chat pane's event and call rows (Teams 26334's
    /// chat-pane-item, testpc2 2026-12-12, 1008 x 712): 12 px text on a
    /// 20 px line, its line box 8 below the row's top, the row 8 + 20 per
    /// line (28, 48 for two), and the last row ends 15 higher over the
    /// compose box than in a chat (Teams 35 there, 20 in OST before).
    readonly property bool paneRows: pane && isMeetingChat
    // A meeting chat's tabs (chat-app `Zv`, measured on winpc 2026-11-16):
    // Chat, Shared, Recap, then Attendance (organizers, once the meeting
    // has a report), Breakout Rooms (the organizer, chattabs.breakoutrooms:
    // not for a cancelled meeting, a room's own chat or a town hall), Q&A
    // (a scheduled meeting: Teams' isScheduledMeeting, it has an iCalUid; Meet now has none) and Meeting
    // Whiteboard; whatever doesn't fit goes under "+N".
    readonly property bool hasAttendanceReport: canSeeAttendance && (attendanceTab || messages.some(m => m.kind === "call" && m.call_state === "ended"))
    readonly property bool showBreakoutRooms: !!meeting && !!myOid && meeting.organizer_id === myOid && !meeting.cancelled
        && meeting.scenario !== "breakoutRoom" && meeting.meeting_type !== "Broadcast"
    readonly property bool showQna: !!meeting && !!meeting.ical_uid
    readonly property var meetingTabNames: ["Chat", "Shared", "Recap"]
        .concat(hasAttendanceReport ? ["Attendance"] : [])
        .concat(showBreakoutRooms ? ["Breakout Rooms"] : [])
        .concat(showQna ? ["Q&A"] : [])
        .concat(["Meeting Whiteboard"])
    // Q&A and Meeting Whiteboard are pages Teams embeds (hwc-iframe):
    // the meeting as base64 "0#{thread}#0".
    readonly property string meetingIdB64: isMeetingChat ? Qt.btoa("0#" + chatId + "#0") : ""
    function newGuid() {
        return "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".replace(/[xy]/g, c => { var r = Math.random() * 16 | 0; return (c === "x" ? r : (r & 3 | 8)).toString(16) })
    }
    function qnaUrl() {
        const tid = meeting && meeting.tenant_id ? meeting.tenant_id : Backends.core.tenantId()
        return "https://web.yammer.com/teamsmeeting/teams-meeting/" + Qt.btoa(JSON.stringify({ _type: "TeamsMeeting", id: meetingIdB64 }))
            + "?client=teams&qnaAppType=native&meetingTenantId=" + encodeURIComponent(tid || "")
            + "&entryPoint=chatTab&appSessionId=" + newGuid()
    }
    function whiteboardUrl() {
        const tid = meeting && meeting.tenant_id ? meeting.tenant_id : Backends.core.tenantId()
        return "https://app.whiteboard.microsoft.com/meeting?embed=1&meetingTitle=" + encodeURIComponent(chatName).replace(/%20/g, "+")
            + "&tabStartTime=" + Date.now() + "&correlationId=" + newGuid() + "&culture=en-us&enableReactApp=1"
            + "&isInitiator=" + (meeting && meeting.organizer_id === myOid ? 1 : 0) + "&isEduUser=0&meetingId=" + encodeURIComponent(meetingIdB64)
            + "&teamsEnvV2=prod&client=TeamsModern&userRole=Member&isEU=false&userId=" + encodeURIComponent(myOid)
            + "&userTenantId=" + encodeURIComponent(Backends.core.tenantId() || tid || "") + "&isNAAEnabled=true"
    }
    // Teams' conversation margins by pane width (measured on winpc at
    // 452-892 px): each row starts 14 in under 480 px, else 32; its icon
    // or avatar sits at the row start (+6 for event icons), its content 40
    // in; on the right, 28 under 480, 32 under 720, 72 from 720. The
    // compose box keeps 14 / 32 / 72 on both sides.
    // Settings ▸ Chats ▸ Message density: Compact (measured on winpc
    // 2026-11-10): no bubbles, every message on the left; a group starts
    // with the 36 px picture at 16 (yours too, with a 2 x 32 brand bar at 4)
    // and "Name  time" (12/16) at 64; the text (14/20) 17 under it.
    readonly property bool compact: { const s = Backends.settings.settingsJson ? JSON.parse(Backends.settings.settingsJson) : {}; return !isChannel && !pane && (s.props || {}).messageDensity === "COMPACT" }
    readonly property real gutL: (width < 480 ? 14 : 32) + colShift
    // Teams' message column (TASK-0615, measured in Teams on the web
    // 2026-12-09 at 440-1372 px panes): the list keeps 14 px for its
    // scroll bar and its runway is at most 1042 wide (32 px padding in it),
    // centred in a wider pane; everything in it moves in by the half of
    // what's left over.
    // (Compact density keeps its fixed columns, not centred: agy on #359.)
    readonly property real colShift: compact ? 0 : Math.max(0, (width - 14 - 1042) / 2)
    /// The runway's content width (Teams' message root): what the bubbles'
    /// max widths are taken from.
    readonly property real colWidth: Math.min(width - 14, 1042) - (width < 480 ? 14 : 32)
    // Others' picture column: 40 from 720, 24 from 480, 16 under (the
    // 32 px picture, 28 under 480, overlaps the bubble then, as Teams').
    readonly property real avatarCol: width >= 720 ? 40 : width >= 480 ? 24 : 16
    // A one-on-one chat under 720 px shows no pictures (Teams' `mi`; live
    // on the web 2026-12-09: the bubbles start at the column's edge).
    readonly property bool oneOnOneNarrow: !isGroup && !isMeetingChat && !isChannel && !compact && width < 720
    /// Where others' bubbles and name lines start.
    readonly property real msgLeft: noAvatars ? gutContent : oneOnOneNarrow ? gutL + (selecting ? 24 : 0) : gutL + avatarCol + (selecting ? 24 : 0)
    // Without pictures (a lobby's view of the organizers' messages) the
    // bubbles start 16.7 in from the row (Teams' waiting-side Lobby pane).
    readonly property real gutContent: (noAvatars ? gutL + 16.7 : gutL + (width >= 720 ? 40 : 32)) + (selecting ? 24 : 0)
    // A control or call row's icon: 6 in from 720, at the column's edge
    // under (its text 32 in then; Teams on the web 2026-12-09, TASK-0615).
    readonly property real rowIconX: gutL + (width >= 720 ? 6 : 0)
    // Forward ▸ Multiple messages (Teams' forward multiselect, 282978 `E`;
    // measured on Teams on the web 2026-11-27): each message gets a 16 px
    // checkbox (radius 2, a 1 px #616161 border; checked brand) 4 in from
    // the avatar's place, centred on the row; pictures go and the bubbles
    // move 24 right; clicking a row toggles it; the compose box gives way
    // to the selection bar ("{n} selected", Cancel, Next). Deleted, system,
    // unsent and scheduled messages can't be picked, and at most
    // forwardMultiselectSelectionLimit (5) at once.
    // (ForwardSelection holds the picks; a classic channel's posts list
    // picks posts the same way, as Teams' enableForwardMultiselectChannelPane.)
    ForwardSelection { id: fsel; messages: root.messages; channel: root.isChannel }
    property alias selecting: fsel.selecting
    property alias selectedIds: fsel.selectedIds
    readonly property var forwardSelection: fsel
    readonly property int selectLimit: fsel.limit
    function selectableReason(m) { return fsel.reason(m) }
    function toggleSelected(m) { fsel.toggle(m) }
    function startSelecting(m) { editingId = ""; fsel.start(m) }
    function stopSelecting() { fsel.stop(); focusCompose() }
    function forwardSelected() { msgHost.forwardMany(fsel.picked()) }
    // Leaving mid-selection (Teams' multiselect speedbump, chat-app
    // `j_`: a blocking extension on the window's next state change): "Discard
    // and leave", Cancel keeps picking, Discard drops the picks and goes on.
    // The post view's picks count too.
    readonly property bool anySelecting: selecting || (!!postViewLoader.item && (postViewLoader.item as PostThread).selecting)
    function guardLeave(go) {
        if (!anySelecting) { go(); return }
        leaveDialog.go = go
        leaveDialog.open()
    }
    LeaveSelectionDialog {
        id: leaveDialog
        onConfirmed: {
            if (root.selecting) root.stopSelecting()
            if (postViewLoader.item && (postViewLoader.item as PostThread).selecting) (postViewLoader.item as PostThread).stopSelecting()
            const g = go; go = null
            if (g) g()
        }
    }
    readonly property real gutR: (width < 480 ? 28 : width < 720 ? 32 : 72) + colShift
    readonly property real composeGut: width < 480 ? 14 : width < 720 ? 32 : 72
    // While a meeting is live, Teams draws its chat's header in the dark
    // palette (entity-header, measured on winpc): #2F2F4A, white title,
    // icons and tab line, 75 % white for the other tabs, no hover fill.
    readonly property bool liveBand: isMeetingChat && callGoing && !pane
    readonly property color hdrText: liveBand ? "#FFFFFF" : root.th.text
    readonly property color hdrStrong: liveBand ? "#FFFFFF" : root.th.textStrong
    readonly property color hdrSoft: liveBand ? Qt.rgba(1, 1, 1, 0.75) : root.th.textSecondary
    /// When the live meeting started (its newest "started" call event).
    readonly property var liveSince: {
        if (!liveBand) return null
        const s = messages.filter(m => m.kind === "call" && m.call_state === "started")
        return s.length ? new Date(s[s.length - 1].time) : null
    }
    // When this chat was opened (for GIF autoplay).
    property date openedAt: new Date()
    // The header's breakpoints (Teams 7.3: the header's own width). Below
    // 720 the roster count moves into ··· as Participants; below 640 the
    // tabs become a dropdown under a 14 px title, and chat details moves
    // into ··· as "In this chat" (measured at 604: only Find stays inline);
    // below 480 Find goes too. Live roster avatars show from 834.
    function openChatMenuForTest() { chatMenu.open() }
    function tabDropdownForTest() { tabDropdownMenu.open(); return tabDropdownMenu }
    function tabDropdownShownForTest() { return tabDropdown.visible }
    function funPickerForTest() { return msgHost.emojiPickerNow() }
    function customEmojiAddForTest() { return msgHost.customEmojiAddNow() }
    function composeMediaForTest() { return compose.mediaInUse() }
    function closeChatMenuForTest() { chatMenu.close() }
    function toggleFind() { root.finding = !root.finding; if (root.finding) root.tab = "" }
    readonly property bool headerNarrow: width < 640
    /// Under 640 the title is 14 px and the tabs fold into a dropdown under
    /// it (Teams' isDropdownAtSmallViewports): chats, and channels in the
    /// main view ("Posts ⌄", a Threads channel's "Conversation ⌄"; measured
    /// on Teams web 2026-11-16 at a 612 px header).
    readonly property bool narrowTitle: headerNarrow && (!isChannel || (!pane && !popout))
    /// Where the narrow title (and its dropdown) must end.
    readonly property real narrowTitleEnd: isChannel ? (channelMeet.visible ? channelPeopleLeft - 4 : header.width - 160) : header.toolbarLeft
    readonly property bool rosterInMenu: width < 720 && isGroup && !isChannel && !isSelf
    // A Threads-layout channel's Open threads button sits before Find; under
    // 640 its channel details move to the ··· menu (Teams, measured).
    // While a chat's details pane is open its button stays, pressed, however
    // narrow the header (Teams 26304, measured 2026-12-11).
    readonly property int contextInline: pane ? 2 : threadsLayout ? (width >= 640 ? 2 : 1) : isChannel ? 2 : detailsPaneOpen || width >= 640 ? 2 : width >= 480 ? 1 : 0
    readonly property int threadsButton: threadsLayout && !pane && tab === "" ? 1 : 0
    // Open Copilot (chat-copilot-button, TASK-0260; measured on winpc
    // 2026-11-23): the first of a chat's context buttons, before Find, for
    // Teams' bizChat experience (a Microsoft 365 Copilot licence and the
    // chat's or meeting chat's flag; never for a channel's own header, nor
    // in a thread pane). Alt+C toggles it; the pane (CopilotPane, the
    // window's) shows `copilotRequest`, and it closes when another chat
    // opens or Find or the details pane take its place.
    readonly property var copilotState: { try { return JSON.parse(Backends.chat.composeCopilotJson || "{}") } catch (e) { return {} } }
    // (Not on a chat request: Teams' header there has none, seen for
    // ost-test1 on teams.microsoft.com 2026-11-27.)
    readonly property int copilotButton: !pane && !isChannel && !readOnly && chatId !== "" && !chatRequest && (isMeetingChat ? !!copilotState.meetingChat : !!copilotState.chat) ? 1 : 0
    property bool copilotOpen: false
    onCopilotButtonChanged: if (!copilotButton) { copilotOpen = false; copilotHistoryOpen = false }
    // More chat options ▸ View Copilot history (Teams' chat-app IC,
    // viewSummaryHistory: shown where the chat's Copilot is, as its first
    // item): Teams' history-only Copilot (personalCopilot, isHistoryOnly)
    // in the Copilot pane's place. Copilot, Find and the details pane each
    // take its place.
    property bool copilotHistoryOpen: false
    onCopilotOpenChanged: if (copilotOpen) copilotHistoryOpen = false
    onCopilotHistoryOpenChanged: if (copilotHistoryOpen) { copilotOpen = false; finding = false; participants.visible = false; detailsPaneOpen = false }
    function toggleCopilot() {
        if (!copilotButton) return
        copilotOpen = !copilotOpen
        if (copilotOpen) { finding = false; participants.visible = false; detailsPaneOpen = false; copilotUnread = unreadTime() }
        console.info("COPILOT chat pane", copilotOpen, isMeetingChat ? "meeting" : "chat")
    }
    onFindingChanged: if (finding) { copilotOpen = false; copilotHistoryOpen = false; meetingsOpen = false; detailsPaneOpen = false }
    // The chat's unread time when Copilot opened (Teams'
    // unreadMessageTime, only while the chat had unread messages): the
    // message before the first unread one.
    property real copilotUnread: 0
    function unreadTime() {
        const ms = root.messages || []
        const i = ms.findIndex(m => m.first_unread === true)
        if (i < 0) return 0
        const prev = i > 0 ? ms[i - 1] : null
        return prev ? new Date(prev.time).getTime() : new Date(ms[i].time).getTime() - 1
    }
    // A meeting chat's Copilot reads the meeting: its latest recap card's
    // recording and meeting (with the transcript when it has one).
    readonly property var copilotRequest: {
        if (!copilotButton) return null
        if (isMeetingChat) {
            const m = (root.messages || []).filter(m => m.kind === "call" && m.call_state === "ended" && !!m.recap).pop()
            const ref = m ? root.recapRef(m, m.recap) : { thread_id: root.chatId, subject: root.chatTopic || root.chatName, tenant_id: (root.meeting || {}).tenant_id || Backends.core.tenantId(),
                                                          organizer_id: (root.meeting || {}).organizer_id || "", ical_uid: (root.meeting || {}).ical_uid || "" }
            return { kind: "meeting", chat: root.chatId, recap: ref, transcript: !!(m && m.recap.transcript), live: !!root.liveCall }
        }
        return root.copilotUnread > 0 ? { kind: "chat", chat: root.chatId, unread: root.copilotUnread } : { kind: "chat", chat: root.chatId }
    }
    Shortcut { sequence: "Alt+C"; enabled: root.visible && root.copilotButton > 0 && root.chatName.length > 0; onActivated: root.toggleCopilot() }
    /// Whether this channel's threads pane is open (Main), and its toggle.
    property bool threadsOpen: false
    /// The chat's scheduled messages (chatBackend.scheduledJson), shown after
    /// the rest as Teams shows them: a grey bubble, "Sending on {day} at
    /// {time}", the clock (Scheduled).
    property var scheduled: []
    // (A Threads channel's thread pane: its own thread's, from the open
    // channel's scheduled list, TASK-0420.)
    readonly property var scheduledItems: (root.threadPane ? (Backends.chat.scheduledJson ? JSON.parse(Backends.chat.scheduledJson) : []).filter(s => s.conversation === root.threadChannel + ";messageid=" + root.threadRoot)
        : root.pane ? [] : root.scheduled.filter(s => s.conversation === root.chatId)).map(s => Object.assign({}, s.message, { id: "scheduled:" + s.id, draft_id: s.id, scheduled_at: s.send_at_ms, mine: true, kind: "message", reactions: [] }))
    /// A channel's scheduled replies, in their posts' threads (TASK-0420).
    readonly property var scheduledReplies: root.pane || !root.isChannel ? [] : root.scheduled.filter(s => String(s.conversation).indexOf(root.chatId + ";messageid=") === 0)
    /// A channel reply's Meet Now: a meeting in that post's thread.
    signal replyMeetNow(string rootId)
    /// The thread the threads pane shows (its first message is outlined).
    property string openThreadRoot: ""
    signal toggleThreads()
    // Right to left from ···: the inline context buttons (32 each), a
    // 16 px divider, then the action items.
    readonly property real contextLeft: width - 43 - 32 * (contextInline + threadsButton + copilotButton)
    // A meeting chat's Meeting details (inline from 640 wide, else in ···);
    // not while the tabs are hidden (a pop-out without its tab row: Teams'
    // chat header gives it only with enableChatHeaderMeetingDetailsButton
    // or areTabsHidden false).
    readonly property bool meetingDetailsShown: isMeetingChat && !!meeting && !!meeting.ical_uid && !meeting.cancelled && (!popout || windowTabs)
    readonly property bool meetingDetailsInline: meetingDetailsShown && width >= 640
    readonly property real actionRight: contextLeft - 16 - (meetingDetailsInline ? 32 : 0)
    // Move to section ▸ (Teams' chat ···): Favorites and your sections the
    // chat isn't in, a divider, New section.
    readonly property var folderList: Backends.chat.foldersJson ? (JSON.parse(Backends.chat.foldersJson).folders || []) : []
    readonly property string sectionHolder: { const f = folderList.find(f => (f.kind === "Favorites" || f.kind === "UserCreated" || f.kind === "UserDefined") && f.items.indexOf(chatId) >= 0); return f ? f.id : "" }
    function moveTargets() {
        const out = folderList.filter(f => (f.kind === "Favorites" || f.kind === "UserCreated" || f.kind === "UserDefined") && f.id !== sectionHolder)
            .map(f => ({ label: f.title, to: f.id }))
        if (out.length) out.push({ separator: true })
        out.push({ label: qsTr("New section"), icon: "folder-add-20", newSection: true })
        return out
    }
    SectionDialog { id: headerSectionDialog; existing: root.folderList.map(f => f.title) }
    /// Teams' Meeting details (calendar.meetingDetails) for this chat's meeting.
    signal openMeetingDetails(string joinUrl, string icalUid, string start)
    /// A channel meeting's calendar card: the meeting's own page.
    signal openMeetingPage(string joinUrl, string start)
    // The meeting chat's meeting (join link, iCalUid, cancelled): the main
    // window's chat's from the backend, a pop-out's its own (looked up for
    // its chat, as the main window's is for the chat shown there).
    readonly property var meeting: !isMeetingChat ? null
        : popout ? windowMeeting
        : Backends.chat.chatMeetingJson ? JSON.parse(Backends.chat.chatMeetingJson) : null
    property var windowMeeting: null
    // Its members (with presence) the same way: the roster count, @mentions,
    // urgent messages.
    readonly property var chatMembers: popout || ownRoster ? windowMembers
        : Backends.chat.chatMembersJson ? JSON.parse(Backends.chat.chatMembersJson) : []
    /// Not the selected chat's conversation (Activity's thread): it doesn't
    /// take the selected chat's roster (or its external-chat limits). A
    /// channel's thread has no roster of its own, as the channel itself
    /// (load_chat_members loads none for a channel).
    property bool ownRoster: false
    property var windowMembers: []
    function loadWindowChat() {
        windowMeeting = null; windowMembers = []
        if (!popout) return
        if (isMeetingChat) Backends.core.eventsRequest("chatMeeting", "convmeeting:" + chatId, JSON.stringify({ thread: chatId }))
        if (chatId.indexOf("19:") === 0 && !isChannel) Backends.core.eventsRequest("chatMembers", "convmembers:" + chatId, JSON.stringify({ thread: chatId }))
    }
    Connections {
        target: root.popout ? Backends.core : null
        function onEventsReply(id, json) {
            const meeting = id === "convmeeting:" + root.chatId
            if (!meeting && id !== "convmembers:" + root.chatId) return
            let v = null
            try { v = JSON.parse(json) } catch (e) {}
            if (v && v.error) { console.warn(meeting ? "meeting unavailable:" : "chat members unavailable:", v.error); return }
            if (meeting) root.windowMeeting = v
            else root.windowMembers = Array.isArray(v) ? v : []
        }
    }
    // Teams' Attendance card shows to the meeting's organizer and
    // co-organizers (not for town halls), under each meeting's end.
    readonly property string myOid: Backends.core.userOid
    readonly property bool canSeeAttendance: !!meeting && meeting.meeting_type !== "Broadcast" && !!myOid
        && (meeting.organizer_id === myOid || (meeting.co_organizer_ids || []).indexOf(myOid) >= 0)
    property bool attendanceTab: false
    property string attendanceCall: ""
    function openAttendance(call) { attendanceCall = call; attendanceTab = true; tab = "Attendance" }
    // Teams' Attendance card under a meeting chat's call end (591536 `It`):
    // enableMeetingChatAttendance, allowedReportDelayInMs (300000) after
    // the end, and the thread's hasAttendanceReport (services-meeting-
    // artifacts `S`): the organizer or a co-organizer, not a town hall,
    // and not in a chat of one or two members (the card asks with
    // hideOneOnOneMeetingReport, and Teams' work config turns on
    // enableHidingOneOnOneMeetingAttendanceReportEntrances). So a solo
    // Meet now has none (OST AUDITD 1 on winpc, 2026-11-29).
    readonly property int attendanceDelay: 300000
    property double attendanceClock: Date.now()
    function showsAttendanceCard(m) {
        if (!root.isMeetingChat || !root.canSeeAttendance || m.kind !== "call" || m.call_state !== "ended" || !m.call_id) return false
        const n = root.chatMembers.length
        if (n > 0 && n <= 2) return false
        return root.attendanceClock - new Date(m.time).getTime() >= root.attendanceDelay
    }
    // The clock moves on while a call end in this chat is younger than the
    // delay (its card then shows).
    Timer {
        interval: 15000; repeat: true
        running: root.isMeetingChat && root.canSeeAttendance && root.messages.some(m => m.kind === "call" && m.call_state === "ended" && root.attendanceClock - new Date(m.time).getTime() < root.attendanceDelay)
        onTriggered: root.attendanceClock = Date.now()
    }
    // A channel meeting's report, over the channel (Teams' channel
    // Attendance view): {organizer, message, call}.
    property var channelAttendance: null
    // Load a channel's tabs once it's known which team it's in.
    // (By the id itself: while the conversation switches, isChannel can
    // still hold the last one's.)
    // (A legacy @thread.skype id is a channel's when the teams list names
    // it, which teamId, read from that list by the id, says.)
    readonly property string tabsKey: (chatId.endsWith("@thread.tacv2") || chatId.endsWith("@thread.skype")) && teamId ? teamId + "|" + chatId : ""
    onTabsKeyChanged: if (tabsKey) Backends.appHost.channelTabsLoad(teamId, chatId, chatName)
    // A chat's own tabs (Add a tab's): its thread properties.
    // (Never for a listed legacy @thread.skype channel, though isChannel may
    // still hold the last conversation's: teamId, read by the id, says so,
    // and its chat load would replace the channel's tabs.)
    readonly property string chatTabsKey: !isChannel && !isSelf && !pane && !popout && chatId.indexOf("19:") === 0
        && !(chatId.endsWith("@thread.skype") && teamId) ? chatId : ""
    onChatTabsKeyChanged: if (chatTabsKey) Backends.appHost.chatTabsLoad(chatId)
    /// Teams' "+" (Add a tab): chats, meeting chats and channels.
    readonly property bool canAddTab: !Backends.core.personalAccount && !pane && (!popout || windowTabs) && !isSelf && chatId.indexOf("19:") === 0
    /// The channel's team thread (its General channel), for the picker.
    property string teamThread: ""
    // The tab picker and the Website configuration (Main.qml's).
    signal openTabPicker(string conversationId, string kind, string teamThread)
    /// A tab's Settings (Teams' updateTab): its app's configuration page,
    /// to set the tab up again.
    signal updateTabRequested(var tab)
    /// Bumped when a tab's settings change, so its page is framed afresh
    /// at its new address (Teams posts beforeUnload / load to it).
    property int tabRevision: 0
    // A channel's Page tab: the channel's Loop page in Loop's own page
    // container, as Teams hosts it (ChannelPageTab, docs/spec/loop-host.md).
    readonly property var webTab: channelTabs.find(t => t.name === tab && t.kind === "ChannelPage") || null
    // New pages this OST added (their pages are made when they open), and
    // whether the tab being added is one.
    property var newPageTabs: []
    property bool pendingNewPage: false
    function openTab(i) { if (i < tabNames.length) tab = i === 0 ? "" : tabNames[i] }
    // A tab picked from "+N": a website tab opens in the browser, as
    // Teams opens it; any other becomes the open tab.
    function openTabAt(i) {
        const t = channelTabs.find(x => x.name === tabNames[i])
        if (t && t.opens_in_browser) { if (t.website_url) Backends.core.openExternal(t.website_url); return }
        manageApps = false
        tab = i === 0 ? "" : tabNames[i]
    }
    // "+": a channel's menu, or a chat's Add a tab picker.
    function addTab() {
        if (isChannel) { addTabMenu.open(); return }
        openTabPicker(chatId, isMeetingChat ? "meeting" : "chat", "")
    }
    function addTabMenuForTest() { addTabMenu.open(); return addTabMenu }
    // A channel's Add a tab choice (Teams' extraAddTabActions): New list
    // and Existing list add a Lists tab at once, which its page then sets
    // up; Existing page asks for the page's link; Apps opens the picker.
    function addTabChoice(key) {
        if (key === "apps") root.openTabPicker(root.chatId, "channel", root.teamThread)
        else if (key === "newList" || key === "existingList") Backends.appHost.addListTab(root.teamId, root.chatId, key === "existingList")
        else if (key === "existingPage") existingPageDialog.start(root.teamId, root.chatId)
        // New page: Teams adds an "Untitled page" tab at once and opens it;
        // Loop's page container makes the page.
        else if (key === "newPage") { root.pendingNewPage = true; Backends.appHost.addNewPageTab(root.teamId, root.chatId) }
    }
    // A tab just added opens, as Teams opens it (not a website tab, which
    // opens in the browser).
    property string pendingOpenTab: ""
    onChannelTabsChanged: if (pendingOpenTab) {
        const t = channelTabs.find(x => x.id === pendingOpenTab)
        if (t) { pendingOpenTab = ""; if (!t.opens_in_browser) { manageApps = false; tab = t.name } }
    }
    readonly property bool composeFocused: input.activeFocus
    readonly property bool detailsOpen: participants.visible
    function attachFile() { if (compose.visible && compose.filesAllowed && !root.app.networkOffline && !root.composeBlocked) root.openAttach(compose.attachButton()) }
    function replyForTest(text) { return channelPosts.replyToNewestForTest(text) }
    // Test hooks for the compose box.
    function setComposeText(t) { root.setPlain(t) }
    function composeText() { return root.plainText() }
    // The compose box is rich text (Teams formats as you type); these read
    // and write it as plain text.
    // Test hook: show the hover bar on this message (--actions-test).
    property string forceBarId: ""
    // Teams' hover bar keeps Fluent's safe zone (318259 `Xc`; TASK-0645,
    // TASK-0852): leaving a message towards its bar over the message above
    // keeps that bar up, and the message above's own bar down, while the
    // pointer heads for the bar (at most 1.5 s), so it can reach ···.
    SafeZone { id: safeZone }
    // Teams shows the hover bar only to a member of the chat (318259,
    // isUserMember): once its roster is in and you aren't on it (a chat
    // you left, opened from search), there's none (TASK-0645).
    readonly property bool userMember: isChannel || pane || chatMembers.length === 0
        || chatMembers.some(m => String(m.mri || "").toLowerCase() === String(Backends.core.userMri || "").toLowerCase())
    // The message being quoted in the compose box (Reply with quote).
    property var quoting: null
    // (A quote set or cleared in the open chat is kept with its draft: TASK-0997.)
    onQuotingChanged: draftSave.restart()
    function replyWithQuote(m) {
        quoting = { message_id: m.id, sender_mri: m.sender_mri || "", sender_name: m.sender || "", preview: m.quote_text || m.text || "" }
        input.forceActiveFocus()
    }
    signal openChatSettings()
    /// Settings ▸ Privacy (an app link card's settings button).
    signal openPrivacySettings()
    /// Teams' app details for an app (a shared app's card, or a
    /// teams.microsoft.com/l/app/ link).
    signal openAppDetails(string appId)
    /// Teams' Share form for an app (a shared app's card).
    signal shareApp(string appId)
    /// Open an app OST has (a shared app's card ▸ Open).
    signal openAppById(string appId)
    /// Teams' "Add agent to the chat / channel" Store for a conversation.
    signal openAgentStore(string conversationId, bool channel)
    /// Links in messages: Teams opens its app links as the app's details.
    function openLink(link) {
        const m = /^https:\/\/teams\.microsoft\.com\/l\/app\/([0-9A-Za-z._-]+)/.exec(link)
        if (m) { root.openAppDetails(decodeURIComponent(m[1])); return }
        // Teams' settings deep links, /l/settings/<page>[/<sub-page>]
        // (async-apps-settings onBeforeDeeplinkParsed): the page, General
        // when unknown; manage-vip-contacts is Privacy's only sub-page link.
        const s = /^https:\/\/teams\.microsoft\.com\/l\/settings(?:\/([^/?#]*))?(?:\/([^/?#]*))?/i.exec(link)
        if (s) {
            const pages = ["about", "accounts", "appearance", "accessibility", "calendar", "calls", "chats_and_channels", "general", "meetings", "notifications", "people_setting", "privacy", "benefits", "captions_and_transcription", "devices", "recognition", "files_and_links", "phonelink", "app_permissions", "teams_insider", "localization", "teams_labs"]
            const pg = pages.find(p => p === (s[1] || "general").toLowerCase()) || "general"
            const sub = pg === "privacy" && (s[2] || "").toLowerCase() === "manage-vip-contacts" ? "privacy_manage_vip_contacts" : ""
            window.launchSettings(sub || pg)
            return
        }
        // Teams' own links open where Teams desktop opens them (a meeting's
        // pre-join, a chat, a channel, a message, a file: TASK-0369); the
        // rest go to the browser.
        const t = Backends.core.teamsLinkJson(link)
        if (t && ["meeting", "meetingId", "personalMeeting", "chat", "channel", "message", "newChat", "file"].indexOf(JSON.parse(t).kind) >= 0 && window.openTeamsLink(t)) return
        Backends.core.openExternal(link)
    }
    signal scheduleMeeting()
    /// A clip's "Reply with a video clip": record one for this chat (only
    /// offered once OST can record clips).
    signal replyWithVideoClip()
    // (A Threads channel's thread pane too, TASK-0420: its clip is stored
    // for the channel.)
    readonly property bool canRecordClips: !root.popout && (root.threadPane || (!root.threadRoot && !root.pane))
    /// The conversation a recorded clip is stored for.
    readonly property string clipChat: root.threadPane ? root.threadChannel : root.chatId
    onReplyWithVideoClip: clips.recordFor(compose)
    // Teams' recorder; its clip goes into the box that asked and is stored
    // at once (Teams uploads it as the recorder closes).
    /// The compose box the recorder fills: the chat's own, or a message's
    /// edit box (Teams' edit box ▸ Actions and apps ▸ Record video clip).
    property alias clipBox: clips.clipBox
    ClipBoxes {
        id: clips
        chat: root.clipChat
        defaultBox: compose
        onStored: box => { if (box === compose && root.sendAfterClip && firstClip.storedIn(root.clipChat)) { root.sendAfterClip = false; root.sendCompose() } }
        onRecordedElsewhere: (chat, clip) => firstClip.holdRecorded(chat, clip)
    }
    // A normal quit: the recordings no longer needed go (the boxes', a
    // recording under way, the held clips'). A clip you pressed Send on
    // while it was still being stored keeps its recording, for the next
    // start (TASK-0973). Their text is already each chat's draft (saved as
    // you type and as you leave a chat; a held message's draft stays until
    // it's sent) and comes back at the next start. (Not saved again here: a
    // sign-out quits after removing the account's drafts, and this would
    // write the box's back.)
    Connections {
        target: Qt.application
        function onAboutToQuit() {
            // A change not saved yet (in its first second) is kept: a
            // schedule set just before the quit isn't lost (TASK-0997).
            // (After a sign-out nothing is written: the drafts are sealed.)
            if (draftSave.running) { draftSave.stop(); if (root.draftChat && !root.popout) root.saveDraft(root.draftChat) }
            clips.discardAll(root.sendAfterClip ? compose : null)
            firstClip.discardAll()
        }
    }
    /// A clip taken out of a box (its recordings deleted).
    function dropClip(box) { clips.dropClip(box) }
    function retryClip(box) { clips.retryClip(box) }
    /// A new conversation's message waits for its clip to be stored.
    property bool sendAfterClip: false
    // A new chat's first message held while you were elsewhere
    // (FirstMessageClip.arriving), back in its box: in place of its own
    // draft the box loaded, or ahead of a newer one from another device;
    // its clip waits to be stored again, or is there to send.
    function restoreFirstMessage(m) {
        // (A clip recorded for this chat while you were elsewhere: only the
        // clip; the box's text is its draft, as loaded.)
        if (m.clipOnly) {
            compose.videoClip = m.clip
            if (firstClip.boxWaits(m)) clips.clipWaitingFor(compose)
            return
        }
        // (Its text is RichText's export, back through the importer; one
        // held before TASK-1020 is the box's own HTML.)
        const d = { qtHtml: !m.richExport, html: m.html, media: m.media, quote: m.quote, importance: m.importance, scheduleAt: m.scheduleAt }
        if (m.draftKept) {
            compose.setDraftState(d)
            root.restoreSendOptions(d, false)
        } else root.returnToBox(d)
        compose.videoClip = m.clip
        // (Its clip still rendering or uploading: the box waits for it, sent
        // by itself only if it's a first message waiting.)
        if (firstClip.boxWaits(m)) clips.clipWaitingFor(compose)
        if (firstClip.waitingIn === root.draftChat) root.sendAfterClip = true
    }
    // Its clip, held for its chat if you leave it first (TASK-0953).
    FirstMessageClip { id: firstClip; chats: Backends.chat; renderer: Backends.core }
    /// The new chat form's message, once its chat is open here: what was
    /// written ({text, html, media}), its delivery option, files from this
    /// device, cloud files and a recorded clip go as from this chat's own
    /// compose box (Teams makes the chat as the first message goes).
    function adoptAndSend(p) {
        // (No files into a chat with someone on Teams free: Teams turns
        // them off there, and their sharing would leave that person out.)
        const files = compose.filesAllowed
        compose.setDraftState({ text: p.text || "", html: p.html || "", media: p.media || [] })
        compose.importance = p.importance || ""
        root.pendingFiles = files ? (p.files || []) : []
        cloudAttach.pending = files ? (p.cloud || []) : []
        if (p.clip && files) {
            compose.videoClip = Object.assign({}, p.clip, { uploading: true, id: "", url: "", rendering: !!p.clip.spec && !p.clip.path })
            root.sendAfterClip = true
            firstClip.started(root.clipChat)
            // (Its result finds this box even after a recording for another.)
            clips.clipWaitingFor(compose)
            if (compose.videoClip.rendering) Backends.core.renderClip(JSON.stringify(compose.videoClip.spec))
            else Backends.chat.videoClipUpload(root.clipChat, compose.videoClip.path, compose.videoClip.thumb)
            return
        }
        root.sendCompose()
    }
    function sendAfterClipForTest() { return root.sendAfterClip }
    /// The compose box holds nothing you're writing.
    function boxEmpty() {
        return !compose.plainText().trim() && compose.mediaInUse().length === 0 && !compose.videoClip && !compose.loop
            && !compose.appCard && !compose.quote && root.pendingFiles.length === 0 && cloudAttach.pending.length === 0
    }
    /// Send a kept first message (Main's first-message queue) from the
    /// compose box, only while the box holds nothing of yours (and no clip
    /// of an earlier one is uploading): what you're writing is never
    /// touched, and the kept messages go once it's sent or cleared.
    /// Returns whether it went.
    function sendKept(p) {
        if (root.sendAfterClip || !root.boxEmpty()) return false
        root.adoptAndSend(p)
        return true
    }
    function clipRecorderForTest() { return clips.makeRecorder() }
    /// The header's More chat options: Open in new window (Ctrl+O), Share
    /// screen (Ctrl+Shift+E: a call to the chat, sharing once it connects)
    /// and a meeting chat's Report a concern.
    signal openInNewWindow()
    signal shareScreen()
    signal reportConcern()
    readonly property bool chatShortcuts: visible && !isChannel && !pane && !popout && chatName.length > 0
    Shortcut { sequence: "Ctrl+O"; enabled: root.chatShortcuts; onActivated: root.openInNewWindow() }
    Shortcut { sequence: "Ctrl+Shift+E"; enabled: root.chatShortcuts && !root.isSelf && !root.isMeetingChat && !root.externalChat; onActivated: root.shareScreen() }
    function chatMenuForTest() { return chatMenu }
    function removeHistoryForTest() { return removeHistoryAsk }
    // A group chat's Manage notifications ▸, its Customize dialog and
    // Leave this chat? (as the chat list's; made when first opened).
    LazyObject {
        id: chatNotify
        parentItem: root
        component: Component {
            ChatNotifyFlyout {
                th: root.th
                backend: Backends.chat
                chatId: root.chatId
                muted: root.chatMuted
                onDone: chatMenu.close()
                onCustomize: notifyDialog.get().start({ id: root.chatId, name: root.chatName, muted: root.chatMuted })
            }
        }
    }
    LazyObject {
        id: notifyDialog
        parentItem: root
        component: Component { ChannelNotifyDialog { chat: true; onOpenNotificationSettings: window.launchSettings("notifications") } }
    }
    LazyObject {
        id: leaveAsk
        parentItem: root
        component: Component {
            LeaveChatDialog {
                onConfirmed: removeHistory => { const id = root.chatId; Backends.chat.leaveChat(id); if (removeHistory) Backends.chat.removeChatHistory(id) }
            }
        }
    }
    // Beside its menu row: to the right, or to the left where the window
    // ends (the header's menu sits at the window's right edge).
    function showChatNotify(r) {
        const f = chatNotify.get(), m = chatMenu
        f.parent = m.contentItem
        const right = m.contentItem.mapToItem(null, m.width - 8, 0).x + f.width <= root.Window.width - 8
        f.x = right ? m.width - 8 : 8 - f.width
        f.y = r.mapToItem(m.contentItem, 0, 0).y - 4
        f.load()
        f.open()
    }
    function chatNotifyForTest() { return chatNotify.get() }
    function msgHostForTest() { return msgHost }
    function leaveAskForTest() { return leaveAsk.get() }
    // Teams' "Remove chat history?" (as the chat list's).
    // Teams asks before a group chat's call rings everyone (944031's
    // chat call button: ECS enableGroupCallFromChatConfirmationDialog, on,
    // and more than 2 members; measured in Teams on the web 26304,
    // 2026-12-09: 600 x 126, "Are you sure you want to call everyone in the
    // group?" 20/28 semibold, [Cancel] [Confirm] 96 x 32; TASK-0606).
    function groupCall(video) {
        if (root.isGroup && root.chatMembers.length > 2
                && Backends.core.ecsSetting("calling", "enableGroupCallFromChatConfirmationDialog") !== "false") {
            groupCallConfirm.video = video
            groupCallConfirm.open()
        } else if (video) root.videoCall()
        else root.call()
    }
    ConfirmDialog {
        id: groupCallConfirm
        property bool video: false
        dialogWidth: 600
        bodyless: true
        body: ""
        title: qsTr("Are you sure you want to call everyone in the group?", "calling:k2mjfalip")
        cancelText: qsTr("Cancel", "calling:k9przwwus")
        confirmText: qsTr("Confirm", "calling:k2w4a4b0a")
        onConfirmed: groupCallConfirm.video ? root.videoCall() : root.call()
    }
    ConfirmDialog {
        id: removeHistoryAsk
        width: 600
        title: qsTr("Remove chat history?")
        body: qsTr("This will remove the chat from your list and search. It affects you only.")
        confirmText: qsTr("Remove")
        onConfirmed: Backends.chat.removeChatHistory(root.chatId)
    }
    // Teams' compose slash commands for this conversation (Teams web
    // 2026-12-09, OST Test 3): every box has the status, /code, /gif,
    // /goto, /loop, /record, /settings and /shortcuts ones; a chat adds
    // /hide, /mute (/unmute when muted), /participants, /schedulemessage
    // and /workflows, a group chat /leavechat and /meetnow, a 1:1
    // /removehistory; a channel /notifications, /participants,
    // /schedulemessage and /workflows. Your own chat has only the shared
    // ones. Teams for personal use has none (desktop work accounts only).
    readonly property var slashList: {
        if (root.personal || root.composeDisabled || root.composeTextOnly) return []
        const base = ["apps", "available", "away", "brb", "busy", "code", "dnd", "gif", "goto", "loop", "offline", "record", "reset", "settings", "shortcuts"]
        // (A Threads channel's thread pane is the channel's, not a chat.)
        // (A thread pane has no people list of its own.)
        if (root.isChannel || root.threadChannel) return allowed(base.concat(root.isChannel ? ["notifications", "participants", "schedulemessage", "workflows"] : ["schedulemessage", "workflows"]))
        if (root.isSelf) return allowed(base)
        const more = ["hide", root.chatMuted ? "unmute" : "mute", "participants", "schedulemessage", "workflows"]
        if (root.isGroup || root.isMeetingChat) more.push("leavechat")
        if (root.isGroup && !root.isMeetingChat) more.push("meetnow")
        if (!root.isGroup && !root.isMeetingChat) more.push("removehistory")
        return allowed(base.concat(more))
    }
    // (Commands the box can't do here are left out: a clip where clips
    // can't be recorded, scheduling where messages can't be scheduled.)
    function allowed(list) {
        return list.filter(n => (n !== "record" || compose.canRecordClip) && (n !== "schedulemessage" || compose.scheduleAllowed)
                               && (n !== "loop" || (compose.loopAllowed && compose.scheduleAt === 0)) && (n !== "meetnow" || !root.callsDisabled))
    }
    function runSlashCommand(name) {
        switch (name) {
        case "hide": root.chats.setChatHidden(root.chatId, true); break
        case "mute": root.chats.setChatMuted(root.chatId, true); break
        case "unmute": root.chats.setChatMuted(root.chatId, false); break
        case "participants": participants.visible = true; break
        case "removehistory": removeHistoryAsk.open(); break
        case "leavechat": leaveAsk.get().open(); break
        case "meetnow": if (!root.callsDisabled && root.callApi.callState === "") root.callApi.meetNow(); break
        case "workflows": if (root.isChannel || root.threadChannel) root.mainWindow.openWorkflows(root.threadChannel || root.chatId); else root.mainWindow.chatWorkflowsFor(root.chatId, root.chatName); break
        case "notifications": if (root.isChannel) channelMenu.needNotifyDialog().start(channelMenu.channel); break
        case "settings": root.mainWindow.launchSettingsGeneral(); break
        case "shortcuts": root.mainWindow.needShortcutsDialog().open(); break
        }
    }
    // Go to a message (a quote card's target), if it is loaded.
    // The chat's call: one going on (a start with no end), whether we're in
    // it, and Teams' 20-member limit for calls in group chats.
    // The thread's liveness entry (the chat list's liveCall) says so even
    // when the call's start isn't among the loaded messages.
    /// This chat's entry in the chat list (read once per list update).
    // (From the chat list parsed once for every view: chatStore.)
    readonly property var chatEntry: chatStore.byId[root.chatId] || null
    readonly property var liveCall: chatEntry && chatEntry.liveCall ? chatEntry.liveCall : null
    readonly property bool chatMuted: !!(chatEntry && chatEntry.muted)
    /// An event's or meeting's group chat (Teams' backroom chat): "event", "meeting" or "".
    readonly property string backroom: chatEntry && chatEntry.backroom ? chatEntry.backroom : ""
    readonly property bool chatIsCreator: !!(chatEntry && chatEntry.isCreator)
    /// The org's retention horizon (ms; 0 for none), TASK-0614.
    readonly property real chatRetention: chatEntry && chatEntry.retention ? chatEntry.retention : 0
    /// You hid this chat at this time (historyHiddenTime, ms): Teams keeps
    /// what was said up to then out of the timeline, under its "Show hidden
    /// chat history" row (the synthetic ThreadActivity/ShowChatHistory,
    /// a transparent button that shows the chat again; TASK-0616).
    readonly property real chatHistoryHidden: chatEntry && chatEntry.historyHidden ? chatEntry.historyHidden : 0
    property var historyRevealed: ({})
    // (Revealed for this hiding time only: hiding the chat again hides its
    // history again; agy on #359.)
    readonly property bool historyCut: chatHistoryHidden > 0 && historyRevealed[chatId] !== chatHistoryHidden && !isChannel && !threadPane
        && (messages || []).some(m => Date.parse(m.time) <= chatHistoryHidden)
    // Teams' rule for the row (26334's shared worker, eQ4; TASK-0706): the
    // synthetic ThreadActivity/ShowChatHistory goes in only when the reply
    // chains Teams just loaded and filtered out include one from before the
    // hiding time, and Teams never pages back past that time (the sync's
    // messageVisibilityStartTime). So it shows only when the client had the
    // chat's earlier messages before it was hidden (its cache); on a client
    // that meets the chat after the hiding there is no row and no hidden
    // history ("OST group test" on testpc2, 2026-12-11). OST's cache is this
    // session's: when any view first loaded each chat's messages
    // (chat_session.mjs, shared with pop-outs). The load time isn't a
    // property the binding hears of: a first load can only bring the row
    // when the chat is hidden after it, and the hiding changes
    // chatHistoryHidden, which evaluates this again.
    readonly property bool historyRow: historyCut && ChatSession.loadedAtOf(chatId) < chatHistoryHidden
    function showHiddenHistory() {
        const r = Object.assign({}, historyRevealed); r[chatId] = chatHistoryHidden; historyRevealed = r
        Backends.chat.setChatHidden(chatId, false)
    }
    // Someone in the chat uses Teams free (an 8:live: member): Teams' work
    // client shows them as External, says so in a banner and over the
    // compose box, and turns off calls, screen sharing, tabs and files in
    // the chat (live check on testpc2, 2026-11-27: "Calling isn't
    // available in this chat.", no Attach; its chat-app file rule `w1`
    // turns files off for chats with a TflConsumer member).
    // For a personal account it is the other way round: the work users in
    // a chat are the outside people (Teams free on testpc2, 2026-11-28: a
    // chat with OST Test 3 shows their address under the name, "OST Test 3
    // is part of an external organization. …", calls off, and no files
    // or pictures in a chat they started).
    readonly property bool personal: Backends.core.personalAccount
    function outsider(mri) { return root.personal ? String(mri || "").indexOf("8:orgid:") === 0 : Mri.isConsumer(mri) }
    readonly property var consumerMembers: root.chatMembers.filter(m => root.outsider(m.mri) && !m.me)
    readonly property bool externalChat: !root.isChannel && !root.isMeetingChat && !root.isSelf
        && (root.consumerMembers.length > 0 || !!(chatEntry && chatEntry.external) || root.outsider(root.chatPhotoId))
    readonly property bool externalOneOnOne: externalChat && !root.isGroup
    /// A work account's chat with someone on Teams free or SMS (Teams'
    /// hasTflConsumerUser / hasTflSms*User: its @ list has no Add agent
    /// and no Share, TASK-0440).
    readonly property bool teamsFreeMember: !root.personal && !root.isChannel
        && (root.consumerMembers.length > 0 || !!(chatEntry && chatEntry.external) || (!root.isGroup && Mri.isConsumer(root.chatPhotoId)))
    /// A chat request you haven't answered (Teams: "… wants to chat with
    /// you", Block and Accept; the chat's relationshipState.inQuarantine).
    readonly property bool chatRequest: (!!(chatEntry && chatEntry.request) || root.requestLookForTest) && !root.requestAnswered[root.chatId]
    /// Test hook: show the request pane for an answered chat (layout checks).
    property bool requestLookForTest: false
    /// Requests answered here, until the chat list catches up (then
    /// forgotten: the chat can become a request again, when the other
    /// person deletes you and writes).
    property var requestAnswered: ({})
    // A message that couldn't go keeps its quote, delivery option and
    // schedule, also through the box's draft saves (0.6.1); `keep` leaves
    // the box's own where it has one.
    function restoreSendOptions(d, keep) {
        if (!d) return
        if (d.quote && !(keep && root.quoting)) root.quoting = d.quote
        if (d.importance && !(keep && compose.importance)) compose.importance = d.importance
        if (d.scheduleAt > 0 && !(keep && compose.scheduleAt > 0)) compose.scheduleAt = d.scheduleAt
        // A channel post: its composer open again with its subject,
        // headline, banner and reply setting (TASK-1024).
        if (d.post && compose.post && !(keep && root.posting)) { compose.restorePost(d.post); root.posting = true }
        if (d.quote || d.importance || d.scheduleAt > 0 || d.post) root.sendOptionsFromDraft = true
    }
    // Options a draft brought into the box stay with that chat: they go
    // when another chat's draft loads.
    property bool sendOptionsFromDraft: false
    // A message whose pictures couldn't upload, back in this box as at
    // Send when its chat is shown (0.6.1). What was typed or pasted since
    // stays whole, after it, pictures and all.
    function returnToBox(d) {
        const since = root.plainText().replace(/\uFFFC/g, "").trim() !== "" || compose.mediaInUse().length > 0
        if (!since) {
            compose.setDraftState(d)
            root.restoreSendOptions(d, false)
            return
        }
        // (Qt's own HTML goes in as it is; RichText's export, a message
        // with files, through the importer with what's there since.)
        compose.media = (d.media || []).concat(compose.media)
        compose.prependHtml(d.html || "", !!d.qtHtml)
        root.restoreSendOptions(d, true)
    }
    Connections {
        target: Backends.chat
        function onComposeReturned(chatId, draftJson) {
            // (Taken here: else it goes to that chat's kept draft, and its
            // files are kept for the box that shows the chat next. Its clip
            // goes back in the box when the box has none; else its
            // recording is kept in Downloads. A window's box takes it when
            // the main window isn't showing that chat; one box only.)
            if (chatId !== root.draftChat) return
            if (root.popout && root.chats.currentChatId === chatId) return
            const d = JSON.parse(draftJson)
            const clipBack = !root.popout && !!d.clip && !compose.videoClip
            if (!root.chats.takeReturned(chatId, clipBack)) return
            root.returnToBox(d)
            if (clipBack) compose.videoClip = Object.assign({ uploading: false, error: "" }, d.clip)
            if (d.files && d.files.length) root.addReturnedFiles(d.files)
        }
        function onChatsJsonChanged() {
            const ids = Object.keys(root.requestAnswered)
            if (ids.length === 0) return
            const chats = chatStore.list
            const d = {}
            for (const id of ids) {
                const c = chats.find(x => x.id === id)
                if (c && c.request) d[id] = root.requestAnswered[id]
            }
            if (Object.keys(d).length !== ids.length) root.requestAnswered = d
        }
    }
    /// The Teams free person a 1:1 request or chat is with.
    readonly property var externalPerson: root.consumerMembers.length > 0 ? root.consumerMembers[0]
        : ({ mri: root.chatPhotoId, name: root.chatName, mail: "" })
    property var dismissedExternalNotes: ({})
    /// The address Teams free shows under a work user's name in a 1:1.
    readonly property string titleMail: root.personal && root.externalOneOnOne && !root.narrowTitle && !root.chatRequest ? (root.externalPerson.mail || "") : ""
    /// The chat's Recap (Teams' recap card: View recap, the transcript chip
    /// and the recording open the meeting's Recap view).
    signal openEventHighlights(string title, real startMs)
    // A recap card's recap (Teams' intelligent recap window), from its
    // ended row's message: the recording and the meeting.
    function recapRef(m, recap) {
        const rec = (recap.recordings || [])[0] || {}
        // A meeting chat (an event's group chat too) is the meeting's own
        // thread; its organizer is the meeting's (what Teams' recap
        // sharing names).
        const mt = root.meeting || {}
        return { thread_id: root.chatId.indexOf("19:meeting_") === 0 ? root.chatId : "", ical_uid: recap.ical_uid || mt.ical_uid || "", organizer_id: mt.organizer_id || "",
                 tenant_id: mt.tenant_id || Backends.core.tenantId(), call_id: m.call_id || "",
                 drive_id: rec.drive_id || "", item_id: rec.item_id || "", file_url: rec.odb_url || "", subject: recap.subject || root.chatTopic || root.chatName,
                 start_ms: new Date(recap.start || 0).getTime(), end_ms: new Date(recap.end || recap.start || 0).getTime(),
                 recap_type: recap.transcript && (recap.recordings || []).length ? "RecordingAndTranscript" : recap.transcript ? "Transcript" : "Recording" }
    }
    function openRecap(m, recap, part) {
        // (Teams' Shared files list the meeting's attendance report.)
        const w = recapWindow().createObject(null, { recap: root.recapRef(m, recap), startTab: part === "transcript" ? "transcript" : "", hasAttendance: root.hasAttendanceReport || !!m.call_id })
        w.goToChat.connect(() => {})
        // Its Attendance opens the meeting chat in a window of its own on
        // the report, as from Meeting Recaps (Teams on winpc 2026-11-23,
        // OST TEST 240 recap meeting's card: openAttendanceTabInMeetingRecapOfChat
        // while the recap is in a window), not in this chat (TASK-0261).
        w.openAttendance.connect(() => root.attendanceOf(w.recap.thread_id || root.chatId, w.recap.subject || root.chatTopic || root.chatName))
        // Its toasts (Share's "Prompt copied", Manage's expiration) show as the app's.
        w.toast.connect(d => root.toastRequested(d))
        w.show(); w.raise(); w.requestActivate()
        root.keepRecapWindow(w)
        console.info("RECAPCARD open", part || "recap")
    }
    // A recap opened from elsewhere (Events' Highlights ▸ View recap): the
    // meeting's thread and recording; the window looks up the rest.
    function openRecapRef(ref, tab) {
        // (Its Shared files list Attendance when the meeting has a report,
        // as Teams' meetingThreadProperties.hasAttendanceReport: looked up
        // once the window knows the meeting's organizer.)
        const w = recapWindow().createObject(null, { recap: Object.assign({ tenant_id: Backends.core.tenantId(), ical_uid: "", organizer_id: "", call_id: "", file_url: "" }, ref), startTab: tab || "", findAttendance: true })
        w.toast.connect(d => root.toastRequested(d))
        w.openAttendance.connect(() => root.attendanceOf(w.recap.thread_id || "", w.recap.subject || ""))
        w.show(); w.raise(); w.requestActivate()
        root.keepRecapWindow(w)
        console.info("RECAPCARD open", tab || "highlights")
    }
    property var lastRecapWindow: null
    /// Every recap window open from here: a masking change reloads each,
    /// not only the last one opened (Codex). A window leaves the list as it
    /// closes (it destroys itself then).
    property var recapWindows: []
    function keepRecapWindow(w) {
        root.lastRecapWindow = w
        root.recapWindows = root.recapWindows.filter(x => !!x).concat([w])
        w.closing.connect(() => { root.recapWindows = root.recapWindows.filter(x => !!x && x !== w) })
    }
    // The recap window's component (RecapWindow.qml), made by its address
    // when first needed: Qt WebEngine is loaded once a web page is first
    // shown (TASK-0492).
    property Component recapWindowComponent: null
    function recapWindow() { if (!recapWindowComponent) recapWindowComponent = Qt.createComponent("RecapWindow.qml"); return recapWindowComponent }
    // A recap window's Attendance (opened from Meeting Recaps' Home): the
    // meeting's chat in a window of its own on its Attendance report, as
    // Teams' openAttendanceTabInMeetingRecapOfChat (Main's ChatWindow),
    // whatever the main window shows.
    signal openChatForAttendance(string threadId, string title)
    function attendanceOf(thread, title) {
        if (thread) root.openChatForAttendance(thread, title)
    }
    // Share on the card: Teams' menu (Share recap access, Copy link).
    function openRecapShare(m, recap, anchor) {
        recapShareMenu.ref = root.recapRef(m, recap)
        recapShareMenu.popup(anchor, 0, anchor.height + 4)
    }
    // A recap's Share menu for an address made elsewhere (a call's
    // recording card in the Calls app's Details).
    function openRecapShareRef(ref, anchor) {
        recapShareMenu.ref = ref
        recapShareMenu.popup(anchor, 0, anchor.height + 4)
    }
    Menu {
        id: recapShareMenu
        property var ref: null
        MenuItem { text: qsTr("Share recap access"); onTriggered: recapShare.openFor(recapShareMenu.ref) }
        MenuItem { text: qsTr("Copy link"); onTriggered: recapShare.copyLink(recapShareMenu.ref) }
    }
    RecapShareDialog { id: recapShare }
    function recapShareForTest() { return recapShare }
    function openRecapTab(part) {
        const i = root.tabNames.indexOf("Recap")
        if (i >= 0) root.tab = "Recap"
        console.info("RECAPCARD open", part || "recap", i >= 0)
    }
    readonly property string chatTopic: chatEntry && chatEntry.topic ? chatEntry.topic : ""
    // Watching the chat's call while we aren't in it (Teams subscribes to
    // its conversation without joining): who is in it, for the header.
    readonly property var liveRosterPeople: JSON.parse(Backends.call.chatLiveRosterJson || "[]")
    // A channel's live meeting (its newest start with no end): watched the
    // same way, for its post's banner.
    readonly property var channelLiveMeeting: !root.isChannel ? null
        : root.messages.filter(m => m.kind === "call" && m.call_state === "started" && m.call_active && m.call_conversation_url).pop() || null
    readonly property var watchTarget: root.liveCall && root.liveCall.conversation_url
        ? { url: root.liveCall.conversation_url, id: root.liveCall.call_id || "" }
        : root.channelLiveMeeting ? { url: root.channelLiveMeeting.call_conversation_url, id: root.channelLiveMeeting.call_id || "" } : null
    readonly property string watchKey: root.watchTarget && !root.inThisCall && !root.pane
        ? root.chatId + "|" + root.watchTarget.url : ""
    onWatchKeyChanged: watchTimer.restart()
    Component.onCompleted: { if (!root.pane) watchTimer.restart(); loadWindowChat(); syncRows() }
    Timer {
        id: watchTimer; interval: 300
        onTriggered: if (!root.pane) root.watchKey
            ? Backends.call.watchChatCall(root.chatId, root.watchTarget.url, root.watchTarget.id)
            : Backends.call.watchChatCall("", "", "")
    }
    /// Join a meeting through Teams' pre-join screen.
    signal joinMeetingRequested(string url, string title)
    /// Teams' post view (a channel post's thread): opened from "See
    /// details" under an ended meeting's post.
    function openPostView(rootId) { root.postViewRoot = rootId }
    /// The post open in Teams' post view, over the channel ("" for none).
    property string postViewRoot: ""
    function joinLiveMeetingForTest() { return channelPosts.joinLiveForTest() }
    function seeDetailsForTest() { return channelPosts.seeDetailsForTest() }
    readonly property bool callGoing: !!root.liveCall || root.messages.some(m => m.kind === "call" && m.call_state === "started" && m.call_active)
    readonly property bool inThisCall: Backends.call.callState !== "" && Backends.call.callThreadId === root.chatId
    readonly property bool callsDisabled: root.chatMembers.length > 20 || root.externalChat
    /// Your meeting policy turned video off (Teams' isVideoAllowedByPolicy,
    /// Settings' mt.callingPolicy; TASK-0642): as Teams' chat call button
    /// (944031: _isVideoDisabled is true without it), no video call from
    /// the header: its sticky button is the audio call and the menu's Video
    /// call is off.
    readonly property bool videoPolicyOff: { const s = Backends.settings.settingsJson ? JSON.parse(Backends.settings.settingsJson) : {}; return ((s.mt || {}).callingPolicy || {}).videoAllowedByPolicy === false }
    /// The title area's width (text and badges) when it shares `avail` with
    /// tabs `tabsW` wide, as CSS flex-shrink shares the shortfall.
    // (`tabsW` is the tabs' minimum, which doesn't shrink: the title gives
    // way to it, down to 30; agy on #359.)
    function titleShare(titleW, avail, tabsW) {
        if (titleW + tabsW <= avail) return titleW
        return Math.max(30, avail - tabsW)
    }
    // Teams leaves the call control out (944031 `jn`, TASK-0613) in a
    // disabled or write-locked thread, a blocked chat, a one-on-one with a
    // bot (none of OST's bots can be called) and a group chat with only you
    // left in it.
    readonly property bool callHidden: !!chatEntry && (!!chatEntry.disabled || !!chatEntry.readOnly || !!chatEntry.messagingDisabled
        || !!chatEntry.bot || (!!chatEntry.alone && !root.isMeetingChat))
    /// Teams' tooltip on a disabled call control.
    readonly property string callsOffTip: root.externalChat ? qsTr("Calling isn't available in this chat.", "calling:kq112yv9")
        : qsTr("Calls aren't available in chats with more than %1 people").arg(20)
    // A member's name by MRI: call events name people only by MRI, and
    // Teams shows them by their roster name.
    /// The audio drop-in's state for the harness (TASK-0652): who the header
    /// shows, the popover and the Ring others to join dialog; `open` opens
    /// "roster" or "ring".
    function dropInForTest(open) {
        if (open === "roster") liveRosterPopover.open()
        else if (open === "ring") ringOthersDialog.ask()
        return { callers: joinButton.callers.map(p => p.mri), shown: joinButton.shown, hidden: joinButton.hidden,
                 visible: joinButton.visible, inCall: root.inThisCall, popover: liveRosterPopover.opened, ring: ringOthersDialog.stateForTest() }
    }
    // Leaving this chat's call (or answering another) closes its Ring
    // others to join dialog.
    onInThisCallChanged: if (!inThisCall) ringOthersDialog.close()
    function memberPresence(mri) {
        var m = root.chatMembers.find(p => (p.mri || "").toLowerCase() === String(mri || "").toLowerCase())
        return m ? (m.presence || "") : ""
    }
    function memberName(mri) {
        const m = root.chatMembers.find(p => (p.mri || "").toLowerCase() === String(mri || "").toLowerCase())
        return m ? m.name : ""
    }
    // Card types drawn natively (Teams' supported set, so far).
    /// Link previews show (Teams): Optional connected experiences on and
    /// your messaging policy allowing them.
    readonly property bool previewsShown: { const st = Backends.settings.settingsJson ? JSON.parse(Backends.settings.settingsJson) : {}; return (st.props || {}).controllerConnectedServicesEnabled !== "false" && !Backends.settings.urlPreviewsBlocked }
    readonly property var cardKinds: ["application/vnd.microsoft.card.adaptive", "application/vnd.microsoft.card.hero", "application/vnd.microsoft.card.thumbnail",
        "application/vnd.microsoft.teams.card.list", "application/vnd.microsoft.teams.card.o365connector", "application/vnd.microsoft.card.fluidEmbedCard"]
    function jumpToMessage(id) {
        rowsNow()
        const i = root.listRows.findIndex(m => m.id === id)
        if (i >= 0) list.positionViewAtIndex(i, ListView.Center)
    }
    function tonesForTest(id) { msgHost.reactionPickerNow().tonesForTest(id) }
    function customizeForTest() { msgHost.customizeReactionsNow().open() }
    function customizeSlotForTest(i) { msgHost.customizeReactionsNow().pickForTest(i) }
    function customizeToneForTest(t) { msgHost.customizeReactionsNow().setTone(t) }
    function closeCustomizeForTest() { msgHost.customizeReactionsNow().close() }
    // Test hook: the in-place editor, while one is open.
    function editBoxForTest() {
        for (let i = 0; i < list.count; i++) {
            const d = list.itemAtIndex(i)
            if (d && d.editingThis) return d.editBoxForTest()
        }
        return null
    }
    // Test hooks for channel posts: show a message's hover bar; open its
    // ··· menu (post or reply).
    function forceChannelBarForTest(id) { msgHost.forceChannelBarId = id }
    function channelMenuForTest(m, context) { openMessageMenu(m, channelPosts, false, channelPosts.width - 300, 120, context) }
    function composeForTest() { return compose }
    function hoverTitleForTest(on) { if (on) root.th.hoverCard.hoverEnter(root.chatPhotoId, title, root.chatName, root.chatPresence); else root.th.hoverCard.hoverLeave() }
    function channelPostsForTest() { return channelPosts }
    /// The control and call rows on show, oldest first (TASK-0400).
    function listForTest() { return list }
    function rowsForTest() {
        const out = []
        for (let i = list.count - 1; i >= 0; i--) {
            const it = list.itemAtIndex(i)
            if (it && it.isRow) out.push(it.rowForTest())
        }
        return out
    }
    /// Start an @mention of a bot just added here (Teams puts "@{bot}" in
    /// the compose box).
    function mentionBot(name, mri) { compose.focusEditor(); compose.insertMentionOf({ mri: mri, name: name }) }
    function closePickerForTest() { msgHost.reactionPickerNow().close() }
    function closeMessageMenuForTest() { msgHost.messageMenuNow().close() }
    function messageMenuForTest() { return msgHost.messageMenuNow() }
    function messageMenuItemsForTest(m, rightClick, context) { return msgHost.messageMenuItems(m, rightClick, context) }
    /// The bubbles of the messages in view (window coordinates) and which of
    /// them has its hover bar up, for PerfTest's hover step (TASK-0852).
    function hoverTargetsForTest() { return HoverPlace.bubblesInView(list) }
    function barsUpForTest() { return HoverPlace.barsUp(list) }
    /// A message's hover bar, while its delegate exists.
    function hoverBarForTest(id) {
        for (let i = 0; i < list.count; i++) {
            const d = list.itemAtIndex(i)
            if (d && d.modelData && d.modelData.id === id && d.hoverBarForTest) return d.hoverBarForTest()
        }
        return null
    }
    function forwardDialogForTest() { return msgHost.forwardDialogNow() }
    function reportDialogForTest() { return msgHost.reportDialogNow() }
    function escapeHtml(t) { return root.th.esc(t).replace(/\n/g, "<br>") }
    function plainText() { return input.getText(0, input.length) }
    function setPlain(t) { input.clear(); if (t) input.insert(0, root.escapeHtml(t)) }
    function attachForTest(paths) { root.pendingFiles = paths; root.checkFileConflicts(paths) }
    function openEmojiForTest() { msgHost.openEmojiFor(compose) }
    function formatForTest(a, b, tag) { input.select(a, b); root.wrapSelection(tag) }
    function openParticipantsForTest() { participants.visible = true }
    function closeParticipantsForTest() { participants.visible = false }
    function sendForTest() { root.sendCompose() }
    function chatAppsForTest() { return chatApps }
    function insertTextForTest(t) { compose.insertText(t) }
    onChatIdChanged: {
        if (focusLatestPending && focusLatestChat !== chatId) focusLatestPending = false
        root.deleteFailedIds = ({})
        safeZone.end()
        const perfT = root.perfOn ? Date.now() : 0
        compose.storageFull = false
        // A pasted file link's card and its access banner stay with the
        // chat the link was pasted in.
        if (linkedFiles.length) cloudAttach.pending = cloudAttach.pending.filter(c => !c.linked)
        if (accessKey) compose.bannerText = ""
        linkedFiles = []; accessKey = ""
        requestPreview = false
        requestBusy = false
        meetingsOpen = false
        smartReplies = null
        if (chatId && !isChannel) Backends.chat.loadSmartReplies(chatId)
        postViewRoot = ""
        channelAttendance = null
        attendanceTab = false; attendanceCall = ""
        loadWindowChat()
        qnaTabLoader.url = ""; whiteboardTabLoader.url = ""
        landing = true
        nav = TimelineNav.opened(); flashId = ""
        manageApps = false
        tabExpanded = false
        tabConversationTab = null
        openedAt = new Date()
        tab = ""; finding = false; findMark = { id: "", terms: [] }; seekId = ""; participants.visible = false
        channelPosts.heldPost = ""
        // (Teams closes a chat's Copilot when another chat opens.)
        copilotOpen = false; copilotHistoryOpen = false; copilotUnread = 0
        selecting = false; selectedIds = []
        copilotAsk = null
        editingId = ""
        // A thread view keeps its reply's draft as Teams does (its post's
        // reply chain, "{channel};messageid={post}"), roamed with it.
        // A new chat's first message still waiting for its clip stays with
        // its chat: the clip is held for it (sent there once stored, its
        // text with it), never sent from this chat's box (TASK-0953). Any
        // other clip in the box stays its chat's too, for its box there.
        if (draftChat) root.saveDraft(draftChat)
        if (draftChat && firstClip.leaving(draftChat, compose, root.quoting)) { clips.clipDone(compose); compose.videoClip = null; root.sendAfterClip = false }
        // The box's quote, delivery option and schedule are its chat's, as
        // Teams' draft keeps them: kept in its draft (back when you return,
        // and after a restart), never carried into the next chat's message
        // (0.6.0 and 0.6.1 left them in the box for it) (TASK-0978).
        if (draftChat) composeSend.keepOptions(draftChat, root.composeState())
        root.quoting = null; compose.importance = ""; compose.scheduleAt = 0; root.sendOptionsFromDraft = false
        // A channel post's composer (its subject, headline, banner, reply
        // setting) is its channel's too, kept with its draft just above,
        // a draft of its own when it has no text yet (TASK-1024): the next
        // chat's composer starts empty and closed.
        compose.resetPost(); root.posting = false
        if (draftChat) root.leaveBox(draftChat)
        // (A thread view's chatId is its thread's key already: threadRoot,
        // bound to the same root, may not have followed it yet, and taken
        // from it a pane opening another thread showed and kept the last
        // one's reply there, 0.6.0 and 0.6.1.)
        draftChat = !chatId || String(chatId).indexOf(";messageid=") >= 0 || !root.threadRoot ? chatId : root.threadChannel + ";messageid=" + root.threadRoot
        root.loadDraft()
        root.arriveBox(draftChat)
        // Back in it before then: that message back in its box.
        const heldMessage = firstClip.arriving(draftChat)
        if (heldMessage) root.restoreFirstMessage(heldMessage)
        if (root.detailsPaneOpen) root.loadDetailsShared()
        if (root.perfOn) Backends.core.perfMark("qml: Conversation's onChatIdChanged", Date.now() - perfT, 0)
    }
    // The chat's kept draft into the box, and another device's different
    // one (Teams' roamed-draft conflict) onto its banner.
    function loadDraft() {
        const kept = draftChat ? Backends.chat.draftJson(draftChat) : ""
        const d = kept ? JSON.parse(kept) : null
        if (root.sendOptionsFromDraft) {
            root.quoting = null; compose.importance = ""; compose.scheduleAt = 0
            compose.resetPost(); root.posting = false
            root.sendOptionsFromDraft = false
        }
        compose.setDraftState(d)
        root.restoreSendOptions(d)
        compose.conflictDraft = d && d.conflict ? d.conflict : null
        compose.draftConflict = !!(d && d.conflict)
        draftShown = draftKey(compose.draftState())
        postDraftText = root.isChannel ? compose.draftState().text.trim() : ""
    }
    // A channel's new post kept as a draft while its composer is closed
    // (ChannelPosts' "Continue your draft").
    property string postDraftText: ""
    // (A post composer opened or closed, its fields with it: TASK-1024.)
    onPostingChanged: {
        draftSave.restart()
        if (!root.posting && root.isChannel) postDraftText = compose.draftState().text.trim()
    }
    // A draft changed on another device (Teams' roamed drafts): the box
    // takes it if you haven't typed since it loaded.
    Connections {
        target: Backends.chat
        // A meeting's masking changed (TASK-0642): a window of its own asks
        // for its members again, through the masking (Codex).
        // (Cards bots sent back and the answers under them: BotCardActions
        // lets them go.)
        function onMaskingGenerationChanged() {
            // Suggested replies were shown as the masking was: they go (the
            // next message asks again).
            root.smartReplies = null
            // A quote waiting in the compose box: as the message shows now,
            // or gone (Codex).
            if (root.quoting) {
                const q = root.quoting.message_id
                const m = root.messages.find(x => x.id === q)
                root.quoting = m ? { message_id: m.id, sender_mri: m.sender_mri || "", sender_name: m.sender || "", preview: m.quote_text || m.text || "" } : null
            }
            // Every open recap loads again through the masking (Codex).
            for (const w of root.recapWindows) if (w && w.reloadForMasking) w.reloadForMasking()
            if (root.popout) root.loadWindowChat()
        }
        function onDraftArrived(chat) {
            if (!root.draftChat || chat !== root.draftChat) return
            if (root.draftKey(compose.draftState()) !== root.draftShown) {
                const kept = Backends.chat.draftJson(chat)
                const d = kept ? JSON.parse(kept) : null
                compose.conflictDraft = d && d.conflict ? d.conflict : null
                compose.draftConflict = !!(d && d.conflict)
                return
            }
            root.loadDraft()
            console.warn("DRAFT arrived", chat, JSON.stringify(compose.draftState().text))
        }
    }
    // The draft as this box last loaded or saved it. Only a box changed
    // since then writes the chat's draft, so another view of the same chat
    // (a call's chat pane) never puts back an older copy.
    property string draftShown: ""
    function draftKey(d) { return JSON.stringify([d.text, d.html.replace(/codeBlockEditor-[0-9a-f-]+/g, ""), d.media, d.loop]) }
    // The compose box kept as the chat's draft, formatting and all (Teams
    // keeps a draft's formatting when you switch chats and restart).
    function saveDraft(chat) {
        const backendChat = Backends.chat
        // A returned message's quote, flag and schedule as the box has them
        // now: one cleared here stays cleared (0.6.1).
        const post = root.postKept()
        backendChat.setDraftOptions(chat, JSON.stringify({ quote: root.quoting, importance: compose.importance, scheduleAt: compose.scheduleAt, post: post }))
        const d = compose.draftState()
        const key = draftKey(d)
        if (key !== draftShown) {
            backendChat.saveDraft(chat, d.text, d.html, JSON.stringify(d.media))
            draftShown = key
        }
        // A quote, flag or schedule set in the open chat is kept with its
        // draft at once, not only when you leave the chat: a quit before
        // then lost it, and a schedule lost sends at once (TASK-0997).
        if (root.quoting || compose.importance || compose.scheduleAt > 0 || post) composeSend.keepOptions(chat, root.composeState())
    }
    // The open post composer's fields, kept with its channel's draft
    // (TASK-1024), files attached or not; null when no post is being
    // written.
    function postKept() { return root.posting && compose.post ? JSON.parse(compose.postFields()) : null }
    // Keep the draft current while typing (so it survives a quit): saved
    // 400 ms after the last change, Teams' compose draft debounce.
    Timer {
        id: draftSave
        interval: 400
        onTriggered: if (root.draftChat) root.saveDraft(root.draftChat)
    }
    /// Your own notes chat: Teams drops the call and people buttons and
    /// shows only the Chat, Shared and Storyline tabs.
    property bool isSelf: false
    signal typing()
    signal react(string messageId, string key, bool on)
    // The message actions' host (menus, pickers, who reacted, edit state).
    // A 1:1 with a bot that only sends notifications takes no messages:
    // Teams' compose reads "You cannot send messages to this bot".
    property bool botQuiet: false
    readonly property string oneBot: {
        if (root.isGroup || root.isChannel || root.isSelf) return ""
        const bots = root.chatMembers.filter(m => String(m.mri || "").startsWith("28:"))
        return bots.length === 1 && root.chatMembers.length <= 2 ? bots[0].mri : ""
    }
    onOneBotChanged: { root.botQuiet = false; if (root.oneBot) root.chats.loadBotMessaging(root.chatId, root.oneBot) }
    Connections {
        target: root.chats
        function onBotMessagingKnown(chat, quiet) { if (chat === root.chatId) root.botQuiet = quiet }
    }
    MessageHost {
        id: msgHost
        messages: root.messages
        // Pinning opens the chat's details pane, where Pinned lists it
        // (Teams web 2026-12-09; not a channel or a side chat).
        onPinnedByMe: root.openDetailsOnPin()
        // (A channel's thread shown here names its channel: Share to
        // Outlook and the other message actions go there.)
        chatId: root.threadChannel || root.chatId
        isGroup: root.isGroup; isChannel: root.isChannel
        teamId: root.teamId; teamName: root.teamName; chatName: root.chatName; isSelfChat: root.isSelf
        defaultBox: compose
        onBotSettingsRequested: (bot, thread) => root.openBotSettings(bot, thread)
        onQuoteRequested: m => root.replyWithQuote(m)
        onReactRequested: (id, key, on) => root.react(id, key, on)
        onDeleteRequested: id => root.deleteMessage(id)
        onOpenChatSettings: root.openChatSettings()
        appActionsEnabled: true
        onMessageActionRequested: (app, cmd, m) => root.runMessageAction(app, cmd, m)
        canPopOut: root.isChannel && !root.pane
        stoBodyType: root.isChannel && !root.postsLayout ? "SingleMessage" : ""
        onThreadWindowRequested: m => root.openThreadWindow(m)
        canRecordClip: root.canRecordClips
        onRecordClipRequestedFor: box => clips.recordFor(box)
        onClipDropRequestedFor: box => root.dropClip(box)
        onClipRetryRequestedFor: box => root.retryClip(box)
        // Forward ▸ Multiple messages in chats (Teams'
        // enableForwardMultiselectChatPane); not in a lobby's read-only view.
        // A classic channel's posts list picks posts (its replies there
        // can't be: canForwardMultiselect is off for an L1 ChannelReply).
        multiselectContexts: root.readOnly || root.threadPane ? [] : !root.isChannel ? ["chat"] : root.postsLayout && !root.pane ? ["post"] : []
        onMultiselectRequested: (m, context) => root.startSelecting(m)
        onForwarded: if (root.selecting) root.stopSelecting()
        // Ask Copilot: the chat's Copilot pane, asked about the message; in
        // a Threads channel's thread pane, the pane's own (askCopilotHere).
        canAskCopilot: root.copilotButton > 0 || root.askCopilotHere
        onAskCopilotRequested: m => root.copilotButton > 0 ? root.askCopilot(m) : root.askCopilotElsewhere(m)
    }
    // Ask Copilot (629737 `da`): Copilot's side pane opens (or stays) on
    // this chat and gets Teams' prompt, "Search for more context and
    // explain this in more detail" (ask_copilot_handoff_prompt_a), with
    // the message as its annotation; a message of up to 3 words and 40
    // characters goes in the prompt itself (740386 `m`). It runs at once.
    property var copilotAsk: null
    /// A thread pane whose host has a Copilot pane (Teams' channel L2:
    /// openThreadsCopilot with the prompt); askCopilotElsewhere hands it on.
    property bool askCopilotHere: false
    signal askCopilotElsewhere(var message)
    function askableTextFor(m) { return msgHost.askableText(m) }
    function askCopilot(m) {
        const text = msgHost.askableText(m)
        if (!text || !copilotButton) return
        const prompt = qsTr("Search for more context and explain this in more detail")
        const brief = text.split(/\s+/).filter(w => w).length <= 3 && text.length <= 40
        copilotAsk = { id: Date.now(), promptText: brief ? prompt + " \"" + text + "\"" : prompt, text: text, chatId: root.chatId }
        if (!copilotOpen) toggleCopilot()
        console.info("COPILOT ask on message", m.id)
    }
    // Open conversation in new window: the post's thread in a window of
    // its own, one per post (opening it again brings that one forward).
    Component { id: threadWindowComponent; ThreadWindow {} }
    property var threadWindows: ({})
    function openThreadWindow(m) {
        const rootId = m.root_id || m.id
        const key = root.chatId + ";" + rootId
        const open = root.threadWindows[key]
        if (open) { open.raise(); open.requestActivate(); return open }
        const w = threadWindowComponent.createObject(null, { channelId: root.chatId, rootId: rootId, teamId: root.teamId, teamName: root.teamName, channelName: root.chatName, myName: root.myName })
        const all = Object.assign({}, root.threadWindows); all[key] = w; root.threadWindows = all
        w.agentStoreRequested.connect(id => root.openAgentStore(id, true))
        w.joinMeeting.connect((url, title) => root.joinMeetingRequested(url, title))
        w.openMeetingDetails.connect((url, start) => root.openMeetingPage(url, start))
        w.closing.connect(() => { var rest = Object.assign({}, root.threadWindows); delete rest[key]; root.threadWindows = rest; w.destroy() })
        w.show()
        return w
    }
    property alias editingId: msgHost.editingId
    property alias forceWhoId: msgHost.forceWhoId
    property alias forceWhoOverflowId: msgHost.forceWhoOverflowId
    readonly property alias quickReactions: msgHost.quickReactions
    function startEdit(m) { msgHost.startEdit(m) }
    function openEmojiFor(box) { msgHost.openEmojiFor(box) }
    function openGifsFor(box) { msgHost.openGifsFor(box) }
    function openReactionPicker(id, anchor) { msgHost.openReactionPicker(id, anchor) }
    function openMessageMenu(m, anchor, rightClick, px, py, context) { msgHost.openMessageMenu(m, anchor, rightClick, px, py, context) }
    function commonKey(id) { return msgHost.commonKey(id) }
    signal editMessage(string messageId, string text)
    signal deleteMessage(string messageId)
    // Set while the compose box edits an existing message.

    // Newest first (the list grows upward), with Teams' grouping: a message
    // joins the previous one when the same person sent it under 5 minutes
    // later. latestMine marks your newest message for the sent tick.
    // Teams' relative dates (`r6`, as a post's header: MessageHost
    // .conversationStamp): the time alone today, then "Yesterday 3:05 PM",
    // the weekday while fewer than 7 whole days have passed (TASK-0451: a
    // week ago at a later hour is still the weekday), and the date beyond.
    function daysAgo(d) { return msgHost.daysAgo(d) }
    function stamp(t) { return msgHost.conversationStamp(t) }
    function dayLabel(t) { return msgHost.dayLabel(t) }

    /// A meeting chat's "Meeting started" row (Teams' Event/Call start,
    /// module 121919 `Ga`): shown until its end comes (Teams' message list
    /// drops a start whose call's end follows it, 212529 `$t`), as
    /// "<time>  Meeting started" (OST AUDITD 1 on winpc, 2026-11-29).
    function meetingStartRow(m) {
        return root.isMeetingChat && m.kind === "call" && m.call_state === "started" && !m.call_huddle && (m.call_active || !m.call_id)
    }
    // Conversation-open timing (TASK-0457, RUST_LOG=ost_perf=debug): the
    // list's delegates made since its model last changed, and the first
    // frame after it, for the main conversation only.
    property bool perfTimed: false
    // Showing the messages kept from the last visit while they load
    // (chatBackend.messagesCached for the main conversation).
    property bool messagesStale: false
    // The open chat's messages couldn't load (issue #671): why, when they're
    // asked for again by themselves (ms; 0: not scheduled), and Retry, from
    // the chat backend that loads them (the main conversation's).
    property var loadSource: null
    readonly property string loadError: loadSource ? loadSource.messagesError : ""
    readonly property real loadRetryAt: loadSource ? loadSource.messagesRetryAt : 0
    readonly property bool loadBusy: loadSource ? !!loadSource.messagesLoading : false
    // A thread pane's replies (its "{N} replies" divider).
    readonly property int threadReplies: root.threadPane ? root.messages.filter(m => m.id !== root.threadRoot && m.kind === "message").length : 0
    readonly property bool perfOn: perfTimed && Backends.core.perfEnabled()
    property int perfDelegates: 0
    property double perfModelAt: 0
    Connections {
        target: root.perfOn ? root.Window.window : null
        function onFrameSwapped() {
            if (root.perfModelAt === 0) return
            Backends.core.perfMark("qml: first frame after model (delegates made)", Date.now() - root.perfModelAt, root.perfDelegates)
            root.perfModelAt = 0
        }
    }
    function annotate(msgs) {
        // A call's start shows for Meet now ("… started a meeting.") and,
        // until it ends, in a meeting's chat ("Meeting started"). An
        // event's or meeting's group chat shows it too ("{title} has started.").
        const cut = root.historyCut ? root.chatHistoryHidden : 0
        const out = msgs.filter(m => !(m.kind === "call" && m.call_state === "started" && !m.call_huddle && !root.backroom && !root.meetingStartRow(m)))
            .filter(m => !(cut > 0 && Date.parse(m.time) <= cut)).map(m => Object.assign({}, m))
        // What you hid stays under Teams' "Show hidden chat history" (its
        // row at the hiding time, over everything after it).
        if (cut > 0 && root.historyRow)
            out.unshift({ id: "show_chat_history", kind: "event", event: { kind: "ShowChatHistory" }, text: "", sender: "", mine: false,
                          time: new Date(cut).toISOString() })
        // Teams' retention notice (212529 `an`, TASK-0614): over the whole
        // chat once its oldest page is in (or when nothing is left), while
        // the org's retention policy has deleted older messages.
        if (root.chatRetention > 0 && !root.isChannel && !root.threadPane && !cut && (!Backends.chat.messagesHasOlder || out.length === 0))
            out.unshift({ id: "retention_deleted", kind: "event", event: { kind: "RetentionDeleted" }, text: "", sender: "", mine: false,
                          time: out.length > 0 ? out[0].time : new Date().toISOString() })
        let unreadSeen = false, lastReadPlaced = false
        for (let i = 0; i < out.length; i++) {
            const prev = i > 0 ? out[i - 1] : null, cur = out[i]
            // A day divider where the day changes (not above the very first
            // message shown), and the "Last read" line where unread begins
            // (Teams: whenever you'd read some of the chat, above the oldest
            // message loaded too).
            const day = new Date(cur.time).toDateString()
            cur.dayDivider = prev && new Date(prev.time).toDateString() !== day ? root.dayLabel(cur.time) : ""
            cur.lastRead = root.threadPane
                ? root.threadLastReadAfter > 0 && !lastReadPlaced && cur.id !== root.threadRoot && Number(cur.id) > root.threadLastReadAfter
                : cur.first_unread === true
            lastReadPlaced = lastReadPlaced || cur.lastRead
            // Unread when the chat opened, or arrived since (Teams autoplays
            // GIFs only in those; the rest show still with a play button).
            unreadSeen = unreadSeen || cur.first_unread === true
            cur.autoplay = unreadSeen || new Date(cur.time) > root.openedAt
            if (!prev) continue
            // Teams' grouping (message_group.mjs, TASK-0615); channel posts
            // each get their own card and header.
            cur.grouped = !root.isChannel && MessageGroup.joins(prev, cur)
        }
        // Whether the next message continues this one's group (Teams squares
        // the corners where grouped bubbles meet).
        for (let i = 0; i < out.length; i++) out[i].groupNext = i + 1 < out.length && out[i + 1].grouped === true
        // Teams' receipts: your newest message carries the sent tick until
        // it is read; the newest one the other person has read gets the eye.
        for (let i = out.length - 1; i >= 0; i--) {
            if (out[i].mine && out[i].kind === "message" && !out[i].send_state && !out[i].scheduled_at) { out[i].latestMine = true; break }
        }
        for (let i = out.length - 1; i >= 0; i--) {
            if (out[i].mine && out[i].kind === "message" && out[i].seen) { out[i].latestSeen = true; break }
        }
        return out.reverse()
    }
    color: root.th.surface

    TeamAppsView {
        id: chatApps
        visible: root.manageApps && !root.isChannel
        z: 5
        anchors { top: header.bottom; left: parent.left; right: parent.right; bottom: parent.bottom }
        chatId: visible ? root.chatId : ""
        onGetMoreApps: root.getMoreApps()
        Rectangle { anchors.fill: parent; z: -1; color: root.th.surface }
    }

    // Header
    Item {
        id: header
        width: parent.width; height: root.hideHeader ? 0 : root.th.headerHeight + (root.pane && root.paneTabs.length ? 47.2 : 0)
        visible: root.chatName.length > 0 && !root.tabExpanded && !root.hideHeader
        // A channel's header sits on the channel's page colour (Teams'
        // NeutralBackground2, #FAFAFA; measured on the web 2026-12-09,
        // TASK-0613), a chat's on the conversation's.
        Rectangle {
            visible: root.isChannel && !root.liveBand
            anchors.fill: parent
            color: root.th.channelPage
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: Math.max(0.67, 1 / Screen.devicePixelRatio); color: root.th.divider }
        }
        Rectangle {
            visible: root.liveBand
            anchors.fill: parent
            color: root.th.hc("#2F2F4A", "#000000")
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.th.tableBorder; color: root.th.divider }
        }
        // Where the toolbar starts (its leftmost shown item, less Teams'
        // 4 px toolbar padding): the tabs fit before it.
        readonly property real toolbarLeft: {
            let x = root.actionRight
            for (const it of [liveDuration, bandRoster, callPrimary, oneToOnePeople, joinButton, meetNow, meetingJoin, rosterCount])
                if (it && it.visible) x = Math.min(x, it.x)
            return x - 4
        }
        Item {
            visible: root.pane
            width: parent.width; height: root.th.headerHeight
            Text {
                x: root.paneTitleX; anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.PlainText
                text: root.paneTitle
                font.family: root.th.font; font.pixelSize: root.paneTitleSize; font.weight: root.paneTitleSemibold ? Font.DemiBold : Font.Bold
                color: root.th.text
            }
            Repeater {
                id: paneActRepeater
                model: root.paneActions
                HeaderAction {
                    id: paneAct
                    required property var modelData
                    required property int index
                    x: parent.width - root.paneCloseRight - 32 * (root.paneActions.length - index)
                    icon: modelData.icon
                    iconColor: root.paneActionsOn.indexOf(modelData.key) >= 0 ? root.th.brand : root.hdrStrong
                    onClicked: root.paneAction(modelData.key, paneAct)
                    ToolTip.visible: paneActHover.hovered && !!modelData.tip; ToolTip.delay: 500; ToolTip.text: modelData.tip || ""
                    HoverHandler { id: paneActHover }
                    Accessible.role: Accessible.Button
                    Accessible.name: modelData.tip || ""
                }
            }
            HeaderAction {
                x: parent.width - root.paneCloseRight; icon: "dismiss-20"; Accessible.name: qsTr("Close %1").arg(root.paneTitle.toLowerCase())
                onClicked: root.closePane()
            }
        }
        // The call chat pane's tabs (Teams' Everyone | Lobby, measured on
        // winpc 2026-11-11): a 46.5 row 8 in, a 0.67 #E0E0E0 line under it;
        // tabs padding 12 10, 14/20 #424242 (600 #242424 chosen) with a 3 px
        // brand bar 12 in from each side at the bottom; Lobby's count badge
        // 8 after it (20 tall, 12/600, pill: #4F52B2 on #E8EBFA, or #616161
        // on #F0F0F0 at 0).
        Item {
            visible: root.pane && root.paneTabs.length > 0
            y: root.th.headerHeight
            width: parent.width; height: 47.2
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: Math.max(0.67, 1 / Screen.devicePixelRatio); color: root.th.divider }
            // More tabs than fit (several private chats): the row scrolls
            // sideways (wheel or drag) and keeps the chosen tab in view.
            Flickable {
                id: paneTabsFlick
                x: 8; width: parent.width - 16; height: 46.5
                contentWidth: paneTabsRow.width; contentHeight: height
                flickableDirection: Flickable.HorizontalFlick
                boundsBehavior: Flickable.StopAtBounds
                interactive: contentWidth > width
                clip: true
                function showChosen() {
                    for (let i = 0; i < paneTabsRepeater.count; i++) {
                        const t = paneTabsRepeater.itemAt(i)
                        if (!t || !t.chosen) continue
                        if (t.x < contentX) contentX = t.x
                        else if (t.x + t.width > contentX + width) contentX = Math.min(t.x + t.width - width, Math.max(0, contentWidth - width))
                    }
                }
                Connections { target: root; function onPaneTabChanged() { Qt.callLater(paneTabsFlick.showChosen) } }
                onContentWidthChanged: Qt.callLater(showChosen)
                WheelHandler {
                    acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
                    onWheel: ev => {
                        const d = ev.angleDelta.x !== 0 ? -ev.angleDelta.x : -ev.angleDelta.y
                        paneTabsFlick.contentX = Math.max(0, Math.min(paneTabsFlick.contentWidth - paneTabsFlick.width, paneTabsFlick.contentX + d / 2))
                    }
                }
            Row {
                id: paneTabsRow
                Repeater {
                    id: paneTabsRepeater
                    model: root.paneTabs
                    Item {
                        id: ptab
                        required property var modelData
                        readonly property bool chosen: root.paneTab === modelData.key
                        width: ptRow.implicitWidth + 24; height: 46.5
                        Row {
                            id: ptRow
                            x: 12; anchors.verticalCenter: parent.verticalCenter
                            spacing: 8
                            // A private chat tab: its picture first.
                            Avatar {
                                visible: !!ptab.modelData.person
                                anchors.verticalCenter: parent.verticalCenter
                                size: 20; name: ptab.modelData.label; photoId: ptab.modelData.photoId || ""
                            }
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                textFormat: Text.PlainText
                                text: ptab.modelData.label
                                font.family: root.th.font; font.pixelSize: 14; font.weight: ptab.chosen ? Font.DemiBold : Font.Normal
                                color: ptab.chosen ? root.th.text : root.th.textStrong
                            }
                            Rectangle {
                                id: hcFill1
                                visible: ptab.modelData.badge !== undefined
                                anchors.verticalCenter: parent.verticalCenter
                                width: badgeText.implicitWidth + 12; height: 20; radius: 10
                                color: (ptab.modelData.count || 0) > 0 ? root.th.pick("#E8EBFA", "#2F2F4A", "#000000") : root.th.pick("#F0F0F0", "#2E2E2E", "#000000")
                                Text {
                                    id: badgeText
                                    anchors.centerIn: parent
                                    textFormat: Text.PlainText
                                    text: ptab.modelData.badge || ""
                                    font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold
                                    color: root.th.onFill(hcFill1, (ptab.modelData.count || 0) > 0 ? root.th.brandForeground1 : root.th.textSecondary)
                                }
                            }
                        }
                        Rectangle {
                            visible: ptab.chosen
                            anchors.bottom: parent.bottom; x: 12; width: parent.width - 24; height: 3; radius: 1.5
                            color: root.th.brand
                        }
                        HoverHandler { id: ptH; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.paneTabPicked(ptab.modelData.key) }
                        ToolTip.visible: ptH.hovered && !!ptab.modelData.tip; ToolTip.delay: 500; ToolTip.text: ptab.modelData.tip || ""
                        Accessible.role: Accessible.PageTab
                        Accessible.name: ptab.modelData.label + (ptab.modelData.badge ? " " + ptab.modelData.badge : "")
                        Accessible.selected: ptab.chosen
                    }
                }
            }
            }
        }
        Item {
        visible: !root.pane
        anchors.fill: parent
        Avatar {
            id: headerAvatar
            visible: !root.isChannel
            x: 20; anchors.verticalCenter: parent.verticalCenter; size: 32
            // Teams' header starts with the picture (Ctrl+F6 lands there;
            // Enter opens a person's card).
            Keys.onReturnPressed: if (headerAvatar.opensProfile) Backends.core.requestProfile(headerAvatar.photoId, headerAvatar.knownName, headerAvatar.presence)
            name: root.chatName; presence: root.chatPresence
            // A group chat: Teams' merged picture of its members (32 px).
            photoId: root.chatPhotoId || (root.isGroup && !root.isMeetingChat && root.chatId.indexOf("19:") === 0 ? "chat:" + root.chatId : "")
            opensProfile: !root.isGroup
            group: root.isGroup && !root.chatPhotoId
            // Teams: the calendar glyph filling a 32 px #C5CBFA circle.
            meeting: root.isMeetingChat
            meetingGlyph: 32
            meetingIcon: root.backroom ? "calendar-lock-20" : "meeting-chat-20"
            // A group chat's picture changes from here (Teams: a camera on
            // a dimmed picture on hover, "Change profile picture"; Teams
            // web 2026-12-09, TASK-0611).
            readonly property bool canChangePicture: root.isGroup && !root.isMeetingChat && !root.isChannel && root.chatId.indexOf("19:") === 0 && !root.personal
            Rectangle {
                visible: parent.canChangePicture && picHover.hovered
                anchors.fill: parent; radius: width / 2
                color: "#66000000"
                FluentIcon { anchors.centerIn: parent; name: "camera-20-filled"; size: 16; color: "white" }
            }
            HoverHandler { id: picHover; enabled: parent.canChangePicture; cursorShape: Qt.PointingHandCursor }
            TapHandler { enabled: parent.canChangePicture; onTapped: groupPictureDialog.start(root.chatId, root.chatName) }
            ToolTip.visible: canChangePicture && picHover.hovered; ToolTip.delay: 500; ToolTip.text: qsTr("Change profile picture")
            // (An F6 stop: named and given a role, TASK-1109.)
            Accessible.role: opensProfile || canChangePicture ? Accessible.Button : Accessible.Graphic
            Accessible.name: qsTr("Profile picture of %1.").arg(root.chatName)
        }
        GroupPictureDialog {
            id: groupPictureDialog
            th: root.th
            app: root.app
            chats: root.chats
            onToast: data => root.toastRequested(data)
        }
        Avatar {
            id: channelAvatar
            visible: root.isChannel
            x: 20; anchors.verticalCenter: parent.verticalCenter
            size: 32; square: true; squareRadius: 2
            name: root.teamName
            initialsText: root.teamName.split(/\s+/).filter(w => w).slice(0, 2).map(w => w[0]).join("").toUpperCase()
            photoId: root.teamId ? "team:" + root.teamId : ""
            Accessible.role: Accessible.Graphic
            Accessible.name: qsTr("Profile picture of %1.").arg(root.teamName)
        }
        // The keyboard ring on the header's picture (2 px, outside it).
        Rectangle {
            readonly property Item on: headerAvatar.activeFocus ? headerAvatar : channelAvatar.activeFocus ? channelAvatar : null
            visible: !!on
            x: 20 - 4; anchors.verticalCenter: parent.verticalCenter
            width: 40; height: 40; radius: on === channelAvatar ? 4 : 20
            color: "transparent"; border.width: 2; border.color: root.th.text
        }
        // Title, tabs and actions at Teams desktop's measured positions.
        Text {
            id: title
            // 12 after the 32 px picture (Teams desktop 26304, TASK-0702).
            x: root.isChannel ? 61 : 64
            // Below 640 Teams sets the title 14/700 (line 20) at 10, the
            // tab dropdown under it.
            y: root.narrowTitle ? 10 : root.titleMail ? 9 : (parent.height - height) / 2
            height: root.narrowTitle ? 20 : implicitHeight
            lineHeight: root.narrowTitle ? 20 : 1; lineHeightMode: root.narrowTitle ? Text.FixedHeight : Text.ProportionalHeight
            // Teams' title is as wide as its text (565846 `forceFitContent`:
            // min-width fit-content) and the tabs take what's left, the rest
            // under "+N" (testpc1, 2026-12-09: a 711 px header kept "OST
            // Test 2" whole beside five tabs). Only when even the open tab,
            // "+N" and Add a tab don't fit beside it does it give way, as
            // flex shrinks both (at least 30 px). TASK-0613.
            // Narrow: Teams' title (and the tab dropdown under it) ends where
            // the toolbar starts (measured: 220.2 px at a 452 px header).
            readonly property real accessoriesW: (externalBadge.visible ? externalBadge.width + 5 : 0) + (renameButton.visible ? renameButton.width + 4 : 0) + (recurringIcon.visible ? 4 + 20 + 3 : 0)
            width: Math.max(0, Math.min(implicitWidth, root.narrowTitle ? root.narrowTitleEnd - x
                : root.isChannel ? parent.width * 0.35
                : root.titleShare(implicitWidth + accessoriesW, header.toolbarLeft - x - 2, tabs.visible ? tabsFit.minimum : 0) - accessoriesW))
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: root.chatName
            font.family: root.th.font; font.pixelSize: root.narrowTitle ? 14 : root.th.title; font.weight: Font.Bold
            color: root.hdrText
            // A 1:1 chat's title opens the person's card on hover, as their
            // picture does (Teams).
            HoverHandler {
                enabled: !root.isGroup && !root.isChannel && (root.chatPhotoId || "").indexOf("8:orgid:") === 0
                onHoveredChanged: if (root.th.hoverCard) { if (hovered) root.th.hoverCard.hoverEnter(root.chatPhotoId, title, root.chatName, root.chatPresence); else root.th.hoverCard.hoverLeave() }
            }
            // A channel's title opens Teams' channel card (TASK-0613).
            HoverHandler {
                enabled: root.isChannel && !root.pane
                onHoveredChanged: { const c = channelCard.get(); if (hovered) c.hoverEnter(title); else c.hoverLeave() }
            }
        }
        // Someone on Teams free: Teams' External badge 5 after the title
        // (measured on testpc2, 2026-11-27).
        // Teams free: a work user's address under their name (12/16,
        // NeutralForeground2), no badge.
        Text {
            visible: !!root.titleMail
            x: title.x; y: title.y + title.height
            width: title.width + 120; elide: Text.ElideRight
            textFormat: Text.PlainText
            text: root.titleMail
            font.family: root.th.font; font.pixelSize: root.th.small
            color: root.th.textSecondary
        }
        // Teams free's chat request: only the picture and the name in the
        // header (testpc2, 2026-11-28); its tabs and actions wait for an
        // answer.
        Rectangle {
            visible: root.personal && root.chatRequest
            z: 50
            x: title.x + title.width + 2; width: parent.width - x; height: parent.height - 1
            color: root.th.surface
            MouseArea { anchors.fill: parent; hoverEnabled: true; acceptedButtons: Qt.AllButtons }
        }
        // A recurring meeting's chat: Teams' ArrowRepeatAll after the title
        // (chat-app `cph-recurring-icon`: 20 px NeutralForeground3, 4
        // before and 3 after; white while the meeting is live; TASK-0613).
        FluentIcon {
            id: recurringIcon
            visible: root.isMeetingChat && !!root.meeting && root.meeting.meeting_type === "Recurring" && !root.narrowTitle && !root.pane
            x: title.x + title.width + 4; anchors.verticalCenter: title.verticalCenter
            name: "arrow-repeat-all-20"; size: 20
            color: root.liveBand ? "#FFFFFF" : root.th.textSecondary
            Accessible.ignored: true
        }
        ExternalBadge {
            id: externalBadge
            visible: root.externalOneOnOne && !root.personal
            x: title.x + title.width + 5; anchors.verticalCenter: title.verticalCenter
        }
        // Name group chat (chat-title-name-group-chat): group chats only,
        // 4 after the title.
        Rectangle {
            id: renameButton
            visible: root.isGroup && !root.isChannel && !root.pane && !root.isMeetingChat
            x: title.x + title.width + 4; anchors.verticalCenter: parent.verticalCenter
            width: 21.3; height: 21.3; radius: 4
            color: renameHover.hovered ? root.th.hover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: renamePopup.opened || renameHover.hovered ? "edit-16-filled" : "edit-16"; size: 16; color: root.th.onFill(renameButton, root.th.textStrong) }
            HoverHandler { id: renameHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: renamePopup.open() }
            ToolTip {
                visible: renameHover.hovered; delay: 500
                y: parent.height + 4; padding: 8
                background: FluentSurface { depth: 16; radius: 4 }
                contentItem: Text { text: qsTr("Name group chat"); font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text }
            }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Name group chat")
            // The rename popover (Teams: below the title, 40rem, "Group
            // name", Cancel / Save, Teams' two validation messages).
            Popup {
                id: renamePopup
                // (No meeting's people: a group chat's name; what is typed in it stays when a
                // meeting's masking tightens. TASK-0642.)
                property bool keepOnMasking: true
                x: -title.width - 4; y: parent.height + 9
                width: 400; padding: 0
                height: 16 + 20 + 4 + 32 + (renameError.visible ? 4 + 16 : 0) + 16 + 32 + 16
                focus: true
                background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
                onOpened: { nameField.text = renamePopup.failedText || root.chatName; openedText = nameField.text; nameField.selectAll(); nameField.forceActiveFocus() }
                // A rename that wasn't saved (throttled, no network): the box
                // opens again with the name typed, saying why; the header
                // shows the old name again (ChatBackend, TASK-1013).
                // A box open again with another name being typed keeps it,
                // and says which name didn't go (`named`). Only the window
                // whose box sent the rename, showing that chat, answers
                // (a pop-out shows another; Codex on #908).
                property string sentFor: ""
                function send() { sentFor = root.chatId; Backends.chat.renameChat(nameField.text); close() }
                property string failedText: ""
                property string failedWhy: ""
                property string openedText: ""
                onClosed: { failedText = ""; failedWhy = "" }
                Connections {
                    target: Backends.chat
                    function onRenameFailed(chat, typed, why, named) {
                        if (chat !== root.chatId || renamePopup.sentFor !== chat) return
                        if (renamePopup.opened && nameField.text !== renamePopup.openedText) {
                            renamePopup.failedWhy = named
                            return
                        }
                        renamePopup.failedText = typed
                        renamePopup.failedWhy = why
                        if (renamePopup.opened) { nameField.text = typed; renamePopup.openedText = typed }
                        else renamePopup.open()
                    }
                }
                readonly property string error: nameField.text.length > 250 ? qsTr("Your group name can't be longer than %1 characters.").arg(250)
                    : nameField.text.indexOf(":") >= 0 ? qsTr("'%1' is not a valid character in group names.").arg(":") : ""
                Text { x: 16; y: 16; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Group name"); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                Rectangle {
                    x: 16; y: 40; width: parent.width - 32; height: 32; radius: 4
                    color: root.th.surface
                    border.color: nameField.activeFocus ? root.th.brand : root.th.stroke; border.width: 0.67
                    Rectangle { anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: nameField.activeFocus ? 2 : root.th.tableBorder; color: nameField.activeFocus ? root.th.brand : root.th.textSecondary }
                    TextInput {
                        id: nameField
                        x: 12; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter
                        font.family: root.th.font; font.pixelSize: 14; color: root.th.text; clip: true
                        Text { visible: !nameField.text; text: qsTr("Type a group name"); font: nameField.font; color: root.th.textSecondary }
                        Keys.onReturnPressed: if (!renamePopup.error && nameField.text.trim()) renamePopup.send()
                        Accessible.role: Accessible.EditableText
                        Accessible.name: qsTr("Group name")
                    }
                }
                Text { id: renameError; visible: !!(renamePopup.error || renamePopup.failedWhy); x: 16; y: 76; width: parent.width - 32; elide: Text.ElideRight; textFormat: Text.PlainText; text: renamePopup.error || renamePopup.failedWhy; font.family: root.th.font; font.pixelSize: 12; color: root.th.redForeground1 }
                Row {
                    anchors.right: parent.right; anchors.rightMargin: 16
                    y: parent.height - 16 - 32
                    spacing: 8
                    Rectangle {
                        id: hcFill2
                        width: 96; height: 32; radius: 4
                        color: rcHover.hovered ? root.th.menuHover : root.th.surface; border.color: root.th.stroke
                        Text { anchors.centerIn: parent; text: qsTr("Cancel"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill2, root.th.text) }
                        HoverHandler { id: rcHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: renamePopup.close() }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Cancel")
                    }
                    Rectangle {
                        id: hcFill3
                        readonly property bool can: !renamePopup.error && nameField.text.trim().length > 0
                        width: 96; height: 32; radius: 4
                        color: !can ? root.th.bgDisabled : rsHover.hovered ? root.th.brandHover : root.th.brandFill
                        Text { anchors.centerIn: parent; text: qsTr("Save"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill3, parent.can ? "white" : root.th.disabledStrong) }
                        HoverHandler { id: rsHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { enabled: parent.can; onTapped: renamePopup.send() }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Save")
                    }
                }
            }
        }
        // Which tabs fit before the toolbar (Teams' Fluent overflow): all of
        // them, or as many as fit from the left with the selected one kept
        // and "+N" after them (10 px kept free, as Fluent's overflow does).
        FontMetrics { id: tabFont; font.family: root.th.font; font.pixelSize: root.th.base }
        FontMetrics { id: tabFontSel; font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold }
        QtObject {
          id: tabsFit
          /// The least the tabs take: the open tab, "+N" and Add a tab.
          readonly property real minimum: {
            const names = root.tabNames
            const selIdx = Math.max(0, names.indexOf(root.tab))
            const maxW = root.width >= 768 ? 150 : 70
            return names.length === 0 ? 0 : Math.min(maxW, tabFontSel.advanceWidth(root.tabLabel(selIdx)) + 16) + (names.length > 1 ? tabFont.advanceWidth("+" + names.length) + 4 : 0) + 10 + (root.canAddTab ? 32 : 0)
          }
          readonly property var shown: {
            const names = root.tabNames
            const selIdx = Math.max(0, names.indexOf(root.tab))
            const maxW = root.width >= 768 ? 150 : 70
            const w = names.map((n, i) => Math.min(maxW, tabFontSel.advanceWidth(root.tabLabel(i)) + 16 + 20 * (i === selIdx && !!root.channelTabs.find(t => t.name === n && t.menu.length > 0))))
            // The "+" (Add a tab, 32 wide) follows the tabs and "+N".
            const avail = (root.isChannel ? header.width - 160 : root.pane ? header.width - 48 : header.toolbarLeft) - tabs.x - 2 - 10 - (root.canAddTab ? 32 : 0)
            if (w.reduce((a, b) => a + b, 0) <= avail) return names.map((n, i) => i)
            const plus = tabFont.advanceWidth("+" + names.length) + 4
            let budget = avail - plus - w[selIdx]
            const shown = [selIdx]
            for (let i = 0; i < names.length; i++) {
                if (i === selIdx) continue
                if (w[i] > budget) break
                budget -= w[i]; shown.push(i)
            }
            return shown.sort((a, b) => a - b)
          }
          readonly property var hidden: root.tabNames.map((n, i) => i).filter(i => shown.indexOf(i) < 0)
        }
        Row {
            id: tabs
            // (A chat with someone on Teams free has no tabs in Teams.)
            visible: !root.narrowTitle && (!root.popout || root.windowTabs) && !root.externalOneOnOne && !(root.personal && root.chatRequest)
            x: (renameButton.visible ? renameButton.x + renameButton.width : externalBadge.visible ? externalBadge.x + externalBadge.width : recurringIcon.visible ? recurringIcon.x + recurringIcon.width + 3 : title.x + title.width) + 2
            y: 2; height: 56
            Repeater {
                id: tabRepeater
                model: root.tabNames
                delegate: Item {
                    id: tabItem
                    required property string modelData
                    required property int index
                    // Dragging: the picked-up tab's slot is empty; the
                    // others slide aside.
                    opacity: root.tabDragFrom === index ? 0 : 1
                    transform: Translate {
                        x: root.tabShift(tabItem.index)
                        Behavior on x { enabled: root.tabDragAnimate; NumberAnimation { duration: 250; easing.type: Easing.OutCubic } }
                    }
                    DragHandler {
                        target: null
                        enabled: root.isChannel && root.tabIsDraggable(tabItem.index)
                        onActiveChanged: active ? root.tabDragStart(tabItem.index, centroid.pressPosition) : root.tabDragEnd()
                        onTranslationChanged: if (active) root.tabDragMove(tabItem.index, translation)
                    }
                    readonly property bool sel: root.tab === modelData || (index === 0 && root.tab === "")
                    // Teams: the selected tab shows a chevron when it has a
                    // menu; any tab with a right-click menu opens it there.
                    readonly property var channelTab: root.channelTabs.find(t => t.name === modelData) || null
                    readonly property bool menuable: sel && !!channelTab && channelTab.menu.length > 0
                    // 8 px each side of the label (Teams desktop 26304: 6
                    // padding and a 2 px inner margin; TASK-0702); at most 15rem wide
                    // (7rem when the app is under 768 wide; Teams'
                    // enableResponsiveFwDeprecation, TASK-0613), the label
                    // cut with an ellipsis.
                    readonly property real maxW: root.width >= 768 ? 150 : 70
                    // Fluent's tab keeps its semibold label's width whether
                    // selected or not (a hidden semibold copy reserves it),
                    // the label centred in it (Teams desktop 26334, measured:
                    // "Shared" 42.92 regular in 44.02; TASK-0702).
                    readonly property real labelW: Math.min(reservedText.implicitWidth, maxW - 16 - (menuable ? 20 : 0))
                    width: Math.min(maxW, labelW + 16 + (menuable ? 20 : 0)); height: parent.height
                    // Tabs that don't fit go under "+N".
                    visible: tabsFit.shown.indexOf(index) >= 0
                    Text {
                        id: reservedText
                        visible: false
                        textFormat: Text.PlainText
                        text: tabText.text
                        font.family: tabText.font.family; font.pixelSize: tabText.font.pixelSize; font.weight: Font.DemiBold
                    }
                    Text {
                        id: tabText
                        x: 8 + Math.max(0, (tabItem.labelW - width) / 2); anchors.verticalCenter: parent.verticalCenter
                        width: Math.min(implicitWidth, tabItem.labelW)
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: root.tabLabel(tabItem.index)
                        font.family: root.th.font; font.pixelSize: root.th.base
                        font.weight: tabItem.sel ? Font.DemiBold : Font.Normal
                        color: tabItem.sel ? root.hdrText : root.liveBand ? root.hdrSoft : root.th.textStrong
                    }
                    FluentIcon {
                        visible: tabItem.menuable
                        x: tabText.x + tabText.width + 4; anchors.verticalCenter: parent.verticalCenter
                        name: "chevron-down-12"; size: 12; color: root.hdrText
                    }
                    // Selected: a 3 px brand pill under the label, at the
                    // bottom (Teams desktop 26304: as wide as the label).
                    Rectangle {
                        visible: tabItem.sel
                        x: 8; width: tabItem.labelW + (tabItem.menuable ? 20 : 0); height: 3; radius: 1.5
                        anchors.bottom: parent.bottom
                        // CompoundBrandStroke: #5B5FC7, Dark #7579EB (Teams
                        // desktop 26334), High contrast #1AEBFF.
                        color: root.liveBand ? root.th.hc("#FFFFFF", "#000000") : root.th.pick("#5B5FC7", "#7579EB", "#1AEBFF")
                    }
                    // qmllint disable unqualified
                    HoverHandler { cursorShape: Qt.PointingHandCursor; onHoveredChanged: if (hovered && tabItem.channelTab) root.warmWeb() }
                    // qmllint enable unqualified
                    TapHandler {
                        // (A touch has no hover: the press, before the tap.)
                        // qmllint disable unqualified
                        onPressedChanged: if (pressed && tabItem.channelTab) root.warmWeb()
                        // qmllint enable unqualified
                        onTapped: {
                            const t = tabItem.channelTab
                            // Teams opens website tabs in the browser; they never become the selected tab.
                            if (t && t.opens_in_browser) { if (t.website_url) Backends.core.openExternal(t.website_url); return }
                            if (tabItem.menuable) { tabMenu.show(t, t.menu, tabItem, 0, tabItem.height); return }
                            root.manageApps = false; root.tab = tabItem.index === 0 ? "" : tabItem.modelData
                        }
                    }
                    // A website tab's tooltip: its address and the open-in-new-window icon.
                    HoverHandler { id: tabHover }
                    ToolTip {
                        visible: tabHover.hovered && !!tabItem.channelTab && tabItem.channelTab.opens_in_browser && !!tabItem.channelTab.website_url
                        delay: 500
                        y: tabItem.height + 4
                        padding: 8
                        background: FluentSurface { depth: 16; radius: 4 }
                        contentItem: Row {
                            spacing: 4
                            Text { textFormat: Text.PlainText; text: tabItem.channelTab ? tabItem.channelTab.website_url : ""; font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text; anchors.verticalCenter: parent.verticalCenter }
                            FluentIcon { name: "window-new-20"; size: 16; color: root.th.textStrong; anchors.verticalCenter: parent.verticalCenter }
                        }
                    }
                    TapHandler {
                        acceptedButtons: Qt.RightButton
                        enabled: !!tabItem.channelTab && tabItem.channelTab.context_menu.length > 0
                        onTapped: (ev) => tabMenu.show(tabItem.channelTab, tabItem.channelTab.context_menu, tabItem, ev.position.x, ev.position.y)
                    }
                    Accessible.role: Accessible.PageTab
                    Accessible.name: tabText.text
                    Accessible.selected: sel
                }
            }
            // The dragged tab's card (above).
            FluentSurface {
                id: tabDragCard
                visible: root.tabDragFrom >= 0
                parent: header
                z: 1000
                x: tabs.x + root.tabDragX; y: tabs.y + root.tabDragY
                width: Math.min(150, tabDragText.implicitWidth + 20); height: 48
                depth: 8; radius: 4; color: root.th.surface
                Text {
                    id: tabDragText
                    x: 10; width: parent.width - 20; anchors.verticalCenter: parent.verticalCenter
                    textFormat: Text.PlainText
                    text: root.tabDragFrom >= 0 ? root.tabLabel(root.tabDragFrom) : ""
                    elide: Text.ElideRight
                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                    color: root.th.text
                }
                FluentIcon {
                    visible: !root.tabDragCanDrop
                    x: root.tabDragPress.x + 10; y: root.tabDragPress.y + 22
                    name: "prohibited-12"; size: 12; color: root.th.text
                }
            }
            // "+N" (tab-overflow-button, measured): 14 px #616161, padding
            // 0 2, 60.3 tall; its menu lists the tabs that didn't fit.
            Item {
                id: tabOverflow
                visible: tabsFit.hidden.length > 0
                y: -2; width: plusText.implicitWidth + 4; height: 60.3
                Text { id: plusText; x: 2; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: "+" + tabsFit.hidden.length; font.family: root.th.font; font.pixelSize: root.th.base; color: plusHover.hovered ? root.hdrText : root.hdrSoft }
                HoverHandler { id: plusHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: tabOverflowMenu.open() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("%1 more tabs.").arg(tabsFit.hidden.length)
                // A tab with a menu has it beside its row (Teams'
                // tab-item-with-submenu: the name, then a chevron).
                function ownTab(i) { return root.channelTabs.find(t => t.name === root.tabNames[i]) || null }
                MenuPopup {
                    id: tabOverflowMenu
                    x: 5; y: parent.height + 5
                    items: tabsFit.hidden.map(i => {
                        var t = tabOverflow.ownTab(i)
                        var m = t && t.context_menu.length ? t.context_menu.map(e => e.key === "divider" ? { separator: true } : { label: e.label, icon: tabMenu.icons[e.key] || "", enabled: e.enabled }) : null
                        return m ? { label: root.tabLabel(i), submenu: m } : { label: root.tabLabel(i) }
                    })
                    onPicked: k => root.openTabAt(tabsFit.hidden[k])
                    onSubPicked: (k, s) => { const t = tabOverflow.ownTab(tabsFit.hidden[k]); if (t) root.tabAction(t.context_menu[s].key, t) }
                }
            }
            // "+" (add-tab-button, Teams' Add a tab, measured on winpc
            // 2026-11-16): 32 x 60.3 after the tabs and "+N", padding 5,
            // the 20 px AddSquare in #424242; hovered (or its menu open)
            // the filled glyph in brand. A chat (or meeting chat) opens the
            // Add a tab picker; a channel a menu first.
            Item {
                id: addTabButton
                visible: root.canAddTab
                y: -2; width: 32; height: 60.3
                readonly property bool lit: addTabHover.hovered || addTabMenu.opened
                FluentIcon {
                    anchors.centerIn: parent
                    name: addTabButton.lit ? "add-square-20-filled" : "add-square-20"; size: 20
                    color: addTabButton.lit && !root.liveBand ? root.th.brand : root.hdrStrong
                }
                HoverHandler { id: addTabHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.addTab() }
                ToolTip.visible: addTabHover.hovered && !addTabMenu.opened
                ToolTip.delay: 500
                ToolTip.text: qsTr("Add a tab")
                Accessible.role: Accessible.PageTab
                Accessible.name: qsTr("Add a tab")
                // A channel's Add a tab menu (add-tab-menu-item-*): New page,
                // Existing page, New list, Existing list, Apps; 1 below the
                // button, 128.7 wide.
                MenuPopup {
                    id: addTabMenu
                    x: 0; y: parent.height + 1
                    items: [
                        { label: qsTr("New page"), icon: "loop-page-20" },
                        { label: qsTr("Existing page"), icon: "link-20" },
                        { label: qsTr("New list"), icon: "lists-new-20" },
                        { label: qsTr("Existing list"), icon: "table-link-20" },
                        { label: qsTr("Apps"), icon: "apps-20" }
                    ]
                    onPicked: i => root.addTabChoice(["newPage", "existingPage", "newList", "existingList", "apps"][i])
                }
            }
        }
        // Below 640: the tabs as a dropdown under the title (Teams'
        // tab-overflow-button, module 454179): the open tab's name, 12 px
        // #424242 (brand while open), and a 12 px chevron 4 after it. Its
        // menu (max 300 tall in Teams, which scrolls) has Teams' order:
        // a channel's Add a tab choices (New page, Existing page, New list,
        // Existing list, Apps) and a divider; the fixed tabs; a divider
        // (only without those choices); the tabs you can move, each with
        // its menu beside it (a split item); and, without the choices, "Add
        // a tab". The open tab is checked (Fluent's check column).
        Item {
            id: tabDropdown
            visible: root.narrowTitle && !root.pane && !root.popout && root.narrowTitleEnd - title.x >= ddRow.implicitWidth
            x: title.x; y: 28; width: ddRow.implicitWidth; height: 17.3
            Row {
                id: ddRow
                anchors.verticalCenter: parent.verticalCenter; spacing: 4
                Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: root.tab === "" ? root.tabLabel(0) : root.tabLabelOf(root.tab); font.family: root.th.font; font.pixelSize: 12; color: tabDropdownMenu.opened ? root.th.brand : root.th.textStrong }
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 12; color: tabDropdownMenu.opened ? root.th.brand : root.th.textStrong }
            }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: tabDropdownMenu.open() }
            Accessible.role: Accessible.Button
            Accessible.name: root.tab === "" ? root.tabLabel(0) : root.tabLabelOf(root.tab)
            function ownTab(i) { return root.channelTabs.find(t => t.name === root.tabNames[i]) || null }
            readonly property var entries: {
                const sel = root.tab === "" ? 0 : root.tabNames.indexOf(root.tab)
                const fixed = [], movable = []
                for (let i = 0; i < root.tabNames.length; i++) {
                    const t = tabDropdown.ownTab(i)
                    const draggable = root.isChannel ? root.tabIsDraggable(i) : !!t && t.draggable !== false
                    // The open tab's own menu, else a movable tab's
                    // right-click menu (Teams web: Shared, a fixed tab, has
                    // none in the dropdown).
                    const m = !t ? [] : i === sel && t.menu && t.menu.length ? t.menu : draggable ? (t.context_menu || []) : []
                    const e = { kind: "tab", index: i, tab: t, menu: m, item: { label: root.tabLabel(i), checked: i === sel } }
                    if (m.length) {
                        e.item.split = true
                        e.item.splitLabel = qsTr("More menu")
                        e.item.submenu = m.map(x => x.key === "divider" ? { separator: true } : { label: x.label, icon: tabMenu.icons[x.key] || "", enabled: x.enabled })
                    }
                    (draggable ? movable : fixed).push(e)
                }
                const out = []
                const choices = root.canAddTab && root.isChannel
                if (choices) {
                    out.push({ kind: "add", key: "newPage", item: { label: qsTr("New page"), icon: "loop-page-20" } },
                             { kind: "add", key: "existingPage", item: { label: qsTr("Existing page"), icon: "link-20" } },
                             { kind: "add", key: "newList", item: { label: qsTr("New list"), icon: "lists-new-20" } },
                             { kind: "add", key: "existingList", item: { label: qsTr("Existing list"), icon: "table-link-20" } },
                             { kind: "add", key: "apps", item: { label: qsTr("Apps"), icon: "apps-20" } },
                             { kind: "sep", item: { separator: true } })
                }
                out.push(...fixed)
                if (fixed.length && (movable.length || root.canAddTab) && !choices) out.push({ kind: "sep", item: { separator: true } })
                out.push(...movable)
                if (root.canAddTab && !choices) out.push({ kind: "add", key: "addTab", item: { label: qsTr("Add a tab"), icon: "add-20" } })
                return out
            }
            MenuPopup {
                id: tabDropdownMenu
                y: parent.height + 1
                checkColumn: true
                submenuMinWidth: 0
                items: tabDropdown.entries.map(e => e.item)
                onPicked: k => {
                    const e = tabDropdown.entries[k]
                    if (e.kind === "tab") root.openTabAt(e.index)
                    else if (e.kind === "add" && e.key !== "addTab") root.addTabChoice(e.key)
                    else if (e.key === "addTab") root.addTab()
                }
                onSubPicked: (k, j) => {
                    const e = tabDropdown.entries[k]
                    if (e.tab && e.menu[j]) root.tabAction(e.menu[j].key, e.tab)
                }
            }
        }
        component HeaderAction: Rectangle {
            id: ha
            property alias icon: haIcon.name
            property int iconSize: 20
            /// Shown greyed with this tooltip instead of acting (Teams'
            /// disabled call button in a chat with someone on Teams free).
            property bool off: false
            property string offTip: ""
            signal clicked()
            width: 32; height: 32; radius: root.th.radius
            anchors.verticalCenter: parent.verticalCenter
            color: haHover.hovered && !root.liveBand && !ha.off ? root.th.hover : "transparent"
            HoverHandler { id: haHover; cursorShape: ha.off ? Qt.ArrowCursor : Qt.PointingHandCursor }
            TapHandler { enabled: !ha.off; onTapped: ha.clicked() }
            property color iconColor: root.hdrStrong
            FluentIcon { id: haIcon; anchors.centerIn: parent; size: ha.iconSize; color: root.th.onFill(ha, ha.off ? root.th.disabled : ha.iconColor) }
            ToolTip {
                visible: haHover.hovered && ha.off && !!ha.offTip; delay: 500
                y: parent.height + 4; padding: 8
                background: FluentSurface { depth: 16; radius: 4 }
                contentItem: Text { textFormat: Text.PlainText; text: ha.offTip; font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text }
            }
            Accessible.role: Accessible.Button
            Accessible.description: ha.off ? ha.offTip : ""
        }
        // 1:1: Teams' sticky call button (default-chat-call-audio-button /
        // -video-button, 24 x 31.3): the last choice placed from here, audio
        // by default; its chevron (24 x 31.3, "More call options") has Video
        // call and Audio call with their shortcuts, in a 171.8-wide menu
        // ending 4.6 left of the chevron's right edge.
        HeaderAction {
            id: callPrimary
            visible: !root.isSelf && !root.isChannel && !root.isGroup && !root.callHidden
            x: oneToOnePeople.x - 48; width: 24; height: 31.3
            readonly property bool video: Backends.call.headerCallVideo && !root.videoPolicyOff
            icon: callPrimary.video ? "video-20" : "call-20"
            off: root.callsDisabled; offTip: root.callsOffTip
            onClicked: callPrimary.video ? root.videoCall() : root.call()
            Accessible.name: off ? offTip : callPrimary.video ? qsTr("Video call") : qsTr("Audio call")
        }
        HeaderAction {
            visible: callPrimary.visible
            x: oneToOnePeople.x - 24; width: 24; height: 31.3
            icon: "chevron-down-16"; iconSize: 16
            off: root.callsDisabled; offTip: root.callsOffTip
            Accessible.name: qsTr("More call options")
            onClicked: callMenu.open()
            MenuPopup {
                id: callMenu
                x: parent.width - 4.6 - width; y: parent.height + 4.9
                items: [{ label: qsTr("Video call"), icon: "video-20", keys: "Alt+Shift+V", enabled: !root.videoPolicyOff }, { label: qsTr("Audio call"), icon: "call-20", keys: "Alt+Shift+A" }]
                onPicked: i => i === 0 ? root.videoCall() : root.call()
            }
        }
        HeaderAction {
            id: oneToOnePeople
            // Teams' channel header has no people button; nor has a chat's
            // while Find or its details pane is open (Teams 26304, measured
            // 2026-12-11).
            visible: !root.isSelf && !root.isGroup && !root.isChannel && !root.finding && !root.detailsPaneOpen
            // (Hidden, the call buttons close up to the context buttons: Teams'
            // Audio call 64 before Find.)
            x: root.isChannel ? parent.width - 151 : root.actionRight - (visible ? 28 : 0); width: 28
            icon: "people-add-20"
            Accessible.name: root.isChannel ? qsTr("View participants") : qsTr("Start a group chat")
            onClicked: participants.visible = !participants.visible
        }
        // Group chats' call control (Teams 944031 `Ln`): Meet now (a huddle;
        // the video icon and its text from 834 wide, 101.8 x 32) and its
        // chevron (28 x 36) with Audio call; Join while the chat has a call.
        // Above 20 members both are disabled with Teams' tooltip.
        // While the chat has a call (Teams' audio drop-in pill, measured on
        // winpc): a 1 px gradient frame (262.6 deg: #3EB0F0 19.9 %, #AB9EFF
        // 43.1 %, #2200FF 67.8 %, #AD00FF), radius 6, 34 tall, holding the
        // live roster button ("View participants": the brand sound-wave 20
        // at 6, then 24 px avatars at 32, padding 4 6), a 0.67 px
        // NeutralStroke1 divider and Join (14 semibold, padding 6 10); in
        // the call, only the roster.
        Rectangle {
            id: joinButton
            visible: root.isGroup && !root.isChannel && !root.isSelf && !root.isMeetingChat && !root.callHidden && (root.callGoing || root.inThisCall)
            readonly property var starts: root.messages.filter(m => m.kind === "call" && m.call_state === "started" && m.call_active)
            // Who is in the call: the roster while we're in it, otherwise who
            // started it (people only). Teams' header shows 3 avatars at
            // most; more than 3 show 1 and the rest as "+N" text (805363
            // 349182, the facepile 45583 with showHiddenCountersAsTextOnly).
            readonly property var callers: {
                const out = []
                if (root.inThisCall) {
                    for (const p of (Backends.call.callRosterJson ? JSON.parse(Backends.call.callRosterJson) : []))
                        if (p.active) out.push({ mri: p.id, name: p.name || root.memberName(p.id) })
                } else if (root.liveRosterPeople.length > 0) {
                    for (const p of root.liveRosterPeople)
                        out.push({ mri: p.id, name: p.name || root.memberName(p.id) })
                } else if (root.liveCall && root.liveCall.initiator) {
                    out.push({ mri: root.liveCall.initiator, name: root.liveCall.initiator_name || root.memberName(root.liveCall.initiator) })
                } else {
                    const seen = {}
                    for (const m of starts) if (m.sender_mri && !seen[m.sender_mri]) { seen[m.sender_mri] = true; out.push({ mri: m.sender_mri, name: m.sender || root.memberName(m.sender_mri) }) }
                }
                return out.filter(p => AudioDropIn.isPerson(p.mri))
            }
            readonly property int shown: AudioDropIn.visibleAvatars(callers.length)
            readonly property int hidden: Math.max(0, callers.length - shown)
            x: rosterCount.leftEdge - 8 - width; anchors.verticalCenter: parent.verticalCenter
            width: pillRow.width + 2; height: 34; radius: 6
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: root.th.hc("#AD00FF", "#FFFFFF") }
                GradientStop { position: 0.3225; color: root.th.hc("#2200FF", "#FFFFFF") }
                GradientStop { position: 0.5689; color: root.th.hc("#AB9EFF", "#FFFFFF") }
                GradientStop { position: 0.8007; color: root.th.hc("#3EB0F0", "#FFFFFF") }
            }
            Row {
                id: pillRow
                x: 1; y: 1
                Rectangle {
                    id: liveRoster
                    width: 6 + 20 + 6 + (avatars.visible ? avatars.width + 6 : 0); height: 32
                    topLeftRadius: 4; bottomLeftRadius: 4
                    topRightRadius: root.inThisCall ? 4 : 0; bottomRightRadius: root.inThisCall ? 4 : 0
                    color: rosterPillHover.hovered ? root.th.hover : root.th.surface
                    FluentIcon { x: 6; anchors.verticalCenter: parent.verticalCenter; name: "live-roster-20-filled"; size: 20; color: root.th.onFill(liveRoster, root.th.brand) }
                    Row {
                        id: avatars
                        // Teams shows the avatars only from 834 wide.
                        visible: root.width >= 834
                        x: 32; anchors.verticalCenter: parent.verticalCenter
                        // Each overlaps the next by 10 (margin-right -10).
                        spacing: -10
                        Repeater {
                            model: joinButton.callers.slice(0, joinButton.shown)
                            Avatar { required property var modelData; size: 24; name: modelData.name || "?"; photoId: modelData.mri }
                        }
                        // The rest as text (NeutralForeground2, 14 px).
                        Text {
                            visible: joinButton.hidden > 0
                            leftPadding: 14
                            anchors.verticalCenter: parent.verticalCenter
                            textFormat: Text.PlainText
                            text: "+" + joinButton.hidden
                            font.family: root.th.font; font.pixelSize: 14
                            color: root.th.textSecondary
                        }
                    }
                    HoverHandler { id: rosterPillHover; cursorShape: Qt.PointingHandCursor }
                    // Teams' live roster popover (TASK-0652).
                    TapHandler { onTapped: liveRosterPopover.opened ? liveRosterPopover.close() : liveRosterPopover.open() }
                    ToolTip {
                        visible: rosterPillHover.hovered && !liveRosterPopover.opened; delay: 500
                        y: parent.height + 4; padding: 8
                        background: FluentSurface { depth: 16; radius: 4 }
                        contentItem: Text { text: qsTr("View participants", "messaging:k1yttbndw"); font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text }
                    }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("View participants", "messaging:k1yttbndw")
                    Accessible.onPressAction: liveRosterPopover.open()
                    AudioDropInRoster {
                        id: liveRosterPopover
                        th: root.th
                        anchorItem: liveRoster
                        people: joinButton.callers.map(p => ({ mri: p.mri, name: p.name, presence: root.memberPresence(p.mri) }))
                        inCall: root.inThisCall
                        onRingOthers: ringOthersDialog.ask()
                    }
                    RingOthersDialog {
                        id: ringOthersDialog
                        th: root.th
                        // (You are never listed: your row is left out here too.)
                        members: root.chatMembers.filter(m => !m.me).map(m => ({ mri: m.mri, name: m.name, presence: m.presence || "" }))
                        inCall: joinButton.callers
                        me: (root.chatMembers.find(m => m.me) || {}).mri || ""
                        // Only into this chat's call: if it ended or another
                        // call took its place meanwhile, nobody is rung.
                        onRing: people => { if (!root.inThisCall) return; for (var i = 0; i < people.length; i++) root.callApi.inviteToCall(people[i].id, people[i].name) }
                    }
                }
                Rectangle { visible: !root.inThisCall; width: root.th.tableBorder; height: 32; color: root.th.stroke }
                Rectangle {
                    id: hcFill4
                    visible: !root.inThisCall
                    width: joinText.implicitWidth + 20; height: 32
                    topRightRadius: 4; bottomRightRadius: 4
                    color: joinHover.hovered ? root.th.hover : root.th.surface
                    Text { id: joinText; anchors.centerIn: parent; text: qsTr("Join"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill4, joinHover.hovered ? root.th.brand : root.th.textStrong) }
                    HoverHandler { id: joinHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { enabled: Backends.call.callState === ""; onTapped: root.callApi.joinGroupCall() }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Join")
                }
            }
        }
        Rectangle {
            id: meetNow
            visible: root.isGroup && !root.isChannel && !root.isSelf && !root.isMeetingChat && !root.callHidden && !joinButton.visible
            readonly property bool wide: root.width >= 834
            x: rosterCount.leftEdge - 28 - width; anchors.verticalCenter: parent.verticalCenter
            width: wide ? 101.8 : 32; height: 32; radius: 4
            color: meetHover.hovered && !root.callsDisabled ? root.th.hover : "transparent"
            Row {
                anchors.centerIn: parent; spacing: 6
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: meetHover.hovered && !root.callsDisabled ? "video-20-filled" : "video-20"; size: 20; color: root.th.onFill(meetNow, root.callsDisabled ? root.th.disabled : meetHover.hovered ? root.th.brand : root.th.textStrong) }
                Text { visible: meetNow.wide; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Meet now"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(meetNow, root.callsDisabled ? root.th.disabled : meetHover.hovered ? root.th.brand : root.th.textStrong) }
            }
            HoverHandler { id: meetHover; cursorShape: root.callsDisabled ? Qt.ArrowCursor : Qt.PointingHandCursor }
            TapHandler { enabled: !root.callsDisabled && Backends.call.callState === ""; onTapped: Backends.call.meetNow() }
            ToolTip {
                visible: meetHover.hovered && (!meetNow.wide || root.callsDisabled); delay: 500
                y: parent.height + 4; padding: 8
                background: FluentSurface { depth: 16; radius: 4 }
                contentItem: Text { textFormat: Text.PlainText; text: root.callsDisabled ? root.callsOffTip : qsTr("Meet now"); font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text }
            }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Meet now")
        }
        Rectangle {
            id: hcFill5
            visible: meetNow.visible
            x: rosterCount.leftEdge - 28; anchors.verticalCenter: parent.verticalCenter
            width: 28; height: 36; radius: 4
            color: chevHover.hovered ? root.th.hover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "chevron-down-16"; size: 16; color: root.th.onFill(hcFill5, root.callsDisabled ? root.th.disabled : root.th.textStrong) }
            HoverHandler { id: chevHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: groupCallMenu.open() }
            ToolTip {
                visible: chevHover.hovered; delay: 500
                y: parent.height + 4; padding: 8
                background: FluentSurface { depth: 16; radius: 4 }
                contentItem: Text { text: qsTr("More call options"); font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text }
            }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("More call options")
            MenuPopup {
                id: groupCallMenu
                x: parent.width - width; y: parent.height + 4
                items: [{ label: qsTr("Audio call"), icon: "call-20", enabled: !root.callsDisabled }]
                onPicked: root.groupCall(false)
            }
        }
        // Meeting chats: Teams' Join (chat-join-button, measured on winpc):
        // primary, 43.1 x 31.3, padding 5 8, 14 semibold white on brand,
        // 8 before the roster count; hidden when the meeting is cancelled,
        // disabled while you're in it.
        Text {
            id: liveDuration
            visible: root.liveBand && !!root.liveSince
            property int tick: 0
            Timer { running: liveDuration.visible; interval: 1000; repeat: true; onTriggered: liveDuration.tick++ }
            x: (bandRoster.visible ? bandRoster.x : meetingJoin.visible ? meetingJoin.x - 8 : rosterCount.leftEdge) - 7 - width
            anchors.verticalCenter: parent.verticalCenter
            textFormat: Text.PlainText
            text: {
                tick
                if (!root.liveSince) return ""
                const t = Math.max(0, Math.floor((Date.now() - root.liveSince.getTime()) / 1000))
                const two = n => (n < 10 ? "0" : "") + n
                return two(Math.floor(t / 3600)) + ":" + two(Math.floor(t / 60) % 60) + ":" + two(t % 60)
            }
            font.family: root.th.font; font.pixelSize: 12
            color: "#FFFFFF"
            Accessible.name: qsTr("Meeting duration %1").arg(text)
        }
        // The live roster in a meeting's band (chat-live-roster, measured on
        // winpc): who is in the meeting besides you, 32 px avatars 22 apart
        // (the last one's 10 px overhang is the row's right padding), 7
        // after the duration and 8 before Join; at most 5, then +N. From
        // 834 wide, while you aren't in the meeting.
        Row {
            id: bandRoster
            readonly property var people: root.liveRosterPeople
            readonly property int hidden: Math.max(0, people.length - 5)
            visible: root.liveBand && root.width >= 834 && people.length > 0 && !root.inThisCall
            x: (meetingJoin.visible ? meetingJoin.x - 8 : rosterCount.leftEdge) - width
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(people.length, 5) * 22 + (hidden > 0 ? 22 : 0) + 10
            spacing: -10
            Repeater {
                model: bandRoster.people.slice(0, 5)
                Avatar { required property var modelData; size: 32; name: modelData.name || "?"; photoId: modelData.id }
            }
            Rectangle {
                visible: bandRoster.hidden > 0
                width: 32; height: 32; radius: 16
                // Fluent's neutral avatar (NeutralBackground6 / Foreground3).
                color: root.th.pick("#EBEBEB", "#333333", "#000000")
                Text { anchors.centerIn: parent; textFormat: Text.PlainText; text: "+" + bandRoster.hidden; font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.th.pick("#616161", "#ADADAD", "#FFFFFF") }
            }
        }
        Rectangle {
            id: meetingJoin
            visible: root.isMeetingChat && !!root.meeting && !root.meeting.cancelled
            readonly property bool can: !root.inThisCall && Backends.call.callState === ""
            x: rosterCount.leftEdge - 8 - width; anchors.verticalCenter: parent.verticalCenter
            width: meetingJoinText.implicitWidth + 16; height: 31.3; radius: 4
            color: !can ? root.th.bgDisabled : meetingJoinHover.hovered ? root.th.brandHover : root.th.brandFill
            Text { id: meetingJoinText; anchors.centerIn: parent; text: qsTr("Join"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(meetingJoin, meetingJoin.can ? "white" : root.th.disabledStrong) }
            HoverHandler { id: meetingJoinHover; cursorShape: meetingJoin.can ? Qt.PointingHandCursor : Qt.ArrowCursor }
            TapHandler { enabled: meetingJoin.can; onTapped: Backends.call.joinMeeting(root.meeting.join_url, root.meeting.subject || root.chatName) }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Join")
        }
        // Group chats: the roster count (chat-header-participant-count):
        // PeopleAdd and the bold 12 px member count.
        Rectangle {
            visible: root.isGroup && !root.isChannel && !root.isSelf && !root.rosterInMenu
            readonly property int count: root.chatMembers.length
            id: rosterCount
            // Where the call controls end: the roster's left edge, or the
            // action area's right edge when the roster is in ···.
            readonly property real leftEdge: visible ? x : root.actionRight
            x: root.actionRight - width; anchors.verticalCenter: parent.verticalCenter
            // Teams desktop 26304 (TASK-0702): 2 + the 20 px icon + 2 + the
            // count + 2 (32.9 wide for "3").
            width: Math.max(28, 2 + 20 + 2 + countLabel.implicitWidth + 2); height: 32; radius: 4
            color: rosterHover.hovered && !root.liveBand ? root.th.hover : "transparent"
            Row {
                anchors.centerIn: parent; spacing: 2
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "people-add-20"; size: 20; color: root.th.onFill(rosterCount, root.hdrStrong) }
                Text { id: countLabel; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: rosterCount.count; font.family: root.th.font; font.pixelSize: 12; font.weight: Font.Bold; color: root.th.onFill(rosterCount, root.hdrStrong) }
            }
            HoverHandler { id: rosterHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: participants.visible = !participants.visible }
            ToolTip {
                visible: rosterHover.hovered; delay: 500
                y: parent.height + 4; padding: 8
                background: FluentSurface { depth: 16; radius: 4 }
                contentItem: Text { text: qsTr("View and add participants"); font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text }
            }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("View and add participants") + ", " + qsTr("%1 participants").arg(count)
        }
        // The channel's people (Teams' channel audience,
        // channel-audience-participant-count; Teams on the web, OST Test 2,
        // 2026-11-27): 34 x 32 just before the meeting button, PeopleAdd
        // (filled brand while open), "View people, agents and bots"; not
        // in General. It opens the people, agents and bots popover.
        HeaderAction {
            id: channelPeople
            visible: root.channelPeopleShown
            x: root.channelPeopleLeft; width: 34
            icon: audiencePop.opened ? "people-add-20-filled" : "people-add-20"
            iconColor: audiencePop.opened ? root.th.brand : root.hdrStrong
            onClicked: audiencePop.opened ? audiencePop.close() : audiencePop.open()
            ToolTip.visible: channelPeopleHover.hovered && !audiencePop.opened; ToolTip.delay: 500
            ToolTip.text: qsTr("View people, agents and bots")
            HoverHandler { id: channelPeopleHover }
            Accessible.name: qsTr("View people, agents and bots")
            ChannelAudiencePopover {
                id: audiencePop
                // Its right edge on the button's, 16 below it.
                x: channelPeople.width - width; y: channelPeople.height + 16
                teamId: root.teamId; teamName: root.teamName
                channelId: root.chatId
                teamPeople: { const t = JSON.parse(Backends.chat.teamsJson || "[]").find(t => t.id === root.teamId); return t ? (t.people || 0) : 0 }
                onSeeAll: root.manageTeamMembers(root.teamId)
                onAddAgents: root.openAgentStore(root.chatId, true)
                onOpenBot: id => root.openAppDetails(id)
            }
        }
        // Teams' channel meeting button with meetings discoverability on
        // (channel-meet-header-main-btn, id meeting-button; Teams on the
        // web, OST Test 2, 2026-11-27): 32 x 32, CalendarVideo (filled
        // brand while its menu is open), "View meetings related options";
        // its menu (288 wide, its end on the button's, just below it):
        // Meet now, Schedule meeting, View meetings.
        HeaderAction {
            id: channelMeet
            visible: root.isChannel && !root.pane
            readonly property bool blocked: Backends.call.callState !== ""
            x: root.channelMeetLeft
            icon: channelMeetMenu.opened ? "calendar-video-20-filled" : "calendar-video-20"
            iconColor: channelMeetMenu.opened ? root.th.brand : root.hdrStrong
            onClicked: channelMeetMenu.open()
            ToolTip.visible: channelMeetHover.hovered && !channelMeetMenu.opened; ToolTip.delay: 500
            ToolTip.text: qsTr("View meetings related options")
            HoverHandler { id: channelMeetHover }
            Accessible.name: qsTr("View meetings related options")
            MenuPopup {
                id: channelMeetMenu
                x: parent.width - width; y: parent.height
                minRowWidth: 278
                items: [
                    // (Not yet in a legacy @thread.skype channel: OST's channel
                    // meeting takes a @thread.tacv2 id.)
                    { key: "meet", label: qsTr("Meet now"), icon: "video-20", enabled: !channelMeet.blocked && root.chatId.endsWith("@thread.tacv2") },
                    { key: "schedule", label: qsTr("Schedule meeting"), icon: "calendar-add-20" },
                    { key: "view", label: qsTr("View meetings"), icon: "calendar-ltr-20" }
                ]
                onPicked: i => {
                    const k = items[i].key
                    if (k === "meet") root.channelMeetNow()
                    else if (k === "schedule") root.scheduleMeeting()
                    else root.openMeetings()
                }
            }
        }
        HeaderAction {
            id: tabConvButton
            visible: !root.pane && !!root.currentTab && root.currentTab.can_converse === true
            readonly property bool open: !!root.tabConversationTab && root.tabConversationTab.id === (root.currentTab ? root.currentTab.id : "")
            x: root.channelPeopleLeft - 32; height: 31.3
            icon: open ? "chat-20-filled" : "chat-20"
            iconColor: open ? root.th.brand : root.hdrStrong
            onClicked: root.tabConversationTab = open ? null : root.currentTab
            ToolTip.visible: tabConvHover.hovered; ToolTip.delay: 500
            ToolTip.text: open ? qsTr("Hide tab conversation") : qsTr("Show tab conversation")
            HoverHandler { id: tabConvHover }
            Accessible.name: open ? qsTr("Hide tab conversation") : qsTr("Show tab conversation")
        }
        // Meeting details (chat-meeting-details): 32 x 31.3, TextBulletList,
        // after the roster count (measured on winpc).
        HeaderAction {
            visible: root.meetingDetailsInline
            x: root.contextLeft - 16 - 32; icon: "text-bullet-list-20"; Accessible.name: qsTr("Meeting details")
            onClicked: root.openMeetingDetails(root.meeting.join_url, root.meeting.ical_uid, root.meeting.start || "")
        }
        Rectangle {
            visible: !root.isSelf
            // (On a channel's other tabs the context buttons go, and it sits
            // just before ···.)
            x: root.isChannel && root.tab !== "" ? root.width - 43 - 8 : root.contextLeft - 8; width: 1; height: 20
            anchors.verticalCenter: parent.verticalCenter
            color: root.th.divider
        }
        // Open / Close threads (thread-list-pane-toggle-button): ChatMultiple,
        // filled brand while the pane shows.
        HeaderAction {
            visible: root.threadsButton > 0
            x: root.contextLeft
            icon: root.threadsOpen ? "chat-multiple-20-filled" : "chat-multiple-20"
            iconColor: root.threadsOpen ? root.th.brand : root.hdrStrong
            onClicked: root.toggleThreads()
            ToolTip.visible: threadsHover.hovered; ToolTip.delay: 500
            ToolTip.text: root.threadsOpen ? qsTr("Close threads") : qsTr("Open threads")
            HoverHandler { id: threadsHover }
            Accessible.name: root.threadsOpen ? qsTr("Close threads") : qsTr("Open threads")
        }
        // Open / Close Copilot (chat-copilot-button): Copilot's mark, filled
        // brand while its pane shows.
        HeaderAction {
            visible: root.copilotButton > 0
            x: root.contextLeft
            icon: root.copilotOpen ? "copilot-filled-48" : "ai-copilot"
            iconColor: root.copilotOpen ? root.th.brand : root.hdrStrong
            onClicked: root.toggleCopilot()
            ToolTip.visible: copilotHover.hovered; ToolTip.delay: 500
            ToolTip.text: (root.copilotOpen ? qsTr("Close Copilot") : qsTr("Open Copilot")) + " (Alt+C)"
            HoverHandler { id: copilotHover }
            Accessible.name: root.copilotOpen ? qsTr("Close Copilot") : qsTr("Open Copilot")
        }
        // In a channel, Find and Channel details show only on Posts (Teams).
        HeaderAction {
            visible: root.contextInline >= 1 && !(root.isChannel && root.tab !== "")
            x: root.contextLeft + 32 * (root.threadsButton + root.copilotButton); icon: "search-20"; Accessible.name: root.isChannel ? qsTr("Find in channel") : qsTr("Find in chat")
            iconColor: root.finding ? root.th.brand : root.hdrStrong
            onClicked: root.toggleFind()
        }
        HeaderAction {
            visible: root.contextInline >= 2 && !(root.isChannel && root.tab !== "")
            // While a channel's Meetings pane is open its toggle takes this
            // place (Teams' channel-meetings-toggle-button: the filled
            // calendar in brand, "Close meetings").
            readonly property bool meetings: root.isChannel && root.meetingsOpen
            x: root.contextLeft + 32 * (1 + root.threadsButton + root.copilotButton)
            // A chat's: Open chat details / Close chat details
            // (chat-info-pane-button: PanelRightExpand, PanelRightContract in
            // brand while the pane shows).
            readonly property bool chatOpen: !root.isChannel && root.detailsPaneOpen
            icon: meetings ? "calendar-ltr-20-filled" : root.isChannel ? "panel-right-expand-20" : chatOpen ? "panel-right-contract-20-filled" : "panel-right-expand-20"
            iconColor: meetings || chatOpen ? root.th.brand : root.hdrStrong
            Accessible.name: meetings ? qsTr("Close meetings") : root.isChannel ? qsTr("Open channel details") : chatOpen ? qsTr("Close chat details") : qsTr("Open chat details")
            ToolTip.visible: detailsHover.hovered && meetings; ToolTip.delay: 500; ToolTip.text: qsTr("Close meetings")
            HoverHandler { id: detailsHover }
            onClicked: if (meetings) root.meetingsOpen = false; else root.toggleDetails()
        }
        // More channel options (more-apps-button-tid, 32 x 31.3, ··· at the
        // end): the channel's menu (ChannelMenu), its end 6.3 past the
        // button's, 4.9 below it.
        HeaderAction {
            id: channelMore
            visible: root.isChannel && !root.pane
            x: parent.width - 43; height: 31.3
            icon: "more-horizontal-20"
            iconColor: channelMenu.menu.opened ? root.th.brand : root.hdrStrong
            Accessible.name: qsTr("More channel options")
            onClicked: channelMenu.show(channelMore, channelMore.width + 6.3 - channelMenu.menu.implicitWidth, channelMore.height + 4.9)
        }
        // More chat options (chat-header-more-menu-trigger), as Teams
        // (measured on winpc 2026-11-09): Open in new window (Ctrl+O) |
        // Schedule meeting, Share screen (Ctrl+Shift+E) | Mark as unread,
        // Move to section ▸, Remove from section, Mute, Copy link | Remove
        // chat history. Meeting chats: no Schedule meeting or Share screen,
        // and Report a concern in Remove chat history's place; your own
        // chat: no Schedule meeting, Share screen, Mute or last group. A
        // group chat: Manage notifications ▸ after Mark as unread in Mute's
        // place, and with 3 or more members Leave in Remove chat history's
        // (Teams desktop on testpc1, 2026-12-09: OST perf chat 18, OST
        // group test; as the chat list's menu; TASK-0613).
        HeaderAction {
            id: chatMore
            visible: !root.isChannel && !root.pane
            x: parent.width - 43; icon: "more-horizontal-20"; Accessible.name: qsTr("More chat options")
            onClicked: chatMenu.open()
            MenuPopup {
                id: chatMenu
                x: parent.width / 2 - width / 2; y: parent.height + 4
                margins: 8
                // Narrow headers put what didn't fit first (Teams' "Sidepane
                // Features": chat details as "In this chat", then Find), then
                // the action items that moved (Participants), a divider, and
                // the chat's own items.
                readonly property var moved: [
                    root.contextInline < 1 ? { key: "find", label: qsTr("Find in chat"), icon: "search-20" } : null,
                    root.contextInline < 2 ? { key: "details", label: qsTr("In this chat"), icon: "panel-right-expand-20", keys: "Alt+P" } : null,
                    root.rosterInMenu ? { key: "participants", label: qsTr("Participants"), icon: "people-add-20" } : null,
                    root.meetingDetailsShown && !root.meetingDetailsInline ? { key: "meetingDetails", label: qsTr("Meeting details"), icon: "text-bullet-list-20" } : null
                ].filter(i => i !== null)
                readonly property bool calls: !root.isSelf && !root.isMeetingChat
                readonly property bool groupNotify: !!root.chatEntry && !!root.chatEntry.isGroup && !root.chatEntry.peerMri && !root.isSelf && !root.isMeetingChat
                // (The roster once loaded, else the chat list's count.)
                readonly property bool canLeave: groupNotify && (root.chatMembers.length || Number((Backends.chat.chatMemberCountsJson ? JSON.parse(Backends.chat.chatMemberCountsJson) : {})[root.chatId] || 0)) >= 3
                items: (moved.length ? moved.concat([{ separator: true }]) : []).concat([
                    root.copilotButton ? { key: "copilotHistory", label: qsTr("View Copilot history"), icon: "history-copilot-20" } : null,
                    root.copilotButton ? { separator: true } : null,
                    root.popout ? null : { key: "window", label: qsTr("Open in new window"), icon: "open-window-20", keys: "Ctrl+O" },
                    root.popout ? null : { separator: true },
                    calls ? { key: "meeting", label: qsTr("Schedule meeting"), icon: "calendar-add-20" } : null,
                    // (A chat with someone on Teams free has no Share screen in Teams:
                    // testpc2, 2026-11-27.)
                    calls && !root.externalChat ? { key: "share", label: qsTr("Share screen"), icon: "share-screen-start-20", keys: "Ctrl+Shift+E" } : null,
                    calls ? { separator: true } : null,
                    { key: "unread", label: qsTr("Mark as unread"), icon: "glasses-off-20" },
                    groupNotify ? { key: "notify", label: qsTr("Manage notifications"), icon: "alert-20", flyout: true } : null,
                    { key: "move", label: qsTr("Move to section"), icon: "star-20", submenu: root.moveTargets() },
                    root.sectionHolder ? { key: "removeFrom", label: qsTr("Remove from section"), icon: "star-off-20" } : null,
                    root.isSelf || groupNotify ? null : { key: "mute", label: root.chatMuted ? qsTr("Unmute") : qsTr("Mute"), icon: root.chatMuted ? "alert-20" : "alert-off-20" },
                    { key: "link", label: qsTr("Copy link"), icon: "link-20" },
                    root.isSelf ? null : { separator: true },
                    root.isSelf ? null : root.isMeetingChat ? { key: "report", label: qsTr("Report a concern"), icon: "shield-error-20" }
                        : canLeave ? { key: "leave", label: qsTr("Leave"), icon: "door-arrow-left-20" }
                        : { key: "removeHistory", label: qsTr("Remove chat history"), icon: "delete-20" }
                ]).filter(i => i !== null)
                onPicked: i => {
                    const k = items[i].key
                    if (k === "details") root.toggleDetails()
                    else if (k === "participants") participants.visible = !participants.visible
                    else if (k === "find") root.toggleFind()
                    else if (k === "copilotHistory") root.copilotHistoryOpen = true
                    else if (k === "meetingDetails") root.openMeetingDetails(root.meeting.join_url, root.meeting.ical_uid, root.meeting.start || "")
                    else if (k === "mute") Backends.chat.setChatMuted(root.chatId, !root.chatMuted)
                    else if (k === "meeting") root.scheduleMeeting()
                    else if (k === "link") Backends.chat.copyChatLink()
                    else if (k === "unread") { const m = root.messages.filter(m => m.kind === "message").pop(); if (m) Backends.chat.markMessageUnread(m.id, m.client_message_id || ""); header.Accessible.announce(qsTr("Chat marked as unread", "chatList:k1kdnps48")) }
                    else if (k === "window") root.openInNewWindow()
                    else if (k === "share") root.shareScreen()
                    else if (k === "removeFrom") Backends.chat.folderAction("remove", JSON.stringify({ item: root.chatId, from: root.sectionHolder }))
                    else if (k === "report") root.reportConcern()
                    else if (k === "removeHistory") removeHistoryAsk.open()
                    else if (k === "leave") leaveAsk.get().open()
                }
                onFlyoutRequested: (i, r) => { if (i < 0 || !r) chatNotify.get().close(); else root.showChatNotify(r) }
                onClosed: if (chatNotify.item) (chatNotify.item as ChatNotifyFlyout).close()
                onSubPicked: (i, j) => {
                    const t = items[i].submenu[j]
                    if (t.newSection) headerSectionDialog.create(root.chatId, root.sectionHolder)
                    else if (t.to) Backends.chat.folderAction("move", JSON.stringify({ item: root.chatId, to: t.to, from: root.sectionHolder }))
                }
            }
        }
        }
        Rectangle { width: parent.width; height: 1; anchors.bottom: parent.bottom; color: root.th.dividerSoft }
    }

    Text {
        anchors.centerIn: parent
        visible: !root.chatOpen
        text: qsTr("Select a chat to start messaging")
        font.family: root.th.font; font.pixelSize: root.th.base
        color: root.th.textSecondary
    }

    ChannelPosts {
        id: channelPosts
        visible: root.chatOpen && root.postsLayout && root.tab === ""
        findMark: root.findMark
        anchors { top: header.bottom; bottom: root.selecting ? selectBar.top : root.posting && !newestAtTop ? compose.top : parent.bottom; left: parent.left; right: parent.right }
        anchors.bottomMargin: root.posting && !newestAtTop && !root.selecting ? 12 : 0
        selection: fsel
        // See new posts at top: the composer opens in the list's top card.
        newestAtTop: Backends.chat.channelPostsAtTop
        composerHeight: compose.boxHeight + compose.bannerShownH
        myPresence: root.myPresence
        channel: root.channelInfo
        teamName: root.teamName
        onStartAnnouncement: { root.posting = true; compose.announcement = true; compose.focusSubject() }
        messages: root.isChannel ? root.messages : []
        // Teams' L1 horizon: where you'd read the channel to when it
        // opened (the open channel's; a window's own channel has none).
        channelReadTo: root.chatId === Backends.chat.currentChatId ? (Number(Backends.chat.chatReadTo) || 0) : 0
        myName: root.myName
        channelName: root.chatName
        liveRoster: root.liveRosterPeople
        members: root.chatMembers
        onJoinMeeting: (url, title) => root.joinMeetingRequested(url, title)
        onSeeDetails: rootId => root.openPostView(rootId)
        onOpenReplies: rootId => root.openPostView(rootId)
        onRepliesRead: (rootId, newestId) => Backends.chat.setThreadRead(rootId, "read", newestId)
        onOpenMeetingDetails: (url, start) => root.openMeetingPage(url, start)
        busy: root.busy
        onReply: (id, text) => root.sendReply(id, text)
        // (A post's reply box: Add agent to the channel in its @ picker.)
        onAgentStoreRequested: id => root.openAgentStore(id, true)
        // (Its Actions and apps: the app's card comes back into that box.)
        onComposeAppCommand: (box, app, cmd, anchor) => root.runComposeCommand(app, cmd, anchor, box)
        onGetMoreAppsRequested: root.getMoreApps()
        onAppDetailsRequested: id => root.openAppDetails(id)
        onReact: (id, key, on) => root.react(id, key, on)
        scheduledReplies: root.scheduledReplies
        onMeetNowInThread: (channelId, channelName, rootId) => root.replyMeetNow(rootId)
        host: msgHost
        posting: root.posting
        onStartPost: { root.posting = true; compose.focusSubject() }
        draftText: root.isChannel && !root.posting ? root.postDraftText : ""
        onDiscardDraftRequested: compose.requestCancel()
        onOpenImage: (list, i, m) => root.openImageViewer(list, i, m)
        canOpenFiles: true
        onOpenFileRequested: f => root.openFileRequested(f)
    }
    // Teams' compose drop zone (compose-drop-zone, Teams web 2026-12-09):
    // files dragged over a chat cover the conversation under its header
    // with a 2 px BrandStroke2 frame and NeutralBackground1 at 90 %, the
    // 52 px picture and "Share in this chat" (20/28.6 semibold) 8 under it,
    // centred. Dropped, pictures go into the message and files attach.
    // (A channel's posts take no drop.)
    readonly property bool dropOffered: compose.visible && compose.enabled && !root.composeDisabled && !root.composeTextOnly && !root.composeBlocked
        && (!root.isChannel || !!root.threadRoot) && root.chatId !== ""
    DropArea {
        id: composeDrop
        enabled: root.dropOffered
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        z: 50
        keys: ["text/uri-list"]
        // (Only files: a dragged web link isn't one.)
        function files(urls) { return Array.from(urls || []).filter(u => String(u).startsWith("file:")) }
        onEntered: drag => { if (!drag.hasUrls || !files(drag.urls).length) drag.accepted = false }
        onDropped: drop => { const f = files(drop.urls); if (f.length) { compose.dropFiles(f); drop.acceptProposedAction() } }
        Rectangle {
            visible: composeDrop.containsDrag
            anchors.fill: parent
            color: "transparent"
            border.width: 2; border.color: root.th.pick("#C5CBFA", "#3D3E78", "#FFFFFF")
            Rectangle { anchors.fill: parent; anchors.margins: 2; color: root.th.surface; opacity: 0.9 }
            Column {
                anchors.centerIn: parent; spacing: 8
                Image {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: 52; height: 52; sourceSize: Qt.size(104, 104)
                    source: composeDrop.containsDrag ? "../assets/illustrations/compose-drop.svg" : ""
                }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: root.isMeetingChat ? qsTr("Share in this meeting chat") : root.threadRoot ? qsTr("Share in this thread") : qsTr("Share in this chat")
                    font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold
                    lineHeight: 28.57; lineHeightMode: Text.FixedHeight
                    color: root.th.textStrong
                    Accessible.role: Accessible.StaticText
                    Accessible.name: text
                }
            }
        }
    }
    // Behind the post composer: the channel's page colour.
    Rectangle {
        visible: channelPosts.visible && root.posting && !channelPosts.newestAtTop
        anchors { top: channelPosts.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        color: root.th.channelPage
    }

    // Settings ▸ Chats ▸ When I open a chat, take me to: the last read
    // message (Teams' default; its "Last read" line in the middle of the
    // view when there's more than fits: Teams' scroll target alignment
    // "center", measured on the web 2026-12-09) or the newest.
    readonly property bool landOnLastRead: { const s = Backends.settings.settingsJson ? JSON.parse(Backends.settings.settingsJson) : {}; const m = (((s.props || {}).userPersonalSettings || {}).messagingSettings || {}); return m.navigateToLastReadMessage !== false }
    property bool landing: false
    // An open lands once its messages are in (not the cached ones shown
    // while they load: their "Last read" line is from the last visit).
    function land() {
        if (root.rowsDirty) return
        if (!root.landing || list.count === 0 || root.messagesStale) return
        root.landing = false
        const i = root.listRows.findIndex(m => m.lastRead === true)
        // (Teams' chatIsReadCached: a chat that opened read shows no Jump
        // to last read.)
        root.nav = Object.assign(TimelineNav.opened(), { openedUnread: i >= 0 && !root.threadPane })
        if (!root.landOnLastRead || i < 0) { root.navNow(); return }
        Qt.callLater(() => {
            root.centerRow(i, "lastRead")
            // Landed short of the newest: Jump to newest (Teams'
            // _handleScrollToLastReadMessage).
            Qt.callLater(() => {
                root.nav = Object.assign({}, root.nav, { landed: !root.threadPane && !TimelineNav.latestInView(root.navView()) })
                root.navNow()
            })
        })
    }
    onMessagesStaleChanged: land()

    // Teams' timeline navigation (TASK-0614; timeline_nav.mjs): the
    // floating Jump to newest, Jump to last read and New messages buttons,
    // and Ctrl+J. In a chat's own list only (Teams: the chat message pane,
    // not a thread's or a channel's).
    property var nav: TimelineNav.opened()
    /// "Edited"'s tooltip (Teams 436560 `V`: "Edited {{editTime}}", the
    /// time as the message time's tooltip; TASK-0616).
    /// A call row's screen reader text: an ended call or meeting reads
    /// "{msg} at {time} after {full duration}" (Teams'
    /// calling_call_ended_aria_label; an ad hoc meeting's "Meeting ended at
    /// {time} after {duration}"); a missed one or a start, what it shows.
    function callRowAria(m, shown) {
        const plain = root.th.plain(shown)
        const time = root.stamp(m.time)
        if (m.call_state === "missed") return plain
        if (m.call_state === "started" || root.meetingStartRow(m)) return time + " " + plain
        const full = Backends.core.durationText("full", m.call_seconds || 0)
        if (m.call_huddle && !root.backroom && !root.isMeetingChat) return qsTr("Meeting ended at %1 after %2", "messaging:k706les27").arg(time).arg(full)
        // (The row's text without its duration: "Meeting ended:" keeps its
        // colon, as Teams reads it.)
        const what = root.th.plain(String(shown || "").split("&nbsp;<b>")[0])
        return qsTr("%1 at %2 after %3", "messaging:k8wz1fjxn").arg(what).arg(time).arg(full)
    }
    function editedTip(m) { return m && m.edit_time > 0 ? qsTr("Edited %1").arg(root.th.messageStampLong(m.edit_time)) : qsTr("Edited") }
    /// Messages whose delete failed (Teams' "Delete failed", 436560 `Q`).
    property var deleteFailedIds: ({})
    // (A new attempt, or a chat change, takes the mark off: agy on #359.)
    // (Every delete, from the menu or the keyboard, takes the mark off.)
    onDeleteMessage: id => root.clearDeleteFailed(id)
    function clearDeleteFailed(id) { if (root.deleteFailedIds[id]) { const o = Object.assign({}, root.deleteFailedIds); delete o[id]; root.deleteFailedIds = o } }
    Connections {
        target: Backends.chat
        function onDeleteFailed(id) { const o = Object.assign({}, root.deleteFailedIds); o[id] = true; root.deleteFailedIds = o }
    }
    onLandOnLastReadChanged: navSoon()
    /// Test hooks (TASK-0614): the navigation state, what the list shows,
    /// the buttons' places, and a button by name.
    function navForTest() {
        const b = (j, shown, text) => ({ visible: shown, x: j.x, y: j.y, width: j.width, height: j.height, text: j.item ? j.item.text : text })
        return { nav: root.nav, view: navView(), landOnLastRead: root.landOnLastRead, flashId: root.flashId,
                 lastRead: b(jumpLastRead, jumpLastRead.shown, ""), newest: b(jumpBottom, jumpBottom.newest, "Jump to newest"), newMessages: b(jumpBottom, jumpBottom.fresh && !jumpBottom.newest, "New messages"),
                 list: { y: list.y, height: list.height, width: list.width, contentY: list.contentY }, composeY: compose.y }
    }
    function jumpButtonForTest(name) { return name === "lastread" ? jumpLastRead.item : jumpBottom.item }
    readonly property bool navOn: list.visible && !root.threadPane && !root.isChannel && !root.readOnly && !root.chatRequest
    /// What the list shows now, for timeline_nav.mjs.
    function navView() {
        const rows = root.listRows
        const lowest = list.count > 0 ? list.indexAt(list.width / 2, list.contentY + list.height - 2) : -1
        const lr = rows.findIndex(m => m.lastRead === true)
        let seen = false
        if (lr >= 0) {
            const it = list.itemAtIndex(lr)
            if (it) {
                // The line's band (the row's top, under a day divider).
                const top = it.y
                seen = top + 28 > list.contentY && top < list.contentY + list.height
            }
        }
        const nm = lowest >= 0 ? rows[lowest] : null
        return { lowest: lowest, atNewest: list.count === 0 || list.atYEnd, lastRead: lr, lastReadSeen: seen,
                 filled: !root.messagesStale && list.count > 0, newestTime: nm ? new Date(nm.time).getTime() : 0 }
    }
    function navNow() {
        if (!root.navOn || root.rowsDirty) return
        root.nav = TimelineNav.update(root.nav, root.navView(), root.landOnLastRead)
    }
    property bool navQueued: false
    function navSoon() { if (!navQueued) { navQueued = true; Qt.callLater(() => { navQueued = false; navNow() }) } }
    /// Ctrl+J (Teams' UnreadThreadNavigation): between the last read
    /// message and the newest.
    function unreadNavigation() {
        rowsNow()
        if (!list.visible) { jumpToNewest(); return }
        if (TimelineNav.ctrlJ(navView(), landOnLastRead) === "lastRead") jumpToLastRead()
        else jumpToNewest()
    }
    /// Jump to last read: the last message you'd read (the one under the
    /// "Last read" line), in the middle of the view and highlighted, as a
    /// deep link (Teams' updateDeeplinkedMessageId).
    function jumpToLastRead() {
        rowsNow()
        root.nav = Object.assign({}, root.nav, { lastReadShown: false, lastReadDone: true })
        const i = root.listRows.findIndex(m => m.lastRead === true)
        if (i < 0) return
        const read = root.listRows.slice(i + 1).find(m => m.kind === "message")
        if (read) showMessage(read.id)
        else root.centerRow(i, "lastRead")
    }
    /// Put row `i` in the middle of the view: its bubble, or ("lastRead")
    /// its "Last read" line.
    function centerRow(i, part) {
        list.positionViewAtIndex(i, ListView.Center)
        const it = list.itemAtIndex(i)
        if (!it) return
        // (A chat shorter than the view stays where it is, on the compose
        // box: there's nothing to scroll; agy on #359.)
        if (list.contentHeight <= list.height) return
        const mid = part === "lastRead" ? it.y + 20 : it.y + it.bubbleY + it.bubbleHeight / 2
        list.contentY = Math.round(Math.max(list.originY, Math.min(list.originY + list.contentHeight - list.height, mid - list.height / 2)))
    }
    // A message you were taken to (a quote, the pinned banner, Find in
    // chat, Jump to last read): Teams' deep-linked message highlight, an
    // inset 1 px DarkOrange ring fading out over
    // deeplinkMessageHighlightDuration (live 4 s).
    property string flashId: ""
    property int flashSerial: 0
    Timer { id: flashTimer; interval: 4000; onTriggered: root.flashId = "" }
    function flash(id) {
        root.flashId = id
        root.flashSerial++
        flashTimer.restart()
    }
    /// Go to a message and highlight it (older pages load until it's there).
    function showMessage(id) {
        if (!id) return
        seekId = id; seekTries = 0
        seek()
    }
    // The list's rows (newest first), as annotate() makes them, and the
    // ListView's model kept in step with them by key (TASK-0457): an
    // update inserts, removes and changes only the rows that changed, so
    // the other messages' delegates (heavy) stay as they are. A new chat
    // starts the model afresh.
    // (A posts channel shows ChannelPosts instead: the list, hidden, makes
    // no rows or delegates for it, TASK-0494.)
    readonly property var listRows: {
        const t = root.perfOn ? Date.now() : 0
        if (root.postsLayout) return []
        const out = root.annotate((root.threadsLayout ? root.threadStarters(root.messages) : root.messages).concat(root.scheduledItems))
        if (root.perfOn) Backends.core.perfMark("qml: annotate", Date.now() - t, out.length)
        return out
    }
    // (Once the change is complete: a chat switch changes the chat, then
    // its messages, and the rows are made once, for the new chat.)
    property bool rowsDirty: false
    onListRowsChanged: { rowsDirty = true; Qt.callLater(rowsNow) }
    // The model in step with the rows now (before using an index of them).
    function rowsNow() { if (rowsDirty) syncRows() }
    ListModel { id: rowModel }
    // Undo's width after a deleted message of yours: one for every row.
    TextMetrics { id: undoMetrics; text: qsTr("Undo"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold }
    // Each row's message by its key, changed in place (never reassigned)
    // so delegates read it without depending on it.
    // (A Map, not an object: every chat switch deleted all of an object's
    // keys and added a few hundred new ones, and after some switches V4
    // crashed adding one (QV4::Object::insertMember, TASK-0518). A Map's
    // keys are a hash table, with no property layout to change.)
    readonly property var rowStore: new Map()
    property var rowKeys: []
    property var rowJson: []
    property string rowsChat: ""
    function syncRows() {
        root.rowsDirty = false
        const next = root.listRows
        const t = root.perfOn ? Date.now() : 0
        root.perfDelegates = 0
        // Keys: a message's id (a repeated one numbered, so keys stay unique).
        const seen = {}
        const keys = next.map(m => { var k = String(m.id); seen[k] = (seen[k] || 0) + 1; return seen[k] > 1 ? k + "#" + seen[k] : k })
        const json = next.map(m => JSON.stringify(m))
        const wasAtNewest = list.count === 0 || list.atYEnd
        let fresh = root.rowsChat !== root.chatId || root.rowKeys.length === 0 || next.length === 0
        const oldKeys = root.rowKeys.slice(), oldJson = root.rowJson.slice()
        if (!fresh) {
            // Rows that went, then the ones left must be in the same order.
            const want = {}
            keys.forEach((k, i) => want[k] = i)
            for (let i = oldKeys.length - 1; i >= 0; i--) if (want[oldKeys[i]] === undefined) { rowModel.remove(i); root.rowStore.delete(oldKeys[i]); oldKeys.splice(i, 1); oldJson.splice(i, 1) }
            for (let i = 1; i < oldKeys.length && !fresh; i++) fresh = want[oldKeys[i]] < want[oldKeys[i - 1]]
        }
        let changed = 0, added = 0, ownAdded = false
        if (fresh) {
            rowModel.clear()
            const store = root.rowStore
            store.clear()
            keys.forEach((k, i) => store.set(k, next[i]))
            rowModel.append(keys.map(k => ({ rowKey: k, rowRev: 0 })))
            added = keys.length
        } else {
            for (let i = 0; i < next.length; i++) {
                if (i < oldKeys.length && oldKeys[i] === keys[i]) {
                    if (oldJson[i] === json[i]) continue
                    root.rowStore.set(keys[i], next[i])
                    rowModel.setProperty(i, "rowRev", rowModel.get(i).rowRev + 1)
                    changed++
                } else {
                    root.rowStore.set(keys[i], next[i])
                    rowModel.insert(i, { rowKey: keys[i], rowRev: 0 })
                    oldKeys.splice(i, 0, keys[i]); oldJson.splice(i, 0, json[i])
                    ownAdded = ownAdded || (i === 0 && next[i].mine === true)
                    added++
                }
            }
        }
        // Others' messages that came while you were reading further up:
        // Teams' New messages button (the new rows are the newest ones).
        if (!fresh && added > 0 && root.navOn) {
            const before = new Set(root.rowKeys), newest = []
            for (let i = 0; i < next.length && !before.has(keys[i]); i++) newest.push(next[i])
            root.nav = TimelineNav.arrived(root.nav, newest, wasAtNewest || ownAdded)
        }
        root.rowKeys = keys
        root.rowJson = json
        root.rowsChat = root.chatId
        // A new chat starts at its newest message; a new one keeps the
        // view at the newest if it was there, and your own always shows.
        if (fresh && list.keepId === "") list.positionViewAtBeginning()
        else if (added > 0 && (wasAtNewest || ownAdded) && list.keepId === "") list.positionViewAtBeginning()
        if (root.perfOn) {
            Backends.core.perfMark(fresh ? "qml: rows set afresh" : "qml: rows updated (changed)", Date.now() - t, fresh ? added : changed)
            Backends.core.perfMark("qml: delegates made for the rows", Date.now() - t, root.perfDelegates)
            root.perfDelegates = 0
            root.perfModelAt = Date.now()
        }
        list.rowsSynced()
        if (root.focusLatestPending) Qt.callLater(root.focusLatestMessage)
        // (A fresh load of a chat shown from its kept messages may change
        // no row count: the open lands here once they are in.)
        root.land()
        root.navSoon()
    }
    ListView {
        id: list
        visible: root.chatOpen && root.tab === "" && (!root.isChannel || root.threadsLayout) && (!root.chatRequest || root.requestPreview)
        onCountChanged: root.land()
        // Read-only (a lobby's view): the messages start at the top, as
        // Teams' waiting-side Lobby pane lists them. A chat request's
        // preview ends over its Block / Accept bar.
        anchors { top: externalBanner.visible ? externalBanner.bottom : header.bottom; bottom: root.readOnly ? undefined : root.chatRequest ? requestView.top : root.selecting ? selectBar.top : root.peerNoteShown ? peerNoteBar.top : compose.top; left: parent.left; right: parent.right }
        height: Math.min(contentHeight + 12, root.height - header.height - 12)
        // Over the compose box, Teams 26334 keeps its 25.8 px gutter (where
        // "… is typing" shows) and 6 more, its newest message's bottom 34
        // over the box (TASK-0701); the meeting chat pane's last row or
        // message too (TASK-0717, read 2026-12-13).
        anchors.bottomMargin: root.chatRequest || root.selecting || root.peerNoteShown ? 12 : 34
        clip: true
        spacing: 0
        verticalLayoutDirection: ListView.BottomToTop
        // While the safe zone holds a bar, the pointer's moves over the
        // list: it lets go as soon as they leave the zone (TASK-0852).
        // Off otherwise, so a move costs nothing more.
        HoverHandler {
            enabled: safeZone.holding !== ""
            onPointChanged: safeZone.track(point.scenePosition)
        }
        // Teams free's start of a 1:1 you started (teams.live.com,
        // 2026-11-28): over the first message, their 96 px picture,
        // "Now chatting with {first name}" (20/28 bold) 12 under it and
        // "{name} is in your contacts" (14/20) under that; starting the
        // chat put them in your contacts. Shown until they answer the
        // request, and after.
        footer: Item {
            readonly property bool shown: root.personal && !root.isGroup && !root.isSelf && !root.isMeetingChat
                && root.chatIsCreator && !Backends.chat.messagesHasOlder && root.chatName.length > 0
            width: list.width
            height: shown ? startCol.height + 64 : 0
            visible: shown
            Column {
                id: startCol
                y: 40; width: parent.width
                spacing: 0
                Avatar {
                    anchors.horizontalCenter: parent.horizontalCenter
                    size: 96; name: root.chatName; photoId: root.chatPhotoId
                }
                Item { width: 1; height: 12 }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    textFormat: Text.PlainText
                    text: qsTr("Now chatting with %1").arg(root.chatName.split(/\s+/)[0])
                    font.family: root.th.font; font.pixelSize: 20; font.weight: Font.Bold
                    lineHeight: 28; lineHeightMode: Text.FixedHeight
                    color: root.th.text
                }
                Item { width: 1; height: 8 }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    textFormat: Text.PlainText
                    text: qsTr("%1 is in your contacts").arg(root.chatName)
                    font.family: root.th.font; font.pixelSize: 14
                    lineHeight: 20; lineHeightMode: Text.FixedHeight
                    color: root.th.text
                }
            }
        }
        model: rowModel
        // Tab / Shift+Tab into the list: the newest message takes the focus
        // (Teams' message list).
        activeFocusOnTab: true
        onActiveFocusChanged: if (activeFocus && Window.activeFocusItem === list) root.focusLatestMessage()
        // (No current item to follow: an update keeps the view where it is.)
        currentIndex: -1
        highlightFollowsCurrentItem: false
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        // Scrolling up to the oldest messages loads the page before them (as
        // Teams pages back); the message at the top stays where it was.
        property string keepId: ""
        property real keepOffset: 0
        function topIndex() { return indexAt(width / 2, contentY + 1) }
        onHeightChanged: root.navSoon()
        onContentYChanged: {
            root.navSoon()
            // (The hover bar closes on scroll: no safe zone holds it.)
            if (safeZone.holding !== "") safeZone.end()
            if (root.rowsDirty) return
            const i = topIndex()
            if (i >= 0 && i >= count - 3 && Backends.chat.messagesHasOlder && !Backends.chat.messagesLoadingOlder && keepId === "" && !root.historyCut) {
                const m = root.listRows[i]
                const item = itemAtIndex(i)
                if (m && item) { keepId = m.id; keepOffset = item.y - contentY }
                Backends.chat.loadOlderMessages()
            }
        }
        function rowsSynced() { if (keepId !== "") Qt.callLater(() => {
            var i = root.listRows.findIndex(m => m.id === keepId)
            if (i >= 0) {
                positionViewAtIndex(i, ListView.Beginning)
                var item = itemAtIndex(i)
                if (item) contentY = item.y - keepOffset
            }
            keepId = ""
        }) }
        delegate: Item {
            id: msg
            // The row's message (root.rowStore.get(rowKey)), read again only
            // when that row changes (rowRev): an update leaves the other
            // rows' delegates as they are.
            required property string rowKey
            required property int rowRev
            readonly property var modelData: { rowRev; return root.rowStore.get(rowKey) || ({}) }
            Component.onCompleted: if (root.perfOn) root.perfDelegates++
            // The list grows upward, so the message above is created later
            // and would paint over this one's hover bar (which sits on the
            // bubble's top edge, over the message above). Teams' bar is
            // always on top: raise the message while its bar shows.
            z: actions.shown ? 2 : 1
            readonly property alias bubbleForTest: bubble
            readonly property bool barUpForTest: actions.shown
            function focusReactions() { actions.made = true; (actions.item as HoverBar).focusReactions() }
            // The keyboard (root.messageKey): the message takes the focus,
            // its ring around the bubble (or the row), its bar up.
            Keys.onPressed: e => root.messageKey(msg, e)
            // (The Loader is a focus scope: true while its bar, or its
            // ···, has the keyboard.)
            readonly property bool barFocused: !!actions.item && actions.activeFocus
            readonly property bool selfFocused: activeFocus && Window.activeFocusItem === msg
            function openKeyMenu() { if (!msg.isRow && !msg.modelData.deleted) msgHost.openMessageMenu(msg.modelData, bubble, true, 0, bubble.height, "chat", true) }
            // Teams' message: a group named by its sender, text and time.
            Accessible.role: Accessible.Grouping
            Accessible.focusable: true
            Accessible.name: isRow ? (rowLoader.item ? rowLoader.item.spoken : "") : [modelData.sender || "", modelData.deleted ? qsTr("This message has been deleted.") : (modelData.text || ""), root.stamp(modelData.time)].filter(x => x).join(", ")
            // (A control or call row as shown, for the harness.)
            function rowForTest() { return { kind: modelData.kind, event: modelData.event ? modelData.event.kind : "", state: modelData.call_state || "", time: isCall || recordingRow ? root.stamp(modelData.time) : "", text: rowLoader.item ? rowLoader.item.label : "", attendance: attendanceCard } }
            readonly property bool reactionsFocused: !!actions.item && (actions.item as HoverBar).activeFocus
            // In channels every post is a left-aligned card, yours included.
            readonly property bool mine: modelData.mine && !root.postsLayout
            readonly property bool isCall: modelData.kind === "call"
            // Teams' control messages (someone added, renamed, left…).
            readonly property bool isEvent: modelData.kind === "event"
            readonly property bool appAdded: isEvent && !!modelData.event && modelData.event.kind === "AddCustomApp"
            // Meeting recording rows (Teams: the time first, like call rows).
            readonly property bool recordingRow: isEvent && !!modelData.event && modelData.event.kind.indexOf("Recording") === 0
            readonly property bool isRow: isCall || isEvent
            readonly property var reactions: modelData.reactions || []
            // Being edited in place (Teams: the compose replaces the bubble,
            // 172 in from the list's start and 72 from its end).
            readonly property bool editingThis: root.editingId.length > 0 && root.editingId === modelData.id
            width: list.width
            // Grouped messages (same sender, within minutes) drop the
            // name/time line and avatar, and sit 2 px under the previous.
            readonly property bool grouped: modelData.grouped === true
            // Teams' send states for your messages: pending (Sending /
            // Retrying) shows the Circle icon; failed shows its text over the
            // bubble, a red bubble, Retry and Delete to its left.
            readonly property bool sendPending: modelData.send_state === "sending" || modelData.send_state === "retrying"
            readonly property bool sendFailed: modelData.send_state === "failed"
            // The name line shows for a failed message even within a group.
            // (A message whose delete failed shows it on its name line.)
            readonly property bool deleteFailed: root.deleteFailedIds[modelData.id] === true && !modelData.deleted
            readonly property bool showMeta: (!grouped || sendFailed || deleteFailed) && !isRow && !scheduledMsg
            // The "Last read" line, then the day divider, sit above the message.
            readonly property int dividerH: (modelData.dayDivider ? 30 : 0) + (modelData.lastRead ? 28 : 0)
            // Control and call rows sit flush, as in Teams (28 / 36 px rows).
            readonly property int topPad: dividerH + (isRow ? 0 : grouped ? 2 : 12)
            // A grouped message that was edited: Teams puts "Edited" (12 px
            // #616161) over its bubble, 2 under the group's previous one and
            // 2 above its own (Teams desktop 26334, TASK-0701; 3 on the web,
            // OST TEST 126's results, edited by Polls).
            readonly property bool groupedEdited: !root.compact && !isRow && !showMeta && grouped && modelData.edited === true && !modelData.deleted
            // A grouped message's status bar without "Edited": its Saved and
            // reminder icons (16 px) on a line of their own, 2 under the
            // message before and 2 above the bubble (Teams on the web,
            // 2026-11-27).
            // A grouped important or urgent message: Teams desktop 26334 puts
            // its IMPORTANT / URGENT label (12 px semibold #D13438) on that
            // line, end-aligned with your bubble, 2 under the message before
            // and 2 above its own (TASK-0709).
            readonly property bool groupedImportant: !root.compact && !isRow && !showMeta && grouped && !modelData.deleted
                && (modelData.importance === "high" || modelData.importance === "urgent")
            readonly property bool groupedIcons: !root.compact && !isRow && !showMeta && grouped && !modelData.deleted && !groupedEdited
                && (modelData.saved === true || (modelData.reminder_due || 0) > 0)
            readonly property int bubbleY: root.compact && !isRow ? topPad + (showMeta ? 26 : 2) : topPad + (groupedEdited ? 18 : groupedIcons || groupedImportant ? 18 : !showMeta || isCall ? 0 : meta.height + 2)
            // A thread starter's replies line (Threads layout), 28 tall.
            readonly property real threadLineH: root.threadsLayout && (modelData.thread_replies || 0) > 0 ? 30 : 0
            // A thread pane's "{N} replies" divider under its first message
            // (Teams: a 28 tall item, the 12 px label 12 down).
            readonly property real repliesDivH: root.threadPane && root.threadRepliesDivider && modelData.id === root.threadRoot && repliesCount > 0 ? 28 : 0
            readonly property int repliesCount: root.threadReplies
            // A reply also sent to the channel: "Replied in thread: {first
            // message}" in the channel, "Also sent to channel" in the thread.
            readonly property bool scheduledMsg: !!modelData.scheduled_at
            readonly property string sharedHead: !modelData.shared_in_main || modelData.id === modelData.root_id ? ""
                : root.threadsLayout ? "thread" : root.threadPane ? "channel" : ""
            // Teams' Attendance card under an ended meeting (28 down, 49.3).
            // Teams' recap card (the call's recordings or transcript) takes
            // the place of the attendance card: the row 28, the card 14
            // under it, 162 tall.
            readonly property bool recapCard: isCall && modelData.call_state === "ended" && !!modelData.recap
            readonly property bool attendanceCard: isCall && !recapCard && root.showsAttendanceCard(modelData)
            // (A control row whose text wraps, in a narrow pane, grows; a
            // call row by what its text takes over one 16 px line, its
            // cards moving down with it, TASK-0785.)
            readonly property real rowTextH: rowLoader.item ? rowLoader.item.rowHeight : 0
            readonly property real callExtra: isCall ? Math.max(0, rowTextH - 16) : 0
            height: isRow ? topPad + (isCall ? (recapCard ? 28 + 14 + 162 : attendanceCard ? 28 + 49.3 : 36) + callExtra : Math.max(28, rowTextH + (root.paneRows ? 8 : 12)))
                : editingThis ? topPad + (editLoader.item ? (editLoader.item as ComposeBox).height : 0)
                : bubbleY + bubble.height + (reactions.length > 0 ? reactionRow.height - 4.3 + 4 : 0) + threadLineH + repliesDivH
            readonly property real bubbleHeight: bubble.height
            readonly property int maxBubble: root.postsLayout ? Math.min(900, list.width - 144) : root.compact ? list.width - 64 - root.gutR
                // Teams' max-width: calc(100% - 198px) from 720, -142 from
                // 480, -70 (yours -66) under, of the column; others' with no
                // picture -158 / -118 / -54 (yours keep the same edge with or
                // without their status icon).
                : root.colWidth - (msg.mine ? (list.width >= 720 ? 198 : list.width >= 480 ? 142 : 66)
                    : root.noAvatars || root.oneOnOneNarrow ? (list.width >= 720 ? 158 : list.width >= 480 ? 118 : 54)
                    : (list.width >= 720 ? 198 : list.width >= 480 ? 142 : 70))

            // Measured from Teams: the label's centre 22 px below the
            // previous message, 28 px above the next header's.
            Loader {
                active: !!msg.modelData.dayDivider
                // (Under the "Last read" line when both are there: Teams puts
                // the line above the date divider, testpc1 2026-12-09.)
                y: (msg.modelData.lastRead ? 28 : 0) + 22 - height / 2
                anchors.horizontalCenter: parent.horizontalCenter
                sourceComponent: Text {
                textFormat: Text.PlainText
                text: msg.modelData.dayDivider || ""
                font.family: root.th.font; font.pixelSize: root.th.small
                color: root.th.textSecondary
                Accessible.role: Accessible.Separator
                }
            }
            // (The parts below that few rows show are made only for the
            // rows that show them: a row costs what it shows, TASK-0515.)
            Loader {
                active: msg.modelData.lastRead === true
                y: 0
                x: root.gutContent; width: parent.width - root.gutContent - root.gutR; height: 28
                sourceComponent: Item {
                // Teams' last-read-line (497560): a brand Fluent Divider,
                // 12/16 bold BrandForeground1 text between BrandStroke1
                // lines that stop 20.5 short of it (measured 2026-11-10 and
                // on the web 2026-12-09); white in High contrast. A heading
                // (role=heading, aria-level 3) for screen readers. Its item
                // is 28 tall: the text 12 down (its margin-top), the rules
                // through the text's middle (measured on the web
                // 2026-12-09: 20 under the bubble above, the next bubble 58).
                readonly property color ink: root.th.pick("#5B5FC7", "#7F85F5", "#FFFFFF")
                Rectangle {
                    y: 20
                    x: 0; width: lastReadText.x - 20.5; height: Math.max(0.67, 1 / Screen.devicePixelRatio); color: parent.ink
                }
                Text {
                    id: lastReadText
                    anchors.horizontalCenter: parent.horizontalCenter; y: 12
                    text: qsTr("Last read")
                    font.family: root.th.font; font.pixelSize: 12; font.weight: Font.Bold
                    lineHeight: 16; lineHeightMode: Text.FixedHeight
                    color: parent.ink
                }
                Rectangle {
                    y: 20
                    x: lastReadText.x + lastReadText.width + 20.5
                    width: parent.width - x; height: Math.max(0.67, 1 / Screen.devicePixelRatio); color: parent.ink
                }
                Accessible.role: Accessible.Heading
                Accessible.name: qsTr("Last read")
                }
            }

            // Call events: an icon, the time and "Call ended 3m 9s" / "Call missed".
            // Teams' control and call rows (measured): a 20 px icon at x 38 and
            // y 8 in NeutralForeground3, the 12 px text from x 72, y 10. A
            // call row reads time, then "Call ended" and the bold duration
            // ({h}h {m}m {s}s, zero parts left out); a missed call has none.
            Loader {
                id: rowLoader
                active: msg.isRow
                sourceComponent: Item {
                id: rowItem
                readonly property string label: rowLabel.rowText
                // What a screen reader reads: the text as shown (theme.plain
                // only for markup: a plain text's "<" is its own, TASK-1109).
                readonly property string spoken: rowLabel.textFormat === Text.PlainText ? rowLabel.rowText : root.th.plain(rowLabel.rowText)
                // (Pane rows: 20 a line, whatever the text's format; rich
                // text's first line is 16, the others 20, and its lineCount
                // reads 1.)
                readonly property real rowHeight: root.paneRows && rowLabel.textFormat === Text.RichText ? rowLabel.height + 4 : callRow.height
            FluentIcon {
                x: root.rowIconX; y: msg.topPad + 8
                size: 20
                // A meeting chat's calls are meetings (Teams: the video icon).
                name: msg.isCall ? (msg.modelData.call_huddle || root.isMeetingChat ? "video-20" : msg.modelData.call_state === "missed" ? "call-missed-20" : "call-20")
                    : ({ AddMember: "person-add-20", SelfJoined: "person-add-20", DeleteMember: "person-arrow-left-20", TopicUpdate: "edit-20", ModalityUpdate: "edit-20",
                         PictureUpdate: "person-circle-20", MemberJoined: "calendar-add-20", LobbyJoined: "calendar-add-20", MemberLeft: "person-arrow-left-20",
                         MeetingPolicyUpdated: "error-circle-20",
                         MemberRenamed: "person-edit-20", AddCustomApp: "apps-20", AgentAdded: "apps-20", DeleteCustomApp: "apps-20",
                         RecordingStarted: "record-20", RecordingStopped: "record-stop-20", RecordingSaved: "cloud-arrow-up-20",
                         Transcript: "slide-text-20", NotesCreated: "document-edit-20", RetentionDeleted: "chat-20",
                         ShowChatHistory: "eye-20" })[msg.modelData.event ? msg.modelData.event.kind : ""] || "person-add-20"
                // Recording started is brand (Teams).
                color: msg.recordingRow && msg.modelData.event.kind === "RecordingStarted" ? root.th.brand : root.th.textSecondary
            }
            Row {
                id: callRow
                objectName: "callRow"
                // (Pane rows: Teams' 20 px line box starts 8 down with the
                // text centred in it; Qt draws a fixed line's text at its
                // top, and rich text's first line at its own height, so the
                // text goes 10 down, rich text 7, to land on Teams' glyphs.)
                x: root.gutContent; y: msg.topPad + (root.paneRows && rowLabel.textFormat === Text.RichText ? 7 : 10)
                spacing: 12
                // A call row's screen reader text (Teams 121919 `$a`):
                // "Call ended at 3:04 PM after 2 minutes 6 seconds"; a
                // missed call, its text alone (TASK-0616).
                Accessible.role: Accessible.StaticText
                Accessible.name: msg.isCall ? root.callRowAria(msg.modelData, rowLabel.text) : rowItem.spoken
                Text {
                    id: rowStamp
                    visible: msg.isCall || msg.recordingRow
                    textFormat: Text.PlainText
                    text: root.stamp(msg.modelData.time)
                    font.family: root.th.font; font.pixelSize: root.th.small
                    lineHeight: root.paneRows ? 20 : 1; lineHeightMode: root.paneRows ? Text.FixedHeight : Text.ProportionalHeight
                    color: root.th.textSecondary
                }
                Text {
                    id: rowLabel
                    // (Beside the time when the row shows one: the text
                    // wraps in what's left of the row, TASK-0785.)
                    width: Math.min(implicitWidth, msg.width - root.gutContent - root.gutR - (rowStamp.visible ? rowStamp.implicitWidth + callRow.spacing : 0))
                    wrapMode: Text.Wrap
                    // Unverified visitors' names carry Teams' 16 px badge.
                    readonly property var unverified: msg.isEvent && msg.modelData.event ? (msg.modelData.event.unverified || []) : []
                    // The people it names are Teams' persona buttons: not
                    // bold, the row's colour, opening their profile card
                    // (Teams desktop, OST perf chat 18; TASK-0616).
                    readonly property var people: msg.isEvent && msg.modelData.event ? (msg.modelData.event.people || []) : []
                    // The chat's Notes row: its "Notes" opens the Notes tab
                    // (Teams' FileAdd row, an inline link in the row's colour).
                    readonly property bool notesRow: msg.isEvent && !!msg.modelData.event && msg.modelData.event.kind === "NotesCreated"
                    // Teams' retention notice, its Learn more a link
                    // (121919 `ra`; the "Federated" text in a chat with
                    // people outside the org).
                    readonly property bool retentionRow: msg.isEvent && !!msg.modelData.event && msg.modelData.event.kind === "RetentionDeleted"
                    readonly property bool hiddenHistoryRow: msg.isEvent && !!msg.modelData.event && msg.modelData.event.kind === "ShowChatHistory"
                    textFormat: msg.recordingRow || unverified.length > 0 || people.length > 0 || notesRow || retentionRow || hiddenHistoryRow ? Text.RichText : msg.isCall || msg.appAdded ? Text.StyledText : Text.PlainText
                    linkColor: root.th.brandForeground1
                    // A saved recording's "Remove expiration" opens it (Teams
                    // opens its player's About panel, which is web content).
                    onLinkActivated: link => {
                        const who = link.startsWith("ost:person:") ? rowLabel.people[Number(link.slice(11))] : null
                        if (who) { if (root.th.hoverCard) root.th.hoverCard.close(); Backends.core.requestProfile(who.mri, who.name || "", "") }
                        else if (link === "ost:notes-tab") root.tab = "Notes"
                        else if (link === "ost:show-history") root.showHiddenHistory()
                        else Backends.core.openExternal(link)
                    }
                    onLinkHovered: link => {
                        const who = link.startsWith("ost:person:") ? rowLabel.people[Number(link.slice(11))] : null
                        if (!root.th.hoverCard) return
                        if (who) root.th.hoverCard.hoverEnter(who.mri, rowLabel, who.name); else root.th.hoverCard.hoverLeave()
                    }
                    HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
                    readonly property string rowText: {
                        if (msg.recordingRow) {
                            const e = msg.modelData.event
                            const t = root.escapeHtml(msg.modelData.text)
                            return e.kind === "RecordingSaved" && e.value && e.link ? t + " <a href=\"" + root.th.esc(e.link) + "\" style=\"text-decoration: none; color: " + root.th.brandForeground1 + "\">" + qsTr("Remove expiration", "messaging:kads6v9uz") + "</a>" : t
                        }
                        // "{name} added <b>{app}</b> here." (Teams bolds the app).
                        if (msg.appAdded) {
                            const t = msg.modelData.text, v = msg.modelData.event.value, i = t.lastIndexOf(v)
                            return root.escapeHtml(t.slice(0, i)) + "<b>" + root.escapeHtml(v) + "</b>" + root.escapeHtml(t.slice(i + v.length))
                        }
                        if (msg.isEvent && (unverified.length > 0 || people.length > 0)) {
                            const badge = "&nbsp;<img src=\"../assets/icons/person-unverified-16-" + (root.th.dark ? "dark" : "light") + ".svg\" width=\"16\" height=\"16\" style=\"vertical-align: middle\">"
                            if (people.length > 0)
                                return HtmlText.personLinks(msg.modelData.text, people, root.escapeHtml, "text-decoration: none; color: " + root.th.textSecondary, n => unverified.indexOf(n) >= 0 ? badge : "")
                            // (Each name is found in the text before it is
                            // escaped: never inside a badge put in already.)
                            return HtmlText.afterNames(msg.modelData.text, unverified, root.escapeHtml, badge)
                        }
                        if (retentionRow) {
                            const learn = "<a href=\"https://go.microsoft.com/fwlink/?linkid=2099839\" style=\"text-decoration: none; color: " + root.th.brandForeground1 + "\">" + qsTr("Learn more") + "</a>"
                            return (root.externalChat ? qsTr("Older messages were deleted due to an org's retention policy. %1") : qsTr("We've deleted older messages due to your org's retention policy. %1")).arg(learn)
                        }
                        if (hiddenHistoryRow) return "<a href=\"ost:show-history\" style=\"text-decoration: none; font-size: 14px; font-weight: 600; color: " + root.th.textStrong + "\">" + qsTr("Show hidden chat history", "messaging:k8496m4tq") + "</a>"
                        if (notesRow) return qsTr("%1 have been created in this chat.", "messaging:kctkghgyc").arg("<a href=\"ost:notes-tab\" style=\"text-decoration: none; color: " + root.th.textSecondary + "\">" + qsTr("Notes", "messaging:k9lem59qr") + "</a>")
                        if (msg.isEvent) return msg.modelData.text
                        // Meet now (Teams: "You started a meeting." /
                        // "{{initiator}} started a meeting.", then
                        // "Meeting ended" with the duration).
                        // An event's or meeting's group chat (Teams' backroom
                        // chat, measured 2026-11-20 in "Event group: OST TEST
                        // 217 town hall 2"): "{title} has started." and
                        // "{title} has ended. {duration}".
                        const brTitle = root.backroom ? root.escapeHtml(root.chatTopic || root.chatName) : ""
                        if (brTitle && msg.modelData.call_state === "started")
                            return root.backroom === "event" ? qsTr("%1 has started.", "messaging:k15ntfp7n").arg(brTitle) : qsTr("%1 has started.", "messaging:kd3dbdxsw").arg(brTitle)
                        // A meeting chat's start (Teams' calling_meeting_started).
                        if (root.meetingStartRow(msg.modelData)) return qsTr("Meeting started", "messaging:k3eqdu5b0")
                        if (msg.modelData.call_state === "started")
                            return msg.mine ? qsTr("You started a meeting.") : qsTr("%1 started a meeting.").arg(root.escapeHtml(msg.modelData.sender || root.memberName(msg.modelData.sender_mri) || qsTr("Someone")))
                        if (msg.modelData.call_state === "missed") return qsTr("Call missed")
                        const s = msg.modelData.call_seconds
                        // Teams leaves out whole days ("d.hh:mm:ss" reads as
                        // its hours): a 25h 28m meeting shows "1h 28m 28s".
                        // Teams' tmp_calling_duration_mf ("11m", "11Min.", "١١د").
                        const parts = root.escapeHtml(Backends.core.durationText("call", s))
                        // A meeting chat says "Meeting ended: {duration}" (seen in OST
                        // calendar test on winpc, 2026-11-10).
                        if (brTitle) return (root.backroom === "event" ? qsTr("%1 has ended.", "messaging:kqok16p0").arg(brTitle) : qsTr("%1 has ended.", "messaging:k3flolqwp").arg(brTitle)) + "&nbsp;<b>" + parts + "</b>"
                        if (root.isMeetingChat) return qsTr("Meeting ended:") + "&nbsp;<b>" + parts + "</b>"
                        return (msg.modelData.call_huddle ? qsTr("Meeting ended", "messaging:k1wmbpk3x") : qsTr("Call ended", "messaging:k4276a36f")) + "&nbsp;<b>" + parts + "</b>"
                    }
                    // In the meeting chat pane the text sits on a 20 px line (rich text
                    // takes it as a block's CSS line-height).
                    text: root.paneRows && textFormat === Text.RichText ? "<div style=\"line-height: 20px\">" + rowText + "</div>" : rowText
                    lineHeight: root.paneRows ? 20 : 1; lineHeightMode: root.paneRows ? Text.FixedHeight : Text.ProportionalHeight
                    font.family: root.th.font; font.pixelSize: root.th.small
                    color: root.th.textSecondary
                }
            }
                }
            }

            Loader {
                active: msg.attendanceCard
                x: root.gutContent; y: msg.topPad + 28 + msg.callExtra
                sourceComponent: AttendanceCard { onClicked: root.openAttendance(msg.modelData.call_id) }
            }
            Loader {
                active: msg.recapCard
                x: root.gutContent; y: msg.topPad + 28 + 14 + msg.callExtra
                sourceComponent: RecapCard {
                    width: Math.min(646, list.width - root.gutContent - 32)
                    // Teams: a group chat with a topic (an event group) is titled by its
                    // topic, a meeting by its subject.
                    recap: root.backroom && root.chatTopic ? Object.assign({}, msg.modelData.recap, { subject: root.chatTopic }) : msg.modelData.recap
                    fallbackTitle: root.chatTopic || root.chatName
                    // Teams: Highlights for a town hall's or webinar's
                    // organizers (its event group chat's creator here).
                    highlights: root.backroom === "event" && root.chatIsCreator
                    onOpenRecap: t => root.openRecap(msg.modelData, recap, t)
                    onOpenHighlights: root.openEventHighlights(recap.subject || root.chatTopic || root.chatName, new Date(recap.start || 0).getTime())
                    onShare: anchor => root.openRecapShare(msg.modelData, recap, anchor)
                }
            }
            Rectangle {
                visible: root.compact && msg.mine && !msg.grouped && !msg.isRow
                x: 4; y: msg.topPad + 10; width: 2; height: 32; radius: 1
                color: root.th.brand
            }
            Loader {
                // (None on a message deleted by an admin or for data
                // spillage: Teams' `_p`, TASK-0615.)
                active: (!msg.mine || root.compact) && !msg.grouped && !msg.isRow && !root.noAvatars && !root.oneOnOneNarrow && !root.selecting && !msg.modelData.admin_deleted
                // (1.8 under the bubble's top: Teams' avatar column,
                // measured on the web and on testpc1 2026-12-09.)
                x: root.compact ? 16 : root.gutL; y: root.compact ? msg.topPad + 8 : msg.bubbleY + 1.8
                sourceComponent: Avatar {
                size: root.compact ? 36 : root.width < 480 ? 28 : 32; name: msg.modelData.sender
                photoId: (msg.modelData.sender_mri || "") + (msg.modelData.sender_app ? "#" + msg.modelData.sender_app : "")
                // A bot: its app's icon in a square with 4 px corners (Teams).
                // An AI agent (a Channel Agent): its logo in a circle on
                // NeutralBackground2, with "Available" (Teams' agent-avatar,
                // measured on winpc 2026-11-21).
                square: String(msg.modelData.sender_mri || "").startsWith("28:") && !msg.modelData.ai_agent
                squareRadius: 4
                photoBackground: msg.modelData.ai_agent ? root.th.pick("#FAFAFA", "#1F1F1F", "#000000") : "transparent"
                opensProfile: !square && !msg.modelData.ai_agent
                // Teams shows the sender's presence on message avatars too,
                // in group and meeting chats as in a one-on-one.
                presence: root.senderPresence(msg.modelData)
                }
            }
            Loader {
                active: (msg.groupedEdited || msg.groupedIcons || msg.groupedImportant) && !msg.editingThis
                x: msg.mine ? bubble.x + bubble.width - width : bubble.x
                y: msg.topPad
                sourceComponent: Row {
                height: 16; spacing: 4
                Text {
                    visible: msg.groupedEdited
                    height: 16
                    text: qsTr("Edited")
                    font.family: root.th.font; font.pixelSize: root.th.small
                    color: root.th.textSecondary
                    HoverHandler { id: groupedEditedHover }
                    ToolTip.visible: groupedEditedHover.hovered
                    ToolTip.delay: 500
                    ToolTip.text: root.editedTip(msg.modelData)
                }
                Text {
                    visible: msg.groupedImportant
                    height: 16; verticalAlignment: Text.AlignVCenter
                    textFormat: Text.PlainText
                    text: msg.modelData.importance === "urgent" ? qsTr("Urgent").toUpperCase() : qsTr("IMPORTANT")
                    font.family: root.th.font; font.pixelSize: root.th.small; font.weight: Font.DemiBold
                    color: root.th.redForeground3
                    Accessible.role: Accessible.StaticText
                    Accessible.name: msg.modelData.importance === "urgent" ? qsTr("Urgent message.") : qsTr("Important message.")
                }
                MessageStatusIcons { message: msg.modelData }
                }
            }
            // Name line: [failed text] sender, time, details. A failed
            // message's text replaces the details (Teams' statusMessage).
            Row {
                id: meta
                visible: msg.showMeta && !msg.editingThis
                y: root.compact ? msg.topPad + 9.3 : msg.topPad
                spacing: 8
                x: root.compact ? 64 : msg.mine ? msg.width - root.gutR - width : root.msgLeft
                // (A Row leaves out an inactive Loader, as it does a hidden
                // item: it has no size.)
                Loader {
                    active: msg.sendFailed
                    sourceComponent: Text {
                    textFormat: Text.PlainText
                    text: msg.modelData.send_note || ""
                    font.family: root.th.font; font.pixelSize: root.th.small
                    color: root.th.redForeground1
                    Accessible.role: Accessible.StaticText
                    Accessible.name: text
                    }
                }
                // Teams adds "Report a problem" to the 404 text
                // (CONVERSATION_DELETED; docs/spec/send-pipeline.md): OST's
                // feedback window, sent to OST's GitHub.
                Loader {
                    active: msg.sendFailed && msg.modelData.send_note === qsTr("Message didn't send. Check your connection or try again later.", "messaging:k15klm2m")
                    sourceComponent: Text {
                    text: qsTr("Report a problem")
                    font.family: root.th.font; font.pixelSize: root.th.small
                    font.underline: reportHover.hovered
                    color: root.th.brandLink
                    HoverHandler { id: reportHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: Backends.core.requestFeedback("problem", "Chat", "Message didn't send (CONVERSATION_DELETED)") }
                    Accessible.role: Accessible.Link
                    Accessible.name: text
                    }
                }
                Text {
                    id: metaText
                    // Compact: the name semibold in NeutralForeground1, as Teams.
                    textFormat: root.compact ? Text.StyledText : Text.PlainText
                    // (An AI agent's name stands alone: its tag and the time
                    // follow as their own items.)
                    readonly property bool agentTag: !!msg.modelData.ai_agent && !root.compact && !msg.mine
                    // (Someone on Teams free: Teams' external glyph after the
                    // name, then the time.)
                    readonly property bool externalTag: !msg.modelData.ai_agent && !root.compact && !msg.mine && !root.personal && Mri.isConsumer(msg.modelData.sender_mri)
                    text: agentTag || externalTag ? root.senderLabel(msg.modelData)
                        : root.compact
                        ? "<b><font color=\"" + root.th.text + "\">" + root.th.esc(root.senderLabel(msg.modelData)) + "</font></b>&nbsp;&nbsp;" + root.stamp(msg.modelData.time) + (msg.modelData.edited && !msg.sendFailed ? "&nbsp;&nbsp;&nbsp;" + qsTr("Edited") : "") + (root.cardUpdated(msg.modelData.id) ? "&nbsp;&nbsp;&nbsp;" + qsTr("Updated") : "")
                        : (msg.mine ? "" : root.senderLabel(msg.modelData) + "  ") + root.stamp(msg.modelData.time)
                        + (msg.modelData.edited && !msg.sendFailed ? "   " + qsTr("Edited") : "")
                        + (root.cardUpdated(msg.modelData.id) ? "   " + qsTr("Updated") : "")
                    font.family: root.th.font; font.pixelSize: root.th.small
                    color: root.th.textSecondary
                    // The sender's name opens their profile card, as in Teams.
                    readonly property bool person: (!msg.mine || root.compact) && (msg.modelData.sender_mri || "").indexOf("8:orgid:") === 0
                    // (Made only for a person's name, over the whole line.)
                    Loader {
                        active: metaText.person
                        anchors.fill: parent
                        sourceComponent: Item {
                    TextMetrics { id: senderMetrics; font: metaText.font; text: msg.modelData.sender || "" }
                    HoverHandler { id: senderHover; cursorShape: senderHover.point.position.x <= senderMetrics.advanceWidth ? Qt.PointingHandCursor : Qt.ArrowCursor }
                    TapHandler { onTapped: ev => { if (ev.position.x <= senderMetrics.advanceWidth) { if (root.th.hoverCard) root.th.hoverCard.close(); Backends.core.requestProfile(msg.modelData.sender_mri, msg.modelData.sender || "", "") } } }
                    // Hovering the name opens the compact card, as in Teams.
                    Item {
                        id: senderSpot
                        width: senderMetrics.advanceWidth; height: parent.height
                        HoverHandler {
                            onHoveredChanged: if (root.th.hoverCard) { if (hovered) root.th.hoverCard.hoverEnter(msg.modelData.sender_mri, senderSpot, msg.modelData.sender); else root.th.hoverCard.hoverLeave() }
                        }
                    }
                        }
                    }
                    // The time's tooltip (Teams' <time title>, TASK-0614):
                    // "Today at 3:04 PM", "Yesterday at …", "Friday,
                    // December 4, 2026 11:25 PM"; screen readers get the
                    // same with a full stop (its aria-label).
                    readonly property string longStamp: root.th.messageStampLong(msg.modelData.time)
                    Accessible.role: Accessible.StaticText
                    Accessible.name: agentTag || externalTag ? root.senderLabel(msg.modelData)
                        : (msg.mine && !root.compact ? "" : root.senderLabel(msg.modelData) + " ") + longStamp + "."
                    Loader {
                        active: !metaText.agentTag && !metaText.externalTag
                        sourceComponent: Item {
                            id: timeSpot
                            readonly property string before: root.compact || !msg.mine ? root.senderLabel(msg.modelData) : ""
                            TextMetrics { id: beforeMetrics; font.family: metaText.font.family; font.pixelSize: metaText.font.pixelSize; font.weight: root.compact ? Font.Bold : Font.Normal; text: timeSpot.before }
                            TextMetrics { id: gapMetrics; font: metaText.font; text: timeSpot.before ? "  " : "" }
                            TextMetrics { id: timeMetrics; font: metaText.font; text: root.stamp(msg.modelData.time) }
                            x: beforeMetrics.advanceWidth + gapMetrics.advanceWidth
                            width: timeMetrics.advanceWidth; height: metaText.height
                            HoverHandler { id: timeHover }
                            ToolTip.visible: timeHover.hovered
                            ToolTip.delay: 500
                            ToolTip.text: metaText.longStamp
                            // "Edited", 3 spaces after the time: its tooltip.
                            TextMetrics { id: editedGap; font: metaText.font; text: "   " }
                            TextMetrics { id: editedMetrics; font: metaText.font; text: qsTr("Edited") }
                            Item {
                                visible: msg.modelData.edited === true && !msg.sendFailed
                                x: timeMetrics.advanceWidth + editedGap.advanceWidth
                                width: editedMetrics.advanceWidth; height: parent.height
                                HoverHandler { id: editedHover }
                                ToolTip.visible: editedHover.hovered
                                ToolTip.delay: 500
                                ToolTip.text: root.editedTip(msg.modelData)
                            }
                        }
                    }
                }
                // Teams' "AI agent" tag on an AI bot's messages (its
                // message-disclaimer, measured on winpc 2026-11-21: 10 px
                // NeutralForeground3 in a 17.3 tall outline, radius 4, 2 px
                // padding, 4 after the name; the tooltip "AI-generated
                // content may be incorrect"), then the time.
                Loader {
                    active: metaText.agentTag
                    sourceComponent: Item {
                    width: agentTagBox.width - 4; height: 16
                    Rectangle {
                        id: agentTagBox
                        x: -4; y: -0.65
                        width: agentTagText.implicitWidth + 4 + 1.34; height: 17.3; radius: 4
                        color: "transparent"
                        border.width: 0.67; border.color: root.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF")
                        Text { id: agentTagText; anchors.centerIn: parent; text: qsTr("AI agent", "messaging:k6gdrts20"); font.family: root.th.font; font.pixelSize: 10; color: root.th.textSecondary }
                        HoverHandler { id: agentTagHover }
                        ToolTip.visible: agentTagHover.hovered; ToolTip.delay: 500
                        ToolTip.text: qsTr("AI-generated content may be incorrect", "messaging:kd2tqw453")
                        Accessible.role: Accessible.StaticText; Accessible.name: agentTagText.text
                    }
                    }
                }
                // Teams' external glyph after a Teams free sender's name
                // (people-error 16, NeutralForeground3, measured on testpc2
                // 2026-11-27).
                Loader {
                    active: metaText.externalTag
                    anchors.verticalCenter: metaText.verticalCenter
                    sourceComponent: FluentIcon {
                    name: "people-error-16-filled"; size: 16
                    color: root.th.textSecondary
                    Accessible.role: Accessible.StaticText
                    Accessible.name: qsTr("External")
                    }
                }
                Loader {
                    active: metaText.agentTag || metaText.externalTag
                    sourceComponent: Text {
                    id: agentMeta
                    textFormat: Text.PlainText
                    text: root.stamp(msg.modelData.time) + (msg.modelData.edited ? "   " + qsTr("Edited") : "") + (root.cardUpdated(msg.modelData.id) ? "   " + qsTr("Updated") : "")
                    font.family: root.th.font; font.pixelSize: root.th.small
                    color: root.th.textSecondary
                    Accessible.role: Accessible.StaticText
                    Accessible.name: metaText.longStamp + "."
                    TextMetrics { id: agentTimeMetrics; font: agentMeta.font; text: root.stamp(msg.modelData.time) }
                    TextMetrics { id: agentEditedMetrics; font: agentMeta.font; text: qsTr("Edited") }
                    TextMetrics { id: agentGapMetrics; font: agentMeta.font; text: "   " }
                    Item {
                        width: agentTimeMetrics.advanceWidth; height: parent.height
                        HoverHandler { id: agentTimeHover }
                        ToolTip.visible: agentTimeHover.hovered
                        ToolTip.delay: 500
                        ToolTip.text: metaText.longStamp
                    }
                    // "Edited": its tooltip, as on other messages (agy on #359).
                    Item {
                        visible: msg.modelData.edited === true
                        x: agentTimeMetrics.advanceWidth + agentGapMetrics.advanceWidth
                        width: agentEditedMetrics.advanceWidth; height: parent.height
                        HoverHandler { id: agentEditedHover }
                        ToolTip.visible: agentEditedHover.hovered
                        ToolTip.delay: 500
                        ToolTip.text: root.editedTip(msg.modelData)
                    }
                    }
                }
                // Teams' "Delete failed" (436560 `Q`, data-tid
                // message-delete-failed-title): small error text with the
                // ErrorCircle icon, its tooltip the same (TASK-0616).
                Loader {
                    active: msg.deleteFailed
                    anchors.verticalCenter: metaText.verticalCenter
                    sourceComponent: Row {
                    spacing: 4
                    FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "error-circle-12"; size: 12; color: root.th.redForeground1 }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.PlainText
                        text: qsTr("Delete failed")
                        font.family: root.th.font; font.pixelSize: root.th.small
                        color: root.th.redForeground1
                    }
                    HoverHandler { id: delFailHover }
                    ToolTip.visible: delFailHover.hovered
                    ToolTip.delay: 500
                    ToolTip.text: qsTr("Delete failed")
                    Accessible.role: Accessible.StaticText
                    Accessible.name: qsTr("Delete failed")
                    }
                }
                // Teams' delivery option label: IMPORTANT / URGENT, 12 px
                // semibold, RedForeground3, 8 after the time (measured).
                Loader {
                    active: msg.modelData.importance === "high" || msg.modelData.importance === "urgent"
                    sourceComponent: Text {
                    textFormat: Text.PlainText
                    text: msg.modelData.importance === "urgent" ? qsTr("Urgent").toUpperCase() : qsTr("IMPORTANT")
                    font.family: root.th.font; font.pixelSize: root.th.small; font.weight: Font.DemiBold
                    color: root.th.redForeground3
                    Accessible.role: Accessible.StaticText
                    Accessible.name: msg.modelData.importance === "urgent" ? qsTr("Urgent message.") : qsTr("Important message.")
                    }
                }
                // Teams' translation suggestion (Ask me before translating, or
                // the original of a message it auto-translated): "Translate |
                // Never translate German", 12 px BrandForeground1 links 8
                // apart around a 20 px NeutralStroke3 rule (measured).
                Loader {
                    active: (msg.modelData.suggest_translation || "") !== ""
                    sourceComponent: Row {
                    spacing: 8
                    Text {
                        id: suggestTranslate
                        text: qsTr("Translate")
                        font.family: root.th.font; font.pixelSize: root.th.small
                        font.underline: suggestTrHover.hovered
                        color: root.th.brand
                        HoverHandler { id: suggestTrHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: Backends.chat.translateMessage(msg.modelData.id, true) }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Translate")
                        Accessible.onPressAction: Backends.chat.translateMessage(msg.modelData.id, true)
                    }
                    Rectangle { width: 1; height: 20; y: suggestTranslate.y + 3.3; color: root.th.quoteBorder }
                    Text {
                        textFormat: Text.PlainText
                        text: qsTr("Never translate %1").arg(msg.modelData.suggest_translation_name || "")
                        font.family: root.th.font; font.pixelSize: root.th.small
                        font.underline: neverTrHover.hovered
                        color: root.th.brand
                        HoverHandler { id: neverTrHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.neverTranslate(msg.modelData.suggest_translation) }
                        Accessible.role: Accessible.Button
                        Accessible.name: text
                        Accessible.onPressAction: root.neverTranslate(msg.modelData.suggest_translation)
                    }
                    }
                }
                // Translated: Teams' icon with "Translated from …" (click: See
                // original message). Failed: the error icon and its text.
                Loader {
                    active: msg.modelData.translated === true
                    anchors.verticalCenter: parent.verticalCenter
                    sourceComponent: FluentIcon {
                    name: "translate-16"; size: 16; color: root.th.textSecondary
                    HoverHandler { id: trHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: Backends.chat.translateMessage(msg.modelData.id, false) }
                    Loader {
                        active: trHover.hovered
                        sourceComponent: ToolTip {
                            visible: true; delay: 500
                            y: -height - 4; padding: 8
                            background: FluentSurface { depth: 16; radius: 4 }
                            contentItem: Text { textFormat: Text.PlainText; text: msg.modelData.translated_from ? qsTr("Translated from %1").arg(msg.modelData.translated_from) : qsTr("Translated"); font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text }
                        }
                    }
                    Accessible.role: Accessible.Button
                    Accessible.name: msg.modelData.translated_from ? qsTr("Translated from %1").arg(msg.modelData.translated_from) : qsTr("Translated")
                    }
                }
                Loader {
                    active: msg.modelData.translation_failed === true
                    anchors.verticalCenter: parent.verticalCenter
                    sourceComponent: Row {
                    spacing: 4
                    FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "error-circle-20-filled"; size: 16; color: root.th.redForeground1 }
                    Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Failed to translate"); font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.redForeground1 }
                    }
                }
                // Saved by you and your reminder: Teams' magenta bookmark and
                // alarm at the line's end.
                Loader {
                    active: msg.modelData.saved === true || (msg.modelData.reminder_due || 0) > 0
                    anchors.verticalCenter: parent.verticalCenter
                    sourceComponent: MessageStatusIcons { message: msg.modelData }
                }
            }
            function editBoxForTest() { return editLoader.item }
            function hoverBarForTest() { actions.made = true; return actions.item }
            Loader {
                id: editLoader
                active: msg.editingThis
                x: 172; y: msg.topPad
                width: msg.width - root.gutR - 172
                sourceComponent: ComposeBox {
                    id: editBox
                    width: editLoader.width
                    editing: true
                    quote: msg.modelData.quote || null
                    // A scheduled message keeps its time ("Select Done to
                    // deliver on …"), which can be changed here.
                    scheduleAt: msg.modelData.scheduled_at || 0
                    onQuoteDismissed: quote = null
                    onEmojiRequested: a => root.openEmojiFor(editBox)
                    onSettingsRequested: root.openChatSettings()
                    // Teams' edit box also attaches files, makes a Loop
                    // component, sets the delivery option and records a
                    // clip (TASK-0263), all sent with Done.
                    chatTitle: root.chatTopic || root.chatName
                    editTeamId: root.teamId; editTeamName: root.teamName
                    deliveryOptions: !msg.scheduledMsg
                    // (No files or clips in a chat with someone on Teams
                    // free, as in the main box.)
                    filesAllowed: !root.externalChat || (root.personal && root.chatIsCreator)
                    picturesAllowed: !root.externalChat || root.chatIsCreator
                    canRecordClip: root.canRecordClips && !msg.scheduledMsg && !root.externalChat
                    onRecordClipRequested: clips.recordFor(editBox)
                    onClipRemoved: root.dropClip(editBox)
                    onClipRetry: root.retryClip(editBox)
                    onSubmit: {
                        if (msg.scheduledMsg) Backends.chat.editScheduled(msg.modelData.draft_id, msg.modelData.client_message_id || "", editBox.formattedText(), JSON.stringify(editBox.mediaInUse()), String(Math.round(editBox.scheduleAt)), editBox.quote ? JSON.stringify(editBox.quote) : "", editBox.editExtras())
                        else {
                            if (editBox.editWaiting) return
                            Backends.chat.editMessageWith(msg.modelData.id, editBox.formattedText(), editBox.quote ? JSON.stringify(editBox.quote) : "", JSON.stringify(editBox.mediaInUse()), editBox.editExtras())
                            editBox.editSent()
                        }
                        root.editingId = ""
                    }
                    onCancelled: { root.dropClip(editBox); root.editingId = "" }
                    Component.onCompleted: { setMessage(msg.modelData); focusEditor() }
                }
            }
            Rectangle {
                id: bubble
                visible: !msg.isRow && !msg.editingThis
                y: msg.bubbleY
                // The hover bar's region: the bubble, as Teams (TASK-0852).
                BubbleHover {
                    id: msgHover
                    messageId: msg.modelData.id || ""
                    zone: safeZone
                    bar: actions.item as Item
                }
                // Inline pictures, then GIFs and stickers.
                readonly property var imgs: (msg.modelData.images || []).concat(msg.modelData.media || [])
                readonly property bool imageOnly: imgs.length > 0 && msg.modelData.text === "Image"
                // A picture on its own, or big emoticons, show bare, without
                // the bubble (as in Teams).
                // A bot's card alone (OST TEST 126, Polls): Teams draws the card
                // itself, with no bubble around it.
                readonly property bool botCard: !msg.mine && !root.postsLayout && cards.length > 0 && !showBody
                    && (msg.modelData.files || []).length === 0 && (msg.modelData.images || []).length === 0 && String(msg.modelData.sender_mri || "").startsWith("28:")
                readonly property bool bare: (imageOnly || bigEmoticons || botCard) && !root.postsLayout
                // Teams 26334 (TASK-0701): the text 16 in from each side, 7
                // under the top and 9 over the bottom (a one-line bubble is
                // 36 tall, 38 apart in a run).
                // pad is the text's inset on the left, padR on the right.
                // (A meeting chat pane's bubbles, Teams 26334's
                // chat-pane-message inside a 1 px edge, 1008 x 712 on testpc2,
                // 2026-12-12: yours padding 6 11 8, so 12 each side; others'
                // 6 11 8 15, so 16 on the left and 12 on the right.)
                readonly property bool paneBubble: root.pane && root.isMeetingChat
                readonly property real pad: bare || root.compact ? 0 : paneBubble ? (msg.mine ? 12 : 16) : 16
                readonly property real padR: bare || root.compact ? 0 : paneBubble ? 12 : pad
                readonly property real padH: pad + padR
                readonly property var files: msg.modelData.files || []
                // The sender's link preview (Teams' url-preview, measured on
                // winpc 2026-11-15): 6 under the text, the bubble ending
                // 14.6 under it. Shown with Optional connected experiences
                // on and the messaging policy allowing previews.
                readonly property var urlPreview: msg.modelData.url_preview && !msg.modelData.deleted && root.previewsShown && files.length === 0 && cards.length === 0 && !hasPics ? msg.modelData.url_preview : null
                // Cards (Adaptive Cards rendered natively; Teams' frame).
                readonly property var cards: (msg.modelData.cards || []).filter(c => root.cardKinds.indexOf(c.content_type) >= 0)
                // Teams' app link card sits 15.67 in and the bubble ends 8.67
                // under it (measured, OST TEST 168a).
                readonly property bool linkCardFirst: cards.length > 0 && cards[0].link_card === true
                // A Loop component fills the bubble (Teams: 616.7 in a 648 bubble).
                readonly property bool loopCard: cards.some(c => c.content_type === "application/vnd.microsoft.card.fluidEmbedCard")
                readonly property real cardW: loopCard ? msg.maxBubble - 2 * 15.7
                    : list.width >= 720 ? (cards.some(c => c.content_type !== "application/vnd.microsoft.card.adaptive") ? 452 : 448) : 360
                // Text shows unless the message is only a picture, only files
                // or only cards.
                readonly property bool showBody: !imageOnly && !(inFlow && !(msg.modelData.html || "").length) && (msg.modelData.deleted || ((msg.modelData.text || "").length > 0 && !(cards.length > 0 && !(msg.modelData.html || "").length)))
                // Pictures where they were written, with the text between
                // them (Teams keeps the order): [{pic} | {html}].
                readonly property var flow: msg.modelData.flow || []
                readonly property bool inFlow: flow.length > 0
                readonly property bool endsInText: inFlow && flow[flow.length - 1].html !== undefined
                readonly property real picsEnd: picsTop + picsH
                readonly property string textStyle: "<style>a { color: " + root.th.link + "; text-decoration: none; } "
                    + ".mention { color: " + root.th.brandForeground1 + "; } "
                    + ".mention-me { color: " + root.th.mentionMe + "; font-weight: 700; } "
                    + "p, div, li, body { line-height: " + (bigEmoticons ? 50 : 20) + "px; -qt-line-height-type: fixed; } "
                    // Teams sets paragraphs with no space between them (a Channel
                    // Agent's welcome, measured 2026-11-21: <p>s 20 apart).
                    + "p { margin-top: 0px; margin-bottom: 0px; } "
                    // Measured (winpc, "OST TEST 70"): headings 18 light / 14 bold
                    // / 12 bold on 25.7 / 20 / 17.1 lines, 3 above and below;
                    // inline code Cascadia Mono in a box (CodeBoxes draws it,
                    // behind the text).
                    + "code { font-family: '" + root.th.mono + "'; } "
                    + "p.h1 { font-size: 18px; font-weight: 300; line-height: 26px; -qt-line-height-type: fixed; margin-top: 3px; margin-bottom: 3px; } "
                    + "p.h2 { font-size: 14px; font-weight: 700; line-height: 20px; -qt-line-height-type: fixed; margin-top: 3px; margin-bottom: 3px; } "
                    + "p.h3 { font-size: 12px; font-weight: 700; line-height: 17px; -qt-line-height-type: fixed; margin-top: 3px; margin-bottom: 3px; }</style>"
                // Teams' lines are 20 px; big emoticons (50 px) set their own.
                readonly property bool bigEmoticons: (msg.modelData.html || "").indexOf("width=\"50\" height=\"50\"") >= 0
                // Bigger text, headings, rules and tables set their own heights.
                readonly property bool richBody: /line-height:|<h[123]>|<hr|<table|<ol|<ul/.test(msg.modelData.html || "")
                readonly property real bodyH: !showBody ? 0 : bigEmoticons ? Math.max(1, body.lineCount) * 50 : richBody ? body.contentHeight : Math.max(1, body.lineCount) * 20
                // A quoted reply's card sits at the top (Teams desktop 26334:
                // 11 down, 53 tall, the text 4 under it; TASK-0701).
                // A Threads-layout message's subject (Teams: an h2, 18/600 on
                // a 25.7 line, 8 under it; measured "OST TEST 88").
                readonly property real subjectH: !root.postsLayout && (msg.modelData.subject || "").length > 0 ? 33.7 : 0
                readonly property real quoteShift: subjectH + (msg.modelData.quote ? 61
                    // A forward card sits 14.7 down; a note 4 under it, else
                    // the bubble ends 9 under it (Teams).
                    : msg.modelData.forward ? fwdCard.height + (showBody ? 12 : 8.4)
                    // The shared-reply line: 16 tall, 3.3 down, the text 8
                    // under it (Teams).
                    : msg.sharedHead ? 28
                    // "Sending on …": 12 px on a 17.1 line 6.6 down, the
                    // text 21.1 lower than usual (Teams).
                    : msg.scheduledMsg ? 21.1 : 0)
                // In a flow the text's own blank line sets the gap (Teams).
                readonly property real picsTop: showBody ? body.y + bodyH + (inFlow ? 0 : 8) : (bare ? 0 : 8)
                readonly property bool hasPics: imgs.length > 0 || inFlow
                // A code card spans the bubble (Teams).
                // (A plain <pre> box keeps the bubble's own width; only Teams'
                // code block card spans it, TASK-0711.)
                readonly property bool hasCode: flow.some(p => !!p.code && p.code.header !== false)
                readonly property real picsH: hasPics && pics.item ? (pics.item as Item).implicitHeight : 0
                // The text, pictures and an agent's command cards end here,
                // before and after the see-more cut.
                readonly property real rawEnd: hasPics ? picsEnd : body.y + bodyH
                readonly property real odslCardsH: !!odslCards.item && (odslCards.item as OdslCards).shown ? (odslCards.item as OdslCards).height : 0
                readonly property real textEnd: rawEnd + odslCardsH + seeExtra
                readonly property real filesTop: hasPics || showBody ? textEnd + 8 : 8
                // Measured: a card sits 8 under the bubble's top (or the text),
                // 17.3 in, and the bubble ends 10.7 under it.
                readonly property real cardsTop: botCard ? 0 : showBody ? textEnd + 8 : 8
                // A bot's suggested actions ("@agent") and its like / dislike
                // (Teams, a Channel Agent's welcome measured on winpc
                // 2026-11-21): a 31.3 row 8 under the text.
                readonly property var suggested: (msg.modelData.suggested || []).filter(a => a.kind !== "odsl")
                // Under whatever the message holds (a Channel Agent's answer
                // carries a quote and a Loop page too).
                readonly property bool hasActions: !msg.mine && !msg.modelData.deleted && !bare && !botCard
                    && (suggested.length > 0 || !!msg.modelData.feedback_loop || (!!actionsRow.item && (actionsRow.item as SuggestedActionsRow).shown))
                readonly property real actionsH: hasActions ? Math.max(31.3, actionsRow.item ? (actionsRow.item as SuggestedActionsRow).implicitHeight : 0) + 8 : 0
                // An agent's ODSL statements (its reasoning, or Teams' note
                // that some can't be shown): 8 under the actions.
                readonly property bool hasOdsl: !msg.mine && !msg.modelData.deleted && !bare && !botCard && !!odslBlock.item && (odslBlock.item as OdslBlock).shown
                readonly property real odslH: hasOdsl ? (odslBlock.item as OdslBlock).height + 8 : 0
                // Where the content ends (the actions and statements follow).
                readonly property real contentEnd: cards.length > 0 ? cardsTop + cardCol.height
                    : files.length > 0 ? filesTop + (fileCol.item ? (fileCol.item as Item).implicitHeight : 0)
                    : hasPics ? textEnd
                    : urlPreview ? textEnd + 6 + 96
                    : textEnd
                // An agent's long message (SeeMoreRules; measured on winpc
                // 2026-11-22, a Channel Agent's welcome in a threads channel):
                // its text cut at 220 under an 80 px fade with "See more"
                // over the bottom; open, "See less" 8 under the text. The
                // actions follow the box.
                readonly property real fullText: showBody ? rawEnd + odslCardsH - body.y : bodyH
                readonly property real seeLimit: root.postsLayout || !showBody ? 0 : root.seeMore.chatLimit(msg.modelData, root.threadKind, !msg.modelData.root_id || msg.modelData.root_id === msg.modelData.id)
                readonly property bool seeCut: seeLimit > 0 && fullText > seeLimit
                readonly property bool seeOpen: root.seeMoreOpen[msg.modelData.id] === true
                onFullTextChanged: if (seeLimit > 0) root.seeMoreFull[msg.modelData.id] = fullText
                // The see-more button's height (Teams' 31.33 tall button).
                readonly property real seeButtonH: 31.33
                readonly property real seeExtra: !seeCut ? 0 : seeOpen ? 8 + seeButtonH : seeLimit - fullText
                width: root.postsLayout ? msg.maxBubble
                    : botCard ? cardCol.width
                    : cards.length > 0 ? Math.max(cardCol.width + 2 * (linkCardFirst ? 15.67 : 17.3), showBody ? Math.min(msg.maxBubble, body.implicitWidth + padH) : 0)
                    : hasCode || (!!odslCards.item && (odslCards.item as OdslCards).shown) ? msg.maxBubble
                    : Math.min(msg.maxBubble, Math.max(urlPreview ? 460 + padH : 0, hasActions && actionsRow.item ? (actionsRow.item as SuggestedActionsRow).implicitWidth : 0, hasOdsl ? (odslBlock.item as OdslBlock).wanted : 0, msg.sharedHead && sharedRow.item ? (sharedRow.item as Item).implicitWidth : 0, msg.scheduledMsg && scheduleLine.item ? (scheduleLine.item as Item).implicitWidth : 0, subjectLine.item ? (subjectLine.item as Item).implicitWidth : 0, showBody ? body.implicitWidth + (msg.modelData.deleted && msg.mine ? 12 + undoMetrics.advanceWidth : 0) : 0, pics.item ? (pics.item as Item).implicitWidth : 0, files.length > 0 && fileCol.item ? (fileCol.item as Item).implicitWidth : 0, msg.modelData.quote && quoteCard.item ? (quoteCard.item as QuoteCard).width : 0, msg.modelData.forward ? fwdCard.width : 0) + padH)
                height: botCard ? cardCol.height
                    : cards.length > 0 ? cardsTop + cardCol.height + (linkCardFirst ? 8.67 : 10.7) + actionsH + odslH
                    : bare && files.length === 0 ? (bigEmoticons ? bodyH : picsH)
                    : files.length > 0 ? filesTop + (fileCol.item ? (fileCol.item as Item).implicitHeight : 0) + 8 + actionsH + odslH
                    : hasPics ? textEnd + (endsInText || (showBody && !inFlow) ? 9 : 8) + actionsH + odslH
                    : urlPreview ? textEnd + 6 + 96 + (root.compact ? 2 : 14.6) + actionsH + odslH
                    : root.compact ? textEnd + 2 + actionsH + odslH
                    : textEnd + 9 + actionsH + odslH
                // Teams: 6 px corners, squared on the inner side where a
                // group's bubbles meet (bottom of the first, top of the rest).
                readonly property real r: root.postsLayout ? root.th.radius : 6
                readonly property bool joinUp: !root.postsLayout && msg.grouped
                readonly property bool joinDown: !root.postsLayout && msg.modelData.groupNext === true
                radius: r
                topLeftRadius: !msg.mine && joinUp ? 0 : r
                bottomLeftRadius: !msg.mine && joinDown ? 0 : r
                topRightRadius: msg.mine && joinUp ? 0 : r
                bottomRightRadius: msg.mine && joinDown ? 0 : r
                // A scheduled message: #FAFAFA with a #D1D1D1 hairline (Teams).
                color: msg.scheduledMsg ? root.th.pick("#FAFAFA", "#1F1F1F", "#000000") : bare || (root.compact && !msg.sendFailed) ? "transparent" : msg.sendFailed ? root.th.redBackground1 : root.postsLayout ? root.th.surface : (msg.mine ? root.th.brandTint : root.th.bubble)
                border.color: msg.scheduledMsg ? root.th.pick("#D1D1D1", "#666666", "#FFFFFF") : msg.sendFailed ? root.th.redBorder1 : root.postsLayout ? root.th.dividerSoft
                    : root.threadsLayout && root.openThreadRoot === msg.modelData.id ? root.th.brand : bare || root.compact ? "transparent" : root.th.transparentStroke
                x: root.compact ? 64 : msg.mine ? parent.width - root.gutR - width : root.msgLeft
                // A message you were taken to (TASK-0614): Teams' deep-link
                // highlight, `box-shadow: inset 0 0 0 1px
                // colorPaletteDarkOrangeBorderActive` (#DA3B01; dark
                // #E9835E; High contrast #1AEBFF) inside the bubble's edge,
                // fading out over 4 s (CSS ease).
                Loader {
                    active: root.flashId !== "" && root.flashId === msg.modelData.id
                    anchors.fill: parent; anchors.margins: 1
                    z: 10
                    sourceComponent: Rectangle {
                        color: "transparent"
                        topLeftRadius: Math.max(0, bubble.topLeftRadius - 1); topRightRadius: Math.max(0, bubble.topRightRadius - 1)
                        bottomLeftRadius: Math.max(0, bubble.bottomLeftRadius - 1); bottomRightRadius: Math.max(0, bubble.bottomRightRadius - 1)
                        border.width: 1
                        border.color: root.th.pick("#DA3B01", "#E9835E", "#1AEBFF")
                        readonly property int serial: root.flashSerial
                        onSerialChanged: fade.restart()
                        NumberAnimation on opacity { id: fade; from: 1; to: 0; duration: 4000; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.25, 0.1, 0.25, 1, 1, 1] }
                    }
                }
                Loader {
                    id: scheduleLine
                    active: msg.scheduledMsg
                    x: bubble.pad; y: 6.6 + bubble.subjectH
                    sourceComponent: Text {
                    height: 17.1
                    verticalAlignment: Text.AlignVCenter
                    textFormat: Text.PlainText
                    text: msg.scheduledMsg ? qsTr("Sending on %1 at %2").arg(root.th.fmtDate(new Date(msg.modelData.scheduled_at), "dddd, MMM d")).arg(root.th.time(new Date(msg.modelData.scheduled_at))) : ""
                    font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(bubble, root.th.textSecondary)
                    }
                }
                Loader {
                    id: subjectLine
                    active: bubble.subjectH > 0
                    x: bubble.pad; y: root.compact ? 0 : 6.7
                    sourceComponent: Text {
                    width: Math.min(implicitWidth, msg.maxBubble - bubble.padH)
                    height: 25.7; verticalAlignment: Text.AlignVCenter
                    text: msg.modelData.subject || ""
                    textFormat: Text.PlainText
                    wrapMode: Text.NoWrap; elide: Text.ElideRight
                    font.family: root.th.font; font.pixelSize: 18; font.weight: Font.DemiBold
                    color: root.th.onFill(bubble, root.th.text)
                    Accessible.role: Accessible.Heading
                    }
                }
                Loader {
                    id: sharedRow
                    active: !!msg.sharedHead
                    x: bubble.pad; y: 10 + bubble.subjectH
                    sourceComponent: Row {
                    spacing: 4
                    FluentIcon { name: msg.sharedHead === "thread" ? "chat-multiple-20" : "channel-arrow-left-20"; size: 16; color: root.th.onFill(bubble, root.th.textSecondary) }
                    Text {
                        height: 16; verticalAlignment: Text.AlignVCenter
                        textFormat: Text.RichText
                        text: msg.sharedHead === "thread"
                            ? qsTr("Replied in thread: <0>%1</0>").replace("<0>", "<a href=\"thread\" style=\"text-decoration: none; color: " + root.th.brandForeground1 + "\">").replace("</0>", "</a>").arg(root.escapeHtml(msg.modelData.thread_title || ""))
                            : qsTr("Also sent to channel")
                        font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(bubble, root.th.textSecondary)
                        onLinkActivated: root.openThread(msg.modelData.root_id)
                        HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
                    }
                    }
                }
                // Several cards stack 8 apart (Teams, OST TEST 122).
                // (Cards, pictures and files: made only for a message that
                // has them, TASK-0515.)
                Loader {
                    id: cardCol
                    active: bubble.cards.length > 0
                    x: bubble.botCard ? 0 : bubble.linkCardFirst || bubble.loopCard ? 15.67 : 17.3; y: bubble.cardsTop
                    sourceComponent: Column {
                    width: bubble.cardW
                    spacing: 8
                    Repeater {
                        model: bubble.cards
                        Loader {
                            id: cardLoader
                            required property var modelData
                            required property int index
                            sourceComponent: modelData.link_card ? linkComp
                                : modelData.content_type === "application/vnd.microsoft.card.fluidEmbedCard" ? loopComp
                                : modelData.content_type === "application/vnd.microsoft.card.adaptive" ? adaptiveComp
                                : modelData.content_type === "application/vnd.microsoft.teams.card.list" ? listComp
                                : modelData.content_type === "application/vnd.microsoft.teams.card.o365connector" ? connectorComp : heroComp
                            // A Loop component (Teams' FluidEmbedCard, measured
                            // 2026-11-20): Loop's own component in Teams' card,
                            // its file's name in the header.
                            Component {
                                id: loopComp
                                LoopCard {
                                    id: msgLoop
                                    mode: "message"
                                    width: bubble.cardW
                                    componentUrl: String((cardLoader.modelData.content || {}).componentUrl || "")
                                    Component.onCompleted: Backends.appHost.loopHostRequest("pageName", "msgloop:" + msg.modelData.id, JSON.stringify({ url: componentUrl }))
                                    Connections {
                                        target: Backends.appHost
                                        function onLoopHostReply(id, json) {
                                            if (id !== "msgloop:" + msg.modelData.id) return
                                            let r = {}
                                            try { r = JSON.parse(json) } catch (e) {}
                                            if (r.name) msgLoop.name = r.name
                                        }
                                    }
                                }
                            }
                            Component {
                                id: adaptiveComp
                                AdaptiveCard {
                                    id: ac
                                    // A bot's card: what its actions and refresh
                                    // returned replaces it (cardOverrides), and
                                    // Teams' response bar sits under it.
                                    readonly property string cardKey: msg.modelData.id + ":" + cardLoader.index
                                    readonly property var override: root.cardOverrides[cardKey] || null
                                    readonly property var footerState: root.cardFooters[cardKey] || null
                                    onAction: (a, inputs) => botCards.cardAction(msg.modelData, cardLoader.index, a, inputs)
                                    Component.onCompleted: botCards.maybeRefreshCard(msg.modelData, cardLoader.index, cardLoader.modelData.content)
                                    CardResponseBar {
                                        visible: !!ac.footerState
                                        anchors.bottom: parent.bottom
                                        width: parent.width
                                        busy: !!ac.footerState && ac.footerState.busy === true
                                        text: ac.footerState ? ac.footerState.text : ""
                                        error: !!ac.footerState && ac.footerState.error === true
                                        onDismissed: botCards.setCardFooter(ac.cardKey, null)
                                    }
                                    // A shared app's card (Teams' app-store link preview):
                                    // 16 from the top and Teams' links and buttons under it.
                                    readonly property string sharedApp: String(cardLoader.modelData.app_id).toUpperCase() === "08648EF4-F8B6-45DA-AB44-74F21AABD840"
                                        && cardLoader.modelData.content && cardLoader.modelData.content.selectAction ? String(cardLoader.modelData.content.selectAction.id || "") : ""
                                    content: override || cardLoader.modelData.content
                                    cardWidth: sharedApp ? 356 : (list.width >= 720 ? 448 : 360)
                                    bottomExtra: footerState ? 28.67 : 0
                                    topInset: sharedApp ? 16 : 26
                                    hostsLinks: true
                                    footer: sharedApp ? appCardFooter : null
                                    Component {
                                        id: appCardFooter
                                        AppCardFooter {
                                            appId: ac.sharedApp
                                            onDetails: root.openAppDetails(ac.sharedApp)
                                            onPermissions: root.openAppDetails(ac.sharedApp)
                                            onShare: root.shareApp(ac.sharedApp)
                                            onOpenApp: root.openAppById(ac.sharedApp)
                                        }
                                    }
                                    // Tapping the card opens the app's details, as Teams.
                                    onOpenLink: link => root.openLink(link)
                                }
                            }
                            // An app's link card (Teams' app link unfurling,
                                // OST TEST 168a): the app's name and icon over
                                // its card.
                            Component {
                                id: linkComp
                                AppLinkCard {
                                    appCard: cardLoader.modelData
                                    width: list.width >= 720 ? 452 : 360
                                    onOpenLink: link => root.openLink(link)
                                }
                            }
                            Component {
                                id: listComp
                                ListCard {
                                    content: cardLoader.modelData.content
                                    cardWidth: list.width >= 720 ? 452 : 360
                                    onImBack: b => botCards.imBackButton(b, msg.modelData, cardLoader.index, "")
                                }
                            }
                            Component {
                                id: connectorComp
                                ConnectorCard {
                                    content: cardLoader.modelData.content
                                    cardWidth: list.width >= 720 ? 452 : 360
                                }
                            }
                            Component {
                                id: heroComp
                                HeroCard {
                                    id: hc
                                    readonly property string cardKey: msg.modelData.id + ":" + cardLoader.index
                                    readonly property var footerState: root.cardFooters[cardKey] || null
                                    content: cardLoader.modelData.content
                                    thumbnail: cardLoader.modelData.content_type === "application/vnd.microsoft.card.thumbnail"
                                    cardWidth: list.width >= 720 ? 452 : 360
                                    bottomExtra: footerState ? 28.67 : 0
                                    onImBack: b => botCards.imBackButton(b, msg.modelData, cardLoader.index, "")
                                    // A messageBack button goes to the bot (Teams).
                                    onMessageBack: b => botCards.cardAction(msg.modelData, cardLoader.index, b, {})
                                    CardResponseBar {
                                        visible: !!hc.footerState
                                        anchors.bottom: parent.bottom
                                        width: parent.width
                                        busy: !!hc.footerState && hc.footerState.busy === true
                                        text: hc.footerState ? hc.footerState.text : ""
                                        error: !!hc.footerState && hc.footerState.error === true
                                        onDismissed: botCards.setCardFooter(hc.cardKey, null)
                                    }
                                }
                            }
                        }
                    }
                    }
                }
                // Inline pictures, scaled to fit the bubble (as in Teams).
                // In a flow, the text between them too.
                Loader {
                    id: pics
                    active: bubble.hasPics
                    // In the see-more cut with the text.
                    parent: cutBox
                    x: bubble.pad; y: bubble.picsTop
                    sourceComponent: Column {
                    spacing: bubble.inFlow ? 0 : 4
                    Repeater {
                        model: bubble.inFlow ? bubble.flow.map(p => p.pic !== undefined ? bubble.imgs[p.pic] : p.video !== undefined ? { flowVideo: (msg.modelData.videos || [])[p.video] || {} } : p.quote !== undefined ? { flowQuote: p.quote } : p.code ? { flowCode: p.code } : p.loop_url ? { flowLoop: p.loop_url } : { flowText: p.html }) : bubble.imgs
                        Item {
                            id: part
                            required property var modelData
                            required property int index
                            readonly property bool isText: modelData.flowText !== undefined
                            readonly property bool isQuote: modelData.flowQuote !== undefined
                            readonly property bool isCode: modelData.flowCode !== undefined
                            readonly property bool isVideo: modelData.flowVideo !== undefined
                            // A Loop link unfurled in place (an agent's Loop
                            // page): Loop's card across the text's width, 9
                            // above and 7 below (measured on winpc 2026-11-22).
                            readonly property bool isLoop: modelData.flowLoop !== undefined
                            readonly property bool isPic: !isText && !isQuote && !isCode && !isVideo && !isLoop
                            readonly property bool richText: isText && /line-height:|<h[123]>|<hr|<table/.test(modelData.flowText)
                            // Teams: a picture after text or another picture
                            // sits 4 below it (the GIF's margin); text follows
                            // a picture directly; a code card 6 under text.
                            readonly property real gap: !bubble.inFlow ? 0 : isVideo ? 2 : isPic && (index > 0 || bubble.showBody) ? 4 : isCode && (index > 0 || bubble.showBody) ? (modelData.flowCode.header === false ? 10 : 6) : 0
                            width: isText ? flowText.width : isQuote ? quoteBox.width : isCode ? codeCard.width : isVideo ? (clipCard.item ? 2 + (clipCard.item as VideoClipCard).width : 0) : isLoop ? msg.maxBubble - bubble.padH : pic.width
                            height: gap + (isText ? (richText ? flowText.contentHeight : Math.max(1, flowText.lineCount) * 20)
                                : isQuote ? 7 + quoteBox.height + 7 : isCode ? codeCard.height + (modelData.flowCode.header === false ? 11 : 0) : isVideo ? (clipCard.item ? (clipCard.item as VideoClipCard).height + 2 : 0) : isLoop ? 9 + 372 + 7 : pic.height)
                            Loader {
                                active: part.isLoop
                                y: 9
                                width: msg.maxBubble - bubble.padH
                                sourceComponent: LoopCard {
                                    id: embedLoop
                                    mode: "embed"
                                    width: msg.maxBubble - bubble.padH
                                    componentUrl: String(part.modelData.flowLoop || "")
                                    onPinRequested: root.pinEmbedded(msg.modelData.id)
                                    Component.onCompleted: Backends.appHost.loopHostRequest("pageName", "embedloop:" + msg.modelData.id + ":" + part.index, JSON.stringify({ url: componentUrl }))
                                    Connections {
                                        target: Backends.appHost
                                        function onLoopHostReply(id, json) {
                                            if (id !== "embedloop:" + msg.modelData.id + ":" + part.index) return
                                            let r = {}
                                            try { r = JSON.parse(json) } catch (e) {}
                                            if (r.name) embedLoop.name = r.name
                                        }
                                    }
                                }
                            }
                            // A video clip (Teams' video message), its player
                            // made only for clips; Teams gives it 2 px
                            // margins (top, bottom and start).
                            Loader {
                                id: clipCard
                                x: 2; y: part.gap
                                active: part.isVideo
                                sourceComponent: VideoClipCard {
                                    videoClip: part.modelData.flowVideo
                                    maxWidth: msg.maxBubble - bubble.padH - 2
                                    background: bubble.bare ? root.color : bubble.color
                                    canReply: root.canRecordClips
                                    onReplyWithClip: root.replyWithVideoClip()
                                }
                            }
                            // Teams' quote: white, a #D1D1D1 hairline, rounded
                            // 4, 7/15 in, a 2.67 bar 3 in; 7 above and below.
                            Rectangle {
                                id: quoteBox
                                visible: part.isQuote
                                y: 7
                                width: part.isQuote ? Math.min(msg.maxBubble - bubble.padH, quoteText.implicitWidth + 30 + 1.3) : 0
                                height: part.isQuote ? quoteText.contentHeight + 14 + 1.3 : 0
                                radius: 4
                                color: root.th.surface
                                border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
                                Rectangle { x: 3; y: 3; width: 2.67; height: parent.height - 6; radius: 1.5; color: root.th.pick("#D1D1D1", "#666666", "#000000") }
                                TextEdit {
                                    id: quoteText
                                    x: 15.7; y: 7.7
                                    width: Math.min(msg.maxBubble - bubble.padH - 31.3, implicitWidth)
                                    readOnly: true; selectByMouse: true
                                    selectionColor: root.th.selectionFill; selectedTextColor: root.th.text
                                    text: part.isQuote ? bubble.textStyle + root.th.messageHtml(part.modelData.flowQuote) : ""
                                    textFormat: TextEdit.RichText; wrapMode: TextEdit.Wrap
                                    font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text
                                    onLinkActivated: link => root.openLink(link)
                                    Loader {
                                        z: -1
                                        active: part.isQuote && /<code/.test(part.modelData.flowQuote)
                                        sourceComponent: CodeBoxes { edit: quoteText }
                                    }
                                }
                            }
                            // Teams' code block (CodeCard).
                            CodeCard {
                                id: codeCard
                                visible: part.isCode
                                y: part.gap
                                code: part.isCode ? part.modelData.flowCode : ({})
                                maxWidth: msg.maxBubble - bubble.padH
                                width: part.isCode ? implicitWidth : 0
                                height: part.isCode ? implicitHeight : 0
                            }
                            TextEdit {
                                id: flowText
                                visible: part.isText
                                width: Math.min(msg.maxBubble - bubble.padH, implicitWidth)
                                readOnly: true
                                selectByMouse: true
                                persistentSelection: false
                                selectionColor: root.th.selectionFill
                                selectedTextColor: root.th.text
                                text: part.isText ? bubble.textStyle + root.marked(msg.modelData.id, root.th.messageHtml(part.modelData.flowText)) : ""
                                textFormat: TextEdit.RichText
                                wrapMode: TextEdit.Wrap
                                font.family: root.th.font; font.pixelSize: root.th.base
                                color: root.th.onFill(bubble, root.th.text)
                                onLinkActivated: link => root.openLink(link)
                                HoverHandler { cursorShape: flowText.hoveredLink ? Qt.PointingHandCursor : Qt.IBeamCursor }
                                Loader {
                                    z: -1
                                    active: part.isText && /<code/.test(part.modelData.flowText)
                                    sourceComponent: CodeBoxes { edit: flowText }
                                }
                            }
                        // Rounded 4 px with a hairline border, as Teams draws them.
                        Item {
                            id: pic
                            visible: part.isPic
                            y: part.gap
                            readonly property var modelData: part.isPic ? part.modelData : ({})
                            // A GIF or sticker (fun picker) rather than an AMS picture.
                            readonly property bool fun: !!modelData.kind
                            // Teams' image component scales anything wider
                            // than 404 down to 404.
                            readonly property real maxW: fun ? Math.min(404, msg.maxBubble - bubble.padH) : msg.maxBubble - bubble.padH
                            readonly property real w0: modelData.width > 0 ? modelData.width : 240
                            readonly property real h0: modelData.height > 0 ? modelData.height : 160
                            width: Math.min(maxW, w0); height: fun ? Math.floor(width * h0 / w0) : width * h0 / w0
                            // GIFs and stickers play when the message was new
                            // (Teams' shouldAutoPlayGifs); clicking plays or stops.
                            property bool playing: msg.modelData.autoplay === true
                            // While it shows, its file stays on disk (the GIF
                            // cache makes room by deleting others): QMovie
                            // opens the file again each time it starts over.
                            readonly property string funUrl: pic.fun ? (pic.modelData.url || "") : ""
                            property string pinnedUrl: ""
                            function pinFun() {
                                if (pic.pinnedUrl === pic.funUrl) return
                                if (pic.pinnedUrl) Backends.core.pinFunImage(pic.pinnedUrl, false)
                                pic.pinnedUrl = pic.funUrl
                                if (pic.pinnedUrl) Backends.core.pinFunImage(pic.pinnedUrl, true)
                            }
                            onFunUrlChanged: pic.pinFun()
                            Component.onCompleted: pic.pinFun()
                            Component.onDestruction: if (pic.pinnedUrl) Backends.core.pinFunImage(pic.pinnedUrl, false)
                            Image {
                                visible: !pic.fun
                                anchors.fill: parent
                                source: pic.fun ? "" : (pic.modelData.local_path || "")
                                fillMode: Image.PreserveAspectFit
                                asynchronous: true
                                // Decoded no larger than it can show (the
                                // widest bubble, 900), not at full size.
                                sourceSize.width: Math.ceil(Math.min(pic.w0, 900) * Screen.devicePixelRatio)
                            }
                            // Read from OST's disk cache (backend.funImage), not from
                            // the network: a file can be read again from its
                            // start, so the GIF loops without keeping its
                            // frames. Cached (AnimatedImage's default), every
                            // frame played stays decoded: OST group test's 4
                            // GIFs and sticker kept 155 MB once each had played
                            // through, 1 MB now (PerfTest gifs, TASK-0575).
                            AnimatedImage {
                                id: funImage
                                visible: pic.fun
                                anchors.fill: parent
                                source: { Backends.core.emoticonsVersion; return pic.fun ? Backends.core.funImage(pic.modelData.url || "") : "" }
                                fillMode: Image.PreserveAspectFit
                                asynchronous: true
                                cache: false
                                playing: pic.playing && status === AnimatedImage.Ready
                                paused: !pic.playing
                            }
                            RoundedCorners {
                                anchors.fill: parent
                                radius: pic.fun ? 6 : root.th.radius
                                background: bubble.bare ? root.color : bubble.color
                            }
                            Rectangle { visible: !pic.fun || pic.modelData.kind === "sticker"; anchors.fill: parent; color: "transparent"; border.color: root.th.dividerSoft; radius: pic.fun ? 6 : root.th.radius }
                            // Teams' play button over a still GIF or sticker: a
                            // 48 px circle, black at 80 %, white play icon.
                            Rectangle {
                                visible: pic.fun && !pic.playing && funImage.status === AnimatedImage.Ready
                                anchors.centerIn: parent
                                width: 48; height: 48; radius: 24
                                color: root.th.hc("#CC000000", "#000000")
                                FluentIcon { anchors.centerIn: parent; anchors.horizontalCenterOffset: 2; name: "play-20-filled"; size: 24; color: "white" }
                            }
                            TapHandler { enabled: pic.fun; onTapped: pic.playing = !pic.playing }
                            // A picture opens Teams' viewer on the message's pictures.
                            TapHandler {
                                enabled: !pic.fun && !!pic.modelData.local_path
                                onTapped: {
                                    const list = bubble.imgs.filter(x => !x.kind)
                                    root.openImageViewer(list, Math.max(0, list.indexOf(pic.modelData)), msg.modelData)
                                }
                            }
                            HoverHandler { enabled: !pic.fun && !!pic.modelData.local_path; cursorShape: Qt.PointingHandCursor }
                            HoverHandler { enabled: pic.fun; cursorShape: Qt.PointingHandCursor }
                            Accessible.role: pic.fun ? Accessible.Button : Accessible.Graphic
                            Accessible.name: pic.fun ? (pic.modelData.alt || "") : qsTr("Image")
                        }
                        }
                    }
                    }
                }
                // Right-click: the same menu at the pointer, with the reaction
                // strip on top (Teams' right-click menu).
                TapHandler {
                    acceptedButtons: Qt.RightButton
                    enabled: actions.can
                    onTapped: ev => {
                        // With text selected, the text's own menu (as Teams
                        // falls back to the native one).
                        if (body.selectedText.length > 0) { textMenu.target = body; textMenu.popup(bubble, ev.position.x, ev.position.y); return }
                        root.openMessageMenu(msg.modelData, bubble, true, ev.position.x, ev.position.y)
                    }
                }
                // (Made only for a forward, TASK-0457.)
                Loader {
                    id: fwdCard
                    active: !!msg.modelData.forward
                    x: bubble.pad; y: 14.7 + bubble.subjectH
                    sourceComponent: ForwardCard {
                    forward: msg.modelData.forward || null
                    maxWidth: msg.maxBubble - bubble.padH
                    onOpenOriginal: {
                        const f = msg.modelData.forward
                        if (f.thread_id === root.chatId) root.showMessage(f.message_id)
                        else if (f.thread_id) Backends.chat.selectChat(f.thread_id, "")
                    }
                    }
                }
                // (Made only for a quoted reply, TASK-0515.)
                Loader {
                    id: quoteCard
                    active: !!msg.modelData.quote
                    x: bubble.pad; y: 11 + bubble.subjectH
                    sourceComponent: QuoteCard {
                    inMessage: true
                    resolvedName: msg.modelData.quote ? root.memberName(msg.modelData.quote.sender_mri) : ""
                    quote: msg.modelData.quote || null
                    maxWidth: msg.maxBubble - bubble.padH
                    onActivated: root.showMessage(msg.modelData.quote.message_id)
                    }
                }
                // A bot's or agent's suggested actions and statements: made
                // only for a message that has some (each reads ECS settings
                // and the people's names, TASK-0515).
                Loader {
                    id: actionsRow
                    active: !msg.mine && !msg.modelData.deleted && ((msg.modelData.suggested || []).length > 0 || !!msg.modelData.feedback_loop)
                    visible: bubble.hasActions
                    // 8 under the text, or under its see-more box (Teams
                    // keeps the actions out of the cut).
                    x: bubble.pad; y: bubble.contentEnd + 8
                    sourceComponent: SuggestedActionsRow {
                    message: msg.modelData
                    host: root
                    maxWidth: msg.maxBubble - bubble.padH
                    }
                }
                Loader {
                    id: odslBlock
                    active: !msg.mine && !msg.modelData.deleted && (msg.modelData.suggested || []).length > 0
                    visible: bubble.hasOdsl
                    x: bubble.pad; y: bubble.contentEnd + bubble.actionsH + 8
                    width: bubble.width - bubble.padH
                    sourceComponent: OdslBlock {
                    message: msg.modelData
                    rules: root.seeMore
                    openReasoning: root.reasoningOpenForTest === msg.modelData.id
                    }
                }
                // An agent's long text, cut at its see-more limit (a TextEdit
                // doesn't clip its own text; this does, at the bubble's origin
                // so the text keeps its place).
                Item {
                    id: cutBox
                    width: bubble.width
                    height: bubble.seeCut && !bubble.seeOpen ? body.y + bubble.seeLimit : bubble.height
                    clip: bubble.seeCut && !bubble.seeOpen
                // An agent's command cards (a plan, tasks, questions), right
                // after the text, inside its cut (OdslCards).
                Loader {
                    id: odslCards
                    active: (msg.modelData.suggested || []).length > 0
                    x: bubble.pad; y: bubble.rawEnd
                    width: msg.maxBubble - bubble.padH
                    sourceComponent: OdslCards {
                    visible: shown && !msg.mine && !msg.modelData.deleted && !bubble.bare
                    message: msg.modelData
                    host: root
                    }
                }
                // Selectable, as in Teams (a message's text can be selected and
                // copied); read-only.
                TextEdit {
                    id: body
                    visible: bubble.showBody
                    x: bubble.pad; y: bubble.bare ? 0 : root.compact ? bubble.quoteShift : 7 + bubble.quoteShift
                    width: Math.min(msg.maxBubble - bubble.padH, implicitWidth)
                    readOnly: true
                    selectByMouse: true
                    persistentSelection: false
                    selectionColor: root.th.selectionFill
                    selectedTextColor: root.th.text
                    // Teams' 14/20 text (a fixed 20 px line).
                    // Keep the format fixed: switching to PlainText exposes Qt's serialized HTML.
                    text: msg.modelData.deleted ? root.th.esc(qsTr("This message has been deleted."))
                        : bubble.textStyle + root.marked(msg.modelData.id, msg.modelData.html ? root.th.messageHtml(msg.modelData.html) : root.th.esc(msg.modelData.text))
                    textFormat: TextEdit.RichText
                    wrapMode: TextEdit.Wrap
                    font.family: root.th.font; font.pixelSize: root.th.base
                    // Teams' tombstone: italic, in the normal text colour.
                    font.italic: msg.modelData.deleted === true
                    color: root.th.onFill(bubble, root.th.text)
                    onLinkActivated: link => root.openLink(link)
                    HoverHandler { cursorShape: body.hoveredLink ? Qt.PointingHandCursor : Qt.IBeamCursor }
                    Accessible.name: msg.modelData.deleted ? qsTr("This message has been deleted.") : msg.modelData.text
                    // A grouped message's time, for screen readers only
                    // (Teams' persistent timestamp, aria-label "Today at
                    // 3:04 PM.", TASK-0614).
                    Accessible.description: msg.showMeta ? "" : root.th.messageStampLong(msg.modelData.time) + "."
                    // Inline code's box, behind the text.
                    Loader {
                        z: -1
                        active: bubble.showBody && !msg.modelData.deleted && /<code/.test(msg.modelData.html || "")
                        sourceComponent: CodeBoxes { edit: body }
                    }
                }
                }
                // Teams' see-more for an agent's message (349533 `cs`, measured
                // on winpc 2026-11-22): cut, an 80 px fade from clear to the
                // bubble's colour at the bottom of the 220 and, over it, a
                // 39.3 box in the bubble's colour holding "See more" 8 down;
                // open, the box follows the text with "See less". The button
                // is a transparent Fluent button (96 x 31.3 at least, 14/20
                // regular brand, no side padding) whose 14 px chevron shows
                // 6 after the text on hover; Teams keeps it in place.
                // (Both made only for a message that is cut, TASK-0515.)
                Loader {
                    active: bubble.seeCut && !bubble.seeOpen
                    x: bubble.pad; y: body.y + bubble.seeLimit - 80
                    width: bubble.width - bubble.padH; height: 80
                    sourceComponent: Rectangle {
                    gradient: Gradient {
                        GradientStop { position: 0; color: Qt.rgba(1, 1, 1, 0) }
                        GradientStop { position: 1; color: bubble.color }
                    }
                    }
                }
                Loader {
                    active: bubble.seeCut
                    x: bubble.pad
                    y: bubble.seeOpen ? body.y + bubble.fullText : body.y + bubble.seeLimit - height
                    width: bubble.width - bubble.padH; height: 8 + bubble.seeButtonH
                    sourceComponent: Rectangle {
                    color: bubble.color
                    Item {
                        id: seeButton
                        y: 8
                        width: Math.max(96, seeRow.implicitWidth); height: bubble.seeButtonH
                        Row {
                            id: seeRow
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 6
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                text: bubble.seeOpen ? qsTr("See less", "meetingCollaboration:ka3s29all") : qsTr("See more", "meetingCollaboration:k6i9a4r05")
                                font.family: root.th.font; font.pixelSize: 14
                                color: root.th.onFill(bubble, root.th.brand)
                            }
                            Item {
                                width: 20; height: 20
                                anchors.verticalCenter: parent.verticalCenter
                                FluentIcon {
                                    anchors.verticalCenter: parent.verticalCenter; size: 14
                                    name: bubble.seeOpen ? "chevron-up-20" : "chevron-down-20"
                                    color: root.th.onFill(bubble, root.th.brand)
                                    opacity: seeHover.hovered || seeButton.activeFocus ? 1 : 0
                                    Behavior on opacity { NumberAnimation { duration: 200; easing.type: Easing.BezierSpline; easing.bezierCurve: [0.4, 0, 0.2, 1, 1, 1] } }
                                }
                            }
                        }
                        HoverHandler { id: seeHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.toggleSeeMore(msg.modelData.id, seeButton) }
                        activeFocusOnTab: true
                        Keys.onSpacePressed: root.toggleSeeMore(msg.modelData.id, seeButton)
                        Keys.onReturnPressed: root.toggleSeeMore(msg.modelData.id, seeButton)
                        Accessible.role: Accessible.Button
                        Accessible.name: bubble.seeOpen ? qsTr("See less", "meetingCollaboration:ka3s29all") : qsTr("See more", "meetingCollaboration:k6i9a4r05")
                        Accessible.onPressAction: root.toggleSeeMore(msg.modelData.id, seeButton)
                    }
                    }
                }
                // Undo, 12 px after the tombstone text (14 px semibold brand), for
                // your own message deleted in this session, for a day; never for
                // Urgent or cross-posted ones (Teams 4584; `undoable`).
                Loader {
                    active: msg.modelData.deleted === true && msg.modelData.undoable === true
                    x: body.x + body.contentWidth + 12; y: body.y
                    sourceComponent: Text {
                    text: qsTr("Undo")
                    font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold
                    color: root.th.onFill(bubble, root.th.brandLink)
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: Backends.chat.undoDeleteMessage(msg.modelData.id) }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Undo")
                    }
                }
                // (Made only for a message with a preview, TASK-0457.)
                Loader {
                    active: !!bubble.urlPreview
                    x: bubble.pad; y: bubble.showBody ? body.y + bubble.bodyH + 6 : 8
                    sourceComponent: UrlPreviewCard {
                    // Inside the bubble, as Teams keeps it in a narrow one.
                    width: Math.min(460, bubble.width - bubble.padH)
                    preview: bubble.urlPreview
                    clickable: true
                    // (Not before it's sent: the service's copy is what
                    // Remove changes.)
                    removable: msg.mine && !msg.sendPending && !msg.sendFailed
                    onRemoveRequested: Backends.chat.removeUrlPreview(msg.modelData.id)
                    }
                }
                // File cards (FileCard: Teams' card with its location, Share
                // and More actions over the preview) and channel tab links.
                // (Teams free puts a message's files side by side.)
                Loader {
                    id: fileCol
                    active: bubble.files.length > 0
                    x: bubble.pad; y: bubble.filesTop
                    sourceComponent: Grid {
                    id: fileGrid
                    spacing: 8
                    columns: root.personal ? Math.max(1, Math.min(bubble.files.length, Math.floor((msg.maxBubble - bubble.padH + 8) / 262))) : 1
                    Repeater {
                        model: bubble.files
                        Item {
                            id: fc
                            required property var modelData
                            readonly property string t: (modelData.file_type || "").toLowerCase()
                            readonly property bool tabLink: t === "deeplink"
                            readonly property var linked: tabLink ? root.linkedTabs.find(x => x.id === modelData.item_id) || null : null
                            // Teams free shows a picture file as the picture
                            // (its media store preview).
                            // (Without the cached preview it stays a file chip.)
                            readonly property bool photo: root.personal && !!modelData.preview_url && !!modelData.preview_local
                            // A message whose only file is a video: Teams
                            // free's player over the file's chip (measured on
                            // teams.live.com 2026-11-29: 364 wide, the player
                            // 205 tall, 4 above the 56 tall chip; with other
                            // files it stays a chip).
                            readonly property bool video: root.personal && !tabLink && !photo && bubble.files.length === 1 && !!modelData.share_url
                                && ["mp4", "mov", "m4v", "wmv", "avi", "webm", "mkv"].indexOf(t) >= 0
                            width: tabLink ? tabCardL.width : photo ? photoBoxL.width : video ? videoBoxL.width : fileCard.width
                            height: tabLink ? tabCardL.height : photo ? photoBoxL.height : video ? videoBoxL.height : fileCard.height
                            Loader {
                                id: videoBoxL
                                active: fc.video
                                sourceComponent: Item {
                                id: videoBox
                                width: Math.min(364, msg.maxBubble - bubble.padH); height: videoPlayer.height + 4 + videoChip.height
                                FluentSurface { anchors.fill: parent; depth: 2; radius: 6; color: "transparent" }
                                Loader {
                                    id: videoLoader
                                    active: fc.video
                                    width: parent.width; height: width * 205 / 364
                                    sourceComponent: VideoClipCard {
                                        oneDrive: true
                                        maxWidth: videoBox.width
                                        background: bubble.color
                                        videoClip: ({ id: "pv-" + Qt.md5(fc.modelData.share_url || ""), url: fc.modelData.share_url || "", name: fc.modelData.name || "",
                                                 thumb_local: fc.modelData.preview_local || "", width: 364, height: 205 })
                                        onOpenInBrowser: Backends.core.openExternal(fc.modelData.share_url || fc.modelData.object_url)
                                    }
                                }
                                Item { id: videoPlayer; width: parent.width; height: videoLoader.height }
                                FileCard {
                                    id: videoChip
                                    y: videoPlayer.height + 4
                                    compact: true; footer: true
                                    width: parent.width
                                    file: fc.modelData
                                    onOpenRequested: Backends.core.openExternal(fc.modelData.share_url || fc.modelData.object_url)
                                    onMenuRequested: anchor => root.openFileCardMenu(fc.modelData, anchor)
                                }
                                function playerForTest() { return videoLoader.item }
                                Component.onCompleted: root.videoCardsForTest[fc.modelData.share_url || ""] = videoBox
                                }
                            }
                            // A picture file (Teams free, measured on
                            // teams.live.com 2026-11-28): fitted to 180 tall
                            // (an 800 x 600 one showed 240 x 180), a smaller
                            // one at its own size in a 180 x 180 #F0F0F0 box;
                            // clicking opens the picture viewer.
                            Loader {
                                id: photoBoxL
                                active: fc.photo
                                sourceComponent: Rectangle {
                                id: photoBox
                                readonly property real pw: fc.modelData.preview_width || photoPic.implicitWidth || 180
                                readonly property real ph: fc.modelData.preview_height || photoPic.implicitHeight || 180
                                // Its share of the bubble when the files sit side by side.
                                readonly property real cell: (msg.maxBubble - bubble.padH - 8 * (fileGrid.columns - 1)) / Math.max(1, fileGrid.columns)
                                readonly property real fit: Math.min(1, 180 / ph, cell / pw)
                                width: Math.min(cell, Math.max(180, pw * fit)); height: 180
                                radius: 4
                                color: root.th.pick("#F0F0F0", "#292929", "#000000")
                                clip: true
                                Image {
                                    id: photoPic
                                    anchors.centerIn: parent
                                    width: photoBox.pw * photoBox.fit; height: photoBox.ph * photoBox.fit
                                    source: fc.photo ? fc.modelData.preview_local || "" : ""
                                    fillMode: Image.PreserveAspectFit
                                    asynchronous: true
                                }
                                HoverHandler { cursorShape: Qt.PointingHandCursor }
                                TapHandler {
                                    // The message's pictures, from the clicked one.
                                    onTapped: {
                                        if (!fc.modelData.preview_local) return
                                        const pics = bubble.files.filter(f => !!f.preview_url && !!f.preview_local)
                                        root.openImageViewer(pics.map(f => ({ local_path: f.preview_local, width: f.preview_width, height: f.preview_height })),
                                                             Math.max(0, pics.findIndex(f => f.preview_url === fc.modelData.preview_url)), msg.modelData)
                                    }
                                }
                                Accessible.role: Accessible.Button
                                Accessible.name: fc.modelData.name || qsTr("Image")
                                }
                            }
                            FileCard {
                                id: fileCard
                                visible: !fc.tabLink && !fc.photo && !fc.video
                                compact: root.personal
                                width: Math.min(root.personal ? 254 : 320, msg.maxBubble - bubble.padH)
                                file: fc.modelData
                                thumbnail: {
                                    root.thumbsRev
                                    return fc.tabLink || root.personal ? "" : Backends.core.fileThumbnail(fc.modelData.object_url || "")
                                }
                                // Teams free opens a file in the browser (its
                                // OneDrive page, through the chat's link).
                                onOpenRequested: root.personal ? Backends.core.openExternal(fc.modelData.share_url || fc.modelData.object_url) : root.openFileRequested(fc.modelData)
                                onShareRequested: root.fileCardAct(fc.modelData, "Share")
                                onMenuRequested: anchor => root.openFileCardMenu(fc.modelData, anchor)
                                Component.onCompleted: if (!fc.tabLink) root.cardViewsForTest[fc.modelData.object_url] = fileCard
                            }
                            // A channel tab's link (Teams' deep-link-chiclet, measured
                            // in a tab's conversation): white, radius 4, a #F0F0F0
                            // line and a soft shadow, padding 7 3 7 11; the app's
                            // icon (38, radius 4) and the tab's name (14 semibold)
                            // 11.5 after it. Clicking opens the tab.
                            Loader {
                                id: tabCardL
                                active: fc.tabLink
                                sourceComponent: Rectangle {
                                id: tabCard
                                width: Math.min(318, msg.maxBubble - bubble.padH)
                                height: 52.3
                                radius: 4
                                color: root.th.surface
                                border.color: root.th.pick("#F0F0F0", "#3D3D3D", "#FFFFFF")
                                border.width: 0.67
                                FluentSurface { z: -1; anchors.fill: parent; depth: 2; radius: 4 }
                                Image {
                                    x: 11.2; y: 7.1; width: 38; height: 38
                                    source: { Backends.core.emoticonsVersion; return Backends.core.appPicture(fc.linked ? fc.linked.icon : "") }
                                    asynchronous: true; sourceSize: Qt.size(76, 76)
                                    RoundedCorners { anchors.fill: parent; radius: 4; background: root.th.surface }
                                }
                                // A website tab's card ends with the Open glyph (it
                                // opens in the browser; seen on winpc 2026-11-16).
                                FluentIcon {
                                    id: tabCardOpen
                                    visible: !!fc.linked && !!fc.linked.opens_in_browser
                                    anchors.right: parent.right; anchors.rightMargin: 14; anchors.verticalCenter: parent.verticalCenter
                                    name: "open-20"; size: 20; color: root.th.textStrong
                                }
                                Text {
                                    x: 60.7; anchors.verticalCenter: parent.verticalCenter
                                    width: parent.width - 60.7 - (tabCardOpen.visible ? 44 : 8)
                                    elide: Text.ElideRight
                                    textFormat: Text.PlainText
                                    text: fc.modelData.name
                                    font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                                    lineHeight: 20; lineHeightMode: Text.FixedHeight
                                    color: root.th.text
                                }
                                HoverHandler { id: tabLinkHover; enabled: fc.tabLink; cursorShape: Qt.PointingHandCursor }
                                TapHandler { enabled: fc.tabLink; onTapped: { const i = fc.linked && !root.pane ? root.tabNames.indexOf(fc.linked.name) : -1; if (i > 0) root.openTabAt(i); else root.openLinkedTab(fc.modelData.item_id) } }
                                ToolTip.visible: fc.tabLink && tabLinkHover.hovered
                                ToolTip.delay: 500
                                ToolTip.text: fc.modelData.name
                                Accessible.role: Accessible.Link
                                Accessible.name: qsTr("Tab %1").arg(fc.modelData.name)
                            }
                            }
                        }
                    }
                    }
                }
            }
            // Teams marks a message that @mentions you with an "@" beside it.
            Loader {
                active: msg.modelData.mentions_me === true
                x: msg.mine ? bubble.x - width - 8 : bubble.x + bubble.width + 8
                y: bubble.y + (Math.min(bubble.height, 40) - height) / 2
                sourceComponent: Text {
                text: "@"
                font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold
                color: root.th.mentionMe
                Accessible.name: qsTr("You were mentioned.")
                }
            }
            // Teams' reaction summary: overlapping the bubble's bottom edge by
            // 4, 15.7 in from its start (at its end on your messages).
            // (Made only for a message with reactions, TASK-0515.)
            Loader {
                id: reactionRow
                active: msg.reactions.length > 0
                visible: !msg.editingThis
                y: bubble.y + bubble.height - 4.3
                x: msg.mine ? bubble.x + bubble.width - 15.7 - width : bubble.x + 15.7
                z: 4
                sourceComponent: ReactionSummary {
                host: msgHost
                messageId: msg.modelData.id
                reactions: msg.reactions
                }
            }
            // Fluent's focus ring on the focused message: 2 px, 2 outside
            // the bubble (Teams' ::after, inset -2), radius 4.
            Rectangle {
                readonly property bool onBubble: !msg.isRow && !msg.editingThis
                visible: msg.selfFocused
                z: 6
                x: onBubble ? bubble.x - 2 : root.gutL - 2
                y: onBubble ? bubble.y - 2 : msg.topPad - 2
                width: onBubble ? bubble.width + 4 : list.width - root.gutL - root.gutR + 4
                height: onBubble ? bubble.height + 4 : msg.height - msg.topPad + 4
                radius: 4; color: "transparent"
                border.width: 2; border.color: root.th.pick("#000000", "#FFFFFF", "#FFFFFF")
            }
            // Teams' hidden "More message options" button (for screen
            // readers): it shows or hides the message's bar.
            Item {
                width: 4; height: 4; y: msg.bubbleY
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("More message options")
                Accessible.onPressAction: root.forceBarId = root.forceBarId === msg.modelData.id ? "" : msg.modelData.id
            }
            // Selecting (Forward ▸ Multiple messages): the row's checkbox
            // and a layer over the row that toggles it.
            Loader {
                active: root.selecting
                z: 20
                y: msg.dividerH; width: msg.width; height: msg.height - msg.dividerH
                sourceComponent: Item {
                id: selectLayer
                readonly property string reason: root.selecting ? root.selectableReason(msg.modelData) : "none"
                readonly property bool checked: root.selectedIds.indexOf(msg.modelData.id) >= 0
                visible: root.selecting && reason !== "none"
                Rectangle {
                    x: root.gutL + 4; y: (parent.height - 2 - height) / 2
                    width: 16; height: 16; radius: 2
                    color: selectLayer.checked ? root.th.brand : "transparent"
                    border.width: 1; border.color: selectLayer.checked ? root.th.brand : (selectLayer.reason !== "" ? root.th.disabled : root.th.textSecondary)
                    FluentIcon { visible: selectLayer.checked; anchors.centerIn: parent; name: "checkmark-12"; size: 12; color: "white" }
                }
                HoverHandler { id: selectHover; cursorShape: selectLayer.reason === "" || selectLayer.checked ? Qt.PointingHandCursor : Qt.ArrowCursor }
                TapHandler { onTapped: root.toggleSelected(msg.modelData) }
                Loader {
                    active: selectHover.hovered && selectLayer.reason !== "" && !selectLayer.checked
                    sourceComponent: ToolTip {
                        visible: true; delay: 300
                        x: selectHover.point.position.x + 15; y: selectHover.point.position.y + 15; padding: 8
                        background: FluentSurface { depth: 16; radius: 4 }
                        contentItem: Text { textFormat: Text.PlainText; text: selectLayer.reason; font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text }
                    }
                }
                Accessible.role: Accessible.CheckBox
                Accessible.name: qsTr("Select message")
                Accessible.description: qsTr("%1 selected").arg(root.selectedIds.length)
                Accessible.checked: checked
                Accessible.onToggleAction: root.toggleSelected(msg.modelData)
                }
            }
            // Teams' hover bar, end-aligned on the bubble's top edge.
            Loader {
                active: msg.repliesDivH > 0
                y: msg.height - 16; height: 16
                // Across the pane, 14 in from each side.
                x: 14; width: parent.width - 28
                sourceComponent: Item {
                // Fluent's Divider: 0.67 NeutralStroke2 lines 20 from the label.
                Rectangle { anchors.verticalCenter: parent.verticalCenter; x: 0; width: Math.max(8, (parent.width - divLabel.implicitWidth) / 2 - 20); height: 1; color: root.th.divider }
                Rectangle { anchors.verticalCenter: parent.verticalCenter; anchors.right: parent.right; width: Math.max(8, (parent.width - divLabel.implicitWidth) / 2 - 20); height: 1; color: root.th.divider }
                Text {
                    id: divLabel
                    anchors.centerIn: parent
                    // Teams' reply summary divider (messages_replySummary*).
                    textFormat: Text.PlainText
                    text: msg.repliesCount === 1 ? qsTr("%1 reply", "messaging:kdmfi556l").arg(msg.repliesCount) : qsTr("%1 replies", "messaging:k7ju1u9nn").arg(msg.repliesCount)
                    font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary
                    Accessible.role: Accessible.Separator
                }
                }
            }
            // "{N} reply/replies  Last reply {time}" under a thread starter,
            // with the last replier's picture; opens the thread.
            Loader {
                active: msg.threadLineH > 0
                y: msg.height - 26
                x: msg.mine ? bubble.x + bubble.width - width : bubble.x
                sourceComponent: Row {
                spacing: 8
                Avatar { anchors.verticalCenter: parent.verticalCenter; size: 20; name: msg.modelData.thread_last_sender || ""; photoId: msg.modelData.thread_last_mri || "" }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    textFormat: Text.PlainText
                    text: qsTr("%n replies", "messaging:k5c0r4z0x_mf", msg.modelData.thread_replies || 0)
                    // Bold while the thread has unread replies (Teams).
                    font.family: root.th.font; font.pixelSize: 12; color: root.th.brandForeground1
                    font.weight: (msg.modelData.thread_unread || 0) > 0 ? Font.Bold : Font.Normal
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.openThread(msg.modelData.id) }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("%1, open thread").arg(text)
                }
                Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: qsTr("Last reply %1").arg(root.stamp(msg.modelData.thread_last)); font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
                }
            }
            // (Made the first time it's wanted, then kept: most messages
            // are never hovered, TASK-0457.)
            Loader {
                id: actions
                readonly property bool can: !msg.isRow && !msg.modelData.deleted && !msg.sendPending && !msg.sendFailed && !msg.editingThis && !root.selecting
                    && (safeZone.holding === "" || safeZone.holding === msg.modelData.id) && root.userMember
                readonly property bool wanted: can && (msgHover.hovered || safeZone.holding === msg.modelData.id || (!!msgHost.messageMenu && (msgHost.messageMenu.opened || msgHost.messageMenu.closing) && !msgHost.messageMenu.rightClick && msgHost.messageMenu.message && msgHost.messageMenu.message.id === msg.modelData.id) || root.forceBarId === msg.modelData.id || msg.activeFocus || actions.activeFocus)
                readonly property bool shown: !!item && (item as HoverBar).visible
                property bool made: false
                onWantedChanged: if (wanted) made = true
                active: made || wanted
                z: 5
                sourceComponent: HoverBar {
                id: bar
                host: msgHost
                message: msg.modelData
                // A reply also sent to the channel: Reply in thread (its
                // thread), no Edit (Teams).
                acts: msg.scheduledMsg ? [{ key: "edit", icon: "edit-20", tip: qsTr("Edit") }] : (root.threadsLayout ? [{ key: "thread", icon: "chat-multiple-20", tip: qsTr("Reply in thread") }] : []).concat(msg.sharedHead === "thread" ? [] : msg.mine
                    ? [{ key: "edit", icon: "edit-20", tip: qsTr("Edit") }]
                    : [{ key: "reply", icon: "quote-reply-20", tip: qsTr("Reply with quote") }])
                onThreadRequested: m => root.openThread(m.root_id || m.id)
                // Esc on the bar: back to the message (Teams).
                onKeyboardDone: msg.forceActiveFocus(Qt.OtherFocusReason)
                onActiveFocusChanged: if (!activeFocus && root.forceBarId === msg.modelData.id) root.forceBarId = ""
                visible: actions.can && (actions.wanted || bar.hovered)
                y: bubble.y - height
                // On the bubble's end edge, shifted back inside the list
                // when it would cross its start (TASK-0475).
                x: HoverPlace.barX(bubble.x, bubble.width, width, msg.width)
                }
            }
            // The delivery option's badge: a 16 px red icon 4 from the bubble,
            // on its start side for your messages (measured), 12 down.
            Loader {
                active: !msg.isRow && !msg.editingThis && (msg.modelData.importance === "high" || msg.modelData.importance === "urgent")
                x: msg.mine ? bubble.x - 4 - 16 : bubble.x + bubble.width + 4
                y: bubble.y + 12
                sourceComponent: FluentIcon {
                name: msg.modelData.importance === "urgent" ? "alert-urgent-20-filled" : "important-20-filled"
                size: 16; color: root.th.redForeground3
                Accessible.name: msg.modelData.importance === "urgent" ? qsTr("Urgent message.", "messaging:kdf8pu9nr") : qsTr("Important badge")
                }
            }
            // Sent tick on your newest message, "Seen" eye on the newest one
            // the other person has read.
            // Pending messages show the Circle ("Sending..." / "Retrying..."),
            // failed ones the red warning ("Failed"); each icon has Teams'
            // tooltip.
            Loader {
                active: msg.mine && !msg.isRow && !msg.editingThis && (msg.scheduledMsg || msg.sendPending || msg.sendFailed || msg.modelData.latestSeen === true || (msg.modelData.latestMine === true && !msg.modelData.seen))
                // Teams' status icon box (318259 `bc`, measured on the web
                // 2026-12-09; TASK-0616): 16 px from 480 (12 under), 4 after
                // the bubble from 720 (2 under), at the bubble's bottom.
                readonly property int iconSize: root.width >= 480 ? 16 : 12
                x: bubble.x + bubble.width + (root.width >= 720 ? 4 : 2)
                y: bubble.y + bubble.height - iconSize
                sourceComponent: FluentIcon {
                id: statusIcon
                readonly property bool seen: msg.modelData.latestSeen === true
                readonly property string tip: msg.scheduledMsg ? qsTr("Scheduled") : msg.sendPending ? (msg.modelData.send_note || "")
                    : msg.sendFailed ? qsTr("Failed")
                    : seen ? (root.isGroup ? qsTr("Seen by everyone") : qsTr("Seen")) : qsTr("Sent")
                readonly property int px: root.width >= 480 ? 16 : 12
                name: (msg.scheduledMsg ? "clock-" : msg.sendPending ? "circle-" : msg.sendFailed ? "warning-" : seen ? "seen-" : "sent-") + px + (msg.sendFailed ? "-filled" : "")
                // White in High contrast (Teams desktop 26304/26334's
                // receipts there, TASK-0705), else brand.
                size: px; color: msg.sendFailed ? root.th.redForeground1 : root.th.hc(root.th.brand, "#FFFFFF")
                HoverHandler { id: statusHover }
                Loader {
                    active: statusHover.hovered
                    sourceComponent: ToolTip {
                        visible: true; delay: 500
                        y: statusIcon.height + 4
                        padding: 8
                        background: FluentSurface { depth: 16; radius: 4 }
                        contentItem: Text { textFormat: Text.PlainText; text: statusIcon.tip; font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text }
                    }
                }
                Accessible.name: tip
                }
            }
            // A failed message's Retry and Delete, to the bubble's left
            // (Teams' comfy layout: icon-only, transparent; Delete in red).
            Loader {
                active: msg.sendFailed
                x: bubble.x - 8 - width
                y: bubble.y + Math.max(0, (Math.min(bubble.height, 36) - 24) / 2)
                sourceComponent: Row {
                spacing: 4
                Repeater {
                    model: [
                        { key: "retry", icon: "arrow-clockwise-16", tip: qsTr("Retry"), name: qsTr("Retry"), show: msg.modelData.can_retry === true },
                        { key: "delete", icon: "delete-16", tip: qsTr("Delete"), name: qsTr("Delete this message"), show: true }
                    ].filter(b => b.show)
                    Rectangle {
                        id: failBtn
                        required property var modelData
                        width: 24; height: 24; radius: 4
                        color: failHover.hovered ? root.th.menuHover : "transparent"
                        FluentIcon {
                            anchors.centerIn: parent; size: 16; name: failBtn.modelData.icon
                            color: root.th.onFill(failBtn, failBtn.modelData.key === "delete" ? root.th.redForeground1 : root.th.textStrong)
                        }
                        HoverHandler { id: failHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler {
                            onTapped: failBtn.modelData.key === "retry"
                                ? Backends.chat.retryFailedMessage(msg.modelData.client_message_id)
                                : Backends.chat.deleteFailedMessage(msg.modelData.client_message_id)
                        }
                        Loader {
                            active: failHover.hovered
                            sourceComponent: ToolTip {
                                visible: true; delay: 500
                                y: failBtn.height + 4
                                padding: 8
                                background: FluentSurface { depth: 16; radius: 4 }
                                contentItem: Text { textFormat: Text.PlainText; text: failBtn.modelData.tip; font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text }
                            }
                        }
                        Accessible.role: Accessible.Button
                        Accessible.name: modelData.name
                    }
                }
                }
            }
        }
    }

    // Teams' floating timeline buttons (TASK-0614; 74041, measured on the
    // web 2026-12-09): right-aligned 20 in (a pane under 360), 32 (from
    // 360) or 74 (from 720), 30 in compact density, inside the message
    // column (at most 1060 wide, centred). "Jump to last read" sits 16
    // under the top of the messages (under a pinned message's banner);
    // "Jump to newest" and "New messages" at the bottom of the messages,
    // 31.8 over the compose box (Teams' chat-pane gutter box between).
    readonly property real navRight: (root.compact ? 30 : list.width >= 720 ? 74 : list.width >= 360 ? 32 : 20)
        + (root.compact ? 0 : Math.max(0, (list.width - 1060) / 2))
    readonly property real navBottom: compose.visible ? compose.y - 31.8 : list.y + list.height
    // (Made only while one shows: TASK-0614 adds nothing to an idle
    // conversation.)
    Loader {
        id: jumpLastRead
        readonly property bool shown: root.navOn && root.nav.lastReadShown
        active: shown
        z: 7
        x: list.width - root.navRight - width
        y: (pinBanner.visible ? pinBanner.y + pinBanner.height : externalBanner.visible ? externalBanner.y + externalBanner.height : header.y + header.height) + 16
        sourceComponent: JumpButton {
            th: root.th
            up: true
            text: qsTr("Jump to last read")
            shortcut: "Ctrl+J"
            onClicked: root.jumpToLastRead()
        }
    }
    // Jump to newest, or New messages (never both).
    Loader {
        id: jumpBottom
        readonly property bool newest: root.navOn && root.nav.newestShown
        readonly property bool fresh: root.navOn && TimelineNav.newMessagesShown(root.nav, { atNewest: list.atYEnd })
        active: newest || fresh
        z: 7
        x: list.width - root.navRight - width
        y: root.navBottom - height
        sourceComponent: JumpButton {
            th: root.th
            text: jumpBottom.newest ? qsTr("Jump to newest") : qsTr("New messages")
            shortcut: jumpBottom.newest ? "Ctrl+J" : ""
            onClicked: root.jumpToNewest()
        }
    }

    // Suggested replies (Teams' smart replies; api::smart_replies): the
    // service's newest set, for its target message only while that is the
    // chat's newest (not yours, not deleted, not edited since), when
    // Settings ▸ Chats ▸ Suggested replies is on. Teams' row (142420
    // "smart-replies-renderer", read from its code and Griffel CSS; the
    // test account Teams runs as gets none to measure): right-aligned
    // above the compose box, small Fluent buttons (24 tall, radius 4) with
    // a 1 px BrandForeground1 edge, 12 px semibold brand text, padding 0
    // 14, 4 either side; hover NeutralBackground3Hover with the brand-hover
    // text and edge, pressed BrandBackground2; as many as fit, 3 at most.
    // Clicking one sends it.
    property var smartReplies: null
    readonly property bool smartRepliesOn: {
        const s = Backends.settings.settingsJson ? JSON.parse(Backends.settings.settingsJson) : {}
        const v = ((s.props || {}).suggestedRepliesSettings || {}).suggestionsEnabled
        return v !== false
    }
    readonly property var newestMessage: { for (let i = root.messages.length - 1; i >= 0; i--) { const m = root.messages[i]; if (m.kind === "message") return m } return null }
    // What Teams shows for the set (701487 `E6`/`W`/`Zw`, 79624 `vr`): text
    // replies for the newest message (someone else's); in a 1:1, a file or
    // meeting suggestion for one of the newest three (no file suggestion
    // when you shared a file among them); a workflow suggestion only for
    // the person it's for, on the newest message. Edited messages keep only
    // suggestions made after the edit.
    readonly property var smartReplyItems: {
        const set = root.smartReplies
        if (!set || !root.smartRepliesOn || root.isChannel || root.pane) return { special: [], text: [], feedback: false }
        const msgs = root.messages.filter(m => m.kind === "message")
        const newest = msgs[msgs.length - 1]
        if (!newest) return { special: [], text: [], feedback: false }
        const top3 = msgs.slice(-3)
        const oneOnOne = !root.isGroup && !String(root.chatId).startsWith("48:")
        const fresh = (r, m) => !!m && !m.mine && !m.deleted && !(m.edited && m.edit_ms && m.edit_ms > Date.parse(r.time))
        const forNewest = r => r.target === newest.id && fresh(r, newest)
        const forTop3 = r => fresh(r, top3.find(m => m.id === r.target))
        const text = set.replies.filter(r => r.kind === "reply" && forNewest(r)).slice(0, 3)
        let special = []
        const files = set.replies.filter(r => r.kind === "file_sharing")
        const meetings = set.replies.filter(r => r.kind === "meeting")
        const workflows = set.replies.filter(r => r.kind === "workflow")
        if (files.length) {
            if (oneOnOne && forTop3(files[0]) && !top3.some(m => m.mine && (m.files || []).length > 0)) special = [files[0]]
        } else if (workflows.length) {
            const w = workflows.find(r => r.target === newest.id)
            let v = null
            try { v = w ? JSON.parse(w.value) : null } catch (e) {}
            if (v && v.toolExecutorName === Backends.core.userName && ["schedule_meeting", "create_planner_task", "remind_me"].indexOf(v.recommendedToolName) >= 0)
                special = [Object.assign({}, w, { workflow: v })]
        } else if (meetings.length) {
            special = meetings.filter(r => oneOnOne ? forTop3(r) : forNewest(r))
        }
        return { special: special, text: text, feedback: set.feedback === true && (special.length + text.length) > 0 }
    }
    readonly property bool smartRepliesShown: smartReplyRow.visible
    Connections {
        target: Backends.chat
        function onSmartRepliesReady(chatId, json) { if (chatId === root.chatId) root.smartReplies = JSON.parse(json) }
    }
    // Suggested replies are read when the chat opens; after that they come
    // only from the push (the conversation update Cortana's set brings,
    // onSmartRepliesReady from on_pushed_suggested_replies). Teams 26304
    // reads none during a burst of messages, edits and reactions
    // (TASK-0879: in TASK-0849's 2026-12-17 21:38 UTC re-measure OST still
    // read 21 times, 3 per new message from someone else, where Teams read
    // none).

    // A suggestion chip (Teams' small Fluent button with the cardButton and
    // smartAction styles): 24 tall, radius 4, a 1 px BrandForeground1 edge,
    // 12/600 brand text, padding 0 14, 4 either side; a 20 px icon 4 before
    // the text on the file, meeting and workflow chips.
    component SuggestionChip: Item {
        id: chipItem
        property string label
        property string icon: ""
        property string iconSource: ""
        property string tip: ""
        signal clicked()
        width: chipRow.implicitWidth + 28 + 8; height: 24
        Rectangle {
            id: hcFill7
            x: 4; width: parent.width - 8; height: 24; radius: 4
            color: chipTap.pressed ? root.th.pick("#E8EBFA", "#2B2B40", "#1AEBFF") : chipHover.hovered ? root.th.pick("#EBEBEB", "#383838", "#1AEBFF") : root.th.surface
            border.width: 1
            border.color: chipHover.hovered || chipTap.pressed ? root.th.brandHover : root.th.brand
            Row {
                id: chipRow
                anchors.centerIn: parent
                spacing: 4
                FluentIcon {
                    visible: chipItem.icon.length > 0
                    anchors.verticalCenter: parent.verticalCenter
                    name: chipItem.icon; size: 20
                    color: root.th.onFill(hcFill7, chipHover.hovered || chipTap.pressed ? root.th.brandHover : root.th.brand)
                }
                Image {
                    visible: chipItem.iconSource.length > 0
                    anchors.verticalCenter: parent.verticalCenter
                    width: 16; height: 16
                    source: chipItem.iconSource
                    fillMode: Image.PreserveAspectFit
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    textFormat: Text.PlainText
                    text: chipItem.label
                    font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold
                    color: root.th.onFill(hcFill7, chipHover.hovered || chipTap.pressed ? root.th.brandHover : root.th.brand)
                }
            }
            HoverHandler { id: chipHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { id: chipTap; onTapped: chipItem.clicked() }
            Accessible.role: Accessible.Button
            Accessible.name: chipItem.label
        }
        ToolTip {
            visible: chipHover.hovered && chipItem.tip.length > 0; delay: 500
            y: -height - 4; padding: 0
            background: FluentSurface { depth: 16; radius: 4 }
            contentItem: Text {
                leftPadding: 12; rightPadding: 12; topPadding: 6; bottomPadding: 6
                textFormat: Text.PlainText
                text: chipItem.tip; font.family: root.th.font; font.pixelSize: 12; color: root.th.text
            }
        }
    }
    Row {
        id: smartReplyRow
        visible: (root.smartReplyItems.special.length + root.smartReplyItems.text.length) > 0 && compose.visible && root.typingText.length === 0
        anchors.right: compose.right
        y: compose.y - 8 - height
        height: 24
        Accessible.role: Accessible.ToolBar
        Accessible.name: qsTr("Suggested reply")
        Repeater {
            model: root.smartReplyItems.special
            SuggestionChip {
                id: special
                required property var modelData
                readonly property var wf: modelData.workflow || null
                label: modelData.kind === "file_sharing" ? qsTr("Share a file")
                    : wf ? (wf.recommendedToolName === "schedule_meeting" ? qsTr("Would you like to schedule a meeting?")
                        : wf.recommendedToolName === "create_planner_task" ? qsTr("Would you like to create a Planner task?") : qsTr("Would you like a reminder to follow up?"))
                    : modelData.value
                icon: modelData.kind === "file_sharing" ? "document-20" : modelData.kind === "meeting" ? "calendar-add-20" : ""
                iconSource: { Backends.core.emoticonsVersion; return wf ? Backends.core.cardImage("https://res.cdn.office.net/teamsappdata/app-assets/ring0/c3a1996d-db0f-4857-a6ea-7aabf0266b00/c3a1996d-db0f-4857-a6ea-7aabf0266b00_largeImage.png?v=2.1.5") : "" }
                tip: wf ? ((wf.prefilledInputs || {}).title || (wf.prefilledInputs || {}).message || "") : ""
                onClicked: root.smartSuggestionClicked(modelData, special)
            }
        }
        Repeater {
            model: root.smartReplyItems.text
            SuggestionChip {
                required property var modelData
                label: modelData.title
                onClicked: { root.send(modelData.value); root.smartReplies = null }
            }
        }
        // Teams' suggested-reply feedback (sr-feedback-trigger): a 24 px
        // transparent icon button, LightbulbFilament, its tooltip
        // "Suggested reply feedback", opening the feedback form above it.
        Item {
            id: srFeedback
            visible: root.smartReplyItems.feedback
            width: 24; height: 24
            Rectangle {
                anchors.fill: parent; radius: 4
                color: fbHover.hovered ? root.th.pick("#F5F5F5", "#3D3D3D", "transparent") : "transparent"
                FluentIcon {
                    anchors.centerIn: parent
                    name: fbHover.hovered || srFeedbackForm.opened ? "lightbulb-filament-20-filled" : "lightbulb-filament-20"; size: 20
                    color: fbHover.hovered || srFeedbackForm.opened ? root.th.brandHover : root.th.textStrong
                }
            }
            HoverHandler { id: fbHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: srFeedbackForm.opened ? srFeedbackForm.close() : srFeedbackForm.openFor(srFeedback) }
            ToolTip {
                visible: fbHover.hovered && !srFeedbackForm.opened; delay: 500
                y: -height - 4; x: parent.width - width; padding: 0
                background: FluentSurface { depth: 16; radius: 4 }
                contentItem: Text {
                    leftPadding: 12; rightPadding: 12; topPadding: 6; bottomPadding: 6
                    text: qsTr("Suggested reply feedback"); font.family: root.th.font; font.pixelSize: 12; color: root.th.text
                }
            }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Suggested reply feedback")
        }
    }
    SmartReplyFeedback {
        id: srFeedbackForm
        kinds: root.smartReplies ? root.smartReplies.replies.map(r => r.kind).filter((k, i, a) => a.indexOf(k) === i) : []
        onSubmitted: (categories, comment, attach) => {
            const set = root.smartReplies || { replies: [] }
            const m = root.newestMessage
            let r = {}
            try { r = JSON.parse(Backends.core.smartReplyFeedbackUrl(JSON.stringify({ categories: categories, comment: comment, kinds: kinds,
                attach: attach, suggestions: set.replies.map(r => r.title || r.value), last_message: m ? (m.html || m.text || "") : "" }))) } catch (e) {}
            if (r.url) Backends.core.openExternal(r.url)
            // The details (and your message, when attached) stay on this
            // device in a file you review and drop in yourself.
            if (r.folder) Backends.core.openLocalPath(r.folder)
            root.toastRequested({ text: qsTr("Finish on GitHub: review the details in the folder that opened, drop them in if you want, and select Create.") })
        }
    }
    /// A file, meeting or workflow suggestion was chosen (Teams' To / Mo / Us).
    signal scheduleMeetingWith(string attendees, string startIso, string endIso)
    function smartSuggestionClicked(r, chip) {
        if (r.kind === "file_sharing") {
            // Teams: the attach menu, above the chip at its end.
            root.openAttach(chip, true)
        } else if (r.kind === "meeting") {
            const members = root.chatMembers
            root.scheduleMeetingWith(members.filter(p => !p.me && p.mail).map(p => p.mail).join(", "), r.start_time || "", r.end_time || "")
        } else if (r.workflow) {
            // Teams' Workflows dialog for the suggested action (chat-app
            // 139267: launchTaskModule with the Workflows template, 800 x
            // 600, the prefilled inputs as the launch's subEntityId).
            const pages = { schedule_meeting: "findmeetingtime", create_planner_task: "createaplanner", remind_me: "remindme" }
            const page = pages[r.workflow.recommendedToolName]
            if (page) root.openWorkflowDialog(page, r.workflow.prefilledInputs)
        }
    }
    // Installed apps' compose actions from "+" (api::compose_apps): a
    // search command opens Teams' panel, an action its task module (the
    // app's fetchTask answer or the command's own taskInfo), whose submit
    // goes back as submitAction; the app's cards go into the box (Teams'
    // InputExtension card), its messages show as a toast.
    ComposeAppPanel {
        id: appPanel
        conversation: root.chatId
        onCommandPicked: c => root.runComposeCommand(appPanel.app, c, appPanel.anchorItem)
        onResultPicked: a => root.insertAppAttachment(appPanel.app, a, root.appPickedIn)
    }
    property var appTask: null
    /// The app task request this conversation waits on: its own id per
    /// conversation window and request, so another window's (or chat's)
    /// answer never lands here (review H7d).
    readonly property string appReqSeed: RequestIds.seed("compose-app")
    property int appReqSeq: 0
    property string appReqId: ""
    function nextAppReq() { appReqId = appReqSeed + (++appReqSeq); return appReqId }
    /// The box an app's command was picked in (the compose box, or a post's
    /// reply box in the posts list): its card goes back there.
    property var appBox: null
    function runComposeCommand(app, cmd, anchor, box) {
        root.appBox = box !== undefined ? box : (root.appBox || compose)
        root.appPickedIn = root.draftChat
        console.info("COMPOSEAPP command", app.name, cmd ? cmd.id + " " + cmd.type : "(list)")
        if (!cmd || cmd.type === "query") { appPanel.openFor(app, cmd, anchor); return }
        root.appTask = { app: app, cmd: cmd, chat: root.chatId, pickedIn: root.draftChat }
        if (cmd.fetchTask) Backends.appHost.composeAppRequest("invoke", root.nextAppReq(), JSON.stringify({ bot: app.botId, appId: app.id, kind: "fetchTask", command: cmd.id, args: {}, conversation: root.chatId }))
        else if (cmd.taskInfo && cmd.taskInfo.url) root.openAppTask(app, cmd, cmd.taskInfo)
    }
    /// An app's message action (More actions ▸): Teams' message
    /// extension action with the message as its payload (commandContext
    /// "message"); its task module and answer as a compose action's
    /// (TASK-0645).
    function runMessageAction(app, cmd, m) {
        root.appBox = compose
        root.appPickedIn = root.draftChat
        console.info("COMPOSEAPP message action", app.name, cmd.id)
        const msg = { id: m.id, time: m.time, sender: m.sender || "", sender_mri: m.sender_mri || "", html: m.html || "", root_id: m.root_id || "", importance: m.importance || "" }
        root.appTask = { app: app, cmd: cmd, chat: root.chatId, message: msg, pickedIn: root.draftChat }
        if (cmd.fetchTask) Backends.appHost.composeAppRequest("invoke", root.nextAppReq(), JSON.stringify({ bot: app.botId, appId: app.id, kind: "fetchTask", command: cmd.id, args: { message: msg }, conversation: root.chatId }))
        else if (cmd.taskInfo && cmd.taskInfo.url) root.openAppTask(app, cmd, cmd.taskInfo)
    }
    /// The box's chat an app's command was picked in (its draft's key).
    property string appPickedIn: ""
    /// An app's card into the box it was picked in (TASK-0956): while the
    /// box still shows that chat; else into that chat's kept box (the
    /// compose box's: back there when you return), or dropped (a post's
    /// reply box, which keeps nothing). Never into another chat's box.
    function insertAppAttachment(app, a, pickedIn) {
        // (Its box went, a reply sent or closed meanwhile: dropped.)
        const box = root.appBox
        if (!a || !a.contentType || !box) return
        const card = { url: "", app_id: String(app.id), app_name: String(app.name || ""), app_icon: String(app.icon || ""), content_type: a.contentType, content: a.content || {}, anonymous: false, fromApp: true }
        const where = BoxCard.place(pickedIn, root.draftChat)
        if (where === "box") { box.appCard = card; box.focusEditor(); return }
        if (where === "kept" && box === compose) {
            const k = keptBoxes.take(pickedIn) || { files: [], conflicts: ({}), reshared: ({}), keptCopies: ({}), uploaded: ({}) }
            k.card = card
            keptBoxes.keep(pickedIn, k)
        }
        console.info("COMPOSEAPP card for another chat:", where === "kept" && box === compose ? "kept with it" : "dropped")
    }
    function appAnswer(json) {
        let r = {}
        try { r = JSON.parse(json) } catch (e) {}
        const t = root.appTask
        if (!t) return
        // (The chat changed meanwhile: a card goes to the chat it was
        // picked for, kept there; anything else is dropped.)
        if (t.chat !== root.chatId) {
            const ce = r.composeExtension
            if (!r.error && !r.errorCode && ce && (ce.type === "result" || ce.type === "botMessagePreview"))
                root.insertAppAttachment(t.app, ce.type === "botMessagePreview" ? ((ce.activityPreview || {}).attachments || [])[0] : (ce.attachments || [])[0], t.pickedIn)
            return
        }
        console.info("COMPOSEAPP answer", JSON.stringify(Object.keys(r)), r.task ? r.task.type : "", r.composeExtension ? r.composeExtension.type : "")
        if (r.error || r.errorCode) { root.toastRequested({ text: qsTr("Unable to reach app. Please try again.") }); return }
        if (r.task && r.task.type === "continue" && r.task.value) { root.openAppTask(t.app, t.cmd, r.task.value); return }
        if (r.task && r.task.type === "message") { root.toastRequested({ text: String(r.task.value || "") }); return }
        const ce = r.composeExtension
        if (ce && ce.type === "message" && ce.text) { root.toastRequested({ text: String(ce.text) }); return }
        if (ce && (ce.type === "result" || ce.type === "botMessagePreview")) {
            const a = ce.type === "botMessagePreview" ? ((ce.activityPreview || {}).attachments || [])[0] : (ce.attachments || [])[0]
            root.insertAppAttachment(t.app, a, t.pickedIn)
        }
    }
    Connections {
        target: Backends.appHost
        function onComposeAppReply(id, json) {
            if (RequestIds.isAnswerTo(id, root.appReqId)) { root.appReqId = ""; root.appAnswer(json) }
            else if (RequestIds.isAnswerTo(id, root.botConfigReq)) { root.botConfigReq = ""; root.botConfigAnswer(json) }
        }
    }
    // A bot's Settings (TASK-0436), Teams' launchBotConfig with ReConfig
    // (627711, Teams 26304): a task module with the bot's configuration
    // page, asked from the bot (`config/fetch` to 28:{bot}, about the team
    // in a channel or the chat) when its configuration says fetchTask,
    // else the configuration's own page; what the page submits goes back
    // as `config/submit`, whose answer may be another page or a message.
    property var botConfig: null
    property string botConfigReq: ""
    property var botConfigDialog: null
    function openBotSettings(bot, thread) {
        const how = BotMenu.launch(bot ? bot.configuration : null)
        console.info("BOTCONFIG open", bot ? bot.name : "", how ? how.kind : "none")
        if (!how || !thread) return
        root.botConfig = { bot: String(bot.mri || "").replace(/^28:/, ""), appId: String(bot.appId || ""), name: String(bot.name || ""),
                           icon: String(bot.icon || ""), thread: thread, chat: root.chatId }
        if (how.kind === "fetch") root.askBotConfig("configFetch", {})
        else root.openBotConfigPage(how.taskInfo)
    }
    function askBotConfig(kind, args) {
        const b = root.botConfig
        if (!b) return
        root.botConfigReq = root.appReqSeed + "config" + (++root.appReqSeq)
        Backends.appHost.composeAppRequest("invoke", root.botConfigReq, JSON.stringify({ bot: b.bot, appId: b.appId, kind: kind, command: "", args: args, conversation: b.thread }))
    }
    function botConfigAnswer(json) {
        let r = {}
        try { r = JSON.parse(json) } catch (e) {}
        const b = root.botConfig
        // (The chat changed meanwhile: dropped.)
        if (!b || b.chat !== root.chatId) return
        const a = BotMenu.answer(r)
        console.info("BOTCONFIG answer", a.kind)
        if (a.kind === "page") root.openBotConfigPage(a.taskInfo)
        else if (a.kind === "message") root.toastRequested({ text: a.text })
        else if (a.kind === "error") root.toastRequested({ text: qsTr("Unable to reach app. Please try again.") })
    }
    function openBotConfigPage(info) {
        const b = root.botConfig
        const c = Qt.createComponent("TaskModuleDialog.qml")
        if (!b || c.status !== Component.Ready) { console.warn("bot config", c.errorString()); return }
        // (In a channel the page is told its team too: the thread the bot
        // was asked about, the team's.)
        const d = c.createObject(root, { appId: b.appId, appName: b.name, appIcon: b.icon, taskInfo: info, hostThread: root.chatId,
                                         hostTeamThread: root.isChannel ? b.thread : "" })
        d.finished.connect((callId, error, result) => {
            console.info("BOTCONFIG page closed", error ? String(error) : "submitted")
            if (!error && result !== undefined && result !== null) root.askBotConfig("configSubmit", { data: result })
            if (root.botConfigDialog === d) root.botConfigDialog = null
            Qt.callLater(() => d.destroy())
        })
        root.botConfigDialog = d
        d.open()
    }
    function openAppTask(app, cmd, info) {
        const c = Qt.createComponent("TaskModuleDialog.qml")
        if (c.status !== Component.Ready) { console.warn("app task", c.errorString()); return }
        const d = c.createObject(root, { appId: String(app.id), appName: String(app.name || ""), appIcon: String(app.icon || ""), taskInfo: info, hostThread: root.chatId })
        d.finished.connect((callId, error, result) => {
            console.info("COMPOSEAPP task closed", error ? String(error) : "submitted")
            if (!error && result !== undefined && result !== null)
                Backends.appHost.composeAppRequest("invoke", root.nextAppReq(), JSON.stringify({ bot: app.botId, appId: app.id, kind: "submitAction", command: cmd.id,
                    args: root.appTask && root.appTask.message ? { data: result, message: root.appTask.message } : { data: result }, conversation: root.chatId }))
            Qt.callLater(() => d.destroy())
        })
        root.appTaskDialog = d
        d.open()
    }
    property var appTaskDialog: null
    function composeAppsForTest() { return { apps: compose.composeApps, panel: appPanel, task: root.appTaskDialog } }
    property var workflowDialog: null
    function openWorkflowDialog(page, prefilled) {
        const c = Qt.createComponent("TaskModuleDialog.qml")
        if (c.status !== Component.Ready) { console.warn("workflow dialog", c.errorString()); return }
        const d = c.createObject(root, {
            appId: "25b07509-bc6a-4a53-b683-9beb24e55570", appName: "Workflows",
            appIcon: "https://res.cdn.office.net/teamsappdata/app-assets/ring0/c3a1996d-db0f-4857-a6ea-7aabf0266b00/c3a1996d-db0f-4857-a6ea-7aabf0266b00_largeImage.png?v=2.1.5",
            taskInfo: { width: 800, height: 600,
                        url: "https://automations.teams.cloud.microsoft/webapps/workflows/prod/suggestedAction/" + page + "?theme={theme}&locale={locale}&ringId={ringId}" },
            hostThread: root.chatId,
            // Teams' launch input (chat-app 142420): Microsoft-owned, with
            // its own valid domains, which its NAA broker trusts.
            microsoftOwned: true,
            validDomains: ["automations.teams.cloud.microsoft", "flow.microsoft.com", "preview.flow.microsoft.com", "*.consent.azure-apihub.net",
                           "*.consent.azure-apim.net", "make.powerautomate.com", "make.preview.powerautomate.com", "make.preprod.powerautomate.com",
                           "make.gov.powerautomate.us", "make.high.powerautomate.us", "make.powerautomate.appsplatform.us"],
            hostContext: Object.assign({ chatId: root.chatId }, prefilled ? { subEntityId: JSON.stringify(prefilled) } : {}) })
        d.finished.connect(() => { if (root.workflowDialog === d) root.workflowDialog = null; Qt.callLater(() => d.destroy()) })
        root.workflowDialog = d
        d.open()
    }
    function smartRepliesForTest() { return { set: root.smartReplies, chips: root.smartReplyItems.text.map(c => c.title), special: root.smartReplyItems.special.map(c => c.kind + ":" + (c.title || c.value)), feedback: root.smartReplyItems.feedback, shown: smartReplyRow.visible } }
    function smartReplyFeedbackForTest() { return srFeedbackForm }
    function setSmartRepliesForTest(set) { root.smartReplies = set }
    function closeAttachForTest() { cloudAttach.closeMenu() }
    /// Click the first suggestion chip of this kind; its label, or "".
    function clickSuggestionForTest(kind) {
        for (let i = 0; i < smartReplyRow.children.length; i++) {
            const c = smartReplyRow.children[i]
            if (c.modelData && c.modelData.kind === kind && c.visible) { root.smartSuggestionClicked(c.modelData, c); return c.label }
        }
        return ""
    }
    function smartReplyFeedbackButtonForTest() { return srFeedback }

    // Typing indicator, as Teams draws it (chat-pane gutter box): the
    // latest typer's avatar, 16 px into the compose box and 24 px above it,
    // its bottom tucked under the box (declared before it, so drawn below);
    // then in a group chat the label ("X and Y are typing", 12 px, one line,
    // margin 0 0 4 12); then the pulsing dots. A 1:1 chat shows the avatar
    // and dots only; the label is then for screen readers.
    Row {
        id: typingRow
        visible: root.typingText.length > 0
        x: compose.x + 16; y: compose.y - 24
        height: 32
        Accessible.role: Accessible.StaticText
        Accessible.name: root.typingText
        Avatar { size: 32; name: root.typingAvatar; photoId: root.typingAvatarId }
        Text {
            visible: root.isGroup
            anchors.verticalCenter: parent.verticalCenter
            anchors.verticalCenterOffset: -2
            leftPadding: 12
            width: Math.min(implicitWidth, compose.width - 32 - 12 - 4 - 3 * 6 - 2 * 3 - 32)
            textFormat: Text.PlainText
            text: root.typingText
            elide: Text.ElideRight
            maximumLineCount: 1
            font.pixelSize: 12
            color: root.th.text
        }
        Item {
            width: 6 + 3 * 6 + 2 * 3; height: parent.height
            Row {
                x: 6; anchors.verticalCenter: parent.verticalCenter
                spacing: 3
                Repeater {
                    model: 3
                    Rectangle {
                        id: typingDot
                        required property int index
                        width: 6; height: 6; radius: 3
                        color: root.th.hc("#C8C6C4", "#000000")
                        SequentialAnimation on color {
                            running: typingRow.visible
                            loops: Animation.Infinite
                            PauseAnimation { duration: typingDot.index * 200 }
                            ColorAnimation { to: root.th.brand; duration: 200 }
                            ColorAnimation { to: "#C8C6C4"; duration: 200 }
                            PauseAnimation { duration: (2 - typingDot.index) * 200 + 200 }
                        }
                    }
                }
            }
        }
    }

    // The open tab: "" is Chat (or Posts); others replace the messages.
    property string tab: ""

    // Find in chat: matches among the loaded messages, newest first.
    /// Find in chat's pane is open (Main hosts it).
    property bool finding: false
    // A message found by Find in chat: it's brought into view (older pages
    // load until it's there) and the search terms are marked in it, as
    // Teams does.
    property var findMark: ({ id: "", terms: [] })
    property string seekId: ""
    property int seekTries: 0
    // (A channel reply shows in its post: `inPost` is the post.)
    function showFound(id, terms, inPost) {
        findMark = { id: id, terms: terms || [] }
        seekId = inPost || id; seekTries = 0
        seek()
    }
    /// Go to channel from a post view (Activity's): the channel's list
    /// at the post, once its posts are there (Teams lands on the post).
    function showChannelPost(id) {
        // (The channel may already be open, on another tab or a post's
        // details: the posts come back first.)
        tab = ""; postViewRoot = ""; channelAttendance = null
        findMark = { id: "", terms: [] }
        seekId = id; seekTries = 0
        Qt.callLater(seek)
    }
    function seek() {
        rowsNow()
        if (!seekId) return
        // (The chat just opened: its messages are still coming.)
        if (root.messages.length === 0) return
        if (root.postsLayout) { if (channelPosts.showPost(seekId)) { seekId = ""; return } }
        else {
            const i = root.listRows.findIndex(m => m.id === seekId)
            if (i >= 0) {
                // (Teams centres a deep-linked message and highlights it.)
                root.centerRow(i)
                root.flash(seekId)
                seekId = ""
                return
            }
        }
        if (root.chats.messagesHasOlder && seekTries < 40) {
            seekTries++
            if (!root.chats.messagesLoadingOlder) root.chats.loadOlderMessages()
        } else seekId = ""
    }
    onMessagesChanged: {
        // (A call end that just came is judged by the time now.)
        attendanceClock = Date.now()
        if (messages.length > 0) ChatSession.noteLoaded(chatId)
        if (seekId) Qt.callLater(seek)
        Qt.callLater(root.askSenderPresences)
    }
    // Teams puts each sender's presence on their picture in group and
    // meeting chats too, not only in a one-on-one (ost-test1's "OST group
    // test" on testpc1, 2026-12-07; GitHub #283): the presence the backend
    // keeps current for the people asked about (asked once per person, then
    // kept up by its minute poll), else the roster's from when it was read.
    /// The people the backend keeps current (lowercase MRI → availability).
    readonly property var peoplePresences: {
        if (isChannel) return ({})
        const out = {}
        try { const m = JSON.parse(Backends.chat.peoplePresenceJson || "{}"); for (const k in m) out[k.toLowerCase()] = m[k] } catch (e) {}
        return out
    }
    readonly property var senderPresences: {
        if (isChannel) return ({})
        const out = Object.assign({}, root.peoplePresences)
        for (const p of chatMembers) {
            const k = String(p.mri || "").toLowerCase()
            if (k && p.presence && !(k in out)) out[k] = p.presence
        }
        return out
    }
    function senderPresence(m) {
        if (m.ai_agent) return "Available"
        if (m.sender_mri && m.sender_mri === root.chatPhotoId) return root.chatPresence
        const k = String(m.sender_mri || "").toLowerCase()
        // (A bot shows as Available: Workflows in "OST group test".)
        if (k.indexOf("28:") === 0) return "Available"
        return k.indexOf("8:orgid:") === 0 ? (root.senderPresences[k] || "") : ""
    }
    /// The senders whose presence was asked for (lowercase MRIs).
    property var presenceAsked: ({})
    function askSenderPresences() {
        if (isChannel || !chatId) return
        const photo = String(root.chatPhotoId || "").toLowerCase()
        const want = {}
        for (const m of root.messages) {
            const k = String(m.sender_mri || "").toLowerCase()
            if (m.mine || k.indexOf("8:orgid:") !== 0 || k === photo || k in want) continue
            // (A roster snapshot doesn't count: only loadPresences puts
            // someone on the minute poll.)
            if (k in root.peoplePresences || root.presenceAsked[k]) continue
            want[k] = m.sender_mri
        }
        const ask = Object.keys(want)
        if (!ask.length) return
        const asked = Object.assign({}, root.presenceAsked)
        for (const k of ask) asked[k] = true
        root.presenceAsked = asked
        Backends.chat.loadPresences(JSON.stringify(ask.map(k => want[k])))
    }
    function marked(id, html) { return id && id === findMark.id ? root.th.markTerms(html, findMark.terms) : html }

    // An expanded tab (Teams' Expand tab, measured on winpc 2026-11-09):
    // the chat list goes and the channel's header gives way to the tab's
    // own (entity-header: 61 tall, white, a 0.67 px #E0E0E0 line under it,
    // padding 0 7 0 20): the app's icon (32, round) at 20, the tab's name
    // (18/25.7 bold) 20 after it, and "Collapse tab" (30 x 44, the filled
    // 20 px minimize arrow) at the right. Teams expands by routing to the
    // tab full screen, so leaving the tab or the channel collapses it.
    property bool tabExpanded: false
    property var expandedTab: null
    property var expandedAbout: null
    onTabChanged: { tabExpanded = false; tabConversationTab = null; manageApps = false }
    // A channel tab's conversation (Teams' btn-tab-conversation, measured
    // on winpc 2026-11-09): for app and website tabs, a 32 x 31.3 button
    // just before Meet now, "Show tab conversation" / "Hide tab
    // conversation" (the filled icon in brand while open); the pane opens
    // beside the channel (Main hosts it).
    readonly property var currentTab: isChannel && tab ? (channelTabs.find(t => t.name === tab) || null) : null
    property var tabConversationTab: null
    // Teams' channel Meet now (channel-meet-header-main-btn, measured on
    // winpc 2026-11-09): the video icon and "Meet now" (14 semibold), 97.2
    // wide from 834, else the icon alone (32); its chevron (20 x 32, a 16 px
    // glyph) ends 16 before Find on Posts, or before ··· on other tabs.
    readonly property real channelMeetRight: (isChannel && tab !== "" ? width - 43 : contextLeft) - 16
    readonly property real channelMeetLeft: channelMeetRight - 32
    readonly property bool channelPeopleShown: isChannel && !pane && !channelInfo.general
    readonly property real channelPeopleLeft: channelMeetLeft - (channelPeopleShown ? 34 : 0)
    signal channelMeetNow()
    /// See all in the people popover: Manage team ▸ Members.
    signal manageTeamMembers(string teamId)
    /// The channel card's team name: the team's channels (Manage team).
    signal manageTeamChannels(string teamId)
    // The channel's Meetings pane (Teams' View meetings: the meeting menu's
    // and ···'s), on the right where Find would be.
    property bool meetingsOpen: false
    function openMeetings() { finding = false; copilotOpen = false; participants.visible = false; meetingsOpen = true }

    // The open channel as the team list has it (its menu's state).
    readonly property var channelInfo: {
        if (!isChannel) return ({})
        const teams = Backends.chat.teamsJson ? JSON.parse(Backends.chat.teamsJson) : []
        for (const t of teams) { const c = (t.channels || []).find(c => c.id === root.chatId); if (c) return c }
        return ({ id: root.chatId, name: root.chatName })
    }
    signal openChannelWindow(string channelId)
    signal manageChannel(string channelId)
    signal manageChannelTags(string channelId)
    signal channelWorkflows(string channelId)
    // Teams' channel card on the channel title (TASK-0613), made when
    // first hovered.
    LazyObject {
        id: channelCard
        parentItem: root
        component: Component {
            ChannelCard {
                th: root.th
                channel: root.channelInfo
                team: { const t = (Backends.chat.teamsJson ? JSON.parse(Backends.chat.teamsJson) : []).find(t => t.id === root.teamId); return t || ({ id: root.teamId, name: root.teamName }) }
                onOpenTeam: root.manageTeamChannels(root.teamId)
                onManageChannel: root.manageChannel(root.chatId)
                onManageNotifications: channelMenu.showNotifyAt(title)
                onCopyLink: channelMenu.act("copy-link", root.channelInfo.name || root.chatName)
                onGetEmail: channelMenu.needEmailDialog().start(root.channelInfo)
                onShowMembers: root.manageTeamMembers(root.teamId)
            }
        }
    }
    /// The header as drawn (TASK-0613): the title's width, the tabs on show,
    /// whether the call control shows.
    function headerForTest() { return { title: title.width, titleText: title.implicitWidth, tabs: tabsFit.shown.length, hidden: tabsFit.hidden.length, callHidden: root.callHidden, call: callPrimary.visible, meetNow: meetNow.visible, width: header.width, toolbarLeft: header.toolbarLeft } }
    function channelCardForTest() { const c = channelCard.get(); c.showFor(title); return c }
    ChannelMenu {
        id: channelMenu
        channel: root.channelInfo
        teamId: root.teamId; teamName: root.teamName
        newestPost: { const posts = root.messages.filter(m => m.kind === "message" && (!m.root_id || m.root_id === m.id)); return posts.length ? posts[posts.length - 1].id : "" }
        postsAtBottom: !Backends.chat.channelPostsAtTop
        movedItems: root.contextInline < 2 && root.threadsButton ? [{ key: "details", label: qsTr("Open channel details"), icon: "panel-right-expand-20", keys: "Alt+P" }] : []
        onOpenDetails: participants.visible = !participants.visible
        onOpenInNewWindow: root.openChannelWindow(root.chatId)
        onManageChannel: root.manageChannel(root.chatId)
        onManageChannelTags: root.manageChannelTags(root.chatId)
        onWorkflows: root.channelWorkflows(root.chatId)
        header: true
        meetingsShown: !root.meetingsOpen
        onViewMeetings: root.openMeetings()
    }
    function channelMenuForTest2() { return channelMenu }
    // --channel-header-test: the header's people popover, meeting menu and
    // ··· menu, opened as a click would.
    function channelHeaderForTest(which) {
        if (which === "people") audiencePop.open()
        else if (which === "meet") channelMeetMenu.open()
        else if (which === "more") channelMenu.show(channelMore, channelMore.width + 6.3 - channelMenu.menu.implicitWidth, channelMore.height + 4.9)
        else if (which === "close") { audiencePop.close(); channelMeetMenu.close(); channelMenu.menu.close() }
        return { people: channelPeople.visible ? [channelPeople.x, channelPeople.width] : null, meet: [channelMeet.x, channelMeet.width],
                 audience: { people: audiencePop.people.map(p => p.name), bots: audiencePop.bots.map(b => b.name) },
                 meetMenu: channelMeetMenu.items.map(i => i.label), more: channelMenu.menu.items.map(i => i.separator ? "-" : i.label) }
    }
    function expandTab(t) {
        expandedTab = t
        expandedAbout = null
        tabExpanded = true
        takeExpandedAbout()
        if (t.app_id && !expandedAbout) Backends.appHost.appAboutLoad(t.app_id)
    }
    function takeExpandedAbout() {
        const r = Backends.appHost.appAboutJson ? JSON.parse(Backends.appHost.appAboutJson) : null
        if (r && root.expandedTab && r.app === root.expandedTab.app_id && r.about) root.expandedAbout = r.about
    }
    Connections {
        target: Backends.appHost
        enabled: root.tabExpanded && !root.expandedAbout
        function onAppAboutJsonChanged() { root.takeExpandedAbout() }
    }
    Rectangle {
        id: expandedHeader
        visible: root.tabExpanded
        width: parent.width; height: root.th.headerHeight
        color: root.th.surface
        AppIcon {
            x: 20; anchors.verticalCenter: parent.verticalCenter
            width: 32; height: 32
            source: (root.expandedTab && root.expandedTab.icon) || (root.expandedAbout ? root.expandedAbout.icon : "")
        }
        Text {
            x: 72; anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, collapseButton.x - x - 8)
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: root.expandedTab ? root.expandedTab.name : ""
            font.family: root.th.font; font.pixelSize: 18; font.weight: Font.Bold
            lineHeight: 25.7; lineHeightMode: Text.FixedHeight
            color: root.th.text
        }
        Rectangle {
            id: collapseButton
            anchors.right: parent.right; anchors.rightMargin: 7
            anchors.verticalCenter: parent.verticalCenter
            width: 30; height: 44; radius: 4
            color: collapseHover.hovered ? root.th.hover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "arrow-minimize-20-filled"; size: 20; color: root.th.onFill(collapseButton, root.th.text) }
            HoverHandler { id: collapseHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.tabExpanded = false }
            ToolTip.visible: collapseHover.hovered
            ToolTip.delay: 500
            ToolTip.text: qsTr("Collapse tab")
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Collapse tab")
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.th.tableBorder; color: root.th.divider }
    }
    // Open tab in new window: the tab in a window of its own.
    Component { id: tabWindowComponent; TabWindow {} }
    function popOutTab(t) {
        const w = tabWindowComponent.createObject(null, { tab: t, teamId: root.teamId, channelId: root.chatId, teamName: root.teamName, channelName: root.chatName, teamThread: root.teamThread })
        w.closing.connect(() => w.destroy())
        w.show()
        return w
    }
    // Reload tab: Teams renders the tab again (its own state goes).
    function reloadTabView(t) {
        if (t.kind === "StaticExtension") { if (channelFiles) channelFiles.reset() }
        else if (t.kind === "ChannelPage" && webTabLoader.item) (webTabLoader.item as ChannelPageTab).reload()
        else if (hostedTabLoader.item && hostedTabLoader.shown && hostedTabLoader.shown.id === t.id) (hostedTabLoader.item as WebApp).reload()
        // The Channel calendar: its week read again.
        else if (t.app_id === calendarTabApp && channelCalendarLoader.item) (channelCalendarLoader.item as ChannelCalendarTab).load()
    }

    function channelFilesForTest() { return channelFiles }
    // A channel's Shared tab: its folder in the team's SharePoint library.
    // (Made the first time a channel's Shared tab opens: TASK-0484.)
    readonly property var channelFiles: channelFilesLoader.item
    Loader {
        id: channelFilesLoader
        readonly property bool wanted: root.isChannel && root.tab === "Shared"
        property bool made: false
        onWantedChanged: if (wanted) made = true
        visible: wanted
        active: made || wanted
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        sourceComponent: ChannelFiles {
            teamId: root.teamId
            channelId: root.isChannel ? root.chatId : ""
            channelName: root.chatName
            reply: Backends.files.channelFilesJson ? JSON.parse(Backends.files.channelFilesJson) : ({})
            busy: Backends.files.channelFilesBusy
            onLoad: (t, c, d, i) => Backends.files.channelFilesLoad(t, c, d, i)
            onChange: (op, d, i, arg) => Backends.files.channelFilesChange(op, d, i, arg)
        }
    }
    // Shared: everything shared in this chat, from Teams' service
    // (ChatSharedTab, TASK-0639). (Made the first time it shows.)
    Loader {
        id: sharedPane
        readonly property bool wanted: (root.tab === "Shared" && !root.isChannel) || (root.tab === "Files" && !root.personal)
        active: wanted || !!item
        visible: wanted
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        sourceComponent: ChatSharedTab {
            ui: root.th; mainApi: Backends.core; filesApi: Backends.files; chatApi: Backends.chat
            chatId: root.chatId
            canUpload: compose.filesAllowed && !root.readOnly && !root.composeDisabled
            shown: sharedPane.wanted
            onGoToMessage: id => { root.tab = ""; if (id) root.showFound(id, "", "") }
            onOpenImages: (list, i, m) => root.openImageViewer(list, i, m)
        }
    }
    function sharedTabForTest() { return sharedPane.item }
    // A personal account's Files and Photos tabs (Teams free's, from its
    // message search; PersonalFilesTab, PersonalPhotosTab).
    function personalFilesForTest() { return personalFilesLoader.item }
    function personalPhotosForTest() { return personalPhotosLoader.item }
    // (Kept while its uploads are on their way, hidden off the tab.)
    property bool personalFilesBusy: false
    Loader {
        id: personalFilesLoader
        active: root.personal && !root.isChannel && (root.tab === "Files" || root.personalFilesBusy)
        visible: active && root.tab === "Files"
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        sourceComponent: PersonalFilesTab {
            chatId: root.chatId
            onBusyChanged: root.personalFilesBusy = busy
            messageCount: root.messages.length
            stamp: t => root.stamp(t)
            onToastRequested: d => root.toastRequested(d)
        }
    }
    Loader {
        id: personalPhotosLoader
        active: root.personal && root.tab === "Photos" && !root.isChannel
        visible: active
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        sourceComponent: PersonalPhotosTab {
            chatId: root.chatId
            messageCount: root.messages.length
            dayLabel: t => root.dayLabel(t)
            onOpenImage: (list, i, m) => root.openImageViewer(list, i, m)
        }
    }
    // A channel's Page: Teams' header and the page in Loop's own page
    // container (one per tab; a New page OST just added makes its page).
    function pageTabForTest() { return webTabLoader.item }
    Loader {
        id: webTabLoader
        readonly property string key: root.webTab ? root.chatId + "|" + root.webTab.id : ""
        property var shown: null
        onKeyChanged: { active = false; shown = root.webTab; active = !!key }
        active: false
        visible: active
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        sourceComponent: ChannelPageTab {
            tab: webTabLoader.shown
            channel: root.chatId
            location: root.chatName + (root.teamName ? " · " + root.teamName : "")
            // A Page tab without a page: Teams makes it (yours, or one with
            // no maker named).
            create: !!webTabLoader.shown && !webTabLoader.shown.content_url
                    && (root.newPageTabs.indexOf(webTabLoader.shown.id) >= 0 || !webTabLoader.shown.creator || webTabLoader.shown.creator === Backends.core.userMri)
            onPageCreated: root.reloadTabs()
        }
    }
    // A channel's app tab (Notes, other apps' tabs): the app's own page,
    // framed and answered as Teams hosts it (OST's TeamsJS host,
    // docs/spec/app-host.md), filling the tab under the channel's header.
    // A chat's own app tabs (another app added with "+") too.
    readonly property var hostedTab: channelTabs.find(t => t.name === tab && (t.kind === "Extension" || t.kind === "OneNote") && !!t.content_template) || null
    function reloadTabs() { if (isChannel) Backends.appHost.channelTabsLoad(teamId, chatId, chatName); else Backends.appHost.chatTabsLoad(chatId) }
    function hostedTabForTest() { return hostedTabLoader.item }
    function messageHostForTest() { return msgHost }
    Loader {
        id: hostedTabLoader
        // One host per tab: a new one when the channel or the tab changes.
        readonly property string key: root.hostedTab ? root.chatId + "|" + root.hostedTab.id + "|" + root.tabRevision : ""
        property var shown: null
        onKeyChanged: { active = false; shown = root.hostedTab; active = !!key }
        active: false
        visible: active
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        sourceComponent: WebApp {
            showHeader: false; teamsHost: true
            // (The tab's address must be the app's own, TASK-0574.)
            validFirst: true
            appName: hostedTabLoader.shown.name; appId: hostedTabLoader.shown.app_id
            hostContext: ({ entityId: hostedTabLoader.shown.entity_id, subEntityId: "" })
            hostThread: root.chatId; hostTeamThread: root.teamThread; hostTabId: hostedTabLoader.shown.id
            location: root.chatName + (root.teamName ? " · " + root.teamName : "")
            homeTemplate: hostedTabLoader.shown.content_template
            // The app set its tab up (Notes, once its section is made):
            // read the channel's tabs again, as Teams' list updates.
            // (Its page may rename it, e.g. Lists: the tab stays open under
            // its new name, as in Teams.)
            onHostEvent: (name, json) => { if (name === "tabSaved") { root.pendingOpenTab = hostedTabLoader.shown ? hostedTabLoader.shown.id : ""; root.reloadTabs() } }
        }
    }
    // A channel's Channel calendar tab: drawn by Teams itself (its tab has
    // no content address), so natively here (ChannelCalendarTab).
    readonly property string calendarTabApp: "44263ed4-f1ac-4e96-93aa-d24dd50459ea"
    readonly property var calendarTab: isChannel ? (channelTabs.find(t => t.name === tab && t.app_id === calendarTabApp) || null) : null
    signal openChannelMeeting(var meeting)
    function channelCalendarForTest() { return channelCalendarLoader.item }
    Loader {
        id: channelCalendarLoader
        active: !!root.calendarTab
        visible: active
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        sourceComponent: ChannelCalendarTab {
            teamId: root.teamId; channelId: root.chatId
            onOpenMeeting: m => root.openChannelMeeting(m)
            onAddEvent: root.scheduleMeeting()
            onJoinMeeting: m => root.joinMeetingRequested(m.join_url, m.subject || "")
        }
    }
    // A meeting chat's Attendance tab.
    function attendanceViewForTest() { return attendanceTabLoader.item || (channelAttendanceLoader.item ? (channelAttendanceLoader.item as Item).children[0] : null) }
    Loader {
        id: attendanceTabLoader
        active: root.isMeetingChat && root.tab === "Attendance" && !!root.meeting
        visible: active
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        sourceComponent: AttendanceView {
            thread: root.chatId; organizer: root.meeting.organizer_id; message: ""
            initialCall: root.attendanceCall
        }
    }
    // A meeting chat's Breakout Rooms tab (native, as Teams draws it).
    function breakoutTabForTest() { return breakoutTabLoader.item }
    Loader {
        id: breakoutTabLoader
        active: root.isMeetingChat && root.tab === "Breakout Rooms" && !!root.meeting
        visible: active
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        sourceComponent: BreakoutTab { thread: root.chatId; organizer: root.meeting ? root.meeting.organizer_id : "" }
    }
    // Q&A (Viva Engage's meeting Q&A) and Meeting Whiteboard: the pages
    // Teams embeds there, filling the tab (hwc-iframe), signed in with
    // OST's web profile.
    function meetingAppTabForTest() { return qnaTabLoader.item || whiteboardTabLoader.item }
    Loader {
        id: qnaTabLoader
        property string url: ""
        active: root.isMeetingChat && root.tab === "Q&A"
        visible: active
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        onActiveChanged: if (active && !url) url = root.qnaUrl()
        sourceComponent: WebApp { showHeader: false; appName: "Q&A"; appId: "5db56dd0-534d-467b-aeda-d622bee2574a"; location: root.chatName; home: qnaTabLoader.url
            teamsHost: true; deepNaa: false; hostThread: root.chatId; hostContext: ({ entityId: "", subEntityId: "" }) }
    }
    Loader {
        id: whiteboardTabLoader
        property string url: ""
        active: root.isMeetingChat && root.tab === "Meeting Whiteboard"
        visible: active
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        onActiveChanged: if (active && !url) url = root.whiteboardUrl()
        sourceComponent: WebApp { showHeader: false; appName: "Whiteboard"; appId: "95de633a-083e-42f5-b444-a4295d8e9314"; location: root.chatName; home: whiteboardTabLoader.url
            teamsHost: true; deepNaa: false; frameContext: "meetingStage"; hostThread: root.chatId; hostContext: ({ entityId: "", subEntityId: "" })
            // The meeting's own board (Teams' fluidboard), with Teams'
            // parameters; Whiteboard's changeWhiteboardUrl is kept for it.
            meetingBoard: root.meeting ? { organizer: root.meeting.organizer_id || "", title: root.chatName, params: {
                tabStart: Date.now(), correlation: root.newGuid(), initiator: root.meeting.organizer_id === root.myOid, meetingId: root.meetingIdB64,
                user: root.myOid, tenant: Backends.core.tenantId() || "" } } : null }
    }
    // The built-in chat tabs (docs/spec/chat-tabs.md). Notes: the chat's
    // Loop page under Teams' own header; Recap: drawn by Teams; Storyline:
    // Viva Engage's page, which Teams embeds (hwc-iframe), for the person
    // you chat with (your own in your notes chat).
    readonly property bool builtInTab: !root.isChannel && !root.webTab && !root.channelTabs.some(t => t.name === root.tab)
    function notesTabForTest() { return notesTabLoader.item }
    function recapTabForTest() { return recapTabLoader.item }
    function storylineTabForTest() { return storylineTabLoader.item }
    Loader {
        id: notesTabLoader
        active: root.builtInTab && root.tab === "Notes" && !root.isMeetingChat
        visible: active
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        sourceComponent: ChatNotesTab { chat: root.chatId; location: root.chatName }
    }
    Loader {
        id: recapTabLoader
        active: root.builtInTab && root.tab === "Recap"
        visible: active
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        sourceComponent: RecapTab {
            meeting: root.isMeetingChat
            hasAttendance: root.hasAttendanceReport
            onOpenAttendance: root.openAttendance("")
        }
    }
    // The person whose storyline it is: the other one in a 1:1 chat
    // (19:{oid}_{oid}@unq.gbl.spaces), you in your notes chat.
    readonly property string storylineOid: isSelf ? myOid
        : chatId.endsWith("@unq.gbl.spaces") ? (chatId.slice(3, -"@unq.gbl.spaces".length).split("_").find(o => o !== myOid) || "") : ""
    function storylineUrl() {
        return "https://engage.cloud.microsoft/teams-branded-exp/officeusers/" + storylineOid
            + "/storyline?hostappname=TeamsModern&appsessionid=" + newGuid()
    }
    Loader {
        id: storylineTabLoader
        property string url: ""
        property string forOid: ""
        active: root.builtInTab && root.tab === "Storyline" && !!root.storylineOid
        visible: active
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        onActiveChanged: if (active && (!url || forOid !== root.storylineOid)) { forOid = root.storylineOid; url = root.storylineUrl() }
        sourceComponent: WebApp { showHeader: false; appName: "Storyline"; appId: "683f3525-d193-4a67-8d91-22093beab1ca"; location: root.chatName; home: storylineTabLoader.url
            teamsHost: true; hostThread: root.chatId; hostContext: ({ entityId: "storyline", subEntityId: "" }) }
    }

    // A channel tab's menu, exactly as Teams builds it (the backend gives
    // each tab its chevron menu and right-click menu; docs/spec/channel-tabs.md).
    MenuPopup {
        id: tabMenu
        property var tab: null
        property var entries: []
        readonly property var icons: ({
            popOut: "window-new-20", expandTab: "arrow-maximize-20", reloadTab: "arrow-clockwise-20",
            goToWebsite: "globe-20", copyLink: "link-20", renameTab: "edit-20", updateTab: "settings-20",
            devicePermissions: "shield-keyhole-20", aboutTab: "info-20", moveLeft: "arrow-left-20",
            moveRight: "arrow-right-20", removeTab: "delete-20"
        })
        items: entries.map(e => e.key === "divider" ? { separator: true } : { label: e.label, icon: icons[e.key] || "", enabled: e.enabled })
        function show(t, list, anchor, px, py) {
            tab = t; entries = list
            parent = anchor; x = px; y = py
            open()
        }
        onPicked: i => root.tabAction(entries[i].key, tab)
    }
    function tabAction(key, t) {
        if (key === "copyLink") Backends.appHost.copyTabLink(root.teamId, root.chatId, JSON.stringify(t))
        else if (key === "goToWebsite") { if (t.website_url) Backends.core.openExternal(t.website_url) }
        else if (key === "renameTab") renameDialog.start(t)
        else if (key === "updateTab") root.updateTabRequested(t)
        else if (key === "removeTab") removeDialog.start(t)
        else if (key === "moveLeft") Backends.appHost.channelTabChange("left", root.teamId, root.chatId, t.id, "")
        else if (key === "moveRight") Backends.appHost.channelTabChange("right", root.teamId, root.chatId, t.id, "")
        else if (key === "reloadTab") root.reloadTabView(t)
        else if (key === "expandTab") root.expandTab(t)
        else if (key === "popOut" || key === "popOutChannelPage") root.popOutTab(t)
        else if (key === "aboutTab") aboutDialog.start(t)
        else if (key === "devicePermissions") appPermissions.show(t.app_id)
    }
    // Teams' App permissions for a tab's app.
    AppPermissionsDialog { id: appPermissions }
    // Teams' platform dialog (Fluent Dialog, as measured): 600 wide,
    // padding 24, radius 8, shadow 64; a header row of the title, "About"
    // and a close button; content below.
    component TabDialog: Popup {
        id: td
        property string title
        default property alias body: tdBody.data
        anchors.centerIn: Overlay.overlay
        modal: true; padding: 24; width: 600
        background: FluentSurface { depth: 64; radius: 8 }
        contentItem: Column {
            Item { width: 1; height: 19.4 }
            Item {
                width: parent.width; height: 31.3
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    textFormat: Text.PlainText
                    text: td.title
                    font.family: root.th.font; font.pointSize: 12.285; font.weight: Font.DemiBold; color: root.th.text // 16.38 px
                }
                Row {
                    anchors.right: parent.right
                    Rectangle {
                        id: hcFill11
                        width: 96; height: 31.3; radius: 4
                        color: aboutHover.hovered ? root.th.menuHover : "transparent"
                        Text { anchors.centerIn: parent; text: qsTr("About"); font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.onFill(hcFill11, root.th.brandLink) }
                        HoverHandler { id: aboutHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.tabAction("aboutTab", renameDialog.visible ? renameDialog.tab : removeDialog.tab) }
                        Accessible.role: Accessible.Button; Accessible.name: qsTr("About")
                    }
                    Rectangle {
                        id: hcFill12
                        width: 32; height: 31.3; radius: 4
                        color: closeHover.hovered ? root.th.menuHover : "transparent"
                        FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(hcFill12, root.th.textStrong) }
                        HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: td.close() }
                        Accessible.role: Accessible.Button; Accessible.name: qsTr("Close %1").arg(td.title)
                    }
                }
            }
            Column { id: tdBody; width: parent.width }
        }
    }
    component PrimaryButton: Rectangle {
        id: pb
        property string label
        signal clicked()
        width: 96; height: 31.3; radius: 4
        color: !enabled ? root.th.disabled : pbh.hovered ? root.th.brandHover : root.th.brandFill
        Text { anchors.centerIn: parent; textFormat: Text.PlainText; text: pb.label; color: root.th.onFill(pb, "white"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold }
        HoverHandler { id: pbh; cursorShape: pb.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor }
        TapHandler { enabled: pb.enabled; onTapped: pb.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: label
    }
    // Rename: "Rename {name}", "Tab name", the field with its validity icon,
    // Teams' errors (empty, over 128, already used), Save.
    TabDialog {
        id: renameDialog
        property var tab: null
        property bool saving: false
        property string failure: ""
        readonly property string error: {
            const v = renameField.text, t = v.trim()
            if (t === "") return qsTr("Name is required")
            if (v.length > 128) return qsTr("Tab name cannot exceed %1 characters.").arg(128)
            const others = root.channelTabs.filter(x => tab && x.id !== tab.id).map(x => x.name.trim().toLowerCase())
            if (others.indexOf(t.toLowerCase()) >= 0) return qsTr("You already have a tab with that name. Try a different one.")
            return ""
        }
        title: qsTr("Rename %1").arg(tab ? tab.name : "")
        function start(t) { tab = t; saving = false; failure = ""; renameField.text = t.name; open() }
        function save() {
            if (error || saving) return
            saving = true
            Backends.appHost.channelTabChange("rename", root.teamId, root.chatId, tab.id, renameField.text.trim())
        }
        onOpened: { renameField.forceActiveFocus(); renameField.cursorPosition = renameField.text.length }
        Item { width: 1; height: 20 }
        Item {
            width: parent.width; height: 20
            Text { text: qsTr("Tab name"); font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text }
            Text { anchors.right: parent.right; textFormat: Text.PlainText; text: renameDialog.error; font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.danger; Accessible.role: Accessible.AlertMessage }
        }
        Item { width: 1; height: 10 }
        Rectangle {
            width: parent.width; height: 32; radius: 4; color: root.th.inputFilled; border.color: root.th.transparentStroke
            TextInput {
                id: renameField
                x: 12; width: parent.width - 12 - 40; anchors.verticalCenter: parent.verticalCenter
                font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text; clip: true
                selectByMouse: true
                Keys.onReturnPressed: renameDialog.save()
                Keys.onEnterPressed: renameDialog.save()
                Accessible.name: qsTr("Tab name")
            }
            // Fluent's focus indicator: a 2 px brand line along the bottom.
            Rectangle {
                visible: renameField.activeFocus
                anchors.bottom: parent.bottom; width: parent.width; height: 2; radius: 1
                color: root.th.brand
            }
            FluentIcon {
                anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter
                name: renameDialog.error ? "error-circle-20-filled" : "presence-available-20-regular"; size: 20
                color: renameDialog.error ? root.th.danger : root.th.brandLink
            }
        }
        Text {
            width: parent.width; wrapMode: Text.Wrap
            visible: !!renameDialog.failure
            textFormat: Text.PlainText
            text: renameDialog.failure
            font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.danger
        }
        Item { width: 1; height: 20 }
        Item {
            width: parent.width; height: 31.3
            PrimaryButton { anchors.right: parent.right; label: qsTr("Save"); enabled: !renameDialog.error && !renameDialog.saving; onClicked: renameDialog.save() }
        }
    }
    // Remove: "Want to remove this tab?" (a Page: "...this page?"), Remove
    // (then "Removing").
    TabDialog {
        id: removeDialog
        property var tab: null
        property bool removing: false
        property string failure: ""
        readonly property bool page: !!tab && tab.kind === "ChannelPage"
        title: page ? qsTr("Want to remove this page?") : qsTr("Want to remove this tab?")
        function start(t) { tab = t; removing = false; failure = ""; open() }
        Item { width: 1; height: 20 }
        Text {
            width: parent.width; wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: removeDialog.page ? qsTr("The page will be removed, not deleted. You can still access it from Microsoft Loop.")
                : qsTr("The %1 tab will be permanently removed.").arg(removeDialog.tab ? removeDialog.tab.name : "")
            font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text
        }
        Text {
            width: parent.width; wrapMode: Text.Wrap
            visible: !!removeDialog.failure
            textFormat: Text.PlainText
            text: removeDialog.failure
            font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.danger
        }
        Item { width: 1; height: 20 }
        Item {
            width: parent.width; height: 31.3
            PrimaryButton {
                anchors.right: parent.right
                label: removeDialog.removing ? qsTr("Removing") : qsTr("Remove")
                enabled: !removeDialog.removing
                onClicked: { removeDialog.removing = true; Backends.appHost.channelTabChange("remove", root.teamId, root.chatId, removeDialog.tab.id, "") }
            }
        }
    }
    // About this tab (Teams' About dialog).
    TabAboutDialog { id: aboutDialog }
    // A channel's Existing page (Teams' Add an existing page).
    ExistingPageDialog { id: existingPageDialog; onNewPage: root.addTabChoice("newPage") }
    function existingPageDialogForTest() { return existingPageDialog }
    // A tab change's outcome: close its dialog, or show Teams' failure text.
    Connections {
        target: Backends.appHost
        function onChannelTabResultChanged() {
            const r = JSON.parse(Backends.appHost.channelTabResult || "{}")
            if (r.op === "rename" && renameDialog.tab && r.tab === renameDialog.tab.id) {
                if (r.ok) { if (root.tab === renameDialog.tab.name) root.tab = renameField.text.trim(); renameDialog.close() }
                else { renameDialog.saving = false; renameDialog.failure = qsTr("Unable to save %1 tab configuration.").arg(renameDialog.tab.name) }
            } else if (r.op === "add" && r.ok && r.conversation === root.chatId && r.tab && root.visible) {
                // A New page's tab: its page is made when it opens.
                if (root.pendingNewPage) { root.newPageTabs = root.newPageTabs.concat([r.tab]); root.pendingNewPage = false }
                root.pendingOpenTab = r.tab
            } else if (r.op === "remove" && removeDialog.tab && r.tab === removeDialog.tab.id) {
                if (r.ok) { if (root.tab === removeDialog.tab.name) root.tab = ""; removeDialog.close() }
                else { removeDialog.removing = false; removeDialog.failure = qsTr("We couldn't remove your tab. Please try later.") }
            }
        }
    }
    component DialogButton: Rectangle {
        id: db
        property string label
        property bool primary: false
        signal clicked()
        width: dbText.implicitWidth + 32; height: 32; radius: root.th.radius
        opacity: enabled ? 1 : 0.5
        color: primary ? (dbh.hovered ? root.th.brandHover : root.th.brandFill) : (dbh.hovered ? root.th.rowHover : root.th.input)
        border.color: primary ? "transparent" : root.th.stroke
        Text { id: dbText; anchors.centerIn: parent; textFormat: Text.PlainText; text: db.label; color: root.th.onFill(db, db.primary ? "white" : root.th.text); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold }
        HoverHandler { id: dbh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: if (db.enabled) db.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: label
    }
    // Test hooks for the tab menu.
    // Drags tab `name` (start), over tab `name` (over), and drop / cancel.
    function tabDragForTest(kind, name) {
        if (kind === "start") { const i = tabNames.indexOf(name); const it = tabRepeater.itemAt(i); tabDragStart(i, Qt.point(it.width / 2, 28)); return i }
        if (kind === "over") { const f = tabDragFrom, a = tabRepeater.itemAt(f), b = tabRepeater.itemAt(tabNames.indexOf(name)); tabDragMove(f, Qt.point(b.x + b.width / 2 - (a.x + tabDragPress.x), 1)); return tabDragOver }
        if (kind === "drop") { tabDragEnd(); return 0 }
        tabDragCancel(); return 0
    }
    function tabMenuForTest(name) { const t = root.channelTabs.find(x => x.name === name); return t ? t.menu.map(e => e.enabled ? e.key : e.key + "(off)") : [] }
    function tabMenuShowForTest(name) {
        const i = root.tabNames.indexOf(name), t = root.channelTabs.find(x => x.name === name)
        // The open tab's chevron menu; a tab that can't be opened (a website
        // tab) has its right-click menu.
        if (t) tabMenu.show(t, t.menu.length && !t.opens_in_browser ? t.menu : t.context_menu, tabRepeater.itemAt(i) || header, 0, 56)
    }
    function overflowMenuForTest() { tabOverflowMenu.open() }
    function closeOverflowForTest() { tabOverflowMenu.close() }
    function tabMenuCloseForTest() { tabMenu.close() }
    function tabActionForTest(name, key) { const t = root.channelTabs.find(x => x.name === name); if (t) root.tabAction(key, t); return t ? JSON.stringify({ website: t.website_url || "" }) : "" }
    function tabAboutForTest(name) { const t = root.channelTabs.find(x => x.name === name); if (t) aboutDialog.start(t); return !!t }
    function tabAboutCloseForTest() { aboutDialog.close() }
    function tabAboutStateForTest() { return JSON.stringify({ visible: aboutDialog.visible, opened: aboutDialog.opened, w: aboutDialog.width, h: aboutDialog.height, json: (Backends.appHost.appAboutJson || "").slice(0, 120) }) }
    function tabDialogCloseForTest() { renameDialog.close(); removeDialog.close() }
    function tabDialogForTest(kind, name) { const t = root.channelTabs.find(x => x.name === name); if (!t) return false; if (kind === "rename") renameDialog.start(t); else removeDialog.start(t); return true }
    function tabChangeForTest(op, name, arg) { const t = root.channelTabs.find(x => x.name === name); if (t) Backends.appHost.channelTabChange(op, root.teamId, root.chatId, t.id, arg || ""); return !!t }

    // Participants (Teams' roster flyout, measured on winpc): "People (n)",
    // you first with "You" under your name, each 48 tall with a 32 px
    // picture and presence; then a divider and Add people.
    Item {
        id: participants
        visible: false
        onVisibleChanged: if (visible) { root.copilotOpen = false; root.copilotHistoryOpen = false }
        z: 50
        anchors { top: header.bottom; right: parent.right; topMargin: 4; rightMargin: 16 }
        width: 251.3
        height: Math.min(root.height - header.height - 16, (canLeave ? leaveRow.y + leaveRow.height : canAdd ? addRow.y + addRow.height : rows.y + rows.height) + 16.7)
        // Leave shows once there are more than two people (Teams).
        readonly property bool canLeave: canAdd && members.length > 2
        // Teams offers Add people in group chats.
        readonly property bool canAdd: root.isGroup && !root.isChannel
        FluentSurface { anchors.fill: parent; depth: 16; radius: 4; color: root.th.surface }
        // The chat's roster (thread members), you first; channels fall back
        // to the people seen in the posts.
        // (Listed only while it shows: its rows were made again for every
        // chat switch with the list hidden; TASK-0484.)
        readonly property var members: visible ? rosterMembers() : []
        function rosterMembers() {
            const roster = root.chatMembers
            if (roster.length > 0) {
                const me = roster.filter(m => m.me).map(m => ({ name: m.name || root.myName, mri: m.mri, me: true }))
                return me.concat(roster.filter(m => !m.me).map(m => ({ name: m.name, mri: m.mri, mail: m.mail, presence: m.presence || "" })))
            }
            const seen = {}, out = []
            if (root.myName) { out.push({ name: root.myName, mri: "me", me: true }); seen.me = true }
            for (const m of root.messages) {
                if (m.mine || !m.sender_mri || !m.sender || seen[m.sender_mri]) continue
                seen[m.sender_mri] = true
                out.push({ name: m.sender, mri: m.sender_mri })
            }
            return out
        }
        Text {
            x: 15.7; y: 17.7; height: 16; verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
            text: root.isChannel ? qsTr("People in the channel") : qsTr("People (%1)").arg(participants.members.length)
            font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.th.textSecondary
        }
        Column {
            id: rows
            x: 6.7; y: 37.7
            Repeater {
                model: participants.members
                Rectangle {
                    id: prow
                    required property var modelData
                    width: 242; height: 48; radius: 4
                    color: prowHover.hovered ? root.th.pick("#F5F5F5", "#2E2E2E", "#1AEBFF") : "transparent"
                    Avatar {
                        x: 12; y: 7; size: 32
                        name: prow.modelData.name
                        photoId: prow.modelData.mri
                        opensProfile: !prow.modelData.me
                        presence: prow.modelData.me ? root.myPresence : prow.modelData.presence || (prow.modelData.mri === root.chatPhotoId ? root.chatPresence : "")
                    }
                    Text {
                        x: 54; y: prow.modelData.me ? 5 : 13; height: 20; verticalAlignment: Text.AlignVCenter
                        width: 176; elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: prow.modelData.name
                        font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(prow, root.th.text)
                    }
                    Text {
                        visible: !!prow.modelData.me
                        x: 54; y: 25; height: 16; verticalAlignment: Text.AlignVCenter
                        text: qsTr("You")
                        font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(prow, root.th.text)
                    }
                    HoverHandler { id: prowHover }
                    // Remove (chat-header-remove-user-button): an X on hover,
                    // for others in a group chat.
                    Rectangle {
                        id: removeBtn
                        visible: participants.canAdd && !prow.modelData.me && (prowHover.hovered || removeHover.hovered)
                        x: 198.2; anchors.verticalCenter: parent.verticalCenter
                        width: 32; height: 32; radius: 4
                        color: "transparent"
                        FluentIcon { anchors.centerIn: parent; name: removeHover.hovered ? "dismiss-20-filled" : "dismiss-20"; size: 20; color: removeHover.hovered ? root.th.brand : root.th.textStrong }
                        HoverHandler { id: removeHover; cursorShape: Qt.PointingHandCursor }
                        // (Teams keeps the People list open behind the
                        // confirmation, Teams web 2026-12-09.)
                        TapHandler { onTapped: memberRemoveDialog.start(prow.modelData) }
                        ToolTip.visible: removeHover.hovered
                        ToolTip.text: qsTr("Remove")
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Remove %1").arg(prow.modelData.name)
                    }
                    ToolTip.visible: prowHover.hovered && !removeHover.hovered && !prow.modelData.me
                    ToolTip.text: prow.modelData.name
                    ToolTip.delay: 600
                    Accessible.role: Accessible.MenuItem
                    Accessible.name: prow.modelData.name + (prow.modelData.me ? ", " + qsTr("You") : "")
                }
            }
        }
        Rectangle {
            visible: participants.canAdd
            x: 16.7; y: rows.y + rows.height + 7; width: 218; height: root.th.tableBorder
            color: root.th.pick("#E0E0E0", "#3D3D3D", "#000000")
        }
        // Add people (chat-add-members): person-add at 24.3, the label at 60.3.
        Rectangle {
            id: addRow
            visible: participants.canAdd
            x: 2.7; y: rows.y + rows.height + 12.6
            width: 246; height: 31.3; radius: 4
            color: addHover.hovered ? root.th.pick("#F5F5F5", "#2E2E2E", "#1AEBFF") : "transparent"
            FluentIcon { x: 21.6; anchors.verticalCenter: parent.verticalCenter; name: "people-add-20"; size: 20; color: root.th.onFill(addRow, root.th.textStrong) }
            Text { x: 57.6; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Add people"); font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(addRow, root.th.text) }
            HoverHandler { id: addHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { participants.visible = false; root.openAddPeople() } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Add people")
        }
    }
    // Leave (leave-chat-btn): person-arrow-left at 24.3, 32 tall.
    Rectangle {
        id: leaveRow
        parent: participants
        visible: participants.canLeave
        x: 2.7; y: addRow.y + addRow.height
        width: 246; height: 32; radius: 4
        color: leaveHover.hovered ? root.th.pick("#F5F5F5", "#2E2E2E", "#1AEBFF") : "transparent"
        FluentIcon { x: 21.6; anchors.verticalCenter: parent.verticalCenter; name: "person-arrow-left-20"; size: 20; color: root.th.onFill(leaveRow, root.th.textStrong) }
        Text { x: 57.6; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Leave"); font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(leaveRow, root.th.text) }
        HoverHandler { id: leaveHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: { const me = participants.rosterMembers().find(m => m.me); participants.visible = false; memberRemoveDialog.startLeave(me) } }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Leave")
    }
    function openAddPeople() {
        addPeople.members = participants.rosterMembers().map(m => m.mri)
        addPeople.start()
    }
    AddPeopleDialog {
        id: addPeople
        onAccepted: (people, days) => Backends.chat.addChatMembers(JSON.stringify(people.map(p => p.mri)), days)
    }
    function addPeopleForTest() { return addPeople }
    // Teams' remove-user-dialog: 600 wide, radius 8; the title 20/28
    // semibold at 24.7, the note at 59.3, Cancel and Remove at 88.7.
    Popup {
        id: memberRemoveDialog
        parent: Overlay.overlay
        modal: true; focus: true
        width: 600; height: 144.7; padding: 0
        anchors.centerIn: Overlay.overlay
        closePolicy: Popup.CloseOnEscape
        property var member: null
        // Leaving (yourself): Teams' "Leave the conversation?".
        property bool leaving: false
        function start(m) { member = m; leaving = false; open() }
        function startLeave(m) { member = m; leaving = true; open() }
        background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
        Overlay.modal: Rectangle { color: root.th.hc("#66000000", "#80000000") }
        Text {
            x: 24.7; y: 24.7; width: 550; height: 28; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight
            textFormat: Text.PlainText
            text: memberRemoveDialog.leaving ? qsTr("Leave the conversation?") : qsTr("Remove %1 from the conversation?").arg(memberRemoveDialog.member ? memberRemoveDialog.member.name : "")
            font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: root.th.text
        }
        Text {
            x: 24.7; y: 59.3; height: 20; verticalAlignment: Text.AlignVCenter
            text: memberRemoveDialog.leaving ? qsTr("You'll still have access to the chat history.") : qsTr("They'll still have access to the chat history.")
            font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text
        }
        Row {
            x: 375.3; y: 88.7; spacing: 8
            Rectangle {
                id: hcFill13
                width: 96; height: 31.3; radius: 4
                color: rCancelHover.hovered ? root.th.menuHover : root.th.surface; border.color: root.th.stroke
                Text { anchors.centerIn: parent; text: qsTr("Cancel"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.onFill(hcFill13, root.th.text) }
                HoverHandler { id: rCancelHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: memberRemoveDialog.close() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Cancel")
            }
            Rectangle {
                id: hcFill14
                width: 96; height: 31.3; radius: 4
                color: rOkHover.hovered ? root.th.brandHover : root.th.brandFill
                Text { anchors.centerIn: parent; text: memberRemoveDialog.leaving ? qsTr("Leave") : qsTr("Remove"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.onFill(hcFill14, "white") }
                HoverHandler { id: rOkHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: memberRemoveDialog.confirm() }
                Accessible.role: Accessible.Button
                Accessible.name: memberRemoveDialog.leaving ? qsTr("Leave") : qsTr("Remove")
            }
        }
        function confirm() {
            const m = member
            close()
            if (m) Backends.chat.removeChatMember(m.mri)
        }
    }
    function memberRemoveDialogForTest() { return memberRemoveDialog }

    function wrapSelection(tag) { compose.wrapSelection(tag) }
    // Files picked to send with the next message (local paths).
    property var pendingFiles: []
    // The chat the open box's files upload for (TASK-0618; kept boxes
    // below keep theirs).
    property string filesChat: ""
    // The box's files' uploads (Teams uploads as it attaches): {path:
    // {progress, done, error}}.
    readonly property var composeUploads: {
        let all = {}
        try { all = JSON.parse(root.chats.attachUploadsJson || "{}") } catch (e) { all = {} }
        const out = {}
        for (const p of root.pendingFiles) { const u = all[(root.filesChat || root.chatId) + "\n" + p]; if (u) out[p] = u }
        return out
    }
    // The box's files are its chat's (TASK-0978): kept for it while another
    // chat is open, back when you return (KeptBoxes, CloudAttach.kept: a
    // cloud file still being read is finished there), never sent with the
    // next chat's message as 0.6.0 and 0.6.1 did. (The same backends as the
    // clip's.)
    KeptBoxes {
        id: keptBoxes
        chats: firstClip.chats
        session: firstClip.renderer
        onForgotten: chat => cloudAttach.forget(chat)
        // (Deleted or left while it's open: what its box holds goes now,
        // so the box it leaves next is empty and the chat keeps nothing.)
        onRemoved: chat => { if (root.draftChat && keptBoxes.belongs(String(root.draftChat), chat)) root.dropBox() }
    }
    /// What the box holds besides its draft, gone: its files and an app's
    /// card (TASK-0956).
    function dropBox() {
        // (Their uploads stop too, as the box's Discard does, TASK-0618.)
        for (const p of root.pendingFiles) root.chats.cancelAttachUpload(root.filesChat || root.chatId, p)
        root.clearAttachments()
        BoxCard.leave(compose)
    }
    // An app's card in the box (a poll picked here) is its chat's too, kept
    // with its files (TASK-0956): 0.6.4 left it in the box, and the next
    // chat's Send sent it there.
    function leaveBox(chat) {
        // (Their uploads go on, for the chat they were attached in:
        // TASK-0618.)
        const k = { chat: root.filesChat, files: root.pendingFiles, conflicts: root.fileConflicts, reshared: root.reshared, keptCopies: root.keptCopies, uploaded: root.uploaded }
        k.card = BoxCard.leave(compose)
        if (cloudAttach.leave(chat) || k.files.length || k.card) keptBoxes.keep(chat, k)
        else keptBoxes.take(chat)
        root.pendingFiles = []
    }
    function arriveBox(chat) {
        cloudAttach.arrive(chat)
        // (The box's files upload for the chat now open, TASK-0618.)
        root.filesChat = root.chatId
        const k = keptBoxes.take(chat)
        if (k) BoxCard.arrive(compose, k.card)
        if (!k || !k.files.length) { root.fileConflicts = ({}); root.reshared = ({}); root.keptCopies = ({}); root.uploaded = ({}); root.nextConflict() }
        else {
            root.fileConflicts = k.conflicts; root.reshared = k.reshared; root.keptCopies = k.keptCopies
            root.uploaded = k.uploaded || ({})
            root.pendingFiles = k.files
            root.nextConflict()
        }
        // The files of a message to it that didn't go while no box showed
        // it (TASK-1014).
        const back = chat ? root.chats.takeReturnedFiles(chat) : ""
        if (back) root.addReturnedFiles(JSON.parse(back))
    }
    /// A message's files that didn't go, back in the box after what it
    /// holds (TASK-1014): those uploaded already go as their records on the
    /// next Send, not uploaded again.
    function addReturnedFiles(lines) {
        const m = ReturnedFiles.merge({ files: root.pendingFiles, uploaded: root.uploaded, reshared: root.reshared, cloud: cloudAttach.pending },
                                      lines, () => ++cloudAttach.seq)
        root.uploaded = m.uploaded; root.reshared = m.reshared
        root.pendingFiles = m.files
        if (m.cloud.length) cloudAttach.pending = cloudAttach.pending.concat(m.cloud)
    }
    /// Drop what is attached but not sent (local files and cloud files).
    function clearAttachments() { pendingFiles = []; cloudAttach.clear(); dropLinked() }
    /// A pasted file link still being read when the message went: its card
    /// goes with the message's text (it isn't sent later on its own).
    function dropInflightLinks() {
        if (!linkedFiles.length) return
        cloudAttach.pending = cloudAttach.pending.filter(c => !c.linked)
        dropLinked()
    }
    /// Pasted file links go with the box's files, and their access banner.
    function dropLinked() { linkedFiles = []; if (accessKey) { accessKey = ""; compose.bannerText = "" } }
    // Files picked from OneDrive or SharePoint, with Teams' Attach popover,
    // cloud file picker and their cards' Link settings (CloudAttach).
    readonly property alias pendingCloud: cloudAttach.pending
    readonly property bool hasFiles: pendingFiles.length > 0 || cloudAttach.hasFiles
    /// What the backend sends: local paths, then "cloud:" and each read
    /// cloud file.
    function fileLines() {
        return pendingFiles.map(p => ReturnedFiles.lineFor(p, root.uploaded, root.reshared))
            .concat(cloudAttach.lines()).join("\n")
    }
    /// Files uploaded for a message that didn't go (path: its record,
    /// TASK-1014): sent as they are, not uploaded again.
    property var uploaded: ({})
    // Teams free's compose box uploads a file as it is picked; when your
    // chat files already hold its name, the copy gets "name 1.ext" and the
    // yellow banner "Uploading a copy because a file with the same name is
    // shared in a Teams chat." offers Reshare older file instead, which
    // sends the older file in its place (teams.live.com, 2026-11-29,
    // TASK-0394). OST uploads at Send, so it asks OneDrive as the file is
    // picked: `fileConflicts` holds each such path's {copy, older}, the
    // banner shows for `conflictPath`, and `reshared` the paths whose
    // older file goes instead.
    property var fileConflicts: ({})
    property var reshared: ({})
    property string conflictPath: ""
    readonly property string conflictTag: "conv-conflict-" + Math.floor(Math.random() * 1e9) + ":"
    function checkFileConflicts(paths) {
        if (!root.personal) return
        for (const p of paths) Backends.files.driveAction(root.conflictTag + "personal_compose_conflict", "{}", JSON.stringify({ chat: root.chatId, path: p }))
    }
    // Conflicts closed with the banner's Close (their copies upload).
    property var keptCopies: ({})
    function reshareOlder() {
        const p = root.conflictPath, c = root.fileConflicts[p]
        if (!c) return
        const r = Object.assign({}, root.reshared); r[p] = c.older; root.reshared = r
        root.nextConflict()
    }
    function keepCopy() {
        const k = Object.assign({}, root.keptCopies); k[root.conflictPath] = true; root.keptCopies = k
        root.nextConflict()
    }
    /// The banner moves on to another picked file whose name is taken and
    /// that is still undecided (several files picked at once).
    function nextConflict() {
        root.conflictPath = root.pendingFiles.find(p => !!root.fileConflicts[p] && !root.reshared[p] && !root.keptCopies[p]) || ""
    }
    /// What each pending file's chip shows: the copy's name, or the older
    /// file's once reshared.
    readonly property var fileLabels: {
        const out = {}
        for (const p of pendingFiles) {
            if (root.reshared[p]) out[p] = root.reshared[p].name
            else if (root.fileConflicts[p]) out[p] = root.fileConflicts[p].copy
        }
        return out
    }
    onPendingFilesChanged: {
        const keep = (m) => { var o = {}; for (var k in m) if (pendingFiles.indexOf(k) >= 0) o[k] = m[k]; return o }
        if (Object.keys(fileConflicts).some(k => pendingFiles.indexOf(k) < 0)) fileConflicts = keep(fileConflicts)
        if (Object.keys(reshared).some(k => pendingFiles.indexOf(k) < 0)) reshared = keep(reshared)
        if (Object.keys(keptCopies).some(k => pendingFiles.indexOf(k) < 0)) keptCopies = keep(keptCopies)
        if (Object.keys(uploaded).some(k => pendingFiles.indexOf(k) < 0)) uploaded = ReturnedFiles.only(uploaded, pendingFiles)
        if (conflictPath && pendingFiles.indexOf(conflictPath) < 0) nextConflict()
    }
    function fileConflictForTest() { return { path: root.conflictPath, conflicts: root.fileConflicts, reshared: root.reshared, lines: root.fileLines() } }
    function reshareForTest() { root.reshareOlder() }
    function clearFiles() { pendingFiles = []; cloudAttach.clear(); dropLinked() }
    /// Files from the Attach popover or the cloud file picker into the
    /// compose box (Teams reads each for its card).
    function attachCloud(list) { cloudAttach.attach(list) }
    /// Files linked in this message so far (each becomes a card once).
    property var linkedFiles: []
    /// The linked file the access banner is about.
    property string accessKey: ""
    /// Teams' Attach popover over the Attach button.
    function openAttach(anchor, alignEnd) {
        cloudAttach.context = root.messages.filter(m => m.kind !== "call" && !m.deleted).slice(-3).reverse()
            .map(m => ({ id: m.id, text: m.text || "", sender: String(m.sender_mri || "").replace(/^8:orgid:/, ""), time: m.time }))
        cloudAttach.openMenu(anchor || compose, alignEnd)
    }
    CloudAttach {
        id: cloudAttach
        chatId: root.threadChannel || root.chatId
        channel: root.isChannel
        teamName: root.teamName
        teamId: root.teamId
        onUploadRequested: filePicker.open()
        onFailed: text => compose.showBanner(text, false, 3000)
        // (A linked card that failed or went is a link that can come again.)
        onPendingChanged: {
            if (!root.linkedFiles.length) return
            const keys = pending.map(c => c.key)
            const kept = root.linkedFiles.filter(u => keys.indexOf(u) >= 0)
            if (kept.length !== root.linkedFiles.length) root.linkedFiles = kept
        }
        // Teams' banner for a linked file the chat can't open (winpc,
        // 2026-12-09): gone after a while, Manage access opens the card's
        // Link settings.
        onAccessChecked: (key, noAccess, group) => {
            if (!noAccess || root.linkedFiles.indexOf(key) < 0) return
            root.accessKey = key
            compose.showBanner(group ? qsTr("One or more people in this chat and people who join the chat later will need your permission to access this file. Select the file to edit permissions.")
                                     : qsTr("The recipient can’t access this item"), false, 10000, false, qsTr("Manage access"))
        }
    }
    BotCardActions {
        id: botCards
        threadId: root.chatId; chatApi: Backends.chat; appApi: Backends.core
        onSend: text => root.send(text)
    }
    readonly property var cardOverrides: botCards.cardOverrides
    readonly property var cardFooters: botCards.cardFooters
    /// Teams' "Never translate German": the language joins "Never translate
    /// messages in these languages" (Settings ▸ General ▸ Translation).
    function neverTranslate(code) {
        if (!code) return
        const s = JSON.parse(Backends.settings.translationSettingsJson())
        if (s.known.indexOf(code) < 0) Backends.settings.setSetting("translationKnown", JSON.stringify(s.known.concat([code])))
    }
    function senderLabel(m) { return m.on_behalf_of ? m.on_behalf_of + " via " + (m.sender || "") : (m.sender || "") }
    function cardUpdated(id) { for (const k in root.cardOverrides) if (k.indexOf(id + ":") === 0) return true; return false }
    /// Run a card's action by its title, with the given inputs (tests).
    function cardActionForTest(id, index, title, inputs) {
        const m = root.messages.find(x => x.id === id)
        if (!m || !m.cards || !m.cards[index]) return "no card"
        const content = root.cardOverrides[id + ":" + index] || m.cards[index].content
        const a = (content.actions || []).find(x => x.title === title)
        if (!a) return "no action " + title
        botCards.cardAction(m, index, a, inputs)
        return "sent"
    }
    function cardStateForTest(id) {
        const out = {}
        for (const k in root.cardOverrides) if (k.indexOf(id + ":") === 0) out[k] = "override"
        for (const k in root.cardFooters) if (k.indexOf(id + ":") === 0) out[k + ":footer"] = root.cardFooters[k]
        return out
    }

    // A message's file card (FileCard): Teams' ··· menu (Open in Browser,
    // Download, Share, Copy link, Favorite / Unfavorite), Share this file,
    // Copy link's "Link copied" and the favorites toasts. The file is looked
    // up as a Files item when its menu opens (card_item: its SharePoint
    // address and whether it is a favorite).
    signal toastRequested(var data)
    /// Open a message's file in Teams' viewer (Main's FileViewer).
    signal openFileRequested(var file)
    property int thumbsRev: 0
    property var cardItems: ({})
    property var cardMenuFile: null
    property var cardPending: null
    readonly property string cardTag: "conv-card-" + Math.floor(Math.random() * 1e9) + ":"
    Connections {
        target: Backends.core
        function onThumbnailReady(url) { root.thumbsRev++ }
    }
    Connections {
        target: Backends.files
        function onDriveActionDone(op, result, error) {
            if (op === root.detailsSharedTag + "s" + root.detailsSharedReq + ":chat_shared") {
                if (error) { console.warn("chat details shared:", error); return }
                try { root.detailsShared = { chat: root.detailsSharedChat, items: JSON.parse(result) || [] } } catch (e) { }
                return
            }
            // A full OneDrive (Teams free): the compose box's banner.
            if (op === "personal-storage-full") {
                const v = JSON.parse(result || "{}")
                if (v.chat === root.chatId) compose.storageFull = true
                return
            }
            if (op.startsWith(root.conflictTag)) {
                const v = result ? JSON.parse(result) : {}
                if (error) console.warn("compose file conflict:", error)
                // (A file kept with its chat while another is open: its answer
                // is kept with it.)
                const away = v.older && v.chat !== root.chatId ? keptBoxes.boxes[v.chat] : null
                if (away && away.files.indexOf(v.path) >= 0) away.conflicts = Object.assign({}, away.conflicts, { [v.path]: { copy: v.copy, older: v.older } })
                if (!v.older || v.chat !== root.chatId || root.pendingFiles.indexOf(v.path) < 0) return
                const c = Object.assign({}, root.fileConflicts); c[v.path] = { copy: v.copy, older: v.older }; root.fileConflicts = c
                // (The newest conflict shows; the others follow it.)
                root.conflictPath = v.path
                return
            }
            if (!op.startsWith(root.cardTag)) return
            const kind = op.slice(root.cardTag.length)
            const v = result ? JSON.parse(result) : null
            if (kind === "card_item") {
                if (error || !v) {
                    if (root.cardPending) root.toastRequested({ text: qsTr("Something went wrong. Try again."), intent: "error" })
                    root.cardPending = null
                    return
                }
                const m = Object.assign({}, root.cardItems); m[v.url] = { item: v.item, favorite: v.favorite }; root.cardItems = m
                if (cardMenu.opened && root.cardMenuFile && root.cardMenuFile.object_url === v.url) cardMenu.items = root.cardMenuItems(root.cardMenuFile)
                const p = root.cardPending
                if (p && p.file.object_url === v.url) { root.cardPending = null; root.fileCardAct(p.file, p.label) }
            } else if (kind === "card_favorite") {
                if (error || !v) { root.toastRequested({ text: qsTr("Something went wrong. Try again."), intent: "error" }); return }
                const m = Object.assign({}, root.cardItems)
                if (m[v.url]) { m[v.url] = Object.assign({}, m[v.url], { favorite: v.on }); root.cardItems = m }
                const file = root.cardFileFor(v.url)
                root.toastRequested(v.on ? { text: qsTr("Added \"%1\" to OneDrive Favorites").arg(v.name), intent: "success" }
                    : { text: qsTr("Removed from OneDrive Favorites"), intent: "success", action: qsTr("Undo"),
                        onAction: () => { if (file) root.setCardFavorite(file, true) } })
            }
        }
    }
    function cardFileFor(url) {
        for (const m of root.messages) for (const f of (m.files || [])) if (f.object_url === url) return f
        return root.cardMenuFile && root.cardMenuFile.object_url === url ? root.cardMenuFile : null
    }
    function cardMenuItems(file) {
        // Teams free's menu: Open in Browser, Download, Copy link.
        if (root.personal)
            return [{ act: "Open in Browser", label: qsTr("Open in Browser"), icon: "globe-20" }, { act: "Download", label: qsTr("Download"), icon: "arrow-download-20" },
                    { act: "Copy link", label: qsTr("Copy link"), icon: "link-20" }]
        const known = root.cardItems[file.object_url]
        const fav = !!known && known.favorite
        return [{ act: "Open in Browser", label: qsTr("Open in Browser"), icon: "globe-20" }, { act: "Download", label: qsTr("Download"), icon: "arrow-download-20" },
                { act: "Share", label: qsTr("Share"), icon: "share-20" }, { act: "Copy link", label: qsTr("Copy link"), icon: "link-20" },
                fav ? { act: "Unfavorite", label: qsTr("Unfavorite"), icon: "star-20-filled" } : { act: "Favorite", label: qsTr("Favorite"), icon: "star-20" }]
    }
    function lookUpCard(file) {
        if (root.personal) return
        if (file.object_url) Backends.files.driveAction(root.cardTag + "card_item", "{}", JSON.stringify({ url: file.object_url }))
    }
    /// Teams' menu, its top-right under the ··· button.
    /// `gap`: room under the button (the viewer's menu sits 4 below it).
    function openFileCardMenu(file, anchor, gap) {
        root.cardMenuFile = file
        cardMenu.items = root.cardMenuItems(file)
        const p = anchor.mapToItem(root, anchor.width, anchor.height + (gap || 0))
        cardMenu.x = Math.max(0, p.x - cardMenu.implicitWidth)
        cardMenu.y = p.y + cardMenu.implicitHeight > root.height ? Math.max(0, p.y - anchor.height - cardMenu.implicitHeight) : p.y
        cardMenu.open()
        root.lookUpCard(file)
    }
    function setCardFavorite(file, on) {
        const known = root.cardItems[file.object_url]
        const site = file.site_url || (known && known.item ? known.item.sp_site : "")
        Backends.files.driveAction(root.cardTag + "card_favorite", "{}", JSON.stringify({ url: file.object_url, site: site, name: file.name, on: on }))
    }
    function fileCardAct(file, label) {
        if (label === "Open in Browser") { Backends.core.openExternal(file.share_url || file.object_url); return }
        if (label === "Download") { Backends.files.downloadFile(JSON.stringify(file)); return }
        if (label === "Favorite" || label === "Unfavorite") { root.setCardFavorite(file, label === "Favorite"); return }
        // Teams free copies the chat's link.
        if (label === "Copy link" && root.personal) { Backends.core.copyText(file.share_url || file.object_url); root.toastRequested({ text: qsTr("Link copied"), intent: "success" }); return }
        // Share and Copy link need the file's SharePoint address.
        const known = root.cardItems[file.object_url]
        if (!known) { root.cardPending = { file: file, label: label }; root.lookUpCard(file); return }
        const it = known.item
        if (label === "Share") needCardShare().openFor({ site: it.sp_site, list: it.sp_list, item: it.sp_item }, file.name, file.file_type, file.object_url)
        else if (label === "Copy link") cardActions.copyLinkNow(it)
    }
    MenuPopup {
        id: cardMenu
        minRowWidth: 172
        onPicked: i => { if (root.cardMenuFile) root.fileCardAct(root.cardMenuFile, items[i].act) }
    }
    // Made when first opened (TASK-0492).
    LazyObject {
        id: cardShareHolder
        parentItem: root
        component: Component {
            ShareFileDialog { id: cardShareSelf }
        }
    }
    readonly property var cardShare: cardShareHolder.item
    function needCardShare() { return cardShareHolder.get() }
    FileActions { id: cardActions; anchors.fill: parent; z: -1 }
    property var cardViewsForTest: Object.create(null)
    /// Personal chats' video cards by link (harness).
    property var videoCardsForTest: Object.create(null)
    function openFileCardMenuForTest(url) {
        const v = root.cardViewsForTest[url]
        if (v) root.openFileCardMenu(v.file, v.moreButtonForTest())
        return !!v
    }
    function fileCardForTest(url) {
        const v = root.cardViewsForTest[url]
        if (!v) return null
        const p = v.mapToItem(root, 0, 0)
        return { x: p.x, y: p.y, width: v.width, height: v.height, preview: v.hasPreview, location: v.file.location, name: v.file.name }
    }
    function hoverFileCardForTest(url, on) { const v = root.cardViewsForTest[url]; if (v) v.hoverForTest = on }
    function fileCardMenuForTest() { return { open: cardMenu.opened, items: cardMenu.items.map(i => i.label), x: cardMenu.x, y: cardMenu.y, width: cardMenu.width } }
    function fileCardActForTest(file, label) { root.fileCardAct(file, label) }
    function fileCardKnownForTest(url) { return root.cardItems[url] || null }
    function closeFileCardMenuForTest() { cardMenu.close() }
    function copyLinkStateForTest() { return cardActions.copyLinkStateForTest() }
    function closeCopyLinkForTest() { cardActions.closeCopyLinkForTest() }
    function cardActionsForTest() { return cardActions }
    function closeCardShareForTest() { if (cardShare) cardShare.close() }
    function attachMenuForTest() { return cloudAttach.attachMenuNow() }
    function cloudPickerForTest() { return cloudAttach.cloudPickerNow() }
    function cloudForTest() { return cloudAttach.stateForTest() }
    function cloudAttachForTest() { return cloudAttach }
    function addFiles(urls) {
        const paths = urls.map(u => decodeURIComponent(u.toString().replace(/^file:\/\//, "")))
        const added = paths.filter(p => pendingFiles.indexOf(p) < 0)
        pendingFiles = pendingFiles.concat(added)
        // A work account's files upload at once, as Teams' do (a personal
        // account's may be reshared instead: they go as it sends).
        if (!root.personal) for (const p of added) root.chats.startAttachUpload(root.filesChat || root.chatId, p)
        compose.storageFull = false
        root.checkFileConflicts(added)
    }
    /// The box as Send takes it (ComposeSend.go): its text, HTML,
    /// pictures, files, Loop component, link preview or app card, clip,
    /// quote, delivery option, schedule and post fields.
    function composeState() {
        const c = compose.videoClip
        return {
            popout: root.popout, chatId: root.chatId,
            hasFiles: root.hasFiles, fileLines: root.hasFiles ? root.fileLines() : "",
            text: root.plainText(), formatted: compose.formattedText(),
            media: compose.mediaInUse(), picturesLost: compose.picturesLost(), loop: !!compose.loop, loopJson: compose.loopForSend(),
            appCardFromApp: !!(compose.appCard && compose.appCard.fromApp),
            // (A files message carries no link preview or link card, and
            // the box shows none beside files; an app's own card is
            // refused at Send with files.)
            preview: root.hasFiles ? "" : compose.previewForSend(),
            appCard: root.hasFiles && !(compose.appCard && compose.appCard.fromApp) ? "" : compose.appCardForSend(),
            clip: c ? { id: c.id, url: c.url, duration: c.duration, width: c.width, height: c.height, path: c.path || "", thumb: c.thumb || "" } : null,
            quoting: root.quoting, importance: compose.importance, scheduleAt: compose.scheduleAt, postKept: root.postKept(),
            post: compose.post && !root.hasFiles ? compose.postFields() : root.threadsLayout ? JSON.stringify({ threads: true, subject: compose.formatting ? compose.subject : "" }) : ""
        }
    }
    ComposeSend {
        id: composeSend
        chats: Backends.chat
        onSendText: text => root.send(text)
    }
    function sendCompose() {
        if (root.threadRoot) {
            // A thread pane replies in its thread: in a Threads channel's
            // pane with its delivery option, Loop component, scheduled time
            // and clip, as Teams' (TASK-0420). (The box asks the backend's
            // check before it lets go, as below.)
            if (!compose.sendAsReply(root.threadChannel, root.threadRoot, root.hasFiles ? root.fileLines().split("\n") : [], compose.sendTo === "channel")) {
                // (Kept in the box: its options in its draft too, TASK-0978.)
                if (root.draftChat) { root.saveDraft(root.draftChat); composeSend.keepOptions(root.draftChat, root.composeState()) }
                return
            }
            root.clearFiles()
            root.dropInflightLinks()
            // Teams goes back to "thread only" after each reply.
            if (root.threadPane) compose.sendTo = "thread"
            root.quoting = null
            return
        }
        // A recorded clip goes once it is stored (Teams shows
        // "Processing..." until then).
        if (!root.popout && compose.videoClip && !compose.videoClip.id) return
        // Refused (the backend's check, asked before anything goes), the
        // box keeps it all, with why (0.6.2).
        const refused = composeSend.sendFrom({ current: root.composeState, sent: root.composeWent })
        if (!refused) return
        // Its quote, delivery option and schedule in its chat's draft too
        // (saved first), or the box says the schedule stays only while the
        // chat is open (TASK-0978).
        if (!root.popout && root.draftChat) root.saveDraft(root.draftChat)
        const lost = root.popout ? "" : composeSend.keepOptions(root.draftChat, root.composeState())
        compose.showBanner(lost ? refused + " " + lost : refused, false, lost ? 6000 : 3000, false)
    }
    /// The box's message went (`path`, ComposeSend.plan's): the box is
    /// emptied for the next. A clip's message carries no files, so the box
    /// keeps its attached files for the next message (as main kept them).
    function composeWent(path) {
        if (root.hasFiles && path !== "clip") root.clearFiles()
        // (The clip is the message's now.)
        if (!root.popout) compose.videoClip = null
        // The component is the message's now: Teams names its file.
        if (compose.loop) compose.loopSent()
        root.dropInflightLinks(); compose.clear()
        root.quoting = null
        compose.formatting = false
        // Its delivery option was this message's, in a chat's own window too
        // (it sends it since 0.6.4): the next goes as usual.
        compose.importance = ""
        if (root.popout) return
        // Teams' tracked action: a message sent in a threads channel's main
        // view (it ends the threads-layout banner).
        if (root.threadsLayout && !root.pane) Backends.core.recordEngagementAction("ThreadedChannelInteraction")
        compose.scheduleAt = 0
        compose.resetPost()
        root.posting = false
        root.composeSent()
    }
    /// The main compose box sent (the new chat form closes on it).
    signal composeSent()
    // Teams' pinned-message banner (pinned-message-banner, measured): over
    // the top of the list, 40 tall, NeutralBackground2 with shadow 8 and a
    // NeutralStroke3 bottom line. Pin icon (20) at 20.7, the sender (12),
    // the preview (12 semibold) 15 after it, the date (12 semibold) at the
    // right, then ··· (View in chat, Unpin for everyone). Clicking it goes
    // to the message.
    readonly property var pinnedBanner: Backends.chat.pinnedJson ? JSON.parse(Backends.chat.pinnedJson) : null
    function pinnedStamp(iso) {
        const d = new Date(iso), now = new Date()
        if (d.toDateString() === now.toDateString()) return root.th.time(d)
        return d.getFullYear() === now.getFullYear() ? root.th.dateNoYear(d) : root.th.date(d)
    }
    Item {
        id: pinBanner
        visible: !!root.pinnedBanner && list.visible
        z: 6
        x: 0; y: list.y; width: list.width; height: 40
        FluentSurface { anchors.fill: parent; depth: 8; radius: 0; color: root.th.quoteFill }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: root.th.quoteBorder }
        Item {
            x: 12; y: 4; width: parent.width - 12 - 2 - 32; height: 31.3
            FluentIcon { x: 8.7; y: 5.7; name: "pin-20"; size: 20; color: root.th.textStrong }
            Text { id: pinWho; x: 41.7; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: root.pinnedBanner ? root.pinnedBanner.sender : ""; font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.textStrong }
            Text {
                x: pinWho.x + pinWho.implicitWidth + 15; anchors.verticalCenter: parent.verticalCenter
                width: Math.max(0, pinWhen.x - x - 12); elide: Text.ElideRight
                textFormat: Text.PlainText
                text: root.pinnedBanner ? root.pinnedBanner.text : ""
                font.family: root.th.font; font.pixelSize: root.th.small; font.weight: Font.DemiBold; color: root.th.textStrong
            }
            Text {
                id: pinWhen
                anchors.right: parent.right; anchors.rightMargin: 8.6; anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.PlainText
                text: root.pinnedBanner ? root.pinnedStamp(root.pinnedBanner.time) : ""
                font.family: root.th.font; font.pixelSize: root.th.small; font.weight: Font.DemiBold; color: root.th.textStrong
            }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.showMessage(root.pinnedBanner.id) }
            Accessible.role: Accessible.Button
            Accessible.name: root.pinnedBanner ? qsTr("Pinned message banner. Message from %1 sent on %2, %3").arg(root.pinnedBanner.sender).arg(root.pinnedStamp(root.pinnedBanner.time)).arg(root.pinnedBanner.text) : ""
        }
        BarButton {
            id: pinMore
            x: parent.width - 32 - 2; y: 4; height: 31.3
            icon: "more-horizontal-20"; tip: qsTr("Pinned options")
            onClicked: { pinMenu.parent = pinMore; pinMenu.x = pinMore.width - pinMenu.implicitWidth; pinMenu.y = pinMore.height; pinMenu.open() }
        }
        MenuPopup {
            id: pinMenu
            margins: 8
            // With more than one pin: a divider, then See all, which opens
            // Pinned's own view in the details pane (Teams web 2026-12-09:
            // rows 34 apart, See all at 79; not in a side chat).
            items: [{ key: "view", label: qsTr("View in chat"), icon: "open-20" }, { key: "unpin", label: qsTr("Unpin for everyone"), icon: "pin-off-20" }]
                .concat(root.detailsPinned().length > 1 && !root.isChannel && !root.pane && !root.popout ? [{ separator: true }, { key: "all", label: qsTr("See all") }] : [])
            onPicked: i => {
                if (items[i].key === "view") root.showMessage(root.pinnedBanner.id)
                else if (items[i].key === "all") { root.detailsPaneOpen = true; root.pinnedSeeAll() }
                else Backends.chat.setMessagePinned(root.pinnedBanner.id, false)
            }
        }
    }
    // The menu for selected message text.
    MenuPopup {
        id: textMenu
        property var target: null
        // The body keeps its selection while the menu has the keyboard.
        function popup(anchor, px, py) { parent = anchor; x = px; y = py; if (target) target.persistentSelection = true; open() }
        onClosed: if (target) target.persistentSelection = false
        margins: 8
        items: [{ key: "copy", label: qsTr("Copy"), keys: "Ctrl+C" }, { key: "all", label: qsTr("Select all"), keys: "Ctrl+A" }]
        onPicked: i => { if (!target) return; if (items[i].key === "copy") target.copy(); else target.selectAll() }
    }
    FileDialog {
        id: filePicker
        title: qsTr("Upload from this device")
        fileMode: FileDialog.OpenFiles
        onAccepted: root.addFiles(selectedFiles)
    }

    // Teams' empty chat header (its "lobby-chat-new-chat" kind, measured
    // on winpc 2026-11-11): the chat-pencil illustration (about 120), then
    // the title 16/700 #242424 centred 50 under it, in the middle of the
    // message area while the chat has no messages.
    Column {
        visible: root.emptyTitle !== "" && root.messages.length === 0
        anchors.horizontalCenter: parent.horizontalCenter
        y: header.height + Math.max(16, (compose.y - header.height - height) / 2)
        width: parent.width - 32
        spacing: 50
        Image {
            anchors.horizontalCenter: parent.horizontalCenter
            width: 120; height: 120
            source: visible ? "../assets/illustrations/chat-pencil-l-standard.svg" : ""
            sourceSize: Qt.size(240, 240)
        }
        Text {
            width: parent.width
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: root.emptyTitle
            font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold
            lineHeight: 22; lineHeightMode: Text.FixedHeight
            color: root.th.text
            Accessible.role: Accessible.StaticText
            Accessible.name: text
        }
    }
    // A chat with someone on Teams free (Teams' ExternalChatBanner, measured
    // on testpc2 2026-11-27): under the header, its width, 40 tall, #F0F0F0
    // between 0.67 #E0E0E0 lines; "{name} is outside your org. Some Teams
    // features aren't available in this chat." 12 px 16 in, then "Learn
    // more" (brand); a 16 px Close 16 from the right. A group chat with such
    // people says "Some people in this group are outside your org. …".
    Rectangle {
        id: externalBanner
        readonly property string text: root.personal
            ? (root.isGroup ? qsTr("Some people in this chat are part of an organization. It's possible they have message-related policies that will apply to the chat.")
                : qsTr("%1 is part of an external organization. It's possible they have message-related policies that will apply to the chat.").arg(root.externalPerson.name || root.chatName))
            : root.isGroup
            ? qsTr("Some people in this group are outside your org. Some Teams features aren't available in this chat.", "messaging:k1ovrh47z")
            : qsTr("%1 is outside your org. Some Teams features aren't available in this chat.", "messaging:kdeds7kgh").arg(root.externalPerson.name || root.chatName)
        visible: root.externalChat && (!root.chatRequest || root.personal) && !root.pane && root.tab === "" && !root.dismissedExternalNotes["banner|" + root.chatId]
        anchors { top: header.bottom; left: parent.left; right: parent.right }
        // (Teams free's longer text wraps onto a second line.)
        height: visible ? Math.max(40, extText.implicitHeight + 16) : 0
        color: root.th.pick("#F0F0F0", "#2E2E2E", "#000000")
        Rectangle { width: parent.width; height: root.th.tableBorder; color: root.th.divider }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.th.tableBorder; color: root.th.divider }
        Text {
            id: extText
            x: 16; width: parent.width - 16 - 44; anchors.verticalCenter: parent.verticalCenter
            wrapMode: root.personal ? Text.Wrap : Text.NoWrap
            elide: root.personal ? Text.ElideNone : Text.ElideRight
            textFormat: Text.RichText
            text: root.th.linkCss(root.th.brandForeground1, true) + root.th.esc(externalBanner.text)
                + " <a href=\"https://go.microsoft.com/fwlink/?linkid=2167727\">" + qsTr("Learn more") + "</a>"
            font.family: root.th.font; font.pixelSize: 12
            color: root.th.text
            onLinkActivated: link => Backends.core.openExternal(link)
            HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
            Accessible.role: Accessible.StaticText
            Accessible.name: externalBanner.text
        }
        Rectangle {
            id: hcFillExt
            x: parent.width - 30.5; anchors.verticalCenter: parent.verticalCenter; width: 28; height: 28; radius: 4
            color: closeExtHover.hovered ? root.th.menuHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "dismiss-16"; size: 16; color: root.th.onFill(hcFillExt, root.th.textStrong) }
            HoverHandler { id: closeExtHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { const d = Object.assign({}, root.dismissedExternalNotes); d["banner|" + root.chatId] = true; root.dismissedExternalNotes = d } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Close notification")
        }
    }
    // A chat request: Teams' Block / Accept pane in place of the messages
    // and the compose box (ChatRequestView); "preview their messages."
    // shows the messages over its Block / Accept bar.
    property bool requestPreview: false
    property bool requestBusy: false
    ChatRequestView {
        id: requestView
        visible: root.chatRequest && root.tab === "" && !root.pane
        previewing: root.requestPreview
        busy: root.requestBusy
        personal: root.personal
        groupRequest: root.personal && root.isGroup
        // (Teams free: whoever asked, a Teams free person or a work user;
        // a group's request is from whoever added you.)
        person: root.personal ? (root.chatMembers.find(m => !m.me && root.chatEntry && root.chatEntry.inviter && m.mri === root.chatEntry.inviter)
                                 || (root.chatEntry && root.chatEntry.inviter ? { mri: root.chatEntry.inviter, name: root.chatEntry.inviterName || root.chatName, mail: "" } : null)
                                 || root.chatMembers.find(m => !m.me) || root.externalPerson)
            : root.externalPerson
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: root.requestPreview ? previewHeight : parent.height - header.height
        onPreview: root.requestPreview = true
        onAccept: { root.requestBusy = true; Backends.chat.answerChatRequest(root.chatId, requestView.person.mri || "", "accept") }
        onBlock: { root.requestBusy = true; Backends.chat.answerChatRequest(root.chatId, requestView.person.mri || "", "block") }
    }
    Connections {
        target: Backends.chat
        // (Recorded whichever chat is open by then.)
        function onChatRequestAnswered(chatId, action, ok) {
            if (chatId === root.chatId) root.requestBusy = false
            if (!ok) return
            const d = Object.assign({}, root.requestAnswered); d[chatId] = action; root.requestAnswered = d
            if (chatId === root.chatId) root.requestPreview = false
        }
    }
    // The peer's status bar (Teams' compose notification, 29.33 tall over
    // the compose box at its width): #E6E6E6 with a #E0E0E0 edge, radius
    // 4, 16 in; the text 12/17.14 #424242; a 28 x 28 "Close notification"
    // with the 16 px dismiss at the end.
    Rectangle {
        id: peerNoteBar
        visible: root.peerNoteShown
        x: compose.x; width: compose.width; height: 29.33
        y: compose.y - height
        radius: 4
        color: root.th.peerNoteFill
        border.color: root.th.divider; border.width: 0.67
        Text {
            x: 16.67; width: parent.width - 16.67 - 36; anchors.verticalCenter: parent.verticalCenter
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: root.peerNoteText
            font.family: root.th.font; font.pixelSize: 12
            color: root.th.textStrong
            Accessible.role: Accessible.StaticText
            Accessible.name: text
        }
        Rectangle {
            id: hcFill15
            x: parent.width - 28.67; y: 0.67; width: 28; height: 28; radius: 4
            color: closeNoteHover.hovered ? root.th.menuHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "dismiss-16"; size: 16; color: root.th.onFill(hcFill15, root.th.textStrong) }
            HoverHandler { id: closeNoteHover; cursorShape: Qt.PointingHandCursor }
            TapHandler {
                onTapped: {
                    const d = Object.assign({}, root.dismissedPeerNotes)
                    d[root.chatId + "|" + root.peerNoteText] = true
                    root.dismissedPeerNotes = d
                }
            }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Close notification")
        }
    }
    // The chat's compose (Teams' simplified compose; ComposeBox). It sits
    // 72 in on each side, 6 above the bottom, its hint row included.
    ForwardSelectBar {
        id: selectBar
        visible: root.selecting && root.tab === ""
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        count: root.selectedIds.length
        onCancelled: root.stopSelecting()
        onNext: root.forwardSelected()
    }
    ComposeBox {
        id: compose
        // (What Send sends from it, for the backend's check.)
        sendPlan: () => root.threadRoot ? compose.replyPlan() : composeSend.plan(root.composeState())
        // Link previews: Optional connected experiences on, your messaging
        // policy allowing them, and not in your notes to self (work Teams;
        // Teams free previews links there too: testpc2, 2026-11-29).
        previewsAllowed: root.previewsShown && (root.personal || root.chatId !== "48:notes")
        chatId: root.chatId
        // (Names a sent Loop component without a title.)
        chatTitle: root.chatTopic || root.chatName
        // Teams' "Saved draft": Discard or "Use this version".
        onConflictResolved: useIt => { if (root.draftChat) { root.saveDraft(root.draftChat); Backends.chat.resolveDraftConflict(root.draftChat, useIt) } }
        // The app card's settings button: Settings ▸ Privacy (Teams).
        onAppCardSettingsRequested: root.openPrivacySettings()
        onAppCardPermissionsRequested: id => root.openAppDetails(id)
        visible: root.chatName.length > 0 && !root.chatRequest && (!root.isChannel || ((root.posting || root.threadsLayout) && root.tab === "")) && ["Attendance", "Breakout Rooms", "Q&A", "Meeting Whiteboard", "Notes", "Recap", "Storyline", "Shared"].indexOf(root.tab) < 0 && !(root.tab === "Files" || root.personal && root.tab === "Photos") && !root.channelTabs.some(t => t.name === root.tab && !root.isChannel) && !root.readOnly && !root.selecting
        // New posts at the top: in the list's top card, scrolling with it.
        readonly property bool atTop: post && channelPosts.newestAtTop
        anchors { left: parent.left; right: parent.right }
        // One binding for its place (an anchor would win over y): at the
        // bottom, or in the list's top card.
        y: atTop ? channelPosts.y + channelPosts.composerY : parent.height - height - bottomGap
        readonly property real bottomGap: post ? 27.7 : 6
        // Room above it for 7.5rem of messages at least (Teams 26334's
        // messagePaneLayout min-height): the box scrolls inside past that
        // (TASK-0994).
        maxHeight: post ? Infinity : parent.height - bottomGap - (externalBanner.visible ? externalBanner.y + externalBanner.height : header.y + header.height) - 75
        // Teams' post composer (a new channel post) lines up with the post
        // cards, 27.7 above the bottom.
        post: root.postsLayout && !root.threadRoot && !root.pane
        readonly property real postGut: (root.width - Math.min(1100, root.width - 2 * (root.width > 480 ? 88 : 16))) / 2
        anchors.leftMargin: post ? postGut : root.pane ? root.paneComposeGut : root.composeGut
        anchors.rightMargin: post ? postGut : root.pane ? root.paneComposeGut : root.composeGut

        onCloseRequested: { compose.resetPost(); compose.clear(); root.posting = false }
        // Under 480 px Teams' compose is compact: its tools on their own row.
        // The meeting chat pane's always is (Teams 26304 at 540 wide, with
        // Loop components among its seven tools: winpc 2026-11-29).
        compact: (!root.pane && root.width < 480) || root.paneLoop
        // A meeting's chat pane: Teams' two-row box (TASK-0776).
        twoRow: root.paneLoop
        sendTo: root.threadPane ? "thread" : ""
        sendToInline: root.composeSendToInline
        threadSubject: root.threadsLayout
        tierWidth: root.width
        // Teams offers it in chats and channels and a Threads channel's
        // thread pane (TASK-0420), not in your own chat. Not in a chat's
        // own window yet: its sends take no schedule (one from the chat's
        // draft still shows there, to clear; Send refuses it).
        scheduleAllowed: !root.isSelf && !root.popout && (root.threadPane || (!root.threadRoot && !root.pane))
        placeholder: root.composeDisabled ? root.composeDisabledText : root.threadRoot ? qsTr("Reply in thread") : root.threadsLayout ? qsTr("Message in %1").arg(root.chatName) : qsTr("Type a message")
        // Teams' "Replying to external participants." over the box of a
        // chat with someone on Teams free (dismissible), and no files there.
        noteText: root.composeNote || (root.externalChat && !root.personal && !root.dismissedExternalNotes["compose|" + root.chatId] ? qsTr("Replying to external participants.", "compose:k8shwagz1") : "")
        noteDismissible: !root.composeNote && root.externalChat && !root.personal
        onNoteDismissed: { const d = Object.assign({}, root.dismissedExternalNotes); d["compose|" + root.chatId] = true; root.dismissedExternalNotes = d }
        filesAllowed: !root.externalChat || (root.personal && root.chatIsCreator)
        // ("Why are some features not available": no photos either way in a
        // chat the Teams free user started.)
        picturesAllowed: !root.externalChat || root.chatIsCreator
        textOnly: root.composeTextOnly
        noteMuted: root.composeNoteMuted
        enabled: !root.composeDisabled
        quote: root.quoting
        files: root.pendingFiles
        fileLabels: root.fileLabels
        fileConflict: root.conflictPath ? (root.fileConflicts[root.conflictPath] || null) : null
        onReshareRequested: root.reshareOlder()
        onFileConflictDismissed: root.keepCopy()
        onQuoteDismissed: root.quoting = null
        onFileRemoved: path => { root.chats.cancelAttachUpload(root.filesChat || root.chatId, path); root.pendingFiles = root.pendingFiles.filter(p => p !== path) }
        fileUploads: root.composeUploads
        onEmojiRequested: a => root.openEmojiFor(compose)
        onGifRequested: a => root.openGifsFor(compose)
        slashCommands: root.slashList
        slashChannel: root.isChannel || !!root.threadChannel
        slashMeeting: root.isMeetingChat
        onSlashCommand: name => root.runSlashCommand(name)
        cloudFiles: root.pendingCloud
        // Loop components from the chat's or channel's own box, a chat's
        // pop-out window and the in-meeting chat pane (Teams 26304: the
        // meeting pane's and a chat window's compose have Loop components,
        // winpc 2026-11-29).
        loopHost: root.threadPane || (!root.threadRoot && (!root.pane || root.paneLoop))
        onComposeAppCommand: (app, cmd, anchor) => root.runComposeCommand(app, cmd, anchor, compose)
        onGetMoreAppsRequested: root.getMoreApps()
        // A suggested app's Permissions: its details.
        onAppPermissionsRequested: id => root.openAppDetails(id)
        onCloudRemoved: key => {
            cloudAttach.remove(key)
            root.linkedFiles = root.linkedFiles.filter(u => u !== key)
            if (root.accessKey === key) { root.accessKey = ""; compose.bannerText = "" }
        }
        onCloudLinkRequested: key => cloudAttach.openLink(key)
        // A linked SharePoint / OneDrive file becomes a card, and the chat's
        // access is checked (Teams' "Manage access" banner, TASK-0639).
        // (Not in Teams free or where files are off: no card there.)
        onFileLinkFound: url => { if (!root.personal && compose.filesAllowed && root.linkedFiles.indexOf(url) < 0) { root.linkedFiles = root.linkedFiles.concat([url]); cloudAttach.attachLink(url, root.chatId) } }
        onBannerActionClicked: { if (root.accessKey) cloudAttach.openLink(root.accessKey); compose.bannerText = "" }
        onAttachRequested: a => root.openAttach(a)
        // Teams free's Attach media: the pictures go as files (OneDrive and
        // their media store previews).
        onMediaPicked: urls => root.addFiles(urls)
        onFilesDropped: urls => root.addFiles(urls)
        // Record video clip: in a chat's or channel's own compose box.
        canRecordClip: root.canRecordClips && !root.externalChat
        onRecordClipRequested: clips.recordFor(compose)
        onClipRemoved: {
            root.dropClip(compose)
            // (Nothing waits for it any more.)
            root.sendAfterClip = false
            firstClip.cancel()
        }
        onClipRetry: root.retryClip(compose)
        onSettingsRequested: root.openChatSettings()
        onTyped: root.typing()
        onSubmit: root.sendCompose()
        // Teams: not in channels; Urgent only in chats up to 20 people,
        // and not in a channel's thread (Standard and Important there).
        deliveryOptions: !root.isChannel
        urgentOffered: !root.threadChannel
        // Teams suggests only the members in a chat, a 1:1 too
        // (getChatMentionResults' searchUsersByConversation: "@ost" in a
        // 1:1 with OST Test 2 lists only them, winpc 2026-12-01,
        // TASK-0441), and a channel's people in a channel. (A personal
        // account's 1:1 still searches, as before.)
        mentionDirectory: root.personal && !root.isGroup && !root.isChannel
        // (Not in a channel's thread shown as a chat: Teams' channel @ has no
        // Everyone.)
        everyoneId: root.isGroup && !root.threadChannel ? root.chatId : ""
        // A chat's bots (TASK-0427): a group chat's, and a work account's
        // 1:1 (Teams' getChatMentionResults serves both; a 1:1 has the
        // Copilot app PreConsented, TASK-0441).
        mentionChat: !root.isChannel && !root.threadChannel && !root.isSelf
            && (root.isGroup || (!root.personal && root.chatId.endsWith("@unq.gbl.spaces"))) ? root.chatId : ""
        // A channel's people (its roster's), in the channel and its threads.
        mentionChannel: root.isChannel ? root.chatId : root.threadChannel
        // The channel and team @ offers, in the channel and in a threads
        // channel's thread shown as a chat (Teams lists the team, its
        // channels and tags there too, TASK-0416).
        readonly property var atTeam: {
            const id = mentionChannel
            if (!id) return null
            const teamsJson = Backends.chat.teamsJson
            return (teamsJson ? JSON.parse(teamsJson) : []).find(t => (t.channels || []).some(c => c.id === id)) || null
        }
        channelMention: {
            if (!mentionChannel) return null
            const c = atTeam ? atTeam.channels.find(c => c.id === mentionChannel) : null
            return { id: mentionChannel, name: root.isChannel || !c ? root.chatName : c.name }
        }
        // (Not in a channel's thread shown as a chat: it has no chat roster.)
        canAddPeople: root.isGroup && !root.isChannel && !root.threadChannel
        onAddPeopleRequested: root.openAddPeople()
        // Teams' chat provider (930187 `ao`) offers Add agent in a 1:1 too,
        // but not in your own chat, nor in a chat with a Teams free member
        // or people outside the org; and Share not with a Teams free or
        // SMS member (`co`). Its Copilot isn't offered in an external chat
        // either (TASK-0440, TASK-0441). (A personal account's picker is as before.)
        canAddAgent: root.isChannel || (root.personal ? root.isGroup : !root.isSelf && !root.externalChat && !root.teamsFreeMember)
        canShareContact: !root.teamsFreeMember
        externalChat: !root.personal && root.externalChat
        onAddAgentRequested: root.openAgentStore(root.chatId, root.isChannel)
        onBotSettingsRequested: (bot, thread) => root.openBotSettings(bot, thread)
        // A team is mentioned by its thread id, its General channel's.
        teamMention: {
            const t = atTeam
            const general = t ? (t.channels.find(c => c.general) || t.channels.find(c => c.name === "General") || t.channels[0]) : null
            return general ? { id: general.id, name: t.name, groupId: t.id } : null
        }
        tagMentions: {
            const tagsJson = Backends.chat.teamTagsJson
            const all = tagsJson ? JSON.parse(tagsJson) : {}
            return teamMention ? (all[teamMention.id] || []) : []
        }
        readonly property var roster: root.chatMembers
        // (Everyone counts the chat's members, the ones a meeting hides
        // from you too: Codex.)
        memberCount: Math.max(roster.length, roster.length ? (roster[0].chat_size || 0) : 0)
        meetingChat: root.isMeetingChat
        // (A channel's thread suggests the channel's people, mentionChannel: never
        // the members of whatever chat is selected.)
        blockedText: root.botQuiet && !!root.oneBot ? qsTr("You cannot send messages to this bot") : ""
        mentionables: root.threadChannel ? [] : roster.filter(m => !m.me).map(m => ({ mri: m.mri, name: m.name, mail: m.mail, external: !!m.external }))
        urgentAllowed: !root.isGroup || root.chatMembers.length <= 20
        onScheduleMeetingRequested: root.scheduleMeeting()
        onCancelled: { root.quoting = null; for (const p of root.pendingFiles) root.chats.cancelAttachUpload(root.filesChat || root.chatId, p); root.clearFiles(); compose.resetPost(); compose.importance = ""; compose.scheduleAt = 0; root.posting = false; root.postDraftText = ""; if (root.draftChat) root.chats.setDraft(root.draftChat, "") }
        Connections {
            target: compose.editor
            function onTextChanged() { draftSave.restart() }
        }
        // A Loop component put in or taken out (a box with one keeps no
        // draft).
        onLoopChanged: draftSave.restart()
        // Its quote, delivery option or schedule set or cleared: kept too
        // (TASK-0997).
        onImportanceChanged: draftSave.restart()
        onScheduleAtChanged: draftSave.restart()
        // A new post's fields (postFields: its subject, headline, banner,
        // reply setting and other channels) set or cleared: kept too, so a
        // quit before the next save of the text doesn't lose them
        // (TASK-1024).
        onSubjectChanged: draftSave.restart()
        onHeadlineChanged: draftSave.restart()
        onAnnouncementChanged: draftSave.restart()
        onBannerThemeChanged: draftSave.restart()
        onBannerImageChanged: draftSave.restart()
        onReplyPermissionChanged: draftSave.restart()
        onCrossPostChanged: draftSave.restart()
        onCrossChannelsChanged: draftSave.restart()
        onLoopLinkRequested: (fileRef, fileName, scope, edit) => cloudAttach.openLoopLink(compose, fileRef, fileName, scope, edit)
    }
    // A channel meeting's Attendance view, over the channel (Teams leaves
    // the header band empty above its toolbar).
    Loader {
        id: channelAttendanceLoader
        anchors.fill: parent
        z: 51
        active: !!root.channelAttendance && root.isChannel && !root.pane
        sourceComponent: Rectangle {
            color: root.th.surface
            AttendanceView {
                y: header.height; width: parent.width; height: parent.height - y
                thread: root.chatId; organizer: root.channelAttendance.organizer
                message: root.channelAttendance.message; initialCall: root.channelAttendance.call
            }
            Shortcut { sequence: "Escape"; onActivated: root.channelAttendance = null }
        }
    }
    // Teams' post view (an ended meeting's "See details"): the post's
    // thread over the channel, with Go to channel and Open in new window.
    function postViewForTest() { return postViewLoader.item }
    Loader {
        id: postViewLoader
        anchors.fill: parent
        z: 50
        active: root.postViewRoot !== "" && root.isChannel && !root.pane
        sourceComponent: PostThread {
            inPane: true
            channelId: root.chatId; rootId: root.postViewRoot
            teamId: root.teamId; teamName: root.teamName
            channelName: root.chatName; myName: root.myName
            onGoToChannel: root.postViewRoot = ""
            canOpenFiles: true
            onOpenFileRequested: f => root.openFileRequested(f)
            onPopOut: { const id = root.postViewRoot; root.postViewRoot = ""; root.openThreadWindow({ id: id, root_id: id }) }
            // Its reply box's Record video clip: this conversation's recorder.
            canRecordClip: root.canRecordClips
            onRecordClipRequested: box => clips.recordFor(box)
            onClipDropRequested: box => root.dropClip(box)
            onClipRetryRequested: box => root.retryClip(box)
            onAgentStoreRequested: id => root.openAgentStore(id, true)
            onOpenAttendance: (organizer, message, call) => root.channelAttendance = { organizer: organizer, message: message, call: call }
            onJoinMeeting: (url, title) => root.joinMeetingRequested(url, title)
            onOpenMeetingDetails: (url, start) => root.openMeetingPage(url, start)
        }
    }
    // Loading with nothing to show yet (a first visit, or a read waiting
    // out the chat service's hold): a spinner in the middle of the pane,
    // not an empty pane (TASK-1029). Only after 300 ms, so a quick load
    // doesn't flash it; gone at once when the load ends. "Nothing shown"
    // is what the pane draws: the list's rows in a chat or a Threads-layout
    // channel (after annotate's filters); in a Posts-layout channel, whose
    // list is hidden without rows, ChannelPosts draws its posts or, when a
    // kept message makes none (a member change), its welcome: either one
    // from the first message on.
    readonly property bool loadWaiting: root.chatOpen && root.tab === "" && root.loadBusy && (root.postsLayout ? root.messages.length === 0 : list.count === 0) && root.loadError.length === 0
    property bool loadSpinnerDue: false
    onLoadWaitingChanged: if (!loadWaiting) loadSpinnerDue = false
    Timer {
        interval: 300
        running: root.loadWaiting && !root.loadSpinnerDue
        onTriggered: root.loadSpinnerDue = true
    }
    BusyIndicator {
        objectName: "messagesLoading"
        anchors.centerIn: root.postsLayout ? channelPosts : list
        width: 32; height: 32
        running: root.loadWaiting && root.loadSpinnerDue
        visible: running
        Accessible.role: Accessible.Indicator
        Accessible.name: qsTr("Loading messages")
    }
    // Couldn't load: the cause, the automatic retry and Retry, over the
    // message list (a bar over a kept timeline, else in its middle).
    MessagesLoadError {
        th: root.th
        anchors { left: list.left; right: list.right; top: header.bottom; bottom: list.bottom }
        visible: root.chatOpen && root.tab === "" && root.loadError.length > 0
        error: root.loadError
        retryAt: root.loadRetryAt
        overMessages: list.count > 0
        onRetry: if (root.loadSource) root.loadSource.retryMessages()
    }
}
