pragma ComponentBehavior: Bound
// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls.Basic
import com.ost.desktop
import "chat_page.js" as ChatPage
import "chat_nav.js" as ChatNav

// The Chat pane, laid out as Teams desktop's (measured from its DOM at 1x;
// spec docs/spec/chat-list-and-header.md):
// - the header, then the filter pills (Unread, Channels, Chats, Meeting
//   chats, Unmuted, Communities, in Teams' order; Unread combines with one
//   category; pills that don't fit go to a second row behind "More
//   filters", the chosen ones stay in the first);
// - the sections from the server (Teams' conversation folders), in its
//   order with its expanded state: Quick views, Favorites, your own
//   sections, Chats, Teams and channels, Communities;
// - only the channels you show; unread names in bold (a team only while
//   collapsed); "New" on teams and channels you haven't opened;
// - a chat's ··· / right-click menu as Teams' (Mark as read/unread, Move
//   to section ▸, Remove from section, Mute, Copy link, Leave, Hide).
Rectangle {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// The chat backend and the app's (the Backends registry's, typed).
    readonly property ChatBackend backendRef: Backends.chat
    readonly property Backend appBackend: Backends.core
    property var chats: []
    property var teams: []
    property string currentId
    /// Chat ids with an unsent draft (Quick views > Drafts).
    property var draftIds: []
    property bool draftsOpen: false
    /// Quick views > Mentions: shown once someone has @mentioned you.
    property bool hasMentions: false
    property bool mentionsOpen: false
    /// Quick views ▸ Followed threads / Saved ("followed", "saved" or "").
    property string quickOpen: ""
    // ---- A personal account's list (Teams free on testpc2, 2026-11-28):
    // no Quick views, Teams and channels or Communities; the pills Unread,
    // Meeting chats and Unmuted; chat requests (chats from people you
    // haven't talked to) behind one "Requests" row above Favorites (Teams'
    // mail icon, bold with a count while any is unread), which opens them
    // (RequestsView). A request is listed in Chats too only when you had
    // accepted that chat before (`requestListed`: the other person deleted
    // you, then wrote), with "New message" for its last message (bold while
    // unread, as any chat).
    readonly property bool personal: root.appBackend.personalAccount
    property bool requestsOpen: false
    signal openRequests()
    readonly property var requests: personal ? chats.filter(c => c.request && !c.isSelf) : []
    readonly property int requestsUnread: requests.filter(c => c.unread).length
    // ---- Quick views' rows (Teams' slice providers, read from Teams
    // 26304's worker; docs/spec/chat-list-and-header.md §3) ----
    // Teams hides a slice whose activityCount is 0: Mentions and Followed
    // threads count their items, Saved is 1 once you've saved a message,
    // Drafts is always 1 (listed even with nothing pending) and Discover
    // always 1 where the view shows channels. A slice is bold while its
    // unreadCount is above 0 (never Reminders), and Mentions, tag mentions
    // and Followed threads show that count in a badge (live flags
    // enableBadgingVNextBadgeCountChanges and …ForFollowedThreads).
    /// Unread mentions (Teams' mentions slice unreadCount).
    property int mentionsUnread: 0
    /// Followed threads: how many, and how many with unread replies.
    property int followedCount: 0
    property int followedUnread: 0
    /// Saved messages.
    property int savedCount: 0
    /// Followed threads and Saved as the list counts them, loaded at sign-in
    /// and whenever Teams pushes a change to 48:threads or 48:saved.
    function loadQuickCounts() {
        if (!root.appBackend.signedIn) return
        root.backendRef.channelAction("quick-followed", "", "", "")
        root.backendRef.channelAction("quick-saved", "", "", "")
    }
    Connections {
        target: root.backendRef
        function onQuickViewsVersionChanged() { root.loadQuickCounts() }
    }
    onQuickOpenChanged: { loadQuickCounts(); if (quickOpen) communityOpen = "" }
    // Once the teams are known (a followed thread counts only where its
    // channel is), and again a little later if the service didn't answer.
    property bool quickCountsTeams: false
    onTeamsChanged: if (!quickCountsTeams && teams.length > 0) { quickCountsTeams = true; loadQuickCounts() }
    Timer { id: quickRetry; interval: 15000; onTriggered: root.loadQuickCounts() }
    property int quickRetries: 0
    signal openQuick(string kind)
    /// Your reminders (root.backendRef.remindersJson), for Quick views ▸ Reminders.
    readonly property var reminders: { try { return JSON.parse(root.backendRef.remindersJson || "[]") } catch (e) { return [] } }
    property bool remindersSeen: Backends.settings.setting("remindersSliceSeen") === "true"
    Connections {
        target: root
        function onOpenQuick(kind) { if (kind === "reminders" && !root.remindersSeen) { root.remindersSeen = true; Backends.settings.setSetting("remindersSliceSeen", "true") } }
    }
    signal openMentions()
    signal chatSelected(string id, string name)
    // ---- Keyboard (Teams' list is a Fluent tree: role tree, measured on
    // Teams web 2026-12-09, whose simple-collab-app is Teams desktop's;
    // docs/spec/chat-list-and-header.md §5.1) ----
    // Up / Down move a focus ring (2 px NeutralForeground1, radius 4)
    // through every row shown: Copilot, the section headers (level 1),
    // their quick views, chats, teams and communities (level 2), a team's
    // channels (level 3), See more and the link rows. Home / End go to the
    // first / last row, a letter to the next row whose name starts with it.
    // Left folds an open section or team, else goes to the row's parent;
    // Right unfolds a folded one, else moves to the row's ··· if it has one
    // (Enter, Space or Down open its menu; Left or Esc go back to the row). A chat,
    // channel, quick view or community opens 200 ms after the focus lands
    // on it (Teams' focus follows selection), unless Settings ▸ General ▸
    // "Use Enter or Spacebar to show content" is on. Enter opens it and puts
    // the focus in its message box, Space on its newest message; on a
    // section or team they fold it. Ctrl+Enter opens a chat or channel in a
    // new window (Teams' PopoutSelectedItem), as a double-click does.
    // Shift+F10 opens the row's menu. Alt+Shift+Up / Down (Ctrl optional)
    // pick the row up and move it (Teams' keyboard drag, see kbStart).
    property bool enterToOpen: false
    property string focusId: ""
    /// The keyboard is on the focused row's ··· (Right from the row).
    property bool focusOnMore: false
    /// The ring shows while you use the keyboard (not after a click).
    property bool keyboardNav: false
    /// Enter / Space opened a conversation: the focus goes to its message
    /// box / its newest message (Main hands these to the conversation).
    signal focusComposeRequested()
    signal focusMessagesRequested()
    /// The focus ring on this row / on its ···; a row the keyboard is on
    /// shows its ··· as hover does.
    function ringOn(id) { return root.activeFocus && root.keyboardNav && root.focusId === id && !root.focusOnMore }
    function moreRingOn(id) { return root.activeFocus && root.keyboardNav && root.focusId === id && root.focusOnMore }
    function kbOn(id) { return root.activeFocus && root.keyboardNav && root.focusId === id }
    /// Fluent's colorStrokeFocus2 (Teams desktop's tree item outline:
    /// 2 px solid #000000, radius 4; white in Dark, Highlight #1AEBFF in
    /// High contrast, Teams 26334 on testpc2).
    readonly property color ringColor: root.th.pick("#000000", "#FFFFFF", root.th.hcHighlight)
    // A team's open state: the server's (CSA isCollapsed), or what you set.
    property var teamOpenSet: ({})
    function teamOpen(t) { const o = root.teamOpenSet[t.id]; return o === undefined ? t.expanded !== false : o }
    // Folding or unfolding a team is saved on the server as Teams does
    // (the team's `collapsed` property; read back as its isCollapsed), 500
    // ms after the last change; a failure says "We couldn't collapse the
    // team." / "We couldn't expand the team."
    function setTeamOpen(t, open) {
        const m = Object.assign({}, root.teamOpenSet); m[t.id] = open; root.teamOpenSet = m
        const p = Object.assign({}, root.teamOpenPending); p[t.thread_id || t.id] = !open; root.teamOpenPending = p
        teamSave.restart()
    }
    property var teamOpenPending: ({})
    property var teamSaveSent: ({})
    Timer {
        id: teamSave; interval: 500
        onTriggered: {
            const p = root.teamOpenPending
            root.teamOpenPending = ({})
            const sent = Object.assign({}, root.teamSaveSent)
            for (const thread in p) if (thread) sent[thread] = p[thread]
            root.teamSaveSent = sent
            for (const thread in p) if (thread) root.backendRef.channelAction("team-collapsed", "", thread, p[thread] ? "true" : "false")
        }
    }
    Connections {
        target: root.backendRef
        function onChannelActionResultChanged() {
            const r = JSON.parse(root.backendRef.channelActionResult || "{}")
            // (Only this list's own: a popped-out list has its own. Done
            // with once its outcome is in.)
            if (r.op !== "team-collapsed" || !(r.channel in root.teamSaveSent)) return
            const collapsed = root.teamSaveSent[r.channel] === true
            const left = Object.assign({}, root.teamSaveSent); delete left[r.channel]; root.teamSaveSent = left
            if (r.ok) return
            root.appBackend.showToast(collapsed ? qsTr("We couldn't collapse the team.") : qsTr("We couldn't expand the team."), "error")
            // (Back as the server has it.)
            const t = root.teams.find(x => x.thread_id === r.channel)
            if (t) { const m = Object.assign({}, root.teamOpenSet); delete m[t.id]; root.teamOpenSet = m }
        }
    }
    function sectionKey(f) { return f.id || f.kind }
    /// The rows the keyboard goes through, in order: {id, kind, label,
    /// level, parent, open (branches), …}.
    readonly property var navLabels: ({ copilot: qsTr("Copilot"), requests: qsTr("Requests"), seeMore: qsTr("See more", "simpleCollab:k3rdi2nfu"),
                                        seeAllTeams: qsTr("See all your teams"), seeAllChannels: qsTr("See all channels"), joinCommunities: qsTr("Join communities"), newMessage: qsTr("New message") })
    readonly property var navItems: ChatNav.rows({ showCopilot: root.showCopilot, pane: root.pane, personal: root.personal, hasRequests: root.requests.length > 0,
                                                   filtered: root.filtered, sections: root.sections, teamsFolded: root.teamsFolded, labels: root.navLabels,
                                                   sectionKey: f => root.sectionKey(f), folderTitle: f => root.folderTitle(f), teamOpen: t => root.teamOpen(t) })
    function navItem(id) { return root.navItems.find(x => x.id === id) || null }
    /// A channel row's place in the keyboard's rows: its id under its team,
    /// "{id}@{section}" in a section.
    function channelNavId(id, folder) { return ChatNav.channelNavId(id, folder ? root.sectionKey(folder) : "") }
    /// Where the keyboard starts: the focused row, else the open one.
    function navStart() {
        const items = root.navItems
        let i = items.findIndex(x => x.id === root.focusId)
        if (i < 0 && root.currentId) i = items.indexOf(root.rowOf(root.currentId))
        if (i < 0 && root.openSlice) i = items.findIndex(x => x.id === "slice:" + root.openSlice)
        return i
    }
    function moveFocus(step) {
        const items = root.navItems
        if (items.length === 0) return
        const i = root.navStart()
        root.focusAt(i < 0 ? (step > 0 ? 0 : items.length - 1) : Math.max(0, Math.min(items.length - 1, i + step)), true)
    }
    /// Put the ring on row i; `follow`: open it after Teams' 200 ms.
    function focusAt(i, follow) {
        const items = root.navItems
        if (i < 0 || i >= items.length) return
        root.keyboardNav = true
        root.focusOnMore = false
        root.focusId = items[i].id
        if (!root.activeFocus) root.forceActiveFocus()
        root.revealRow(root.focusId)
        followTimer.stop()
        if (follow && !root.enterToOpen && root.opensOnFocus(items[i])) followTimer.restart()
    }
    function opensOnFocus(it) { return ["chat", "channel", "slice", "community", "copilot", "requests"].indexOf(it.kind) >= 0 }
    Timer { id: followTimer; interval: 200; onTriggered: { const it = root.navItem(root.focusId); if (it && root.activeFocus) root.openNav(it, "") } }
    function revealRow(id) {
        const row = root.rowsForTest[id]
        if (!row || !row.visible) return
        const y = row.mapToItem(listCol, 0, 0).y
        if (y < list.contentY) list.contentY = y
        else if (y + row.height > list.contentY + list.height) list.contentY = y + row.height - list.height
    }
    /// Open (or fold) a row; then "compose" or "messages" moves the focus
    /// into the conversation (Teams' Enter and Space).
    function openNav(it, then) {
        if (!it) return
        switch (it.kind) {
        case "chat": case "channel":
            root.noteKeep(it.cid)
            if (it.cid !== root.currentId || root.openSlice || root.copilotOpen || root.composing || root.yourTeamsOpen || root.communityOpen || root.requestsOpen) root.chatSelected(it.cid, it.label)
            if (then === "compose") root.focusComposeRequested()
            else if (then === "messages") root.focusMessagesRequested()
            break
        case "slice": root.openSliceKey(it.slice); break
        case "community": root.openCommunity(it.community); break
        case "copilot": root.openCopilot(); break
        case "requests": root.openRequests(); break
        case "seeMore": root.seeMore(it.seeMore); break
        case "seeAllTeams": root.openYourTeams(); break
        case "seeAllChannels": root.manageTeam(it.team.id); break
        case "joinCommunities": root.openCommunities(); break
        case "newMessage": root.openComposing(); break
        case "section": case "team": root.toggleNav(it); break
        }
    }
    function openFocused() { root.openNav(root.navItem(root.focusId), "") }
    /// The keyboard back on the open row (Esc from a message, Teams).
    function focusCurrentRow() {
        const row = root.currentId ? root.rowOf(root.currentId) : null
        const id = row ? row.id : root.openSlice ? "slice:" + root.openSlice : ""
        root.focusId = id
        root.focusOnMore = false
        root.keyboardNav = true
        root.forceActiveFocus()
        if (id) root.revealRow(id)
    }
    function openSliceKey(k) {
        root.sliceNavigated(k)
        if (k === "mentions") root.openMentions(); else if (k === "drafts") root.openDrafts(); else root.openQuick(k)
    }
    // ---- Quick views' rows (Teams' slices, shared worker 26304) ----
    // Each slice's id in the Quick views folder, its Show choices
    // (selectedGesture: AlwaysShowWhenNonEmpty, ShowIfUnread, Hide) and
    // Teams' New badge: on a slice not exempt (Discover, Followed threads,
    // Mentions, Saved: quickViewsNewBadgeExemptSlices) until you first open
    // it (firstNavAt), for 14 days after it was first seen
    // (quickViewsNewBadgeThresholdInDays).
    readonly property var sliceIds: ({ mentions: "slice-activities-mentions", followed: "slice-activities-replies", discover: "slice-discover",
                                       drafts: "slice-drafts", reminders: "slice-reminders", saved: "slice-saved" })
    readonly property var quickFolder: folders.find(f => f.kind === "QuickViews") || null
    function sliceInfo(k) { const f = root.quickFolder; return f && f.slices ? f.slices.find(x => x.id === root.sliceIds[k]) || null : null }
    function sliceGesture(k) { const i = root.sliceInfo(k); return i && i.gesture ? i.gesture : "AlwaysShowWhenNonEmpty" }
    function sliceIsNew(k) {
        if (["discover", "followed", "mentions", "saved"].indexOf(k) >= 0) return false
        const i = root.sliceInfo(k)
        if (!i) return k === "reminders" && !root.remindersSeen
        if (i.first_nav > 0) return false
        return !i.first_seen || i.first_seen > Date.now() - 14 * 864e5
    }
    function sliceNavigated(k) {
        const i = root.sliceInfo(k), f = root.quickFolder
        if (i && !(i.first_nav > 0) && f && f.id) root.backendRef.folderAction("slice", JSON.stringify({ id: f.id, item: i.id, gesture: root.sliceGesture(k), firstNav: Date.now() }))
    }
    /// A slice's ··· menu (measured on Teams web 2026-12-09): Followed
    /// threads and Mentions "Show": Always, When unread; Reminders "Show":
    /// Always, When due; Discover, Drafts and Saved: Hide.
    function sliceMenuItems(k) {
        const g = root.sliceGesture(k)
        if (k === "mentions" || k === "followed" || k === "reminders")
            return [{ heading: qsTr("Show") },
                    { key: "AlwaysShowWhenNonEmpty", label: qsTr("Always"), checked: g !== "ShowIfUnread" },
                    { key: "ShowIfUnread", label: k === "reminders" ? qsTr("When due") : qsTr("When unread"), checked: g === "ShowIfUnread" }]
        // Discover adds Open in new window (Teams desktop 26304, testpc2
        // 2026-12-11: "Open in new window", a divider, "Hide").
        if (k === "discover") return [{ key: "window", label: qsTr("Open in new window"), icon: "open-window-20" }, { separator: true }, { key: "Hide", label: qsTr("Hide") }]
        if (k === "drafts" || k === "saved") return [{ key: "Hide", label: qsTr("Hide") }]
        return []
    }
    function openSliceMenu(k, navId, anchor, px, py) {
        sliceMenu.slice = k
        sliceMenu.navId = navId
        sliceMenu.items = root.sliceMenuItems(k)
        if (anchor && px === 0 && py === 0 && anchor.width <= 32) sliceMenu.openFor(anchor)
        else sliceMenu.openAt(anchor, px, py)
    }
    MenuPopup {
        id: sliceMenu
        property string slice: ""
        property string navId: ""
        onPicked: i => {
            const g = items[i].key, f = root.quickFolder
            if (g === "window") { root.openDiscoverWindow(); return }
            if (!f || !f.id || g === root.sliceGesture(slice)) return
            root.backendRef.folderAction("slice", JSON.stringify({ id: f.id, item: root.sliceIds[slice], gesture: g }))
        }
    }
    function sliceMenuForTest() { return sliceMenu }
    function toggleNav(it) {
        if (it.kind === "section") root.backendRef.folderAction(it.folder.expanded ? "collapse" : "expand", JSON.stringify({ id: it.folder.id }))
        else if (it.kind === "team") root.setTeamOpen(it.team, !root.teamOpen(it.team))
    }
    /// The rows with a ··· (Right reaches it, Shift+F10 opens its menu).
    function hasMore(it) { return !!it && (it.kind === "chat" || it.kind === "channel" || it.kind === "team" || it.kind === "community" || (it.kind === "section" && root.sectionHasMenu(it.folder)) || (it.kind === "slice" && root.sliceMenuItems(it.slice).length > 0)) }
    function openNavMenu(it) {
        if (!root.hasMore(it)) return
        const row = root.rowsForTest[it.kind === "channel" ? "ch:" + it.id : it.id]
        if (!row || !row.openKeyMenu) return
        row.openKeyMenu()
    }
    function navLeft() {
        const it = root.navItem(root.focusId)
        if (!it) return
        if (root.focusOnMore) { root.focusOnMore = false; return }
        if (it.branch && it.open) { root.toggleNav(it); return }
        if (it.parent) root.focusAt(root.navItems.findIndex(x => x.id === it.parent), false)
    }
    function navRight() {
        const it = root.navItem(root.focusId)
        if (!it || root.focusOnMore) return
        if (it.branch && !it.open) { root.toggleNav(it); return }
        // (An open section without a ··· keeps the focus: Teams web
        // 2026-12-09, Quick views.)
        if (root.hasMore(it)) { root.focusOnMore = true; root.keyboardNav = true }
    }
    // Typeahead: the next row whose name starts with the letter.
    function typeahead(ch) {
        const items = root.navItems
        if (!items.length) return
        const from = root.navStart()
        for (let n = 1; n <= items.length; n++) {
            const j = (from + n + items.length) % items.length
            if ((items[j].label || "").charAt(0).toLowerCase() === ch) { root.focusAt(j, true); return }
        }
    }
    /// A double-click or Ctrl+Enter: the chat or channel in a new window.
    function popOut(it) {
        if (!it) return
        if (it.kind === "chat") root.openChatWindow(it.chat.id, it.chat.name || "", it.chat.peerMri || "", it.chat.presence || "")
        else if (it.kind === "channel") root.openChannelWindow(it.channel.id)
    }
    Keys.onPressed: e => root.listKey(e)
    Keys.onReleased: e => { if (root.kbDrag && (e.key === Qt.Key_Alt || e.key === Qt.Key_Shift)) { e.accepted = true; root.kbDrop() } }
    function listKey(e) {
        // (Not keys a child let through: the filter box, Start
        // reordering's buttons, the header's buttons.)
        if (root.Window.activeFocusItem !== root) return
        const ctrl = (e.modifiers & Qt.ControlModifier) !== 0, alt = (e.modifiers & Qt.AltModifier) !== 0
        const shift = (e.modifiers & Qt.ShiftModifier) !== 0, meta = (e.modifiers & Qt.MetaModifier) !== 0
        const up = e.key === Qt.Key_Up, down = e.key === Qt.Key_Down
        if ((up || down) && alt && shift && !meta) { e.accepted = true; root.kbMove(up ? -1 : 1); return }
        if (root.kbDrag) { if (e.key === Qt.Key_Escape) { e.accepted = true; root.kbCancel() } return }
        const enter = e.key === Qt.Key_Return || e.key === Qt.Key_Enter
        const it = root.navItem(root.focusId)
        if (enter && ctrl && !alt && !shift) { e.accepted = true; root.popOut(it); return }
        if (e.key === Qt.Key_F10 && shift && !ctrl && !alt || e.key === Qt.Key_Menu) { e.accepted = true; root.keyboardNav = true; root.openNavMenu(it); return }
        if (ctrl || alt || meta) return
        if (root.focusOnMore) {
            if (enter || e.key === Qt.Key_Space || down) { e.accepted = true; root.openNavMenu(it) }
            else if (e.key === Qt.Key_Left || e.key === Qt.Key_Escape) { e.accepted = true; root.focusOnMore = false }
            else if (up) e.accepted = true
            return
        }
        if (shift && e.key !== Qt.Key_Space && !enter) { if (e.text && e.text.length === 1 && e.text.trim()) { e.accepted = true; root.typeahead(e.text.toLowerCase()) } return }
        switch (e.key) {
        case Qt.Key_Up: e.accepted = true; root.moveFocus(-1); return
        case Qt.Key_Down: e.accepted = true; root.moveFocus(1); return
        case Qt.Key_Home: e.accepted = true; root.focusAt(0, true); return
        case Qt.Key_End: e.accepted = true; root.focusAt(root.navItems.length - 1, true); return
        case Qt.Key_Left: e.accepted = true; root.keyboardNav = true; root.navLeft(); return
        case Qt.Key_Right: e.accepted = true; root.keyboardNav = true; root.navRight(); return
        case Qt.Key_Return: case Qt.Key_Enter: e.accepted = true; followTimer.stop(); root.openNav(it, "compose"); return
        case Qt.Key_Space: e.accepted = true; followTimer.stop(); root.openNav(it, "messages"); return
        }
        if (e.text && e.text.length === 1 && e.text.trim()) { e.accepted = true; root.typeahead(e.text.toLowerCase()) }
    }
    onCurrentIdChanged: {
        if (!activeFocus) { focusId = ""; focusOnMore = false }
        // (A chat opened from below the Chats page stays listed; see openedBelow.)
        root.openedBelow = ChatPage.noteOpened(root.others, shownOf("RecentChats"), root.currentId, root.openedBelow)
        // Teams' snapshot-and-sort (enableSnapshotAndSortOnConversationSelect,
        // live on): a conversation chosen while a filter shows it stays
        // listed while it stays chosen, though opening it made it read; it
        // leaves the filtered list once another is chosen (see keptId).
        // (The pick is noted before the backend marks it read: noteKeep.)
        root.keptId = root.currentId && (root.currentId === root.pendingKeep || root.filterShows(root.currentId)) ? root.currentId : ""
        root.pendingKeep = ""
    }
    property string pendingKeep: ""
    // (Picked again while already open, currentId doesn't change: kept now.)
    function noteKeep(id) {
        root.pendingKeep = id && root.filterShows(id) ? id : ""
        if (root.pendingKeep && id === root.currentId) root.keptId = id
    }
    /// A conversation's keyboard row: the focused one if it is that
    /// conversation's (a channel in a section is listed under its team too),
    /// else its own row, else its row in a section.
    function rowOf(id) {
        const f = root.navItem(root.focusId)
        if (f && f.cid === id) return f
        return root.navItems.find(x => x.id === id) || root.navItems.find(x => x.cid === id) || null
    }
    onChatSelected: (id, name) => { const r = root.rowOf(id); focusId = r ? r.id : id; focusOnMore = false }
    /// A row clicked: Teams opens it and puts the focus in its message box
    /// (the chat item's click: ChatInput), the list's ring gone.
    function rowClicked(id, name) {
        root.keyboardNav = false
        followTimer.stop()
        root.noteKeep(id)
        root.chatSelected(id, name)
        root.focusComposeRequested()
    }
    // (The ring and the ··· focus stay set while a menu the keyboard opened
    // has the focus: its Esc brings them back. They show only while the
    // list has the focus.)
    onActiveFocusChanged: if (!activeFocus) { followTimer.stop(); if (kbDrag) kbCancel() }
    signal newChat()

    // ---- Reordering (spec §5.3, measured on winpc 2026-11-16) ----
    // Chats and channels in Favorites and your own sections (Custom order),
    // and teams in Teams and channels, move by drag and drop: the row
    // follows the pointer (white at 0.75, a 0.67 px black edge, radius 4,
    // shadow 16, the grabbing cursor), its own place shows at half opacity,
    // and a 2 px NeutralForeground1 line (inset 2.875) marks where it will
    // go: the bottom of the row it would follow, or the top of the first.
    // Teams fold up while a team moves. Esc cancels. Dropped, the order is
    // saved where Teams keeps it: a section's ReorderItems, the teamsOrder
    // user property. Channels move only into sections, not within a team.
    // Settings ▸ Accessibility ▸ "Turn on single pointer controls" adds
    // Start reordering to the item menus: Move Up and Move Down on the row
    // (24 x 23.3, 56 and 32 from its end; Move Up takes the focus), each
    // press saving the order, until you click elsewhere.
    property bool singlePointReordering: false
    function sectionReorderable(f) {
        return !!f && !!f.id && (f.kind === "Favorites" || isUsers(f)) && (f.sort || "UserDefinedCustomOrder") === "UserDefinedCustomOrder" && !filtered
    }
    readonly property bool teamsReorderable: !filtered && root.teams.length > 1
    /// A section a chat or channel can be dragged into is listed here.
    readonly property bool crossDrag: root.sections.some(sec => (sec.folder.kind === "Favorites" || root.isUsers(sec.folder)) && !!sec.folder.id)
    /// Draggable rows by "group|key" (group: a section id, or "teams").
    property var dragRows: Object.create(null)
    function registerDrag(group, key, item) { if (group && key) dragRows[group + "|" + key] = item }
    function unregisterDrag(group, key, item) { if (dragRows[group + "|" + key] === item) delete dragRows[group + "|" + key] }
    // A section header's part in dragging (its own lines would each reach
    // root from the inline component).
    function sectionHeaderMade(sh, made) {
        if (made) { if (sh.navId) root.rowsForTest[sh.navId] = sh; if (sh.folderId) root.registerDrag("sections", sh.folderId, sh) }
        else { if (sh.navId && root.rowsForTest[sh.navId] === sh) delete root.rowsForTest[sh.navId]; if (sh.folderId) root.unregisterDrag("sections", sh.folderId, sh) }
    }
    function sectionDragged(id) { return !!root.drag && root.drag.group === "sections" && root.drag.key === id && !root.dragCancelled }
    function sectionDraggable(id) { return id !== "" && !root.filtered && !root.reorderKey }
    function sectionDragActive(active, sh, press) { if (active) root.dragStart("sections", sh.folderId, { name: sh.label, kind: "section" }, sh, press); else root.dragEnd() }
    function groupOrder(group) {
        if (group === "teams") return root.teams.map(t => t.thread_id)
        // (The sections shown here, in the pane's order; the backend puts
        // their new order into the server's whole list.)
        if (group === "sections") return root.sections.filter(sec => !!sec.folder.id).map(sec => sec.folder.id)
        const f = folders.find(f => f.id === group)
        return f ? f.items.slice() : []
    }
    // The group's rows on show, in order: [{key, y, h}] in the list's
    // coordinates.
    function shownRows(group, except) {
        const out = []
        for (const k of groupOrder(group)) {
            if (k === except) continue
            const it = dragRows[group + "|" + k]
            if (!it || !it.visible) continue
            const p = it.mapToItem(listCol, 0, 0)
            out.push({ key: k, y: p.y, h: it.dragHeight })
        }
        return out
    }
    /// The drag: {group, key, name, kind, photoId, group chat, h, grabY}.
    property var drag: null
    property bool dragCancelled: false
    property real dragX: 0
    property real dragY: 0
    /// Where it would go: {order, lineY} (null: back where it was).
    property var dropAt: null
    function dragStart(group, key, info, item, press) {
        stopReorder()
        dragCancelled = false
        dropAt = null
        drag = Object.assign({ group: group, key: key, h: item.dragHeight, grabY: press.y }, info)
        // A chat or channel can go into any section that takes it (Teams:
        // from Chats into Favorites, between your sections, out of one);
        // where it can't go isn't offered.
        if (info.kind === "chat" || info.kind === "channel") {
            const slots = root.kbSlots(info.kind, key)
            const from = root.kbSlotOf(slots, { kind: info.kind, cid: key, folder: info.folder || null })
            // (Where it is can't be found among the places shown, as a
            // channel of a section the Teams pane doesn't list: it only
            // moves within its own section, as before.)
            if (from >= 0 && slots.length >= 2) drag = Object.assign({}, drag, { slots: slots, from: from, at: from })
            // (Nowhere else it can go and no section of its own to reorder
            // in: no drag.)
            else if (!group) drag = null
        }
    }
    function dragMove(scene) {
        if (!drag) return
        const p = root.mapFromItem(null, scene.x, scene.y)
        dragX = p.x; dragY = p.y
        // Near the list's ends it scrolls.
        const ly = list.mapFromItem(null, scene.x, scene.y).y
        if (ly < 24) list.contentY = Math.max(0, list.contentY - 12)
        else if (ly > list.height - 24) list.contentY = Math.min(Math.max(0, list.contentHeight - list.height), list.contentY + 12)
        if (dragCancelled) return
        const y = listCol.mapFromItem(null, scene.x, scene.y).y
        if (drag.slots) {
            // The section under the pointer, then the nearest place in it
            // (a section that sorts itself, or Chats / Teams and channels,
            // takes it anywhere over it); over a section it can't go into,
            // the nearest place anywhere.
            // (var inside the nested functions: qmllint stops at a nested
            // let / const.)
            const span = f => {
                var h = root.rowsForTest["sec:" + root.sectionKey(f)]
                if (!h || !h.parent) return null
                var top = h.parent.mapToItem(listCol, 0, 0).y
                return { top: top, bottom: top + h.parent.height }
            }
            const under = drag.slots.filter(sl => { var sp = span(sl.folder); return !!sp && y >= sp.top && y < sp.bottom })
            const pool = under.length ? under : drag.slots
            let best = -1, bestD = 1e9, bestY = 0
            for (let i = 0; i < drag.slots.length; i++) {
                if (pool.indexOf(drag.slots[i]) < 0) continue
                const ly = root.slotLineY(drag.slots[i], drag.key)
                const d = Math.abs(ly - y)
                // (A tie goes to where it already is: a place among unshown
                // items looks the same as its own.)
                if (d < bestD || (d === bestD && i === drag.from)) { bestD = d; best = i; bestY = ly }
            }
            if (best !== drag.at) drag = Object.assign({}, drag, { at: best })
            dropAt = best < 0 || best === drag.from ? null : { order: [], lineY: bestY }
            return
        }
        const rows = shownRows(drag.group, drag.key)
        if (rows.length === 0) { dropAt = null; return }
        const idx = rows.filter(r => r.y + r.h / 2 < y).length
        const order = groupOrder(drag.group).filter(k => k !== drag.key)
        const at = idx < rows.length ? order.indexOf(rows[idx].key) : order.indexOf(rows[rows.length - 1].key) + 1
        order.splice(at, 0, drag.key)
        const same = JSON.stringify(order) === JSON.stringify(groupOrder(drag.group))
        // A section goes above the header it's dropped on (or after the
        // last section), not under the header before it.
        let lineY = idx === 0 ? rows[0].y : rows[idx - 1].y + rows[idx - 1].h - 2
        if (drag.group === "sections") {
            const last = dragRows["sections|" + rows[rows.length - 1].key]
            const end = last && last.parent ? last.parent.mapToItem(listCol, 0, 0).y + last.parent.height - 2 : lineY
            lineY = idx === 0 ? rows[0].y : idx < rows.length ? rows[idx].y - 2 : end
        }
        dropAt = same ? null : { order: order, lineY: lineY }
    }
    function dragEnd() {
        if (drag && !dragCancelled && dropAt) {
            if (drag.slots) root.dropToSlot(drag)
            else commitOrder(drag.group, dropAt.order)
        }
        drag = null; dropAt = null; dragCancelled = false
    }
    function commitOrder(group, order) {
        console.warn("REORDER", group, JSON.stringify(order))
        if (group === "teams") root.backendRef.reorderTeams(JSON.stringify(order))
        else if (group === "sections") root.backendRef.folderAction("reorder-sections", JSON.stringify({ order: order }))
        else root.backendRef.folderAction("reorder", JSON.stringify({ id: group, order: order }))
    }
    Shortcut {
        sequence: "Esc"
        enabled: !!root.drag && !root.drag.keyboard && !root.dragCancelled
        onActivated: { root.dragCancelled = true; root.dropAt = null }
    }
    // Start reordering.
    property string reorderGroup: ""
    property string reorderKey: ""
    function startReorder(group, key) { reorderGroup = group; reorderKey = key }
    function stopReorder() { reorderGroup = ""; reorderKey = "" }
    function reorderStep(d) {
        const o = groupOrder(reorderGroup)
        const i = o.indexOf(reorderKey), j = i + d
        if (i < 0 || j < 0 || j >= o.length) return
        o.splice(i, 1); o.splice(j, 0, reorderKey)
        commitOrder(reorderGroup, o)
    }
    function reordering(group, key) { return reorderGroup === group && reorderKey === key && !!key }
    // Teams fold up while one moves (dragged, or Start reordering).
    readonly property bool teamsFolded: (!!drag && drag.group === "teams") || reorderGroup === "teams"
    // ---- Keyboard drag (Teams' dnd-kit keyboard sensor, 653656; measured
    // on Teams web 2026-12-09) ----
    // On a chat or channel in Favorites, one of your sections or Chats, or
    // on a team, Alt+Shift (Ctrl too, as Teams documents it) with Up / Down
    // picks the row up ("Start chat rearrange") and each arrow moves it a
    // place: within its section, on into the sections around it (the row
    // shows where it would go, with the drop line), and out of Favorites or
    // your section into Chats (or Teams and channels for a channel). Each
    // move is announced. Letting go of Alt or Shift drops it there and
    // saves it as a mouse drop does (or "No changes were made in position");
    // Esc puts it back.
    property var kbDrag: null
    property string lastAnnounce: ""
    function announce(t) { root.lastAnnounce = t; root.Accessible.announce(t); console.warn("CHATLIST announce", t) }
    /// Where a row can be dropped, in the list's order: {folder, index}
    /// for a Custom-sorted section's places, {folder, home: true} for the
    /// one place in Chats (or Teams and channels), {folder, whole: true}
    /// for a folded or Most recent sorted section of yours.
    function kbSlots(kind, key) {
        const out = []
        if (kind === "team") {
            const order = root.groupOrder("teams").filter(k => k !== key)
            const f = root.folders.find(f => f.kind === "TeamsAndChannels") || { kind: "TeamsAndChannels", title: "" }
            for (let i = 0; i <= order.length; i++) out.push({ folder: f, index: i, group: "teams", order: order })
            return out
        }
        for (const sec of root.sections) {
            const f = sec.folder
            if (f.kind === "Favorites" || root.isUsers(f)) {
                if (!f.id) continue
                const custom = (f.sort || "UserDefinedCustomOrder") === "UserDefinedCustomOrder"
                if (!custom || !f.expanded) { out.push({ folder: f, whole: true }); continue }
                const order = f.items.filter(k => k !== key)
                for (let i = 0; i <= order.length; i++) out.push({ folder: f, index: i, group: f.id, order: order })
            } else if (f.kind === (kind === "channel" ? "TeamsAndChannels" : "RecentChats")) out.push({ folder: f, home: true })
        }
        return out
    }
    function kbSlotOf(slots, it) {
        // (A channel in a section is also listed under its team: its
        // section holds it there too.)
        const holds = f => f.kind === "Favorites" || root.isUsers(f)
        const holder = it.folder && holds(it.folder) ? it.folder : (it.cid ? root.folders.find(f => holds(f) && f.items.indexOf(it.cid) >= 0) || null : null)
        if (it.kind === "team") { const o = root.groupOrder("teams"); return o.indexOf(it.team.thread_id) }
        if (holder) {
            const idx = holder.items.indexOf(it.cid)
            return slots.findIndex(s => s.folder.id === holder.id && (s.whole || s.index === idx))
        }
        return slots.findIndex(s => s.home)
    }
    function kbName(id) { const c = root.chatById(id); if (c) return c.name || ""; const ch = root.channelById(id); if (ch) return ch.channel.name; const t = root.teams.find(t => t.thread_id === id); return t ? t.name : "" }
    function kbStart(it) {
        const kind = it.kind
        if (root.filtered || !(kind === "chat" || kind === "channel" || (kind === "team" && root.teamsReorderable))) return false
        const key = kind === "team" ? it.team.thread_id : it.cid
        const slots = root.kbSlots(kind, key)
        const at = root.kbSlotOf(slots, it)
        if (at < 0 || slots.length < 2) return false
        const row = root.rowsForTest[kind === "channel" ? "ch:" + it.id : it.id]
        root.kbDrag = { kind: kind, key: key, id: it.id, slots: slots, from: at, at: at, name: it.label,
                        photoId: kind === "team" ? "team:" + it.team.id : kind === "chat" ? (it.chat.peerMri || (it.chat.isGroup === true && !root.isMeeting(it.chat) ? "chat:" + it.chat.id : "")) : "",
                        groupChat: kind === "chat" && it.chat.isGroup === true && !it.chat.peerMri, h: row ? row.height : 32 }
        // Teams' "Start {{itemType}} rearrange".
        root.announce(kind === "team" ? qsTr("Start team rearrange") : kind === "channel" ? qsTr("Start channel rearrange") : qsTr("Start chat rearrange"))
        return true
    }
    function kbMove(d) {
        if (!root.kbDrag) { const it = root.navItem(root.focusId); if (!it || !root.kbStart(it)) return }
        const k = root.kbDrag
        const at = Math.max(0, Math.min(k.slots.length - 1, k.at + d))
        root.kbDrag = Object.assign({}, k, { at: at })
        root.kbShow()
        root.announce(root.kbText(false))
    }
    /// What a place is called (Teams' drag_move_* / drop_* texts).
    function kbText(placed) {
        const k = root.kbDrag
        if (k.at === k.from) return placed ? qsTr("No changes were made in position") : qsTr("Item is in the original position")
        const s = k.slots[k.at], name = root.folderTitle(s.folder)
        if (s.home || s.whole) return placed ? qsTr("Item placed within the %1 section").arg(name) : qsTr("Item moved in the %1 section").arg(name)
        if (s.index === 0) return placed ? qsTr("Item placed at the top of the %1 section").arg(name) : qsTr("Item moved to the top of the %1 section").arg(name)
        if (s.index >= s.order.length) return placed ? qsTr("Item placed at the bottom of the %1 section").arg(name) : qsTr("Item moved to the bottom of the %1 section").arg(name)
        const after = root.kbName(s.order[s.index - 1]), before = root.kbName(s.order[s.index])
        return placed ? qsTr("Item placed after %1 and before %2").arg(after).arg(before) : qsTr("Item moved after the %1 and above the %2").arg(after).arg(before)
    }
    // The row shown where it would go: the drop line under the row it
    // would follow (or over the first), the row itself over it.
    function kbShow() {
        const k = root.kbDrag, s = k.slots[k.at]
        // The row is picked up first (a team's pick folds the teams), then
        // placed once the list has laid out again.
        root.drag = { group: s.group || "", key: k.key, name: k.name, kind: k.kind, photoId: k.photoId, groupChat: k.groupChat, h: k.h, grabY: k.h / 2, keyboard: true }
        Qt.callLater(root.kbPlace)
    }
    /// Where a drop slot's line goes (the list's coordinates): between
    /// its section's rows, else under the section's header.
    function slotLineY(s, key) {
        let lineY = -1
        if (s.group) {
            // (By the rows shown: items not shown, as read ones under
            // Unread only, take no room.) Above the first shown item at or
            // after the place, else under the last one before it.
            const rows = root.shownRows(s.group, key)
            if (rows.length) {
                const order = s.order || []
                const shown = new Set(rows.map(r => r.key))
                const next = order.slice(s.index).find(k => shown.has(k))
                const at = next === undefined ? rows.length : rows.findIndex(r => r.key === next)
                lineY = at === 0 ? rows[0].y : rows[at - 1].y + rows[at - 1].h - 2
            }
        }
        if (lineY < 0) {
            const h = root.rowsForTest["sec:" + root.sectionKey(s.folder)]
            lineY = h ? h.mapToItem(listCol, 0, 0).y + h.height - 2 : 0
        }
        return lineY
    }
    function kbPlace() {
        const k = root.kbDrag
        if (!k) return
        const s = k.slots[k.at]
        const lineY = root.slotLineY(s, k.key)
        root.dropAt = k.at === k.from ? null : { order: [], lineY: lineY }
        root.dragX = 16
        // (Scrolled to the place first, then the row put over it.)
        if (lineY - k.h / 2 < list.contentY) list.contentY = Math.max(0, lineY - k.h / 2 - 8)
        else if (lineY + k.h / 2 > list.contentY + list.height) list.contentY = Math.min(Math.max(0, list.contentHeight - list.height), lineY + k.h / 2 - list.height + 8)
        root.dragY = listCol.mapToItem(root, 0, lineY).y
    }
    function kbDrop() {
        const k = root.kbDrag
        if (!k) return
        root.announce(root.kbText(true))
        root.kbDrag = null
        root.drag = null; root.dropAt = null
        root.dropToSlot(k)
    }
    /// A drag let go ({kind, key, slots, at, from}): saved where Teams
    /// saves it (a section's order, an item moved between sections or out
    /// of one, the teams' order).
    function dropToSlot(k) {
        if (k.at === k.from || k.at < 0 || k.from < 0 || !k.slots[k.at] || !k.slots[k.from]) return
        const s = k.slots[k.at], from = k.slots[k.from]
        const fromId = from.folder && (from.folder.kind === "Favorites" || root.isUsers(from.folder)) ? from.folder.id : ""
        if (k.kind === "team") { const o = s.order.slice(); o.splice(s.index, 0, k.key); root.commitOrder("teams", o); return }
        if (s.home) { root.backendRef.folderAction("remove", JSON.stringify({ item: k.key, from: fromId })); return }
        if (fromId === s.folder.id && s.group) { const o = s.order.slice(); o.splice(s.index, 0, k.key); root.commitOrder(s.group, o); return }
        root.backendRef.folderAction("move", JSON.stringify({ item: k.key, to: s.folder.id, from: fromId, index: s.whole ? 0 : s.index }))
    }
    function kbCancel() {
        if (!root.kbDrag) return
        root.kbDrag = null
        root.drag = null; root.dropAt = null
        root.announce(qsTr("Drag and drop operation cancelled. Item returned to its original position."))
    }
    // A click elsewhere in the list ends Start reordering (the window's
    // other clicks move the focus off its buttons, which ends it too).
    TapHandler {
        enabled: root.reorderKey !== ""
        acceptedButtons: Qt.AllButtons
        grabPermissions: PointerHandler.ApprovesTakeOverByAnything
        gesturePolicy: TapHandler.DragThreshold
        onTapped: reorderFocusCheck.restart()
    }
    property bool reorderButtonFocused: false
    Timer { id: reorderFocusCheck; interval: 400; onTriggered: if (!root.reorderButtonFocused && root.reorderKey) root.stopReorder() }
    // The row following the pointer.
    Item {
        id: dragOverlay
        visible: !!root.drag && !root.dragCancelled
        z: 50
        x: 16; y: root.drag ? root.dragY - root.drag.grabY : 0
        width: list.width - 32; height: root.drag ? root.drag.h : 32
        FluentSurface { anchors.fill: parent; depth: 16; radius: 4; color: root.th.surface; opacity: 0.75 }
        Rectangle { anchors.fill: parent; radius: 4; color: "transparent"; border.width: 0.67; border.color: root.th.pick("#000000", "#FFFFFF", "#FFFFFF") }
        FluentIcon {
            visible: !!root.drag && root.drag.kind === "team"
            x: 2.7; y: (parent.height - 12) / 2; name: "chevron-right-12"; size: 12; color: root.th.textSecondary
        }
        Avatar {
            visible: !!root.drag && root.drag.kind !== "channel" && root.drag.kind !== "section"
            x: 16.7; y: (parent.height - 20) / 2; size: 20
            square: !!root.drag && root.drag.kind === "team"
            name: root.drag ? root.drag.name : ""
            initialsText: root.drag && root.drag.kind === "team" ? root.drag.name.split(/\s+/).filter(w => w).slice(0, 2).map(w => w[0]).join("").toUpperCase() : ""
            photoId: root.drag ? root.drag.photoId || "" : ""
            group: !!root.drag && !!root.drag.groupChat
        }
        Text {
            x: root.drag && (root.drag.kind === "channel" || root.drag.kind === "section") ? 16.7 : 48.7
            y: (parent.height - height) / 2
            width: parent.width - x - 48
            textFormat: Text.PlainText
            text: root.drag ? root.drag.name : ""
            elide: Text.ElideRight
            font.family: root.th.font; font.pixelSize: root.th.base
            color: root.th.textStrong
        }
        FluentIcon { x: parent.width - 32; y: (parent.height - 20) / 2; name: "more-horizontal-20"; size: 20; color: root.th.textStrong }
    }
    function scrollIntoViewForTest(item) { const y = item.mapToItem(listCol, 0, 0).y; list.contentY = Math.max(0, Math.min(y - 120, list.contentHeight - list.height)) }
    function dragStateForTest() { return { drag: root.drag, dropAt: root.dropAt, cancelled: root.dragCancelled } }
    signal openDrafts()
    /// Mark all as read for Teams' app type: "unified", "chat", "channel",
    /// "split_channel" or "engage_community".
    signal markAllRead(string appType)
    /// The ··· menu's Customize view (Teams opens Settings).
    signal customizeView()
    /// Teams' new chat form is open: its "New message" row leads the Chats
    /// section, selected, and nothing else is.
    property bool composing: false
    signal openComposing()
    /// Copilot (the row at the list's top) is open, and opening it.
    property bool copilotOpen: false
    /// Teams shows Copilot here when its ECS entry point is on, the
    /// Microsoft 365 Copilot app is installed for you and your Settings ▸
    /// Chats and channels ▸ Copilot switch is on (Main.qml decides).
    property bool showCopilot: false
    signal openCopilot()
    /// Communities ▸ Join communities.
    signal openCommunities()
    /// The chat menu's Open in new window, Manage apps and Set workflows.
    signal openChatWindow(string chatId, string name, string photoId, string presence)
    signal manageChatApps(string chatId, string name)
    signal chatWorkflows(string chatId, string name)
    /// The people you blocked (Settings ▸ Privacy's list), by lower-case
    /// MRI: a 1:1 chat's Block / Unblock.
    property var blockedMris: ({})
    function loadBlocked() { if (root.appBackend.signedIn) root.backendRef.channelAction("people-list", "", "", JSON.stringify({ list: "blocked" })) }
    Connections {
        target: root.backendRef
        function onChannelActionResultChanged() {
            const r = JSON.parse(root.backendRef.channelActionResult || "{}")
            if (r.op === "people-list" && r.ok && r.data && r.data.list === "blocked") {
                const m = {}
                for (const x of r.data.mris || []) m[String(x).toLowerCase()] = true
                root.blockedMris = m
            } else if ((r.op === "people-list-add" || r.op === "people-list-remove") && r.list === "blocked") {
                if (r.ok) root.loadBlocked()
                else root.appBackend.showToast(qsTr("Something went wrong on our end. Please try again."), "error")
            } else if ((r.op === "hide-all" || r.op === "hide" || r.op === "show") && !r.ok) {
                // A team's Hide all channels or a channel's Hide / Show the
                // service refused (GitHub #614: these used to fail silently).
                root.appBackend.showToast(qsTr("Something went wrong on our end. Please try again."), "error")
            }
        }
    }
    /// Notify when available: the people tagged, by lower-case MRI
    /// ({id, email}); loaded at start and after each change.
    property var notifyTagged: ({})
    readonly property bool signedIn: root.appBackend.signedIn
    onSignedInChanged: if (signedIn) { root.backendRef.channelAction("notify-tagged", "", "", ""); loadQuickCounts(); loadBlocked(); root.backendRef.loadReminders(); root.backendRef.loadMessageActionUsage() }
    Component.onCompleted: { restoreSticky(); syncSections(); if (signedIn) { root.backendRef.channelAction("notify-tagged", "", "", ""); loadQuickCounts(); loadBlocked() } if (root.appBackend.signedIn) { Backends.settings.loadSettings(); root.backendRef.loadReminders(); root.backendRef.loadMessageActionUsage() } }
    Connections {
        target: root.backendRef
        function onChannelActionResultChanged() {
            const r = JSON.parse(root.backendRef.channelActionResult || "{}")
            if (r.op === "notify-tagged" && r.ok) {
                const m = {}
                for (const t of r.data || []) m[t.mri] = { id: t.id, email: t.email }
                root.notifyTagged = m
            } else if ((r.op === "notify-on" || r.op === "notify-off") && r.ok) {
                root.backendRef.channelAction("notify-tagged", "", "", "")
            } else if ((r.op === "notify-on" || r.op === "notify-off") && !r.ok) {
                root.appBackend.showToast(qsTr("Something went wrong on our end. Please try again."), "error")
            } else if (r.op === "quick-followed" && r.ok) {
                // (Teams drops a thread whose conversation it doesn't know,
                // as Quick views ▸ Followed threads lists them.)
                const known = id => root.teams.some(t => (t.channels || []).some(c => c.id === id))
                const items = (r.data || []).filter(i => !i.channel || !root.teams.length || known(i.thread_id))
                root.followedCount = items.length
                root.followedUnread = items.filter(i => i.unread).length
            } else if ((r.op === "quick-followed" || r.op === "quick-saved") && !r.ok) {
                if (root.quickRetries++ < 3) quickRetry.restart()
            } else if (r.op === "quick-saved" && r.ok) {
                root.savedCount = (r.data || []).length
            } else if (r.op === "quick-unsave" || r.op === "quick-unfollow") {
                root.loadQuickCounts()
            }
        }
    }
    /// See all your teams.
    property bool yourTeamsOpen: false
    signal openYourTeams()
    color: root.th.pane
    width: listWidth
    // ---- Width (Teams' MID_NAV slot, module 708731) ----
    // Teams' default by window width: 280 from 640, 320 from 1280, 360 from
    // 1500. Dragging the divider (or ArrowLeft / ArrowRight on it, 20 px a
    // step) sets a width kept as a share of the window (vw), clamped to
    // 280-400 and to the window less the app bar (68) and the main area's
    // minimum (320); the CSS clamp lets the minimum win. Double-click puts
    // the default back. Teams keeps the dragged width on the device
    // (localStorage teams-layout-slot-size-persistence, per window type);
    // OST in its device settings ("listWidthVw").
    property real windowWidth: 1280
    readonly property real defaultWidth: windowWidth >= 1500 ? 360 : windowWidth >= 1280 ? 320 : 280
    /// The dragged width as vw, or -1 (never dragged).
    property real widthVw: { const v = parseFloat(Backends.settings.setting("listWidthVw")); return isNaN(v) ? -1 : v }
    readonly property real maxWidth: Math.min(400, windowWidth - root.th.railWidth - 320)
    function clampWidth(px) { return Math.max(280, Math.min(px, maxWidth)) }
    readonly property real listWidth: clampWidth(widthVw >= 0 ? widthVw * windowWidth / 100 : defaultWidth)
    function setWidthPx(px) {
        widthVw = clampWidth(px) / windowWidth * 100
        widthSave.restart()
    }
    /// Teams' Focus resizable divider (Ctrl+Alt+Enter): the arrows then
    /// resize the list 20 px at a time.
    /// Teams' Ctrl+F6 section: the list's header (its first button, ···).
    function focusHeader() { moreList.forceActiveFocus(Qt.TabFocusReason) }
    function focusDivider() { resizeHandle.forceActiveFocus(Qt.ShortcutFocusReason) }
    function resetWidth() { widthVw = defaultWidth / windowWidth * 100; widthSave.restart() }
    // Teams saves the size a moment after the drag ends.
    Timer { id: widthSave; interval: 500; onTriggered: Backends.settings.setSetting("listWidthVw", String(Math.round(root.widthVw * 1e5) / 1e5)) }

    // ---- Filters ----
    // Unread combines with one category: "channels", "chats", "meetings"
    // or "communities" (Teams' single-select category pills).
    property bool unreadOn: false
    property string category: ""
    property string nameFilter: ""
    property bool filtering: false
    property bool moreFiltersOpen: false
    /// Older callers set one chip ("unread", "channels", "chats", "").
    property string chipFilter: ""
    onChipFilterChanged: {
        if (chipFilter === "unread") { unreadOn = true; category = "" }
        else if (chipFilter === "") { unreadOn = false; category = "" }
        else { unreadOn = false; category = chipFilter }
    }
    readonly property bool filtered: unreadOn || category.length > 0 || nameFilter.length > 0
    // Teams' filter text box (sticky filter, measured on Teams web
    // 2026-11-27): it opens above the pills, which stay; Esc or the toggle
    // closes it and drops the text. The text filters 250 ms after typing
    // stops (simpleCollabFilterTextDebouceTimeInMS), up to 100 characters.
    function openFilter() { filtering = true; filterField.forceActiveFocus() }
    function closeFilter() { filterField.text = ""; nameFilter = ""; filtering = false }
    /// The box's placeholder and name, by the list (unified, the Chat app,
    /// the Teams app).
    readonly property string filterLabel: pane === "chats" ? qsTr("Filter by person or chat name")
        : pane === "teams" ? qsTr("Filter by channel name") : qsTr("Filter by person, chat or channel name")
    Timer { id: filterDebounce; interval: 250; onTriggered: root.nameFilter = filterField.text.trim().toLowerCase() }
    /// The filter box's height and its gap (pills and the list move down by it).
    readonly property real filterBoxH: filtering ? 48 : 0
    /// Teams' pill toggle: Unread on its own, categories single-select.
    function setChip(c) {
        if (c === "unread") unreadOn = !unreadOn
        else category = category === c ? "" : c
    }
    function clearFilters() { unreadOn = false; category = ""; nameFilter = ""; filterField.text = ""; filtering = false; chipFilter = "" }
    // ---- The chosen pills kept (Teams' sticky filter: clientPreferences
    // simpleCollabStickyFilter, on the device, per view: unifiedViewFilter,
    // chatsViewFilter, channelsViewFilter {pills}; the text isn't kept).
    // Checked on Teams web 2026-12-09: Unread chosen, the page reloaded,
    // Unread still on; Teams desktop on testpc2 had kept its Chats pill.
    readonly property var stickyNames: ({ unread: "UNREAD", channels: "TEAMS_AND_CHANNELS", chats: "CHATS", meetings: "MEETINGS", unmuted: "UNMUTED", communities: "ENGAGE_COMMUNITIES" })
    readonly property string stickyView: pane === "chats" ? "chatsViewFilter" : pane === "teams" ? "channelsViewFilter" : "unifiedViewFilter"
    property bool stickyReady: false
    function stickyAll() { try { return JSON.parse(Backends.settings.setting("simpleCollabStickyFilter") || "{}") || {} } catch (e) { return {} } }
    function saveSticky() {
        if (!root.stickyReady) return
        const all = root.stickyAll()
        const pills = []
        if (root.unreadOn) pills.push("UNREAD")
        if (root.category && root.stickyNames[root.category]) pills.push(root.stickyNames[root.category])
        all[root.stickyView] = { pills: pills }
        Backends.settings.setSetting("simpleCollabStickyFilter", JSON.stringify(all))
    }
    function restoreSticky() {
        root.stickyReady = false
        const v = root.stickyAll()[root.stickyView]
        const pills = v && Array.isArray(v.pills) ? v.pills : []
        root.unreadOn = pills.indexOf("UNREAD") >= 0
        const cat = Object.keys(root.stickyNames).find(k => k !== "unread" && pills.indexOf(root.stickyNames[k]) >= 0 && root.pillOrder.indexOf(k) >= 0)
        root.category = cat || ""
        root.stickyReady = true
    }
    // "N results" for the filter's text (Teams' live region, Teams web
    // 2026-12-09: "18 results", "0 results"): the rows it leaves, without
    // the section headers and Copilot.
    function announceResults() {
        if (!root.nameFilter) return
        const n = root.navItems.filter(x => x.kind !== "section" && x.kind !== "copilot").length
        root.announce(qsTr("%1 results").arg(n))
    }
    function filterBoxForTest() { return filterBox }
    function setFilterTextForTest(t) { filterField.text = t }
    function listNameForTest() { return listCol.Accessible.name }
    function nameMatches(n) { return !nameFilter || (n || "").toLowerCase().indexOf(nameFilter) >= 0 }
    /// A slice the server's Quick views folder lists (all of them until
    /// the folders have loaded).
    function sliceListed(id) {
        const f = folders.find(f => f.kind === "QuickViews")
        return !f || !f.id || !f.items.length || f.items.indexOf(id) >= 0
    }
    /// The quick view open beside the list ("mentions", "drafts", "followed", "saved" or "").
    readonly property string openSlice: mentionsOpen ? "mentions" : draftsOpen ? "drafts" : quickOpen
    /// A quick view under the filters, as Teams' list (Teams web
    /// 2026-11-27): none under a category pill; with Unread only those with
    /// unread items; with text those whose name matches, and the open one.
    function sliceShown(s) {
        if (category) return false
        if (unreadOn && !(s.unread > 0)) return false
        return nameMatches(s.label) || (!!nameFilter && s.key === openSlice)
    }

    // ---- Server sections ----
    readonly property var folderData: root.backendRef.foldersJson ? JSON.parse(root.backendRef.foldersJson) : null
    readonly property var folders: (folderData && folderData.folders && folderData.folders.length ? folderData.folders
        : [{ id: "", kind: "QuickViews", title: qsTr("Quick views"), expanded: true, items: [] },
           { id: "", kind: "Favorites", title: qsTr("Favorites"), expanded: true, items: [] },
           { id: "", kind: "RecentChats", title: qsTr("Chats"), expanded: true, items: [] },
           { id: "", kind: "TeamsAndChannels", title: qsTr("Teams and channels"), expanded: true, items: [] }])
        .filter(f => !root.personal || ["QuickViews", "TeamsAndChannels", "EngageCommunities"].indexOf(f.kind) < 0)
    readonly property bool hasCommunities: folders.some(f => f.kind === "EngageCommunities")
    /// Conversations in Favorites or your own sections (not listed in Chats).
    readonly property var sectioned: {
        const m = {}
        for (const f of folders) if (f.kind === "Favorites" || root.isUsers(f)) for (const i of f.items) m[i] = f.id || f.kind
        return m
    }
    /// The conversations a section shown in this pane holds (Separate
    /// view's Teams pane has no Favorites or your sections: a community
    /// held there stays in its Communities).
    readonly property var sectionedHere: {
        const m = {}
        for (const f of folders) if ((f.kind === "Favorites" || root.isUsers(f)) && root.folderInPane(f)) for (const i of f.items) m[i] = true
        return m
    }
    readonly property var userSections: folders.filter(f => root.isUsers(f))
    function isUsers(f) { return f.kind === "UserCreated" || f.kind === "UserDefined" }
    /// A section's name: Teams' own sections (whose names come from the
    /// server in English) in the app language; yours as you named them.
    function folderTitle(f) {
        switch (f.kind) {
        case "QuickViews": return qsTr("Quick views")
        case "Favorites": return qsTr("Favorites")
        case "RecentChats": return qsTr("Chats")
        case "TeamsAndChannels": return f.hierarchical === false ? qsTr("Channels") : qsTr("Teams and channels")
        case "EngageCommunities": return qsTr("Communities")
        default: return f.title
        }
    }
    readonly property var favoritesFolder: folders.find(f => f.kind === "Favorites") || null
    // Before the server answers, Favorites come from the chat list.
    function inFavorites(c) { return favoritesFolder && favoritesFolder.id ? favoritesFolder.items.indexOf(c.id) >= 0 : !!c.favorite }

    function isMeeting(c) { return !!c.meeting || (c.id || "").indexOf("19:meeting_") === 0 }
    function chatShown(c) {
        // Teams leaves out lobby and breakout room chats, chats you left,
        // empty one-on-ones and chats you hid, unless open (api::chat's
        // unlisted); chats nothing has been said in are listed.
        // (nor, as Teams' list check, a chat with no last message until one
        // comes or you open it: noLastMessage, TASK-0890)
        if ((c.unlisted || c.hidden || c.noLastMessage) && c.id !== root.currentId) return false
        if (root.personal && c.request && !c.requestListed) return false
        if (category === "channels" || category === "communities") return false
        if (category === "chats" && isMeeting(c)) return false
        if (category === "meetings" && !isMeeting(c)) return false
        if (category === "unmuted" && c.muted && c.id !== root.keptId) return false
        if (unreadOn && !c.unread && c.id !== root.keptId) return false
        return nameMatches(c.name)
    }
    function channelShown(t, ch) {
        if (!ch.shown && ch.id !== root.currentId) return false
        if (category && category !== "channels") return false
        if (unreadOn && !ch.unread && ch.id !== root.keptId) return false
        return nameMatches(t.name) || nameMatches(ch.name)
    }
    /// The chosen conversation kept in a filtered list (snapshot-and-sort,
    /// see onCurrentIdChanged); a new filter starts without it.
    property string keptId: ""
    function filterShows(id) {
        if (!root.filtered) return false
        const c = root.chatById(id)
        if (c) return root.chatShown(c)
        const ch = root.channelById(id)
        return !!ch && root.channelShown(ch.team, ch.channel)
    }
    /// A folded section's unread count (Teams' section badge): the unread,
    /// unmuted chats in it; Quick views its views' counts; Communities the
    /// unread ones.
    /// Unread in Quick views as listed here (the Chat pane of Separate view
    /// has no Followed threads).
    readonly property int quickViewsUnread: root.mentionsUnread + (root.pane !== "chats" ? root.followedUnread : 0)
    function sectionBadge(f) {
        if (!f) return 0
        const n = c => c && c.unread && !c.muted && !c.hidden ? 1 : 0
        if (f.kind === "RecentChats") return root.others.reduce((a, c) => a + n(c), 0)
        // (A community a section holds counts there.)
        if (f.kind === "Favorites" || root.isUsers(f)) return (f.id ? f.items.map(i => root.chatById(i) || root.communities.find(x => x.id === i)) : root.favorites).reduce((a, c) => a + n(c), 0)
        if (f.kind === "QuickViews") return root.quickViewsUnread
        if (f.kind === "EngageCommunities") return root.communities.filter(c => c.unread && !(c.id in root.sectionedHere)).length
        return 0
    }
    /// Sections with a ··· menu (Right and Shift+F10 reach it).
    function sectionHasMenu(f) { return !!f && !!f.id && (f.kind === "Favorites" || root.isUsers(f) || f.kind === "RecentChats" || f.kind === "TeamsAndChannels" || f.kind === "EngageCommunities") }
    /// A section showing only its unread items (Teams' View ▸ Unread only):
    /// the chosen conversation stays while chosen (see keptId), the rest
    /// behind its "See read" button.
    function unreadOnly(f) { return !!f && f.view === "UnreadOnly" }
    function itemUnread(id) {
        const c = root.chatById(id); if (c) return !!c.unread
        const ch = root.channelById(id); if (ch) return !!ch.channel.unread
        // (A community a section holds.)
        const cm = root.communities.find(x => x.id === id)
        return !!cm && !!cm.unread
    }
    function viewKeeps(f, id) { return !root.unreadOnly(f) || root.itemUnread(id) || id === root.keptId || id === root.currentId || id === root.communityOpen }
    /// Teams' Sort ▸ Most recent in Favorites or your sections: by the
    /// last activity, newest first (Custom: your order).
    function activityOf(id) {
        const c = root.chatById(id); if (c) return Date.parse(c.time || "") || 0
        const ch = root.channelById(id); if (ch) return Date.parse(ch.channel.last_active || "") || 0
        // (A community a section holds: its last activity.)
        const cm = root.communities.find(x => x.id === id)
        return cm ? cm.last_ms || 0 : 0
    }
    function chatById(id) { return chats.find(c => c.id === id) }
    function channelById(id) {
        for (const t of teams) { const ch = (t.channels || []).find(c => c.id === id); if (ch) return { team: t, channel: ch } }
        return null
    }
    // The rows of a section that holds conversations (Favorites, yours).
    function heldRows(f) {
        const out = []
        const ids = f.sort === "MostRecent" ? f.items.slice().sort((a, b) => root.activityOf(b) - root.activityOf(a)) : f.items
        for (const id of ids) {
            if (!root.viewKeeps(f, id)) continue
            const c = chatById(id)
            if (c) { if (chatShown(c)) out.push({ type: "chat", chat: c }); continue }
            const ch = channelById(id)
            if (ch) { if (channelShown(ch.team, ch.channel)) out.push({ type: "channel", channel: ch.channel, team: ch.team }); continue }
            // A community moved here (Teams desktop 26304: it leaves the
            // Communities section while a section holds it).
            const cm = root.communities.find(x => x.id === id)
            if (cm && root.communityShown(cm)) out.push({ type: "community", community: cm, holder: f.id || f.kind })
        }
        return out
    }
    /// A section's read items its Unread only view leaves out (its See
    /// read flyout).
    function readRows(f) {
        if (!f) return []
        if (f.kind === "RecentChats") return root.others.filter(c => !c.unread && c.id !== root.keptId && c.id !== root.currentId).map(c => ({ type: "chat", chat: c }))
        if (f.kind === "TeamsAndChannels") {
            const out = []
            for (const t of root.teams) for (const ch of (t.channels || [])) if (ch.shown !== false && !ch.unread && ch.id !== root.keptId && ch.id !== root.currentId && root.channelShown(t, ch)) out.push({ type: "channel", channel: ch, team: t })
            return out
        }
        const out = []
        for (const id of f.items) {
            if (root.viewKeeps(f, id) && root.unreadOnly(f) === false) continue
            if (root.itemUnread(id) || id === root.keptId || id === root.currentId || id === root.communityOpen) continue
            const c = chatById(id)
            if (c) { if (chatShown(c)) out.push({ type: "chat", chat: c }); continue }
            const ch = channelById(id)
            if (ch) { if (channelShown(ch.team, ch.channel)) out.push({ type: "channel", channel: ch.channel, team: ch.team }); continue }
            const cm = root.communities.find(x => x.id === id)
            if (cm && root.communityShown(cm)) out.push({ type: "community", community: cm })
        }
        return out
    }
    readonly property var others: chats.filter(c => !(c.id in sectioned) && !(c.isSelf && inFavorites(c)) && !inFavorites(c) && chatShown(c))
    readonly property var favorites: chats.filter(c => inFavorites(c) && chatShown(c))
    // Teams with the channels that pass the filters (team rows stay while
    // any channel does).
    readonly property var shownTeams: (category && category !== "channels") ? []
        : teams.map(t => ({ id: t.id, thread_id: t.thread_id, name: t.name, new: t.new, expanded: t.expanded !== false,
                            "public": !!t["public"], secret: !!t.secret,
                            // (Hidden channels: Teams' See all channels row.)
                            someHidden: (t.channels || []).some(ch => ch.shown === false),
                            channels: (t.channels || []).filter(ch => channelShown(t, ch)) }))
               .filter(t => t.channels.length > 0 && (!unreadOn || t.channels.some(c => c.unread || c.id === root.keptId)))
    // ---- Paging (Teams' conversations resolver, shared worker 26304) ----
    // Chats lists its first page and "See more" under it: 25 chats, or 20
    // while the Meeting chats or Muted chats section is on or the Muted
    // section was never set (recentChatsInitialFetchCountOverride and
    // …WithMeetingChatSectionEnabled; hasUserEnabledMutedChatSection unset
    // reads as on); each See more adds 25. Communities: 10, then 10 more.
    // Filtered views page the same way, from their first page.
    function firstPage(kind) {
        if (kind === "EngageCommunities") return 10
        const c = root.collab
        return c.hasUserEnabledMeetingChatSection === true || c.hasUserEnabledMutedChatSection !== false ? 20 : 25
    }
    function nextPage(kind) { return kind === "EngageCommunities" ? 10 : 25 }
    /// How many rows each paged section shows (by folder kind) once See
    /// more has been used.
    property var pageShown: ({})
    function shownOf(kind) { return root.pageShown[kind] || firstPage(kind) }
    function seeMore(kind) {
        const next = Object.assign({}, root.pageShown)
        next[kind] = shownOf(kind) + nextPage(kind)
        root.pageShown = next
    }
    /// Chats opened from below the Chats page (from search, a link, a
    /// notification), in the order they were opened: Teams keeps each under
    /// the page after another chat is opened (chat_page.js, GitHub #283).
    property var openedBelow: []
    // A new filter starts from the first page again (a new query in Teams).
    function resetPages() {
        if (Object.keys(root.pageShown).length > 0) root.pageShown = ({})
        if (root.openedBelow.length > 0) root.openedBelow = []
    }
    onCategoryChanged: { resetPages(); keptId = ""; saveSticky() }
    onUnreadOnChanged: { resetPages(); keptId = ""; saveSticky() }
    onNameFilterChanged: { resetPages(); keptId = ""; Qt.callLater(announceResults) }
    /// One page of a section's items: the first `shownOf(kind)`, then the
    /// chats opened from further down and the open one (Teams'
    /// selectedIdHint loads them into the list, where they stay; see
    /// chat_page.js). `more`: what See more would add; `count`: the unread,
    /// unmuted ones among them (the count beside See more).
    function page(kind, items) {
        return ChatPage.page(items, shownOf(kind), root.currentId, kind === "RecentChats" ? root.openedBelow : [])
    }
    /// The unread chats the Chat badge counts (Teams' getChatPillCountIds:
    /// chats in the list's sections that are unread, not muted and not
    /// hidden; with enableExcludingHiddenChatsForBadgeCount, live on). A
    /// chat Teams leaves out of the list, as a breakout room's, never
    /// counts (C-02); the open one doesn't either once it's read.
    readonly property int badgeChats: chats.filter(c => c.unread && !c.muted && !c.unlisted && !c.hidden).length
    // ---- Communities (Viva Engage, from Teams' chat sync) ----
    readonly property var communities: { try { return JSON.parse(root.backendRef.communitiesJson || "[]") } catch (e) { return [] } }
    /// The community whose page is open (its id), or "".
    property string communityOpen: ""
    signal openCommunity(var community)
    /// Quick views ▸ Discover's Open in new window.
    signal openDiscoverWindow()
    // Anything else opened beside the list closes the community's page.
    onDraftsOpenChanged: if (draftsOpen) communityOpen = ""
    onMentionsOpenChanged: if (mentionsOpen) communityOpen = ""
    onRequestsOpenChanged: if (requestsOpen) communityOpen = ""
    onCopilotOpenChanged: if (copilotOpen) communityOpen = ""
    onYourTeamsOpenChanged: if (yourTeamsOpen) communityOpen = ""
    onComposingChanged: if (composing) communityOpen = ""
    Connections { target: root; function onChatSelected() { root.communityOpen = "" } }
    /// The list's load failed with nothing to show: Teams' load error
    /// alone (no sections, no empty-filter state).
    readonly property bool loadFailed: root.backendRef.chatsFailed && root.chats.length === 0
    /// Retry after a failed load: the whole start again if it failed
    /// before signing in finished, else the list.
    function retryLoad() { if (!root.appBackend.signedIn) root.appBackend.refresh(); else root.backendRef.retryChats() }
    // A section change the service refused at a limit (Teams 26304's
    // MaxFolderThreshold / MaxItemsPerFolderThreshold messages).
    Connections {
        target: root.backendRef
        function onFolderLimitChanged() {
            const code = (root.backendRef.folderLimit || "").split("|")[1]
            if (code === "MaxFolderThreshold") root.appBackend.showToast(qsTr("You've reached the 50-section limit. Remove a section to create a new one."), "error")
            else if (code === "MaxItemsPerFolderThreshold") root.appBackend.showToast(qsTr("You've reached the 50-item limit in this section. Remove one and try again."), "error")
        }
    }
    function communityShown(c) {
        if (category && category !== "communities") return false
        if (unreadOn && !c.unread) return false
        return nameMatches(c.name)
    }
    // Loaded with the sections (and again when they're reloaded) where
    // Communities is a section.
    onHasCommunitiesChanged: if (hasCommunities && !personal) root.backendRef.communitiesLoad()
    // And every minute after: the backend asks Teams' sync again once its
    // ten minutes are up (sooner after a failed first load, with its
    // backoff), so new communities, names, activity and read state show.
    Timer {
        interval: 60000; repeat: true
        running: root.hasCommunities && !root.personal && root.appBackend.signedIn
        onTriggered: root.backendRef.communitiesLoad()
    }
    Connections { target: root.backendRef; function onFoldersJsonChanged() { if (root.hasCommunities && !root.personal) root.backendRef.communitiesLoad() } }
    function folderInPane(f) {
        if (pane === "chats") return f.kind !== "TeamsAndChannels" && f.kind !== "EngageCommunities"
        if (pane === "teams") return f.kind === "QuickViews" || f.kind === "TeamsAndChannels" || f.kind === "EngageCommunities"
        return true
    }
    readonly property var sections: folders.filter(f => folderInPane(f)).map(f => {
        var rows = []
        if (f.kind === "QuickViews") {
            // In the folder's order (Mentions, Followed threads, Discover,
            // Drafts, Saved). Separate view's Chat has no Followed threads
            // (Teams' quickViewsSupportedSlicesForViewType SPLIT_CHAT;
            // seen on winpc 2026-11-21).
            var all = []
            if (root.hasMentions) all.push({ type: "slice", key: "mentions", label: qsTr("Mentions"), icon: "mention-20", unread: root.mentionsUnread, badge: root.mentionsUnread })
            if (pane !== "chats" && root.followedCount > 0) all.push({ type: "slice", key: "followed", label: qsTr("Followed threads"), icon: "followed-threads-20", unread: root.followedUnread, badge: root.followedUnread })
            // Discover: where the view shows channels (Teams' SPLIT_CHAT has
            // none), always listed (its slice reports one item).
            if (pane !== "chats" && root.sliceListed("slice-discover")) all.push({ type: "slice", key: "discover", label: qsTr("Discover"), icon: "compass-northwest-20", unread: 0, badge: 0 })
            all.push({ type: "slice", key: "drafts", label: qsTr("Drafts"), icon: "drafts-20", unread: 0, badge: 0 })
            // Reminders (Teams' REMINDERS slice): while you have any
            // (AlwaysShowWhenNonEmpty), after Drafts; never bold, its count
            // the reminders due (the label then NeutralForeground1); "New"
            // until you first open it.
            if (root.reminders.length > 0) {
                var due = root.reminders.filter(r => r.is_due).length
                all.push({ type: "slice", key: "reminders", label: qsTr("Reminders"), icon: "clock-alarm-20", unread: 0, badge: due, strong: due > 0 })
            }
            if (root.savedCount > 0) all.push({ type: "slice", key: "saved", label: qsTr("Saved"), icon: "bookmark-20", unread: 0, badge: 0 })
            // Each as its Show choice has it (Hide; ShowIfUnread: only
            // while unread, Reminders while any is due), with Teams' New.
            rows = all.filter(s => {
                var g = root.sliceGesture(s.key)
                return g !== "Hide" && (g !== "ShowIfUnread" || (s.key === "reminders" ? s.badge > 0 : s.unread > 0)) && root.sliceShown(s)
            }).map(s => Object.assign(s, { isNew: root.sliceIsNew(s.key) }))
        } else if (f.kind === "Favorites") {
            rows = f.id ? heldRows(f) : root.favorites.map(c => ({ type: "chat", chat: c }))
        } else if (root.isUsers(f)) {
            rows = heldRows(f)
        } else if (f.kind === "RecentChats") {
            var pg = root.page(f.kind, root.unreadOnly(f) ? root.others.filter(c => root.viewKeeps(f, c.id)) : root.others)
            rows = pg.shown.map(c => ({ type: "chat", chat: c }))
            if (pg.more > 0) rows.push({ type: "seeMore", kind: f.kind, count: pg.count })
            // Teams' new chat form: "New message" (compose icon) leads the
            // section, selected, while the form is open.
            if (root.composing && !filtered) rows.unshift({ type: "newMessage" })
        } else if (f.kind === "TeamsAndChannels" && f.hierarchical === false) {
            // Display ▸ Channels only (Teams web 2026-12-09): the section is
            // "Channels", each shown channel a row of its own with its
            // team's picture (General named as the team), Most recent first
            // or A-Z, then "See all your teams and channels".
            var flat = []
            for (var t of root.shownTeams) for (var ch of t.channels) if (root.viewKeeps(f, ch.id)) flat.push({ type: "channel", channel: ch, team: t, flat: true })
            // (By the name each row shows: General as its team.)
            var name = r => root.channelTitle(r.channel, r.team, true, true)
            if (f.sort === "NameAlphabetical") flat.sort((a, b) => name(a).localeCompare(name(b)))
            else flat.sort((a, b) => (Date.parse(b.channel.last_active || "") || 0) - (Date.parse(a.channel.last_active || "") || 0))
            rows = flat
            if (rows.length && !filtered) rows.push({ type: "seeAllTeams", flat: true })
        } else if (f.kind === "TeamsAndChannels") {
            rows = root.shownTeams.map(t => ({ type: "team", team: root.unreadOnly(f) ? Object.assign({}, t, { channels: t.channels.filter(ch => root.viewKeeps(f, ch.id)) }) : t }))
                .filter(r => r.team.channels.length > 0)
            if (rows.length && !filtered) rows.push({ type: "seeAllTeams" })
        } else if (f.kind === "EngageCommunities") {
            var shown = root.communities.filter(c => root.communityShown(c) && !(c.id in root.sectionedHere))
            // Sort ▸ A-Z (Most recent: Teams' order).
            if (f.sort === "NameAlphabetical") shown.sort((a, b) => (a.name || "").localeCompare(b.name || ""))
            var pg = root.page(f.kind, shown)
            rows = pg.shown.map(c => ({ type: "community", community: c }))
            if (pg.more > 0) rows.push({ type: "seeMore", kind: f.kind, count: 0 })
            if (!((category && category !== "communities") || unreadOn || nameFilter)) rows.push({ type: "joinCommunities" })
        }
        // Sections stay while unfiltered; filtered, only ones with items.
        var keep = !filtered ? (f.kind !== "QuickViews" || rows.length > 0 || true) : rows.length > 0
        return { folder: f, rows: rows, keep: keep }
    }).filter(s => s.keep)
    readonly property bool nothingShown: filtered && sections.every(s => s.rows.length === 0)
    // The list's models: sections by key, each with its rows by key.
    ListModel { id: sectionModel }
    property var sectionByKey: ({})
    readonly property var emptySection: ({ folder: { id: "", kind: "", title: "", expanded: false, items: [] }, rows: [] })
    function rowKey(r) {
        switch (r.type) {
        case "chat": return "chat:" + r.chat.id
        case "channel": return "channel:" + r.channel.id
        case "team": return "team:" + r.team.id
        case "slice": return "slice:" + r.key
        case "community": return "community:" + r.community.id
        case "seeMore": return "seeMore:" + r.kind
        default: return r.type
        }
    }
    function syncSections() {
        const m = {}, keys = []
        for (const s of sections) {
            const k = s.folder.id || s.folder.kind
            if (k in m) continue
            m[k] = s
            keys.push(k)
        }
        sectionByKey = m
        syncKeys(sectionModel, keys)
    }
    onSectionsChanged: syncSections()
    /// Make a ListModel of {key} rows hold `keys`, in order, with the fewest
    /// changes: a Repeater over it keeps the items of the rows that stay
    /// (moved rows keep theirs too).
    function syncKeys(model, keys) {
        const want = {}
        for (const k of keys) want[k] = true
        const cur = []
        for (let i = 0; i < model.count; i++) cur.push(model.get(i).key)
        for (let i = cur.length - 1; i >= 0; i--) if (!want[cur[i]]) { model.remove(i); cur.splice(i, 1) }
        for (let i = 0; i < keys.length; i++) {
            if (cur[i] === keys[i]) continue
            const j = cur.indexOf(keys[i], i + 1)
            if (j >= 0) { model.move(j, i, 1); cur.splice(j, 1); cur.splice(i, 0, keys[i]) }
            else { model.insert(i, { key: keys[i] }); cur.splice(i, 0, keys[i]) }
        }
    }

    Rectangle { width: 1; height: parent.height; anchors.right: parent.right; color: root.th.edge }

    // ---- ··· More list options ----
    // Teams' mode: the unified list, the Chat app's or the Teams app's
    // (split view).
    readonly property string appMode: pane === "chats" ? "chat" : pane === "teams" ? "channel" : "unified"
    readonly property var markAllSubmenu: appMode === "unified"
        ? [{ label: qsTr("All"), appType: "unified" }, { label: qsTr("All chats"), appType: "chat" }, { label: qsTr("All channels"), appType: "channel" }]
            .concat(hasCommunities ? [{ label: qsTr("All communities"), appType: "engage_community" }] : [])
        : appMode === "channel" && hasCommunities
        ? [{ label: qsTr("All"), appType: "split_channel" }, { label: qsTr("All channels"), appType: "channel" }, { label: qsTr("All communities"), appType: "engage_community" }]
        : []
    readonly property var listMenuItems: {
        const mark = { key: "markAll", label: qsTr("Mark all as read"), icon: "glasses-20", keys: "Shift+Esc" }
        if (markAllSubmenu.length) { mark.split = true; mark.submenu = markAllSubmenu; mark.splitLabel = qsTr("Mark all as read options") }
        const out = [mark,
            { key: "collapseAll", label: qsTr("Collapse all sections"), icon: "arrow-collapse-all-20", keys: "Alt+Q" },
            { separator: true },
            Object.assign({ key: "customize", label: qsTr("Customize view"), icon: "settings-20" }, root.newItemsToTry ? { pill: qsTr("Try it") } : {})]
        if (appMode !== "chat") {
            out.push({ separator: true }, { key: "yourTeams", label: qsTr("Your teams and channels"), icon: "people-team-20" })
            if (hasCommunities) out.push({ key: "yourCommunities", label: qsTr("Your communities"), icon: "people-community-20" })
        }
        return out
    }
    /// Teams' app type for Mark all as read here (the menu's main part and
    /// Shift+Esc): the whole list, or the split view's app.
    readonly property string markAllAppType: appMode === "channel" ? "split_channel" : appMode
    function listMenuPicked(key) {
        if (key === "markAll") root.markAllRead(root.markAllAppType)
        else if (key === "collapseAll") root.collapseAll()
        else if (key === "customize") {
            // Visiting the settings ends the new-items dot (Teams'
            // hasUserVisitedSettings).
            if (root.newItemsToTry) Backends.settings.changeSetting("prop", "simpleCollabUserSettings", JSON.stringify({ hasUserVisitedSettings: true }))
            root.customizeView()
        }
        else if (key === "yourTeams") root.openYourTeams()
        else if (key === "yourCommunities") root.openCommunities()
    }
    /// Collapse all sections (Alt+Q): every folder of this app, as Teams'
    /// setConversationFoldersExpandedState.
    function collapseAll() { root.backendRef.folderAction("collapseAll", "{}") }
    function openListMenuForTest() { listMenu.open() }
    function openMarkAllSubmenuForTest() { listMenu.openSubmenuForTest(0) }
    function listMenuForTest() { return listMenu }
    /// Shift+Esc's confirmation: what it marks, by the selected filter
    /// (Teams' tR: the Chats pill or the Chat app "chats", the Channels
    /// pill or the Teams app "channels", otherwise all three).
    readonly property string markAllEntities: category === "chats" || appMode === "chat" ? qsTr("chats")
        : category === "channels" || appMode === "channel" ? qsTr("channels") : qsTr("chats, channels, and communities")

    // ---- New items ▾ (Teams' Nb, unified list; docs/spec/
    // chat-list-and-header.md §2.3) ----
    // New message (Ctrl+N), New message in new window (Ctrl+Shift+N; not
    // when new chats always open in a window), New channel, New storyline
    // post | Join team, New team | Join communities | New section. The Chat
    // app of the separate view has New message, the window one, New
    // storyline post | New section. Storyline and communities need Viva
    // Engage (the Communities section is there).
    signal newChatWindow()
    signal newStorylinePost()
    signal joinTeam()
    signal newTeam()
    /// New chats always open in a window (Settings: Teams' alwaysPopOutNewChat).
    property bool newChatInWindow: false
    readonly property var newItems: {
        const out = [{ key: "message", label: qsTr("New message"), icon: "compose-20", keys: "Ctrl+N" }]
        if (!newChatInWindow) out.push({ key: "messageWindow", label: qsTr("New message in new window"), icon: "open-window-20", keys: "Ctrl+Shift+N" })
        if (appMode !== "chat") out.push({ key: "channel", label: qsTr("New channel"), icon: "channel-add-nm-20" })
        if (hasCommunities) out.push({ key: "storyline", label: qsTr("New storyline post"), icon: "storyline-add-20" })
        if (appMode !== "chat") {
            out.push({ separator: true }, { key: "joinTeam", label: qsTr("Join team"), icon: "people-team-join-20" }, { key: "newTeam", label: qsTr("New team"), icon: "people-team-new-20" })
            if (hasCommunities) out.push({ separator: true }, { key: "joinCommunities", label: qsTr("Join communities"), icon: "people-community-join-20" })
        }
        out.push({ separator: true }, { key: "section", label: qsTr("New section"), icon: "section-add-20" })
        return out
    }
    function newItemPicked(key) {
        if (key === "message") root.newChat()
        else if (key === "messageWindow") root.newChatWindow()
        else if (key === "channel") needNewChannelDialog().startPick()
        else if (key === "storyline") root.newStorylinePost()
        else if (key === "joinTeam") root.joinTeam()
        else if (key === "newTeam") root.newTeam()
        else if (key === "joinCommunities") root.openCommunities()
        else if (key === "section") sectionDialog.create("", "")
    }
    // New channel: Teams' Create a channel with its team picker.
    // Made when first opened (TASK-0492).
    LazyObject {
        id: newChannelDialogHolder
        parentItem: root
        component: Component {
            CreateChannelDialog { id: newChannelDialogSelf; onCreated: (id, name) => root.chatSelected(id, name) }
        }
    }
    readonly property var newChannelDialog: newChannelDialogHolder.item
    function needNewChannelDialog() { return newChannelDialogHolder.get() }
    function newChannelDialogForTest() { return needNewChannelDialog() }
    function openNewItemsForTest() { newMenu.open() }
    function newItemsMenuForTest() { return newMenu }

    // ---- The divider (Teams' resize handle, role slider "Resize left
    // panel", 280-400) ----
    Item {
        id: resizeHandle
        x: root.width - 4; width: 4; height: root.height
        z: 10
        activeFocusOnTab: false
        HoverHandler { cursorShape: Qt.SplitHCursor }
        property real startWidth: 0
        DragHandler {
            id: resizeDrag
            target: null
            xAxis.enabled: true; yAxis.enabled: false
            cursorShape: Qt.SplitHCursor
            onActiveChanged: if (active) resizeHandle.startWidth = root.width
            onTranslationChanged: if (active) root.setWidthPx(resizeHandle.startWidth + translation.x)
        }
        TapHandler {
            onDoubleTapped: root.resetWidth()
            onTapped: resizeHandle.forceActiveFocus()
        }
        Keys.onLeftPressed: root.setWidthPx(root.width - 20)
        Keys.onRightPressed: root.setWidthPx(root.width + 20)
        Rectangle { anchors.fill: parent; visible: resizeHandle.activeFocus || resizeDrag.active; color: root.th.brand; opacity: 0.6 }
        Accessible.role: Accessible.Slider
        // Teams' divider: "Resize {direction} panel", the side it grows from.
        Accessible.name: qsTr("Resize %1 panel").arg(Qt.application.layoutDirection === Qt.RightToLeft ? qsTr("right", "framework:k1zo9i9g2") : qsTr("left", "framework:k3z7dwz65"))
        Accessible.description: Math.round(root.width) + "px"
    }

    component HeaderButton: Rectangle {
        id: hb
        property alias icon: hbIcon.name
        property int iconSize: 20
        property color iconColor: root.th.textStrong
        /// Its tooltip ("" for none).
        property string tip: ""
        signal clicked()
        width: 32; height: 32; radius: root.th.radius
        color: hbHover.hovered ? root.th.hover : "transparent"
        HoverHandler { id: hbHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: hb.clicked() }
        FluentIcon { id: hbIcon; anchors.centerIn: parent; size: hb.iconSize; color: root.th.onFill(hb, hb.iconColor) }
        // The keyboard's: a menu it opened gives it the focus back (Esc,
        // Shift+Tab), with Fluent's outline; Enter / Space press it.
        Rectangle {
            visible: hb.activeFocus
            anchors.fill: parent; radius: root.th.radius; color: "transparent"
            border.width: 2; border.color: root.th.pick("#000000", "#FFFFFF", "#FFFFFF")
        }
        Keys.onPressed: e => {
            if (e.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) return
            if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) { e.accepted = true; hb.clicked() }
        }
        ToolTip.visible: hb.tip !== "" && hbHover.hovered
        ToolTip.delay: 600
        ToolTip.text: hb.tip
        Accessible.role: Accessible.Button
    }

    // Header: "Chat", then more / filter / new message (with its menu).
    Item {
        id: header
        width: parent.width; height: 61
        readonly property string title: root.pane === "teams" ? qsTr("Teams") : qsTr("Chat")
        Text {
            x: 32; y: 19
            textFormat: Text.PlainText
            text: header.title
            font.family: root.th.font; font.pixelSize: 18; font.weight: Font.Bold
            color: root.th.text
        }
        HeaderButton {
            id: moreList
            x: root.width - 126; y: 15; icon: "more-20"
            tip: qsTr("More list options")
            Accessible.name: root.newItemsToTry ? qsTr("More list options. New items to try") : qsTr("More list options")
            onClicked: listMenu.open()
            // Teams' new-items dot (a CounterBadge dot, 6 px, the brand)
            // after the icon's top end while there are new items to try.
            Rectangle {
                visible: root.newItemsToTry
                x: 26; y: 6; width: 6; height: 6; radius: 3
                color: root.th.brandFill
            }
            // Teams' ··· More list options ($L, measured on Teams web
            // 2026-11-16): below-start, 248 wide; Mark all as read (a split
            // item in the unified list: All / All chats / All channels /
            // All communities), Collapse all sections | Customize view |
            // Your teams and channels, Your communities. The Chat-only list
            // has no split and stops after Customize view.
            MenuPopup {
                id: listMenu
                y: parent.height + 4
                submenuMinWidth: 0
                // Teams' menu measures 248 (its Segoe text is a little wider);
                // 24rem while there are new items to try.
                minRowWidth: root.newItemsToTry ? 376 : 240
                items: root.listMenuItems
                onPicked: i => root.listMenuPicked(root.listMenuItems[i].key)
                onSubPicked: (i, j) => root.markAllRead(root.listMenuItems[i].submenu[j].appType)
            }
        }
        // Teams' filter toggle (sticky-filter-v2-button, Teams web
        // 2026-11-27): its magnifier filled and brand while the box is open;
        // "Show filter text box" (Ctrl+Shift+F) / "Close filter text box".
        HeaderButton {
            id: filterToggle
            x: root.width - 94; y: 15
            icon: root.filtering ? "list-filter-search-20-filled" : "list-filter-search-20"
            iconColor: root.filtering ? root.th.brand : root.th.textStrong
            tip: root.filtering ? qsTr("Close filter text box") : qsTr("Show filter text box") + " (Ctrl+Shift+F)"
            Accessible.name: root.filtering ? qsTr("Close filter text box") : qsTr("Show filter text box")
            onClicked: root.filtering ? root.closeFilter() : root.openFilter()
        }
        HeaderButton {
            x: root.width - 62; y: 14; width: 26; icon: "compose-20"
            Accessible.name: qsTr("New message")
            onClicked: root.newChat()
        }
        HeaderButton {
            id: newItems
            x: root.width - 36; y: 14; width: 20; icon: "chevron-down-12"; iconSize: 12
            tip: qsTr("New items"); Accessible.name: qsTr("New items")
            onClicked: newMenu.open()
            // Teams' New items (Nb; Teams desktop on testpc2 and Teams web,
            // 2026-11-27), below the chevron with their ends lined up.
            MenuPopup {
                id: newMenu
                x: parent.width - width; y: parent.height + 4
                wrapLabels: true
                items: root.newItems
                onPicked: i => root.newItemPicked(root.newItems[i].key)
            }
        }
    }

    // ---- Filter pills (Teams' sticky filter) ----
    // 24 tall, 4 apart, border 0.67 NeutralStroke1, 12/16 NeutralForeground2,
    // padding 8; chosen: BrandForeground2 (#444791) fill, white text.
    // Each view's pills in Teams' order (seen on winpc, 2026-11-21 and
    // 2026-11-29): the combined list Unread, Channels, Chats, then Meeting
    // chats, Unmuted and Communities (Teams' resolver appends it where Viva
    // Engage is on); the separate view's Chat Unread, Chats, Unmuted,
    // Meeting chats, its Teams app Unread, Channels, Communities; a personal
    // account Unread, Meeting chats, Unmuted. (An explicit order: sorting
    // with a comparator that returns 0 isn't stable in the QML engine and
    // shuffled them, C-01.)
    readonly property var pillAll: ({
        unread: { key: "unread", label: qsTr("Unread"), keys: "Ctrl+Alt+U" },
        channels: { key: "channels", label: qsTr("Channels"), keys: "Ctrl+Alt+A" },
        chats: { key: "chats", label: qsTr("Chats"), keys: "Ctrl+Alt+C" },
        meetings: { key: "meetings", label: qsTr("Meeting chats"), keys: "Ctrl+Alt+B" },
        unmuted: { key: "unmuted", label: qsTr("Unmuted"), keys: "Ctrl+Alt+Q" },
        communities: { key: "communities", label: qsTr("Communities"), keys: "" }
    })
    readonly property var pillOrder: personal ? ["unread", "meetings", "unmuted"]
        : pane === "chats" ? ["unread", "chats", "unmuted", "meetings"]
        : pane === "teams" ? ["unread", "channels", "communities"]
        : ["unread", "channels", "chats", "meetings", "unmuted", "communities"]
    readonly property var pillDefs: pillOrder.filter(k => k !== "communities" || hasCommunities).map(k => pillAll[k])
    onPaneChanged: { restoreSticky(); updateJump() }
    function pillOn(k) { return k === "unread" ? unreadOn : category === k }
    FontMetrics { id: pillMetrics; font.family: root.th.font; font.pixelSize: 12 }
    function pillWidth(label) { return Math.ceil(pillMetrics.advanceWidth(label)) + 18 }
    // Pills that fit in the first row (the list's width less 70); the chosen ones first in
    // priority, the rest in order.
    readonly property var pillRows: {
        const room = root.width - 70
        const w = pillDefs.map(p => pillWidth(p.label))
        const keep = pillDefs.map(() => true)
        const total = () => pillDefs.reduce((s, p, i) => s + (keep[i] ? w[i] + 4 : 0), -4)
        for (let i = pillDefs.length - 1; i >= 0 && total() > room; i--) if (!pillOn(pillDefs[i].key)) keep[i] = false
        // More filters' rows: the rest in order, wrapped at the same width
        // (Teams at 320: Meeting chats and Unmuted, then Communities).
        const second = pillDefs.filter((p, i) => !keep[i])
        const more = []
        let row = [], used = -4
        for (const p of second) {
            const pw = pillWidth(p.label) + 4
            if (row.length > 0 && used + pw > room) { more.push(row); row = []; used = -4 }
            row.push(p); used += pw
        }
        if (row.length > 0) more.push(row)
        return { first: pillDefs.filter((p, i) => keep[i]), second: second, more: more }
    }
    readonly property bool secondRow: moreFiltersOpen && pillRows.second.length > 0
    readonly property int moreRows: secondRow ? pillRows.more.length : 0
    component Pill: Rectangle {
        id: pill
        property var def
        readonly property bool on: root.pillOn(def.key)
        height: 24; radius: 12
        width: root.pillWidth(def.label)
        color: on ? root.th.brandForeground2 : (pillHover.hovered ? root.th.rowHover : "transparent")
        border.width: 0.67
        border.color: on ? root.th.brandForeground2 : (pillHover.hovered ? root.th.strokeHover : root.th.stroke)
        HoverHandler { id: pillHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.setChip(pill.def.key) }
        Text {
            anchors.centerIn: parent
            textFormat: Text.PlainText
            text: pill.def.label
            font.family: root.th.font; font.pixelSize: 12
            color: root.th.onFill(pill, pill.on ? "white" : root.th.textStrong)
        }
        ToolTip.visible: pillHover.hovered
        ToolTip.delay: 600
        ToolTip.text: pill.def.keys ? pill.def.label + " (" + pill.def.keys + ")" : pill.def.label
        Accessible.role: Accessible.Button
        Accessible.name: pill.def.label
        Accessible.checkable: true
        Accessible.checked: pill.on
    }
    Row {
        visible: root.filtersShown
        x: 32; y: 69 + root.filterBoxH
        spacing: 4
        Repeater { model: root.pillRows.first; Pill { required property var modelData; def: modelData } }
    }
    Repeater {
        model: root.secondRow && root.filtersShown ? root.pillRows.more : []
        Row {
            required property var modelData
            required property int index
            x: 32; y: 101 + 32 * index + root.filterBoxH
            spacing: 4
            Repeater { model: parent.modelData; Pill { required property var modelData; def: modelData } }
        }
    }
    // More filters / Fewer filters: only when pills overflow.
    HeaderButton {
        visible: root.pillRows.second.length > 0 && root.filtersShown
        x: root.width - 38; y: 65 + root.filterBoxH; width: 24; height: 24; radius: 4
        icon: root.moreFiltersOpen ? "chevron-up-16" : "chevron-down-16"; iconSize: 16
        iconColor: root.moreFiltersOpen ? root.th.brand : root.th.textStrong
        onClicked: root.moreFiltersOpen = !root.moreFiltersOpen
        ToolTip.visible: false
        Accessible.name: root.moreFiltersOpen ? qsTr("Fewer filters") : qsTr("More filters")
    }
    // "Show filter text box" (Teams web 2026-11-27, at 360 wide): a 32 px
    // box 32 in and 16 from the end, 11 under the header, white with
    // Fluent's shadow 2 and radius 4, no icon; the text 13 in (14/20,
    // NeutralForeground4 placeholder); a 2 px brand line along its bottom
    // while it has the focus; with text, Clear filter text (24 px, a 20 px
    // dismiss, 6 from its end).
    Item {
        id: filterBox
        visible: root.filtering
        x: 32; y: 72; width: root.width - 48; height: 32
        FluentSurface { anchors.fill: parent; depth: 2; radius: 4; color: root.th.input }
        Rectangle {
            visible: filterField.activeFocus
            anchors.bottom: parent.bottom; width: parent.width; height: 2; radius: 1
            color: root.th.brand
        }
        TextInput {
            id: filterField
            x: 13; width: parent.width - x - (clearFilter.visible ? 36 : 12)
            anchors.verticalCenter: parent.verticalCenter
            font.family: root.th.font; font.pixelSize: root.th.base
            color: root.th.text
            selectionColor: root.th.brand; selectedTextColor: "white"
            clip: true
            maximumLength: 100
            onTextChanged: { if (!text) { filterDebounce.stop(); root.nameFilter = "" } else filterDebounce.restart() }
            Keys.onEscapePressed: root.closeFilter()
            Text { visible: !filterField.text; width: filterField.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: root.filterLabel; color: root.th.textTertiary; font: filterField.font }
            Accessible.role: Accessible.EditableText
            Accessible.name: root.filterLabel
        }
        Rectangle {
            id: clearFilter
            visible: filterField.text.length > 0
            x: parent.width - 6 - width; anchors.verticalCenter: parent.verticalCenter
            width: 24; height: 24; radius: 4
            color: clh.hovered ? root.th.hover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: clh.hovered ? "dismiss-20-filled" : "dismiss-20"; size: 20; color: root.th.onFill(clearFilter, root.th.textStrong) }
            HoverHandler { id: clh; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { filterField.text = ""; filterField.forceActiveFocus() } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Clear filter text")
        }
    }

    // ---- The list ----
    Flickable {
        id: list
        y: root.filterBoxH + (!root.filtersShown ? 66 : 106 + 32 * root.moreRows)
        width: parent.width - 1
        height: parent.height - y - (root.jumpShown ? jumpBar.height : 0)
        onContentYChanged: root.updateJump()
        // (Just after: the bar showing changes this height, so working it
        // out while the height is being set re-entered the height's own
        // binding, "Binding loop detected for property height", TASK-0443.)
        onHeightChanged: Qt.callLater(root.updateJump)
        clip: true
        contentHeight: listCol.height + 8
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        Column {
            id: listCol
            width: list.width
            // Teams' tree (role tree): "Filter active" while a filter is on
            // (measured on Teams web 2026-12-09; "Teams" otherwise in the
            // combined list).
            Accessible.role: Accessible.Tree
            Accessible.name: root.filtered ? qsTr("Filter active") : root.pane === "combined" ? qsTr("Teams") : header.title
            // Copilot: a single row above Quick views (Teams'
            // list-item-metaos-copilot, measured 32 tall at the list's top),
            // which opens Copilot beside the list as Teams hosts it.
            // It stays while the list is filtered (Teams web 2026-11-27:
            // text, Unread and the Chats pill all kept it).
            ListRow {
                visible: root.showCopilot && root.pane !== "teams"
                height: visible ? 32 : 0
                label: qsTr("Copilot"); icon: "mo-copilot"; navId: "copilot"
                selected: root.copilotOpen
                onClicked: root.openCopilot()
            }
            // (No gap under it: Teams 26334 puts the first section right
            // after the Copilot row, testpc2 2026-12-12.)
            // Teams free's chat requests.
            ListRow {
                visible: root.personal && root.requests.length > 0 && !root.filtered
                height: visible ? 32 : 0
                label: qsTr("Requests"); icon: "mail-20"; navId: "requests"
                selected: root.requestsOpen
                unread: root.requestsUnread > 0
                badge: root.requestsUnread
                plainBadge: true
                onClicked: root.openRequests()
            }
            Item { width: 1; height: root.personal && root.requests.length > 0 && !root.filtered ? 10 : 0 }
            // Sections and their rows are keyed models kept in step with
            // the data (syncKeys, syncRows): an update (a chat hidden or
            // shown, a new message, presence) changes only the rows it
            // touched, instead of building every row of the list again
            // (with hundreds of chats, a burst of pushed updates rebuilt
            // the list each time and ran memory up by gigabytes).
            Repeater {
                model: sectionModel
                Column {
                    id: sec
                    required property string key
                    // (The load error stands alone, as Teams'.)
                    visible: !root.loadFailed
                    readonly property var modelData: root.sectionByKey[key] || root.emptySection
                    readonly property var folder: modelData.folder
                    // Each row's data and its JSON (to tell what changed),
                    // and its item, by row key; changed in place. (Maps:
                    // objects whose keys come and go crash V4 in time,
                    // see Conversation's rowStore, TASK-0518.)
                    readonly property var rowData: new Map()
                    readonly property var rowJson: new Map()
                    readonly property var rowItems: new Map()
                    ListModel { id: rowModel }
                    function syncRows() {
                        // (From modelData: folder may not have caught up yet.)
                        const d = sec.modelData || root.emptySection
                        const rows = d.folder && d.folder.expanded ? d.rows : []
                        const keys = [], seen = {}
                        for (const r of rows) {
                            const k = root.rowKey(r)
                            if (seen[k]) continue
                            seen[k] = true
                            keys.push(k)
                            const j = JSON.stringify(r)
                            if (sec.rowJson.get(k) === j) continue
                            sec.rowJson.set(k, j)
                            sec.rowData.set(k, r)
                            const item = sec.rowItems.get(k)
                            if (item) item.row = r
                        }
                        for (const k of Array.from(sec.rowJson.keys())) if (!seen[k]) { sec.rowJson.delete(k); sec.rowData.delete(k) }
                        root.syncKeys(rowModel, keys)
                    }
                    onModelDataChanged: syncRows()
                    // (The Jump to bar watches where Teams and channels is.)
                    readonly property bool teamsSection: folder.kind === "TeamsAndChannels"
                    onTeamsSectionChanged: if (teamsSection) root.teamsSectionItem = sec; else if (root.teamsSectionItem === sec) root.teamsSectionItem = null
                    onYChanged: if (teamsSection) root.updateJump()
                    Component.onCompleted: { syncRows(); if (teamsSection) root.teamsSectionItem = sec }
                    Component.onDestruction: if (root.teamsSectionItem === sec) root.teamsSectionItem = null
                    width: list.width
                    // Quick views end with a hairline (12 below, the next
                    // section 4 after it).
                    SectionHeader {
                        navId: "sec:" + root.sectionKey(sec.folder)
                        folderId: sec.folder.id || ""
                        label: root.folderTitle(sec.folder)
                        open: sec.folder.expanded
                        hasMenu: root.sectionHasMenu(sec.folder)
                        seeRead: root.unreadOnly(sec.folder)
                        badge: sec.folder.expanded ? 0 : root.sectionBadge(sec.folder)
                        strong: sec.folder.kind === "QuickViews" && root.quickViewsUnread > 0
                        emoji: sec.folder.emoji || ""
                        onSeeReadRequested: anchor => root.openSeeRead(sec.folder, anchor)
                        onToggled: root.backendRef.folderAction(sec.folder.expanded ? "collapse" : "expand", JSON.stringify({ id: sec.folder.id }))
                        onMenuRequested: (px, py) => root.openSectionMenu(sec.folder, this, px, py)
                    }
                    Item { width: 1; height: sec.folder.expanded && sec.modelData.rows.length > 0 ? 4 : 0 }
                    Repeater {
                        model: rowModel
                        RowLoader {
                            id: rowLoader
                            required property string key
                            width: list.width
                            // Set once here; syncRows hands it new data.
                            row: sec.rowData.get(key)
                            section: sec.folder
                            Component.onCompleted: sec.rowItems.set(key, rowLoader)
                            Component.onDestruction: if (sec.rowItems.get(key) === rowLoader) sec.rowItems.delete(key)
                            sourceComponent: !row ? null
                                : row.type === "chat" ? chatRowComp
                                : row.type === "channel" ? channelRowComp
                                : row.type === "team" ? teamComp
                                : row.type === "slice" ? sliceComp
                                : row.type === "seeAllTeams" ? seeAllComp
                                : row.type === "newMessage" ? newMessageComp
                                : row.type === "community" ? communityComp
                                : row.type === "seeMore" ? seeMoreComp
                                : joinCommunitiesComp
                        }
                    }
                    Item { width: 1; height: sec.folder.kind === "QuickViews" ? 12 : 8 }
                    Rectangle { visible: sec.folder.kind === "QuickViews"; x: 16; width: list.width - 32; height: 1; color: root.th.divider }
                    Item { width: 1; height: sec.folder.kind === "QuickViews" ? 4 : 0 }
                }
            }
            // The list couldn't load (Teams' simpleCollabLeftRailErrorLabel):
            // "We ran into a problem getting your chats and channels." and
            // Retry, which loads it again.
            Column {
                visible: root.loadFailed
                width: list.width
                topPadding: 40
                spacing: 8
                Text {
                    x: 32; width: list.width - 64
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.Wrap
                    textFormat: Text.PlainText
                    text: root.pane === "chats" ? qsTr("We ran into a problem getting your chats.") : root.pane === "teams" ? qsTr("We ran into a problem getting your channels.") : qsTr("We ran into a problem getting your chats and channels.")
                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                    color: root.th.text
                }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: qsTr("Retry"); font.family: root.th.font; font.pixelSize: 14; color: root.th.brand
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.retryLoad() }
                    Accessible.role: Accessible.Button; Accessible.name: qsTr("Retry")
                    Accessible.onPressAction: root.retryLoad()
                }
            }
            // Teams' empty filter result: with Unread alone "You're all
            // caught up!"; with text (or another pill) its magnifier picture
            // and "We didn't find any matches." (Teams web 2026-12-09: the
            // 200 px picture 40 under the list's top, the text 19 under it,
            // Clear filters, 16/20 brand, under that). The list itself is
            // then named "Filter active" (listCol).
            Column {
                readonly property bool noMatch: root.nameFilter.length > 0 || !root.unreadOn
                visible: root.nothingShown && !root.loadFailed
                width: list.width
                // (40 from the list's top, the Copilot row included.)
                topPadding: root.showCopilot && root.pane !== "teams" ? 4 : 40
                spacing: 0
                Image {
                    asynchronous: true
                    x: (list.width - width) / 2; width: 200; height: parent.noMatch ? 200 : 204
                    source: !parent.visible ? "" : parent.noMatch ? "../assets/illustrations/filter-no-match.svg" : "../assets/illustrations/all-caught-up.svg"
                    sourceSize: Qt.size(400, parent.noMatch ? 400 : 408)
                }
                Item { width: 1; height: 19 }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: parent.noMatch ? qsTr("We didn't find any matches.", "simpleCollab:k1pyd0kkx") : qsTr("You're all caught up!")
                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
                }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: qsTr("Clear filters"); font.family: root.th.font; font.pixelSize: 16; color: root.th.brand
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.clearFilters() }
                    Accessible.role: Accessible.Link; Accessible.name: qsTr("Clear filters")
                }
            }
        }
        // Where the dragged row would go (Teams' 2 px line).
        Rectangle {
            id: dropLine
            visible: !!root.dropAt
            z: 5
            x: 16 + 2.875; width: list.width - 32 - 5.75; height: 2
            y: root.dropAt ? root.dropAt.lineY : 0
            color: root.th.text
        }
    }

    // ---- Jump to Teams and channels (Teams' left-rail-teams-and-channels-
    // jumper, enableSimpleCollabLeftRailTeamsAndChannelsJumper; measured on
    // Teams web 2026-11-27 at 360 wide) ----
    // In the unified list, while the Teams and channels section is below
    // what the list shows (Teams' observer: not in view and not above it),
    // a 42 px toolbar "Jump to" sits under the list: a 2 px rule (16 in;
    // 1 px 5 % black over 1 px 10 % black) and the section's name as a
    // 40 px button (14/20 NeutralForeground2, 32 in; bold NeutralForeground1
    // while a channel there is unread; brand with a 16 px arrow down 4
    // after it on hover). The list ends above it. Clicking it opens the
    // section if it's collapsed and scrolls it to the top.
    /// Teams and channels' section (its delegate; var, as its `folder`
    /// is read here too).
    property var teamsSectionItem: null
    onTeamsSectionItemChanged: updateJump()
    property bool jumpShown: false
    function updateJump() {
        const s = teamsSectionItem
        if (pane !== "combined" || !s || !s.visible) { jumpShown = false; return }
        // The bar takes the list's bottom while it shows, so it hides only
        // once the section is in the smaller view (no flicker either way).
        const below = s.y >= list.contentY + list.height
        if (jumpShown !== below) jumpShown = below
    }
    readonly property bool teamsUnread: shownTeams.some(t => t.channels.some(c => c.unread))
    property bool pendingJump: false
    function jumpToTeams() {
        const s = teamsSectionItem
        if (!s) return
        if (!s.folder.expanded && s.folder.id) { pendingJump = true; jumpTimer.restart(); root.backendRef.folderAction("expand", JSON.stringify({ id: s.folder.id })) }
        scrollToTeams()
        root.forceActiveFocus()
    }
    function scrollToTeams() {
        const s = teamsSectionItem
        if (s) list.contentY = Math.max(0, Math.min(s.y, list.contentHeight - list.height))
    }
    // An opened section's rows arrive with the folders' answer: scroll once more.
    Timer { id: jumpTimer; interval: 3000; onTriggered: root.pendingJump = false }
    Connections { target: listCol; function onHeightChanged() { if (root.pendingJump) root.scrollToTeams(); root.updateJump() } }
    function jumpBarForTest() { return jumpBar }
    Item {
        id: jumpBar
        visible: root.jumpShown
        anchors.bottom: parent.bottom
        width: parent.width - 1; height: 42
        Accessible.role: Accessible.ToolBar
        Accessible.name: qsTr("Jump to")
        Column {
            x: 16; width: parent.width - 32
            Rectangle { width: parent.width; height: 1; color: root.th.pick("#0D000000", "#0DFFFFFF", "#FFFFFF") }
            Rectangle { width: parent.width; height: 1; color: root.th.pick("#1A000000", "#1AFFFFFF", "#FFFFFF") }
        }
        Item {
            id: jumpButton
            x: 16; y: 2; width: parent.width - 32; height: 40
            Text {
                id: jumpText
                x: 16; anchors.verticalCenter: parent.verticalCenter
                width: Math.min(implicitWidth, parent.width - x - 36)
                elide: Text.ElideRight
                textFormat: Text.PlainText
                // ("Channels" with Display ▸ Channels only, as its header.)
                text: root.folderTitle(root.folders.find(f => f.kind === "TeamsAndChannels") || { kind: "TeamsAndChannels" })
                font.family: root.th.font; font.pixelSize: root.th.base
                font.weight: root.teamsUnread ? Font.DemiBold : Font.Normal
                color: jumpHover.hovered ? root.th.brand : root.teamsUnread ? root.th.text : root.th.textSecondary
            }
            FluentIcon {
                visible: jumpHover.hovered
                x: jumpText.x + jumpText.width + 4; anchors.verticalCenter: parent.verticalCenter
                name: "arrow-down-20"; size: 16; color: root.th.brand
            }
            HoverHandler { id: jumpHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.jumpToTeams() }
            Accessible.role: Accessible.Button
            Accessible.name: jumpText.text
            Accessible.onPressAction: root.jumpToTeams()
        }
    }

    /// A row's Loader: the row it shows and its section, read by the row
    /// components through their parent (`parent as RowLoader`).
    component RowLoader: Loader {
        property var row
        property var section
    }
    Component { id: chatRowComp; ChatRow { chat: (parent as RowLoader)?.row ? (parent as RowLoader).row.chat : ({}); section: (parent as RowLoader)?.section ?? null } }
    Component { id: channelRowComp; ChannelRow { channel: (parent as RowLoader)?.row ? (parent as RowLoader).row.channel : ({}); team: (parent as RowLoader)?.row ? (parent as RowLoader).row.team : ({}); flat: !!(parent as RowLoader)?.row && (parent as RowLoader).row.flat === true; section: parent && !((parent as RowLoader).row && (parent as RowLoader).row.flat) ? (parent as RowLoader).section : null; indent: 32 } }
    Component { id: teamComp; TeamRows { team: (parent as RowLoader)?.row ? (parent as RowLoader).row.team : ({ name: "", channels: [] }) } }
    Component {
        id: sliceComp
        ListRow {
            label: (parent as RowLoader).row.label; icon: (parent as RowLoader).row.icon; navId: "slice:" + (parent as RowLoader).row.key
            unread: (parent as RowLoader).row.unread > 0; badge: (parent as RowLoader).row.badge || 0; marks: true
            strong: (parent as RowLoader).row.strong === true; isNew: (parent as RowLoader).row.isNew === true
            selected: (parent as RowLoader).row.key === "mentions" ? root.mentionsOpen : (parent as RowLoader).row.key === "drafts" ? root.draftsOpen : root.quickOpen === (parent as RowLoader).row.key
            onClicked: root.openSliceKey((parent as RowLoader).row.key)
            moreLabel: root.sliceMenuItems((parent as RowLoader).row.key).length ? qsTr("More quick view options") : ""
            onMoreRequested: (anchor, px, py) => root.openSliceMenu((parent as RowLoader).row.key, "slice:" + (parent as RowLoader).row.key, anchor, px, py)
        }
    }
    Component {
        id: newMessageComp
        ListRow { label: qsTr("New message"); icon: "compose-20"; navId: "newMessage"; selected: root.composing; onClicked: root.openComposing() }
    }
    // See all your teams: Teams' Your teams and channels page (the row
    // shows as chosen while it's open).
    Component {
        id: seeAllComp
        Item {
            width: list.width; height: 28
            id: seeAllRow
            Component.onCompleted: root.rowsForTest["seeAllTeams"] = seeAllRow
            Component.onDestruction: if (root.rowsForTest["seeAllTeams"] === seeAllRow) delete root.rowsForTest["seeAllTeams"]
            Rectangle {
                x: 16; width: parent.width - 32; height: 28; radius: root.th.radius
                color: root.yourTeamsOpen ? root.th.selected : "transparent"
                border.color: root.ringColor; border.width: root.ringOn("seeAllTeams") ? 2 : 0
            }
            Text {
                // (Channels only: "See all your teams and channels".)
                x: 31; y: 4; textFormat: Text.PlainText; text: (parent.parent as RowLoader)?.row?.flat ? qsTr("See all your teams and channels") : qsTr("See all your teams"); font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.brand
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.openYourTeams() }
                Accessible.role: Accessible.Link; Accessible.name: text
            }
        }
    }
    Component {
        id: joinCommunitiesComp
        Item {
            id: joinRow
            width: list.width; height: 28
            Component.onCompleted: root.rowsForTest["joinCommunities"] = joinRow
            Component.onDestruction: if (root.rowsForTest["joinCommunities"] === joinRow) delete root.rowsForTest["joinCommunities"]
            Rectangle { x: 16; width: parent.width - 32; height: 28; radius: root.th.radius; color: "transparent"; border.color: root.ringColor; border.width: root.ringOn("joinCommunities") ? 2 : 0 }
            Text {
                x: 31; y: 4; text: qsTr("Join communities"); font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.brand
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.openCommunities() }
                Accessible.role: Accessible.Link; Accessible.name: qsTr("Join communities")
            }
        }
    }

    // See more (Teams' see-more button under a paged section): 28 tall, the
    // label 14/20 bold (700) in the brand colour (#5B5FC7) 36 in, and the unread
    // chats still below it in Teams' count badge (16 px, the brand, 12 from
    // the row's end), as on winpc (2026-11-29, 1.5x).
    Component {
        id: seeMoreComp
        Item {
            id: sm
            readonly property var row: (parent as RowLoader)?.row ? (parent as RowLoader).row : ({ kind: "", count: 0 })
            width: list.width; height: 28
            readonly property string navKey: "seeMore:" + sm.row.kind
            Component.onCompleted: root.rowsForTest[sm.navKey] = sm
            Component.onDestruction: if (root.rowsForTest[sm.navKey] === sm) delete root.rowsForTest[sm.navKey]
            Rectangle {
                id: smFill
                x: 16; width: parent.width - 32; height: 28; radius: root.th.radius
                color: root.th.listRowFill(false, smHover.hovered, smTap.pressed)
                // Fluent's keyboard focus ring (Up / Down reach it).
                border.color: root.ringColor; border.width: root.ringOn(sm.navKey) ? 2 : 0
            }
            Text {
                x: 36; anchors.verticalCenter: parent.verticalCenter
                text: qsTr("See more", "simpleCollab:k3rdi2nfu")
                font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.Bold
                color: root.th.onFill(smFill, root.th.brand)
            }
            Rectangle {
                id: smBadge
                visible: sm.row.count > 0
                height: 16; radius: 8
                width: Math.max(16, smBadgeText.implicitWidth + 8)
                x: parent.width - 16 - 12 - width; anchors.verticalCenter: parent.verticalCenter
                color: root.th.brandFill
                Text {
                    id: smBadgeText
                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    text: sm.row.count > 99 ? "99+" : String(sm.row.count)
                    font.family: root.th.font; font.pixelSize: 10; font.weight: Font.DemiBold
                    color: root.th.onFill(smBadge, "white")
                }
            }
            HoverHandler { id: smHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { id: smTap; onTapped: root.seeMore(sm.row.kind) }
            Accessible.role: Accessible.TreeItem
            Accessible.name: sm.row.count > 0 ? qsTr("See more", "simpleCollab:k3rdi2nfu") + ", " + qsTr("%n unread", "", sm.row.count) : qsTr("See more", "simpleCollab:k3rdi2nfu")
            Accessible.onPressAction: root.seeMore(sm.row.kind)
        }
    }
    // A community (Teams' engage community list item, measured on Teams
    // web 2026-11-29): its 20 px picture or initials on a rounded square
    // (radius 2, Fluent's colour for the name) at 32, the name at 64; bold
    // while unread; chosen while its page is open.
    Component {
        id: communityComp
        Item {
            id: cr
            readonly property var community: (parent as RowLoader)?.row && (parent as RowLoader).row.community ? (parent as RowLoader).row.community : ({ id: "", name: "" })
            /// The section holding it ("" in Communities).
            readonly property string holder: root.sectioned[cr.community.id] || ""
            readonly property bool selected: root.communityOpen === cr.community.id && !!cr.community.id
            readonly property bool unread: cr.community.unread === true && !selected
            width: list.width; height: 32
            Rectangle {
                id: crFill
                x: 16; width: parent.width - 32; height: 32; radius: root.th.radius
                color: root.th.listRowFill(cr.selected, crHover.hovered, crTap.pressed && !crMoreHover.hovered)
                border.color: root.ringColor; border.width: root.ringOn(cr.community.id) ? 2 : 0
            }
            Avatar {
                x: 32; y: 6
                size: 20; square: true; squareRadius: 2; colorful: true
                name: cr.community.name || ""
            }
            // (Teams' name area for chats and communities ends 58 from the
            // list's edge, clear of the hovered ···; measured 2026-11-29.)
            Text {
                id: crName
                x: 64; y: 6
                width: parent.width - x - 58
                textFormat: Text.PlainText
                text: cr.community.name || ""
                elide: Text.ElideRight
                font.family: root.th.font; font.pixelSize: root.th.base
                font.weight: cr.unread ? Font.Bold : Font.Normal
                color: root.th.onFill(crFill, cr.selected || cr.unread ? root.th.text : root.th.textSecondary)
                FilterMarks { query: root.nameFilter }
            }
            function tipArgs() { return [cr.community.name || "", "", cr.width - 58, 6] }
            readonly property Item nameForTest: crName
            readonly property Item moreForTest: crMore
            Component.onCompleted: if (cr.community.id) root.rowsForTest[cr.community.id] = cr
            Component.onDestruction: if (cr.community.id && root.rowsForTest[cr.community.id] === cr) delete root.rowsForTest[cr.community.id]
            // Teams' "More community options" (as a chat row's ···).
            property var menu: null
            readonly property bool menuOpen: !!cr.menu && cr.menu.opened
            readonly property bool showMore: crHover.hovered || cr.menuOpen || root.kbOn(cr.community.id)
            Rectangle {
                id: crMore
                visible: cr.showMore
                x: parent.width - 16 - 32; y: 4; width: 24; height: 24; radius: 4
                color: crMoreHover.hovered ? root.th.hover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: crMoreHover.hovered ? "more-horizontal-20-filled" : "more-horizontal-20"; size: 20; color: root.th.onFill([crMore, crFill], root.th.textStrong) }
                FocusRing { visible: root.moreRingOn(cr.community.id) }
                HoverHandler { id: crMoreHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: cr.openMenu(0, 0, crMore) }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("More community options")
            }
            // Teams desktop 26304's community menu (OST Test Community,
            // 2026-12-11; 163 wide): Move to section ▸ (Favorites and your
            // sections, a divider, New section; Favorites even when it's
            // there), Remove from section when a section holds it, Hide |
            // Copy link | Leave.
            function openMenu(px, py, anchor) {
                const sub = []
                const fav = root.favoritesFolder
                if (fav && fav.id) sub.push({ label: qsTr("Favorites"), to: fav.id })
                for (const s of root.userSections) sub.push({ label: s.title, to: s.id })
                if (sub.length) sub.push({ separator: true })
                sub.push({ label: qsTr("New section"), icon: "folder-add-20", newSection: true })
                if (!cr.menu) cr.menu = communityMenuComp.createObject(cr)
                cr.menu.items = [
                    { key: "move", label: qsTr("Move to section"), icon: "star-20", submenu: sub },
                    cr.holder ? { key: "removeFrom", label: qsTr("Remove from section"), icon: "star-off-20" } : null,
                    { key: "hide", label: qsTr("Hide"), icon: "eye-off-20" },
                    { separator: true },
                    { key: "link", label: qsTr("Copy link"), icon: "link-20" },
                    { separator: true },
                    { key: "leave", label: qsTr("Leave"), icon: "door-arrow-left-20" }
                ].filter(i => i !== null)
                if (anchor) cr.menu.openFor(anchor)
                else cr.menu.openAt(cr, px, py)
            }
            function openKeyMenu() { cr.openMenu(0, 0, crMore) }
            Component {
                id: communityMenuComp
                MenuPopup {
                    separatorHeight: 8.6
                    onPicked: i => {
                        const k = items[i].key
                        if (k === "link") root.backendRef.communityAction("link", cr.community.id)
                        else if (k === "hide") root.backendRef.communityAction("hide", cr.community.id)
                        else if (k === "leave") root.askLeaveCommunity(cr.community)
                        else if (k === "removeFrom") root.backendRef.folderAction("remove", JSON.stringify({ item: cr.community.id, from: cr.holder }))
                    }
                    onSubPicked: (i, j) => {
                        const s = items[i].submenu[j]
                        if (s.newSection) sectionDialog.create(cr.community.id, cr.holder)
                        else if (s.to && s.to !== cr.holder) root.backendRef.folderAction("add", JSON.stringify({ item: cr.community.id, to: s.to, from: cr.holder }))
                    }
                }
            }
            HoverHandler { id: crHover; onHoveredChanged: root.rowHover(cr, hovered, ...cr.tipArgs()) }
            TapHandler { id: crTap; onTapped: point => { if (!root.onButton(crMore, cr, point)) { root.keyboardNav = false; root.focusId = cr.community.id; root.openCommunity(cr.community) } } }
            TapHandler { acceptedButtons: Qt.RightButton; onTapped: ev => cr.openMenu(ev.position.x, ev.position.y) }
            Accessible.role: Accessible.TreeItem
            Accessible.name: cr.community.name || ""
            Accessible.description: qsTr("Has context menu")
            Accessible.onPressAction: root.openCommunity(cr.community)
        }
    }
    // A community's Leave (Teams desktop 26304: a 600 x 126 dialog, "Are
    // you sure you want to leave {community}?", No / Yes).
    property var communityLeaveAsk: null
    function askLeaveCommunity(c) {
        if (!root.communityLeaveAsk) root.communityLeaveAsk = communityLeaveAskComp.createObject(root)
        root.communityLeaveAsk.community = c
        root.communityLeaveAsk.open()
        // (The keyboard starts on No, the first button, where Fluent's
        // dialog puts it, as on Teams' Remove section's Cancel; Tab reaches
        // Yes, Enter or Space presses.)
        root.communityLeaveAsk.focusNo()
    }
    function communityLeaveAskForTest() { return root.communityLeaveAsk }
    Component {
        id: communityLeaveAskComp
        Popup {
            id: leaveAsk
            property var community: ({ id: "", name: "" })
            function focusNo() { leaveNo.forceActiveFocus() }
            function leave() { leaveAsk.close(); root.backendRef.communityAction("leave", leaveAsk.community.id) }
            parent: Overlay.overlay
            modal: true; focus: true
            anchors.centerIn: Overlay.overlay
            width: Math.min(600, (Overlay.overlay ? Overlay.overlay.width : 600) - 32)
            padding: 24
            closePolicy: Popup.CloseOnEscape
            background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
            Overlay.modal: Rectangle { color: root.th.hc("#66000000", "#80000000") }
            contentItem: Column {
                spacing: 16
                Text {
                    width: parent.width; wrapMode: Text.Wrap
                    textFormat: Text.PlainText
                    text: qsTr("Are you sure you want to leave %1?").arg(leaveAsk.community.name || "")
                    font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: root.th.text
                    lineHeight: 28; lineHeightMode: Text.FixedHeight
                    Accessible.role: Accessible.Heading; Accessible.name: text
                }
                Row {
                    anchors.right: parent.right
                    spacing: 8
                    Rectangle {
                        id: leaveNo
                        width: 96; height: 32; radius: 4
                        color: leaveNoHover.hovered ? root.th.menuHover : root.th.surface
                        border.width: activeFocus ? 2 : 0.67; border.color: activeFocus ? root.th.text : root.th.stroke
                        activeFocusOnTab: true
                        Keys.onReturnPressed: leaveAsk.close()
                        Keys.onEnterPressed: leaveAsk.close()
                        Keys.onSpacePressed: leaveAsk.close()
                        Accessible.onPressAction: leaveAsk.close()
                        Text { anchors.centerIn: parent; text: qsTr("No"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(leaveNo, root.th.text) }
                        HoverHandler { id: leaveNoHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: leaveAsk.close() }
                        Accessible.role: Accessible.Button; Accessible.name: qsTr("No")
                    }
                    Rectangle {
                        id: leaveYes
                        width: 96; height: 32; radius: 4
                        color: leaveYesHover.hovered ? root.th.brandHover : root.th.brandFill
                        Text { anchors.centerIn: parent; text: qsTr("Yes"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(leaveYes, root.th.textOnBrand) }
                        HoverHandler { id: leaveYesHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: leaveAsk.leave() }
                        activeFocusOnTab: true
                        Keys.onReturnPressed: leaveAsk.leave()
                        Keys.onEnterPressed: leaveAsk.leave()
                        Keys.onSpacePressed: leaveAsk.leave()
                        Accessible.onPressAction: leaveAsk.leave()
                        Rectangle {
                            anchors.fill: parent; anchors.margins: -2; radius: 6; color: "transparent"
                            visible: leaveYes.activeFocus; border.width: 2; border.color: root.th.text
                        }
                        Accessible.role: Accessible.Button; Accessible.name: qsTr("Yes")
                    }
                }
            }
        }
    }

    // ---- Row tooltips (Teams' SimpleCollabLeftRailListItemTooltip) ----
    // After 1250 ms on a chat, channel, team or community row
    // (channelTooltipHoverDelayTimeInMs), gone as the pointer leaves: the
    // name, and under it a channel's type (Standard, Private, Shared) or a
    // team's (Public, Private, Secret). Fluent's tooltip above the row's
    // name area, its left edge at that area's end (Teams: above, align end,
    // shifted by its own width): white, radius 4, shadow 8, padding 4 11 6
    // inside a 1 px clear border, the name 12/16 and the type 10/10, at
    // most 240 wide (measured on Teams web, 2026-11-29). The name area ends
    // 58 before a chat's or community's row end, 18 before a team's, and
    // at a channel's name.
    property Item tipRow: null
    property var tipData: ({ title: "", sub: "", right: 0, top: 0 })
    function rowHover(item, on, title, sub, right, top) {
        if (on) {
            tipRow = item
            tipData = { title: title, sub: sub, right: right, top: top }
            rowTip.close()
            tipTimer.restart()
        } else if (tipRow === item) {
            tipTimer.stop()
            rowTip.close()
            tipRow = null
        }
    }
    function rowTipForTest() { return rowTip }
    /// Scroll a row into the list's view (harness).
    function revealForTest(item) {
        if (!item) return
        const y = item.mapToItem(listCol, 0, 0).y
        list.contentY = Math.max(0, Math.min(y - 120, list.contentHeight - list.height))
    }
    // (Gone with the list, and while the list scrolls.)
    onVisibleChanged: if (!visible && tipRow) rowHover(tipRow, false)
    Connections { target: list; function onContentYChanged() { if (root.tipRow) root.rowHover(root.tipRow, false) } }
    Timer {
        id: tipTimer
        interval: 1250
        onTriggered: {
            const r = root.tipRow
            if (!r || !r.visible || !root.tipData.title) return
            const p = r.mapToItem(root, root.tipData.right, root.tipData.top)
            rowTip.x = Math.min(p.x, (root.Window.window ? root.Window.window.width : 4000) - root.x - rowTip.width - 4)
            rowTip.y = p.y - rowTip.height
            rowTip.open()
        }
    }
    Popup {
        id: rowTip
        objectName: "chatListRowTip"
        padding: 0
        closePolicy: Popup.NoAutoClose
        focus: false
        width: Math.min(240, Math.max(tipTitle.implicitWidth, tipSub.visible ? tipSub.implicitWidth : 0) + 24)
        height: 5 + tipTitle.height + (tipSub.visible ? 10 : 0) + 7
        background: FluentSurface { depth: 8; radius: 4 }
        contentItem: Item {
            // (A long name wraps, as Fluent's tooltip does at 240.)
            Text {
                id: tipTitle
                x: 12; y: 5; width: rowTip.width - 24
                textFormat: Text.PlainText
                text: root.tipData.title
                wrapMode: Text.Wrap
                font.family: root.th.font; font.pixelSize: 12
                lineHeight: 16; lineHeightMode: Text.FixedHeight; verticalAlignment: Text.AlignVCenter
                color: root.th.text
            }
            Text {
                id: tipSub
                visible: text.length > 0
                x: 12; y: 5 + tipTitle.height; width: rowTip.width - 24; height: 10
                textFormat: Text.PlainText
                text: root.tipData.sub
                elide: Text.ElideRight
                font.family: root.th.font; font.pixelSize: 10
                lineHeight: 10; lineHeightMode: Text.FixedHeight; verticalAlignment: Text.AlignVCenter
                color: root.th.text
            }
        }
    }
    /// A channel's name in the list: under its team its own; shown alone
    /// (in a section, or Channels only) a General channel reads as its team
    /// (Teams' enableSimpleCollabTeamNameOverGeneralChannel, live on; Teams
    /// web 2026-12-09: "OST Test Team" for its General), others as
    /// "{channel} ({team})" in a section and by their name in Channels only.
    function channelTitle(ch, team, alone, flat) {
        if (!alone) return ch.name || ""
        if (ch.general) return team ? team.name || "" : ch.name || ""
        return flat || !team ? ch.name || "" : (ch.name || "") + " (" + (team.name || "") + ")"
    }
    /// A channel's type as Teams' tooltip names it.
    function channelTypeLabel(ch) {
        return ch.channel_type === 2 ? qsTr("Shared", "simpleCollab:k1n9yvrnz")
            : ch.channel_type === 1 ? qsTr("Private", "simpleCollab:k19459igz")
            : qsTr("Standard", "simpleCollab:kb8q082mj")
    }
    /// A team's visibility as Teams' tooltip names it.
    function teamTypeLabel(t) {
        return t["public"] ? qsTr("Public", "simpleCollab:k9hp6raae")
            : t.secret ? qsTr("Secret", "simpleCollab:k4a80w07x")
            : qsTr("Private", "simpleCollab:k120r7lzw")
    }

    // ---- Section menu and dialogs ----
    // Teams' section ··· / right-click menu by kind (measured on Teams web
    // 2026-12-09; headings 12/600 NeutralForeground3, 32 tall; the radio
    // items checked): Chats: View (All, Unread only); Favorites and your
    // sections: View, Sort (Custom, Most recent) | Rename section, Remove
    // section; Teams and channels: View, Display (Teams and channels,
    // Channels only; Channels only adds Sort: Most recent, A-Z) | Your
    // teams and channels; Communities: Sort (Most recent, A-Z) | Join
    // communities, Your communities. Quick views has none. Each choice is
    // saved on the server at once (Teams' updateConversationFolder).
    property var menuSection: null
    function sectionMenuItems(f) {
        const view = f.view === "UnreadOnly" ? "UnreadOnly" : "All"
        const views = [{ heading: qsTr("View") },
            { key: "view:All", label: qsTr("All"), checked: view === "All" },
            { key: "view:UnreadOnly", label: qsTr("Unread only"), checked: view === "UnreadOnly" }]
        const recentAz = sort => [{ heading: qsTr("Sort") },
            { key: "sort:MostRecent", label: qsTr("Most recent"), checked: sort !== "NameAlphabetical" },
            { key: "sort:NameAlphabetical", label: qsTr("A-Z"), checked: sort === "NameAlphabetical" }]
        if (f.kind === "RecentChats") return views
        if (f.kind === "Favorites" || root.isUsers(f)) {
            const custom = (f.sort || "UserDefinedCustomOrder") === "UserDefinedCustomOrder"
            return views.concat([{ heading: qsTr("Sort") },
                { key: "sort:UserDefinedCustomOrder", label: qsTr("Custom"), checked: custom },
                { key: "sort:MostRecent", label: qsTr("Most recent"), checked: !custom },
                { separator: true },
                { key: "rename", label: qsTr("Rename section"), icon: "rename-20" },
                { key: "remove", label: qsTr("Remove section"), icon: "delete-20" }])
        }
        if (f.kind === "TeamsAndChannels") {
            const tree = f.hierarchical !== false
            return views.concat([{ heading: qsTr("Display") },
                { key: "display:tree", label: qsTr("Teams and channels"), checked: tree },
                { key: "display:flat", label: qsTr("Channels only"), checked: !tree }],
                tree ? [] : recentAz(f.sort),
                [{ separator: true }, { key: "yourTeams", label: qsTr("Your teams and channels") }])
        }
        if (f.kind === "EngageCommunities")
            return recentAz(f.sort).concat([{ separator: true }, { key: "joinCommunities", label: qsTr("Join communities") }, { key: "yourCommunities", label: qsTr("Your communities") }])
        return []
    }
    function openSectionMenu(f, item, px, py) {
        if (!root.sectionHasMenu(f)) return
        menuSection = f
        sectionMenu.items = root.sectionMenuItems(f)
        const p = item.mapToItem(root, px, py)
        sectionMenu.x = Math.min(p.x, root.width - sectionMenu.implicitWidth - 8)
        sectionMenu.y = p.y
        sectionMenu.open()
    }
    function sectionPicked(f, key) {
        if (key === "rename") sectionDialog.rename(f)
        else if (key === "remove") sectionDialog.remove(f)
        else if (key === "yourTeams") root.openYourTeams()
        else if (key === "joinCommunities") root.openCommunities()
        else if (key === "yourCommunities") root.openCommunities()
        else if (key.indexOf("view:") === 0) {
            const v = key.slice(5)
            if (v === (f.view === "UnreadOnly" ? "UnreadOnly" : "All")) return
            root.backendRef.folderAction("update", JSON.stringify({ id: f.id, view: v }))
            // Teams: back to All while the list is filtered, the filter
            // still hides some of the section.
            if (v === "All" && root.filtered) root.appBackend.showToast(qsTr("View switched to All. Clear filter to see all items in section."), "info")
        }
        else if (key.indexOf("sort:") === 0) { if (key.slice(5) !== f.sort) root.backendRef.folderAction("update", JSON.stringify({ id: f.id, sort: key.slice(5) })) }
        else if (key.indexOf("display:") === 0) {
            const tree = key === "display:tree"
            if (tree !== (f.hierarchical !== false)) root.backendRef.folderAction("update", JSON.stringify({ id: f.id, hierarchical: tree }))
        }
    }
    MenuPopup {
        id: sectionMenu
        onPicked: i => root.sectionPicked(root.menuSection, items[i].key)
    }
    // A section's See read (Teams' eye button beside its ··· while it shows
    // Unread only): a flyout under it (262 wide) listing the section's read
    // items, which open from there.
    property var seeReadSection: null
    function openSeeRead(f, anchor) {
        root.seeReadSection = f
        const p = anchor.mapToItem(root, 0, anchor.height)
        seeReadPopup.x = Math.min(p.x, root.width - seeReadPopup.width - 4)
        seeReadPopup.y = p.y
        seeReadPopup.open()
    }
    function seeReadForTest() { return seeReadPopup }
    Popup {
        id: seeReadPopup
        width: 262
        padding: 4
        height: Math.min(Math.max(1, seeReadList.count) * 32 + 8 + 20, 400)
        background: FluentSurface { depth: 16; radius: 4 }
        readonly property var rows: opened ? root.readRows(root.seeReadSection) : []
        contentItem: ListView {
            id: seeReadList
            clip: true
            topMargin: 10; bottomMargin: 10
            model: seeReadPopup.rows
            delegate: Rectangle {
                id: sr
                required property var modelData
                width: seeReadList.width; height: 32; radius: 4
                color: srHover.hovered ? root.th.rowHover : "transparent"
                readonly property string itemId: modelData.type === "chat" ? modelData.chat.id : modelData.type === "community" ? modelData.community.id : modelData.channel.id
                readonly property string itemName: modelData.type === "chat" ? modelData.chat.name || "" : modelData.type === "community" ? modelData.community.name || "" : root.channelTitle(modelData.channel, modelData.team, true, false)
                Avatar {
                    x: 16; y: 6; size: 20
                    name: sr.itemName
                    square: sr.modelData.type !== "chat"
                    colorful: sr.modelData.type === "community"
                    photoId: sr.modelData.type === "chat" ? (sr.modelData.chat.peerMri || "") : sr.modelData.type === "community" ? "" : "team:" + sr.modelData.team.id
                    group: sr.modelData.type === "chat" && sr.modelData.chat.isGroup === true && !sr.modelData.chat.peerMri
                }
                Text { x: 48; anchors.verticalCenter: parent.verticalCenter; width: parent.width - x - 12; elide: Text.ElideRight; textFormat: Text.PlainText; text: sr.itemName; font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text }
                HoverHandler { id: srHover; cursorShape: Qt.PointingHandCursor }
                // (Opened by its own name: a channel's shown title can be its
                // team's, or carry the team.)
                TapHandler { onTapped: { seeReadPopup.close(); if (sr.modelData.type === "community") root.openCommunity(sr.modelData.community); else root.rowClicked(sr.itemId, sr.modelData.type === "chat" ? sr.itemName : sr.modelData.channel.name || "") } }
                Accessible.role: Accessible.TreeItem
                Accessible.name: sr.itemName
            }
        }
    }
    SectionDialog { id: sectionDialog; existing: root.folders.map(f => f.title) }

    // Test hooks: a chat row's menu, by chat id.
    property var rowsForTest: Object.create(null)
    function openRowMenuForTest(id) { const r = rowsForTest[id]; if (r) r.openMenu(r.width - 50, 30) }
    function closeRowMenuForTest() { for (const k in rowsForTest) if (rowsForTest[k] && rowsForTest[k].menuOpen) rowsForTest[k].closeMenu() }
    function sectionDialogForTest() { return sectionDialog }

    // Settings ▸ Chats and channels list (synced; measured on winpc
    // 2026-11-10): "Show message previews" makes chat rows 52 tall with a
    // 36 px picture at 16, 8, the name at 64 and the last message (12/16
    // #616161; "You: " for yours, "Name: " in groups) under it; "Show time
    // stamps" puts the last activity (12/16 #616161: the time today, else
    // M/d) 12 from the row's right, chats and channels alike; "Filters" off
    // hides the pills and the list starts under the header.
    readonly property var collab: { const s = Backends.settings.settingsJson ? JSON.parse(Backends.settings.settingsJson) : {}; return (s.props || {}).simpleCollabUserSettings || {} }
    /// Teams' "Separate" view (Settings ▸ Chats and channels): the list is
    /// Chat's chats ("chats") or the Teams app's teams and channels
    /// ("teams"); "combined" holds both. Its own preview setting; time
    /// stamps always shown (Teams greys the switch on).
    property string pane: "combined"
    readonly property bool split: pane !== "combined"
    readonly property bool previews: split ? collab.hasUserEnabledMessagePreviewsForSplitApp !== false : collab.hasUserEnabledMessagePreviews === true
    readonly property bool timestamps: split || collab.hasUserEnabledShowTimeStamps === true
    readonly property bool filtersShown: collab.hasUserDisabledShowingFilterAtTop !== true
    /// Teams' new items to try (useSimpleCollabFreSettings, 949113, with
    /// enableSimpleCollabFreTrialExperience and
    /// simpleCollabFreMaxDaysToShowDotAndBadge 7 live): for 7 days after you
    /// first opted in to the new chat and channels list, until you open
    /// Customize view. Then ··· has a dot ("More list options. New items to
    /// try") and Customize view a "Try it" badge.
    readonly property bool newItemsToTry: {
        // (As Teams: the value read as a date string; "0", never opted in,
        // is long ago; one it can't read doesn't end the 7 days.)
        const at = String(collab.firstTimeOptedInAt === undefined || collab.firstTimeOptedInAt === null ? "0" : collab.firstTimeOptedInAt)
        if (at === "0" || Date.now() - new Date(at).getTime() > 7 * 864e5) return false
        return collab.hasUserVisitedSettings !== true
    }
    Connections { target: Backends.core; function onSignedInChanged() { if (root.appBackend.signedIn) Backends.settings.loadSettings() } }
    function stamp(t) {
        if (!t) return ""
        const d = new Date(t), n = new Date()
        if (isNaN(d.getTime())) return ""
        if (d.toDateString() === n.toDateString()) return root.th.time(d)
        return d.getFullYear() === n.getFullYear() ? root.th.dateNoYear(d) : root.th.dateShortYear(d)
    }
    /// The chats someone is typing in (root.backendRef.typingChatsJson).
    readonly property var typingChats: { try { return JSON.parse(root.backendRef.typingChatsJson || "[]") } catch (e) { return [] } }
    /// Group chats' member counts, by chat id (loaded as menus open).
    readonly property var memberCounts: root.backendRef.chatMemberCountsJson ? JSON.parse(root.backendRef.chatMemberCountsJson) : ({})
    function previewOf(c) {
        // A request's messages stay hidden until you accept it.
        if (c.request === true) return qsTr("New message")
        if (!c.preview) return ""
        if (c.previewSystem) return c.preview
        const mine = !!c.sender && c.sender === root.appBackend.userName
        return mine ? qsTr("You: %1").arg(c.preview) : (c.isGroup && c.sender ? c.sender + ": " + c.preview : c.preview)
    }

    // One chat in a section: picture with presence, name, unread dot.
    component ChatRow: Item {
        id: row
        property var chat
        property var section: null
        readonly property bool menuOpen: !!row.rowMenu && row.rowMenu.opened
        function closeMenu() { if (row.rowMenu) row.rowMenu.close() }
        // The row's menu, its Manage notifications flyout and its dialogs
        // are made the first time they're needed: with hundreds of chats
        // listed, five popups on every row made each row (and each update
        // that built rows) cost megabytes.
        property var rowMenu: null
        property var chatNotifyFlyout: null
        property var chatNotifyDialog: null
        property var removeHistoryAsk: null
        property var leaveAsk: null
        function made(name, comp) { if (!row[name]) row[name] = comp.createObject(row); return row[name] }
        function menu() { return made("rowMenu", rowMenuComp) }
        function flyout() { return made("chatNotifyFlyout", chatNotifyFlyoutComp) }
        function notifyDialog() { return made("chatNotifyDialog", chatNotifyDialogComp) }
        Component.onCompleted: { if (chat && chat.id) root.rowsForTest[chat.id] = row; reg() }
        Component.onDestruction: { if (chat && root.rowsForTest[chat.id] === row) delete root.rowsForTest[chat.id]; if (regGroup) root.unregisterDrag(regGroup, regKey, row) }
        // Reordering: in Favorites or one of your sections (Custom order).
        readonly property string dragGroup: row.section && root.sectionReorderable(row.section) ? row.section.id : ""
        readonly property real dragHeight: height
        property string regGroup: ""
        property string regKey: ""
        function reg() {
            if (regGroup) root.unregisterDrag(regGroup, regKey, row)
            regGroup = dragGroup; regKey = chat && chat.id ? chat.id : ""
            if (regGroup) root.registerDrag(regGroup, regKey, row)
        }
        onDragGroupChanged: reg()
        readonly property bool dragged: !!root.drag && root.drag.group === dragGroup && root.drag.key === chat.id && !root.dragCancelled
        opacity: dragged ? 0.5 : 1
        readonly property bool reorderingThis: root.reordering(dragGroup, chat.id)
        DragHandler {
            target: null
            enabled: !root.filtered && !root.reorderKey && (row.dragGroup !== "" || root.crossDrag)
            dragThreshold: 4
            grabPermissions: PointerHandler.CanTakeOverFromItems | PointerHandler.CanTakeOverFromHandlersOfDifferentType
            cursorShape: Qt.ClosedHandCursor
            onActiveChanged: {
                if (active) root.dragStart(row.dragGroup, row.chat.id, { name: row.chat.name || "", kind: "chat", folder: row.section || null,
                    photoId: row.chat.peerMri || (row.chat.isGroup === true && !root.isMeeting(row.chat) ? "chat:" + row.chat.id : ""),
                    groupChat: row.chat.isGroup === true && !row.chat.peerMri }, row, centroid.pressPosition)
                else root.dragEnd()
            }
            onCentroidChanged: if (active) root.dragMove(centroid.scenePosition)
        }
        ReorderButtons { visible: row.reorderingThis; anchors.verticalCenter: parent.verticalCenter }
        readonly property bool selected: !root.draftsOpen && !root.mentionsOpen && !root.quickOpen && chat.id === root.currentId
        readonly property bool unread: chat.unread === true && !selected
        readonly property bool twoLine: root.previews
        /// Someone is typing in it (Teams' enableSimpleCollabLeftRailTypingIndicator,
        /// live on: not on the chosen chat, nor above the roster limit): the
        /// typing dots in place of its last message.
        readonly property bool typingHere: !row.selected && root.typingChats.indexOf(row.chat.id) >= 0
        width: list.width; height: twoLine ? 52 : 32
        Rectangle {
            id: hcFill2
            x: 16; width: parent.width - 32; height: parent.height; radius: root.th.radius
            color: root.th.listRowFill(row.selected, hover.hovered, rowTap.pressed && !moreHover.hovered)
            // Fluent's keyboard focus ring.
            border.color: root.ringColor; border.width: root.ringOn(row.chat.id) ? 2 : 0
        }
        Avatar {
            visible: !row.chat.muted
            x: 32; y: row.twoLine ? 8 : 6
            size: row.twoLine ? 36 : 20; name: row.chat.name || ""
            // A group chat: Teams' merged picture of its members (the
            // group glyph until it arrives; meeting chats keep theirs).
            photoId: row.chat.peerMri || (row.chat.isGroup === true && !root.isMeeting(row.chat) ? "chat:" + row.chat.id : "")
            group: row.chat.isGroup === true && !row.chat.peerMri
            meeting: root.isMeeting(row.chat)
            meetingIcon: row.chat.backroom ? "calendar-lock-20" : "meeting-chat-20"
            presence: row.chat.presence || ""
        }
        // Muted: Teams swaps the picture for a 20 px #E6E6E6 circle with the
        // regular AlertOff icon (16, NeutralForeground3) at 2, 2.
        Rectangle {
            visible: !!row.chat.muted
            x: 32; y: row.twoLine ? 8 : 6; width: row.twoLine ? 36 : 20; height: width; radius: width / 2
            color: root.th.pick("#E6E6E6", "#3D3D3D", "#000000")
            FluentIcon { anchors.centerIn: parent; name: "alert-off-20"; size: row.twoLine ? 20 : 16; color: root.th.textSecondary }
        }
        // The last activity (Show time stamps), where ··· goes on hover.
        // A call's sound-wave takes its place: Teams shows the time stamp
        // only while the row's aside has no charm (bundles 26334, the
        // simple-collab item's asideContent), and the two overlapped here.
        Text {
            id: rowStamp
            visible: root.timestamps && !row.showMore && !row.reorderingThis && !liveIcon.visible && text.length > 0
            anchors.right: parent.right; anchors.rightMargin: 28
            y: row.twoLine ? 10 : 8
            textFormat: Text.PlainText
            text: root.stamp(row.chat.time)
            font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
            font.weight: row.unread ? Font.DemiBold : Font.Normal
            color: root.th.onFill(hcFill2, row.unread ? root.th.text : root.th.textSecondary)
        }
        // The typing dots (Teams' typing indicator, as in the chat).
        Row {
            visible: row.twoLine && row.typingHere
            x: 80; y: 31; spacing: 3
            Repeater {
                model: 3
                Rectangle {
                    id: dot
                    required property int index
                    width: 6; height: 6; radius: 3
                    color: root.th.hc("#C8C6C4", "#000000")
                    SequentialAnimation on color {
                        running: row.twoLine && row.typingHere
                        loops: Animation.Infinite
                        PauseAnimation { duration: dot.index * 200 }
                        ColorAnimation { to: root.th.brand; duration: 200 }
                        ColorAnimation { to: "#C8C6C4"; duration: 200 }
                        PauseAnimation { duration: (2 - dot.index) * 200 + 200 }
                    }
                }
            }
            Accessible.role: Accessible.StaticText
            Accessible.name: qsTr("Typing")
        }
        // The last message (Show message previews), then "(External)" for
        // a chat with someone outside your org (Teams' federation tag after
        // the preview, chat-list-federation-tag), or "(SMS)" for a
        // one-on-one chat with a phone number (Teams 26334 shows the SMS tag
        // in its place: isTFWSmsChat before isExternal).
        // (The tag is its own text after the preview, so a long preview
        // elides before it and the tag stays.)
        Text {
            id: previewText
            visible: row.twoLine && !row.typingHere
            // (With the ··· showing on hover it ends 8 before the ···, where
            // Teams' text area ends on a two-line row: measured 2026-12-13.)
            readonly property real room: (row.showMore ? moreButton.x - 8 : parent.width - 28 - (liveIcon.visible || unreadDot.visible ? 22 : 0)) - x
            x: 80; y: 26
            width: Math.min(implicitWidth, room - (externalTag.visible ? externalTag.implicitWidth + (text ? 4 : 0) : 0))
            // One line, as Teams (a message's line breaks read as spaces).
            textFormat: Text.PlainText
            text: (root.previewOf(row.chat) || "").replace(/\s*\n\s*/g, " ")
            elide: Text.ElideRight; maximumLineCount: 1; wrapMode: Text.NoWrap
            font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
            font.italic: !!row.chat.previewSystem
            font.weight: row.unread ? Font.DemiBold : Font.Normal
            color: root.th.onFill(hcFill2, row.unread ? root.th.text : root.th.textSecondary)
        }
        Text {
            id: externalTag
            visible: previewText.visible && (row.chat.sms === true || row.chat.external === true)
            x: previewText.x + previewText.width + (previewText.text ? 4 : 0); y: 26
            textFormat: Text.PlainText
            text: row.chat.sms === true ? qsTr("(SMS)") : qsTr("(External)")
            font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
            font.weight: row.unread ? Font.DemiBold : Font.Normal
            color: root.th.onFill(hcFill2, row.unread ? root.th.text : root.th.textSecondary)
        }
        Text {
            id: rowName
            x: row.twoLine ? 80 : 64; y: row.twoLine ? 8.7 : 6
            width: (row.showMore ? moreButton.x - (row.twoLine ? 8 : 10) : rowStamp.visible ? rowStamp.x - 8 : liveIcon.visible ? liveIcon.x - 14 : unreadDot.visible ? unreadDot.x - 14 : parent.width - 40) - x
            textFormat: Text.PlainText
            text: row.chat.name || ""
            elide: Text.ElideRight
            font.family: root.th.font; font.pixelSize: root.th.base
            // Teams: bold (700, Teams 26334) only when unread; the open chat is
            // just darker.
            font.weight: row.unread ? Font.Bold : Font.Normal
            color: root.th.onFill(hcFill2, row.selected || row.unread ? root.th.text : root.th.textSecondary)
            FilterMarks { query: root.nameFilter }
        }
        // A call going on in the chat (Teams: the regular sound-wave 14 in
        // NeutralForeground3 at 244, 9 in the 288-wide row).
        FluentIcon {
            id: liveIcon
            visible: !!row.chat.liveCall && !row.showMore && !row.reorderingThis
            x: parent.width - 60; y: row.twoLine ? 29 : 9
            name: "live-roster-14"; size: 14
            color: root.th.onFill(hcFill2, root.th.textSecondary)
        }
        // Unread: bold name plus a brand dot; muted chats keep the bold
        // name but not the dot (they don't count toward badges). Teams
        // 26334: BrandBackground (#5B5FC7, Dark #4F52B2, High contrast
        // white), its right edge 15 from the row's.
        Rectangle {
            id: unreadDot
            visible: row.unread && !row.chat.muted && !row.showMore && !row.reorderingThis
            width: 8; height: 8; radius: 4
            x: parent.width - 16 - 8 - 15
            y: row.twoLine ? 30 : (parent.height - height) / 2
            color: root.th.brandFill
        }
        readonly property bool showMore: (hover.hovered || row.menuOpen || root.kbOn(row.chat.id)) && !row.reorderingThis
        readonly property Item moreForTest: moreButton
        readonly property Item nameForTest: rowName
        readonly property Item previewForTest: previewText
        Rectangle {
            id: moreButton
            visible: row.showMore
            // (Teams 26334, 2026-12-13: 8 from the row's end on a one-line
            // row, 12 on a two-line one, whose actions slot has no end
            // padding.)
            x: parent.width - 16 - (row.twoLine ? 36 : 32); y: row.twoLine ? 14 : 4; width: 24; height: 24; radius: 4
            color: moreHover.hovered ? root.th.hover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: moreHover.hovered ? "more-horizontal-20-filled" : "more-horizontal-20"; size: 20; color: root.th.onFill([moreButton, hcFill2], root.th.textStrong) }
            FocusRing { visible: root.moreRingOn(row.chat.id) }
            HoverHandler { id: moreHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: row.openMenu(0, 0, moreButton) }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("More chat options")
        }
        function tipArgs() { return [row.chat.name || "", "", row.width - 58, row.twoLine ? 8 : 6] }
        HoverHandler { id: hover; onHoveredChanged: root.rowHover(row, hovered, ...row.tipArgs()) }
        TapHandler {
            id: rowTap
            onTapped: point => { if (!root.onButton(moreButton, row, point)) root.rowClicked(row.chat.id, row.chat.name) }
            // Teams: a double-click opens the chat in a new window.
            onDoubleTapped: point => { if (!root.onButton(moreButton, row, point)) root.popOut({ kind: "chat", chat: row.chat }) }
        }
        function openKeyMenu() { row.openMenu(0, 0, moreButton) }
        TapHandler { acceptedButtons: Qt.RightButton; onTapped: ev => row.openMenu(ev.position.x, ev.position.y) }
        // Teams' chat menu (measured on winpc 2026-11-09), in Teams' order:
        // Open in new window | Mark as read/unread, Move to section ▸,
        // Remove from section, Mute, Notify when available, Manage apps,
        // Set workflows, Copy link | Remove chat history, Leave, Hide;
        // meeting chats end Hide | Report a concern.
        readonly property string holder: row.chat.id in root.sectioned ? root.sectioned[row.chat.id] : (root.inFavorites(row.chat) && root.favoritesFolder ? (root.favoritesFolder.id || "Favorites") : "")
        readonly property var members: root.memberCounts[row.chat.id]
        // Leave: a member of a group chat of at least 3 (not a meeting chat
        // you created).
        readonly property bool canLeave: !!row.chat.isGroup && !row.chat.peerMri && (row.members || 0) >= 3 && !(root.isMeeting(row.chat) && row.chat.isCreator)
        function destinations() {
            const out = []
            const fav = root.favoritesFolder
            if (fav && fav.id && fav.id !== row.holder) out.push({ id: fav.id, label: qsTr("Favorites") })
            for (const s of root.userSections) if (s.id !== row.holder) out.push({ id: s.id, label: s.title })
            return out
        }
        // From its ··· (`anchor`): under it, start-aligned, or above it
        // near the window's bottom (MenuPopup.openFor, Fluent's placement);
        // from a right-click: at the point.
        function openMenu(px, py, anchor) {
            if (row.chat.isGroup && !row.chat.peerMri && row.members === undefined) root.backendRef.chatMemberCountsLoad(row.chat.id)
            const dest = destinations()
            const sub = dest.map(d => ({ label: d.label, to: d.id }))
            if (sub.length) sub.push({ separator: true })
            sub.push({ label: qsTr("New section"), icon: "folder-add-20", newSection: true })
            const oneOnOne = !!row.chat.peerMri && !row.chat.isSelf
            const tagged = oneOnOne && root.notifyTagged[row.chat.peerMri.toLowerCase()]
            const rowMenu = row.menu()
            rowMenu.items = [
                { key: "window", label: qsTr("Open in new window"), icon: "open-window-20" },
                // Teams: with single pointer controls on, in a section you
                // can reorder.
                root.singlePointReordering && row.dragGroup ? { key: "reorder", label: qsTr("Start reordering"), icon: "arrow-sort-20", endIcon: "accessibility-20" } : null,
                { separator: true },
                { key: row.unread ? "read" : "unread", label: row.unread ? qsTr("Mark as read") : qsTr("Mark as unread"), icon: row.unread ? "glasses-20" : "glasses-off-20" },
                // A group chat you're in: Teams' Manage notifications ▸
                // (granular chat settings) in place of Mute, before Move to
                // section (measured on winpc 2026-11-20).
                row.groupNotify ? { key: "notify", label: qsTr("Manage notifications"), icon: "alert-20", flyout: true } : null,
                { key: "move", label: qsTr("Move to section"), icon: "star-20", submenu: sub },
                row.holder ? { key: "removeFrom", label: qsTr("Remove from section"), icon: "star-off-20" } : null,
                row.groupNotify || row.chat.isSelf ? null : { key: row.chat.muted ? "unmute" : "mute", label: row.chat.muted ? qsTr("Unmute") : qsTr("Mute"), icon: row.chat.muted ? "alert-20" : "alert-off-20" },
                oneOnOne ? { key: tagged ? "notifyOff" : "notifyOn", label: tagged ? qsTr("Turn off notifications") : qsTr("Notify when available"), icon: "notify-available-20" } : null,
                row.chat.isSelf ? null : { key: "apps", label: qsTr("Manage apps"), icon: "manage-apps-20" },
                row.chat.isSelf ? null : { key: "workflows", label: qsTr("Set workflows"), icon: "workflows-20" },
                { key: "link", label: qsTr("Copy link"), icon: "link-20" },
                { separator: true },
                !row.chat.isSelf && !root.isMeeting(row.chat) && !row.canLeave ? { key: "removeHistory", label: qsTr("Remove chat history"), icon: "delete-20" } : null,
                row.canLeave ? { key: "leave", label: qsTr("Leave"), icon: "door-arrow-left-20" } : null,
                { key: row.chat.hidden ? "unhide" : "hide", label: row.chat.hidden ? qsTr("Unhide") : qsTr("Hide"), icon: row.chat.hidden ? "eye-20" : "eye-off-20" },
                // Block / Unblock (Teams' canBlock, 1:1 only: a chat with
                // someone outside your org; TASK-0611): your blocked people.
                oneOnOne && row.chat.external ? (root.blockedMris[row.chat.peerMri.toLowerCase()]
                    ? { key: "unblock", label: qsTr("Unblock"), icon: "prohibited-20" }
                    : { key: "block", label: qsTr("Block"), icon: "prohibited-20" }) : null,
                root.isMeeting(row.chat) ? { separator: true } : null,
                root.isMeeting(row.chat) ? { key: "report", label: qsTr("Report a concern"), icon: "shield-error-20" } : null
            ].filter(i => i !== null)
            if (anchor) rowMenu.openFor(anchor)
            else rowMenu.openAt(row, px, py)
        }
        // Teams shows Manage notifications for a group chat (not a meeting
        // or one-on-one chat) when granular chat settings are on.
        readonly property bool groupNotify: !!row.chat.isGroup && !row.chat.peerMri && !row.chat.isSelf && !root.isMeeting(row.chat)
        Component {
            id: rowMenuComp
            MenuPopup {
                id: rowMenu
                separatorHeight: 8.6
                onFlyoutRequested: (i, r) => {
                    if (i < 0 || !r) { if (row.chatNotifyFlyout) row.chatNotifyFlyout.close(); return }
                    const p = r.mapToItem(rowMenu.contentItem, 0, 0)
                    const chatNotifyFlyout = row.flyout()
                    chatNotifyFlyout.parent = rowMenu.contentItem
                    chatNotifyFlyout.x = rowMenu.width - 8
                    chatNotifyFlyout.y = p.y - 4
                    chatNotifyFlyout.load()
                    chatNotifyFlyout.open()
                }
                onClosed: if (row.chatNotifyFlyout) row.chatNotifyFlyout.close()
                onPicked: i => {
                    const k = items[i].key
                    // (Teams' screen readers hear it: simpleCollab's
                    // ChatMarkedAs(Un)readLabel; TASK-0645.)
                    if (k === "read" || k === "unread") { root.backendRef.setChatUnread(row.chat.id, k === "unread"); row.Accessible.announce(k === "unread" ? qsTr("Chat marked as unread", "chatList:k1kdnps48") : qsTr("Chat marked as read", "chatList:kc8j501o3")) }
                    else if (k === "mute" || k === "unmute") root.backendRef.setChatMuted(row.chat.id, k === "mute")
                    else if (k === "link") root.backendRef.copyLinkOfChat(row.chat.id, row.chat.name)
                    else if (k === "removeFrom") root.backendRef.folderAction("remove", JSON.stringify({ item: row.chat.id, from: row.holder }))
                    else if (k === "hide" || k === "unhide") root.backendRef.setChatHidden(row.chat.id, k === "hide")
                    else if (k === "leave") row.made("leaveAsk", leaveAskComp).open()
                    else if (k === "window") root.openChatWindow(row.chat.id, row.chat.name, row.chat.peerMri || "", row.chat.presence || "")
                    else if (k === "apps") root.manageChatApps(row.chat.id, row.chat.name)
                    else if (k === "workflows") root.chatWorkflows(row.chat.id, row.chat.name)
                    else if (k === "removeHistory") row.made("removeHistoryAsk", removeHistoryAskComp).open()
                    else if (k === "report") root.reportMeetingChat(row.chat.id)
                    else if (k === "reorder") root.startReorder(row.dragGroup, row.chat.id)
                    else if (k === "block" || k === "unblock") root.backendRef.channelAction(k === "block" ? "people-list-add" : "people-list-remove", "", "", JSON.stringify({ list: "blocked", mri: row.chat.peerMri }))
                    else if (k === "notifyOn") root.backendRef.channelAction("notify-on", "", "", JSON.stringify({ mri: row.chat.peerMri }))
                    else if (k === "notifyOff") { const t = root.notifyTagged[row.chat.peerMri.toLowerCase()]; root.backendRef.channelAction("notify-off", "", "", JSON.stringify({ id: t.id, mri: row.chat.peerMri, email: t.email })) }
                }
                onSubPicked: (i, j) => {
                    const s = items[i].submenu[j]
                    if (s.newSection) sectionDialog.create(row.chat.id, row.holder)
                    else if (s.to) root.backendRef.folderAction("move", JSON.stringify({ item: row.chat.id, to: s.to, from: row.holder }))
                }
            }
        }
        // Manage notifications ▸ (Teams' conversation notification settings
        // popover): "Select what content notifies you", All new messages and
        // Mute ("Customized" after the current one when you changed its
        // parts), a line, Customize.
        Component {
            id: chatNotifyFlyoutComp
            Popup {
                id: chatNotifyFlyout
                padding: 4
                width: 290 + 8
                background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
                property var state_: null
                function load() { state_ = null; root.backendRef.channelAction("chat-notify-load", "", row.chat.id, "") }
                Connections {
                    target: root.backendRef
                    enabled: chatNotifyFlyout.visible
                    function onChannelActionResultChanged() {
                        const r = JSON.parse(root.backendRef.channelActionResult || "{}")
                        if (r.op === "chat-notify-load" && r.channel === row.chat.id && r.ok) chatNotifyFlyout.state_ = r.data
                    }
                }
                readonly property string current: state_ ? state_.preset : (row.chat.muted ? "mute" : "all")
                readonly property var choices: [
                    { mode: "all", icon: "alert-on-20", label: qsTr("All new messages"), hint: qsTr("New messages, all @mentions, and replies to followed threads") },
                    { mode: "mute", icon: "alert-off-20", label: qsTr("Mute"), hint: qsTr("You'll still be notified for personal mentions and replies to followed threads") }
                ]
                contentItem: Column {
                    spacing: 2
                    Text {
                        width: 290; height: 32
                        leftPadding: 8; rightPadding: 8
                        verticalAlignment: Text.AlignVCenter
                        text: qsTr("Select what content notifies you")
                        font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold
                        color: root.th.textSecondary
                    }
                    Repeater {
                        model: chatNotifyFlyout.choices
                        Rectangle {
                            id: nChoice
                            required property var modelData
                            readonly property bool current: chatNotifyFlyout.current === modelData.mode
                            width: 290; height: 64; radius: 4
                            color: nHover.hovered ? root.th.menuHover : "transparent"
                            FluentIcon { visible: nChoice.current; x: 4; y: 8; size: 16; name: "checkmark-16"; color: root.th.onFill(nChoice, root.th.textStrong) }
                            FluentIcon { x: 24; y: 6; size: 20; name: nChoice.modelData.icon; color: root.th.onFill(nChoice, nHover.hovered ? root.th.text : root.th.textStrong) }
                            Column {
                                x: 50; y: 6; width: 232
                                Row {
                                    spacing: 4
                                    Text { textFormat: Text.PlainText; text: nChoice.modelData.label; font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.onFill(nChoice, nHover.hovered ? root.th.text : root.th.textStrong) }
                                    // Teams' "Customized" label after the
                                    // current preset.
                                    Rectangle {
                                        visible: nChoice.current && !!chatNotifyFlyout.state_ && chatNotifyFlyout.state_.customized
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: custText.implicitWidth + 8; height: 18; radius: 4
                                        color: "transparent"; border.color: root.th.divider; border.width: 0.67
                                        Text { id: custText; anchors.centerIn: parent; text: qsTr("Customized"); font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
                                    }
                                }
                                Text { width: 232; wrapMode: Text.Wrap; textFormat: Text.PlainText; text: nChoice.modelData.hint; font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.onFill(nChoice, root.th.textSecondary) }
                            }
                            HoverHandler { id: nHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: { chatNotifyFlyout.close(); row.closeMenu(); if (!nChoice.current) root.backendRef.channelAction("chat-notify", "", row.chat.id, nChoice.modelData.mode) } }
                            Accessible.role: Accessible.RadioButton
                            Accessible.checked: nChoice.current
                            Accessible.name: modelData.label
                        }
                    }
                    Item {
                        width: 290; height: 5
                        Rectangle { anchors.verticalCenter: parent.verticalCenter; x: -5; width: 300; height: root.th.tableBorder; color: root.th.divider }
                    }
                    Rectangle {
                        id: nCustom
                        width: 290; height: 32; radius: 4
                        color: nCustomHover.hovered ? root.th.menuHover : "transparent"
                        FluentIcon { x: 24; anchors.verticalCenter: parent.verticalCenter; size: 20; name: "options-20"; color: root.th.onFill(nCustom, nCustomHover.hovered ? root.th.text : root.th.textStrong) }
                        Text { x: 48; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Customize"); font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(nCustom, nCustomHover.hovered ? root.th.text : root.th.textStrong) }
                        HoverHandler { id: nCustomHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: { chatNotifyFlyout.close(); row.closeMenu(); row.notifyDialog().start({ id: row.chat.id, name: row.chat.name, muted: !!row.chat.muted }) } }
                        Accessible.role: Accessible.MenuItem
                        Accessible.name: qsTr("Customize")
                    }
                }
            }
        }
        Component { id: chatNotifyDialogComp; ChannelNotifyDialog { chat: true; onOpenNotificationSettings: window.launchSettings("notifications") } }
        function notifyFlyoutForTest() { const m = row.menu(), f = row.flyout(); m.open(); f.parent = m.contentItem; f.x = m.width - 8; f.y = 60; f.load(); f.open() }
        function notifyCustomizeForTest() { row.notifyDialog().start({ id: row.chat.id, name: row.chat.name, muted: !!row.chat.muted }) }
        function closeMenuForTest() { row.closeMenu() }
        function menuItemsForTest() { return row.rowMenu ? row.rowMenu.items : [] }
        function leaveForTest() { return row.made("leaveAsk", leaveAskComp) }
        function removeHistoryForTest() { return row.made("removeHistoryAsk", removeHistoryAskComp) }
        // Teams' "Remove chat history?" (600 wide).
        Component {
            id: removeHistoryAskComp
            ConfirmDialog {
                width: 600
                title: qsTr("Remove chat history?")
                body: qsTr("This will remove the chat from your list and search. It affects you only.")
                confirmText: qsTr("Remove")
                onConfirmed: root.backendRef.removeChatHistory(row.chat.id)
            }
        }
        Component {
            id: leaveAskComp
            LeaveChatDialog {
                onConfirmed: removeHistory => { root.backendRef.leaveChat(row.chat.id); if (removeHistory) root.backendRef.removeChatHistory(row.chat.id) }
            }
        }
        Accessible.role: Accessible.TreeItem
        // Teams' chat item support texts: its kind (Chat, Group chat,
        // Meeting chat), the name, then Unread message, Muted, Meeting in
        // progress; "Has context menu" as its description.
        Accessible.description: qsTr("Has context menu")
        Accessible.name: [root.isMeeting(row.chat) ? qsTr("Meeting chat") : row.chat.isGroup === true && !row.chat.peerMri ? qsTr("Group chat") : qsTr("Chat"), row.chat.name || ""].concat(row.unread ? [qsTr("Unread message", "simpleCollab:k6punc3yb")] : [], row.chat.muted ? [qsTr("Muted", "simpleCollab:k6txiz02a")] : [], row.chat.liveCall ? [qsTr("Meeting in progress", "simpleCollab:kaxe10mlq")] : []).join(", ")
    }

    // A meeting chat's Report a concern: Teams' "Report a security concern"
    // for the chat's meeting (its title, start and organizer) with the
    // chat's members to name; sent, "Your report was sent".
    function reportMeetingChat(chatId) {
        const d = needChatReport()
        d.chatThread = chatId
        d.chatIcal = ""
        d.meeting = { title: (chatById(chatId) || {}).name || "", start: "", organizer: "" }
        d.people = []
        d.open()
        root.backendRef.channelAction("meeting-chat-report-info", "", chatId, "")
    }
    function chatReportForTest() { return needChatReport() }
    // Made when first opened (TASK-0492).
    LazyObject {
        id: chatReportHolder
        parentItem: root
        component: Component {
            MeetingReportDialog {
                id: chatReportSelf
                person: null
                onReported: root.appBackend.toastJson = JSON.stringify({ id: Date.now(), text: qsTr("Your report was sent"), intent: "success" })
            }
        }
    }
    readonly property var chatReport: chatReportHolder.item
    function needChatReport() { return chatReportHolder.get() }
    Connections {
        target: root.backendRef
        function onChannelActionResultChanged() {
            const r = JSON.parse(root.backendRef.channelActionResult || "{}")
            if (r.op !== "meeting-chat-report-info" || !r.ok || !r.data || !root.chatReport || !root.chatReport.opened) return
            const d = r.data
            root.chatReport.chatIcal = d.ical || ""
            root.chatReport.meeting = { title: d.title || root.chatReport.meeting.title, start: d.start ? root.th.fmtDate(new Date(d.start), "MMM d") + ", " + root.th.time(d.start) : "", organizer: d.organizer || "" }
            root.chatReport.people = d.people || []
        }
    }

    // The channel menu, shared by every channel row.
    signal openChannelWindow(string channelId)
    signal manageChannel(string channelId, string channelName)
    signal manageChannelTags(string channelId)
    signal channelWorkflows(string channelId)
    ChannelMenu {
        id: channelMenu
        onOpenInNewWindow: root.openChannelWindow(channel.id)
        onManageChannel: root.manageChannel(channel.id, channel.name)
        onManageChannelTags: root.manageChannelTags(channel.id)
        onWorkflows: root.channelWorkflows(channel.id)
        onStartReordering: (group, id) => root.startReorder(group, id)
        onGoToTeam: root.manageTeam(teamId)
        onManageTeamTags: root.manageTags(teamId)
        listRow: true
    }
    // From a row's ··· (px null): under it or above it (Fluent's
    // placement); from a right-click: at the point.
    // A row's tap landed on its ··· (both the row's TapHandler and the
    // button's see that click: the row then mustn't act too).
    function onButton(button, row, point) {
        if (!button.visible) return false
        const p = button.mapFromItem(row, point.position.x, point.position.y)
        return p.x >= 0 && p.y >= 0 && p.x < button.width && p.y < button.height
    }
    function openChannelMenu(channel, team, anchor, px, py, group, underTeam) {
        channelMenu.reorderGroup = root.singlePointReordering && group ? group : ""
        channelMenu.fromHierarchy = underTeam !== false
        channelMenu.channel = channel
        channelMenu.teamId = team ? team.id : ""
        channelMenu.teamName = team ? team.name : ""
        channelMenu.postsAtBottom = !root.backendRef.channelPostsAtTop
        if (px === null || px === undefined) channelMenu.showFor(anchor)
        else channelMenu.showAt(anchor, px, py)
    }
    function channelMenuForTest() { return channelMenu }

    // The team menu, shared by every team row.
    signal manageTeam(string teamId)
    signal manageTags(string teamId)
    TeamMenu {
        id: teamMenu
        onManageTeam: id => root.manageTeam(id)
        onManageTags: id => root.manageTags(id)
        // Teams opens the new channel.
        onChannelCreated: (id, name) => root.chatSelected(id, name)
        canReorder: root.singlePointReordering && root.teamsReorderable
        onStartReordering: id => root.startReorder("teams", id)
    }
    function openTeamMenu(team, anchor, px, py) {
        // The full team (with its hidden and deleted channels).
        teamMenu.team = root.teams.find(t => t.id === team.id) || team
        teamMenu.show(anchor, px, py)
    }
    function teamMenuForTest() { return teamMenu }

    // A channel row: in a team (indented under it) or in a section.
    component ChannelRow: Item {
        id: chRow
        property var channel
        property var team
        property var section: null
        property int indent: 64
        /// Display ▸ Channels only: a row of its own, 32 tall, with its
        /// team's picture (20, square) at 32 and the name at 64, as a chat's.
        property bool flat: false
        /// Listed under its team (Teams' team hierarchy), not in a section
        /// or Channels only: its menu has no Go to team.
        readonly property bool underTeam: !section && !flat
        readonly property bool selected: channel.id === root.currentId
        readonly property bool unread: channel.unread === true && !selected
        // (Also under "ch:" + id, the newest row: a team's rows are made
        // again before the old ones go.)
        /// Its place in the keyboard's rows (a section's copy has its own).
        readonly property string navId: channel && channel.id ? root.channelNavId(channel.id, section) : ""
        // (Registered by that place, and by the channel's id: the copy under
        // its team, else the section's. A team's rows are made again before
        // the old ones go, so the newest wins.)
        Component.onCompleted: { if (navId) { root.rowsForTest["ch:" + navId] = chRow; if (navId !== channel.id) root.rowsForTest[navId] = chRow; if (!section || !root.rowsForTest[channel.id]) root.rowsForTest[channel.id] = chRow } reg() }
        Component.onDestruction: { for (const k of [channel ? channel.id : "", "ch:" + navId, navId]) if (k && root.rowsForTest[k] === chRow) delete root.rowsForTest[k]; if (regGroup) root.unregisterDrag(regGroup, regKey, chRow) }
        width: list.width; height: flat ? 32 : 28
        Rectangle {
            id: chFill
            x: 16; width: parent.width - 32; height: chRow.height; radius: root.th.radius
            color: root.th.listRowFill(chRow.selected, chHover.hovered, chTap.pressed && !chMoreHover.hovered)
            border.color: root.ringColor; border.width: root.ringOn(chRow.navId) ? 2 : 0
        }
        Avatar {
            visible: chRow.flat
            x: 32; y: 6
            size: 20; square: true
            name: chRow.team ? chRow.team.name || "" : ""
            initialsText: (chRow.team && chRow.team.name || "").split(/\s+/).filter(w => w).slice(0, 2).map(w => w[0]).join("").toUpperCase()
            photoId: chRow.flat && chRow.team ? "team:" + chRow.team.id : ""
        }
        Text {
            id: chName
            x: chRow.flat ? 64 : chRow.indent; y: chRow.flat ? 6 : 4
            width: Math.max(0, Math.min(implicitWidth, (chMore.visible ? chMore.x - 10 : archivedIcon.visible ? archivedIcon.x - 8 : parent.width - 24) - x - (newBadge.visible ? newBadge.width + (typeIcon.visible ? 10 : 8) : 0) - (typeIcon.visible ? typeIcon.width + 2 : 0)))
            textFormat: Text.PlainText
            text: root.channelTitle(chRow.channel, chRow.team, !!chRow.section || chRow.flat, chRow.flat)
            elide: Text.ElideRight
            font.family: root.th.font; font.pixelSize: root.th.base
            font.weight: chRow.unread ? Font.Bold : Font.Normal
            // A hidden channel stays listed, in italics, while it's open.
            font.italic: chRow.channel.shown === false
            color: root.th.onFill(chFill, chRow.selected || chRow.unread ? root.th.text : root.th.textSecondary)
            FilterMarks { query: root.nameFilter }
        }
        // A private channel's lock, or a shared channel's ChannelShare icon,
        // after its name: Teams' iconAfter (private-lock-icon LockClosed,
        // shared-channel-icon ChannelShare; one slot, the same small size and
        // 2 px margin, bundles 26334); hidden from the screen reader. Teams
        // desktop 26334 on testpc2 (2026-12-14, OST shared fixture, CDP
        // geometry): 13 x 13, #616161 (NeutralForeground3), 2 after the
        // name, 7.5 down the 28-tall row; its New badge 10 after the icon,
        // 16 tall.
        FluentIcon {
            id: typeIcon
            readonly property int kind: chRow.channel.channel_type || 0
            visible: kind === 1 || kind === 2
            x: chName.x + chName.width + 2; anchors.verticalCenter: parent.verticalCenter
            size: 13; name: kind === 2 ? "channel-share-20" : "lock-closed-20-filled"; color: root.th.onFill(chFill, root.th.textSecondary)
            Accessible.ignored: true
        }
        NewBadge { id: newBadge; small: true; visible: !!chRow.channel.new; x: typeIcon.visible ? typeIcon.x + typeIcon.width + 10 : chName.x + chName.width + 8; anchors.verticalCenter: parent.verticalCenter }
        // An archived channel: Teams' Archive icon at the row's end, in its
        // aside where the time stamp goes (it takes the time stamp's place;
        // small, the icon-after colour; bundles 26334).
        FluentIcon {
            id: archivedIcon
            // (Gone while the ··· shows, as the time stamp is.)
            visible: !!chRow.channel.archived && !chMore.visible
            anchors.right: parent.right; anchors.rightMargin: 28; anchors.verticalCenter: parent.verticalCenter
            size: 13; name: "archive-20"; color: typeIcon.color
            Accessible.ignored: true
        }
        Text {
            visible: root.timestamps && !archivedIcon.visible && !chHover.hovered && !chRow.menuOpen && !root.kbOn(chRow.navId) && text.length > 0
            anchors.right: parent.right; anchors.rightMargin: 28; anchors.verticalCenter: parent.verticalCenter
            textFormat: Text.PlainText
            text: root.stamp(chRow.channel.last_active)
            font.family: root.th.font; font.pixelSize: 12
            font.weight: chRow.unread ? Font.DemiBold : Font.Normal
            color: root.th.onFill(chFill, chRow.unread ? root.th.text : root.th.textSecondary)
        }
        function tipArgs() { return [chRow.channel.name || "", root.channelTypeLabel(chRow.channel), chName.x + chName.width, 4] }
        HoverHandler { id: chHover; onHoveredChanged: root.rowHover(chRow, hovered, ...chRow.tipArgs()) }
        // (Not for its ···: both TapHandlers see that click, and opening
        // the channel took the keyboard from the menu it opened.)
        TapHandler {
            id: chTap
            onTapped: point => { if (!root.onButton(chMore, chRow, point)) root.rowClicked(chRow.channel.id, chRow.channel.name) }
            // Teams desktop (enableChannelL1ViewPopout): a double-click opens
            // the channel in a new window.
            onDoubleTapped: point => { if (!root.onButton(chMore, chRow, point)) root.popOut({ kind: "channel", channel: chRow.channel }) }
        }
        function openKeyMenu() { root.openChannelMenu(chRow.channel, chRow.team, chMore, null, null, chRow.dragGroup, chRow.underTeam) }
        // Reordering: in Favorites or one of your sections (a channel
        // doesn't move within its team, as in Teams).
        readonly property string dragGroup: chRow.section && root.sectionReorderable(chRow.section) ? chRow.section.id : ""
        readonly property real dragHeight: height
        property string regGroup: ""
        property string regKey: ""
        function reg() {
            if (regGroup) root.unregisterDrag(regGroup, regKey, chRow)
            regGroup = dragGroup; regKey = channel && channel.id ? channel.id : ""
            if (regGroup) root.registerDrag(regGroup, regKey, chRow)
        }
        onDragGroupChanged: reg()
        opacity: !!root.drag && root.drag.group === dragGroup && root.drag.key === channel.id && !root.dragCancelled ? 0.5 : 1
        readonly property bool reorderingThis: root.reordering(dragGroup, channel.id)
        DragHandler {
            target: null
            // (A channel a section holds drags from there, not from under
            // its team, where letting go would take it out of the section.)
            enabled: !root.filtered && !root.reorderKey && (chRow.dragGroup !== "" || (root.crossDrag && !(!chRow.section && chRow.channel.id in root.sectioned)))
            dragThreshold: 4
            grabPermissions: PointerHandler.CanTakeOverFromItems | PointerHandler.CanTakeOverFromHandlersOfDifferentType
            cursorShape: Qt.ClosedHandCursor
            onActiveChanged: active ? root.dragStart(chRow.dragGroup, chRow.channel.id, { name: chRow.channel.name + " (" + chRow.team.name + ")", kind: "channel", folder: chRow.section || null }, chRow, centroid.pressPosition) : root.dragEnd()
            onCentroidChanged: if (active) root.dragMove(centroid.scenePosition)
        }
        ReorderButtons { visible: chRow.reorderingThis; anchors.verticalCenter: parent.verticalCenter }
        // Its menu: ··· on hover (and while open), or a right-click (Teams'
        // channel row menu, as in the channel's header).
        readonly property bool menuOpen: channelMenu.menu.opened && channelMenu.channel.id === chRow.channel.id
        readonly property Item moreForTest: chMore
        readonly property Item nameForTest: chName
        Rectangle {
            id: chMore
            visible: (chHover.hovered || chRow.menuOpen || root.kbOn(chRow.navId)) && !chRow.reorderingThis
            x: parent.width - 16 - 8 - 24; anchors.verticalCenter: parent.verticalCenter
            width: 24; height: 24; radius: root.th.radius
            color: chMoreHover.hovered ? root.th.hover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: root.th.onFill([chMore, chFill], chRow.menuOpen ? root.th.brand : root.th.textStrong) }
            FocusRing { visible: root.moreRingOn(chRow.navId) }
            HoverHandler { id: chMoreHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.openChannelMenu(chRow.channel, chRow.team, chMore, null, null, chRow.dragGroup, chRow.underTeam) }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("More options for %1").arg(chRow.channel.name)
        }
        TapHandler {
            acceptedButtons: Qt.RightButton
            onTapped: point => root.openChannelMenu(chRow.channel, chRow.team, chRow, point.position.x, point.position.y, chRow.dragGroup, chRow.underTeam)
        }
        Accessible.role: Accessible.TreeItem
        // Teams' channel item: name, type name (Channel) and Unread.
        Accessible.name: [chName.text, qsTr("Channel", "simpleCollab:k3vac73tj")].concat(chRow.unread ? [qsTr("Unread", "simpleCollab:k213k6al8")] : []).join(", ")
        // (Teams' channel row: described as "Has context menu", Teams desktop
        // 26304, a private channel's too.)
        Accessible.description: qsTr("Has context menu")
    }

    // Start reordering's Move Up and Move Down (Teams' subtle 24 x 23.3
    // buttons, 56 and 32 from the row's end; arrow icons NeutralForeground2).
    component ReorderButtons: Row {
        id: rb
        z: 3
        x: parent.width - 16 - 56
        readonly property bool anyFocus: upButton.activeFocus || downButton.activeFocus
        onAnyFocusChanged: {
            root.reorderButtonFocused = anyFocus
            // Focus gone elsewhere (a click in the window): done. (A move
            // rebuilds the row, whose new buttons take the focus at once.)
            if (!anyFocus) reorderFocusCheck.restart()
        }
        onVisibleChanged: if (visible) Qt.callLater(() => upButton.forceActiveFocus())
        Component.onCompleted: if (visible) Qt.callLater(() => upButton.forceActiveFocus())
        ReorderButton { id: upButton; up: true }
        ReorderButton { id: downButton; up: false }
    }
    component ReorderButton: Rectangle {
        id: rbButton
        property bool up: true
        width: 24; height: 23.3; radius: 4
        color: rbHover.hovered ? root.th.hover : "transparent"
        border.width: activeFocus ? 2 : 0; border.color: root.th.text
        activeFocusOnTab: true
        FluentIcon { anchors.centerIn: parent; name: rbButton.up ? "arrow-up-20" : "arrow-down-20"; size: 20; color: root.th.onFill(rbButton, root.th.textStrong) }
        HoverHandler { id: rbHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: { rbButton.forceActiveFocus(); root.reorderStep(rbButton.up ? -1 : 1) } }
        Keys.onReturnPressed: root.reorderStep(rbButton.up ? -1 : 1)
        Keys.onSpacePressed: root.reorderStep(rbButton.up ? -1 : 1)
        Accessible.role: Accessible.Button
        Accessible.name: rbButton.up ? qsTr("Move Up") : qsTr("Move Down")
    }

    // Fluent's keyboard focus ring on a row's ··· (2 px, radius 4).
    component FocusRing: Rectangle { anchors.fill: parent; radius: 4; color: "transparent"; border.width: 2; border.color: root.ringColor }

    // Teams' "New" badge: brand pill, 10/14 semibold.
    // (small: a channel row's, Fluent's small Badge as Teams 26334 draws it
    // there: 16 tall, 4 either side of the text; measured 2026-12-14.)
    component NewBadge: Rectangle {
        id: hcFill3
        property bool small: false
        width: newText.implicitWidth + (small ? 8 : 12); height: small ? 16 : 18; radius: height / 2
        color: root.th.brandFill
        Text { id: newText; anchors.centerIn: parent; text: qsTr("New"); font.family: root.th.font; font.pixelSize: 10; font.weight: Font.DemiBold; color: root.th.onFill(hcFill3, "white") }
    }

    // A team and its shown channels.
    component TeamRows: Column {
        id: teamRows
        property var team
        readonly property bool userOpen: root.teamOpen(teamRows.team)
        // Teams fold up while one is being moved.
        readonly property bool open: userOpen && !root.teamsFolded
        // Bold only while collapsed (Teams: not an expanded branch).
        readonly property bool unread: !open && teamRows.team.channels.some(c => c.unread)
        width: list.width
        Item {
            id: teamHeader
            width: list.width; height: 32
            // Reordering in Teams and channels.
            readonly property real dragHeight: height
            readonly property string key: teamRows.team.thread_id || ""
            Component.onCompleted: { if (key) root.registerDrag("teams", key, teamHeader); if (teamRows.team.id) root.rowsForTest["team:" + teamRows.team.id] = teamHeader }
            Component.onDestruction: if (key) root.unregisterDrag("teams", key, teamHeader)
            opacity: !!root.drag && root.drag.group === "teams" && root.drag.key === key && !root.dragCancelled ? 0.5 : 1
            readonly property bool reorderingThis: root.reordering("teams", key)
            DragHandler {
                target: null
                enabled: root.teamsReorderable && !root.reorderKey && teamHeader.key !== ""
                dragThreshold: 4
                grabPermissions: PointerHandler.CanTakeOverFromItems | PointerHandler.CanTakeOverFromHandlersOfDifferentType
                cursorShape: Qt.ClosedHandCursor
                onActiveChanged: active ? root.dragStart("teams", teamHeader.key, { name: teamRows.team.name, kind: "team", photoId: "team:" + teamRows.team.id }, teamHeader, centroid.pressPosition) : root.dragEnd()
                onCentroidChanged: if (active) root.dragMove(centroid.scenePosition)
            }
            ReorderButtons { visible: teamHeader.reorderingThis; anchors.verticalCenter: parent.verticalCenter }
            Rectangle {
                id: teamFill
                x: 16; width: parent.width - 32; height: 32; radius: root.th.radius
                color: root.th.listRowFill(false, teamHover.hovered, teamTap.pressed && !teamMoreHover.hovered)
                border.color: root.ringColor; border.width: root.ringOn("team:" + teamRows.team.id) ? 2 : 0
            }
            FluentIcon {
                x: 18; y: 10
                name: teamRows.open ? "chevron-down-12" : "chevron-right-12"; size: 12
                color: root.th.onFill(teamFill, root.th.textSecondary)
            }
            Avatar {
                x: 32; y: 6
                size: 20; square: true
                name: teamRows.team.name
                initialsText: teamRows.team.name.split(/\s+/).filter(w => w).slice(0, 2).map(w => w[0]).join("").toUpperCase()
                photoId: "team:" + teamRows.team.id
            }
            Text {
                id: teamName
                x: 64; y: 6
                width: Math.max(0, Math.min(implicitWidth, (teamMore.visible ? teamMore.x - 10 : parent.width - 24) - 64 - (teamNew.visible ? teamNew.width + 8 : 0)))
                textFormat: Text.PlainText
                text: teamRows.team.name
                elide: Text.ElideRight
                font.family: root.th.font; font.pixelSize: root.th.base
                font.weight: teamRows.unread ? Font.Bold : Font.Normal
                color: root.th.onFill(teamFill, teamRows.unread ? root.th.text : root.th.textSecondary)
                FilterMarks { query: root.nameFilter }
            }
            NewBadge { id: teamNew; visible: !!teamRows.team.new; x: teamName.x + teamName.width + 8; anchors.verticalCenter: parent.verticalCenter }
            function tipArgs() { return [teamRows.team.name, root.teamTypeLabel(teamRows.team), teamHeader.width - 18, 6] }
            HoverHandler { id: teamHover; onHoveredChanged: root.rowHover(teamHeader, hovered, ...teamHeader.tipArgs()) }
            // (Not for its ···, which opens the team's menu.)
            TapHandler { id: teamTap; onTapped: point => { if (!root.onButton(teamMore, teamMore.parent, point)) { root.keyboardNav = false; root.focusId = "team:" + teamRows.team.id; root.setTeamOpen(teamRows.team, !teamRows.userOpen) } } }
            function openKeyMenu() { root.openTeamMenu(teamRows.team, teamMore, 0, -teamMenu.menu.implicitHeight - 3) }
            // Its menu: "More team options" (24 x 24, Teams 26334, 8 from the row's
            // end) on hover, or a right-click (Teams' team menu).
            readonly property bool menuOpen: teamMenu.menu.opened && teamMenu.team.id === teamRows.team.id
            readonly property Item nameForTest: teamName
            readonly property Item moreForTest: teamMore
            Rectangle {
                id: teamMore
                visible: (teamHover.hovered || teamHeader.menuOpen || root.kbOn("team:" + teamRows.team.id)) && !teamHeader.reorderingThis
                x: parent.width - 16 - 8 - 24; anchors.verticalCenter: parent.verticalCenter
                width: 24; height: 24; radius: root.th.radius
                color: teamMoreHover.hovered ? root.th.hover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: root.th.onFill([teamMore, teamFill], teamHeader.menuOpen ? root.th.brand : root.th.textStrong) }
                FocusRing { visible: root.moreRingOn("team:" + teamRows.team.id) }
                HoverHandler { id: teamMoreHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.openTeamMenu(teamRows.team, teamMore, 0, -teamMenu.menu.implicitHeight - 3) }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("More team options")
            }
            TapHandler {
                acceptedButtons: Qt.RightButton
                onTapped: point => root.openTeamMenu(teamRows.team, parent, point.position.x, point.position.y)
            }
            Accessible.role: Accessible.TreeItem
            // Teams' team header: name and type name (Team); Teams' open state is
            // aria-expanded, which Qt's Accessible lacks, so it is spoken here.
            Accessible.name: [teamRows.team.name, qsTr("Team", "simpleCollab:k2af5wske")].join(", ") + (teamRows.open ? qsTr(", expanded") : qsTr(", collapsed"))
        }
        Repeater {
            model: teamRows.open ? teamRows.team.channels : []
            // Teams 26334: each of a team's channel rows (a level-3 tree
            // item) is followed by 4 px (margin-bottom; testpc2 2026-12-13).
            Column {
                id: chUnder
                required property var modelData
                ChannelRow { channel: chUnder.modelData; team: teamRows.team }
                Item { width: 1; height: 4 }
            }
        }
        // See all channels (Teams' channel-list-item-seeall, Teams desktop
        // 26304 on testpc2, 2026-12-09): under a team with hidden channels,
        // in the brand colour where a channel's name goes; it opens the
        // team's page on its Channels tab, where hidden ones can be shown.
        Item {
            id: seeAllCh
            readonly property string navId: "seeAllChannels:" + teamRows.team.id
            visible: teamRows.open && teamRows.team.someHidden === true && !root.filtered
            width: list.width; height: visible ? 28 : 0
            Component.onCompleted: root.rowsForTest[navId] = seeAllCh
            Component.onDestruction: if (root.rowsForTest[navId] === seeAllCh) delete root.rowsForTest[navId]
            // (Teams 26334: its box is 24 tall at the row's top, the label 2
            // down in it.)
            Rectangle {
                id: seeAllChFill
                x: 16; width: parent.width - 32; height: 24; radius: root.th.radius
                color: root.th.listRowFill(false, seeAllChHover.hovered, seeAllChTap.pressed)
                border.color: root.ringColor; border.width: root.ringOn(seeAllCh.navId) ? 2 : 0
            }
            Text {
                x: 64; y: 2; text: qsTr("See all channels"); font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.onFill(seeAllChFill, root.th.brand)
                Accessible.ignored: true
            }
            HoverHandler { id: seeAllChHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { id: seeAllChTap; onTapped: root.manageTeam(teamRows.team.id) }
            Accessible.role: Accessible.TreeItem
            Accessible.name: qsTr("See all channels")
        }
        // (Teams' 4 px after it, as after a channel row.)
        Item { width: 1; height: seeAllCh.visible ? 4 : 0 }
    }

    // A row with an icon instead of a picture (Quick views).
    // A row of its own (Copilot, a quick view, New message). A quick view
    // with unread items is bold (700, NeutralForeground1) and its count
    // shows in Teams' badge (measured on Teams web 2026-11-27: a 16 px
    // circle 12 in from the row's end, 10/600 white on the brand).
    component ListRow: Item {
        id: lr
        property string label
        property string icon
        property bool selected: false
        property bool unread: false
        property int badge: 0
        /// Mark the filter's text in the label.
        property bool marks: false
        /// The label in NeutralForeground1 without bold (Reminders with
        /// some due), and Teams' "New" badge 4 after the label.
        property bool strong: false
        property bool isNew: false
        /// Teams free's Requests count: an outlined circle, not a brand pill.
        property bool plainBadge: false
        /// Its place in the keyboard's rows (navItems id).
        property string navId: ""
        Component.onCompleted: if (navId) root.rowsForTest[navId] = lr
        Component.onDestruction: if (navId && root.rowsForTest[navId] === lr) delete root.rowsForTest[navId]
        signal clicked()
        /// Its ··· (a quick view's "More quick view options").
        property string moreLabel: ""
        signal moreRequested(Item anchor, real px, real py)
        readonly property bool menuOpen: sliceMenu.opened && sliceMenu.navId === lr.navId
        readonly property bool showMore: lr.moreLabel !== "" && (lrHover.hovered || lr.menuOpen || (!!lr.navId && root.kbOn(lr.navId)))
        function openKeyMenu() { lr.moreRequested(lrMore, 0, 0) }
        width: list.width; height: 32
        Rectangle {
            id: lrFill
            x: 16; width: parent.width - 32; height: 32; radius: root.th.radius
            color: root.th.listRowFill(lr.selected, lrHover.hovered, lrTap.pressed && !lrMoreHover.hovered)
            border.color: root.ringColor; border.width: lr.navId && root.ringOn(lr.navId) ? 2 : 0
        }
        // (Teams 26334, testpc2 2026-12-22: Copilot's and a quick view's
        // text goes from #616161 to #424242 hovered, NeutralForeground3's
        // hover; TASK-0759.)
        readonly property Item fillForTest: lrFill
        /// The list's theme, typed.
        readonly property Theme th: root.th
        FluentIcon { x: 32; y: 6; name: lr.icon; size: 20; color: lr.th.onFill(lrFill, lr.selected || lr.unread ? lr.th.text : lrHover.hovered ? lr.th.textStrong : lr.th.textSecondary) }
        // Where the label (and its New badge) must end: before the count
        // badge, else 10 before the hovered ··· (as a chat row's name), else
        // 24 from the row's end.
        readonly property real labelEnd: (lrBadge.visible ? lrBadge.x - 8 : lr.showMore ? lrMore.x - 10 : width - 24) - (lrNew.visible ? lrNew.width + 4 : 0)
        readonly property Item nameForTest: lrLabel
        readonly property Item newForTest: lrNew
        readonly property Item moreForTest: lrMore
        Text {
            id: lrLabel
            x: 64; y: 6
            width: Math.max(0, Math.min(implicitWidth, lr.labelEnd - x))
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: lr.label
            font.family: root.th.font; font.pixelSize: root.th.base
            font.weight: lr.unread ? Font.Bold : Font.Normal
            color: lr.th.onFill(lrFill, lr.selected || lr.unread || lr.strong ? lr.th.text : lrHover.hovered ? lr.th.textStrong : lr.th.textSecondary)
            FilterMarks { query: lr.marks ? root.nameFilter : "" }
        }
        NewBadge { id: lrNew; visible: lr.isNew; x: lrLabel.x + lrLabel.width + 4; anchors.verticalCenter: parent.verticalCenter }
        Rectangle {
            id: lrMore
            visible: lr.showMore
            x: parent.width - 16 - 32; y: 4; width: 24; height: 24; radius: 4
            color: lrMoreHover.hovered ? root.th.hover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: lrMoreHover.hovered ? "more-horizontal-20-filled" : "more-horizontal-20"; size: 20; color: root.th.onFill([lrMore, lrFill], root.th.textStrong) }
            FocusRing { visible: !!lr.navId && root.moreRingOn(lr.navId) }
            HoverHandler { id: lrMoreHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: lr.moreRequested(lrMore, 0, 0) }
            Accessible.role: Accessible.Button
            Accessible.name: lr.moreLabel
        }
        Rectangle {
            id: lrBadge
            visible: lr.badge > 0 && !lr.showMore
            height: 16; radius: 8
            width: Math.max(16, lrBadgeText.implicitWidth + 8)
            x: parent.width - 16 - 12 - width; y: 8
            color: lr.plainBadge ? "transparent" : root.th.brandFill
            border.width: lr.plainBadge ? 1 : 0; border.color: root.th.stroke
            Text {
                id: lrBadgeText
                anchors.centerIn: parent
                textFormat: Text.PlainText
                text: lr.badge > 99 ? "99+" : String(lr.badge)
                font.family: root.th.font; font.pixelSize: 10; font.weight: Font.DemiBold
                color: lr.plainBadge ? root.th.onFill(lrFill, root.th.text) : root.th.onFill(lrBadge, "white")
            }
        }
        HoverHandler { id: lrHover }
        TapHandler { id: lrTap; onTapped: point => { if (lrMore.visible && root.onButton(lrMore, lr, point)) return; root.keyboardNav = false; if (lr.navId) root.focusId = lr.navId; lr.clicked() } }
        TapHandler { acceptedButtons: Qt.RightButton; enabled: lr.moreLabel !== ""; onTapped: ev => lr.moreRequested(lr, ev.position.x, ev.position.y) }
        Accessible.role: Accessible.TreeItem
        Accessible.name: lr.badge > 0 ? lr.label + ", " + qsTr("%n unread", "", lr.badge) : lr.label
    }

    // Section header: 12 px chevron and label, 28 px tall; your own
    // sections have Teams' ··· "More section options" on hover.
    component SectionHeader: Item {
        id: sh
        property string label
        property bool open: true
        /// It has Teams' ··· "More section options" (and the right-click
        /// menu).
        property bool hasMenu: false
        /// Its View is Unread only: Teams' "See read" eye button before
        /// the ··· (24 px, shown with it), whose flyout lists the read ones.
        property bool seeRead: false
        /// Folded, its unread count in Teams' badge (enableBadgingVNext
        /// BrandColors: 16 px, the brand, 12 in from the row's end).
        property int badge: 0
        /// Teams: the Quick views header is bold while a view is unread.
        property bool strong: false
        /// Your section's icon (a Teams emoticon key): Teams 26304 draws it
        /// 20 px at 16 in the row (y 4), the name moving from 16 to 40, with
        /// the emoticon's name as its tooltip.
        property string emoji: ""
        property string navId: ""
        /// Its section's id: a section moves by dragging its header (Teams
        /// desktop 26304: every section's header is draggable, Copilot's row
        /// isn't; the keyboard drag is for items only).
        property string folderId: ""
        readonly property real dragHeight: height
        Component.onCompleted: root.sectionHeaderMade(sh, true)
        Component.onDestruction: root.sectionHeaderMade(sh, false)
        opacity: root.sectionDragged(folderId) ? 0.5 : 1
        DragHandler {
            target: null
            enabled: root.sectionDraggable(sh.folderId)
            dragThreshold: 4
            grabPermissions: PointerHandler.CanTakeOverFromItems | PointerHandler.CanTakeOverFromHandlersOfDifferentType
            cursorShape: Qt.ClosedHandCursor
            onActiveChanged: root.sectionDragActive(active, sh, centroid.pressPosition)
            onCentroidChanged: if (active) root.dragMove(centroid.scenePosition)
        }
        onNavIdChanged: if (navId) root.rowsForTest[navId] = sh
        signal toggled()
        signal menuRequested(real px, real py)
        signal seeReadRequested(Item anchor)
        function openKeyMenu() { sh.menuRequested(hcFill4.x, hcFill4.y + hcFill4.height) }
        readonly property bool seeReadOpen: seeReadPopup.opened && !!root.seeReadSection && "sec:" + root.sectionKey(root.seeReadSection) === sh.navId
        readonly property bool showButtons: shHover.hovered || root.kbOn(sh.navId) || seeReadOpen
        width: list.width; height: 28
        // (Teams 26334, testpc2 2026-12-22: a section header hovers as every
        // tree row, its fui-TreeItemLayout white at 0.7 in Light over the
        // pane, and its text goes from NeutralForeground3 to its hover,
        // #616161 to #424242; TASK-0759.)
        readonly property Item fillForTest: shFill
        readonly property Item labelForTest: shLabel
        readonly property bool rowHovered: shHover.hovered
        /// The list's theme, typed.
        readonly property Theme th: root.th
        readonly property color inkColor: sh.th.onFill(shFill, sh.strong ? sh.th.text : sh.rowHovered ? sh.th.textStrong : sh.th.textSecondary)
        Rectangle {
            id: shFill
            x: 16; width: parent.width - 32; height: 28; radius: root.th.radius
            color: sh.th.listRowFill(false, sh.rowHovered, shTap.pressed && !smHover.hovered && !srbHover.hovered)
            border.color: root.ringColor; border.width: sh.navId && root.ringOn(sh.navId) ? 2 : 0
        }
        FluentIcon {
            x: 18; y: 8
            name: sh.open ? "chevron-down-12" : "chevron-right-12"; size: 12
            color: sh.inkColor
        }
        Emoticon {
            id: shEmoji
            visible: !!sh.emoji
            x: 32; y: 4
            key: sh.emoji; size: 20
            HoverHandler { id: shEmojiHover }
            ToolTip.visible: shEmojiHover.hovered && !!sh.emoji
            ToolTip.delay: 600
            ToolTip.text: sh.emoji ? root.appBackend.emoticonName(sh.emoji) : ""
        }
        Text {
            id: shLabel
            x: sh.emoji ? 56 : 32; y: 4
            width: Math.min(implicitWidth, parent.width - x - 24 - (shBadge.visible ? shBadge.width + 12 : 0) - (hcFill4.visible ? 32 : 0) - (seeReadButton.visible ? 24 : 0))
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: sh.label
            font.family: root.th.font; font.pixelSize: root.th.base
            font.weight: sh.strong ? Font.Bold : Font.Normal
            color: sh.inkColor
        }
        Rectangle {
            id: shBadge
            visible: sh.badge > 0 && !sh.open && !hcFill4.visible
            height: 16; radius: 8
            width: Math.max(16, shBadgeText.implicitWidth + 8)
            x: parent.width - 16 - 12 - width; anchors.verticalCenter: parent.verticalCenter
            color: root.th.brandFill
            Text {
                id: shBadgeText
                anchors.centerIn: parent
                textFormat: Text.PlainText
                text: sh.badge > 99 ? "99+" : String(sh.badge)
                font.family: root.th.font; font.pixelSize: 10; font.weight: Font.DemiBold
                color: root.th.onFill(shBadge, "white")
            }
        }
        Rectangle {
            id: seeReadButton
            visible: sh.seeRead && sh.showButtons
            x: hcFill4.x - 24; y: 2; width: 24; height: 24; radius: 4
            color: srbHover.hovered ? root.th.hover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "eye-20"; size: 20; color: root.th.onFill(seeReadButton, sh.seeReadOpen ? root.th.brand : root.th.textStrong) }
            HoverHandler { id: srbHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: sh.seeReadRequested(seeReadButton) }
            ToolTip.visible: srbHover.hovered
            ToolTip.delay: 600
            ToolTip.text: qsTr("See read")
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("See read")
        }
        Rectangle {
            id: hcFill4
            visible: sh.hasMenu && sh.showButtons
            x: parent.width - 16 - 32; y: 2; width: 24; height: 23.3; radius: 4
            color: smHover.hovered ? root.th.hover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: root.th.onFill(hcFill4, root.th.textStrong) }
            FocusRing { visible: root.moreRingOn(sh.navId) }
            HoverHandler { id: smHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: sh.menuRequested(parent.x, parent.y + parent.height) }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("More section options")
        }
        HoverHandler { id: shHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { id: shTap; onTapped: if (!smHover.hovered && !srbHover.hovered) { root.keyboardNav = false; if (sh.navId) root.focusId = sh.navId; sh.toggled() } }
        TapHandler { acceptedButtons: Qt.RightButton; enabled: sh.hasMenu; onTapped: ev => sh.menuRequested(ev.position.x, ev.position.y) }
        Accessible.role: Accessible.TreeItem
        Accessible.name: sh.label + (sh.badge > 0 && !sh.open ? ", " + qsTr("%n unread", "", sh.badge) : "") + (sh.open ? qsTr(", expanded") : qsTr(", collapsed"))

    }
}
