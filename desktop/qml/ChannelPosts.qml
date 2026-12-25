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

// Teams desktop (1x): white post cards on #FAFAFA, with author, time, body,
// reactions, replies below a divider and an inline "Reply in thread" box.
// Latest activity sits at the bottom above the brand "Post in channel" button.
Item {
    id: root
    /// The window's theme (Main.qml's), read once here.
    readonly property Theme th: theme
    readonly property var chatApi: Backends.chat
    readonly property var appApi: Backends.core
    BotCardActions { id: botCards; threadId: root.channelId; chatApi: root.chatApi; appApi: root.appApi }
    /// The channel's messages, oldest first (each with root_id).
    property var messages: []
    property string myName: ""
    property bool busy: false
    // The Conversation: its hover-bar rules, menus, pickers and edit state.
    property var host: null
    /// Forward ▸ Multiple messages (Teams' enableForwardMultiselectChannelPane,
    /// seen on Teams desktop 26304 as OST Test 2, 2026-11-27): the
    /// Conversation's ForwardSelection. While picking, each card shows only
    /// its post (no reactions, replies or Reply in thread), the post's
    /// content 32 further in and the checkbox 13 in, centred on the card;
    /// a click on the card toggles it; Post in channel gives way to the
    /// selection bar. A meeting's post can't be picked ("This message
    /// can't be forwarded.").
    property var selection: null
    readonly property bool selecting: !!selection && selection.selecting
    signal reply(string rootId, string text)
    signal startPost()
    /// The post composer is open (Teams then hides Post in channel).
    property bool posting: false
    /// See new posts at top (Teams' enableChannelsV2 "false", measured on
    /// winpc 2026-11-09): newest activity first, under Teams' collapsed
    /// "Post in channel" card (post-compose-collapsed: 108 tall, radius 6,
    /// shadow 4, 15 under the header; posts 32 under it). The composer opens
    /// in the card's place; `composerHeight` is its height, `composerY`
    /// where it goes.
    property bool newestAtTop: false
    property real composerHeight: 0
    /// Your presence (the top card's avatar shows it).
    property string myPresence: ""
    readonly property real composerY: { list.contentY; return list.headerItem ? list.headerItem.mapToItem(root, 0, 15).y : 15 }
    signal startAnnouncement()
    // The order changed, or the composer opened at the top: show the start.
    onNewestAtTopChanged: Qt.callLater(() => newestAtTop ? list.positionViewAtBeginning() : list.positionViewAtEnd())
    onPostingChanged: if (posting && newestAtTop) Qt.callLater(list.positionViewAtBeginning)
    signal react(string messageId, string key, bool on)
    // Reply in thread (Teams 26304 on winpc, 2026-12-01, TASK-0417): each
    // post's "Reply in thread" opens Teams' simplified compose in its place
    // (ComposeBox: Format, Emoji, Attach, Write with Copilot, Actions and
    // apps, Send; the @ picker with the channel's people, team, channels
    // and tags; "Shift+Enter starts a new line." once typed in). Several
    // can be open at once, each keeping its draft. Esc in an empty one
    // closes it; in one with a draft it leaves the box (open) for the
    // post. A click on the page beside the posts closes an empty one that
    // has the focus. Discard (with the formatting bar) asks, then closes
    // it; sending closes it.
    /// The posts whose reply box is open (id: true).
    property var replyOpen: ({})
    /// Their boxes (id: ComposeBox), kept here so a draft outlasts its
    /// card, which the list makes again whenever the messages change.
    property var replyBoxes: Object.create(null)
    /// The post whose box last had the focus (it gets it back when its card
    /// is made again).
    property string replyFocus: ""
    /// The post whose reply box opened last (a bot's suggestion and the
    /// harness use it).
    property string replying: ""
    /// The channel the replies go to.
    readonly property string channelId: host ? host.chatId : root.chatApi.currentChatId
    /// Add agent to the channel (the @ picker's last row).
    signal agentStoreRequested(string channelId)
    /// A reply box's Actions and apps: an app's compose command (its card
    /// goes back into `box`), Get more apps, an app's details.
    signal composeAppCommand(var box, var app, var command, Item anchor)
    signal getMoreAppsRequested()
    signal appDetailsRequested(string appId)
    function openReply(id) {
        if (!id) return null
        let box = root.replyBoxes[id]
        if (!box) {
            box = replyBoxComponent.createObject(root, { postId: id, channel: root.channelId, channelTitle: root.channelName,
                teamId: root.host ? root.host.teamId : "", teamTitle: root.host ? root.host.teamName : root.teamName, visible: false })
            root.replyBoxes[id] = box
            const o = Object.assign({}, root.replyOpen); o[id] = true; root.replyOpen = o
            // Its post's kept draft (a reply that couldn't go), TASK-1014.
            DraftKeys.takeKept(root.chatApi, box, root.channelId + ";messageid=" + id)
        }
        root.replying = id
        root.replyFocus = id
        Qt.callLater(() => { if (root.replyBoxes[id] === box) box.focusEditor() })
        return box
    }
    function closeReply(id) {
        const box = root.replyBoxes[id]
        if (!box) return
        const o = Object.assign({}, root.replyOpen); delete o[id]; root.replyOpen = o
        delete root.replyBoxes[id]
        if (root.replying === id) root.replying = ""
        if (root.replyFocus === id) root.replyFocus = ""
        root.replyStateForTest = ""
        box.visible = false
        // (A sent Loop component's box stays in the window, hidden, until its
        // title is read and its file named after it: at most 5 s.)
        box.parent = box.loopSending ? root : null
        if (box.loopSending) box.loopSendingChanged.connect(() => { if (!box.loopSending) box.destroy() })
        else box.destroy()
    }
    /// A card shows its post's box (or lets go of it).
    function placeReplyBox(box, holder) {
        if (!box || box.parent === holder) return
        box.parent = holder
        box.visible = true
        if (root.replyFocus === box.postId) Qt.callLater(() => { if (box.parent === holder) box.focusEditor() })
    }
    /// The focused reply box in full view (Teams scrolls the posts as it
    /// opens or grows).
    function revealReply(id) {
        const box = root.replyBoxes[id]
        if (root.replyFocus !== id || !box || !box.parent || !box.visible) return
        // The box itself in view (not its whole post, which may be taller
        // than the list): its bottom, else its top when it doesn't fit.
        const top = box.mapToItem(list.contentItem, 0, 0).y - 8, bottom = top + box.height + 16
        let y = list.contentY
        if (bottom > y + list.height) y = bottom - list.height
        if (top < y) y = top
        const lowest = list.originY - list.topMargin, highest = list.originY + list.contentHeight + list.bottomMargin - list.height
        list.contentY = Math.max(lowest, Math.min(y, Math.max(lowest, highest)))
    }
    /// Nothing to send in the box (an app's card counts, as a draft does).
    function replyEmpty(box) { return box.empty && !(box.appCard && box.appCard.fromApp) }
    /// Esc in a reply box (its @ picker closed): an empty one closes, one
    /// with a draft stays open and the focus goes to the post's card.
    function escapeReply(id) {
        const box = root.replyBoxes[id]
        if (!box) return
        const empty = root.replyEmpty(box)
        root.leaveReply(id)
        if (empty) root.closeReply(id)
    }
    function leaveReply(id) {
        const i = root.posts.findIndex(p => p.id === id)
        const slot = i >= 0 ? list.itemAtIndex(i) : null
        root.replyFocus = ""
        if (slot) slot.focusCard(); else list.forceActiveFocus()
    }
    // (Which box has the focus: any other item taking it clears it; a
    // card being made again leaves none or the window's own item focused.)
    Connections {
        target: root.Window.window
        function onActiveFocusItemChanged() {
            const w = root.Window.window
            const it = w ? w.activeFocusItem : null
            if (!it || it === w.contentItem) return
            for (let p = it; p; p = p.parent) if (p.replyPostId) { root.replyFocus = p.replyPostId; return }
            root.replyFocus = ""
        }
    }
    function sendReplyFrom(box) {
        const id = box.postId
        const files = box.files.concat(box.cloudLines())
        // A scheduled reply leaves the box open (Teams, winpc 2026-12-01).
        const scheduled = box.scheduleAt > 0 && !files.length
        // Its link preview or app card, delivery option, Loop component,
        // scheduled time and clip go with it, as from the channel's own
        // box (TASK-0420). (A clip still being stored holds it.)
        if (!box.sendAsReply(box.channel, id, files)) return
        box.quote = null
        box.files = []
        box.attach.clear()
        if (scheduled) { box.focusEditor(); return }
        // (Teams then has the post's Reply in thread focused.)
        if (box.editor.activeFocus) root.leaveReply(id)
        root.closeReply(id)
    }
    /// Teams' Meet Now in a reply's + menu: a meeting in the post's thread
    /// (enableChannelMeetNowInPostReply; not while in a call).
    property bool meetNowAllowed: Backends.call.callState === ""
    signal meetNowInThread(string channelId, string channelName, string rootId)
    Component {
        id: replyBoxComponent
        ComposeBox {
            id: rbox
            // The post, its channel and team (kept: the box outlasts a
            // switch to another channel, as Teams keeps a reply's draft).
            property string postId: ""
            property string channel: ""
            property string channelTitle: ""
            property string teamId: ""
            property string teamTitle: ""
            readonly property string replyPostId: postId
            width: parent ? parent.width : 0
            placeholder: qsTr("Reply in thread")
            // Link previews as the channel's own box: Optional connected
            // experiences on and the messaging policy allowing them.
            previewsAllowed: {
                const st = Backends.settings.settingsJson ? JSON.parse(Backends.settings.settingsJson) : {}
                return (st.props || {}).controllerConnectedServicesEnabled !== "false" && !Backends.settings.urlPreviewsBlocked
            }
            chatId: channel
            chatTitle: channelTitle
            // Teams' reply compose (winpc 2026-12-01, TASK-0420): Loop
            // components, and the + menu's Schedule message, Set delivery
            // options (Standard and Important), Record video clip and
            // Meet Now.
            scheduleAllowed: true
            urgentOffered: false
            replyPopups: true
            // (Not yet in a legacy @thread.skype channel, as the header's.)
            meetNowInReply: root.meetNowAllowed && root.channelId.endsWith("@thread.tacv2")
            onMeetNowRequested: root.meetNowInThread(channel, channelTitle, postId)
            canRecordClip: root.host ? root.host.canRecordClip : false
            onRecordClipRequested: if (root.host) root.host.recordClipFor(rbox)
            onClipRemoved: if (root.host) root.host.dropClipFor(rbox)
            onClipRetry: if (root.host) root.host.retryClipFor(rbox)
            readonly property var attach: rattach
            // A Loop component's link settings (its description), as the
            // channel's own box.
            onLoopLinkRequested: (fileRef, fileName, scope, edit) => rattach.openLoopLink(rbox, fileRef, fileName, scope, edit)
            // The channel's people, the team, its channels and tags.
            mentionDirectory: false
            mentionChannel: channel
            channelMention: ({ id: channel, name: channelTitle })
            canAddAgent: true
            onAddAgentRequested: root.agentStoreRequested(channel)
            onBotSettingsRequested: (bot, thread) => { if (root.host) root.host.openBotSettings(bot, thread) }
            teamMention: {
                if (!teamId) return null
                const t = (Backends.chat.teamsJson ? JSON.parse(Backends.chat.teamsJson) : []).find(t => t.id === teamId)
                const general = t ? (t.channels.find(c => c.name === "General") || t.channels[0]) : null
                return general ? { id: general.id, name: teamTitle, groupId: teamId } : null
            }
            tagMentions: {
                const all = Backends.chat.teamTagsJson ? JSON.parse(Backends.chat.teamTagsJson) : {}
                return teamMention ? (all[teamMention.id] || []) : []
            }
            files: []
            onFileRemoved: path => files = files.filter(p => p !== path)
            cloudFiles: rattach.pending
            onCloudRemoved: key => rattach.remove(key)
            onCloudLinkRequested: key => rattach.openLink(key)
            function cloudLines() { return rattach.lines() }
            // Teams' Attach popover (suggestions from the post's thread,
            // Attach cloud files, Browse Teams and Channels, Upload from
            // this device).
            onAttachRequested: a => {
                const g = root.posts.find(p => p.id === postId)
                rattach.context = (g ? (g.post ? [g.post] : []).concat(g.replies) : []).filter(m => m.kind !== "call" && !m.deleted).slice(-3).reverse()
                    .map(m => ({ id: m.id, text: m.text || "", sender: String(m.sender_mri || "").replace(/^8:orgid:/, ""), time: m.time }))
                rattach.openMenu(a || rbox)
            }
            // Actions and apps: an app's command (its search panel or task
            // module, whose card comes back into this box), Get more apps,
            // a suggested app's Permissions, an app card's Permissions.
            onComposeAppCommand: (app, cmd, anchor) => root.composeAppCommand(rbox, app, cmd, anchor)
            onGetMoreAppsRequested: root.getMoreAppsRequested()
            onAppPermissionsRequested: id => root.appDetailsRequested(id)
            onAppCardPermissionsRequested: id => root.appDetailsRequested(id)
            // The fun picker's GIFs, stickers and pictures go into this box.
            readonly property bool acceptsMedia: true
            onEmojiRequested: a => { if (root.host) root.host.openEmojiFor(rbox) }
            onSettingsRequested: if (root.host) root.host.openChatSettings()
            onQuoteDismissed: quote = null
            onSubmit: root.sendReplyFrom(rbox)
            // Discard (with the formatting bar), once confirmed.
            onCancelled: root.closeReply(postId)
            Keys.onEscapePressed: root.escapeReply(postId)
            Connections {
                target: rbox.editor
                function onTextChanged() {
                    if (root.replying === rbox.postId)
                        root.replyStateForTest = JSON.stringify({ post: rbox.postId, text: rbox.plainText(), mention: rbox.editor.text.indexOf('href="mention') >= 0 })
                }
            }
            // The harness: types the text into the newest open box and sends it.
            Connections {
                target: root
                function onAskForTest(text) {
                    if (root.replying !== rbox.postId) return
                    rbox.insertText(root.escapeForTest(text))
                    rbox.trySubmit()
                }
            }
            CloudAttach {
                id: rattach
                chatId: rbox.channel
                channel: true
                teamName: rbox.teamTitle
                teamId: rbox.teamId
                onUploadRequested: { root.uploadFor = rbox; replyUpload.open() }
                onFailed: text => rbox.showBanner(text, false, 3000)
            }
        }
    }
    /// The box whose Upload from this device is open.
    property var uploadFor: null
    FileDialog {
        id: replyUpload
        title: qsTr("Upload from this device")
        fileMode: FileDialog.OpenFiles
        onAccepted: {
            const box = root.uploadFor
            if (!box) return
            const paths = selectedFiles.map(u => decodeURIComponent(u.toString().replace(/^file:\/\//, "")))
            box.files = box.files.concat(paths.filter(p => box.files.indexOf(p) < 0))
            box.focusEditor()
        }
    }
    /// A bot's Action.Compose for a post (Teams opens the post's reply with
    /// its mention: 763654 `eo`, showReplyCompose then setCopilotAtMention).
    function applySuggestion(postId, action) {
        const box = root.openReply(postId)
        if (!box) return
        if (action.quote) box.quote = { message_id: action.quote.id, sender_mri: action.quote.sender_mri || "", sender_name: action.quote.sender || "", preview: action.quote.quote_text || action.quote.text || "" }
        for (const m of (action.mentions || [])) box.insertMentionOf({ mri: m.mri, name: m.name, whole: true, appId: m.appId || "" })
        if (action.text) box.insertText(root.escapeForTest(action.text))
    }
    /// The harness: the newest open reply box's plain text and whether it
    /// holds a mention.
    property string replyStateForTest: ""
    signal clearReplies()
    /// A picture clicked: Teams' viewer on the message's pictures.
    signal openImage(var images, int index, var message)
    /// A post's or reply's file card was opened: Teams' file viewer (when
    /// `canOpenFiles`; else the browser opens it).
    signal openFileRequested(var file)
    property bool canOpenFiles: false
    /// The harness: types the text into the newest open reply box and sends it.
    signal askForTest(string text)
    onClearReplies: { for (const id of Object.keys(root.replyBoxes)) root.closeReply(id); replyStateForTest = "" }
    /// The harness: a post's reply box, opened.
    function openReplyForTest(id) { return root.openReply(id) }
    /// The post card at row `i` (the list's delegate), for the QML tests.
    function postSlotForTest(i) { return list.itemAtIndex(i) }
    function replyBoxForTest(id) { return root.replyBoxes[id] || null }
    /// The harness: a post's reply row as drawn, in the card's terms.
    function replyGeometryForTest(id) {
        const i = root.posts.findIndex(p => p.id === id)
        const slot = i >= 0 ? list.itemAtIndex(i) : null
        return slot ? slot.replyGeometry() : null
    }
    /// The harness: a click on the page beside the posts.
    function gutterTapForTest() { root.gutterTapped() }
    function gutterTapped() {
        const box = root.replyFocus ? root.replyBoxes[root.replyFocus] : null
        if (box && root.replyEmpty(box) && box.editor.activeFocus) root.closeReply(box.postId)
    }
    function toEnd() { list.positionViewAtEnd() }
    /// Bring a post into view (Find in channel, Go to channel from a post
    /// view); whether it's loaded. The list then stays at it while more
    /// posts load, until it is scrolled by hand.
    property string heldPost: ""
    function showPost(id) {
        const i = (root.posts || []).findIndex(p => p.id === id)
        if (i >= 0) { heldPost = id; list.positionViewAtIndex(i, ListView.Center); Qt.callLater(placeHeld) }
        return i >= 0
    }
    function placeHeld() {
        const i = heldPost ? (root.posts || []).findIndex(p => p.id === heldPost) : -1
        if (i >= 0) list.positionViewAtIndex(i, ListView.Center)
        return i >= 0
    }
    /// The terms Find marks in a message.
    property var findMark: ({ id: "", terms: [] })
    function markFor(id) { return id && findMark && findMark.id === id ? findMark.terms : [] }
    function headerHeightForTest() { return list.headerItem ? list.headerItem.height : -1 }
    /// For the test harness: reply to the newest post.
    function replyToNewestForTest(text) {
        if (root.posts.length === 0) return false
        root.reply(root.posts[root.posts.length - 1].id, text)
        return true
    }
    // A second's tick for live meetings' times.
    property int clock: 0
    Timer { running: root.visible && root.posts.some(p => p.post && p.post.kind === "call"); interval: 1000; repeat: true; onTriggered: root.clock++ }
    /// Time since a meeting started, as Teams shows it: mm:ss, h:mm:ss.
    function elapsedText(iso) {
        if (!iso) return ""
        const s = Math.max(0, Math.floor((Date.now() - new Date(iso).getTime()) / 1000))
        const h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60, sec = s % 60
        const two = n => (n < 10 ? "0" : "") + n
        return (h > 0 ? h + ":" + two(m) : two(m)) + ":" + two(sec)
    }
    /// A post's "Open N replies from …": its conversation in the post view.
    signal openReplies(string rootId)
    /// A post's replies read to `newestId` (its rcmetadata `ch`).
    signal repliesRead(string rootId, string newestId)
    // Teams' PostReplyL2CHUpdater (118491 529057, seen on winpc
    // 2026-11-29): a post shown in the channel with replies you haven't
    // read marks them read when none of them is hidden — every one is in
    // the three shown, or the newest hidden one is read already — unless
    // Mark as unread's bookmark is set. It runs as a post comes into view,
    // so replies that keep arriving while you look make the line bold once
    // more than three are new, as in Teams.
    property var repliesMarked: ({})
    // Posts that have come into view since the view was last shown, kept
    // here because the list's delegates are made again whenever messages
    // change (a post already in view isn't "coming into view" again).
    property var postsInView: Object.create(null)
    function forgetPostsInView() { root.postsInView = ({}); root.pendingMarks = ({}); root.leftView = ({}) }
    // Each post that came into view is looked at a second later.
    property var pendingMarks: Object.create(null)
    function cameIntoView(id) {
        if (root.postsInView[id]) return
        root.postsInView[id] = true
        root.pendingMarks[id] = true
        if (!markTimer.running) markTimer.start()
    }
    // A card that left the screen (not one made again by a messages
    // change, which is still on it) comes into view anew when it's back.
    function postOnScreen(id) {
        const i = root.posts.findIndex(p => p.id === id)
        const item = i >= 0 ? list.itemAtIndex(i) : null
        return !!item && item.y + item.height > list.contentY && item.y < list.contentY + list.height
    }
    property var leftView: Object.create(null)
    function wentOutOfView(id) { if (root.postsInView[id]) { root.leftView[id] = true; if (!leftTimer.running) leftTimer.start() } }
    Timer {
        id: leftTimer; interval: 500
        onTriggered: {
            for (const id of Object.keys(root.leftView)) if (!root.postOnScreen(id)) { delete root.postsInView[id]; delete root.pendingMarks[id] }
            root.leftView = ({})
        }
    }
    Timer {
        id: markTimer; interval: 1000
        onTriggered: {
            const ids = Object.keys(root.pendingMarks)
            root.pendingMarks = ({})
            // (Only if it is still on the screen: one scrolled away in the
            // meantime is looked at when it comes back.)
            for (const id of ids) {
                if (!root.postOnScreen(id)) { delete root.postsInView[id]; continue }
                root.markShownReplies(root.posts.find(p => p.id === id), true)
            }
        }
    }
    onVisibleChanged: forgetPostsInView()
    onChannelReadToChanged: forgetPostsInView()
    Connections { target: Application; function onStateChanged() { if (Application.state !== Qt.ApplicationActive) root.forgetPostsInView() } }
    function markShownReplies(g, inView) {
        const n = g.replies.length
        if (!inView || !root.visible || !n || !g.post || root.channelReadTo <= 0 || Application.state !== Qt.ApplicationActive) return
        if ((Number(g.post.thread_bookmark) || 0) > 0) return
        const shown = g.replies.slice(Math.max(0, n - 3))
        if (!shown.some(r => !r.mine && (Number(r.id) || 0) > root.channelReadTo)) return
        const readTo = Number(g.post.thread_read_to) || 0
        const hidden = n > 3 ? Number(g.replies[n - 4].id) || 0 : 0
        const due = readTo ? shown.some(r => (Number(r.id) || 0) > readTo) && !(hidden > readTo) : !hidden
        const newest = g.replies[n - 1].id
        if (!due || !/^[0-9]+$/.test(String(newest)) || root.repliesMarked[g.id] === newest) return
        const m = Object.assign({}, root.repliesMarked); m[g.id] = newest; root.repliesMarked = m
        root.repliesRead(g.id, newest)
    }
    // Teams' replies line (733522 `Fs`, channels:response_summary_{1..3}_
    // users_mf; seen on Teams web 2026-11-27): every reply counted, the
    // repliers newest first (each once, you as "you"), up to three named
    // and the rest counted; Teams says "replies" even for one. The names
    // are the reply chain summary's (CSA `rcLiteSummary`, read with
    // enableRCLiteSync: recentSendersWithMessageIds by newest message,
    // sendersWithMessageCount for the others), which drop a sender whose
    // replies were all deleted; deleted replies still count.
    function repliesSummary(replies) {
        const seen = [], names = []
        for (let i = replies.length - 1; i >= 0; i--) {
            const r = replies[i], k = r.sender_mri || r.sender || ""
            if (!k || r.deleted || seen.indexOf(k) >= 0) continue
            seen.push(k)
            if (names.length < 3) names.push(r.mine ? qsTr("you") : r.sender || qsTr("Unknown"))
        }
        const n = replies.length, others = seen.length - names.length
        if (!names.length) return ""
        if (names.length === 1) return others === 0 ? qsTr("Open %1 replies from %2").arg(n).arg(names[0])
            : others === 1 ? qsTr("Open %1 replies from %2, and 1 other").arg(n).arg(names[0])
            : qsTr("Open %1 replies from %2, and %3 others").arg(n).arg(names[0]).arg(others)
        if (names.length === 2) return others === 0 ? qsTr("Open %1 replies from %2 and %3").arg(n).arg(names[0]).arg(names[1])
            : others === 1 ? qsTr("Open %1 replies from %2, %3, and 1 other").arg(n).arg(names[0]).arg(names[1])
            : qsTr("Open %1 replies from %2, %3, and %4 others").arg(n).arg(names[0]).arg(names[1]).arg(others)
        return others === 0 ? qsTr("Open %1 replies from %2, %3 and %4").arg(n).arg(names[0]).arg(names[1]).arg(names[2])
            : others === 1 ? qsTr("Open %1 replies from %2, %3, %4, and 1 other").arg(n).arg(names[0]).arg(names[1]).arg(names[2])
            : qsTr("Open %1 replies from %2, %3, %4, and %5 others").arg(n).arg(names[0]).arg(names[1]).arg(names[2]).arg(others)
    }
    /// Where you've read the channel to (its consumption horizon's arrival
    /// time; Teams' L1 horizon), for the replies line's unread state.
    property real channelReadTo: 0
    // Teams' unread replies (763654 `$p`, used by 733522's response
    // summary): the newest reply the line hides (its
    // mostRecentOverflowMessage, the one before the three shown) is unread
    // when it came after the Mark as unread bookmark set on the post; else,
    // unless the post's read state has expired (older than 180 days and
    // never read), when someone else sent it after you read the channel
    // and after you read the post's replies (its rcmetadata `ch`).
    function repliesUnread(g) {
        const n = g.replies.length
        if (n <= 3) return false
        const hidden = g.replies[n - 4]
        const t = Number(hidden.id) || 0
        const post = g.post || {}
        const bookmark = Number(post.thread_bookmark) || 0
        if (bookmark > 0 && t) return t > bookmark
        const readTo = Number(post.thread_read_to) || 0
        const halfYear = 180 * 24 * 3600 * 1000
        if (!readTo && (Number(g.id) || 0) + halfYear < Date.now()) return false
        return !!(root.channelReadTo > 0 && t > root.channelReadTo && (!readTo || t > readTo) && !hidden.mine)
    }
    /// Long posts and replies opened with "see more" (by message id).
    property var seeMoreOpen: ({})
    readonly property SeeMoreRules seeMore: SeeMoreRules {}
    /// "see more" / "see less": Teams keeps the link where it is on the
    /// screen (its scroll compensation), so the list moves by the change.
    function toggleSeeMore(id, link) {
        const before = link.mapToItem(list.contentItem, 0, 0).y
        const o = Object.assign({}, root.seeMoreOpen)
        if (o[id]) delete o[id]; else o[id] = true
        root.seeMoreOpen = o
        list.forceLayout()
        const after = link.mapToItem(list.contentItem, 0, 0).y
        list.contentY = list.contentY + after - before
        list.returnToBounds()
    }
    /// The text heights seen (the harness's report; not bound to).
    property var seeMoreFull: Object.create(null)
    /// The harness: what the posts list cuts ({id, reply, limit, full, cut,
    /// open} for each post and reply shown).
    function seeMoreStateForTest() {
        const out = []
        const item = (m, reply) => {
            var limit = seeMore.postLimit(m, reply), full = root.seeMoreFull[m.id] || 0
            out.push({ id: m.id, reply: reply, text: String(m.text || "").slice(0, 40), limit: limit, full: full, cut: limit > 0 && full > limit, open: root.seeMoreOpen[m.id] === true })
        }
        for (const g of root.posts) {
            if (g.post) item(g.post, false)
            for (const r of g.replies) item(r, true)
        }
        return out
    }
    /// The harness: each post with pictures, its cut and picture places.
    function imagesForTest() {
        const out = []
        for (let i = 0; i < list.count; i++) {
            const it = list.itemAtIndex(i)
            if (!it) continue
            const find = (o, depth) => {
                if (!o || depth > 12) return
                if (o.picRanges !== undefined && o.message && (o.message.images || []).length) out.push({ id: o.message.id, ranges: o.picRanges, height: o.height, sizes: (o.message.images || []).map(x => [x.width, x.height]) })
                for (var c of o.children || []) find(c, depth + 1)
            }
            find(it, 0)
        }
        return out
    }
    function seeMoreShowByIdForTest(id) {
        const i = root.posts.findIndex(g => g.id === id || g.replies.some(r => r.id === id))
        if (i >= 0) list.positionViewAtIndex(i, ListView.Center)
        return i >= 0
    }
    function seeMoreToggleByIdForTest(id) {
        if (!seeMoreShowByIdForTest(id)) return false
        const o = Object.assign({}, root.seeMoreOpen)
        if (o[id]) delete o[id]; else o[id] = true
        root.seeMoreOpen = o
        Qt.callLater(() => seeMoreShowByIdForTest(id))
        return true
    }
    /// A narrow window (Teams' channel and thread windows, measured on
    /// winpc 2026-11-09): cards 30 in from each side, names over times
    /// (the post's time 20 under its name, a reply's 17.1 under).
    property bool compact: false
    /// Those windows at 720 wide or more (winpc 2026-12-01, TASK-0423):
    /// the main window's layout (names and times on one line), the card
    /// at most 910 (Teams' 91rem) and centred in the window less its 2 px
    /// edge, Post in channel 88 into a footer of at most 1056.
    property bool windowed: false
    readonly property real footerX: windowed && !compact ? Math.max(0, (width - 2 - 1056) / 2) : 0

    /// The channel's name (a Meet now's post reads `Meeting in "<name>"`).
    property string channelName: ""
    /// Who is in the live channel meeting (watched by the Conversation).
    property var liveRoster: []
    /// The channel's members ({mri, name}): call events carry no name, so
    /// a meeting's post shows its author's member name, as Teams does.
    property var members: []
    // Test hook: "See details" on the newest ended meeting's post.
    function seeDetailsForTest() {
        const p = root.posts.filter(g => g.post && g.post.kind === "call" && g.events.length && ![g.post].concat(g.events).some(e => e.call_state === "started" && e.call_active)).pop()
        if (!p) return ""
        root.seeDetails(p.id)
        return p.id
    }
    // Test hook (--channel-rows-test): a post's replies line as shown (""
    // when all its replies show), its replies, and the list scrolled to it.
    function repliesForTest(rootId) {
        const i = root.posts.findIndex(g => g.id === rootId)
        if (i < 0) return null
        list.positionViewAtIndex(i, ListView.Beginning)
        const g = root.posts[i]
        return { line: g.replies.length > 3 ? root.repliesSummary(g.replies) : "", bold: root.repliesUnread(g), channelReadTo: root.channelReadTo, post: g.post, replies: g.replies }
    }
    // Test hook (--undo-mention-test, TASK-0418): the Undo buttons shown
    // are under this item, in cards named "postCard".
    function undoRootForTest() { return list.contentItem }
    // Test hook: Join the newest live meeting's post.
    function joinLiveForTest() {
        const p = root.posts.filter(g => g.post && g.post.kind === "call" && [g.post].concat(g.events).some(e => e.call_state === "started" && e.call_active)).pop()
        if (!p) return false
        root.joinMeeting(p.post.meeting_join_url, p.post.meeting_title || qsTr("Meeting in \"%1\"").arg(root.channelName))
        return true
    }
    readonly property var peopleNames: { const j = root.appApi.peopleNamesJson; return j ? JSON.parse(j) : ({}) }
    function senderOf(m) {
        if (!m) return ""
        if (m.sender) return m.sender
        const p = root.members.find(x => (x.mri || "").toLowerCase() === String(m.sender_mri || "").toLowerCase())
        return p ? p.name : (root.peopleNames[m.sender_mri] || "")
    }
    // Posts and replies show author presence, Reply in thread shows yours (winpc 2026-11-29/30).
    // Request once; the backend polls every minute.
    readonly property var presences: {
        const out = {}
        try { const m = JSON.parse(root.chatApi.peoplePresenceJson || "{}"); for (const k in m) out[k.toLowerCase()] = m[k] } catch (e) {}
        return out
    }
    function presenceOf(mri) {
        const m = String(mri || "").toLowerCase()
        return m.indexOf("8:orgid:") === 0 ? (root.presences[m] || "") : ""
    }
    // The posts' rows, kept by id and changed in place (keyed_rows.js, as
    // Conversation's rows, TASK-0457): a new reply, a reaction or the
    // scheduled list read again leaves the other posts' cards as they are,
    // so a post or reply being edited keeps what was typed in it
    // (TASK-0918).
    ListModel { id: postModel }
    readonly property var postStore: new Map()
    readonly property var postRows: ({})
    function syncPosts() { KeyedRows.sync(postModel, root.postStore, root.postRows, root.posts, String(root.channelId)) }
    Component.onCompleted: syncPosts()
    // Meeting posts name their author only by MRI: resolve those names.
    onPostsChanged: {
        root.syncPosts()
        const want = root.posts.filter(g => g.post && g.post.kind === "call" && !g.post.sender && g.post.sender_mri && !root.peopleNames[g.post.sender_mri]).map(g => g.post.sender_mri)
        if (want.length) root.appApi.resolveNames(JSON.stringify(Array.from(new Set(want))))
        const people = {}
        for (const g of root.posts)
            for (const m of [g.post].concat(g.replies))
                if (m && !m.sender_app && String(m.sender_mri || "").toLowerCase().indexOf("8:orgid:") === 0 && !(String(m.sender_mri).toLowerCase() in root.presences)) people[m.sender_mri] = true
        const ask = Object.keys(people)
        if (ask.length) root.chatApi.loadPresences(JSON.stringify(ask))
    }
    /// Join a channel meeting (Teams opens its pre-join screen).
    signal joinMeeting(string url, string title)
    /// "See details" under an ended meeting's post: its thread.
    signal seeDetails(string rootId)
    /// A scheduled meeting's calendar card: its details (the join link and
    /// its start).
    signal openMeetingDetails(string url, string start)
    // Teams' channel meetings (measured on winpc 2026-11-10): the meeting's
    // callStarted event is the post; a rejoin's start, posted as a root
    // linked to it (linked_root), and the thread's call events fold into
    // it instead of showing as replies.
    /// Control messages Teams shows no post for in a posts channel.
    readonly property var notPosts: ["ModalityUpdate", "AgentAdded", "AddMember", "SelfJoined", "DeleteMember", "MemberJoined", "MemberLeft"]
    /// Your scheduled replies in this channel (chatBackend.scheduledJson's whose
    /// conversation is a post's thread).
    property var scheduledReplies: []
    readonly property var posts: {
        const byRoot = {}, order = []
        for (const m of root.messages) {
            // A layout change and a Channel Agent's add aren't posts: Teams
            // shows no row for either in a posts channel (seen on winpc
            // 2026-11-22, "OST TEST 206 agent H"). Nor are people joining
            // or leaving the team: the org-wide team's General, whose only
            // messages are the service adding OST Test 2 and 3, shows its
            // empty-channel welcome in Teams (winpc 2026-11-29); Teams
            // draws member changes in the channel's info pane instead.
            if (m.event && root.notPosts.indexOf(m.event.kind) >= 0) continue
            const r = m.kind === "call" && m.linked_root ? m.linked_root : (m.root_id || m.id)
            const meetingPost = m.kind === "call" && m.id === r && !!m.meeting_join_url
            if (m.kind === "call" && !meetingPost && !byRoot[r]) continue
            if (!byRoot[r]) { byRoot[r] = { id: r, post: null, replies: [], events: [], last: 0 }; order.push(r) }
            const g = byRoot[r]
            if (m.kind === "call") { if (meetingPost) g.post = m; else g.events.push(m) }
            else if (m.id === r) g.post = m; else g.replies.push(m)
            g.last = Math.max(g.last, parseInt(m.id) || 0)
        }
        // Your scheduled replies wait at the end of their threads ("Sending
        // on …", Teams on winpc 2026-12-01, TASK-0420).
        for (const s of root.scheduledReplies) {
            const r = String(s.conversation).split(";messageid=")[1] || ""
            const g = byRoot[r]
            if (!g) continue
            g.replies.push(Object.assign({}, s.message, { id: "scheduled:" + s.id, draft_id: s.id, scheduled_at: s.send_at_ms, mine: true, kind: "message", reactions: [], root_id: r }))
        }
        // Replies whose post is older than the loaded page still show,
        // under a placeholder header.
        const out = order.map(r => byRoot[r])
        out.sort((a, b) => root.newestAtTop ? b.last - a.last : a.last - b.last)
        return out
    }

    Rectangle { anchors.fill: parent; color: root.th.channelPage }

    ListView {
        id: list
        // Post in channel is hidden at the top or while composing; then the
        // list goes down to the bottom.
        anchors { top: parent.top; left: parent.left; right: parent.right; bottom: root.newestAtTop || root.posting || root.selecting ? parent.bottom : postButton.top; bottomMargin: root.newestAtTop || root.posting || root.selecting ? 0 : 16 }
        clip: true
        spacing: 12
        // Newest activity at the bottom: posts sit at the top while they
        // fit, and the list opens scrolled to the end once they don't. At
        // the top: the list opens at its start.
        model: postModel
        onCountChanged: Qt.callLater(() => root.placeHeld() || (root.newestAtTop ? positionViewAtBeginning() : positionViewAtEnd()))
        onMovementStarted: root.heldPost = ""
        topMargin: root.newestAtTop ? 0 : 8; bottomMargin: 8
        header: root.newestAtTop && !root.selecting ? topCard : null
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        readonly property real cardW: root.compact ? width - 62 : root.windowed ? Math.min(910, width - 178) : Math.min(1100, width - 2 * (width > 480 ? 88 : 16))
        readonly property real cardX: root.compact ? 30 : (width - (root.windowed ? 2 : 0) - cardW) / 2
        // A click on the page beside the posts (not on a card): Teams closes
        // the focused reply box there when it's empty (TASK-0417).
        TapHandler {
            enabled: root.replyFocus !== ""
            onTapped: point => {
                const slot = list.itemAt(point.position.x + list.contentX, point.position.y + list.contentY)
                if (!slot || !slot.onCard(point.position.x + list.contentX - slot.x)) root.gutterTapped()
            }
        }
        delegate: Item {
            id: slot
            required property string rowKey
            required property int rowRev
            // Its post and replies, read again when they change (rowRev).
            readonly property var modelData: { rowRev; return root.postStore.get(rowKey) || ({}) }
            width: list.width; height: card.height
            function onCard(px) { return px >= card.x && px <= card.x + card.width }
            // Esc in a reply box with a draft: the post's card has the focus.
            function focusCard() { card.forceActiveFocus() }
            /// The harness: the reply row, its box and your picture, in the
            /// card's terms.
            function replyGeometry() {
                const r = replyRow.mapToItem(card, 0, 0), b = replyRow.box
                const g = it => { var p = it.mapToItem(card, 0, 0); return [p.x, p.y, it.width, it.height] }
                return { card: [card.x, card.width, card.height], row: [r.y, replyRow.height], open: card.open,
                    box: b ? g(b) : null, boxHeight: b ? b.boxHeight : 0, avatar: g(replyAvatar), formatting: b ? b.formatting : false }
            }
        Rectangle {
            id: card
            objectName: "postCard"
            readonly property var modelData: slot.modelData
            readonly property var post: modelData.post
            readonly property var replies: modelData.replies
            readonly property bool open: !!root.replyOpen[modelData.id]
            // Teams shows the newest three replies under the post.
            readonly property var shown: replies.length <= 3 ? replies : replies.slice(replies.length - 3)
            // ... kept by id, changed in place, as the posts are (TASK-0918).
            ListModel { id: shownModel }
            readonly property var shownStore: new Map()
            readonly property var shownRows: ({})
            function syncShown() { KeyedRows.sync(shownModel, card.shownStore, card.shownRows, card.shown, String(card.modelData.id || "")) }
            onShownChanged: syncShown()
            // (When it comes into view — shown in the active window's posts
            // view, about a second after it appears, or when the view or the
            // window is shown again — not as each reply arrives: on winpc, 2026-11-29,
            // Teams wrote `ch` once, for the first reply of a burst, and
            // the line went bold when more than three had come.)
            readonly property bool inView: root.visible && Application.state === Qt.ApplicationActive
                && slot.y + slot.height > list.contentY && slot.y < list.contentY + list.height
            onInViewChanged: if (inView) root.cameIntoView(modelData.id); else root.wentOutOfView(modelData.id)
            Component.onCompleted: { syncShown(); if (inView) root.cameIntoView(modelData.id) }
            // A channel meeting's post: live while a start (its own or a
            // rejoin's) has no end; then its subject says "ended".
            readonly property bool meeting: !!post && post.kind === "call"
            readonly property var liveStart: !meeting ? null : [post].concat(modelData.events).filter(e => e.call_state === "started" && e.call_active).pop() || null
            readonly property bool live: !!liveStart
            readonly property string meetingTitle: !meeting ? "" : (post.meeting_title || qsTr("Meeting in \"%1\"").arg(root.channelName))
            readonly property string subjectText: meeting ? meetingTitle + (live ? "" : " ended") : (post && post.subject ? post.subject : "")
            // A deleted post keeps its picture, name and time; Teams' tombstone
            // takes its subject, text and reactions (message-tombstone, winpc
            // 2026-12-01): the 20 px trash can 18 in and 76 down (#616161),
            // the italic "This message has been deleted." 58 in beside it, in
            // a 44 row under the header; the post ends 108 down.
            readonly property bool tomb: !!post && post.deleted === true && !meeting
            // Picking messages: the post's content moves 32 in.
            readonly property real sx: root.selecting ? 32 : 0
            x: list.cardX
            width: list.cardW
            height: col.height
            radius: 4
            color: root.th.surface
            border.color: root.th.cardEdge
            Column {
                id: col
                width: parent.width
                // The post
                Item {
                    id: postTop
                    width: parent.width
                    height: !card.post ? 44 : postEdit.active ? (postEdit.item ? (postEdit.item as Item).height : 0) + 8 : card.tomb ? postBody.y + postBody.height + 12 : root.selecting ? postBody.y + postBody.height + 20 : postBody.y + postBody.height + postActions.extra + 51
                    readonly property var mark: postEdit.active ? null : root.highlight(card.post)
                    // Teams' indicator bar: 4 x 32 at (4, 16), rounded 2.
                    Rectangle {
                        visible: !!parent.mark && !root.selecting
                        x: 4; y: 16; width: 4; height: 32; radius: 2
                        color: parent.mark ? parent.mark.color : "transparent"
                    }
                    // Its badge: a 24 px circle centred on the card's right
                    // edge, 20 down, with a white 16 px icon (shadow 2/4).
                    Item {
                        id: nubbin
                        visible: !!parent.mark && parent.mark.icon !== "" && !root.selecting
                        x: card.width - 12; y: 20; z: 6
                        width: 24; height: 24
                        FluentSurface { anchors.fill: parent; depth: 4; radius: 12; color: postTop.mark ? postTop.mark.color : "transparent" }
                        FluentIcon { x: 4; y: 4.5; size: 16; name: postTop.mark ? postTop.mark.icon : ""; color: "white" }
                        HoverHandler {}
                        Accessible.role: Accessible.StaticText
                        Accessible.name: postTop.mark ? postTop.mark.tip : ""
                    }
                    Avatar {
                        id: av
                        visible: !!card.post && !postEdit.active
                        x: 18 + card.sx; y: 16; size: 32
                        name: card.post ? root.senderOf(card.post) : ""
                        photoId: card.post ? card.post.sender_mri + (card.post.sender_app ? "#" + card.post.sender_app : "") : ""
                        presence: card.post && !card.post.sender_app ? root.presenceOf(card.post.sender_mri) : ""
                        opensProfile: true
                    }
                    Text {
                        visible: !postEdit.active
                        x: (card.post ? 60 : 18) + card.sx; y: !card.post ? 14 : root.compact ? 13.4 : 22
                        textFormat: Text.PlainText
                        text: card.post ? root.senderOf(card.post) : qsTr("Earlier post")
                        font.family: root.th.font; font.pixelSize: root.th.base
                        lineHeight: root.compact ? 20 : 1; lineHeightMode: root.compact ? Text.FixedHeight : Text.ProportionalHeight
                        color: card.post ? root.th.text : root.th.textSecondary
                        HoverHandler { enabled: !!card.post && (card.post.sender_mri || "").indexOf("8:orgid:") === 0; cursorShape: Qt.PointingHandCursor }
                        TapHandler { enabled: !!card.post && (card.post.sender_mri || "").indexOf("8:orgid:") === 0; onTapped: Backends.core.requestProfile(card.post.sender_mri, card.post.sender || "", "") }
                        Row {
                            visible: !!card.post
                            x: root.compact ? 0 : parent.implicitWidth + 10
                            y: root.compact ? 20 : 2
                            spacing: root.compact ? 8 : 10
                            // Teams' "AI agent" tag (an AI bot's post).
                            Rectangle {
                                visible: !!card.post && !!card.post.ai_agent
                                width: postAgentTag.implicitWidth + 5.34; height: 17.3; radius: 4; y: -0.65
                                color: "transparent"
                                border.width: 0.67; border.color: root.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF")
                                Text { id: postAgentTag; anchors.centerIn: parent; text: qsTr("AI agent", "messaging:k6gdrts20"); font.family: root.th.font; font.pixelSize: 10; color: root.th.textSecondary }
                                HoverHandler { id: postAgentHover }
                                ToolTip.visible: postAgentHover.hovered; ToolTip.delay: 500
                                ToolTip.text: qsTr("AI-generated content may be incorrect", "messaging:kd2tqw453")
                            }
                            Text {
                                textFormat: Text.PlainText
                                text: card.post ? root.conversationStamp(card.post.time) : ""
                                font.family: root.th.font; font.pixelSize: root.th.small
                                color: root.th.textSecondary
                            }
                            Text {
                                visible: !!card.post && card.post.edited === true
                                text: qsTr("Edited")
                                font.family: root.th.font; font.pixelSize: root.th.small
                                color: root.th.textSecondary
                            }
                            // Saved by you and your reminder (Teams' channel
                            // status-bar, 395276 `v`: after Edited, the
                            // Berry 16 px bookmark and alarm; seen on Teams
                            // desktop 26304, 2026-11-27).
                            MessageStatusIcons { y: -1; message: card.post || ({}) }
                        }
                    }
                    // Teams' post header: an announcement's banner (680 wide at
                    // a 716 card, 244 tall, radius 4, its headline 32/40
                    // semibold centred, 12 under it) and the subject line
                    // (18/25.7 semibold, 16 under it).
                    Column {
                        id: postHead
                        visible: !!card.post && !postEdit.active && !card.tomb
                        x: 18 + card.sx; y: 64; width: card.width - 36 - card.sx
                        readonly property var ann: card.post ? card.post.announcement || null : null
                        // A picture banner: the card's width less 32, Teams'
                        // fixed ratio (684 x 190.08 at a 716 card, whatever
                        // the picture's size; it is cropped to fill), 16 above
                        // the text.
                        Item {
                            id: bannerSlot
                            visible: !!postHead.ann
                            readonly property bool pic: !!postHead.ann && !!postHead.ann.image_url
                            readonly property real picW: parent.width + 4
                            readonly property real picH: picW * 190.08 / 684
                            width: parent.width; height: !visible ? 0 : pic ? picH + 16 : 244 + 12
                            Rectangle {
                                id: bannerBox
                                x: bannerSlot.pic ? -2 : 0
                                width: bannerSlot.pic ? bannerSlot.picW : parent.width
                                height: bannerSlot.pic ? bannerSlot.picH : 244
                                radius: bannerSlot.pic ? 0 : 4
                                readonly property var colors: bannerSlot.pic ? ["transparent", "#FFFFFF"] : root.th.banner(postHead.ann ? postHead.ann.color_theme : "0")
                                color: colors[0]
                                clip: true
                                Image {
                                    visible: !!postHead.ann && !!postHead.ann.image_local
                                    anchors.fill: parent
                                    source: postHead.ann ? postHead.ann.image_local || "" : ""
                                    fillMode: Image.PreserveAspectCrop
                                    asynchronous: true
                                }
                                Text {
                                    anchors.centerIn: parent
                                    width: parent.width - 36 - 20
                                    horizontalAlignment: Text.AlignHCenter
                                    wrapMode: Text.Wrap
                                    textFormat: Text.PlainText
                                    text: postHead.ann ? postHead.ann.title : ""
                                    font.family: root.th.font; font.pixelSize: 32; font.weight: Font.DemiBold
                                    lineHeight: 40; lineHeightMode: Text.FixedHeight
                                    color: root.th.onFill(bannerBox, bannerBox.colors[1])
                                    Accessible.role: Accessible.Heading
                                }
                            }
                        }
                        Text {
                            visible: !!card.post && !!card.subjectText
                            width: parent.width; wrapMode: Text.Wrap
                            bottomPadding: 16
                            textFormat: Text.RichText
                            text: card.subjectText ? root.th.markText(card.subjectText, root.markFor(card.post.id)) : ""
                            font.family: root.th.font; font.pixelSize: 18; font.weight: Font.DemiBold
                            lineHeight: 25.7; lineHeightMode: Text.FixedHeight
                            color: root.th.text
                            Accessible.role: Accessible.Heading
                        }
                        // A channel meeting's calendar card (Teams' pre-state
                        // banner in the post's header: 2 left of the text,
                        // 4 wider, 12 above it).
                        Item {
                            readonly property var sm: card.post ? card.post.scheduled_meeting || null : null
                            visible: !!sm && !root.selecting
                            width: parent.width; height: visible ? meetingCard.height + 12 : 0
                            ScheduledMeetingCard {
                                id: meetingCard
                                x: -2; width: parent.width + 4; height: implicitHeight
                                meeting: parent.sm
                                organizer: !!parent.sm && !!parent.sm.organizer_id && (Backends.core.userMri || "").toLowerCase().indexOf(parent.sm.organizer_id.toLowerCase()) >= 0
                                onJoin: root.joinMeeting(parent.sm.join_url, parent.sm.title)
                                onOpenDetails: root.openMeetingDetails(parent.sm.join_url, parent.sm.start)
                            }
                        }
                    }
                    // The text, cut with "see more" when it's long (Teams:
                    // 200 px for a post; SeeMoreRules). The cut text expands
                    // on a click too.
                    Item {
                        id: postBody
                        // The text, its pictures and an agent's command cards.
                        readonly property real contentH: postText.height + (postCards.shown ? postCards.height : 0)
                        readonly property real limit: card.post && !card.meeting ? root.seeMore.cutAt(card.post, false, postText.picRanges) : 0
                        readonly property bool cut: limit > 0 && contentH > limit
                        readonly property bool open: !!card.post && root.seeMoreOpen[card.post.id] === true
                        readonly property real full: contentH
                        onFullChanged: if (card.post) root.seeMoreFull[card.post.id] = full
                        visible: postText.visible
                        x: (card.tomb ? 58 : 18) + card.sx; y: card.tomb ? 76 : 64 + postHead.height; width: card.width - 18 - x - (postUndo.visible ? postUndo.reserve : 0)
                        // (The files follow the text, outside "see more".)
                        height: (card.meeting ? 0 : !cut ? contentH : (open ? contentH : limit) + 20) + postFiles.height
                        Item {
                            width: parent.width
                            height: postBody.cut && !postBody.open ? postBody.limit : postBody.contentH
                            clip: postBody.cut && !postBody.open
                            PostBody {
                                id: postText
                                actions: botCards; postId: card.modelData.id
                                visible: !!card.post && !postEdit.active && !card.meeting
                                width: parent.width
                                message: card.post
                                mark: root.markFor(card.post ? card.post.id : "")
                                onOpenImage: (list, i) => root.openImage(list, i, card.post)
                            }
                            OdslCards {
                                id: postCards
                                visible: shown && !!card.post && !card.post.mine && !card.post.deleted
                                y: postText.height
                                width: parent.width
                                message: card.post || ({})
                                host: root.host
                            }
                            TapHandler { enabled: postBody.cut && !postBody.open; onTapped: root.toggleSeeMore(card.post.id, postLink) }
                        }
                        SeeMoreLink {
                            id: postLink
                            visible: postBody.cut
                            y: parent.height - postFiles.height - 20
                            expanded: postBody.open
                            onToggled: root.toggleSeeMore(card.post.id, postLink)
                        }
                        // Its files (Teams' file-attachment-grid).
                        PostFiles {
                            id: postFiles
                            y: parent.height - height
                            width: parent.width
                            files: card.post && !card.meeting ? card.post.files || [] : []
                            canOpenInViewer: root.canOpenFiles
                            onOpenFileRequested: f => root.openFileRequested(f)
                        }
                    }
                    // A bot's suggested actions ("@agent") and its like /
                    // dislike (SuggestedActionsRow): measured on winpc
                    // 2026-11-22 in a posts channel, 16 in and 8 under the
                    // text, the reactions 16 under the 31.3 row.
                    // An agent's ODSL statements (its reasoning), 8 under the
                    // actions (OdslBlock).
                    OdslBlock {
                        id: postOdsl
                        readonly property real extra: visible ? height + 8 : 0
                        visible: !!card.post && !postEdit.active && !card.post.mine && !card.post.deleted && shown && !root.selecting
                        x: 18; y: postBody.y + postBody.height + (postActions.visible ? Math.max(31.3, postActions.height) + 8 : 0) + 8
                        width: card.width - 36
                        message: card.post || ({})
                        rules: root.seeMore
                    }
                    SuggestedActionsRow {
                        id: postActions
                        readonly property real extra: (visible ? Math.max(31.3, height) + 8 : 0) + postOdsl.extra
                        visible: !!card.post && !postEdit.active && !card.post.mine && !card.post.deleted && shown && !root.selecting
                        x: 16; y: postBody.y + postBody.height + 8
                        message: card.post || ({})
                        host: root.host
                        maxWidth: card.width - 36
                    }
                    FluentIcon {
                        visible: card.tomb && !postEdit.active
                        x: 18 + card.sx; y: 76; size: 20; name: "delete-20"; color: root.th.textSecondary
                    }
                    // Your post deleted here: Undo after the tombstone (TASK-0418).
                    UndoDeleteButton {
                        id: postUndo
                        room: card.width - 18 - postBody.x
                        visible: card.tomb && !postEdit.active && !root.selecting && card.post.undoable === true
                        tombX: postBody.x; y: postBody.y
                        messageId: card.post ? card.post.id : ""
                    }
                    // Teams' reaction summary, 17 under the body; posts show the
                    // add button even with no reactions.
                    ReactionSummary {
                        visible: !!card.post && !postEdit.active && !root.selecting && !card.tomb
                        x: 18; y: postBody.y + postBody.height + postActions.extra + 17
                        host: root.host
                        messageId: card.post ? card.post.id : ""
                        reactions: card.post ? (card.post.reactions || []) : []
                    }
                    // Edit in place.
                    Loader {
                        id: postEdit
                        active: !!card.post && !!root.host && root.host.editingId === card.post.id
                        x: 0; y: 0; width: card.width
                        // (A post: Teams' post composer.)
                        sourceComponent: card.post && card.post.kind !== "call" ? postEditComponent : editComponent
                        onLoaded: item.message = card.post
                    }
                    // Teams' hover bar, inside the card 10 from its end and 11
                    // down (channel-message-action-menu, measured).
                    HoverHandler { id: postHover }
                    HoverBar {
                        id: postBar
                        visible: !!card.post && !!root.host && !card.post.deleted && !postEdit.active && !root.selecting
                            && (postHover.hovered || postBar.hovered || root.host.menuOpenFor(card.post.id, "post"))
                        host: root.host
                        message: card.post || ({})
                        context: "post"
                        acts: card.post && card.post.mine
                            ? [{ key: "edit", icon: "edit-20", tip: qsTr("Edit") }]
                            : [{ key: "reply", icon: "quote-reply-20", tip: qsTr("Reply with quote") }]
                        x: HoverPlace.barX(0, card.width - 10, width, card.width); y: 11; z: 5
                    }
                    TapHandler {
                        acceptedButtons: Qt.RightButton
                        // (No menu on a tombstone, as Teams.)
                        enabled: !!card.post && !!root.host && !root.selecting && !card.tomb
                        onTapped: point => root.host.openMessageMenu(card.post, card, true, point.position.x, point.position.y, "post")
                    }
                }
                // A live channel meeting's banner (channel-ongoing-meeting-
                // banner): the card's width, 70 tall, #333357, radius 4, 2
                // under the reactions; a 32 px #5B5FC7 tile with the video
                // glyph 20 in, the title (14/600) 10 after it, then from the
                // right: Join (96 x 32), the people in it (28 px, 18 apart)
                // 15 before it, the time since it started 15 before them.
                Item {
                    visible: card.live && !root.selecting
                    width: card.width; height: visible ? 68 : 0
                    Rectangle {
                        y: -6; width: parent.width; height: 70; radius: 4
                        color: root.th.hc("#333357", "#000000")
                        Rectangle {
                            id: hcFill1
                            x: 20; y: 19; width: 32; height: 32; radius: 4
                            color: root.th.hc("#5B5FC7", "#FFFFFF")
                            FluentIcon { anchors.centerIn: parent; name: "video-20-filled"; size: 20; color: root.th.onFill(hcFill1, "white") }
                        }
                        Text {
                            x: 62; anchors.verticalCenter: parent.verticalCenter
                            width: Math.max(0, elapsed.x - 15 - x); elide: Text.ElideRight
                            textFormat: Text.PlainText
                            text: card.meetingTitle
                            font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                            color: "white"
                        }
                        Text {
                            id: elapsed
                            x: people.x - 15 - width; anchors.verticalCenter: parent.verticalCenter
                            textFormat: Text.PlainText
                            text: { root.clock; return card.liveStart ? root.elapsedText(card.liveStart.call_started_at) : "" }
                            font.family: root.th.font; font.pixelSize: 14
                            color: "white"
                            Accessible.role: Accessible.StaticText
                            Accessible.name: qsTr("Meeting duration %1").arg(text)
                        }
                        Row {
                            id: people
                            readonly property var shownPeople: root.liveRoster.slice(0, 5)
                            x: joinButton.x - 15 - width; anchors.verticalCenter: parent.verticalCenter
                            width: shownPeople.length ? (shownPeople.length - 1) * 18 + 28 : 0
                            spacing: -10
                            Repeater {
                                model: people.shownPeople
                                Avatar { required property var modelData; size: 28; name: modelData.name || "?"; photoId: modelData.id }
                            }
                        }
                        Rectangle {
                            id: joinButton
                            readonly property bool can: Backends.call.callState === ""
                            x: parent.width - 20 - width; anchors.verticalCenter: parent.verticalCenter
                            width: 96; height: 32; radius: 4
                            color: !can ? root.th.bgDisabled : jh.hovered ? root.th.brandHover : root.th.hc("#5B5FC7", "#FFFFFF")
                            Text { anchors.centerIn: parent; text: qsTr("Join"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(joinButton, joinButton.can ? "white" : root.th.disabled) }
                            HoverHandler { id: jh; enabled: joinButton.can; cursorShape: Qt.PointingHandCursor }
                            TapHandler { enabled: joinButton.can; onTapped: root.joinMeeting(card.post.meeting_join_url, card.meetingTitle) }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Join %1").arg(card.meetingTitle)
                        }
                    }
                }
                // An ended meeting's "See details" (response-summary-button,
                // 12 px brand, 18 in and 12 down in a 40.7 row): its thread.
                Item {
                    visible: card.meeting && !card.live && card.modelData.events.length > 0 && card.replies.length === 0 && !root.selecting
                    width: card.width; height: visible ? 40.7 : 0
                    Rectangle { width: parent.width; height: root.th.tableBorder; color: root.th.quoteBorder }
                    Text {
                        x: 21.7; y: 12.7
                        text: qsTr("See details")
                        font.family: root.th.font; font.pixelSize: 12
                        color: root.th.brand
                        HoverHandler { cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.seeDetails(card.modelData.id) }
                        Accessible.role: Accessible.Button
                        Accessible.name: text
                    }
                }
                // More replies than shown: Teams' response summary (a 41 px
                // row, the 12/16 brand text 18 in and 12 down; measured on
                // Teams web 2026-11-27), which opens the post's conversation.
                // (When every reply was deleted the summary names nobody and
                // Teams' line has no text (733522 `Fs`: no names, no line),
                // so no row shows.)
                Item {
                    id: summaryRow
                    objectName: "repliesSummary"
                    visible: card.replies.length > card.shown.length && !root.selecting && root.repliesSummary(card.replies) !== ""
                    width: parent.width; height: visible ? 41 : 0
                    Rectangle { width: parent.width; height: 1; color: root.th.dividerSoft }
                    // What the replies it hides hold (733522 `Qs`, TASK-0616):
                    // a mention of you or the channel, or an important one,
                    // draws Teams' compact indicator bar (4 x 20, 4 in,
                    // DarkOrangeForeground3 / RedForeground3) and its badge on
                    // the card's edge; a file, the 20 px Attach icon
                    // (NeutralForeground3, 12 from the right, "Has
                    // attachments").
                    readonly property var hidden: visible ? card.replies.slice(0, card.replies.length - card.shown.length).filter(r => !r.deleted) : []
                    readonly property bool hasMention: hidden.some(r => r.mention_kind === "me" || r.mention_kind === "channel")
                    readonly property bool hasImportance: hidden.some(r => r.importance === "high" || r.importance === "urgent")
                    readonly property bool hasFiles: hidden.some(r => (r.files || []).length > 0)
                    readonly property var mentioner: hidden.find(r => r.mention_kind === "me") || null
                    readonly property var mark: hasMention ? (mentioner ? { color: root.th.mentionMe, icon: "badge-mention-16", tip: qsTr("%1 mentioned you.").arg(mentioner.sender || "") } : { color: root.th.mentionMe, icon: "badge-channel-16", tip: qsTr("Channel message") })
                        : hasImportance ? { color: root.th.danger, icon: "badge-important-16", tip: qsTr("Important badge") } : null
                    Rectangle {
                        visible: !!parent.mark
                        x: 4; y: (parent.height - 20) / 2; width: 4; height: 20; radius: 2
                        color: parent.mark ? parent.mark.color : "transparent"
                    }
                    Item {
                        id: summaryNubbin
                        visible: !!parent.mark
                        x: card.width - 12; y: (parent.height - 24) / 2; z: 6
                        width: 24; height: 24
                        FluentSurface { anchors.fill: parent; depth: 4; radius: 12; color: summaryRow.mark ? summaryRow.mark.color : "transparent" }
                        FluentIcon { x: 4; y: 4.5; size: 16; name: summaryRow.mark ? summaryRow.mark.icon : ""; color: "white" }
                        Accessible.role: Accessible.StaticText
                        Accessible.name: summaryRow.mark ? summaryRow.mark.tip : ""
                    }
                    FluentIcon {
                        visible: parent.hasFiles
                        x: parent.width - 12 - 20; y: (parent.height - 20) / 2
                        name: "attach-20"; size: 20; color: root.th.textSecondary
                        Accessible.role: Accessible.Graphic
                        Accessible.name: qsTr("Has attachments")
                    }
                    Text {
                        x: 18; y: 12
                        textFormat: Text.PlainText
                        text: parent.visible ? root.repliesSummary(card.replies) : ""
                        font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
                        // Bold while it hides replies you haven't read
                        // (Teams' isResponseSummaryBolded: weight 700 on
                        // winpc, 2026-11-29).
                        font.weight: parent.visible && root.repliesUnread(card.modelData) ? Font.Bold : Font.Normal
                        color: root.th.brand
                        HoverHandler { cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.openReplies(card.modelData.id) }
                        Accessible.role: Accessible.Button
                        Accessible.name: text
                    }
                }
                // Replies (response-surface, measured): a NeutralStroke3 line on
                // top, 8.7 in; each reply a 20 px avatar at 18, the name and
                // time (12 px) at 50, the text 20 down, then 16 to the next.
                Item {
                    visible: card.shown.length > 0 && !root.selecting
                    width: card.width
                    height: visible ? 8.7 + replyCol.height - 16 + 8 : 0
                    Rectangle {
                        visible: card.replies.length === card.shown.length
                        width: parent.width; height: root.th.tableBorder; color: root.th.quoteBorder
                    }
                    Column {
                        id: replyCol
                        y: 8.7
                        width: parent.width
                        Repeater {
                            model: shownModel
                            Item {
                                id: rep
                                required property string rowKey
                                required property int rowRev
                                required property int index
                                // Its reply, read again when it changes (rowRev).
                                readonly property var modelData: { rowRev; return card.shownStore.get(rowKey) || ({}) }
                                readonly property bool editing: !!root.host && root.host.editingId === modelData.id
                                // Teams groups a person's replies sent minutes
                                // apart: the later ones drop the avatar (and
                                // the indicator bar beside it) and the
                                // name/time line, the text 8 under the one
                                // before (measured on Teams on the web,
                                // 2026-11-27). The first reply shown always
                                // has its header (Teams' summary view).
                                readonly property bool grouped: index > 0 && !!root.host && !tomb && !modelData.scheduled_at
                                    && root.host.replyAttached(card.replies, card.replies.length - card.shown.length + index)
                                // A deleted reply is only Teams' tombstone
                                // (message-tombstone, winpc 2026-12-01): its
                                // italic "This message has been deleted." 48
                                // in and 1 under the reply's top (5 into a 30
                                // row), with no picture, name or time; the
                                // next reply 38 under it.
                                readonly property bool tomb: modelData.deleted === true && !editing
                                // A grouped reply keeps its status bar
                                // (Teams' header row holds only that for a
                                // "bottom" reply): "Edited" on a line of its
                                // own where the name would be.
                                readonly property bool groupedEdited: grouped && modelData.edited === true && !modelData.deleted
                                // (And its Saved and reminder icons.)
                                readonly property bool groupedStatus: grouped && !modelData.deleted && (modelData.edited === true || modelData.saved === true || (modelData.reminder_due || 0) > 0)
                                readonly property real headH: tomb ? 1 : grouped ? (groupedStatus ? 20 : 0) : root.compact ? 34.2 : 20
                                // An Important reply (Teams on winpc 2026-12-01,
                                // TASK-0420): "IMPORTANT" (12 bold, #DA3B01, 16
                                // tall) under the header, the text under it, and
                                // a red 24 px "!" at the card's end, 12 over it.
                                readonly property bool important: !tomb && !editing && (modelData.importance === "high" || modelData.importance === "urgent")
                                readonly property real impH: important ? 16 : 0
                                width: card.width
                                // Editing, Teams' compose spans the card in the reply's
                                // place, from the line above it.
                                height: editing ? (repEdit.item ? (repEdit.item as Item).height : 0) - 7.4 + 11.4
                                    : tomb ? headH + repBody.height + 17
                                    : headH + impH + repBody.height + ((modelData.reactions || []).length > 0 ? 8 + 26 : 0) + 16 + (scheduled ? 8 : 0)
                                z: repHover.hovered || repBar.hovered ? 2 : 1
                                // A scheduled reply (Teams on winpc 2026-12-01, TASK-0420):
                                // its row padded 8 18 instead of 4 18, on #FAFAFA
                                // across the card, from 8 above its header to
                                // 8.7 under its text.
                                readonly property bool scheduled: !!modelData.scheduled_at && !editing
                                transform: Translate { y: rep.scheduled ? 4 : 0 }
                                Rectangle {
                                    visible: rep.scheduled
                                    x: 0; y: -8; z: -1
                                    width: card.width; height: rep.headH + rep.impH + repBody.height + 16.7
                                    color: root.th.pick("#FAFAFA", "#1F1F1F", "#000000")
                                }
                                Text {
                                    visible: rep.important
                                    x: 50; y: rep.headH; height: 16
                                    verticalAlignment: Text.AlignVCenter
                                    textFormat: Text.PlainText
                                    text: rep.modelData.importance === "urgent" ? qsTr("Urgent").toUpperCase() : qsTr("IMPORTANT")
                                    font.family: root.th.font; font.pixelSize: root.th.small; font.weight: Font.Bold
                                    color: root.th.pick("#DA3B01", "#E9835E", "#FFFFFF")
                                    Accessible.role: Accessible.StaticText
                                    Accessible.name: rep.modelData.importance === "urgent" ? qsTr("Urgent message.") : qsTr("Important message.")
                                }
                                Rectangle {
                                    visible: rep.important
                                    x: card.width - 12; y: -2; z: 3
                                    width: 24; height: 24; radius: 12
                                    color: root.th.hc("#D13438", "#FFFFFF")
                                    FluentIcon { anchors.centerIn: parent; name: rep.modelData.importance === "urgent" ? "alert-urgent-20-filled" : "important-20-filled"; size: 16; color: root.th.hc("#FFFFFF", "#000000") }
                                    Accessible.name: qsTr("Important badge")
                                }
                                // A reply's indicator bar: 4 x 20 beside its avatar.
                                Rectangle {
                                    readonly property var mark: rep.editing || rep.grouped || rep.tomb ? null : root.highlight(rep.modelData)
                                    visible: !!mark
                                    x: 4; y: 0; width: 4; height: 20; radius: 2
                                    color: mark ? mark.color : "transparent"
                                }
                                Avatar {
                                    visible: !rep.editing && !rep.grouped && !rep.tomb
                                    x: 18; y: 0; size: 20
                                    name: rep.modelData.sender; photoId: rep.modelData.sender_mri + (rep.modelData.sender_app ? "#" + rep.modelData.sender_app : "")
                                    presence: rep.modelData.sender_app ? "" : root.presenceOf(rep.modelData.sender_mri)
                                    opensProfile: true
                                }
                                Row {
                                    visible: rep.groupedStatus && !rep.editing
                                    x: 50; y: 1.4; spacing: 8
                                    Text { visible: rep.groupedEdited; text: qsTr("Edited"); font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.textSecondary }
                                    MessageStatusIcons { y: -1; message: rep.modelData }
                                }
                                Text {
                                    visible: !rep.editing && !rep.grouped && !rep.tomb
                                    x: 50; y: root.compact ? 0 : 1.4
                                    textFormat: Text.PlainText
                                    text: rep.modelData.sender; font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text
                                    HoverHandler { enabled: (rep.modelData.sender_mri || "").indexOf("8:orgid:") === 0; cursorShape: Qt.PointingHandCursor }
                                    TapHandler { enabled: (rep.modelData.sender_mri || "").indexOf("8:orgid:") === 0; onTapped: Backends.core.requestProfile(rep.modelData.sender_mri, rep.modelData.sender || "", "") }
                                    Row {
                                        x: root.compact ? 0 : parent.implicitWidth + 8; y: root.compact ? 17.1 : 0
                                        spacing: 8
                                        // (A scheduled one: when it goes.)
                                        Text { textFormat: Text.PlainText; text: rep.modelData.scheduled_at ? qsTr("Sending on %1 at %2").arg(root.th.fmtDate(new Date(rep.modelData.scheduled_at), "dddd, MMM d")).arg(root.th.time(new Date(rep.modelData.scheduled_at))) : root.conversationStamp(rep.modelData.time); font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.textSecondary }
                                        Text { visible: rep.modelData.edited === true; text: qsTr("Edited"); font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.textSecondary }
                                        MessageStatusIcons { y: -1; message: rep.modelData }
                                    }
                                }
                                // Cut at 80 (a Channel Agent's at 140), as
                                // Teams' posts list (SeeMoreRules).
                                Item {
                                    id: repBody
                                    readonly property real contentH: repText.height + (repCards.shown ? repCards.height : 0)
                                    readonly property real limit: root.seeMore.cutAt(rep.modelData, true, repText.picRanges)
                                    readonly property bool cut: limit > 0 && contentH > limit
                                    readonly property bool open: root.seeMoreOpen[rep.modelData.id] === true
                                    readonly property real full: contentH
                                    onFullChanged: root.seeMoreFull[rep.modelData.id] = full
                                    visible: !rep.editing
                                    x: rep.tomb ? 48 : 50; y: rep.headH + rep.impH; width: card.width - 20 - x - (repUndo.visible ? repUndo.reserve : 0)
                                    height: (!cut ? contentH : (open ? contentH : limit) + 20) + repFiles.height
                                    Item {
                                        width: parent.width
                                        height: repBody.cut && !repBody.open ? repBody.limit : repBody.contentH
                                        clip: repBody.cut && !repBody.open
                                        PostBody {
                                            id: repText
                                            actions: botCards; postId: card.modelData.id
                                            width: parent.width
                                            message: rep.modelData
                                            mark: root.markFor(rep.modelData ? rep.modelData.id : "")
                                            onOpenImage: (list, i) => root.openImage(list, i, rep.modelData)
                                        }
                                        OdslCards {
                                            id: repCards
                                            visible: shown && !rep.modelData.mine && !rep.modelData.deleted
                                            y: repText.height
                                            width: parent.width
                                            message: rep.modelData
                                            host: root.host
                                        }
                                        TapHandler { enabled: repBody.cut && !repBody.open; onTapped: root.toggleSeeMore(rep.modelData.id, repLink) }
                                    }
                                    SeeMoreLink {
                                        id: repLink
                                        visible: repBody.cut
                                        y: parent.height - repFiles.height - 20
                                        expanded: repBody.open
                                        onToggled: root.toggleSeeMore(rep.modelData.id, repLink)
                                    }
                                    PostFiles {
                                        id: repFiles
                                        y: parent.height - height
                                        width: parent.width
                                        files: rep.modelData.files || []
                                        canOpenInViewer: root.canOpenFiles
                                        onOpenFileRequested: f => root.openFileRequested(f)
                                    }
                                }
                                Loader {
                                    id: repEdit
                                    active: rep.editing
                                    x: 0; y: -7.4; width: card.width
                                    sourceComponent: editComponent
                                    onLoaded: item.message = rep.modelData
                                }
                                // Your reply deleted here: Undo after its
                                // tombstone (TASK-0418).
                                UndoDeleteButton {
                                    id: repUndo
                                    room: card.width - 20 - repBody.x
                                    visible: rep.tomb && !root.selecting && rep.modelData.undoable === true
                                    tombX: repBody.x; y: repBody.y
                                    messageId: rep.modelData.id
                                }
                                ReactionSummary {
                                    visible: !rep.editing && !rep.tomb && (rep.modelData.reactions || []).length > 0
                                    x: 50; y: repBody.y + repBody.height + 8
                                    host: root.host
                                    messageId: rep.modelData.id
                                    reactions: rep.modelData.reactions || []
                                }
                                // Hover bar: at the card's end, its bottom 3.7
                                // above the reply (measured).
                                HoverHandler { id: repHover }
                                HoverBar {
                                    id: repBar
                                    visible: !!root.host && !rep.modelData.deleted && !rep.editing
                                        && (repHover.hovered || repBar.hovered || root.host.menuOpenFor(rep.modelData.id, "reply"))
                                    host: root.host
                                    message: rep.modelData
                                    context: "reply"
                                    acts: rep.modelData.mine
                                        ? [{ key: "edit", icon: "edit-20", tip: qsTr("Edit") }]
                                        : [{ key: "reply", icon: "quote-reply-20", tip: qsTr("Reply with quote") }]
                                    x: HoverPlace.barX(0, rep.width, width, rep.width); y: -3.7 - height; z: 5
                                }
                                TapHandler {
                                    acceptedButtons: Qt.RightButton
                                    // (No menu on a tombstone, as Teams.)
                                    enabled: !!root.host && !rep.tomb
                                    onTapped: point => root.host.openMessageMenu(rep.modelData, rep, true, point.position.x, point.position.y, "reply")
                                }
                            }
                        }
                    }
                }
                // Reply in thread, or the post's reply compose: Teams'
                // simplified compose in place (measured on winpc
                // 2026-12-01, Teams 26304, TASK-0417): the row's padding
                // 6 18 0 under its line, the box 48 in and 18 from the end
                // (12 with the formatting bar open), its hint row under
                // it, and your picture 18 in, centred on the box.
                Item {
                    id: replyRow
                    visible: !root.selecting
                    width: card.width
                    readonly property var box: card.open ? root.replyBoxes[card.modelData.id] || null : null
                    height: !visible ? 0 : box ? 6.67 + box.height : 47
                    Rectangle { width: parent.width; height: 1; color: root.th.dividerSoft }
                    Avatar {
                        id: replyAvatar
                        x: 18
                        y: replyRow.box ? 6.67 + replyRow.box.bannerShownH + replyRow.box.boxHeight / 2 - 10 : (replyRow.height - 20) / 2
                        size: 20; name: root.myName || qsTr("You"); photoId: "me"
                        presence: root.myPresence
                    }
                    Text {
                        visible: !card.open
                        x: 50; anchors.verticalCenter: parent.verticalCenter
                        text: qsTr("Reply in thread")
                        font.family: root.th.font; font.pixelSize: root.th.base
                        color: root.th.textSecondary
                    }
                    MouseArea {
                        visible: !card.open
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: root.openReply(card.modelData.id)
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Reply in thread")
                    }
                    // The post's box lives in root.replyBoxes while it's
                    // open, so its draft, files and cursor outlast this
                    // card (made again whenever the channel's messages
                    // change); it's shown here.
                    Item {
                        id: replyHolder
                        x: 48; y: 6.67
                        width: card.width - 48 - (replyRow.box && replyRow.box.formatting ? 12 : 18)
                        height: replyRow.box ? replyRow.box.height : 0
                        readonly property var box: replyRow.box
                        onBoxChanged: root.placeReplyBox(box, replyHolder)
                        onHeightChanged: if (box) Qt.callLater(root.revealReply, box.postId)
                        Component.onCompleted: root.placeReplyBox(box, replyHolder)
                    }
                }
            }
            SelectCheck {
                anchors.fill: parent
                selection: root.selection
                message: card.post
            }
            Accessible.role: Accessible.Grouping
            Accessible.name: card.post ? qsTr("Post by %1").arg(card.post.sender) : qsTr("Replies")
        }
        }
    }

    // A channel with no posts: Teams' welcome (channel-empty-state,
    // measured on winpc 2026-11-30 in the org-wide team's General): its
    // 256 px channel picture, 10 under it the title (18/24 bold, centred,
    // 450 wide) and 10 under that the description (14/20). The title names
    // the team in General ("Welcome to the {team} team!") and the channel
    // elsewhere, or welcomes the channel's owner to their new one; the
    // description is the channel's own for a member, else Teams' default.
    readonly property var welcome: {
        const c = root.channel || {}, owner = !!c.owner
        const kind = c.channel_type === 2 ? "shared" : c.channel_type === 1 ? "private" : c.general ? "general" : "standard"
        const name = c.name || root.channelName
        const title = owner ? ({ general: qsTr("Welcome to your new team!"), standard: qsTr("Welcome to your new channel"), "private": qsTr("Welcome to your new private channel"), "shared": qsTr("Welcome to your new shared channel") })[kind]
            : ({ general: qsTr("Welcome to the %1 team!").arg(root.teamName), standard: qsTr("Welcome to the %1 channel", "channels:k1a8f4l3j").arg(name), "private": qsTr("Welcome to the %1 private channel").arg(name), "shared": qsTr("Welcome to the %1 shared channel").arg(name) })[kind]
        const description = c.description && !owner ? c.description : c.general && owner ? qsTr("You got the group together. Go do things!") : qsTr("Let's start the conversation.")
        return { title: title, description: description }
    }
    /// The channel (teamsJson's entry) and its team's name.
    property var channel: ({})
    property string teamName: ""
    Column {
        id: welcomeState
        visible: root.posts.length === 0 && (!root.busy || root.messages.length > 0) && !root.posting
        anchors.centerIn: list
        width: Math.min(450, list.width - 32)
        spacing: 10
        Image {
            asynchronous: true
            anchors.horizontalCenter: parent.horizontalCenter
            width: 256; height: 256
            sourceSize: Qt.size(512, 512)
            source: visible ? "../assets/illustrations/channel-" + (root.th.dark || root.th.highContrast ? "d" : "l") + "-standard.svg" : ""
            Accessible.role: Accessible.Graphic
            Accessible.name: root.welcome.title
        }
        Text {
            width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
            text: root.welcome.title; textFormat: Text.PlainText
            font.family: root.th.font; font.pixelSize: 18; font.weight: Font.Bold
            lineHeight: 24; lineHeightMode: Text.FixedHeight
            color: root.th.text
            Accessible.role: Accessible.Heading
            Accessible.name: text
        }
        Text {
            width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
            text: root.welcome.description; textFormat: Text.PlainText
            font.family: root.th.font; font.pixelSize: 14
            lineHeight: 20; lineHeightMode: Text.FixedHeight
            color: root.th.text
        }
    }
    /// The harness: each post's and shown reply's author with the presence
    /// its picture carries, and yours on Reply in thread.
    function presenceForTest() {
        const out = []
        for (const g of root.posts) {
            if (g.post) out.push({ post: g.id, sender: root.senderOf(g.post), presence: g.post.sender_app ? "" : root.presenceOf(g.post.sender_mri) })
            const shown = g.replies.length <= 3 ? g.replies : g.replies.slice(g.replies.length - 3)
            for (const r of shown) out.push({ reply: r.id, sender: r.sender, presence: r.sender_app ? "" : root.presenceOf(r.sender_mri) })
        }
        return { mine: root.myPresence, people: out, kinds: root.messages.filter(m => m.event).map(m => m.event.kind) }
    }
    /// The harness: what the empty channel shows.
    function welcomeForTest() { return { shown: welcomeState.visible, title: welcome.title, description: welcome.description, posts: posts.length, messages: messages.length } }

    // New posts at the top: Teams' collapsed post composer.
    Component {
        id: topCard
        Item {
            width: list.width
            height: 15 + (root.posting ? root.composerHeight : 108) + 32
            FluentSurface {
                visible: !root.posting
                x: list.cardX; y: 15
                width: list.cardW; height: 108
                depth: 4; radius: 6; color: root.th.surface
                Avatar { x: 16; y: 12; size: 32; name: root.myName; photoId: Backends.core.userMri || ""; presence: root.myPresence }
                Rectangle {
                    id: hcFill2
                    x: 46; y: 12; width: parent.width - 74 - (root.draftText !== "" ? 24 : 0); height: 31.3; radius: 4
                    color: startHover.hovered ? root.th.rowHover : "transparent"
                    Text {
                        visible: root.draftText === ""
                        x: 12.7; anchors.verticalCenter: parent.verticalCenter
                        text: qsTr("Post in channel")
                        font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                        color: root.th.onFill(hcFill2, root.th.textStrong)
                    }
                    // A saved draft: its text and "Continue your draft", as
                    // the bottom card shows them (new posts at the top too).
                    Row {
                        visible: root.draftText !== ""
                        x: 12.7; anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - 12.7 - 40; spacing: 8
                        Text {
                            id: topDraft
                            width: Math.min(implicitWidth, parent.width - topDraftHint.implicitWidth - 8)
                            elide: Text.ElideRight; textFormat: Text.PlainText
                            text: root.draftText.replace(/\s+/g, " ")
                            font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                            color: root.th.onFill(hcFill2, root.th.brandForeground1)
                        }
                        Text {
                            id: topDraftHint
                            anchors.verticalCenter: topDraft.verticalCenter
                            text: qsTr("Continue your draft")
                            font.family: root.th.font; font.pixelSize: 12; font.italic: true
                            color: root.th.onFill(hcFill2, root.th.brandForeground1)
                        }
                    }
                    HoverHandler { id: startHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.startPost() }
                    Accessible.role: Accessible.Button
                    Accessible.name: root.draftText !== "" ? qsTr("Continue your draft") : qsTr("Post in channel")
                }
                // Discard the draft (asks first).
                Rectangle {
                    id: topDiscard
                    visible: root.draftText !== ""
                    x: parent.width - 16 - 32; y: 12; width: 32; height: 31.3; radius: 4
                    color: topDiscardHover.hovered ? root.th.rowHover : "transparent"
                    FluentIcon { anchors.centerIn: parent; name: "delete-20"; size: 20; color: root.th.onFill(topDiscard, root.th.textStrong) }
                    HoverHandler { id: topDiscardHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.discardDraftRequested() }
                    ToolTip.visible: topDiscardHover.hovered; ToolTip.delay: 500; ToolTip.text: qsTr("Discard")
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Discard")
                }
                // The post types: Post (chosen) and Announcement.
                Rectangle {
                    id: hcFill3
                    x: 12; y: 68; width: 96; height: 30; radius: 4
                    color: postTypeHover.hovered ? root.th.rowHover : root.th.pick("#EBEBEB", "#3D3D3D", "#000000")
                    Row {
                        anchors.centerIn: parent; spacing: 6
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 20; name: postTypeHover.hovered ? "channel-20-filled" : "channel-20"; color: root.th.onFill(hcFill3, root.th.brandForeground1) }
                        Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Post"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill3, root.th.brandForeground1) }
                    }
                    HoverHandler { id: postTypeHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.startPost() }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Post")
                }
                Rectangle {
                    id: hcFill4
                    x: 123.5; y: 68; width: 147.5; height: 30; radius: 4
                    color: annTypeHover.hovered ? root.th.rowHover : root.th.surface
                    Row {
                        anchors.centerIn: parent; spacing: 6
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 20; name: annTypeHover.hovered ? "fmt-announcement-filled" : "fmt-announcement"; color: root.th.onFill(hcFill4, annTypeHover.hovered ? root.th.brand : root.th.text) }
                        Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Announcement"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill4, root.th.text) }
                    }
                    HoverHandler { id: annTypeHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.startAnnouncement() }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Announcement")
                }
            }
        }
    }

    /// A new post's draft (its text), kept while the composer is closed:
    /// Teams then shows "Continue your draft" in Post in channel's place.
    property string draftText: ""
    signal discardDraftRequested()
    // Teams' "Continue your draft" (expand-post-compose-draft-message,
    // Teams web 2026-12-09): a card 16 in from the posts' sides (56 tall,
    // radius 6, shadow 8) with the pencil at (18, 18), the draft's text
    // (14 semibold brand) at 57 and "Continue your draft" (12 italic brand)
    // 8 after it; Discard (32 px, Delete) 16 from its end asks first.
    FluentSurface {
        id: draftCard
        visible: !root.posting && !root.newestAtTop && !root.selecting && root.draftText !== ""
        x: postButton.x; anchors.bottom: parent.bottom; anchors.bottomMargin: 25
        width: Math.max(200, (root.compact ? root.width - 60 : list.cardW) - 32); height: 56
        depth: 8; radius: 6; color: root.th.surface
        FluentIcon { x: 18; y: 18; name: "edit-20"; size: 20; color: root.th.textStrong }
        Rectangle {
            id: hcFillDraft
            x: 44; y: 12; width: parent.width - 44 - 56; height: 32; radius: 4
            color: draftHover.hovered ? root.th.rowHover : "transparent"
            Row {
                x: 13; anchors.verticalCenter: parent.verticalCenter; spacing: 8
                width: parent.width - 26
                Text {
                    id: draftLine
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(implicitWidth, parent.width - continueLabel.implicitWidth - 8)
                    elide: Text.ElideRight; maximumLineCount: 1
                    textFormat: Text.PlainText
                    text: root.draftText.replace(/\s+/g, " ")
                    font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                    color: root.th.onFill(hcFillDraft, root.th.brandForeground1)
                }
                Text {
                    id: continueLabel
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Continue your draft")
                    font.family: root.th.font; font.pixelSize: 12; font.italic: true
                    color: root.th.onFill(hcFillDraft, root.th.brandForeground1)
                }
            }
            HoverHandler { id: draftHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.startPost() }
            Accessible.role: Accessible.Button
            Accessible.name: draftLine.text + " " + continueLabel.text
        }
        Rectangle {
            id: hcFillDraftX
            x: parent.width - 16 - 32; y: 12; width: 32; height: 32; radius: 4
            color: draftXHover.hovered ? root.th.rowHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "delete-20"; size: 20; color: root.th.onFill(hcFillDraftX, root.th.pick("#424242", "#D6D6D6", "#FFFFFF")) }
            HoverHandler { id: draftXHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.discardDraftRequested() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Discard")
        }
    }
    // Post in channel
    Rectangle {
        id: postButton
        visible: !root.posting && !root.newestAtTop && !root.selecting && root.draftText === ""
        x: root.compact ? 30 : root.windowed ? root.footerX + 88 : (root.width - list.cardW) / 2
        anchors.bottom: parent.bottom; anchors.bottomMargin: 25
        width: pbRow.implicitWidth + 32; height: 32; radius: root.th.radius
        color: pbh.hovered ? root.th.brandHover : root.th.brandFill
        Row {
            id: pbRow
            anchors.centerIn: parent; spacing: 8
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "compose-20"; size: 20; color: root.th.onFill(postButton, "white") }
            Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Post in channel"); color: root.th.onFill(postButton, "white"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold }
        }
        HoverHandler { id: pbh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.startPost() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Post in channel")
    }

    // The in-place editor for a post or reply (Teams' compose).
    Component {
        id: editComponent
        ComposeBox {
            id: box
            property var message: null
            editing: true
            onMessageChanged: if (message) { quote = message.quote || null; setMessage(message); focusEditor() }
            onQuoteDismissed: quote = null
            onEmojiRequested: a => root.host.openEmojiFor(box)
            onSettingsRequested: root.host.openChatSettings()
            // (Teams' edit box: Attach files and Actions and apps too,
            // TASK-0263.)
            chatTitle: root.host ? root.host.chatName : ""
            editTeamId: root.host ? root.host.teamId : ""
            editTeamName: root.host ? root.host.teamName : ""
            // A scheduled reply keeps its time ("Select Done to deliver on
            // …"), which can be changed here, as a chat's (TASK-0420).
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
                root.host.editingId = ""
            }
            onCancelled: root.host.editingId = ""
        }
    }
    // A post's edit: Teams' post composer in the card's place (measured on
    // winpc 2026-11-24, TASK-0265): its subject, Change permissions and
    // Post in other channels; Post saves it.
    Component {
        id: postEditComponent
        ComposeBox {
            id: pbox
            property var message: null
            editing: true
            post: true
            onMessageChanged: if (message) { setMessage(message); focusEditor() }
            onEmojiRequested: a => root.host.openEmojiFor(pbox)
            onSettingsRequested: root.host.openChatSettings()
            canRecordClip: root.host ? root.host.canRecordClip : false
            onRecordClipRequested: if (root.host) root.host.recordClipFor(pbox)
            // (Its clip taken out, or stored again after a failure, as a
            // reply box's.)
            onClipRemoved: if (root.host) root.host.dropClipFor(pbox)
            onClipRetry: if (root.host) root.host.retryClipFor(pbox)
            chatTitle: root.host ? root.host.chatName : ""
            editTeamId: root.host ? root.host.teamId : ""
            editTeamName: root.host ? root.host.teamName : ""
            onSubmit: {
                Backends.chat.editMessageWith(message.id, formattedText(), "", JSON.stringify(mediaInUse()), editExtras())
                editSent()
                root.host.editingId = ""
            }
            // (A clip recorded for the edit goes with it.)
            onCancelled: { root.host.dropClipFor(pbox); root.host.editingId = "" }
        }
    }
    function escapeForTest(t) { return root.th.esc(t) }
    function highlight(m) { return root.host ? root.host.highlight(m) : null }
    function conversationStamp(t) { return root.host ? root.host.conversationStamp(t) : "" }
}
