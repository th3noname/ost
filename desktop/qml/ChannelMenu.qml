// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// A channel's menu. The chat list's rows have Teams' own row menu
// (`listRow`, below); the channel's own window (More channel options) keeps
// the menu measured on winpc, 2026-11-09:
// See new posts at top | Open in new window | Manage notifications ▸,
// Move to section ▸, Hide | Edit channel, Manage channel, Copy link, Get
// email address, Workflows. (Hide reads Show for a hidden channel.) On the
// Manage channel page it starts Go to channel, Open in new window and has no
// Workflows.
// Manage notifications opens Teams' flyout beside the row: "Select what
// content notifies you" (12/20 semibold #616161, padding 0 8), then All new
// messages, @mentions and replies and Mute (64 tall: the check (16) at 4,
// the icon (20) at 24, the name (14/20) and what it means (12/16 #616161,
// 232 wide) at 50), a divider and Customize (32, the icon at 24).
Item {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// The channel as the team list has it: {id, name, general, notify,
    /// owner, layout, description, shown}.
    property var channel: ({})
    property string teamId: ""
    property string teamName: ""
    /// The channel's newest post (Follow all new threads starts there).
    property string newestPost: ""
    /// New posts show at the bottom (Teams' enableChannelsV2).
    property bool postsAtBottom: true
    /// The Manage channel page's More options.
    property bool manageMode: false
    /// See new posts at top / bottom: only for the channel that's open
    /// (Teams leaves it out on other channels' rows).
    property bool postsOrder: true
    /// Manage team's channel rows: no Hide / Show (the row has its own).
    property bool rowMode: false
    /// The chat backend, held once (qmllint: one unqualified access).
    readonly property var backendRef: Backends.chat
    /// The section it's in, for Move to section.
    readonly property var folderList: root.backendRef.foldersJson ? (JSON.parse(root.backendRef.foldersJson).folders || []) : []
    readonly property string holder: { const f = folderList.find(f => (f.kind === "Favorites" || f.kind === "UserCreated" || f.kind === "UserDefined") && f.items.indexOf(root.channel.id) >= 0); return f ? f.id : "" }
    signal goToChannel()
    signal openInNewWindow()
    /// Opened from a row under its team (Teams' team hierarchy): no Remove
    /// from section, Manage team tags or Go to team there.
    property bool fromHierarchy: true
    /// Go to team: the team's page (Manage team ▸ Channels); Manage team
    /// tags: its Tags tab.
    signal goToTeam()
    signal manageTeamTags()
    /// Manage channel tags: Manage channel on its Tags tab (a private or
    /// shared channel's own tags).
    signal manageChannelTags()
    /// The section the row is in, when it offers Start reordering ("").
    property string reorderGroup: ""
    signal startReordering(string group, string channelId)
    signal manageChannel()
    signal workflows()
    readonly property alias menu: menu

    function show(anchor, px, py) {
        menu.parent = anchor
        menu.x = px; menu.y = py
        menu.open()
    }
    /// The chat list's rows: under the row's ··· (or above it near the
    /// window's bottom), start-aligned, as Teams' Fluent menu; or at the
    /// point of a right-click.
    function showFor(anchor) { menu.parent = anchor; menu.openFor(anchor) }
    function showAt(anchor, px, py) { menu.parent = anchor; menu.openAt(anchor, px, py) }
    function moveTargets() {
        const out = folderList.filter(f => (f.kind === "Favorites" || f.kind === "UserCreated" || f.kind === "UserDefined") && f.id !== holder)
            .map(f => ({ label: f.title, to: f.id }))
        if (out.length) out.push({ separator: true })
        out.push({ label: qsTr("New section"), icon: "folder-add-20", newSection: true })
        return out
    }
    function act(op, arg) { root.backendRef.channelAction(op, root.teamId, root.channel.id, arg || "") }

    // Owners' items for a channel other than General (Teams: Recommend for
    // everyone / Stop recommending, then Archive channel and Delete
    // channel); an archived channel has Teams' short menu.
    readonly property bool teamOwner: { const t = JSON.parse(root.backendRef.teamsJson || "[]").find(t => t.id === root.teamId); return !!t && t.owner === true }
    readonly property bool ownedChannel: (root.channel.owner === true || teamOwner) && root.channel.general !== true
    /// The chat list's channel row (Teams' ChannelListItem entry point,
    /// Teams desktop 26304 on winpc, 2026-11-29, and its channel menu
    /// builder): Open in new window | Mark as unread, Manage notifications
    /// ▸, Move to section ▸, Hide | Edit channel, Manage channel, Copy link,
    /// Get email address, Workflows | Archive channel, Delete channel. No
    /// See new posts at top (Teams passes enableReverseScrollMessageList
    /// only from the channel's header) and no Recommend for everyone (only
    /// Manage team's channel list, TrinityChannelsTab, has it).
    property bool listRow: false
    readonly property var listRowItems: [].concat(
        [{ key: "window", label: qsTr("Open in new window"), icon: "open-window-20" }],
        root.reorderGroup ? [{ key: "reorder", label: qsTr("Start reordering"), icon: "arrow-sort-20", endIcon: "accessibility-20" }] : [],
        [{ separator: true },
         root.channel.unread === true
            ? { key: "read", label: qsTr("Mark as read"), icon: "glasses-20" }
            : { key: "unread", label: qsTr("Mark as unread"), icon: "glasses-off-20" },
         { key: "notify", label: qsTr("Manage notifications"), icon: "alert-20", flyout: true },
         { key: "move", label: qsTr("Move to section"), icon: "star-20", submenu: root.moveTargets() },
         // (Teams desktop 26304 on testpc2, 2026-12-09: a channel in
         // Favorites adds Remove from section, Manage team tags and Go to
         // team; under its team it has none of them.)
         !root.fromHierarchy && root.holder ? { key: "removeFrom", label: qsTr("Remove from section"), icon: "star-off-20" } : null,
         root.channel.shown === false ? { key: "show", label: qsTr("Show"), icon: "eye-20" } : { key: "hide", label: qsTr("Hide"), icon: "eye-off-20" },
         { separator: true },
         root.channel.channel_type === 1 && (root.channel.owner === true || root.teamOwner) ? { key: "addMembers", label: qsTr("Add members"), icon: "person-add-20" } : null,
         root.canShare ? { key: "share", label: qsTr("Share channel"), icon: "share-20", submenu: root.shareTargets } : null,
         // (General: its owners only, as in the header; Teams on the web
         // shows a member's General row without it.)
         root.canEdit ? { key: "edit", label: qsTr("Edit channel"), icon: "edit-20" } : null,
         root.threads ? null : { key: "manage", label: qsTr("Manage channel"), icon: "settings-20" },
         root.canChannelTags ? { key: "channelTags", label: qsTr("Manage channel tags"), icon: "tag-20" } : null,
         // (Teams' canShowManageTeamTags: a standard channel's only.)
         !root.fromHierarchy && root.teamMember && (root.channel.channel_type || 0) === 0 ? { key: "teamTags", label: qsTr("Manage team tags"), icon: "tag-20" } : null,
         { key: "link", label: qsTr("Copy link"), icon: "link-20" },
         { key: "email", label: qsTr("Get email address"), icon: "mail-20" },
         { key: "workflows", label: qsTr("Workflows"), icon: "workflows-20" },
         !root.fromHierarchy ? { key: "goTeam", label: qsTr("Go to team"), icon: "people-team-20", enabled: root.teamMember } : null],
        root.ownedChannel && !root.threads || root.canDelete || root.canLeave ? [{ separator: true }] : [],
        root.canLeave ? [{ key: "leave", label: qsTr("Leave channel"), icon: "person-arrow-left-20" }] : [],
        root.ownedChannel && !root.threads ? [{ key: "archive", label: qsTr("Archive channel"), icon: "archive-20" }] : [],
        root.canDelete ? [{ key: "delete", label: qsTr("Delete channel"), icon: "delete-20" }] : []
    ).filter(i => i !== null)
    readonly property var archivedItems: [
        { key: "window", label: qsTr("Open in new window"), icon: "open-window-20" },
        { key: "manage", label: qsTr("Manage channel"), icon: "settings-20" },
        { key: "link", label: qsTr("Copy link"), icon: "link-20" },
        { key: "restore", label: qsTr("Restore channel"), icon: "arrow-clockwise-20" },
        { key: "delete", label: qsTr("Delete channel"), icon: "delete-20" }
    ]
    // A Threads-layout channel (measured on winpc 2026-11-10): no posts
    // order, Manage channel, Recommend or Archive; owners get Delete only.
    readonly property bool threads: root.channel.layout === "Conversational"
    /// Header items that didn't fit (Teams' "Sidepane Features"), first,
    /// straight before Open in new window.
    property var movedItems: []
    signal openDetails()
    readonly property var ownerItems: ownedChannel && threads ? [{ separator: true }, { key: "delete", label: qsTr("Delete channel"), icon: "delete-20" }] : ownedChannel ? [
        root.channel.recommended
            ? { key: "unrecommend", label: qsTr("Stop recommending for everyone"), icon: "sparkle-20" }
            : { key: "recommend", label: qsTr("Recommend for everyone"), icon: "sparkle-20" },
        { separator: true },
        { key: "archive", label: qsTr("Archive channel"), icon: "archive-20" },
        { key: "delete", label: qsTr("Delete channel"), icon: "delete-20" }
    ] : []
    /// The channel header's More channel options (Teams' ChannelHeader
    /// entry point, Teams on the web 2026-11-27, ost-test1 and OST Test 2 in
    /// OST Test Team): [View meetings] | See new posts at top | Open in new
    /// window | Mark as unread, Manage notifications ▸ (shown channels),
    /// Move to section ▸, Hide | Edit channel, Manage channel (a private or
    /// shared channel's owners), Copy link, Get email address, Workflows |
    /// Archive channel (a private or shared channel's owners), Delete
    /// channel (owners, or members when the team lets them). No Recommend
    /// for everyone there (Teams keeps it to Manage team's channel list).
    property bool header: false
    /// View meetings leads the header menu unless the Meetings pane is open.
    property bool meetingsShown: true
    signal viewMeetings()
    readonly property var teamEntry: JSON.parse(root.backendRef.teamsJson || "[]").find(t => t.id === root.teamId) || ({})
    readonly property bool channelAdmin: root.channel.owner === true && (root.channel.channel_type || 0) !== 0
    /// In the team's own list (not a channel-only member of a shared
    /// channel): Manage team tags, and Go to team enabled.
    readonly property bool teamMember: !!root.teamEntry.id
    /// Share channel ▸: a shared channel's owners (Teams' rules `za`).
    readonly property bool canShare: (root.channel.channel_type || 0) === 2 && root.channelAdmin && root.channel.archived !== true
    readonly property var shareTargets: [
        { label: qsTr("With people"), share: "people" },
        { label: qsTr("With team"), share: "team" },
        { label: qsTr("With a team you own"), share: "own" }
    ]
    /// Leave channel: a private or shared channel (Teams' canLeave), not
    /// in an archived team.
    readonly property bool canLeave: (root.channel.channel_type || 0) !== 0 && root.teamEntry.archived !== true
    /// Edit channel (Teams' canEdit): General by its team's owners; a
    /// private or shared channel by its own owners (a member of one gets
    /// none: Teams desktop 26304, OST Test 2 in a private channel,
    /// 2026-12-10); another channel as before.
    readonly property bool canEdit: root.teamEntry.archived !== true
        && (root.channel.general === true ? root.teamOwner
            : (root.channel.channel_type || 0) !== 0 ? root.channel.owner === true
            : true)
    /// Manage channel tags (Teams' canManageChannelTags, its tags in
    /// private and shared channels on: a private or shared channel's
    /// members; OST Test 2, a member of a private channel, had it on Teams
    /// desktop 26304, 2026-12-10).
    readonly property bool canChannelTags: (root.channel.channel_type || 0) !== 0 && root.channel.archived !== true
    readonly property bool canDelete: root.channel.general !== true && teamEntry.archived !== true
        && (root.teamOwner || root.channelAdmin
            || ((root.channel.channel_type || 0) === 0 && (teamEntry.role === "guest" ? (teamEntry.member_delete_channels === true && teamEntry.guest_delete_channels === true) : teamEntry.member_delete_channels === true)))
    readonly property var headerItems: [].concat(
        // Teams' "Sidepane Features" group: View meetings and the header
        // items that didn't fit.
        root.meetingsShown ? [{ key: "meetings", label: qsTr("View meetings"), icon: "calendar-ltr-20" }] : [],
        root.movedItems,
        root.meetingsShown || root.movedItems.length ? [{ separator: true }] : [],
        root.threads ? [] : [root.postsAtBottom
            ? { key: "top", label: qsTr("See new posts at top"), icon: "channel-posts-top-20" }
            : { key: "bottom", label: qsTr("See new posts at bottom"), icon: "channel-posts-top-20" },
            { separator: true }],
        [{ key: "window", label: qsTr("Open in new window"), icon: "open-window-20" }, { separator: true },
         root.channel.unread === true
            ? { key: "read", label: qsTr("Mark as read"), icon: "glasses-20" }
            : { key: "unread", label: qsTr("Mark as unread"), icon: "glasses-off-20" }],
        root.channel.general === true || root.channel.shown !== false ? [{ key: "notify", label: qsTr("Manage notifications"), icon: "alert-20", flyout: true }] : [],
        [{ key: "move", label: qsTr("Move to section"), icon: "star-20", submenu: root.moveTargets() },
         root.channel.shown === false ? { key: "show", label: qsTr("Show"), icon: "eye-20" } : { key: "hide", label: qsTr("Hide"), icon: "eye-off-20" },
         { separator: true },
         root.channel.channel_type === 1 && (root.channel.owner === true || root.teamOwner) ? { key: "addMembers", label: qsTr("Add members"), icon: "person-add-20" } : null,
         root.canShare ? { key: "share", label: qsTr("Share channel"), icon: "share-20", submenu: root.shareTargets } : null,
         // General is renamed by its owners only (Teams: rename General
         // needs the channel's admin).
         root.canEdit ? { key: "edit", label: qsTr("Edit channel"), icon: "edit-20" } : null,
         root.channelAdmin && !root.threads ? { key: "manage", label: qsTr("Manage channel"), icon: "settings-20" } : null,
         root.canChannelTags ? { key: "channelTags", label: qsTr("Manage channel tags"), icon: "tag-20" } : null,
         { key: "link", label: qsTr("Copy link"), icon: "link-20" },
         { key: "email", label: qsTr("Get email address"), icon: "mail-20" },
         { key: "workflows", label: qsTr("Workflows"), icon: "workflows-20" }],
        root.channelAdmin && root.channel.general !== true || root.canDelete || root.canLeave ? [{ separator: true }] : [],
        root.canLeave ? [{ key: "leave", label: qsTr("Leave channel"), icon: "person-arrow-left-20" }] : [],
        root.channelAdmin && root.channel.general !== true && !root.threads ? [{ key: "archive", label: qsTr("Archive channel"), icon: "archive-20" }] : [],
        root.canDelete ? [{ key: "delete", label: qsTr("Delete channel"), icon: "delete-20" }] : []
    ).filter(i => i !== null)
    MenuPopup {
        id: menu
        margins: 8
        items: root.channel.archived === true ? root.archivedItems : root.header ? root.headerItems : root.listRow ? root.listRowItems : (root.manageMode
            ? [{ key: "go", label: qsTr("Go to channel"), icon: "channel-20" },
               { key: "window", label: qsTr("Open in new window"), icon: "open-window-20" },
               { separator: true }]
            : root.movedItems.concat(root.postsOrder && !root.threads ? [root.postsAtBottom
                ? { key: "top", label: qsTr("See new posts at top"), icon: "channel-posts-top-20" }
                : { key: "bottom", label: qsTr("See new posts at bottom"), icon: "channel-posts-top-20" },
               { separator: true }] : []).concat([
               { key: "window", label: qsTr("Open in new window"), icon: "open-window-20" }]).concat(
               // In a section you can reorder, with single pointer controls
               // on: Teams' Start reordering.
               root.reorderGroup ? [{ key: "reorder", label: qsTr("Start reordering"), icon: "arrow-sort-20", endIcon: "accessibility-20" }] : [],
               [{ separator: true }])).concat([
            { key: "notify", label: qsTr("Manage notifications"), icon: "alert-20", flyout: true },
            { key: "move", label: qsTr("Move to section"), icon: "star-20", submenu: root.moveTargets() },
            root.rowMode ? null : root.channel.shown === false
                ? { key: "show", label: qsTr("Show"), icon: "eye-20" }
                : { key: "hide", label: qsTr("Hide"), icon: "eye-off-20" },
            { separator: true },
            // A private channel's owners (Teams, measured 2026-11-20).
            root.channel.channel_type === 1 && (root.channel.owner === true || root.teamOwner) ? { key: "addMembers", label: qsTr("Add members"), icon: "person-add-20" } : null,
            { key: "edit", label: qsTr("Edit channel"), icon: "edit-20" },
            root.threads ? null : { key: "manage", label: qsTr("Manage channel"), icon: "settings-20" },
            { key: "link", label: qsTr("Copy link"), icon: "link-20" },
            { key: "email", label: qsTr("Get email address"), icon: "mail-20" }
        ], root.manageMode ? [] : [{ key: "workflows", label: qsTr("Workflows"), icon: "workflows-20" }], root.ownerItems).filter(i => i !== null)
        onFlyoutRequested: (i, row) => {
            if (i < 0 || !row) { notifyFlyout.close(); return }
            const p = row.mapToItem(menu.contentItem, 0, 0)
            notifyFlyout.parent = menu.contentItem
            notifyFlyout.x = -notifyFlyout.width + 4
            notifyFlyout.y = p.y - 4
            notifyFlyout.open()
        }
        onClosed: notifyFlyout.close()
        onPicked: i => {
            const k = items[i].key
            if (k === "top" || k === "bottom") root.act(k === "top" ? "posts-at-top" : "posts-at-bottom")
            else if (k === "meetings") root.viewMeetings()
            // (Teams announces it: ChannelMarkedAs(Un)readLabel; TASK-0645.)
            else if (k === "unread" || k === "read") { root.act(k); root.Accessible.announce(k === "unread" ? qsTr("Channel marked as unread", "chatList:k711uvhd7") : qsTr("Channel marked as read", "chatList:k94kt28j2")) }
            else if (k === "go") root.goToChannel()
            else if (k === "details") root.openDetails()
            else if (k === "window") root.openInNewWindow()
            else if (k === "reorder") root.startReordering(root.reorderGroup, root.channel.id)
            else if (k === "hide" || k === "show") root.act(k)
            else if (k === "addMembers") { const team = JSON.parse(root.backendRef.teamsJson || "[]").find(x => x.id === root.teamId) || {}; root.needShareMembers().shareMode = false; root.needShareMembers().startChannel(root.teamId, team.thread_id || "", root.teamName, root.channel.id, root.channel.name) }
            else if (k === "edit") root.needEditDialog().start(root.channel)
            else if (k === "manage") root.manageChannel()
            else if (k === "link") root.act("copy-link", root.channel.name)
            else if (k === "email") root.needEmailDialog().start(root.channel)
            else if (k === "workflows") root.workflows()
            else if (k === "recommend" || k === "unrecommend" || k === "restore") root.act(k)
            else if (k === "archive") archiveDialog.start(root.channel)
            else if (k === "delete") deleteDialog.start(root.channel)
            else if (k === "removeFrom") root.backendRef.folderAction("remove", JSON.stringify({ item: root.channel.id, from: root.holder }))
            else if (k === "teamTags") root.manageTeamTags()
            else if (k === "channelTags") root.manageChannelTags()
            else if (k === "goTeam") root.goToTeam()
            else if (k === "leave") leaveDialog.start(root.channel)
        }
        onSubPicked: (i, j) => {
            const t = items[i].submenu[j]
            if (t.share) root.share(t.share)
            else if (t.newSection) root.needSectionDialog().create(root.channel.id, root.holder)
            else if (t.to) root.backendRef.folderAction("move", JSON.stringify({ item: root.channel.id, to: t.to, from: root.holder }))
        }
    }
    // Made when first opened (TASK-0492).
    LazyObject {
        id: sectionDialogHolder
        parentItem: root
        component: Component {
            SectionDialog { id: sectionDialogSelf }
        }
    }
    readonly property var sectionDialog: sectionDialogHolder.item
    function needSectionDialog() { return sectionDialogHolder.get() }
    // A private channel's Add members (Teams' item before Edit channel).
    LazyObject {
        id: shareMembersHolder
        parentItem: root
        component: Component {
            AddMembersDialog { id: shareMembersSelf; parent: Overlay.overlay }
        }
    }
    readonly property var shareMembers: shareMembersHolder.item
    function needShareMembers() { return shareMembersHolder.get() }
    function leaveDialogForTest() { return leaveDialog }
    // Share channel ▸ (a shared channel's owners): With people (the Add
    // members dialog in its share mode), With team and With a team you own
    // (the dialogs Manage channel uses; With a team you own leaves out the
    // teams it's already shared with).
    LazyObject {
        id: shareDialogHolder
        parentItem: root
        component: Component {
            ShareChannelDialog { id: shareDialogSelf; parent: Overlay.overlay }
        }
    }
    readonly property var shareDialog: shareDialogHolder.item
    function share(kind) {
        const thread = root.teamEntry.thread_id || ""
        if (kind === "people") {
            const d = root.needShareMembers()
            d.shareMode = true
            d.startChannel(root.teamId, thread, root.teamName, root.channel.id, root.channel.name || "")
            return
        }
        const d = shareDialogHolder.get()
        d.sharedTeamIds = []
        if (kind === "own") root.backendRef.channelAction("shared-with", root.teamId, root.channel.id, "")
        d.start(kind, root.channel, root.teamId, thread)
    }
    Connections {
        target: root.backendRef
        enabled: !!root.shareDialog && root.shareDialog.opened
        function onChannelActionResultChanged() {
            const r = JSON.parse(root.backendRef.channelActionResult || "{}")
            if (r.op === "shared-with" && r.ok && r.channel === root.channel.id)
                root.shareDialog.sharedTeamIds = ((r.data.teams && r.data.teams.linkedTeams) || []).map(t => t.groupId)
        }
    }

    // Manage notifications ▸
    Popup {
        id: notifyFlyout
        onAboutToShow: notifyInside.active = true
        padding: 4
        width: 290 + 8
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        readonly property var choices: [
            { mode: "all", icon: "alert-on-20", label: qsTr("All new messages"), hint: qsTr("New messages, all @mentions, and replies to followed threads") },
            { mode: "mentions", icon: "alert-20", label: qsTr("@mentions and replies"), hint: qsTr("All @mentions and replies to followed threads") },
            { mode: "mute", icon: "alert-off-20", label: qsTr("Mute"), hint: qsTr("You'll still be notified for personal mentions and replies to followed threads") }
        ]
        // What it shows, made when it first opens (TASK-0492).
        contentItem: Loader {
            id: notifyInside
            active: false
            sourceComponent: Component {
                Column {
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
                        model: notifyFlyout.choices
                        Rectangle {
                            id: choice
                            required property var modelData
                            readonly property bool current: (root.channel.notify || "mentions") === modelData.mode
                            width: 290; height: 64; radius: 4
                            color: choiceHover.hovered ? root.th.menuHover : "transparent"
                            FluentIcon { visible: choice.current; x: 4; y: 8; size: 16; name: "checkmark-16"; color: root.th.onFill(choice, root.th.textStrong) }
                            FluentIcon { x: 24; y: 6; size: 20; name: choice.modelData.icon; color: root.th.onFill(choice, choiceHover.hovered ? root.th.text : root.th.textStrong) }
                            Column {
                                x: 50; y: 6; width: 232
                                Text { textFormat: Text.PlainText; text: choice.modelData.label; font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.onFill(choice, choiceHover.hovered ? root.th.text : root.th.textStrong) }
                                Text { width: 232; wrapMode: Text.Wrap; textFormat: Text.PlainText; text: choice.modelData.hint; font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.onFill(choice, root.th.textSecondary) }
                            }
                            HoverHandler { id: choiceHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: { notifyFlyout.close(); menu.close(); if (!choice.current) root.act("notify", choice.modelData.mode) } }
                            Accessible.role: Accessible.RadioButton
                            Accessible.checked: choice.current
                            Accessible.name: modelData.label
                        }
                    }
                    Item {
                        width: 290; height: 5
                        Rectangle { anchors.verticalCenter: parent.verticalCenter; x: -5; width: 300; height: root.th.tableBorder; color: root.th.divider }
                    }
                    Rectangle {
                        id: hcFill1
                        width: 290; height: 32; radius: 4
                        color: customHover.hovered ? root.th.menuHover : "transparent"
                        FluentIcon { x: 24; anchors.verticalCenter: parent.verticalCenter; size: 20; name: "options-20"; color: root.th.onFill(hcFill1, customHover.hovered ? root.th.text : root.th.textStrong) }
                        Text { x: 48; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Customize"); font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFill1, customHover.hovered ? root.th.text : root.th.textStrong) }
                        HoverHandler { id: customHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: { notifyFlyout.close(); menu.close(); root.needNotifyDialog().start(root.channel) } }
                        Accessible.role: Accessible.MenuItem
                        Accessible.name: qsTr("Customize")
                    }
                }
            }
        }
    }

    // Its "notifications settings for all channels" link: Teams'
    // launchSection(Notifications), the page at its top.
    // Made when first opened (TASK-0492).
    LazyObject {
        id: notifyDialogHolder
        parentItem: root
        component: Component {
            ChannelNotifyDialog { id: notifyDialogSelf; onOpenNotificationSettings: window.launchSettings("notifications") }
        }
    }
    readonly property var notifyDialog: notifyDialogHolder.item
    function needNotifyDialog() { return notifyDialogHolder.get() }
    LazyObject {
        id: editDialogHolder
        parentItem: root
        component: Component {
            ChannelEditDialog { id: editDialogSelf }
        }
    }
    readonly property var editDialog: editDialogHolder.item
    function needEditDialog() { return editDialogHolder.get() }
    LazyObject {
        id: emailDialogHolder
        parentItem: root
        component: Component {
            ChannelEmailDialog { id: emailDialogSelf }
        }
    }
    readonly property var emailDialog: emailDialogHolder.item
    function needEmailDialog() { return emailDialogHolder.get() }
    // What the dialogs show, kept up to date once they're made.
    component LiveValue: Binding { restoreMode: Binding.RestoreNone }
    LiveValue { target: root.sectionDialog; property: "existing"; value: root.folderList.map(f => f.title); when: !!root.sectionDialog }
    LiveValue { target: root.notifyDialog; property: "teamId"; value: root.teamId; when: !!root.notifyDialog }
    LiveValue { target: root.notifyDialog; property: "teamName"; value: root.teamName; when: !!root.notifyDialog }
    LiveValue { target: root.notifyDialog; property: "newestPost"; value: root.newestPost; when: !!root.notifyDialog }
    LiveValue { target: root.editDialog; property: "teamId"; value: root.teamId; when: !!root.editDialog }
    LiveValue { target: root.emailDialog; property: "teamId"; value: root.teamId; when: !!root.emailDialog }
    LiveValue { target: root.emailDialog; property: "teamName"; value: root.teamName; when: !!root.emailDialog }

    // Teams' channel dialogs (measured 2026-11-09): 600 wide, padding 20 30
    // 32, the title 18/28 semibold, the text 14/20, Cancel and the action
    // (96 x 31.3) at the end.
    component ChannelDialog: Popup {
        id: cd
        property var channel: ({})
        property string titleText
        property string actionText
        property string cancelText: qsTr("Cancel")
        /// No action button (Teams' last-owner notice has Close only).
        property bool actionShown: true
        default property alias body: bodyCol.data
        signal accepted()
        function start(c) { channel = c; open() }
        anchors.centerIn: Overlay.overlay
        modal: true; width: 600; padding: 0
        height: bodyCol.y + bodyCol.implicitHeight + 8 + 31.3 + 32.7
        background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
        Text {
            x: 30.7; y: 22.7; width: 508.8
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: cd.titleText
            font.family: root.th.font; font.pixelSize: 18; font.weight: Font.DemiBold
            lineHeight: 28; lineHeightMode: Text.FixedHeight
            color: root.th.text
            Accessible.role: Accessible.Heading
            Component.onCompleted: bodyCol.y = Qt.binding(() => y + height + 10)
        }
        Column { id: bodyCol; x: 30.7; width: 538.7 }
        Row {
            x: parent.width - 30.7 - width; y: cd.height - 32.7 - 31.3
            spacing: 8
            Rectangle {
                id: hcFill2
                width: 96; height: 31.3; radius: 4
                color: cdCancelHover.hovered ? root.th.rowHover : root.th.surface
                border.color: root.th.stroke; border.width: 0.67
                Text { anchors.centerIn: parent; textFormat: Text.PlainText; text: cd.cancelText; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill2, root.th.text) }
                HoverHandler { id: cdCancelHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: cd.close() }
                Accessible.role: Accessible.Button; Accessible.name: cd.cancelText
            }
            Rectangle {
                id: hcFill3
                visible: cd.actionShown
                // (Fluent's button: 96 at least, wider for a longer label.)
                width: Math.max(96, cdAction.implicitWidth + 24); height: 31.3; radius: 4
                color: cdOkHover.hovered ? root.th.brandHover : root.th.brandFill
                Text { id: cdAction; anchors.centerIn: parent; textFormat: Text.PlainText; text: cd.actionText; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill3, "white") }
                HoverHandler { id: cdOkHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { cd.close(); cd.accepted() } }
                Accessible.role: Accessible.Button; Accessible.name: cd.actionText
            }
        }
    }
    // Leave channel, as Teams desktop 26304 shows it (testpc2, OST Test 2
    // in a private channel, 2026-12-10, from the row's ··· and the
    // header's): 'Leave "{channel}" channel', 'Are you sure you want to
    // leave the channel "{channel}"?', Cancel / Leave channel. Its last owner
    // gets "Last owner cannot leave" / "You're the last owner of the
    // {channel} channel. There has to be at least one other owner for you to
    // leave the channel." with OK; a failure "Something went wrong when you
    // tried to leave." with Try again. Leaving goes through
    // removeThreadMembership (api::channels::leave_channel).
    ChannelDialog {
        id: leaveDialog
        property bool lastOwner: false
        property bool failed: false
        /// Its own Leave is on its way (only then is a failure its to show).
        property bool leaving: false
        titleText: failed ? "" : lastOwner ? qsTr("Last owner cannot leave") : qsTr("Leave \"%1\" channel").arg(channel.name || "")
        actionText: failed ? qsTr("Try again") : qsTr("Leave channel")
        actionShown: !lastOwner
        cancelText: lastOwner ? qsTr("OK") : qsTr("Cancel")
        function startFailed(c) { channel = c; lastOwner = false; failed = true; open() }
        onAboutToShow: if (!failed) { lastOwner = false; if (channel.owner === true) root.backendRef.channelAction("channel-members", root.teamId, channel.id, "") }
        onClosed: failed = false
        onAccepted: { leaving = true; root.backendRef.channelAction("leave-channel", root.teamId, channel.id, "") }
        Text {
            width: parent.width; wrapMode: Text.Wrap; textFormat: Text.PlainText
            text: leaveDialog.failed ? qsTr("Something went wrong when you tried to leave.")
                : leaveDialog.lastOwner ? qsTr("You're the last owner of the %1 channel. There has to be at least one other owner for you to leave the channel.").arg(leaveDialog.channel.name || "")
                : qsTr("Are you sure you want to leave the channel \"%1\"?").arg(leaveDialog.channel.name || "")
            font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
        }
        Item { width: 1; height: 12 }
        Connections {
            target: root.backendRef
            enabled: leaveDialog.opened || leaveDialog.leaving
            function onChannelActionResultChanged() {
                const r = JSON.parse(root.backendRef.channelActionResult || "{}")
                if (r.channel !== leaveDialog.channel.id) return
                if (r.op === "channel-members" && r.ok && leaveDialog.opened && !leaveDialog.failed)
                    leaveDialog.lastOwner = (r.data.members || []).filter(m => m.owner).length === 1 && leaveDialog.channel.owner === true
                else if (r.op === "leave-channel" && leaveDialog.leaving) { leaveDialog.leaving = false; if (!r.ok) leaveDialog.startFailed(leaveDialog.channel) }
            }
        }
    }
    ChannelDialog {
        id: archiveDialog
        property bool readOnly: false
        titleText: qsTr("Archive the %1 channel?").arg(channel.name || "")
        actionText: qsTr("Archive")
        onOpened: readOnly = false
        onAccepted: root.backendRef.channelAction("archive", root.teamId, channel.id, JSON.stringify({ readOnly: readOnly }))
        Text {
            width: parent.width; wrapMode: Text.Wrap
            text: qsTr("This will freeze all conversations in the channel. You can restore the channel any time.")
            font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
        }
        Item {
            width: parent.width; height: 36
            Rectangle {
                id: hcFill4
                x: 8; y: 10; width: 16; height: 16; radius: 2
                color: archiveDialog.readOnly ? root.th.brand : "transparent"
                border.color: archiveDialog.readOnly ? root.th.brand : root.th.textSecondary; border.width: 0.67
                FluentIcon { visible: archiveDialog.readOnly; anchors.centerIn: parent; size: 12; name: "checkmark-12"; color: root.th.onFill(hcFill4, "white") }
            }
            Text { x: 36; y: 8; text: qsTr("Make the SharePoint folder read-only for team members"); font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: archiveDialog.readOnly ? root.th.text : root.th.textSecondary }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: archiveDialog.readOnly = !archiveDialog.readOnly }
            Accessible.role: Accessible.CheckBox
            Accessible.checked: archiveDialog.readOnly
            Accessible.name: qsTr("Make the SharePoint folder read-only for team members")
        }
    }
    ChannelDialog {
        id: deleteDialog
        titleText: qsTr("Delete the %1 channel from the %2 team").arg(channel.name || "").arg(root.teamName)
        actionText: qsTr("Delete")
        onAccepted: root.backendRef.channelAction("delete-channel", root.teamId, channel.id, "")
        readonly property string site: { const t = JSON.parse(root.backendRef.teamsJson || "[]").find(t => t.id === root.teamId); return t ? t.site_url || "" : "" }
        Text {
            width: parent.width; wrapMode: Text.Wrap
            textFormat: Text.StyledText
            readonly property string esc: root.th.esc(deleteDialog.channel.name || "")
            // A private channel has its own site, so Teams says its files go
            // too (measured 2026-11-09).
            text: deleteDialog.channel.channel_type === 1
                ? qsTr("Are you sure you want to delete the <0>%1</0> channel? All files and conversations will be deleted.").arg(esc).replace("<0>", "<b>").replace("</0>", "</b>")
                : deleteDialog.site ? qsTr("Are you sure you want to delete the <0>%1</0> channel? All conversations will be deleted. <1>Your files are still accessible here</1>.").arg(esc).replace("<0>", "<b>").replace("</0>", "</b>")
                    .replace("<1>", () => "<a href=\"" + root.th.esc(String(deleteDialog.site).replace(/"/g, "%22").replace(/</g, "%3C").replace(/>/g, "%3E") + "/Shared%20Documents/" + encodeURI(deleteDialog.channel.name || "")) + "\">").replace("</1>", "</a>")
                : qsTr("Are you sure you want to delete the <0>%1</0> channel? All conversations will be deleted.").arg(esc).replace("<0>", "<b>").replace("</0>", "</b>") + " "
            font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
            linkColor: root.th.brandForeground1
            onLinkActivated: link => Backends.core.openExternal(link)
            HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
        }
    }

    // Test hooks.
    /// Manage notifications on its own, under `anchor` (the channel
    /// card's bell, TASK-0613).
    function showNotifyAt(anchor) { notifyFlyout.parent = anchor; notifyFlyout.x = 0; notifyFlyout.y = anchor.height + 4; notifyFlyout.open() }
    function openNotifyForTest() { menu.open(); notifyFlyout.parent = menu.contentItem; notifyFlyout.x = -notifyFlyout.width + 4; notifyFlyout.y = 60; notifyFlyout.open() }
    function customizeForTest() { root.needNotifyDialog().start(root.channel) }
    function editForTest() { root.needEditDialog().start(root.channel) }
    function emailForTest() { root.needEmailDialog().start(root.channel) }
    function closeAllForTest() { notifyFlyout.close(); menu.close(); if (notifyDialog) notifyDialog.close(); if (editDialog) editDialog.close(); if (emailDialog) emailDialog.close(); archiveDialog.close(); deleteDialog.close() }
    function archiveForTest() { archiveDialog.start(root.channel) }
    function deleteForTest() { deleteDialog.start(root.channel) }
}
