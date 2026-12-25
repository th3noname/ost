pragma ComponentBehavior: Bound
// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic
import "hover_bar.js" as HoverPlace
import "discover_ids.js" as DiscoverIds

// Quick views ▸ Discover: Teams' feed of suggested channel posts (its
// discover surface; measured on Teams web as OST Test 2, 2026-11-27, at
// 1600 x 900; read from Teams 26304's discover-surface bundles).
// - The header: 61 tall with a 1 px #E0E0E0 line under it, padding 8 10 8
//   32; "Discover" (18/25.7 bold); Settings (32 px, the gear) at the end.
// - The feed on white, its cards 910 wide at most (the runway: 1058 less
//   74 either side, and 14 for the scroll bar), 12 under the header and 24
//   apart; each card has Fluent's shadow 2 and radius 4:
//   - its header (32 tall, a 1 px #F0F0F0 line under it, 16 in): why it's
//     there (12/16 #616161: "From your channels", "You engage with this
//     channel", …) and at the end, 8 in, "Is this useful?" (12/16) with Yes
//     and No (12/16 brand, 4 either side). Yes: "Thanks for your
//     feedback."; No: the same with "Tell us why" (Teams' feedback form);
//   - the post as a channel's: the author's 32 px picture at (18, 16), the
//     name (14/20) at 60, 14 down, the time (12/17.1 #616161) 10 after it,
//     the team › channel (12/16 #424242, a link to the channel) 34 down; the
//     subject and text at (18, 64); the reactions 17 under it (the add
//     button even with none); the hover bar's ··· adds Don't show this post
//     again, Don't show posts from {author}, Don't show posts from
//     {channel};
//   - its replies under a #F0F0F0 line (the last three, as in the channel):
//     a 20 px picture at 18, the name and time (12/17.1) at 50, the text 20
//     down;
//   - "Reply in thread" (14/600 #616161, your 20 px picture at 18) under a
//     #F0F0F0 line, opening the channel's reply box in the card.
// - Hidden ("Don't show …"): a 57 tall notice with the exclusion and Undo.
// - Loads 10 at a time. At the end: picture (150 x 118) 78 below the last
//   card, then "You’re all caught up" (14/20) 12 below. Empty: "No suggested
//   posts at the moment." On failure, show the error and Try again.
Rectangle {
    id: root
    /// The window's theme, typed: read it as root.th.<token> (TASK-0666).
    readonly property Theme th: theme
    readonly property var chatApi: Backends.chat
    readonly property var appApi: Backends.core
    color: root.th.surface
    // Colours measured on Teams web as OST Test 2 in light, dark and High
    // contrast (2026-11-28): the page and header on #FFFFFF / #1F1F1F /
    // #000000 with the header's line #E0E0E0 / #0A0A0A / white; a card on
    // NeutralBackground1 (#FFFFFF / #292929 / #000000; white outline in High
    // contrast), the line under its header #F0F0F0 / #141414 / #3FF23F and
    // over its replies and Reply in thread #F0F0F0 / #141414 / white.
    readonly property color headerLine: root.th.pick("#E0E0E0", "#0A0A0A", "#FFFFFF")
    readonly property color cardFill: root.th.pick("#FFFFFF", "#292929", "#000000")
    readonly property color cardHeaderLine: root.th.pick("#F0F0F0", "#141414", "#3FF23F")
    readonly property color cardLine: root.th.pick("#F0F0F0", "#141414", "#FFFFFF")
    property string myName: ""
    /// Open a channel (the team › channel link).
    signal openChannel(string channelId, string name)
    /// Tell us why: Teams' feedback form.
    signal tellUsWhy()

    // ---- The feed ----
    property var items: []
    property string continuation: ""
    property string traceId: ""
    property string logicalId: ""
    property bool loading: false
    property bool failed: false
    property bool loaded: false
    /// The latest feed request (its answer echoes it).
    // (Every Discover view's requests take their ids from one counter:
    // discover_ids.js.)
    property int feedReq: 0
    /// Feedback given, by feedbackId: "yes", "no" or "tell".
    property var feedback: ({})
    /// Hidden cards, by feedbackId: {kind: "POST"|"AUTHOR"|"CHANNEL", name}.
    property var hidden: ({})
    readonly property bool ended: loaded && !loading && !failed && !continuation
    /// A first page asked for over the cards shown (New updates): they
    /// stay until it answers, as Teams' refetch keeps its list.
    property bool refreshing: false
    function load(more, keep) {
        if (loading || (more && !continuation)) return
        loading = true; failed = false
        refreshing = !more && !!keep && items.length > 0
        if (!more && !refreshing) clearFeed()
        feedReq = DiscoverIds.next()
        root.chatApi.channelAction("discover-feed", "", "", JSON.stringify({ continuation: more ? continuation : "", req: feedReq }))
    }
    function clearFeed() { closeThreads(); items = []; cardModel.clear(); continuation = ""; feedback = ({}); hidden = ({}) }

    // ---- New updates (Teams 26304's discover surface: its feed's
    // startPolling query and the worker's syncForLatestUpdate) ----
    // While open, poll page one every discoverPollingInterval (ECS; 5 minutes after opening and thereafter).
    // A changed first post shows "New updates" and pauses polling until clicked.
    // (Its 9-hour background sync, dataSyncIntervalTime, only sets the
    // same flag, which opening Discover clears.)
    property bool hasNewUpdates: false
    /// The newest post of the last first page (Teams' stored feed).
    property string topPostId: ""
    property int pollReq: 0
    readonly property int pollInterval: Number(root.appApi.ecsSetting("discoverSurface", "discoverPollingInterval")) || 300000
    Timer {
        id: pollTimer
        interval: root.pollInterval
        repeat: true
        running: root.visible
        onTriggered: root.poll()
    }
    function poll() {
        if (hasNewUpdates || loading) return
        pollReq = DiscoverIds.next()
        console.info("DISCOVER poll", pollReq)
        // (Channel "poll" marks the answer, a failed one too.)
        root.chatApi.channelAction("discover-feed", "", "poll", JSON.stringify({ continuation: "", req: pollReq }))
    }
    /// New updates used: back to the top and the feed again (Teams' refresh,
    /// announced "Discover Feed has been updated with new posts").
    function showNewUpdates() {
        hasNewUpdates = false
        flick.contentY = 0
        load(false, true)
        root.Accessible.announce(qsTr("Discover Feed has been updated with new posts"))
    }
    function pollForTest() { poll() }
    function setTopPostForTest(id) { topPostId = id }
    ListModel { id: cardModel }
    /// A picture clicked: Teams' viewer on the message's pictures.
    signal openImage(var images, int index, var message)
    /// Each post loads (and stays live) as a thread does.
    property var opened: []
    function closeThreads() {
        for (const k of opened) root.chatApi.closeThreadWindow(k.channel, k.post)
        opened = []
    }
    onVisibleChanged: if (visible) { hasNewUpdates = false; load(false) } else { closeThreads(); loading = false }
    // (A Discover window with changes still waiting stays, hidden, until
    // they're done: see DiscoverWindow.)
    Component.onDestruction: closeThreads()
    readonly property var threads: root.chatApi.threadWindowsJson ? JSON.parse(root.chatApi.threadWindowsJson) : ({})
    readonly property var teams: root.chatApi.teamsJson ? JSON.parse(root.chatApi.teamsJson) : []
    function channelName(item) {
        if (item.channel_name) return item.channel_name
        for (const t of teams) { const c = (t.channels || []).find(c => c.id === item.channel_id); if (c) return c.name }
        return ""
    }
    function teamOf(item) { return teams.find(t => t.thread_id === item.team_thread || t.id === item.team_group_id) || null }
    Connections {
        target: root.chatApi
        function onChannelActionResultChanged() {
            const r = JSON.parse(root.chatApi.channelActionResult || "{}")
            if (r.op === "discover-feed" && r.channel === "poll") {
                // A poll: only a non-empty first page counts, its newest
                // post against the last one's (Teams' hasFirstItemUpdated).
                const page = r.data || {}
                if (!r.ok || !root.visible || (r.req !== undefined ? r.req : page.req) !== root.pollReq || root.hasNewUpdates) return
                const first = (page.items || [])[0]
                if (!first) return
                // (Teams draws its prompt only over cards: an empty feed
                // that now has posts loads them.)
                if (root.items.length === 0 && root.loaded && !root.loading) { console.info("DISCOVER poll found posts for the empty feed"); root.load(false); return }
                if (first.post_id !== root.topPostId) root.hasNewUpdates = true
                console.info("DISCOVER poll answered", page.req, "new updates", root.hasNewUpdates)
                root.topPostId = first.post_id
            } else if (r.op === "discover-feed") {
                // Only the latest load's answer counts (an older visit's, or
                // one after Discover closed, changes nothing).
                const page = r.data || {}
                // (Failed or not, by the request it names.)
                if ((r.req !== undefined ? r.req : page.req) !== root.feedReq) return
                if (!root.visible || !root.loading) return
                root.loading = false
                const wasRefresh = root.refreshing
                root.refreshing = false
                // (A failed New updates refresh keeps the cards and offers
                // the prompt again.)
                if (!r.ok) { if (wasRefresh) root.hasNewUpdates = true; else root.failed = true; return }
                const firstPage = wasRefresh || !root.loaded || root.items.length === 0
                if (wasRefresh) {
                    // The new first page takes the cards' place; posts still
                    // in it keep their open threads.
                    const keep = {}
                    for (const i of page.items || []) keep[i.channel_id + ";messageid=" + i.post_id] = true
                    const still = []
                    for (const k of root.opened) {
                        if (keep[k.channel + ";messageid=" + k.post]) still.push(k)
                        else Backends.chat.closeThreadWindow(k.channel, k.post)
                    }
                    root.opened = still
                    root.items = []; cardModel.clear(); root.continuation = ""; root.feedback = ({}); root.hidden = ({})
                }
                if (firstPage && (page.items || []).length) root.topPostId = page.items[0].post_id
                const seen = {}
                for (const i of root.items) seen[i.feedback_id] = true
                const fresh = (page.items || []).filter(i => !seen[i.feedback_id])
                root.items = root.items.concat(fresh)
                // (Each post keeps its own page's instrumentation for feedback.)
                for (const i of fresh) { i.trace_id = page.trace_id || ""; i.logical_id = page.logical_id || "" }
                for (const i of fresh) cardModel.append({ json: JSON.stringify(i) })
                root.continuation = fresh.length ? page.continuation || "" : ""
                root.traceId = page.trace_id || root.traceId
                root.logicalId = page.logical_id || root.logicalId
                root.loaded = true
                // (Each view holds its own count on every post it shows, one
                // already open elsewhere too: a thread window, the post view
                // or the other Discover, whose closing then leaves it live.)
                const o = root.opened.slice()
                for (const i of fresh) {
                    Backends.chat.openThreadWindow(i.channel_id, i.post_id); o.push({ channel: i.channel_id, post: i.post_id })
                }
                root.opened = o
            } else if (r.op === "discover-exclude" || r.op === "discover-include") {
                // Changes answer in order: a failed one is put back.
                const p = root.pendingPrefs.length ? root.pendingPrefs[0] : null
                if (!p || p.op !== r.op || (r.req !== undefined ? r.req : (r.ok ? (r.data || {}).req : p.args.req)) !== p.args.req) return
                root.pendingPrefs = root.pendingPrefs.slice(1)
                if (!r.ok) {
                    p.undo()
                    Backends.core.showToast(qsTr("Something went wrong on our end. Please try again."), "error")
                }
                root.sendHead()
            } else if (r.op === "discover-feedback") {
                console.info("DISCOVER feedback", r.ok)
            } else if (r.op === "discover-excluded") {
                settings.loading = false
                settings.failed = !r.ok
                settings.list = r.ok ? r.data || [] : []
            }
        }
    }
    function sendFeedback(item, useful) {
        const f = Object.assign({}, feedback); f[item.feedback_id] = useful ? "yes" : "no"; feedback = f
        Backends.chat.channelAction("discover-feedback", "", "", JSON.stringify({ item: item, trace_id: item.trace_id || traceId, logical_id: item.logical_id || logicalId, useful: useful, position: Math.max(0, items.findIndex(i => i.feedback_id === item.feedback_id)) }))
    }
    /// Preference changes sent and not yet answered, oldest first, each
    /// with how to put the screen back if it fails.
    property var pendingPrefs: []
    property int prefReq: 0
    // One at a time (the backend answers each call on its own, and a
    // result names no request), so each answer is the head's.
    function sendPref(op, args, undo) {
        prefReq = DiscoverIds.next()
        pendingPrefs = pendingPrefs.concat([{ op: op, args: Object.assign({ req: prefReq }, args), undo: undo }])
        if (pendingPrefs.length === 1) sendHead()
    }
    function sendHead() {
        const p = pendingPrefs[0]
        if (p) Backends.chat.channelAction(p.op, "", "", JSON.stringify(p.args))
    }
    /// Why a card is hidden: its own "Don't show …", or another card's
    /// author or channel rule that covers it (Teams hides every post they
    /// cover, each with its own hidden card).
    function hiddenFor(item) {
        const own = hidden[item.feedback_id]
        if (own) return own
        for (const i of items) {
            const h = hidden[i.feedback_id]
            if (!h) continue
            if (h.kind === "CHANNEL" && i.channel_id === item.channel_id) return Object.assign({ owner: i }, h)
            if (h.kind === "AUTHOR" && i.author_id && i.author_id === item.author_id) return Object.assign({ owner: i }, h)
        }
        return null
    }
    function setHidden(item, h) {
        const n = Object.assign({}, hidden)
        if (h) n[item.feedback_id] = h; else delete n[item.feedback_id]
        hidden = n
    }
    function hide(item, kind) {
        const h = { kind: kind, name: kind === "AUTHOR" ? item.author_name : kind === "CHANNEL" ? channelName(item) : "" }
        setHidden(item, h)
        sendPref("discover-exclude", excludeArgs(item, kind), () => setHidden(item, null))
    }
    function undoHide(item) {
        const via = hiddenFor(item)
        if (via && via.owner) item = via.owner
        const h = hidden[item.feedback_id]
        if (!h) return
        setHidden(item, null)
        sendPref("discover-include", excludeArgs(item, h.kind), () => setHidden(item, h))
    }
    function excludeArgs(item, kind) {
        return kind === "AUTHOR" ? { kind: kind, id: "8:orgid:" + item.author_id, name: item.author_name }
            : kind === "CHANNEL" ? { kind: kind, id: "uri://channel/" + item.team_group_id + "/" + item.channel_id }
            : { kind: kind, id: item.post_id, feedback_id: item.feedback_id }
    }
    function reasonText(r) {
        switch (r) {
        case "POST_POPULARITY": return qsTr("Trending")
        case "AUTHOR_YOU_COLLABORATE_WITH": return qsTr("Author in your network")
        case "AUTHOR_POPULARITY": return qsTr("This author is popular")
        case "CHANNEL_YOU_ENGAGE_WITH": return qsTr("You engage with this channel")
        case "CHANNEL_POPULARITY": return qsTr("This channel is popular")
        case "CHANNEL_YOU_VISIT": return qsTr("You visit this channel")
        case "AUTHOR_YOU_INTERACT_WITH": return qsTr("You interact with this author")
        case "ACTIVE_AUTHOR": return qsTr("This author is active")
        default: return qsTr("From your channels")
        }
    }
    function itemsForTest() { return items }
    function scrollToTopForTest() { flick.contentY = 0 }
    function scrollToEndForTest() { flick.contentY = Math.max(0, flick.contentHeight - flick.height) }
    function openFirstMenuForTest() {
        const c = cardsRepeater.itemAt(0) as DiscoverCard
        if (c && c.post) c.openMenuForTest()
    }
    function firstMenuForTest() { const c = cardsRepeater.itemAt(0) as DiscoverCard; return c ? c.menuItemsForTest() : [] }
    function closeMenusForTest() { const c = cardsRepeater.itemAt(0) as DiscoverCard; if (c) c.closeMenuForTest() }
    function settingsForTest() { return settings }
    function replyFirstForTest(t) { const c = cardsRepeater.itemAt(0) as DiscoverCard; if (c) c.replyForTest(t) }
    function newUpdatesForTest() { return { has: hasNewUpdates, shown: newUpdates.shown, x: newUpdates.x, y: newUpdates.y, w: newUpdates.width, h: newUpdates.height, top: topPostId } }
    function hoverNewUpdatesForTest() { return newUpdates }

    /// In a window of its own (Discover ▸ Open in new window; Teams
    /// desktop 26304 on testpc2, 2026-12-11): no header, the cards from
    /// the window's title row down.
    property bool inWindow: false
    // ---- Header ----
    Item {
        id: header
        visible: !root.inWindow
        width: parent.width; height: root.inWindow ? 0 : 61
        Text {
            x: 32; y: 16
            text: qsTr("Discover")
            font.family: root.th.font; font.pixelSize: 18; font.weight: Font.Bold
            lineHeight: 25.7; lineHeightMode: Text.FixedHeight
            color: root.th.text
            Accessible.role: Accessible.Heading
        }
        Rectangle {
            id: gear
            x: parent.width - 10 - 32; y: 14; width: 32; height: 32; radius: 4
            color: gearHover.hovered ? root.th.hover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: gearHover.hovered ? "settings-20-filled" : "settings-20"; size: 20; color: root.th.onFill(gear, root.th.textStrong) }
            HoverHandler { id: gearHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: settings.start() }
            ToolTip.visible: gearHover.hovered; ToolTip.delay: 600; ToolTip.text: qsTr("Settings")
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Settings")
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: root.headerLine }
    }

    // ---- The feed ----
    Flickable {
        id: flick
        anchors { top: header.bottom; left: parent.left; right: parent.right; bottom: parent.bottom }
        clip: true
        contentHeight: feedCol.height + 12 + 24
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        // Near the end: the next page.
        onContentYChanged: if (contentY + height > contentHeight - 600) root.load(true)
        readonly property real cardW: Math.max(320, Math.min(910, width - 28 - 148))
        Column {
            id: feedCol
            x: (flick.width - flick.cardW) / 2; y: root.inWindow ? 0 : 12
            width: flick.cardW
            spacing: 24
            // (A ListModel the pages are appended to: the cards already
            // shown, and a reply being written in one, stay as they are.)
            Repeater {
                id: cardsRepeater
                model: cardModel
                DiscoverCard { required property string json; required property int index; item: JSON.parse(json); position: index; width: flick.cardW }
            }
            // The end of the feed.
            Item {
                visible: root.ended && root.items.length > 0
                width: parent.width; height: visible ? 54 + 118 + 12 + 20 : 0
                Image {
                    asynchronous: true
                    x: (parent.width - 150) / 2; y: 54
                    width: 150; height: 118
                    source: visible ? "../assets/illustrations/discover-caught-up.svg" : ""
                    sourceSize: Qt.size(300, 236)
                }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter; y: 54 + 118 + 12
                    text: qsTr("You’re all caught up")
                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                    color: root.th.text
                }
            }
        }
    }
    // "New updates" (Teams' DiscoverSurfaceNewUpdatesButton): a Fluent
    // primary button (medium: 32 tall, 5 12 padding, at least 96 wide, the
    // 20 px ArrowSync 6 before "New updates" 14/20 semibold; the filled
    // glyph on hover) centred over the top of the feed, 10 down, fading in
    // over 400 ms. Shown while the feed isn't loading.
    Rectangle {
        id: newUpdates
        readonly property bool shown: root.hasNewUpdates && !root.loading && root.items.length > 0
        visible: shown || fadeIn.running
        onShownChanged: if (shown) fadeIn.restart()
        NumberAnimation { id: fadeIn; target: newUpdates; property: "opacity"; from: 0; to: 1; duration: 400 }
        anchors.horizontalCenter: flick.horizontalCenter
        y: flick.y + 10; z: 3
        // (12 padding inside a 1 px transparent border.)
        width: Math.max(96, nuRow.implicitWidth + 26); height: 32; radius: 4
        color: nuTap.pressed ? root.th.brandPressed
             : nuHover.hovered ? root.th.pick("#4F52B2", "#5B5FC7", "#1AEBFF")
             : root.th.brandFill
        Row {
            id: nuRow
            anchors.centerIn: parent
            spacing: 6
            FluentIcon {
                anchors.verticalCenter: parent.verticalCenter
                name: nuHover.hovered ? "arrow-sync-20-filled" : "arrow-sync-20"; size: 20
                color: root.th.onFill(newUpdates, root.th.textOnBrand)
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: qsTr("New updates")
                font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                lineHeight: 20; lineHeightMode: Text.FixedHeight
                color: root.th.onFill(newUpdates, root.th.textOnBrand)
            }
        }
        HoverHandler { id: nuHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { id: nuTap; onTapped: root.showNewUpdates() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("New updates")
        Accessible.onPressAction: root.showNewUpdates()
    }
    Column {
        visible: (root.loaded && root.items.length === 0 && !root.loading) || (root.failed && root.items.length === 0)
        anchors.centerIn: flick
        spacing: 12
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: root.failed ? qsTr("We ran into a problem getting your suggested posts.") : qsTr("No suggested posts at the moment.")
            font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
            color: root.th.text
        }
        Rectangle {
            id: retry
            visible: root.failed
            anchors.horizontalCenter: parent.horizontalCenter
            width: retryText.implicitWidth + 24; height: 32; radius: 4
            color: retryHover.hovered ? root.th.menuHover : root.cardFill
            border.color: retryHover.hovered ? root.th.strokeHover : root.th.stroke; border.width: 1
            Text { id: retryText; anchors.centerIn: parent; text: qsTr("Try again"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(retry, root.th.text) }
            HoverHandler { id: retryHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.load(false) }
            Accessible.role: Accessible.Button; Accessible.name: qsTr("Try again")
        }
    }
    BusyIndicator { anchors.centerIn: flick; running: root.loading && root.items.length === 0; visible: running }

    // ---- A card ----
    component DiscoverCard: Item {
        id: card
        /// The window's theme, typed: read it as card.th.<token> (TASK-0666).
        readonly property Theme th: theme
        BotCardActions { id: botCards; threadId: card.item.channel_id; chatApi: root.chatApi; appApi: root.appApi }
        property var item: ({})
        property int position: 0
        readonly property string key: item.channel_id + ";messageid=" + item.post_id
        readonly property var thread: root.threads[key] || []
        readonly property var post: thread.find(m => m.id === item.post_id) || null
        // (A send retried under one client message id shows once, as the
        // later copy: Teams keys messages by clientmessageid.)
        readonly property var replies: {
            const out = [], at = {}
            for (const m of thread) {
                // (A reply you deleted here stays as Teams' tombstone.)
                if (m.id === item.post_id || m.kind === "system") continue
                const k = m.client_message_id || m.id
                if (k in at) out[at[k]] = m
                else { at[k] = out.length; out.push(m) }
            }
            return out
        }
        readonly property var shownReplies: replies.length <= 3 ? replies : replies.slice(replies.length - 3)
        readonly property var hiddenAs: root.hiddenFor(item)
        readonly property string fb: root.feedback[item.feedback_id] || ""
        property bool replying: false
        /// Reply with quote's message ({message_id, sender_mri, sender_name, preview}).
        property var quote: null
        onReplyingChanged: if (!replying) quote = null
        height: hiddenAs ? hiddenCard.height : surface.height
        function openMenuForTest() { cardHost.openMessageMenu(post, card, false, 0, 50, "discover") }
        function closeMenuForTest() { cardHost.messageMenuNow().close() }
        /// Reply in thread, typed and sent as a person would.
        function replyForTest(t) { replying = true; replyInput.forceActiveFocus(); replyInput.text = t; replyInput.submit() }
        function menuItemsForTest() { return cardHost.messageMenuNow().items.map(i => i.separator ? "|" : i.label) }
        MessageHost {
            id: cardHost
            messages: card.thread
            isChannel: true
            chatId: card.item.channel_id
            teamId: card.item.team_group_id; teamName: card.item.team_name; chatName: root.channelName(card.item)
            discoverActions: true
            authorName: card.item.author_name || ""
            onDiscoverHide: kind => root.hide(card.item, kind)
            onReactRequested: (id, key, on) => Backends.chat.toggleReaction(id, key, on)
            onDeleteRequested: id => Backends.chat.deleteMessage(id)
            onQuoteRequested: m => { card.quote = { message_id: m.id, sender_mri: m.sender_mri || "", sender_name: m.sender || "", preview: m.quote_text || m.text || "" }; card.replying = true; replyInput.forceActiveFocus() }
        }
        // Hidden: Teams' blocked item (Teams web 2026-11-27): 57 tall,
        // padding 8 12 8 16; "This post has been hidden" (14/20 bold) over
        // what you won't see (12/17.1), Undo (96 x 32) at the end.
        FluentSurface {
            id: hiddenCard
            visible: !!card.hiddenAs
            width: parent.width; height: 57
            depth: 2; radius: 4; color: root.cardFill
            Column {
                x: 16; y: 9.9
                width: parent.width - 16 - undo.width - 24
                Text {
                    text: qsTr("This post has been hidden")
                    font.family: card.th.font; font.pixelSize: 14; font.weight: Font.Bold; lineHeight: 20; lineHeightMode: Text.FixedHeight
                    color: card.th.text
                }
                Text {
                    width: parent.width; elide: Text.ElideRight
                    // (The author's or channel's name in bold, as Teams'.)
                    textFormat: Text.StyledText
                    readonly property string who: card.hiddenAs ? "<b>" + card.th.esc(card.hiddenAs.name || "") + "</b>" : ""
                    text: !card.hiddenAs ? ""
                        : card.hiddenAs.kind === "AUTHOR" ? qsTr("You won't see posts from the") + " " + who + " " + qsTr("again in Discover.")
                        : card.hiddenAs.kind === "CHANNEL" ? qsTr("You won't see posts from the") + " " + who + " " + qsTr("channel again in Discover.")
                        : qsTr("You won't see this post again in Discover.")
                    font.family: card.th.font; font.pixelSize: 12; lineHeight: 17.14; lineHeightMode: Text.FixedHeight
                    color: card.th.text
                }
            }
            Rectangle {
                id: undo
                anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
                width: 96; height: 32; radius: 4
                color: undoHover.hovered ? card.th.menuHover : root.cardFill
                border.color: undoHover.hovered ? card.th.strokeHover : card.th.stroke; border.width: 1
                Text { anchors.centerIn: parent; text: qsTr("Undo"); font.family: card.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: card.th.onFill(undo, card.th.text) }
                HoverHandler { id: undoHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.undoHide(card.item) }
                Accessible.role: Accessible.Button; Accessible.name: qsTr("Undo")
            }
        }
        FluentSurface {
            id: surface
            visible: !card.hiddenAs
            width: parent.width; height: col.height
            depth: 2; radius: 4; color: root.cardFill
            Column {
                id: col
                width: parent.width
                // The card's header: why it's here, and Is this useful?
                Item {
                    width: parent.width; height: 32
                    Text {
                        x: 16; anchors.verticalCenter: parent.verticalCenter
                        width: feedbackRow.x - x - 8; elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: root.reasonText(card.item.reason)
                        font.family: card.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
                        color: card.th.textSecondary
                    }
                    Row {
                        id: feedbackRow
                        anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: card.fb === "" ? qsTr("Is this useful?") : card.fb === "tell" ? qsTr("Thanks for helping us improve!") : qsTr("Thanks for your feedback.")
                            font.family: card.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
                            color: card.th.text
                        }
                        Repeater {
                            model: card.fb === "" ? [{ key: "yes", label: qsTr("Yes") }, { key: "no", label: qsTr("No") }]
                                : card.fb === "no" ? [{ key: "tell", label: qsTr("Tell us why") }] : []
                            // (Teams: #5B5FC7 / #7F85F5 / yellow, the same on
                            // hover; in High contrast hover fills it #1AEBFF.)
                            Text {
                                id: fbButton
                                required property var modelData
                                anchors.verticalCenter: parent ? parent.verticalCenter : undefined
                                leftPadding: 4; rightPadding: 4
                                textFormat: Text.PlainText
                                text: modelData.label
                                font.family: card.th.font; font.pixelSize: 12; lineHeight: 18; lineHeightMode: Text.FixedHeight
                                color: card.th.highContrast && fbHover.hovered ? "#000000" : card.th.pick("#5B5FC7", "#7F85F5", "#FFFF00")
                                Rectangle { z: -1; anchors.fill: parent; visible: card.th.highContrast && fbHover.hovered; color: card.th.hcHighlight; radius: 2 }
                                HoverHandler { id: fbHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler {
                                    onTapped: {
                                        if (fbButton.modelData.key === "tell") { const f = Object.assign({}, root.feedback); f[card.item.feedback_id] = "tell"; root.feedback = f; root.tellUsWhy() }
                                        else root.sendFeedback(card.item, fbButton.modelData.key === "yes")
                                    }
                                }
                                Accessible.role: Accessible.Button
                                Accessible.name: modelData.key === "tell" ? qsTr("Thanks for your feedback.") + " " + modelData.label : qsTr("Is this useful?") + " " + modelData.label
                            }
                        }
                    }
                    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: root.cardHeaderLine }
                }
                // The post.
                Item {
                    id: postItem
                    width: parent.width
                    readonly property var m: card.post
                    readonly property bool editing: !!m && cardHost.editingId === m.id
                    height: !m ? 64 : postBody.y + postBody.height + 17 + 26 + 6
                    Avatar {
                        x: 18; y: 16; size: 32
                        name: postItem.m ? postItem.m.sender || card.item.author_name : card.item.author_name || ""
                        photoId: postItem.m ? postItem.m.sender_mri : (card.item.author_id ? "8:orgid:" + card.item.author_id : "")
                        opensProfile: true
                    }
                    Row {
                        x: 60; y: 14
                        spacing: 10
                        Text {
                            textFormat: Text.PlainText
                            text: postItem.m ? postItem.m.sender || card.item.author_name : (card.item.author_name || (card.thread.length ? "" : qsTr("Loading…")))
                            font.family: card.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                            color: card.th.text
                        }
                        Text {
                            visible: !!postItem.m
                            y: 2
                            textFormat: Text.PlainText
                            text: postItem.m ? cardHost.conversationStamp(postItem.m.time) : ""
                            font.family: card.th.font; font.pixelSize: 12; lineHeight: 17.14; lineHeightMode: Text.FixedHeight
                            color: card.th.textSecondary
                        }
                        Text {
                            visible: !!postItem.m && postItem.m.edited === true
                            y: 2
                            text: qsTr("Edited")
                            font.family: card.th.font; font.pixelSize: 12; lineHeight: 17.14; lineHeightMode: Text.FixedHeight
                            color: card.th.textSecondary
                        }
                    }
                    // The team › channel, which opens the channel.
                    Row {
                        id: where
                        x: 60; y: 34
                        Text {
                            rightPadding: 6
                            textFormat: Text.PlainText
                            text: card.item.team_name || ""
                            font.family: card.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
                            font.underline: whereHover.hovered
                            color: card.th.textStrong
                        }
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "chevron-right-12"; size: 10; color: card.th.textStrong }
                        Text {
                            leftPadding: 6; rightPadding: 6
                            textFormat: Text.PlainText
                            text: root.channelName(card.item)
                            font.family: card.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
                            font.underline: whereHover.hovered
                            color: card.th.textStrong
                        }
                        HoverHandler { id: whereHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.openChannel(card.item.channel_id, root.channelName(card.item)) }
                        Accessible.role: Accessible.Link
                        Accessible.name: (card.item.team_name || "") + ", " + root.channelName(card.item)
                    }
                    Text {
                        id: postSubject
                        visible: !!postItem.m && !!postItem.m.subject
                        x: 18; y: 64; width: card.width - 36
                        wrapMode: Text.Wrap; bottomPadding: 16
                        textFormat: Text.PlainText
                        text: postItem.m ? postItem.m.subject || "" : ""
                        font.family: card.th.font; font.pixelSize: 18; font.weight: Font.DemiBold
                        lineHeight: 25.7; lineHeightMode: Text.FixedHeight
                        color: card.th.text
                        Accessible.role: Accessible.Heading
                    }
                    PostBody {
                        id: postBody
                        actions: botCards; postId: card.item.post_id
                        onOpenImage: (list, i) => root.openImage(list, i, postItem.m)
                        visible: !!postItem.m
                        x: 18; y: 64 + (postSubject.visible ? postSubject.height : 0); width: card.width - 36
                        message: postItem.m
                    }
                    ReactionSummary {
                        visible: !!postItem.m
                        x: 18; y: postBody.y + postBody.height + 17
                        host: cardHost
                        addWhenEmpty: true
                        messageId: postItem.m ? postItem.m.id : ""
                        reactions: postItem.m ? (postItem.m.reactions || []) : []
                    }
                    HoverHandler { id: postHover }
                    HoverBar {
                        id: postBar
                        visible: !!postItem.m && !postItem.m.deleted
                            && (postHover.hovered || postBar.hovered || cardHost.menuOpenFor(postItem.m.id, "discover"))
                        host: cardHost
                        message: postItem.m || ({})
                        context: "discover"
                        acts: []
                        x: HoverPlace.barX(0, card.width - 10, width, card.width); y: 11; z: 5
                    }
                    TapHandler {
                        acceptedButtons: Qt.RightButton
                        enabled: !!postItem.m
                        onTapped: point => cardHost.openMessageMenu(postItem.m, postItem, true, point.position.x, point.position.y, "discover")
                    }
                }
                // Its replies (the last three).
                Item {
                    visible: card.shownReplies.length > 0
                    width: parent.width
                    height: visible ? replyCol.height + 8 : 0
                    Rectangle { width: parent.width; height: 1; color: root.cardLine }
                    Column {
                        id: replyCol
                        y: 1 + 8
                        width: parent.width
                        Repeater {
                            model: card.shownReplies
                            Item {
                                id: rep
                                required property var modelData
                                required property int index
                                // Teams groups a run of replies from one person (no
                                // second picture and name).
                                // A tombstone has neither either (Teams).
                                readonly property bool cont: modelData.deleted === true || (index > 0 && card.shownReplies[index - 1].sender_mri === modelData.sender_mri)
                                width: card.width
                                height: (cont ? 0 : 20) + repBody.height + ((modelData.reactions || []).length > 0 ? 8 + 26 : 0) + (cont ? 8 : 12)
                                Avatar {
                                    visible: !rep.cont
                                    x: 18; y: 0; size: 20
                                    name: rep.modelData.sender || ""; photoId: rep.modelData.sender_mri || ""
                                    opensProfile: true
                                }
                                Row {
                                    visible: !rep.cont
                                    x: 50; y: 1.4
                                    spacing: 8
                                    Text { textFormat: Text.PlainText; text: rep.modelData.sender || ""; font.family: card.th.font; font.pixelSize: 12; lineHeight: 17.14; lineHeightMode: Text.FixedHeight; color: card.th.text }
                                    Text { textFormat: Text.PlainText; text: cardHost.conversationStamp(rep.modelData.time); font.family: card.th.font; font.pixelSize: 12; lineHeight: 17.14; lineHeightMode: Text.FixedHeight; color: card.th.textSecondary }
                                    Text { visible: rep.modelData.edited === true; text: qsTr("Edited"); font.family: card.th.font; font.pixelSize: 12; lineHeight: 17.14; lineHeightMode: Text.FixedHeight; color: card.th.textSecondary }
                                }
                                PostBody {
                                    id: repBody
                                    actions: botCards; postId: card.item.post_id
                                    onOpenImage: (list, i) => root.openImage(list, i, rep.modelData)
                                    x: 50; y: rep.cont ? 0 : 20; width: card.width - 70
                                    message: rep.modelData
                                }
                                // Your reply deleted here: Undo 4 after the tombstone
                                // (Teams: 14/20 semibold, underlined, #4F52B2).
                                TextMetrics { id: tombMetrics; font.family: card.th.font; font.pixelSize: card.th.base; font.italic: true; text: qsTr("This message has been deleted.") }
                                Text {
                                    visible: rep.modelData.deleted === true && rep.modelData.undoable === true
                                    x: repBody.x + tombMetrics.advanceWidth + 4; y: repBody.y
                                    text: qsTr("Undo")
                                    font.family: card.th.font; font.pixelSize: card.th.base; font.weight: Font.DemiBold; font.underline: true
                                    lineHeight: 20; lineHeightMode: Text.FixedHeight
                                    color: card.th.brandLink
                                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: Backends.chat.undoDeleteMessage(rep.modelData.id) }
                                    Accessible.role: Accessible.Button
                                    Accessible.name: qsTr("Undo")
                                }
                                ReactionSummary {
                                    visible: (rep.modelData.reactions || []).length > 0
                                    x: 50; y: repBody.y + repBody.height + 8
                                    host: cardHost
                                    messageId: rep.modelData.id
                                    reactions: rep.modelData.reactions || []
                                }
                                HoverHandler { id: repHover }
                                HoverBar {
                                    id: repBar
                                    visible: !rep.modelData.deleted && (repHover.hovered || repBar.hovered || cardHost.menuOpenFor(rep.modelData.id, "reply"))
                                    host: cardHost
                                    message: rep.modelData
                                    context: "reply"
                                    acts: rep.modelData.mine ? [] : [{ key: "reply", icon: "quote-reply-20", tip: qsTr("Reply with quote") }]
                                    x: HoverPlace.barX(0, rep.width - 10, width, rep.width); y: -3.7 - height; z: 5
                                }
                            }
                        }
                    }
                }
                // Reply in thread, and the reply box.
                Item {
                    width: parent.width
                    height: card.replying ? Math.max(46, replyInput.contentHeight + 22) + 12 + (card.quote ? 32 : 0) : 48
                    Rectangle { width: parent.width; height: 1; color: root.cardLine }
                    Avatar {
                        x: 18; y: card.replying ? (parent.height - height) / 2 : 17.5
                        size: 20; name: root.myName || qsTr("You"); photoId: "me"
                    }
                    // (Hovered: brand; in High contrast its 22 px button
                    // across the card fills #1AEBFF under black text.)
                    Rectangle {
                        visible: !card.replying && card.th.highContrast && replyHover.hovered
                        x: 48; y: 15.6; width: card.width - 48 - 20; height: 22; radius: 2
                        color: card.th.hcHighlight
                    }
                    Text {
                        visible: !card.replying
                        x: 48; y: 16.6
                        text: qsTr("Reply in thread")
                        font.family: card.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; lineHeight: 20; lineHeightMode: Text.FixedHeight
                        color: !replyHover.hovered ? card.th.textSecondary : card.th.highContrast ? "#000000" : card.th.brand
                    }
                    MouseArea {
                        id: replyHoverArea
                        visible: !card.replying
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: { card.replying = true; replyInput.forceActiveFocus() }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Reply in thread")
                    }
                    HoverHandler { id: replyHover }
                    // Reply with quote: the quoted message over the box, with
                    // its dismiss.
                    Rectangle {
                        id: quoteStrip
                        visible: card.replying && !!card.quote
                        x: 48; y: 6; width: card.width - 48 - 18; height: 28; radius: 4
                        color: card.th.pick("#F5F5F5", "#1F1F1F", "#000000")
                        Rectangle { width: 3; height: parent.height; radius: 1.5; color: card.th.textTertiary }
                        Text {
                            x: 12; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 12 - 32
                            elide: Text.ElideRight
                            textFormat: Text.PlainText
                            text: card.quote ? (card.quote.sender_name ? card.quote.sender_name + ": " : "") + String(card.quote.preview || "").replace(/\s+/g, " ") : ""
                            font.family: card.th.font; font.pixelSize: 12; color: card.th.textSecondary
                        }
                        Rectangle {
                            id: quoteClose
                            anchors.right: parent.right; anchors.rightMargin: 4; anchors.verticalCenter: parent.verticalCenter
                            width: 24; height: 24; radius: 4
                            color: qch.hovered ? card.th.hover : "transparent"
                            FluentIcon { anchors.centerIn: parent; name: "dismiss-16"; size: 16; color: card.th.onFill(quoteClose, card.th.textStrong) }
                            HoverHandler { id: qch; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: card.quote = null }
                            Accessible.role: Accessible.Button; Accessible.name: qsTr("Remove quote")
                        }
                    }
                    Rectangle {
                        visible: card.replying
                        x: 48; anchors.verticalCenter: parent.verticalCenter; anchors.verticalCenterOffset: card.quote ? 16 : 0
                        width: card.width - 48 - 18; height: Math.max(46, replyInput.contentHeight + 22)
                        radius: 6
                        color: card.th.input
                        border.color: card.th.divider
                        Rectangle {
                            anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: 2; radius: 1
                            color: replyInput.activeFocus ? card.th.brand : "transparent"
                        }
                        TextArea {
                            id: replyInput
                            anchors { left: parent.left; right: sendReply.left; verticalCenter: parent.verticalCenter; leftMargin: 8 }
                            placeholderText: qsTr("Reply in thread")
                            placeholderTextColor: card.th.textSecondary
                            font.family: card.th.font; font.pixelSize: card.th.base
                            color: card.th.text
                            wrapMode: TextArea.Wrap
                            background: Item {}
                            function submit() {
                                const t = getText(0, length).trim()
                                if (!t) return
                                const esc = card.th.esc(t).replace(/\n/g, "<br>")
                                // Nothing staged by another conversation's send (a link
                                // preview, an app card, a Loop) goes with it.
                                Backends.chat.setNextUrlPreview(""); Backends.chat.setNextAppCard(""); Backends.chat.setNextLoop("")
                                // The backend's check, the one the reply's send makes
                                // (maxMessageContentSize): refused, the reply stays.
                                const refused = Backends.chat.sendRefusal("reply", "<p>" + esc + "</p>", "[]", "", "", "")
                                if (refused) { Backends.core.showToast(refused, "error"); return }
                                Backends.chat.sendThreadReply(card.item.channel_id, card.item.post_id, "<p>" + esc + "</p>", "[]", card.quote ? JSON.stringify(card.quote) : "", false)
                                text = ""
                                card.replying = false
                                // (Teams then focuses Reply in thread.)
                                replyHoverArea.forceActiveFocus()
                            }
                            Keys.onReturnPressed: e => { if (e.modifiers & Qt.ShiftModifier) e.accepted = false; else submit() }
                            Keys.onEscapePressed: { text = ""; card.replying = false }
                            Accessible.name: qsTr("Reply in thread")
                        }
                        Rectangle {
                            id: sendReply
                            anchors { right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter }
                            width: 32; height: 32; radius: card.th.radius
                            color: srh.hovered ? card.th.rowHover : "transparent"
                            FluentIcon {
                                anchors.centerIn: parent
                                name: replyInput.length > 0 ? "send-20-filled" : "send-20"; size: 20
                                color: card.th.onFill(sendReply, replyInput.length > 0 ? card.th.brand : card.th.textStrong)
                            }
                            HoverHandler { id: srh; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: replyInput.submit() }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Send reply")
                        }
                    }
                }
            }
        }
        Accessible.role: Accessible.Grouping
        Accessible.name: qsTr("Post by %1").arg(card.item.author_name || "")
    }

    // ---- Settings (Teams' discover-surface-up-dialog): what you've left out ----
    Popup {
        id: settings
        property var list: []
        property bool loading: false
        property bool failed: false
        /// Removed in this visit (shown as "{name} Removed").
        property var removed: ({})
        function start() {
            list = []; removed = ({}); loading = true; failed = false
            open()
            Backends.chat.channelAction("discover-excluded", "", "", "")
        }
        // (Teams web 2026-11-27: 600 wide, padding 32, radius 8; "Don't show
        // post from" 20/28 semibold with Close at its end; the text 15
        // under it, 14/20.)
        anchors.centerIn: Overlay.overlay
        modal: true; width: 600; padding: 32
        background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
        readonly property var channels: list.filter(e => e.kind === "CHANNEL")
        readonly property var people: list.filter(e => e.kind === "AUTHOR")
        /// An excluded channel's team and name ({team, teamId, channel}).
        function channelOf(e) {
            const m = /^uri:\/\/channel\/[^/]+\/(.+)$/.exec(e.id || "")
            const id = m ? m[1] : ""
            for (const t of root.teams) { const c = (t.channels || []).find(c => c.id === id); if (c) return { team: t.name || "", teamId: t.id, channel: c.name } }
            return { team: "", teamId: "", channel: id }
        }
        contentItem: Column {
            spacing: 0
            Item {
                width: parent.width; height: 32
                Text {
                    y: 2
                    text: qsTr("Don't show post from")
                    font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; lineHeight: 28; lineHeightMode: Text.FixedHeight
                    color: root.th.text
                    Accessible.role: Accessible.Heading
                }
                Rectangle {
                    id: closeSettings
                    anchors.right: parent.right; width: 32; height: 32; radius: 4; y: 0
                    color: closeHover.hovered ? root.th.hover : "transparent"
                    FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(closeSettings, root.th.textStrong) }
                    HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: settings.close() }
                    Accessible.role: Accessible.Button; Accessible.name: qsTr("Close")
                }
            }
            Item { width: 1; height: 8 + 15 }
            Text {
                visible: settings.failed
                width: parent.width; wrapMode: Text.Wrap
                text: qsTr("We ran into a problem getting your settings.")
                font.family: root.th.font; font.pixelSize: 14; color: root.th.text
            }
            Text {
                visible: !settings.loading && !settings.failed && settings.list.length === 0
                width: parent.width; wrapMode: Text.Wrap
                text: qsTr("You haven't specified anything. Go to post options to specify if you are not interested in a post.")
                font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
            }
            // The lists scroll inside the window's height.
            Flickable {
                visible: settings.list.length > 0
                width: parent.width
                height: !visible ? 0 : Math.min(groups.height, Math.max(120, (Overlay.overlay ? Overlay.overlay.height : 600) - 64 - 32 - 23 - 48))
                contentHeight: groups.height
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                Column {
                    id: groups
                    width: parent.width
                    // Teams' accordion (discover-user-pref-accordion, Teams web
                    // 2026-11-27): "People (N)" and "Channels (N)" (14/600 after
                    // a 20 px caret, 30 tall), each open with its list 10 in:
                    // rows 48 tall, the picture (32; a team's square, radius 4),
                    // the team's name over the channel's (14/20, the channel
                    // light) or the person's name, and Remove (a 32 px dismiss)
                    // at the end. Removed rows leave the list.
                    Repeater {
                        model: [{ key: "people", title: qsTr("People (%1)").arg(settings.people.filter(e => !settings.removed[e.id]).length), rows: settings.people },
                                { key: "channels", title: qsTr("Channels (%1)").arg(settings.channels.filter(e => !settings.removed[e.id]).length), rows: settings.channels }]
                        Column {
                            id: group
                            required property var modelData
                            property bool open: true
                            width: parent.width
                            Item {
                                width: parent.width; height: 30
                                FluentIcon { x: 0; anchors.verticalCenter: parent.verticalCenter; name: "caret-down-20-filled"; size: 20; color: root.th.text; rotation: group.open ? 0 : -90 }
                                Text {
                                    x: 20; anchors.verticalCenter: parent.verticalCenter
                                    textFormat: Text.PlainText
                                    text: group.modelData.title
                                    font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text
                                }
                                HoverHandler { cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: group.open = !group.open }
                                Accessible.role: Accessible.Button
                                Accessible.name: group.modelData.title
                            }
                            Repeater {
                                model: group.open ? group.modelData.rows.filter(e => !settings.removed[e.id]) : []
                                Item {
                                    id: pref
                                    required property var modelData
                                    readonly property bool channel: modelData.kind === "CHANNEL"
                                    readonly property var where: channel ? settings.channelOf(modelData) : null
                                    readonly property string label: channel ? (where ? where.channel : "") : modelData.name
                                    x: 10; width: group.width - 10; height: 48
                                    Avatar {
                                        x: 0; y: 8; size: 32; square: pref.channel
                                        name: pref.channel ? (pref.where ? pref.where.team : "") : pref.modelData.name || ""
                                        initialsText: pref.channel && pref.where ? pref.where.team.split(/\s+/).filter(w => w).slice(0, 2).map(w => w[0]).join("").toUpperCase() : ""
                                        photoId: pref.channel ? (pref.where ? "team:" + pref.where.teamId : "") : pref.modelData.id
                                    }
                                    Column {
                                        x: 42; anchors.verticalCenter: parent.verticalCenter
                                        width: parent.width - 42 - 40
                                        Text {
                                            visible: pref.channel
                                            width: parent.width; elide: Text.ElideRight
                                            textFormat: Text.PlainText
                                            text: pref.where ? pref.where.team : ""
                                            font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
                                        }
                                        Text {
                                            width: parent.width; elide: Text.ElideRight
                                            textFormat: Text.PlainText
                                            text: pref.label
                                            font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                                            font.weight: pref.channel ? Font.ExtraLight : Font.Normal
                                            color: root.th.text
                                        }
                                    }
                                    Rectangle {
                                        id: prefButton
                                        anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                                        width: 32; height: 32; radius: 4
                                        color: prefHover.hovered ? root.th.hover : "transparent"
                                        FluentIcon { anchors.centerIn: parent; name: prefHover.hovered ? "dismiss-20-filled" : "dismiss-20"; size: 20; color: root.th.onFill(prefButton, root.th.textStrong) }
                                        HoverHandler { id: prefHover; cursorShape: Qt.PointingHandCursor }
                                        TapHandler {
                                            onTapped: {
                                                const id = pref.modelData.id
                                                const r = Object.assign({}, settings.removed); r[id] = true; settings.removed = r
                                                root.sendPref("discover-include", { kind: pref.modelData.kind, id: id, name: pref.modelData.name || "" },
                                                              () => { var b = Object.assign({}, settings.removed); delete b[id]; settings.removed = b })
                                            }
                                        }
                                        Accessible.role: Accessible.Button
                                        Accessible.name: qsTr("Remove %1").arg(pref.label)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
