// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// The Meet app of Teams for personal use (TASK-0298), laid out as Teams'
// (measured on teams.live.com as OST Personal 1, 2026-11-28, at 1x):
// - a 400 px left pane titled "Meet" with Meeting links, Schedule a
//   meeting and Calls;
// - Meeting links: "Create a meeting link" (brand, 444 x 60) and "Join with
//   a meeting ID" side by side, then a card per link (its title, "Created
//   …", ··· with Edit meeting name, Join and Share link) and the card
//   "Quickly create, save, and share links with anyone." with "Learn more
//   about meeting links";
// - Create a meeting link asks "Give your meeting a title" ("Meeting with
//   <you>") and "Create and copy link" ("Link copied to clipboard").
// The links are your Meet now chats (api::calendar::meeting_links).
// - Calls: "Recent calls" (16/700), a card per 1:1 call (920 x 66, radius
//   12, a #E0E0E0 border, 8 apart): the person's picture (40), their name
//   (16/600), the call's direction glyph (16) and duration ("0m 14s"), or
//   "Missed call" in #BC2F32 with its glyph; the time today, else the date
//   (14, #424242); Call (52 x 32, radius 8, #F5F5F5, 14/600) and More
//   options (Chat, Block user, Remove from view). Group calls and meetings
//   aren't listed (Teams free's callHistorySettings showGroupCalls false,
//   uiItemLimit 100). Measured on teams.live.com 2026-11-29.
Item {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// Your meeting chats (ids) from the chat list: where the links are.
    property var meetingChats: []
    property string myName: ""
    property string page: "links"
    property var links: []
    property bool loading: false
    signal calendarAction(string op, string args)
    signal joinLink(string url, string title)
    signal joinWithId(string meetingId, string passcode)
    signal scheduleMeeting()
    /// Recent calls (callBackend.callsJson's rows).
    property var calls: []
    signal loadCalls()
    /// A recent call's Call and Chat (the person's 1:1 chat).
    signal callPerson(string mri, string name)
    signal chatWith(string mri, string name)
    signal blockPerson(string mri)
    signal removeCall(string messageId)
    signal toast(string text)

    function reload() {
        loading = true
        calendarAction("meetingLinks", JSON.stringify({ threads: meetingChats }))
    }
    // (Calls too when it's the page shown: a call made from it since.)
    onVisibleChanged: if (visible) { reload(); if (page === "calls") loadCalls() }
    // A new meeting chat (a link made here or elsewhere) comes with the
    // chat list: read the links again once it settles.
    onMeetingChatsChanged: if (visible) chatsSettled.restart()
    Timer { id: chatsSettled; interval: 800; onTriggered: root.reload() }
    /// Calendar actions' answers (Main forwards "meetingLinks" and
    /// "meetLink" here).
    function actionDone(op, result, error) {
        let r = {}
        try { r = JSON.parse(result || "{}") } catch (e) {}
        if (op === "meetingLinks") { loading = false; if (!error) links = r.links || [] }
        else if (op === "meetLink") {
            if (error || !r.joinUrl) { toast(qsTr("Couldn't create a meeting link. Try again.")); return }
            copy(r.joinUrl)
            toast(qsTr("Link copied to clipboard"))
            reloadTimer.restart()
        }
    }
    // The new chat shows in the chat list a moment later.
    Timer { id: reloadTimer; interval: 2500; onTriggered: root.reload() }
    function copy(text) { clip.text = text; clip.selectAll(); clip.copy(); lastCopied = text }
    /// What Share link or Create and copy link copied last (for the harness).
    property string lastCopied: ""
    /// A link card's Join and Share link, as its buttons do.
    function joinCard(i) { const l = links[i]; if (l) joinLink(l.join_url, l.title) }
    function shareCard(i) { const l = links[i]; if (l) { copy(l.join_url); toast(qsTr("Link copied to clipboard")) } }
    TextEdit { id: clip; visible: false }
    function created(iso) {
        const t = new Date(iso)
        if (isNaN(t.getTime())) return ""
        const mins = Math.round((Date.now() - t.getTime()) / 60000)
        if (mins < 1) return qsTr("Created just now")
        if (mins < 60) return mins === 1 ? qsTr("Created 1 minute ago") : qsTr("Created %1 minutes ago").arg(mins)
        const hours = Math.round(mins / 60)
        if (mins < 24 * 60) return hours === 1 ? qsTr("Created 1 hour ago") : qsTr("Created %1 hours ago").arg(hours)
        return qsTr("Created %1").arg(t.toLocaleDateString(Qt.locale(), Locale.ShortFormat))
    }

    Rectangle { anchors.fill: parent; color: root.th.chrome }

    // Left pane.
    Item {
        id: side
        width: 400; height: parent.height
        Text {
            x: 20; y: 18; text: qsTr("Meet")
            font.family: root.th.font; font.pixelSize: 20; font.weight: Font.Bold; color: root.th.text
            Accessible.role: Accessible.Heading
        }
        Column {
            x: 20; y: 69; width: parent.width - 40; spacing: 0
            Repeater {
                model: [
                    { key: "links", icon: "link-20", label: qsTr("Meeting links") },
                    { key: "schedule", icon: "calendar-ltr-20", label: qsTr("Schedule a meeting") },
                    { key: "calls", icon: "call-20", label: qsTr("Calls") }
                ]
                delegate: Rectangle {
                    id: navItem
                    required property var modelData
                    readonly property bool current: root.page === modelData.key
                    width: parent.width; height: 48; radius: 4
                    color: current ? root.th.surface : navHover.hovered ? root.th.rowHover : "transparent"
                    Row {
                        x: 18; anchors.verticalCenter: parent.verticalCenter; spacing: 12
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: navItem.modelData.icon; size: 20; color: navItem.current ? root.th.brand : root.th.text }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: navItem.modelData.label
                            font.family: root.th.font; font.pixelSize: 16; font.weight: navItem.current ? Font.Bold : Font.DemiBold; color: root.th.text
                        }
                    }
                    HoverHandler { id: navHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler {
                        onTapped: {
                            if (navItem.modelData.key === "schedule") root.scheduleMeeting()
                            else {
                                root.page = navItem.modelData.key
                                if (root.page === "calls") root.loadCalls()
                            }
                        }
                    }
                    Accessible.role: Accessible.PageTab
                    Accessible.name: modelData.label
                    Accessible.selected: current
                    Accessible.onPressAction: if (modelData.key !== "schedule") { root.page = modelData.key; if (root.page === "calls") root.loadCalls() }
                }
            }
        }
    }

    // Meeting links.
    Rectangle {
        visible: root.page === "links"
        anchors { left: side.right; top: parent.top; right: parent.right; bottom: parent.bottom; margins: 8; leftMargin: 20 }
        radius: 8; color: root.th.surface
        Flickable {
            anchors.fill: parent; anchors.margins: 32
            contentHeight: body.height; clip: true
            Item {
                id: body
                readonly property real colW: Math.min(444, (width - 32) / 2)
                width: parent.width; height: grid.y + grid.height + 32
                // Create a meeting link | Join with a meeting ID.
                Rectangle {
                    id: createButton
                    width: body.colW; height: 60; radius: 6
                    color: createHover.hovered ? root.th.brandHover : root.th.brandFill
                    Row {
                        anchors.centerIn: parent; spacing: 10
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "link-20"; size: 20; color: root.th.onFill(createButton, "white") }
                        Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Create a meeting link"); font.family: root.th.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: root.th.onFill(createButton, "white") }
                    }
                    HoverHandler { id: createHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { titleInput.text = qsTr("Meeting with %1").arg(root.myName); createPopup.open(); titleInput.forceActiveFocus(); titleInput.selectAll() } }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Create a meeting link")
                    Popup {
                        id: createPopup
                        // (No meeting's people: a new meeting; what is typed in it stays when a
                        // meeting's masking tightens. TASK-0642.)
                        property bool keepOnMasking: true
                        y: parent.height + 4; x: (parent.width - width) / 2
                        width: 316; padding: 16
                        background: Rectangle { radius: 4; color: root.th.menu; border.color: root.th.stroke }
                        contentItem: Column {
                            spacing: 12
                            Item {
                                width: 284; height: 20
                                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Give your meeting a title"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text }
                                FluentIcon {
                                    anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; name: "dismiss-20"; size: 16; color: root.th.text
                                    TapHandler { onTapped: createPopup.close() }
                                    Accessible.role: Accessible.Button; Accessible.name: qsTr("Close")
                                }
                            }
                            Rectangle {
                                width: 284; height: 32; radius: 4
                                color: root.th.inputFilled; border.color: titleInput.activeFocus ? root.th.brand : "transparent"
                                TextInput {
                                    id: titleInput
                                    x: 12; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter
                                    font.family: root.th.font; font.pixelSize: 14; color: root.th.text; clip: true; selectByMouse: true
                                    onAccepted: createGo.go()
                                    Accessible.role: Accessible.EditableText
                                    Accessible.name: qsTr("Give your meeting a title")
                                }
                            }
                            Rectangle {
                                id: createGo
                                function go() {
                                    root.calendarAction("meetLink", JSON.stringify({ subject: titleInput.text.trim() || qsTr("Meeting with %1").arg(root.myName), start: false }))
                                    createPopup.close()
                                }
                                width: 284; height: 32; radius: 4
                                color: goHover.hovered ? root.th.brandHover : root.th.brandFill
                                Text { anchors.centerIn: parent; text: qsTr("Create and copy link"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(createGo, "white") }
                                HoverHandler { id: goHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: createGo.go() }
                                Accessible.role: Accessible.Button
                                Accessible.name: qsTr("Create and copy link")
                            }
                        }
                    }
                }
                Rectangle {
                    id: joinButton
                    x: body.colW + 32; width: body.colW; height: 60; radius: 6
                    color: joinHover.hovered ? root.th.rowHover : root.th.surface; border.color: root.th.stroke
                    Row {
                        anchors.centerIn: parent; spacing: 10
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "number-symbol-square-20"; size: 20; color: root.th.brand }
                        Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Join with a meeting ID"); font.family: root.th.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: root.th.text }
                    }
                    HoverHandler { id: joinHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { idInput.text = ""; passInput.text = ""; joinPopup.open(); idInput.forceActiveFocus() } }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Join with a meeting ID")
                }
                // The links, then Teams' explainer card.
                Flow {
                    id: grid
                    y: 94; width: body.colW * 2 + 32; spacing: 24
                    Repeater {
                        model: root.links
                        delegate: Rectangle {
                            id: card
                            required property var modelData
                            width: body.colW; height: 190; radius: 8
                            color: root.th.surface; border.color: root.th.stroke
                            Rectangle {
                                x: 20; y: 20; width: 40; height: 40; radius: 20; color: root.th.pick("#FFF4CE", "#4A3D00", "#000000")
                                FluentIcon { anchors.centerIn: parent; name: "lightbulb-20"; size: 20; color: root.th.pick("#C19C00", "#FCE100", "#FFFFFF") }
                            }
                            Text {
                                x: 20; y: 74; width: parent.width - 40; elide: Text.ElideRight
                                textFormat: Text.PlainText
                                text: card.modelData.title; font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold; color: root.th.text
                            }
                            Text {
                                x: 20; y: 100; textFormat: Text.PlainText; text: root.created(card.modelData.created)
                                font.family: root.th.font; font.pixelSize: 14; color: root.th.text
                            }
                            Row {
                                x: 20; y: 138; spacing: 16
                                Repeater {
                                    model: [qsTr("Join"), qsTr("Share link")]
                                    delegate: Rectangle {
                                        id: cardButton
                                        required property string modelData
                                        required property int index
                                        width: (card.width - 56) / 2; height: 32; radius: 4
                                        color: cbHover.hovered ? root.th.rowHover : root.th.chrome
                                        Text { anchors.centerIn: parent; textFormat: Text.PlainText; text: cardButton.modelData; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text }
                                        HoverHandler { id: cbHover; cursorShape: Qt.PointingHandCursor }
                                        TapHandler {
                                            onTapped: {
                                                if (cardButton.index === 0) root.joinLink(card.modelData.join_url, card.modelData.title)
                                                else { root.copy(card.modelData.join_url); root.toast(qsTr("Link copied to clipboard")) }
                                            }
                                        }
                                        Accessible.role: Accessible.Button
                                        Accessible.name: modelData + " " + card.modelData.title
                                    }
                                }
                            }
                        }
                    }
                    Rectangle {
                        width: body.colW; height: 190; radius: 8
                        color: root.th.surface; border.color: root.th.stroke
                        FluentIcon { x: 20; y: 24; name: "link-20"; size: 32; color: root.th.brand }
                        Text {
                            x: 20; y: 74; width: parent.width - 40; wrapMode: Text.Wrap
                            text: qsTr("Quickly create, save, and share links with anyone.")
                            font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold; color: root.th.text
                        }
                        Text {
                            x: 20; y: 138; text: qsTr("Learn more about meeting links")
                            font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.brand
                            TapHandler { onTapped: Backends.core.openExternal("https://support.microsoft.com/teams/personal/meetings-calls/create-a-meeting-in-microsoft-teams-personal") }
                            HoverHandler { cursorShape: Qt.PointingHandCursor }
                            Accessible.role: Accessible.Link
                            Accessible.name: text
                        }
                    }
                }
            }
        }
    }

    // Calls: Teams free's Recent calls (1:1 calls, newest first).
    readonly property var recentCalls: (calls || []).filter(c => !c.is_group && c.call_type !== "multiParty" && c.peer_mri).slice(0, 100)
    function isMissed(c) { return c.direction === "incoming" && String(c.state).toLowerCase() === "missed" }
    /// "0m 14s", "2m 3s", "1h 2m" (whole seconds, cut off).
    function callLength(c) {
        const s = Math.floor((c.duration_ms || 0) / 1000)
        if (s >= 3600) return qsTr("%1h %2m").arg(Math.floor(s / 3600)).arg(Math.floor(s % 3600 / 60))
        return qsTr("%1m %2s").arg(Math.floor(s / 60)).arg(s % 60)
    }
    function callWhen(c) {
        const d = new Date(c.start_time)
        if (isNaN(d.getTime())) return ""
        return d.toDateString() === new Date().toDateString() ? root.th.time(d) : root.th.fmtDate(d, "M/d")
    }
    Rectangle {
        visible: root.page === "calls"
        anchors { left: side.right; top: parent.top; right: parent.right; bottom: parent.bottom; margins: 8; leftMargin: 20 }
        radius: 8; color: root.th.surface
        Flickable {
            anchors.fill: parent; anchors.leftMargin: 42; anchors.rightMargin: 42; anchors.topMargin: 25
            contentHeight: callsCol.height + 32; clip: true
            Column {
                id: callsCol
                width: parent.width; spacing: 8
                Text {
                    height: 22 + 30; verticalAlignment: Text.AlignTop
                    text: qsTr("Recent calls")
                    font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold; color: root.th.text
                    Accessible.role: Accessible.Heading; Accessible.name: text
                }
                Repeater {
                    model: root.recentCalls
                    delegate: Rectangle {
                        id: callRow
                        required property var modelData
                        readonly property bool missed: root.isMissed(modelData)
                        width: callsCol.width; height: 66; radius: 12
                        color: root.th.surface; border.color: root.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF"); border.width: 1
                        Avatar { x: 20; anchors.verticalCenter: parent.verticalCenter; size: 40; name: callRow.modelData.peer_name || "?"; photoId: callRow.modelData.peer_mri }
                        Column {
                            x: 76; anchors.verticalCenter: parent.verticalCenter
                            width: whenText.x - x - 12
                            Text {
                                width: parent.width; elide: Text.ElideRight
                                textFormat: Text.PlainText
                                text: callRow.modelData.peer_name || qsTr("Unknown user")
                                font.family: root.th.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: root.th.text
                            }
                            Row {
                                spacing: 8; height: 20
                                FluentIcon {
                                    anchors.verticalCenter: parent.verticalCenter; size: 16
                                    name: callRow.missed ? "call-missed-16" : callRow.modelData.direction === "outgoing" ? "arrow-up-right-16" : "arrow-down-left-16"
                                    color: callRow.missed ? root.th.pick("#BC2F32", "#E37D80", "#FFFFFF") : root.th.text
                                    Accessible.name: callRow.missed ? qsTr("Missed call") : callRow.modelData.direction === "outgoing" ? qsTr("Outgoing call") : qsTr("Incoming call")
                                }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    textFormat: Text.PlainText
                                    text: callRow.missed ? qsTr("Missed call") : root.callLength(callRow.modelData)
                                    font.family: root.th.font; font.pixelSize: 14
                                    color: callRow.missed ? root.th.pick("#BC2F32", "#E37D80", "#FFFFFF") : root.th.textStrong
                                }
                            }
                        }
                        Text {
                            id: whenText
                            anchors.right: callButton.left; anchors.rightMargin: 16; anchors.verticalCenter: parent.verticalCenter
                            textFormat: Text.PlainText
                            text: root.callWhen(callRow.modelData)
                            font.family: root.th.font; font.pixelSize: 14; color: root.th.textStrong
                        }
                        Rectangle {
                            id: callButton
                            anchors.right: rowMore.left; anchors.rightMargin: 16; anchors.verticalCenter: parent.verticalCenter
                            width: Math.max(52, callLabel.implicitWidth + 24); height: 32; radius: 8
                            color: callHover.hovered ? root.th.rowHover : root.th.pick("#F5F5F5", "#292929", "#000000")
                            Text { id: callLabel; anchors.centerIn: parent; text: qsTr("Call"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text }
                            HoverHandler { id: callHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: root.callPerson(callRow.modelData.peer_mri, callRow.modelData.peer_name || "") }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Call") + " " + (callRow.modelData.peer_name || "")
                            Accessible.onPressAction: root.callPerson(callRow.modelData.peer_mri, callRow.modelData.peer_name || "")
                        }
                        Rectangle {
                            id: rowMore
                            anchors.right: parent.right; anchors.rightMargin: 20; anchors.verticalCenter: parent.verticalCenter
                            width: 32; height: 32; radius: 4
                            color: moreHover.hovered ? root.th.rowHover : "transparent"
                            FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: root.th.textStrong }
                            HoverHandler { id: moreHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: rowMenu.open() }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("More options")
                            Accessible.onPressAction: rowMenu.open()
                            MenuPopup {
                                id: rowMenu
                                y: parent.height + 4; x: parent.width - width
                                minRowWidth: 137
                                items: [{ label: qsTr("Chat") }, { label: qsTr("Block user") }, { label: qsTr("Remove from view") }]
                                onPicked: i => {
                                    const c = callRow.modelData
                                    if (i === 0) root.chatWith(c.peer_mri, c.peer_name || "")
                                    else if (i === 1) { blockAsk.mri = c.peer_mri; blockAsk.open() }
                                    else root.removeCall(c.message_id)
                                }
                            }
                        }
                        Accessible.role: Accessible.ListItem
                        Accessible.name: (missed ? qsTr("Recent call item: missed call from %1").arg(modelData.peer_name || "")
                                          : modelData.direction === "outgoing" ? qsTr("Recent call item: outgoing call to %1, %2").arg(modelData.peer_name || "").arg(root.callLength(modelData))
                                          : qsTr("Recent call item: incoming call from %1, %2").arg(modelData.peer_name || "").arg(root.callLength(modelData)))
                                         + " " + root.callWhen(modelData)
                    }
                }
            }
        }
    }
    // Teams free's "Block this person?" (as the profile card's).
    ConfirmDialog {
        id: blockAsk
        property string mri: ""
        dialogWidth: 600
        title: qsTr("Block this person?")
        body: qsTr("When you block someone, they can't see your status and you won't receive any Teams communications from them. They'll still be able to see your messages in group chats.") + "\n\n" + qsTr("To delete this person, go to Settings > People > Blocked users.")
        confirmText: qsTr("Block")
        onConfirmed: if (mri) root.blockPerson(mri)
    }

    // Join with a meeting ID (Teams' dialog: Meeting ID, Meeting passcode,
    // Join meeting).
    Popup {
        id: joinPopup
        anchors.centerIn: Overlay.overlay
        modal: true; padding: 24; width: 480
        background: Rectangle { radius: 8; color: root.th.menu; border.color: root.th.hc("transparent", "#FFFFFF") }
        Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }
        readonly property bool ready: idInput.text.replace(/\s/g, "").length > 0
        contentItem: Column {
            spacing: 12
            Text { text: qsTr("Join a meeting with an ID"); font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: root.th.text }
            Repeater {
                model: [{ label: qsTr("Meeting ID"), hint: qsTr("Type a meeting ID") }, { label: qsTr("Meeting passcode"), hint: qsTr("Type a meeting passcode") }]
                delegate: Column {
                    id: fieldCol
                    required property var modelData
                    required property int index
                    spacing: 4
                    Text { textFormat: Text.PlainText; text: fieldCol.modelData.label; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                    Rectangle {
                        width: 432; height: 32; radius: 4; color: root.th.surface
                        border.color: (fieldCol.index === 0 ? idInput : passInput).activeFocus ? root.th.brand : root.th.stroke
                        data: [fieldCol.index === 0 ? idInput : passInput]
                    }
                }
            }
            Rectangle {
                id: joinGo
                anchors.right: parent.right
                width: 120; height: 32; radius: 4
                color: !joinPopup.ready ? root.th.pick("#F0F0F0", "#2E2E2E", "#000000") : jgHover.hovered ? root.th.brandHover : root.th.brandFill
                Text { anchors.centerIn: parent; text: qsTr("Join meeting"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: joinPopup.ready ? root.th.onFill(joinGo, "white") : root.th.disabled }
                HoverHandler { id: jgHover; cursorShape: joinPopup.ready ? Qt.PointingHandCursor : Qt.ArrowCursor }
                TapHandler { enabled: joinPopup.ready; onTapped: { root.joinWithId(idInput.text.replace(/\s/g, ""), passInput.text.trim()); joinPopup.close() } }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Join meeting")
            }
        }
    }
    TextInput {
        id: idInput
        x: 12; width: 408; y: 7
        font.family: root.th.font; font.pixelSize: 14; color: root.th.text; clip: true; selectByMouse: true
        Accessible.role: Accessible.EditableText; Accessible.name: qsTr("Meeting ID")
    }
    TextInput {
        id: passInput
        x: 12; width: 408; y: 7
        font.family: root.th.font; font.pixelSize: 14; color: root.th.text; clip: true; selectByMouse: true
        Accessible.role: Accessible.EditableText; Accessible.name: qsTr("Meeting passcode")
    }
}
