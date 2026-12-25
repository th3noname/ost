// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls
import "people_picker.mjs" as PeoplePicker
import "raised_hands.mjs" as RaisedHands
import "roster_sections.mjs" as RosterSections

// The meeting People pane (calling-right-side-panel "Participants"), laid
// out as Teams desktop draws it on winpc: a 58 px header, the "Type a name"
// search, then collapsible sections — "Waiting in lobby (n)" (split into
// "Waiting" and "Suspected threats" when the join shield flagged someone)
// and "In this meeting (n)". Section headers are 38 tall, rows 48.
Rectangle {
    id: root
    /// In the call: [{name, id, you, mutedNow, role, hand}].
    property var people: []
    /// Presenters manage what attendees see (a town hall or webinar with
    /// Manage what attendees see on).
    property bool managed: false
    /// The call's chat members ([{mri, name, me, presence}]): those not in
    /// the call show under "People added to the chat (n)", as Teams lists them.
    property var chatMembers: []
    /// Teams' shared display (Optimize for room) pane: the list only, no
    /// close, search, Share invite, lobby or section actions.
    property bool display: false
    /// In the lobby: [{id, name, suspected}].
    property var lobby: []
    property bool meeting: true
    /// A group call (a 1:1 call someone was invited into): Teams' roster
    /// says "Currently in this call", as in a 1:1 call.
    property bool groupCall: false
    /// People can be invited into the call (a 1:1 or group call): the box
    /// is Teams' people picker, "Invite someone or dial a number", and
    /// picking someone rings them in.
    property bool canInvite: false
    /// You may call phone numbers (Teams' isPSTNEnabled, the calling
    /// policy's PSTN calling): the box says "Invite someone or dial a
    /// number" and its suggestions start with the number what's typed
    /// reads as (TASK-0347); otherwise Teams' box says "Type a name" and
    /// lists people only.
    property bool dialNumbers: false
    readonly property string invitePlaceholder: dialNumbers ? qsTr("Invite someone or dial a number") : qsTr("Type a name", "calling:k1lrv3fdh")
    signal invite(string mri, string name)
    /// Those not in the call can be rung in from their row (Teams hides
    /// Request to join for attendees and in breakout rooms).
    property bool canRequestJoin: false
    /// The meeting's link to share; Teams' Share invite shows with it.
    property string inviteUrl: ""
    signal shareInvite()
    /// Teams' Mute all on "In this meeting".
    property bool canMuteAll: false
    /// You can manage others (organizer): the participant ··· menu offers
    /// Mute, Spotlight, roles and Remove; everyone can Pin for themselves.
    property bool canManage: false
    /// Teams Rooms in the meeting can be controlled from here (Teams'
    /// Control Room System: ECS enableRoomRemoteDesktop, desktop, not a
    /// 1:1 call).
    property bool roomRemote: false
    /// Who you pinned (Pin for me), if anyone.
    /// Whom you pinned, and whether the pin area is full (Teams' 9).
    property var pinnedIds: []
    property bool pinningFull: false
    /// A participant ··· menu choice: "mute", "pin", "unpin", "spotlight",
    /// "unspotlight", "attendee", "presenter" or "remove".
    signal participantAction(string action, string id, string name, string stateId)
    /// Participants can be reported (a scheduled meeting, as Report a
    /// concern).
    property bool canReport: false
    /// The meeting's attendee restrictions (bits: 1 mic, 2 camera): an
    /// attendee's row says "Cannot unmute" / "Cannot share video".
    property int attendeeRestrictions: 0
    /// You may lower others' hands (not an attendee): an organizer or a
    /// presenter, who may also restrict an attendee's mic and camera.
    property bool canLowerHands: false
    /// You're a presenter whose capabilities the organizer reduced (Teams'
    /// meetingCapability.isPresenterCapabilitiesReduced).
    property bool presenterLimited: false
    /// You may give yourself another name for the meeting (Edit display
    /// name).
    property bool canRename: false
    /// Your own view of yourself (Hide me; in the gallery), as the View
    /// menu sets them.
    property bool meHidden: false
    property bool meInGallery: true
    signal muteAll()
    /// The header's More actions (roster-header-more-menu), in Teams'
    /// order; each shows only when Teams would show it:
    /// [{k, t, icon}] with k "restrictMic" / "allowMic",
    /// "restrictCamera" / "allowCamera", "lowerHands", "attendance",
    /// "stopSpotlights", "lock" / "unlock".
    property var moreItems: []
    signal moreAction(string action)
    signal closed()
    signal admit(string id, string name)
    /// A suspected guest: Teams asks first.
    signal admitSuspected(string id, string name)
    signal deny(string id, string name)
    /// Teams' Admit all (no suspected guests waiting).
    signal admitAll()
    /// Teams' lobby chat (organizers): with one person waiting the lobby
    /// header's action is Chat (72 x 24, the chat glyph 20 and "Chat" 12,
    /// measured on winpc 2026-11-11).
    property bool lobbyChatAvailable: false
    signal chatLobby()
    /// Admit or deny everyone in a subsection: [{id, name}].
    signal admitEach(var list)
    signal denyEach(var list)

    color: root.th.pane
    Rectangle { width: root.th.tableBorder; height: parent.height; color: root.th.divider }

    property string query: ""
    /// Collapsed sections, by key.
    property var collapsed: ({})
    function toggle(key) { const c = Object.assign({}, collapsed); c[key] = !c[key]; collapsed = c }
    function matches(name) { return query.length === 0 || (name || "").toLowerCase().indexOf(query.toLowerCase()) >= 0 }

    /// The window's theme and call backend, typed for the rows.
    readonly property Theme th: theme
    readonly property var calls: Backends.call
    readonly property var core: Backends.core
    /// Raised hands in the order they went up (ids): the rank Teams shows.
    property var handOrder: []
    // Teams' sort (978369): raised hands by rank, then you, then phone
    // numbers, then by name (roster_sections.mjs).
    function sorted(list) { return RosterSections.sorted(list, handOrder, selfKey) }
    // Teams' roster sub-items: whoever joined in a Teams Room in the list
    // (mappedToMeetingRoom) nests under that room, the room drawn with a
    // ring and a line down to them. `limit`: how many top-level people
    // (the main list's 20; a room keeps its sub-items).
    function nested(list, limit) {
        const rooms = list.filter(p => !!p.room).map(p => p.id)
        const subOf = p => !p.room && !!p.meetingRoom && rooms.indexOf(p.meetingRoom) >= 0
        const out = []
        sorted(list.filter(p => !subOf(p))).slice(0, limit || list.length).forEach(p => {
            var subs = p.room ? sorted(list.filter(s => subOf(s) && s.meetingRoom === p.id)) : []
            out.push({ kind: "person", p: p, level: 1, parentWithSub: subs.length > 0 })
            subs.forEach((s, i) => out.push({ kind: "person", p: s, level: 1, sub: true, lastSub: i === subs.length - 1 }))
        })
        return out
    }
    /// Your id in handOrder.
    property string selfKey: ""
    /// A 1:1 call's other person (their MRI), left out of the picker like
    /// those in the roster (Teams' excludedUserIds, TASK-0568).
    property string peerKey: ""
    /// The meeting's invitees from its calendar event ([{id (MRI), email,
    /// name, rsvp}]): those not here show under "Others invited (n)" with
    /// their answer, as Teams lists them (TASK-0603).
    property var invited: []
    /// Teams' Suggestions: a channel meeting's channel's recent
    /// contributors ([{id, email, name}]).
    property var suggestions: []
    /// A breakout room (no Suggestions) and a meeting that masks
    /// identities (Teams' maskIdentitiesForRole: no not-in-call sections).
    property bool breakout: false
    property bool masked: false
    /// The drill-in a "See more" opened (a section's key), or "" for the
    /// main list (Teams' drill-in panel, "Return to main Participants
    /// panel" going back).
    property string drill: ""
    /// A meeting of more than 100 (Teams' 100 for hideOthersSection and
    /// hideSuggested): the not-in-call sections go, and stay gone for the
    /// call.
    property bool xl: false
    onPeopleChanged: if (people.length > 100) xl = true
    // (A new call starts small again: the pane outlives calls.)
    Connections {
        target: root.calls
        function onCallStateChanged() { if (root.calls.callState === "" || root.calls.callState === "ended") root.xl = false }
    }

    /// Teams' sections, in Teams' order (roster_sections.mjs).
    readonly property var sectionList: RosterSections.sections({
        people: root.people,
        lobby: root.display ? [] : root.lobby,
        invited: root.invited,
        chatMembers: root.chatMembers.filter(m => !m.me).map(m => ({ id: m.mri, name: m.name, email: m.email || "", presence: m.presence || "" })),
        suggestions: root.suggestions,
        meeting: root.meeting,
        groupCall: root.groupCall,
        breakout: root.breakout,
        masked: root.masked || root.display || root.xl,
        handOrder: root.handOrder,
        selfKey: root.selfKey,
        match: n => root.matches(n)
    })
    /// A section's name (without its count).
    function sectionName(sec) {
        switch (sec.key) {
        case "lobby": return qsTr("Waiting in lobby", "calling:kdr3yswgr")
        case "here": return root.meeting && !root.groupCall ? qsTr("In this meeting", "calling:k7zs2oxna") : qsTr("Currently in this call")
        case "presenters": return qsTr("Presenters", "calling:kafzjonlc")
        case "attendees": return qsTr("Attendees", "calling:k9koxp3ms")
        case "interpreters": return qsTr("Interpreters")
        case "invited": return qsTr("Others invited")
        case "chat": return qsTr("People added to the chat")
        case "suggestions": return qsTr("Suggestions")
        case "agents": return qsTr("Agents", "calling:kfx8r06p")
        }
        return ""
    }
    // Teams' section titles, "{{title}} ({{participantsCount}})", read
    // out as "{{title}}, {{participantsCount}} total" (testpc2, 2026-12-09).
    function sectionTitle(sec) {
        if (sec.key === "lobby") return qsTr("Waiting in lobby (%1)").arg(sec.count)
        if (sec.key === "presenters") return qsTr("Presenters (%1)").arg(sec.count)
        if (sec.key === "attendees") return qsTr("Attendees (%1)").arg(sec.count)
        return qsTr("%1 (%2)", "calling:k63z7tn13").arg(sectionName(sec)).arg(sec.count)
    }
    function sectionAria(sec) { return qsTr("%1, %2 total", "calling:k1vk8ycmk").arg(sectionName(sec)).arg(sec.count) }
    /// An invitee's answer, as Teams words it under their name.
    function rsvpText(k) {
        switch (k) {
        case "accepted": return qsTr("Accepted", "calling:kb1p24hge")
        case "declined": return qsTr("Declined", "calling:kdpih0f84")
        case "tentative": return qsTr("Tentative", "calling:kcj1o5jd4")
        case "noResponse": return qsTr("No response", "calling:k2s2pwbo7")
        case "organizer": return qsTr("Organizer", "calling:k1n7r1iyt")
        }
        return ""
    }
    // Rows of someone not in the call (invited, in the chat, suggested).
    function awayRows(sec, list) {
        return list.map(u => ({ kind: "person", level: 1, section: sec.key,
                                p: { id: u.id, name: u.name, presence: u.presence || "", chatOnly: true,
                                     line: sec.key === "invited" ? root.rsvpText(RosterSections.rsvp(u.rsvp)) : "" } }))
    }
    // A section's people as rows: all of them in its drill-in, else the
    // first 20 (15 suspected threats) and "See more".
    function sectionRows(sec, all) {
        const limit = all ? 0 : RosterSections.ROOT_LIMIT
        switch (sec.key) {
        case "here": case "presenters": case "attendees": case "interpreters":
            return nested(sec.people, limit)
        case "invited": case "chat": case "suggestions": case "agents":
            return awayRows(sec, limit ? sec.people.slice(0, limit) : sec.people)
        }
        return []
    }
    function seeMore(key, level) { return { kind: "seeMore", key: key, level: level || 1 } }

    // The rows, flattened: sections, subsections and people.
    readonly property var rows: {
        const out = []
        const muteAll = canMuteAll && !display ? qsTr("Mute all") : ""
        if (drill !== "") {
            // A drill-in lists one section's people, every one of them.
            const sec = sectionList.find(s => s.key === drill || (drill === "waiting" || drill === "threats") && s.key === "lobby")
            if (!sec) return out
            if (sec.key === "lobby") {
                const list = sec.people.filter(p => drill === "threats" ? p.suspected : drill === "waiting" ? !p.suspected : true)
                list.forEach(p => out.push({ kind: "lobby", p: p, level: 1 }))
            } else {
                sectionRows(sec, true).forEach(r => out.push(r))
            }
            return out
        }
        for (const sec of sectionList) {
            if (sec.key === "lobby") {
                const waiting = sec.people.filter(p => !p.suspected)
                const threats = sec.people.filter(p => p.suspected)
                const split = threats.length > 0
                out.push({ kind: "section", key: "lobby", title: sectionTitle(sec), aria: sectionAria(sec),
                           action: !split && sec.count > 1 ? qsTr("Admit all") : root.lobbyChatAvailable && waiting.length === 1 && !split ? qsTr("Chat") : "",
                           actionIcon: !split && sec.count === 1 && root.lobbyChatAvailable ? "chat-20" : "", level: 0 })
                if (collapsed.lobby) continue
                if (split) {
                    if (waiting.length > 0) {
                        out.push({ kind: "section", key: "waiting", title: qsTr("Waiting (%1)").arg(waiting.length),
                                   action: waiting.length > 1 ? qsTr("Admit (%1)").arg(waiting.length) : "", level: 1, list: waiting })
                        if (!collapsed.waiting) {
                            waiting.slice(0, RosterSections.ROOT_LIMIT).forEach(p => out.push({ kind: "lobby", p: p, level: 2 }))
                            if (waiting.length > RosterSections.ROOT_LIMIT) out.push(seeMore("waiting", 2))
                        }
                    }
                    out.push({ kind: "section", key: "threats", title: qsTr("Suspected threats (%1)").arg(threats.length),
                               action: threats.length > 1 ? qsTr("Deny (%1)").arg(threats.length) : "", level: 1, list: threats })
                    if (!collapsed.threats) {
                        threats.slice(0, RosterSections.THREAT_LIMIT).forEach(p => out.push({ kind: "lobby", p: p, level: 2 }))
                        if (threats.length > RosterSections.THREAT_LIMIT) out.push(seeMore("threats", 2))
                    }
                } else {
                    waiting.slice(0, RosterSections.ROOT_LIMIT).forEach(p => out.push({ kind: "lobby", p: p, level: 1 }))
                    if (waiting.length > RosterSections.ROOT_LIMIT) out.push(seeMore("lobby"))
                }
                continue
            }
            const inCall = sec.key === "here" || sec.key === "presenters"
            out.push({ kind: "section", key: sec.key, title: sectionTitle(sec), aria: sectionAria(sec), action: inCall ? muteAll : "", level: 0 })
            if (collapsed[sec.key]) continue
            sectionRows(sec, false).forEach(r => out.push(r))
            if (sec.count > RosterSections.ROOT_LIMIT) out.push(seeMore(sec.key))
        }
        return out
    }
    /// The drill-in's title: its section's, as Teams' drill-in header
    /// ("Presenters (25)").
    readonly property string drillTitle: {
        if (drill === "") return ""
        const sec = sectionList.find(s => s.key === drill || (drill === "waiting" || drill === "threats") && s.key === "lobby")
        if (!sec) return ""
        // (A lobby subsection that emptied: back to the main list too.)
        const waiting = sec.people.filter(p => !p.suspected).length, threats = sec.people.filter(p => p.suspected).length
        if (drill === "waiting") return waiting ? qsTr("Waiting (%1)").arg(waiting) : ""
        if (drill === "threats") return threats ? qsTr("Suspected threats (%1)").arg(threats) : ""
        return sectionTitle(sec)
    }
    // Teams goes back to the main list when a drill-in's section empties.
    onDrillTitleChanged: if (drill !== "" && drillTitle === "") drill = ""
    // The search box has focus whenever the main list shows (Teams'
    // root panel focuses roster-participants-search-input on open).
    function focusSearch() { if (!root.display && root.drill === "" && root.visible) field.forceActiveFocus() }
    onVisibleChanged: if (visible) { drill = ""; Qt.callLater(focusSearch) }
    onDrillChanged: if (drill === "") Qt.callLater(focusSearch)

    // Header: "Participants" and close (rail-header, 58 tall, from y 3).
    Item {
        id: header
        y: 3; width: parent.width; height: 58
        // A drill-in's back button (Teams' pane header, as Call health's:
        // 32 x 30 at 15.67), "Return to main Participants panel".
        Rectangle {
            id: backButton
            visible: root.drill !== ""
            x: 15.67; y: 13.67; width: 32; height: 30; radius: 4
            color: backHover.hovered ? root.th.menuHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "arrow-left-20"; size: 20; color: root.th.onFill(backButton, root.th.textStrong) }
            HoverHandler { id: backHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.drill = "" }
            ToolTip.visible: backHover.hovered
            ToolTip.delay: 250
            ToolTip.text: qsTr("Return to main Participants panel")
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Return to main Participants panel")
            Accessible.onPressAction: root.drill = ""
            activeFocusOnTab: visible
            Keys.onReturnPressed: root.drill = ""
            Keys.onSpacePressed: root.drill = ""
        }
        Text {
            x: root.drill !== "" ? 47.67 : 20.7; y: 17.7; height: 22
            width: (headerMore.visible ? headerMore.x : hcFill1.x) - x - 8
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
            text: root.drill !== "" ? root.drillTitle : qsTr("Participants")
            font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold
            color: root.th.text
            Accessible.role: Accessible.Heading
            Accessible.name: text
        }
        // More actions (more-menu-trigger): 32 x 31.33 left of close.
        Rectangle {
            id: headerMore
            visible: !root.display && root.drill === "" && root.moreItems.length > 0
            x: parent.width - 84; y: 13; width: 32; height: 31.33; radius: 4
            // Fluent's transparent button: no fill; the glyph turns filled
            // and brand-coloured on hover and while its menu is open.
            color: "transparent"
            FluentIcon {
                anchors.centerIn: parent; size: 20
                name: moreHover.hovered || moreMenu.opened ? "more-horizontal-20-filled" : "more-horizontal-20"
                color: moreHover.hovered || moreMenu.opened ? root.th.brand : root.th.textStrong
            }
            HoverHandler { id: moreHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: moreMenu.opened ? moreMenu.close() : moreMenu.openUnder(headerMore) }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("More actions")
        }
        Rectangle {
            id: hcFill1
            visible: !root.display
            x: parent.width - 52; y: 13.7; width: 32; height: 30; radius: 4
            color: closeHover.hovered ? root.th.menuHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(hcFill1, root.th.textStrong) }
            HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.closed() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Close participants pane")
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.th.tableBorder; color: root.th.divider }
    }

    // "Type a name" (a meeting's search box). In a 1:1 call Teams' people
    // picker instead (people-picker-input, measured on testpc1
    // 2026-11-26): the pane's whole width from just under the header
    // divider (y 79, 33 tall), #F0F0F0, no edge or corners, the text 13.3
    // in, the brand line under it while focused.
    readonly property bool wideBox: root.canInvite && !root.meeting
    Rectangle {
        id: search
        visible: !root.display && root.drill === ""
        x: root.wideBox ? 0.67 : 20.7; y: root.wideBox ? 79 : 77
        width: root.wideBox ? parent.width - 0.67 : 319.3; height: root.wideBox ? 33 : 32
        radius: root.wideBox ? 0 : 4
        color: root.wideBox ? root.th.pick("#F0F0F0", "#1F1F1F", "#000000") : root.th.surface
        TextInput {
            id: field
            x: root.wideBox ? 13.3 : 12.6; width: root.wideBox ? parent.width - x - 45 : 274; anchors.verticalCenter: parent.verticalCenter
            font.family: root.th.font; font.pixelSize: 14
            color: root.th.text
            clip: true
            selectByMouse: true
            onTextChanged: {
                root.query = text.trim()
                picker.results = []
                picker.highlighted = 0
                picker.keyed = false
                if (root.canInvite && root.query.length > 0) pickDebounce.restart()
            }
            Keys.onDownPressed: { picker.highlighted = Math.min(picker.options.length - 1, picker.highlighted + 1); picker.keyed = true }
            Keys.onUpPressed: { picker.highlighted = Math.max(0, picker.highlighted - 1); picker.keyed = true }
            Keys.onReturnPressed: if (picker.shown) picker.choose(picker.options[picker.highlighted])
            Keys.onEscapePressed: field.text = ""
            Accessible.role: Accessible.EditableText
            Accessible.name: root.canInvite || root.meeting ? root.invitePlaceholder : qsTr("Type a name")
        }
        Text {
            visible: field.text.length === 0
            x: field.x; anchors.verticalCenter: parent.verticalCenter
            textFormat: Text.PlainText
            // (A meeting's too: Teams' roster search says "Invite someone or
            // dial a number" with PSTN calling, its isPSTNEnabled.)
            text: root.canInvite || root.meeting ? root.invitePlaceholder : qsTr("Type a name")
            font.family: root.th.font; font.pixelSize: 14
            color: root.wideBox ? root.th.textSecondary : root.th.textTertiary
        }
        // (The people picker shows its search glyph only once there's text.)
        FluentIcon { visible: !root.wideBox || field.text.length > 0; x: parent.width - 30.7; anchors.verticalCenter: parent.verticalCenter; name: "search-20"; size: 20; color: root.th.textSecondary }
        // Teams' focused input: a 2 px brand line along the bottom.
        Rectangle { visible: field.activeFocus; anchors.bottom: parent.bottom; width: parent.width; height: 2; radius: 1; color: root.th.brand }
    }

    // "Share invite" (openSharePanelButton): 319.3 x 31.3 at 20.7, 119;
    // 14 semibold #242424 on white, a 0.67 NeutralStroke1 edge, the share
    // glyph before the label, both centred.
    Rectangle {
        id: shareInvite
        visible: root.meeting && root.inviteUrl.length > 0 && !root.display && root.drill === ""
        x: 20.7; y: 119; width: 319.3; height: 31.3; radius: 4
        color: shareHover.hovered ? root.th.menuHover : root.th.surface
        border.color: root.th.stroke; border.width: 0.67
        Row {
            anchors.centerIn: parent; spacing: 6
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "share-invite-20"; size: 20; color: root.th.onFill(shareInvite, root.th.text) }
            Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Share invite"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(shareInvite, root.th.text) }
        }
        HoverHandler { id: shareHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.shareInvite() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Share invite")
    }

    Flickable {
        id: list
        // The roster starts 155.3 down below Share invite (measured).
        // (Right under the 1:1 people picker, measured.)
        y: root.display ? 77 : root.drill !== "" ? 61 : shareInvite.visible ? 155.3 : root.wideBox ? search.y + search.height : search.y + search.height + 10
        width: parent.width; height: parent.height - y
        contentHeight: column.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        Column {
            id: column
            width: list.width
            Repeater {
                model: root.rows
                Loader {
                    required property var modelData
                    width: column.width
                    sourceComponent: modelData.kind === "section" ? sectionRow : modelData.kind === "lobby" ? lobbyRow : modelData.kind === "seeMore" ? seeMoreRow : personRow
                    onLoaded: item.entry = modelData
                }
            }
        }
    }

    // Teams' roster people picker (people-picker-list): typing in the box
    // lists the directory's people (searchV2) under it, the name with the
    // typed words in bold and the address's name in capitals; whoever is
    // already in the call (or being rung) and you are left out. Picking one
    // (click, or arrows and Enter) rings them in.
    Item {
        id: picker
        property var results: []
        /// The active option, which Enter picks: the first one until the
        /// arrow keys move it, as Teams (TASK-0568).
        property int highlighted: 0
        /// The arrow keys moved the active option: only then is it drawn
        /// highlighted (Fluent's TagPicker; people_picker.mjs).
        property bool keyed: false
        readonly property string tag: "callinvite" + Math.floor(Math.random() * 1e9).toString(36)
        /// The number what's typed reads as (pickerPhoneNumber's {mri,
        /// display}), once your dial plan is read, so the number is the
        /// one Teams makes of it.
        readonly property var typedNumber: {
            if (!root.canInvite || !root.dialNumbers || root.query.length === 0 || !Backends.core.dialPlanReady) return null
            let n = null
            try { n = JSON.parse(Backends.call.pickerPhoneNumber(root.query)) } catch (e) {}
            return n && n.mri ? n : null
        }
        /// Whose number it is ({q, mri, person}), as the engine last answered.
        property var numberLookup: null
        /// The lookup asked last ({id, q, mri}): only its answer counts.
        property var numberAsked: null
        property int numberSeq: 0
        // Asked once the number is known and the typing has paused: the
        // dial plan may come after the text (Codex on #296).
        onTypedNumberChanged: if (typedNumber && PeoplePicker.e164Mri(typedNumber.mri)) numberDebounce.restart()
        Timer {
            id: numberDebounce; interval: 300
            onTriggered: {
                const n = picker.typedNumber
                if (!n || !PeoplePicker.e164Mri(n.mri)) return
                picker.numberSeq++
                picker.numberAsked = { id: picker.tag + ":number:" + picker.numberSeq, q: root.query, mri: n.mri }
                Backends.core.eventsRequest("pickerNumberPerson", picker.numberAsked.id, JSON.stringify({ q: root.query, mri: n.mri }))
            }
        }
        /// The number's answer came: the active option stays the one the
        /// arrow keys picked, by its id (Codex on #296).
        function takeNumberLookup(lookup) {
            const before = picker.keyed ? (picker.options[picker.highlighted] || {}).mri : ""
            picker.numberLookup = lookup
            if (!before) return
            const i = picker.options.findIndex(o => o.mri === before)
            picker.highlighted = i >= 0 ? i : 0
            if (i < 0) picker.keyed = false
        }
        /// The number row (TASK-0347): Teams' picker puts it first for any
        /// text while you may dial numbers ("OST Test 2" is +167883782),
        /// with Teams' External badge; picking it rings the number into the
        /// call. A Teams user's number shows that person instead, and
        /// picking rings them (TASK-0568; people_picker.mjs); you and those
        /// already in the call are left out below, as Teams.
        readonly property var numberRow: PeoplePicker.numberRow(typedNumber, numberLookup, root.query)
        readonly property var options: {
            // (You and whoever is in the call are left out, the number's
            // person too, as Teams' picker excludes them; a directory row
            // for the number's person goes, as Teams dedupes its results.)
            const taken = root.people.map(p => (p.id || "").toLowerCase()).concat([root.selfKey.toLowerCase(), root.peerKey.toLowerCase()].filter(k => k))
            const row = numberRow
            const rest = row ? results.filter(r => (r.mri || "").toLowerCase() !== (row.mri || "").toLowerCase()) : results
            return (row ? [row] : []).concat(rest).filter(r => taken.indexOf((r.mri || "").toLowerCase()) < 0)
        }
        /// The test harness types without the window focused.
        property bool forTest: false
        readonly property bool shown: root.canInvite && (field.activeFocus || forTest) && root.query.length > 0 && options.length > 0
        function choose(o) {
            if (!o) return
            root.invite(o.mri, o.name || "")
            field.text = ""
        }
        Timer {
            id: pickDebounce; interval: 300
            onTriggered: Backends.core.eventsRequest("contactsSearch", picker.tag, JSON.stringify({ q: root.query }))
        }
        Connections {
            target: Backends.core
            function onEventsReply(id, json) {
                if (id.indexOf(picker.tag + ":number:") === 0) {
                    const asked = picker.numberAsked
                    // (Only the latest lookup's answer, failed or not.)
                    if (!asked || id !== asked.id) return
                    let n = {}
                    try { n = JSON.parse(json) } catch (e) {}
                    // A failed lookup leaves the number row, as Teams falls
                    // back to the number.
                    picker.takeNumberLookup({ q: asked.q, mri: asked.mri, person: n.error ? null : (n.person || null) })
                    return
                }
                if (id !== picker.tag) return
                let v = {}
                try { v = JSON.parse(json) } catch (e) {}
                if (v.q !== root.query) return
                picker.results = v.people || []
                picker.highlighted = 0
                picker.keyed = false
            }
        }
        visible: shown
        z: 10
        // Measured on testpc1 (2026-11-26): 4 in from each side, flush
        // under the box, 3 padding; rows 50 tall 2 apart, the highlighted
        // one #F5F5F5 in a 2 px edge; the picture 32 at 12, the name (14,
        // the typed text in bold where the name starts with it) and the
        // address's name in capitals (12, #616161) at 60.
        x: 4; y: search.y + search.height + 1
        width: root.width - 8; height: Math.min(suggestions.contentHeight + 6, root.height - y - 8)
        FluentSurface { anchors.fill: parent; depth: 8; radius: 4; color: root.th.surface }
        ListView {
            id: suggestions
            anchors.fill: parent; anchors.margins: 3
            clip: true; model: picker.options
            spacing: 2
            boundsBehavior: Flickable.StopAtBounds
            delegate: Rectangle {
                id: opt
                required property var modelData
                required property int index
                width: ListView.view.width; height: 50; radius: 4
                readonly property bool lit: PeoplePicker.highlighted(index, picker.highlighted, picker.keyed)
                color: opt.lit || optHover.hovered ? root.th.menuHover : "transparent"
                // Fluent's StrokeFocus2 around the highlighted one.
                border.width: opt.lit && field.activeFocus ? 2 : 0
                border.color: root.th.pick("#000000", "#FFFFFF", "#FFFFFF")
                readonly property bool phone: opt.modelData.kind === "phone"
                Avatar { x: 12; anchors.verticalCenter: parent.verticalCenter; size: 32; name: opt.modelData.name || ""; photoId: opt.phone ? "" : (opt.modelData.mri || ""); phone: opt.phone }
                Text {
                    visible: !opt.phone
                    x: 60; y: 6; width: parent.width - 72; elide: Text.ElideRight
                    textFormat: Text.StyledText
                    text: root.boldedPrefix(opt.modelData.name || "", root.query)
                    font.family: root.th.font; font.pixelSize: 14; color: root.th.textStrong
                }
                Text {
                    visible: !opt.phone
                    x: 60; y: 27; width: parent.width - 72; elide: Text.ElideRight
                    textFormat: Text.StyledText
                    text: root.boldedPrefix(opt.modelData.detail || "", root.query)
                    font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary
                }
                // The number row (measured in Teams on the web as ost-test1,
                // 2026-12-06): the phone picture, the number (14, #424242,
                // 20 tall at 11.5, not in bold) and Teams' External badge
                // 4 after it (24 tall at 9.5); no second line.
                Text {
                    id: numberText
                    visible: opt.phone
                    x: 60; y: 11.5; height: 20
                    width: Math.min(implicitWidth, parent.width - x - 12 - numberBadge.width - 4)
                    verticalAlignment: Text.AlignVCenter
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: opt.modelData.name || ""
                    font.family: root.th.font; font.pixelSize: 14; color: root.th.pick("#424242", "#D6D6D6", "#FFFFFF")
                }
                ExternalBadge { id: numberBadge; visible: opt.phone; x: numberText.x + numberText.width + 4; y: 9.5 }
                HoverHandler { id: optHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: picker.choose(opt.modelData) }
                Accessible.role: Accessible.ListItem
                // (Teams: "+1 805-555-0100 External unfamiliar".)
                Accessible.name: opt.phone ? (opt.modelData.name || "") + " " + qsTr("External unfamiliar", "people:kgtydtx")
                                           : (opt.modelData.name || "") + ", " + (opt.modelData.detail || "")
            }
        }
    }
    // The test harness (--invite-test): type in the box, read and pick
    // the suggestions.
    function typeForTest(t) { picker.forTest = true; field.forceActiveFocus(); field.text = t }
    function inviteOptionsForTest() { return picker.options.map(o => o.name) }
    /// The suggestions with their ids ("phone 4:+18055550100 +1 805-555-0100").
    function inviteRowsForTest() { return picker.options.map(o => (o.kind || "person") + " " + o.mri + " " + o.name) }
    function placeholderForTest() { return root.invitePlaceholder }
    function pickForTest(i) { picker.choose(picker.options[i]) }
    function pickAllForTest() { const all = picker.options.slice(); all.forEach(o => root.invite(o.mri, o.name || "")); field.text = "" }
    /// The typed text in bold where the line starts with all of it (Teams:
    /// "OST Test 2" marks "OST Test 2", not "OST Test Room").
    function boldedPrefix(t, q) {
        const esc = s => root.th.esc(String(s))
        const k = String(q || "").trim()
        return k && String(t).toLowerCase().indexOf(k.toLowerCase()) === 0 ? "<b>" + esc(String(t).slice(0, k.length)) + "</b>" + esc(String(t).slice(k.length)) : esc(t)
    }

    // A section or subsection header: 38 tall, chevron and 12 px label,
    // indented 16 per level; the section's action on the right.
    Component {
        id: sectionRow
        Item {
            id: sectionItem
            property var entry: ({})
            height: 38
            readonly property real indent: 16 * (entry.level || 0)
            FluentIcon {
                x: 2.7 + sectionItem.indent + 6; y: 13
                name: "chevron-right-12"; size: 12; color: root.th.textSecondary
                rotation: root.collapsed[sectionItem.entry.key] ? 0 : 90
            }
            Text {
                x: 2.7 + sectionItem.indent + 26; anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.PlainText
                text: sectionItem.entry.title || ""
                font.family: root.th.font; font.pixelSize: 12
                color: root.th.textStrong
            }
            TapHandler { onTapped: root.toggle(sectionItem.entry.key) }
            Accessible.role: Accessible.Button
            Accessible.name: sectionItem.entry.aria || sectionItem.entry.title || ""
            Rectangle {
                id: hcFill2
                visible: !!sectionItem.entry.action
                anchors.right: parent.right; anchors.rightMargin: 22
                y: 7; height: 24; radius: 4
                width: Math.max(72, actionRow.implicitWidth + 21.3)
                color: actionHover.hovered ? root.th.menuHover : root.th.surface
                border.color: root.th.stroke; border.width: 0.67
                Row {
                    id: actionRow
                    anchors.centerIn: parent
                    spacing: 4
                    FluentIcon { visible: !!sectionItem.entry.actionIcon; name: sectionItem.entry.actionIcon || "chat-20"; size: 20; color: root.th.onFill(hcFill2, root.th.text); anchors.verticalCenter: parent.verticalCenter }
                    Text {
                        id: actionText
                        anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.PlainText
                        text: sectionItem.entry.action || ""
                        font.family: root.th.font; font.pixelSize: 12
                        color: root.th.onFill(hcFill2, root.th.text)
                    }
                }
                HoverHandler { id: actionHover; cursorShape: Qt.PointingHandCursor }
                TapHandler {
                    onTapped: {
                        if (sectionItem.entry.key === "here" || sectionItem.entry.key === "presenters") root.muteAll()
                        else if (sectionItem.entry.key === "lobby" && sectionItem.entry.action === qsTr("Chat")) root.chatLobby()
                        else if (sectionItem.entry.key === "lobby") root.admitAll()
                        else if (sectionItem.entry.key === "waiting") root.admitEach(sectionItem.entry.list.map(p => ({ id: p.id, name: p.name })))
                        else if (sectionItem.entry.key === "threats") root.denyEach(sectionItem.entry.list.map(p => ({ id: p.id, name: p.name })))
                    }
                }
                Accessible.role: Accessible.Button
                Accessible.name: sectionItem.entry.action || ""
            }
        }
    }

    // Someone waiting: avatar, name (and badge), Admit ✓ and Deny ✗.
    Component {
        id: lobbyRow
        Item {
            id: lobbyItem
            property var entry: ({ p: {} })
            readonly property var p: entry.p || ({})
            height: 48
            readonly property real avatarX: 2.7 + 19 + 17 * ((entry.level || 1) - 1)
            GuestAvatar { visible: !!lobbyItem.p.suspected; x: lobbyItem.avatarX; y: 8; personId: lobbyItem.p.id || "" }
            Avatar { visible: !lobbyItem.p.suspected; x: lobbyItem.avatarX; y: 8; size: 32; name: lobbyItem.p.name || ""; photoId: "" }
            Row {
                x: lobbyItem.avatarX + 44; anchors.verticalCenter: parent.verticalCenter
                spacing: 4
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(implicitWidth, (parent.parent.width - 82) - parent.x - 4 - (unv.visible ? unv.width + 4 : 0))
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: lobbyItem.p.name || ""
                    font.family: root.th.font; font.pixelSize: 14
                    color: root.th.text
                }
                UnverifiedBadge { id: unv; visible: !!lobbyItem.p.suspected; anchors.verticalCenter: parent.verticalCenter }
            }
            LobbyButton {
                x: parent.width - 82; y: 12
                icon: "checkmark-20"; tint: root.th.pick("#107C10", "#54B054"); label: qsTr("Admit participant in lobby")
                onClicked: lobbyItem.p.suspected ? root.admitSuspected(lobbyItem.p.id, lobbyItem.p.name) : root.admit(lobbyItem.p.id, lobbyItem.p.name)
            }
            LobbyButton {
                x: parent.width - 50; y: 12
                icon: "dismiss-20"; tint: root.th.redForeground3; label: qsTr("Deny participant in lobby")
                onClicked: root.deny(lobbyItem.p.id, lobbyItem.p.name)
            }
            Accessible.role: Accessible.ListItem
            Accessible.name: (p.name || "") + (p.suspected ? " " + qsTr("Unverified") : "")
        }
    }

    // Someone in the call: avatar, name, role, raised hand, mic.
    Component {
        id: personRow
        Item {
            id: personItem
            property var entry: ({ p: {} })
            readonly property var p: entry.p || ({})
            height: 48
            // Under a Teams Room (measured on winpc 2026-11-23): sub-items
            // 36.3 further in; the room's avatar in a 2 px brand ring 1 px
            // out (38 across), a 2 px brand line from it down to a 10 px
            // brand circle beside the last one in the room.
            readonly property real indent: entry.sub ? 36.3 : 0
            Rectangle {
                visible: !!personItem.entry.parentWithSub
                x: 18.7; y: 5; width: 38; height: 38; radius: 19
                color: "transparent"; border.width: 2; border.color: root.th.brand
            }
            Rectangle { visible: !!personItem.entry.parentWithSub; x: 36.7; y: 43; width: 2; height: 5; color: root.th.brand }
            Rectangle { visible: !!personItem.entry.sub; x: 36.7; y: 0; width: 2; height: personItem.entry.lastSub ? 23 : 48; color: root.th.brand }
            Rectangle {
                visible: !!personItem.entry.lastSub
                x: 32.7; y: 23; width: 10; height: 10; radius: 5
                color: "transparent"; border.width: 2; border.color: root.th.brand
            }
            // (A phone number, `4:`, has Teams' phone picture, TASK-0347.)
            Avatar { visible: !personItem.p.suspected; x: 21.7 + personItem.indent; y: 8; size: 32; name: personItem.p.name || ""; phone: (personItem.p.id || "").indexOf("4:") === 0
                     photoId: phone ? "" : (personItem.p.id || ""); presence: personItem.p.presence || "" }
            GuestAvatar { visible: !!personItem.p.suspected; x: 21.7 + personItem.indent; y: 8; personId: personItem.p.id || "" }
            // A raised hand rings their picture: Teams' 2 px marigold
            // (#EAA300) ring 2 out from it (measured on testpc2 2026-12-09).
            Rectangle {
                visible: !!personItem.p.hand && !personItem.p.chatOnly
                x: 21.7 + parent.indent - 4; y: 4; width: 40; height: 40; radius: 20
                color: "transparent"; border.width: 2; border.color: root.th.pick("#EAA300", "#F2C661", "#FFFFFF")
            }
            Column {
                x: 65.7 + parent.indent; anchors.verticalCenter: parent.verticalCenter
                width: parent.width - x - 46
                // The name, and for an anonymous guest Teams' 16 px
                // Unverified trust icon 4 px after it.
                Row {
                    height: 18.7; spacing: 4
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        width: Math.min(implicitWidth, personRowColumn.width - (trust.visible ? 20 : 0))
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: personItem.p.name || ""
                        font.family: root.th.font; font.pixelSize: 14
                        color: root.th.text
                    }
                    FluentIcon { id: trust; visible: !!personItem.p.guest; anchors.verticalCenter: parent.verticalCenter; name: "person-unverified-16"; size: 16; color: root.th.text }
                }
                // Teams names only the organizer here, and in Sign language
                // mode the interpreters ("{{rosterItemMessage}}, …").
                // An invitee not here: their answer (Teams' "Accepted",
                // "No response"…).
                Text {
                    visible: !!personItem.p.line
                    height: 16; verticalAlignment: Text.AlignVCenter
                    width: personRowColumn.width; elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: personItem.p.line || ""
                    font.family: root.th.font; font.pixelSize: 12
                    color: root.th.textStrong
                }
                Text {
                    readonly property bool organizer: (personItem.p.role || "").toLowerCase() === "organizer"
                    visible: organizer || !!personItem.p.signLine
                    height: 16; verticalAlignment: Text.AlignVCenter
                    textFormat: Text.PlainText
                    text: organizer && personItem.p.signLine ? qsTr("Organizer") + ", " + personItem.p.signLine : organizer ? qsTr("Organizer") : (personItem.p.signLine || "")
                    font.family: root.th.font; font.pixelSize: 12
                    color: root.th.textStrong
                }
                id: personRowColumn
            }
            // Teams' trailing icons, in its order (RenderRosterItemStatusIndicator):
            // Pinned or Spotlighted, the raised hand (its place in the queue
            // and the emoji), "Cannot share video", then the mic ("Cannot
            // unmute", "Muted", "Unmuted"). An attendee's mic and camera
            // follow the meeting's attendee restrictions and their own
            // (TASK-0623).
            readonly property bool attendee: (personItem.p.role || "").toLowerCase() === "attendee"
            readonly property bool audioRestricted: attendee && RosterSections.restricted(false, root.attendeeRestrictions, personItem.p.restrictions)
            readonly property bool videoRestricted: attendee && RosterSections.restricted(true, root.attendeeRestrictions, personItem.p.restrictions)
            // (Cannot share video takes 24 before the mic.)
            readonly property real shift: videoRestricted && !personItem.p.chatOnly && !personItem.p.calling ? 24 : 0
            // A raised hand: its place in the queue (14 px) and Teams'
            // raised-hand emoji (32 px, raisehandV3-3D), 5 before the mic.
            readonly property int handRank: p.hand ? RaisedHands.handNumber(root.handOrder.indexOf(p.you ? root.selfKey : p.id)) : 0
            // The rank and the emoji sit on a grey pill (38 x 26, radius 4,
            // #E6E6E6) ending 11 before the mic (testpc2 2026-12-09).
            Rectangle {
                visible: !!personItem.p.hand && !personItem.p.chatOnly
                x: parent.width - 88 - parent.shift; y: 11; width: 38; height: 26; radius: 4
                color: root.th.pick("#E6E6E6", "#3D3D3D", "transparent")
            }
            Text {
                id: handRankText
                visible: !!personItem.p.hand && personItem.handRank > 0
                x: parent.width - 77 - parent.shift - width; y: 14; height: 20
                verticalAlignment: Text.AlignVCenter
                textFormat: Text.PlainText
                text: personItem.handRank
                font.family: root.th.font; font.pixelSize: 14
                color: root.th.text
            }
            Image {
                visible: !!personItem.p.hand
                x: parent.width - 80 - parent.shift; y: 8; width: 32; height: 32
                source: { Backends.core.emoticonsVersion; return visible ? Backends.core.cardImage("https://statics.teams.cdn.office.net/evergreen-assets/skype/v2/raisehandV3-3D/64.png") : "" }
                sourceSize: Qt.size(64, 64)
                smooth: true
                Accessible.role: Accessible.Graphic
                Accessible.name: handRankText.visible ? qsTr("Hand raised position %1").arg(parent.handRank) : qsTr("Hand raised")
            }
            // Pinned (Pin for me): Teams' 20 px pin, 8 before the mic, or
            // 12 before a raised hand's rank; Spotlighted in its place
            // (Teams shows one of the two).
            readonly property bool pinned: !personItem.p.chatOnly && root.pinnedIds.indexOf(personItem.p.you ? root.selfKey : personItem.p.id) >= 0
            readonly property bool spotlighted: !personItem.p.chatOnly && !!personItem.p.spotlight
            FluentIcon {
                visible: parent.pinned || parent.spotlighted
                x: personItem.p.hand ? parent.width - 88 - parent.shift - 12 - 20 : parent.width - 68 - parent.shift
                anchors.verticalCenter: parent.verticalCenter
                name: parent.spotlighted ? "spotlight-20" : "pin-20"; size: 20; color: root.th.textStrong
                Accessible.role: Accessible.Graphic
                Accessible.name: parent.spotlighted ? qsTr("Spotlighted") : qsTr("Pinned")
            }
            FluentIcon {
                visible: parent.shift > 0
                x: parent.width - 64; anchors.verticalCenter: parent.verticalCenter
                name: "video-prohibited-20"; size: 20; color: root.th.textStrong
                Accessible.role: Accessible.Graphic
                Accessible.name: qsTr("Cannot share video")
            }
            HoverHandler { id: rowHover }
            // Right-click opens the same menu (Teams' context menu on the row).
            TapHandler {
                acceptedButtons: Qt.RightButton
                enabled: !personItem.p.chatOnly && !personItem.p.calling && !personItem.p.failed && root.meeting
                onTapped: ev => participantMenu.openAt(parent, ev.position.x, ev.position.y, personItem.p)
            }
            // Someone invited who wasn't added: Teams' leaving row says why
            // ("Declined", "No response", "Adding failed") with a Retry
            // button that rings them again (calling-roster Hd; TASK-0623).
            Row {
                visible: !!personItem.p.failed
                anchors.right: parent.right; anchors.rightMargin: 14
                anchors.verticalCenter: parent.verticalCenter
                spacing: 4
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: personItem.p.failed === "declined" ? qsTr("Declined", "calling:kahfev5lc") : personItem.p.failed === "addingFailed" ? qsTr("Adding failed") : qsTr("No response", "calling:k2s2pwbo7")
                    font.family: root.th.font; font.pixelSize: 12
                    color: root.th.textSecondary
                }
                Rectangle {
                    id: retryButton
                    width: 32; height: 32; radius: 4
                    color: retryHover.hovered ? root.th.hover : "transparent"
                    FluentIcon { anchors.centerIn: parent; name: "arrow-clockwise-20"; size: 20; color: root.th.onFill(retryButton, root.th.textStrong) }
                    HoverHandler { id: retryHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.invite(personItem.p.id || "", personItem.p.name || "") }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Retry", "calling:kacnl7fw9")
                    Accessible.onPressAction: root.invite(personItem.p.id || "", personItem.p.name || "")
                }
            }
            // Someone invited and still being rung: Teams' "Calling..."
            // where the mic would be, no menu, and an inline Cancel
            // (CancelNudge) while the row is hovered (TASK-0623).
            Text {
                visible: !!personItem.p.calling && !cancelRing.visible
                anchors.right: parent.right; anchors.rightMargin: 22
                anchors.verticalCenter: parent.verticalCenter
                text: qsTr("Calling...")
                font.family: root.th.font; font.pixelSize: 12
                color: root.th.textSecondary
            }
            Rectangle {
                id: cancelRing
                visible: !!personItem.p.calling && (rowHover.hovered || cancelRing.activeFocus)
                anchors.right: parent.right; anchors.rightMargin: 22
                anchors.verticalCenter: parent.verticalCenter
                height: 24; radius: 4
                width: cancelText.implicitWidth + 16
                color: cancelHover.hovered ? root.th.menuHover : root.th.surface
                border.color: root.th.stroke; border.width: 0.67
                Text {
                    id: cancelText
                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    text: qsTr("Cancel")
                    font.family: root.th.font; font.pixelSize: 12
                    color: root.th.onFill(cancelRing, root.th.text)
                }
                HoverHandler { id: cancelHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.participantAction("cancelInvite", personItem.p.id || "", personItem.p.name || "", "") }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Cancel")
                Accessible.onPressAction: root.participantAction("cancelInvite", personItem.p.id || "", personItem.p.name || "", "")
            }
            FluentIcon {
                visible: !personItem.p.chatOnly && !personItem.p.calling && !personItem.p.failed && !(moreButton.visible)
                x: parent.width - 40; anchors.verticalCenter: parent.verticalCenter
                name: parent.audioRestricted && personItem.p.mutedNow ? "mic-prohibited-20" : personItem.p.mutedNow ? "mic-off-20" : "roster-mic-20"; size: 20
                color: root.th.text
                Accessible.role: Accessible.Graphic
                Accessible.name: parent.audioRestricted && personItem.p.mutedNow ? qsTr("Cannot unmute") : personItem.p.mutedNow ? qsTr("Muted", "calling:k2e8rkx1e") : qsTr("Unmuted", "calling:k8xcnn501")
            }
            // Hovering someone else: Teams' ··· (24 x 23.33) in the mic's
            // place opens their menu.
            Rectangle {
                id: moreButton
                visible: !personItem.p.chatOnly && !personItem.p.calling && !personItem.p.failed && root.meeting && (rowHover.hovered || participantMenu.forId === (personItem.p.id || ""))
                x: parent.width - 42; anchors.verticalCenter: parent.verticalCenter
                width: 24; height: 23.33; radius: 4
                color: rowMoreHover.hovered ? root.th.hover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: root.th.onFill(moreButton, participantMenu.forId === (personItem.p.id || "") ? root.th.brand : root.th.textStrong) }
                HoverHandler { id: rowMoreHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: participantMenu.openFor(moreButton, personItem.p) }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("More options")
            }
            // Someone not in the call (invited, in the chat, suggested):
            // Teams' "Request to join" rings them in (its Nudge action;
            // not for attendees or in a breakout room).
            Rectangle {
                id: requestJoin
                visible: !!personItem.p.chatOnly && root.canRequestJoin && (rowHover.hovered || requestJoin.activeFocus)
                anchors.right: parent.right; anchors.rightMargin: 22
                anchors.verticalCenter: parent.verticalCenter
                height: 24; radius: 4
                width: requestText.implicitWidth + 16
                color: requestHover.hovered ? root.th.menuHover : root.th.surface
                border.color: root.th.stroke; border.width: 0.67
                Text {
                    id: requestText
                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    text: qsTr("Request to join", "calling:k5qpguido")
                    font.family: root.th.font; font.pixelSize: 12
                    color: root.th.onFill(requestJoin, root.th.text)
                }
                HoverHandler { id: requestHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.invite(personItem.p.id || "", personItem.p.name || "") }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Request to join", "calling:k5qpguido")
                Accessible.onPressAction: root.invite(personItem.p.id || "", personItem.p.name || "")
            }
            Accessible.role: Accessible.ListItem
            Accessible.name: (personItem.p.name || "") + (personItem.p.line ? ", " + personItem.p.line : "") + (personItem.p.hand ? ", " + qsTr("hand raised") : "") + (personItem.p.mutedNow ? ", " + qsTr("muted") : "")
        }
    }

    // "See more" (Teams' SeeMoreParticipants, a plain 14 px text item at
    // the end of a section of more than 20): opens the section's drill-in.
    Component {
        id: seeMoreRow
        Rectangle {
            id: seeMoreItem
            property var entry: ({})
            height: 36
            color: seeHover.hovered ? root.th.menuHover : "transparent"
            Text {
                x: 21.7 + 17 * ((seeMoreItem.entry.level || 1) - 1); anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.PlainText
                text: qsTr("See more", "calling:k3lp0tjps")
                font.family: root.th.font; font.pixelSize: 14
                color: root.th.text
            }
            HoverHandler { id: seeHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.drill = seeMoreItem.entry.key }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("See more", "calling:k3lp0tjps")
            Accessible.onPressAction: root.drill = seeMoreItem.entry.key
        }
    }

    // A participant's ··· menu (measured on winpc): 187.21 wide, padding
    // 4 inside a 0.67 edge, radius 4, flush under the ··· and right-aligned
    // to it; 177.88 x 32 items 2 apart, the 20 px glyph at 6 and the label
    // (14 px #424242) at 30; a separator before Remove; Report last (Report
    // this person); Mute is disabled (#BDBDBD) for someone already muted.
    Popup {
        id: participantMenu
        property var who: ({})
        property string forId: ""
        width: 187.21; padding: 4.67
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        onClosed: forId = ""
        function openFor(button, person) {
            who = person; forId = person.id || ""
            const pt = button.mapToItem(root, button.width - width, button.height)
            x = pt.x; y = pt.y
            open()
        }
        // Right-click (testpc2, 2026-12-09): the menu ends at the pointer,
        // just under it.
        function openAt(item, px, py, person) {
            who = person; forId = person.id || ""
            const pt = item.mapToItem(root, px, py)
            x = pt.x - width; y = pt.y + 6
            open()
        }
        readonly property var items: {
            const w = who
            const out = []
            // Yourself (Teams' Cg for myself): Pin for me, Hide me, your
            // place in the gallery (TASK-0623).
            if (w.you) {
                const pinned = root.pinnedIds.indexOf(root.selfKey) >= 0
                out.push(pinned ? { k: "unpin", t: qsTr("Unpin for me"), icon: "pin-off-20" }
                         : { k: "pin", t: qsTr("Pin for me"), icon: "pin-20", off: root.pinningFull, tip: root.pinningFull ? qsTr("You reached the maximum number of pins") : "" })
                if (!root.meHidden) out.push({ k: "hideMe", t: qsTr("Hide me"), icon: "eye-off-20" })
                out.push({ k: "meInGallery", t: root.meInGallery ? qsTr("Remove me from gallery") : qsTr("Include me in gallery"), icon: "grid-20" })
                // (Teams offers it to anyone but an attendee, yourself too.)
                if (root.canLowerHands && !root.managed)
                    out.push(w.spotlight ? { k: "unspotlight", t: qsTr("Exit spotlight"), icon: "spotlight-20" } : { k: "spotlight", t: qsTr("Spotlight for everyone"), icon: "spotlight-20" })
                // Edit display name (Teams' RenameMyself: ECS
                // enableRosterRenameAction, on, and the meeting's
                // enableParticipantRenaming).
                if (root.canRename) out.push({ k: "rename", t: qsTr("Edit display name", "calling:k7970m3w7"), icon: "rename-20" })
                return out
            }
            if (root.canManage) out.push({ k: "mute", t: qsTr("Mute participant"), icon: "mic-off-20", off: !!w.mutedNow })
            // An attendee's own mic and camera (Teams' getRestrictiveMenuItems,
            // after Mute participant).
            for (const k of RosterSections.restrictionOptions(w, root.canLowerHands, root.attendeeRestrictions, root.presenterLimited))
                out.push(({
                    restrictAudio: { k: k, t: qsTr("Disable mic"), icon: "mic-prohibited-20" },
                    unrestrictAudio: { k: k, t: qsTr("Allow mic"), icon: "mic-20" },
                    restrictVideo: { k: k, t: qsTr("Disable camera"), icon: "video-prohibited-20" },
                    unrestrictVideo: { k: k, t: qsTr("Allow camera"), icon: "video-20" },
                })[k])
            // Lower hand: someone else's raised hand, for anyone who isn't
            // an attendee (Teams' DismissParticipantHand capability).
            if (w.hand && w.handState && root.canLowerHands && !root.presenterLimited) out.push({ k: "lowerHand", t: qsTr("Lower hand", "calling:kc336cl5p"), icon: "hand-right-off-20" })
            out.push(root.pinnedIds.indexOf(w.id) >= 0 ? { k: "unpin", t: qsTr("Unpin for me"), icon: "pin-off-20" }
                     : { k: "pin", t: qsTr("Pin for me"), icon: "pin-20", off: root.pinningFull, tip: root.pinningFull ? qsTr("You reached the maximum number of pins") : "" })
            if (root.canManage) {
                // Manage what attendees see: Teams' spotlight becomes "Bring on
                // screen" / "Take off screen" (calling:bring_on_stage_label).
                if (root.managed)
                    out.push(w.spotlight ? { k: "unspotlight", t: qsTr("Take off screen"), icon: "spotlight-20" } : { k: "spotlight", t: qsTr("Bring on screen"), icon: "spotlight-20" })
                else
                    out.push(w.spotlight ? { k: "unspotlight", t: qsTr("Stop spotlighting"), icon: "spotlight-20" } : { k: "spotlight", t: qsTr("Spotlight for everyone"), icon: "spotlight-20" })
                // A Teams Room: its remote (Teams' controlRoomSystemItem).
                if (w.room && root.roomRemote) out.push({ k: "controlRoom", t: qsTr("Control Room System"), icon: "device-meeting-room-remote-20" })
                if ((w.role || "").toLowerCase() !== "organizer")
                    out.push((w.role || "").toLowerCase() === "attendee"
                        ? { k: "presenter", t: qsTr("Make a presenter"), icon: "presenter-off-20" }
                        : { k: "attendee", t: qsTr("Make an attendee"), icon: "presenter-off-20" })
                out.push({ sep: true })
                out.push({ k: "remove", t: qsTr("Remove from meeting"), icon: "person-remove-20" })
            } else {
                if (w.room && root.roomRemote) out.push({ k: "controlRoom", t: qsTr("Control Room System"), icon: "device-meeting-room-remote-20" })
                if (root.canReport) out.push({ sep: true })
            }
            // Report this person (a security report, as Teams files it).
            if (root.canReport) out.push({ k: "report", t: qsTr("Report"), icon: "shield-error-20" })
            return out
        }
        contentItem: Column {
            spacing: 2
            Repeater {
                model: participantMenu.items
                Item {
                    id: mi
                    required property var modelData
                    readonly property bool sep: !!modelData.sep
                    readonly property bool off: !!modelData.off
                    width: 177.88; height: sep ? 8.67 : 32
                    Rectangle { visible: mi.sep; y: 4; width: parent.width; height: root.th.tableBorder; color: root.th.divider }
                    Rectangle {
                        id: hcFill3
                        visible: !mi.sep
                        anchors.fill: parent; radius: 4
                        color: pmHover.hovered && !mi.off ? root.th.menuHover : "transparent"
                        FluentIcon { x: 6; anchors.verticalCenter: parent.verticalCenter; name: mi.modelData.icon || ""; size: 20; color: root.th.onFill(hcFill3, mi.off ? root.th.disabled : root.th.textStrong) }
                        Text {
                            x: 30; anchors.verticalCenter: parent.verticalCenter
                            textFormat: Text.PlainText
                            text: mi.modelData.t || ""
                            font.family: root.th.font; font.pixelSize: 14
                            color: root.th.onFill(hcFill3, mi.off ? root.th.disabled : pmHover.hovered ? root.th.text : root.th.textStrong)
                        }
                        HoverHandler { id: pmHover; cursorShape: mi.off ? Qt.ArrowCursor : Qt.PointingHandCursor }
                        // Teams' title on a disabled item (why it is).
                        ToolTip.visible: pmHover.hovered && !!mi.modelData.tip
                        ToolTip.text: mi.modelData.tip || ""
                        TapHandler {
                            enabled: !mi.sep && !mi.off
                            onTapped: {
                                const w = participantMenu.who
                                participantMenu.close()
                                const k = mi.modelData.k
                                if (k === "rename") { renameDialog.show(w.name || ""); return }
                                root.participantAction(k, w.you ? "me" : (w.id || ""), w.name || "", k === "lowerHand" ? (w.handState || "") : (w.spotlight || ""))
                            }
                        }
                        Accessible.role: Accessible.MenuItem
                        Accessible.name: mi.modelData.t || ""
                    }
                }
            }
        }
    }

    // The More actions popover (roster-header-more-menu-popover), below
    // the button and flush with its right edge: padding 8 x 4 inside a
    // 0.67 edge, radius 4; items 32 tall, 2 apart, as wide as the longest
    // label + 40 (icon 20 at 6, label at 32, 6 after it).
    Popup {
        id: moreMenu
        topPadding: 8.67; bottomPadding: 8.67; leftPadding: 4.67; rightPadding: 4.67
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        // The button's bottom-right corner; the menu's right edge follows
        // it as the menu's width settles.
        property point corner: Qt.point(0, 0)
        x: corner.x - width; y: corner.y
        function openUnder(button) {
            corner = button.mapToItem(root, button.width, button.height)
            open()
        }
        // Measured without writing to anything the binding reads (a
        // TextMetrics' text would loop the binding).
        FontMetrics { id: moreMetrics; font.family: root.th.font; font.pixelSize: 14 }
        readonly property real itemWidth: {
            let w = 0
            for (const it of root.moreItems) w = Math.max(w, moreMetrics.advanceWidth(it.t))
            return Math.ceil(w * 100) / 100 + 40
        }
        contentItem: Column {
            spacing: 2
            Repeater {
                model: root.moreItems
                Rectangle {
                    id: mm
                    required property var modelData
                    width: moreMenu.itemWidth; height: 32; radius: 4
                    color: mmHover.hovered ? root.th.menuHover : "transparent"
                    FluentIcon { x: 6; y: 6; size: 20; name: mm.modelData.icon; color: root.th.onFill(mm, mmHover.hovered ? root.th.text : root.th.textStrong) }
                    Text {
                        x: 32; anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.PlainText
                        text: mm.modelData.t
                        font.family: root.th.font; font.pixelSize: 14
                        color: root.th.onFill(mm, mmHover.hovered ? root.th.text : root.th.textStrong)
                    }
                    HoverHandler { id: mmHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { moreMenu.close(); root.moreAction(mm.modelData.k) } }
                    Accessible.role: Accessible.MenuItem
                    Accessible.name: mm.modelData.t
                }
            }
        }
    }

    // Teams' lobby row buttons: 24 px, white, 0.67 #D1D1D1 edge, radius 4.
    component LobbyButton: Rectangle {
        id: lb
        /// The window's theme, typed: read it as lb.th.<token> (TASK-0666).
        readonly property Theme th: theme
        property string icon
        property color tint
        property string label
        signal clicked()
        width: 24; height: 24; radius: 4
        color: lbHover.hovered ? lb.th.menuHover : lb.th.surface
        border.color: lb.th.stroke; border.width: 0.67
        FluentIcon { anchors.centerIn: parent; name: lb.icon; size: 20; color: lb.th.onFill(lb, lb.tint) }
        HoverHandler { id: lbHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: lb.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: lb.label
    }

    // Test hooks.
    RenameMyselfDialog {
        id: renameDialog
        th: root.th
        core: root.core
        onConfirmed: name => root.participantAction("rename", "me", name, "")
    }
    function renameDialogForTest() { return renameDialog }
    function closeMenusForTest() { participantMenu.close(); moreMenu.close(); renameDialog.close() }
    function moreMenuForTest() { moreMenu.openUnder(headerMore) }
    function participantMenuForTest(person) { participantMenu.who = person; participantMenu.forId = person.id; participantMenu.x = root.width - 4 - participantMenu.width; participantMenu.y = 220; participantMenu.open() }
    function rowsForTest() { return JSON.stringify(rows) }
    function drillForTest(key) { drill = key }
    function stateForTest() { return JSON.stringify({ drill: drill, drillTitle: drillTitle, searchFocused: field.activeFocus }) }
}
