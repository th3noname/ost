// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

import com.ost.desktop
// A team's ··· menu on its row in the chat list (Teams' team context menu,
// measured on winpc 2026-11-09; docs/spec/chat-list-and-header.md §5.6):
// Hide all channels | Add member, Add channel, Manage team, Manage tags,
// Copy link, Archive | Leave, Delete. It opens above the button, its left
// edge on the button's.
// - Add member opens Add members to {team}.
// - Add channel opens Create a channel.
// - Hide all channels asks first ("Hide all channels in {team}?", 600 wide)
//   and then hides them through Teams' provisioning service.
// - Copy link copies Teams' team link.
// - Archive / Restore team (owners), Leave, Delete (owners) with Teams'
//   confirmations (TeamActionDialog).
// - Manage team opens the Manage team page; Manage tags its Tags tab.
Item {
    id: root
    /// The team as the team list has it ({id, thread_id, name, channels, …}).
    property var team: ({})
    signal manageTeam(string teamId)
    signal manageTags(string teamId)
    signal channelCreated(string channelId, string name)
    /// Offer Start reordering (single pointer controls on).
    property bool canReorder: false
    signal startReordering(string threadId)
    readonly property alias menu: menu
    readonly property var general: (team.channels || []).find(c => c.general) || ({ id: team.thread_id, name: "General" })
    readonly property bool anyShown: (team.channels || []).some(c => c.shown !== false)

    function show(anchor, px, py) {
        menu.parent = anchor
        menu.x = px; menu.y = py
        menu.open()
    }
    function addMember() { root.needAddMembers().start(root.team.id, root.team.thread_id, root.team.name) }
    function act(op) { Backends.chat.channelAction(op, root.team.id, root.team.thread_id, "") }

    MenuPopup {
        id: menu
        margins: 8
        items: (root.anyShown ? [{ key: "hide-all", label: qsTr("Hide all channels"), icon: "eye-off-20" }, { separator: true }] : [])
            // Single pointer controls on (Settings ▸ Accessibility): Teams'
            // Start reordering, after the divider (winpc 2026-11-16).
            .concat(root.canReorder ? [{ key: "reorder", label: qsTr("Start reordering"), icon: "arrow-sort-20", endIcon: "accessibility-20" }] : [])
            .concat(root.team.archived ? [] : [{ key: "add-member", label: qsTr("Add member"), icon: "person-add-20" }]).concat([
            { key: "add-channel", label: qsTr("Add channel"), icon: "channel-add-20" },
            { key: "manage", label: qsTr("Manage team"), icon: "settings-20" },
            { key: "tags", label: qsTr("Manage tags"), icon: "tag-20" },
            { key: "link", label: qsTr("Copy link"), icon: "link-20" }
        ]).concat(!root.team.owner ? [] : root.team.archived
            ? [{ key: "restore", label: qsTr("Restore team"), icon: "archive-arrow-back-20" }]
            : [{ key: "archive", label: qsTr("Archive"), icon: "archive-20" }]
        ).concat(root.team.archived ? [] : [{ separator: true }, { key: "leave", label: qsTr("Leave"), icon: "person-arrow-left-20" }]
        ).concat(root.team.owner && !root.team.archived ? [{ key: "delete", label: qsTr("Delete"), icon: "delete-20" }] : [])
        onPicked: i => {
            const k = items[i].key
            if (k === "hide-all") hideAll.open()
            else if (k === "reorder") root.startReordering(root.team.thread_id)
            else if (k === "add-member") root.needAddMembers().start(root.team.id, root.team.thread_id, root.team.name)
            else if (k === "add-channel") root.needCreateChannel().start(root.team.id, root.team.name)
            else if (k === "manage") root.manageTeam(root.team.id)
            else if (k === "tags") root.manageTags(root.team.id)
            else if (k === "link") root.act("team-link")
            else if (k === "archive") teamAction.start("archive", root.team.name)
            else if (k === "restore") root.act("team-restore")
            else if (k === "leave") teamAction.start("leave", root.team.name)
            else if (k === "delete") teamAction.start("delete", root.team.name)
        }
    }

    // Teams' confirmation (600 wide, the text 554.7 wide).
    ConfirmDialog {
        id: hideAll
        width: 600
        title: qsTr("Hide all channels in %1?").arg(root.team.name || "")
        body: qsTr("Channels will be removed from custom sections they're in, and if they're shared channels, hidden from teams they're shared with.")
        confirmText: qsTr("Hide")
        onConfirmed: root.act("hide-all")
    }

    // Made when first opened (TASK-0492).
    LazyObject {
        id: addMembersHolder
        parentItem: root
        component: Component {
            AddMembersDialog { id: addMembersSelf }
        }
    }
    readonly property var addMembers: addMembersHolder.item
    function needAddMembers() { return addMembersHolder.get() }
    TeamActionDialog {
        id: teamAction
        onConfirmed: checked => {
            if (kind === "archive") Backends.chat.channelAction("team-archive", root.team.id, root.team.thread_id, JSON.stringify({ readOnly: checked }))
            else if (kind === "leave") Backends.chat.channelAction("team-leave", root.team.id, root.team.thread_id, "")
            else if (kind === "delete") Backends.chat.channelAction("team-delete", root.team.id, root.team.thread_id, "")
        }
    }
    // Leaving: Teams' answer for the last owner, a toast for other failures.
    Connections {
        target: Backends.chat
        function onChannelActionResultChanged() {
            const r = JSON.parse(Backends.chat.channelActionResult || "{}")
            if (r.channel !== root.team.thread_id) return
            if (r.op === "team-leave") {
                const code = r.ok ? r.data.code : "failed"
                if (code === "OperationDeniedAsMemberIsLastAdminInTeam") teamAction.start("lastOwner", root.team.name)
                else if (code) Backends.core.showToast(qsTr("Leaving the team failed"), "error")
            } else if ((r.op === "team-archive" || r.op === "team-restore" || r.op === "team-delete") && !r.ok) {
                Backends.core.showToast(qsTr("Something went wrong on our end. Please try again."), "error")
            } else if (r.op === "team-delete" && r.ok) {
                // Teams takes the team out of the list at once.
                Backends.chat.reloadTeams()
            }
        }
    }
    // Made when first opened (TASK-0492).
    LazyObject {
        id: createChannelHolder
        parentItem: root
        component: Component {
            CreateChannelDialog { id: createChannelSelf }
        }
    }
    Connections {
        target: root.createChannel
        function onCreated(id, name) { root.channelCreated(id, name) }
    }
    readonly property var createChannel: createChannelHolder.item
    function needCreateChannel() { return createChannelHolder.get() }

    // Test hooks.
    function createChannelForTest() { return needCreateChannel() }
    function addMembersForTest() { return needAddMembers() }
    function teamActionForTest() { return teamAction }
    function hideAllForTest() { hideAll.open() }
    function closeAllForTest() { hideAll.close(); menu.close() }
}
