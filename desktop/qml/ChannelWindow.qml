// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Window
import QtQuick.Controls.Basic

// A channel in a window of its own: Teams' Open in new window from the
// channel's menu (measured on winpc, 2026-11-09).
// - 588 x 493, titled "<team> | <channel>", Teams' child-window title row.
// - Header (61, #FAFAFA, a #E0E0E0 line under it): the team's picture (32,
//   radius 2) at 20; the channel (18/25.7 bold) at 62; at the right the
//   people and meeting buttons as the main window's channel header has
//   them, Find in channel and More channel options (32 each).
// - The posts as in the channel, compact (cards 30 in, names over times),
//   "Post in channel" under them. From 720 wide (maximized, winpc
//   2026-12-01) the main window's layout, the card at most 910, centred.
// It shows that channel whatever the main window shows (the backend keeps
// it loaded and live).
Window {
    id: win
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    property string channelId: ""
    property string teamId: ""
    property string teamName: ""
    property string channelName: ""
    property bool pinned: false
    property bool posting: false
    readonly property string key: "win:" + channelId
    readonly property var messages: {
        const all = Backends.chat.threadWindowsJson ? JSON.parse(Backends.chat.threadWindowsJson) : {}
        return all[key] || []
    }
    readonly property var channelInfo: {
        const teams = Backends.chat.teamsJson ? JSON.parse(Backends.chat.teamsJson) : []
        for (const t of teams) { const c = (t.channels || []).find(c => c.id === win.channelId); if (c) return c }
        return ({ id: win.channelId, name: win.channelName })
    }
    signal meetNow(string channelId, string channelName)
    /// A reply's Meet Now: a meeting in that post's thread (TASK-0420).
    signal replyMeetNow(string channelId, string channelName, string rootId)
    signal scheduleMeeting()
    signal manageChannel(string channelId)
    signal manageTeamMembers(string teamId)
    signal openAgentStore(string channelId)
    signal openAppDetails(string appId)
    /// Get more apps (a reply box's Actions and apps): Apps in the main window.
    signal getMoreApps()
    /// A meeting from the window's Meetings pane: its page in Calendar.
    signal openMeeting(var meeting)
    /// Chat with participants from the Meetings pane.
    signal openMeetingChat(var meeting)
    /// View meetings: the channel's Meetings pane at the window's right.
    property bool meetingsOpen: false
    title: teamName + " | " + channelName
    width: 588; height: 493
    color: win.th.channelPage
    flags: Qt.Window | (pinned ? Qt.WindowStaysOnTopHint : 0)

    Component.onCompleted: Backends.chat.openChannelWindow(channelId)
    // (A recording under way and clips not yet posted are deleted.)
    onClosing: { clips.discardAll(); Backends.chat.closeChannelWindow(channelId) }

    // Find in channel: Teams' find pane over the window (as Find in post's).
    // A result opens in the posts with the terms marked; Escape goes back
    // to the results.
    property bool finding: false
    property bool viewingFound: false
    function toggleFind() { if (finding && viewingFound) { viewingFound = false; return } finding = !finding; viewingFound = false; if (!finding) host.findMark = { id: "", terms: [] } }
    Shortcut { sequence: "Escape"; enabled: win.finding && win.viewingFound; onActivated: win.viewingFound = false }
    Shortcut { sequence: "Ctrl+F"; onActivated: win.toggleFind() }

    MessageHost {
        id: host
        messages: win.messages
        isChannel: true
        // (Share to Outlook names the channel the window shows.)
        chatId: win.channelId
        teamId: win.teamId; teamName: win.teamName; chatName: win.channelName
        defaultBox: compose
        canPopOut: true
        /// The message Find opened, and the terms marked in it.
        property var findMark: ({ id: "", terms: [] })
        onQuoteRequested: m => { compose.quote = { message_id: m.id, sender_mri: m.sender_mri || "", sender_name: m.sender || "", preview: m.quote_text || m.text || "" }; win.posting = true; compose.focusEditor() }
        onReactRequested: (id, key, on) => Backends.chat.toggleReaction(id, key, on)
        onDeleteRequested: id => Backends.chat.deleteMessage(id)
        onThreadWindowRequested: m => win.openThread(m)
        // Record video clip in the reply and edit boxes, as Teams' pop-out
        // (TASK-0434): the recorder opens over this window.
        canRecordClip: true
        onRecordClipRequestedFor: box => clips.recordFor(box)
        onClipDropRequestedFor: box => clips.dropClip(box)
        onClipRetryRequestedFor: box => clips.retryClip(box)
    }
    // Teams' recorder for this window's boxes; a clip is stored for the
    // channel and goes into the box that asked.
    ClipBoxes {
        id: clips
        chat: win.channelId
        defaultBox: compose
    }
    Component { id: threadWindowComponent; ThreadWindow {} }
    function openThread(m) {
        const w = threadWindowComponent.createObject(null, { channelId: win.channelId, rootId: m.root_id || m.id, teamId: win.teamId, teamName: win.teamName, channelName: win.channelName })
        w.closing.connect(() => w.destroy())
        w.show()
    }

    ChildWindowTitleBar {
        id: titleRow
        title: win.title
        pinned: win.pinned
        onTogglePin: win.pinned = !win.pinned
    }

    component Action: Rectangle {
        id: act
        property string icon
        property int iconSize: 20
        property string tip
        property color ink: win.th.textStrong
        signal clicked()
        width: 32; height: 32; radius: 4
        color: actHover.hovered ? win.th.hover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: act.icon; size: act.iconSize; color: win.th.onFill(act, act.ink) }
        HoverHandler { id: actHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: act.clicked() }
        ToolTip.visible: actHover.hovered && act.tip.length > 0; ToolTip.delay: 500; ToolTip.text: act.tip
        Accessible.role: Accessible.Button
        Accessible.name: tip
    }
    Rectangle {
        id: header
        anchors.top: titleRow.bottom
        width: parent.width; height: 61
        color: win.th.channelPage
        Avatar {
            x: 20; y: 14.2
            size: 32; square: true; squareRadius: 2
            name: win.teamName
            initialsText: win.teamName.split(/\s+/).filter(w => w).slice(0, 2).map(w => w[0]).join("").toUpperCase()
            photoId: win.teamId ? "team:" + win.teamId : ""
        }
        Text {
            x: 62; y: 16.3
            width: (peopleButton.visible ? peopleButton.x : meetButton.x) - x - 8; elide: Text.ElideRight
            textFormat: Text.PlainText
            text: win.channelName
            font.family: win.th.font; font.pixelSize: 18; font.weight: Font.Bold
            lineHeight: 25.7; lineHeightMode: Text.FixedHeight
            color: win.th.text
        }
        // The channel header's people and meeting buttons as in the main
        // window (Teams' pop-out shows the same ChannelHeaderLayout, with
        // meetings discoverability): people (34, not in General), then the
        // CalendarVideo meeting button with Meet now / Schedule meeting /
        // View meetings, 16 before Find, a line 8 before it.
        Action {
            id: peopleButton
            visible: !win.channelInfo.general
            x: meetButton.x - width; y: 14.2; width: 34
            icon: audiencePop.opened ? "people-add-20-filled" : "people-add-20"
            ink: audiencePop.opened ? win.th.brand : win.th.textStrong
            tip: audiencePop.opened ? "" : qsTr("View people, agents and bots")
            onClicked: audiencePop.opened ? audiencePop.close() : audiencePop.open()
            ChannelAudiencePopover {
                id: audiencePop
                x: peopleButton.width - width; y: peopleButton.height + 16
                teamId: win.teamId; teamName: win.teamName
                channelId: win.channelId
                teamPeople: { const t = JSON.parse(Backends.chat.teamsJson || "[]").find(t => t.id === win.teamId); return t ? (t.people || 0) : 0 }
                onSeeAll: win.manageTeamMembers(win.teamId)
                onAddAgents: win.openAgentStore(win.channelId)
                onOpenBot: id => win.openAppDetails(id)
            }
        }
        Action {
            id: meetButton
            x: parent.width - 75 - 16 - width; y: 14.2
            icon: meetMenu.opened ? "calendar-video-20-filled" : "calendar-video-20"
            ink: meetMenu.opened ? win.th.brand : win.th.textStrong
            tip: meetMenu.opened ? "" : qsTr("View meetings related options")
            onClicked: meetMenu.open()
            MenuPopup {
                id: meetMenu
                x: parent.width - width; y: parent.height
                minRowWidth: 278
                items: [
                    { key: "meet", label: qsTr("Meet now"), icon: "video-20", enabled: Backends.call.callState === "" },
                    { key: "schedule", label: qsTr("Schedule meeting"), icon: "calendar-add-20" },
                    { key: "view", label: qsTr("View meetings"), icon: "calendar-ltr-20" }
                ]
                onPicked: i => {
                    const k = items[i].key
                    if (k === "meet") win.meetNow(win.channelId, win.channelName)
                    else if (k === "schedule") win.scheduleMeeting()
                    else win.meetingsOpen = true
                }
            }
        }
        Rectangle { x: parent.width - 75 - 8; anchors.verticalCenter: meetButton.verticalCenter; width: 1; height: 20; color: win.th.divider }
        Action {
            x: parent.width - 75; y: 14.2
            icon: "search-20"; tip: qsTr("Find in channel")
            ink: win.finding ? win.th.brand : win.th.textStrong
            onClicked: win.toggleFind()
        }
        Action {
            id: moreButton
            x: parent.width - 43; y: 14.5; height: 31.3
            icon: "more-horizontal-20"; tip: qsTr("More channel options")
            ink: channelMenu.menu.opened ? win.th.brand : win.th.textStrong
            onClicked: channelMenu.show(moreButton, moreButton.width + 6.3 - channelMenu.menu.implicitWidth, moreButton.height + 4.9)
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: win.th.tableBorder; color: win.th.divider }
    }
    ChannelMenu {
        id: channelMenu
        channel: win.channelInfo
        teamId: win.teamId; teamName: win.teamName
        newestPost: { const posts = win.messages.filter(m => m.kind === "message" && (!m.root_id || m.root_id === m.id)); return posts.length ? posts[posts.length - 1].id : "" }
        postsAtBottom: !Backends.chat.channelPostsAtTop
        // Already in a window of its own.
        onOpenInNewWindow: { win.raise(); win.requestActivate() }
        onWorkflows: workflows.start(win.channelId, win.channelName, win.teamId, win.teamName)
        onManageChannel: win.manageChannel(win.channelId)
    }
    WorkflowsDialog { id: workflows }

    // View meetings: Teams' Meetings pane in the window's end slot (its
    // width by the window's, the posts keeping 320).
    ChannelMeetingsPane {
        id: meetingsPane
        z: 4
        visible: win.meetingsOpen
        anchors { top: titleRow.bottom; right: parent.right; bottom: parent.bottom }
        width: visible ? win.th.endSlotWidth(win.contentItem.width, 0) : 0
        teamId: win.teamId
        channelId: win.channelId
        onClosed: win.meetingsOpen = false
        onOpenMeeting: m => win.openMeeting(m)
        onEditMeeting: m => win.openMeeting(m)
        onOpenChat: m => win.openMeetingChat(m)
    }

    FindPane {
        id: findPane
        z: 5
        visible: win.finding && !win.viewingFound
        anchors { top: titleRow.bottom; left: parent.left; right: parent.right; bottom: parent.bottom }
        windowed: true
        isChannel: true
        chatId: win.channelId
        channelGroup: win.teamId
        onVisibleChanged: if (visible) focusField()
        onClosed: { win.finding = false; win.viewingFound = false; host.findMark = { id: "", terms: [] } }
        onJumpTo: (hit, terms) => {
            host.findMark = { id: hit.id, terms: terms }
            win.viewingFound = true
            posts.showPost(hit.parent_id || hit.id)
        }
    }

    ChannelPosts {
        id: posts
        findMark: host.findMark
        anchors { top: header.bottom; left: parent.left; right: meetingsPane.left; bottom: win.posting && !Backends.chat.channelPostsAtTop ? compose.top : parent.bottom }
        anchors.bottomMargin: win.posting && !Backends.chat.channelPostsAtTop ? 12 : 0
        // (From 720 wide, Teams' wide layout: TASK-0423.)
        compact: width < 720
        windowed: true
        messages: win.messages
        // Your scheduled replies, at the end of their threads (TASK-0424).
        scheduledReplies: { try { return JSON.parse(Backends.chat.windowScheduledJson || "[]").filter(s => String(s.conversation).indexOf(win.channelId + ";messageid=") === 0) } catch (e) { return [] } }
        myName: Backends.core.userName
        busy: win.messages.length === 0
        host: host
        canOpenFiles: true
        onReply: (rootId, text) => Backends.chat.sendThreadReply(win.channelId, rootId, win.th.esc(text).replace(/\n/g, "<br>"), "[]", "", false)
        onReact: (id, key, on) => Backends.chat.toggleReaction(id, key, on)
        posting: win.posting
        onStartPost: { win.posting = true; compose.focusSubject() }
        newestAtTop: Backends.chat.channelPostsAtTop
        composerHeight: compose.boxHeight + compose.bannerShownH
        onStartAnnouncement: { win.posting = true; compose.announcement = true; compose.focusSubject() }
        // "Open N replies from …": this window has no post view, so the
        // post's conversation opens in a window of its own.
        onOpenReplies: rootId => win.openThread({ id: rootId, root_id: rootId })
        onAgentStoreRequested: id => win.openAgentStore(id)
        // A reply box's Actions and apps (this window has no app panel for
        // an app's commands, as its own compose box).
        onGetMoreAppsRequested: win.getMoreApps()
        onAppDetailsRequested: id => win.openAppDetails(id)
        // (Its reply boxes name the channel in @.)
        channelName: win.channelName
        onMeetNowInThread: (channelId, channelName, rootId) => win.replyMeetNow(channelId, channelName, rootId)
    }

    // A new post.
    ComposeBox {
        id: compose
        visible: win.posting
        readonly property bool atTop: Backends.chat.channelPostsAtTop
        // (Beside the Meetings pane when it is open, as the posts are.)
        anchors { left: parent.left; right: meetingsPane.left }
        y: atTop ? posts.y + posts.composerY : parent.height - height - 8.7
        // (In a wide window 88 into Teams' footer of at most 1056.)
        anchors.leftMargin: posts.compact ? 28 : posts.footerX + 86; anchors.rightMargin: posts.compact ? 30 : posts.footerX + 88
        placeholder: qsTr("Type a message")
        post: true
        deliveryOptions: false
        mentionDirectory: false
        mentionChannel: win.channelId
        channelMention: ({ id: win.channelId, name: win.channelName })
        teamMention: {
            if (!win.teamId) return null
            const t = (Backends.chat.teamsJson ? JSON.parse(Backends.chat.teamsJson) : []).find(t => t.id === win.teamId)
            const general = t ? (t.channels.find(c => c.name === "General") || t.channels[0]) : null
            return general ? { id: general.id, name: win.teamName, groupId: win.teamId } : null
        }
        tagMentions: {
            const all = Backends.chat.teamTagsJson ? JSON.parse(Backends.chat.teamTagsJson) : {}
            return teamMention ? (all[teamMention.id] || []) : []
        }
        onQuoteDismissed: quote = null
        onEmojiRequested: a => host.openEmojiFor(compose)
        // Record video clip (+), as the main window's new post box: the
        // clip goes before the text once it is stored.
        canRecordClip: true
        // What Send posts, for the backend's check (asked before the box
        // lets go: trySubmit): the post's HTML; a post takes no schedule.
        sendPlan: () => ({ kind: "post", body: compose.formattedText(), media: compose.mediaInUse(), quote: null, scheduleAt: 0, clip: compose.clipForCheck() })
        onRecordClipRequested: clips.recordFor(compose)
        onClipRemoved: clips.dropClip(compose)
        onClipRetry: clips.retryClip(compose)
        onSubmit: {
            // (A clip still being stored holds the post: Teams shows
            // "Processing..." until then.)
            if (compose.videoClip && !compose.videoClip.id) return
            Backends.chat.setNextPost(compose.postFields())
            const media = JSON.stringify(compose.mediaInUse())
            const quote = compose.quote ? JSON.stringify(compose.quote) : ""
            if (compose.videoClip) {
                const c = compose.videoClip
                Backends.chat.sendChannelClipPost(win.channelId, JSON.stringify({ id: c.id, url: c.url, duration: c.duration, width: c.width, height: c.height, path: c.path || "", thumb: c.thumb || "" }), compose.plainText().trim() || compose.mediaInUse().length ? compose.formattedText() : "", media, quote)
                compose.videoClip = null
            } else Backends.chat.sendChannelPost(win.channelId, compose.formattedText(), media, quote)
            compose.quote = null; compose.clear(); compose.resetPost(); win.posting = false
        }
        // (Discarded with its clip and recordings.)
        onCloseRequested: { clips.dropClip(compose); compose.resetPost(); compose.clear(); win.posting = false }
        onCancelled: { clips.dropClip(compose); quote = null; compose.resetPost(); win.posting = false }
    }

    // A post's file card opens Teams' viewer over this window.
    Connections { target: posts; function onOpenFileRequested(f) { fileViewer.show(f) } }
    FileViewer {
        id: fileViewer
        z: 50
        anchors { top: header.top; left: parent.left; right: parent.right; bottom: parent.bottom }
        onMenuRequested: (f, anchor) => viewerMenu.openFor(f, anchor)
    }
    FileCardMenu { id: viewerMenu }

    /// Show a post (Chat with participants on one of its meetings).
    function showPost(id) { return posts.showPost(id) }

    // Test hooks.
    /// --channel-window-test: open the meeting menu, the people popover,
    /// View meetings, or close them; what the header shows.
    function headerForTest(what) {
        if (what === "meet") meetMenu.open()
        else if (what === "people") audiencePop.open()
        else if (what === "view") { meetMenu.close(); meetingsOpen = true }
        else if (what === "close") { meetMenu.close(); audiencePop.close() }
        return { people: peopleButton.visible ? [peopleButton.x, peopleButton.width] : null, meet: [meetButton.x, meetButton.width],
                 meetMenu: meetMenu.items.map(i => i.label), audience: audiencePop.people.map(p => p.name), bots: audiencePop.bots.map(b => b.name),
                 meetings: meetingsOpen ? meetingsPane.width : 0 }
    }
    function postsForTest() { return posts }
    function composeForTest() { return compose }
    function clipRecorderForTest() { return clips.makeRecorder() }
    function channelMenuForTest() { return channelMenu }
    function grabForTest(path) { contentItem.grabToImage(r => r.saveToFile(path)) }
}
