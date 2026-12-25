// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic
import "profile_card.mjs" as ProfileCardJs

// Teams' compact profile card, opened by hovering a person's picture or
// name (measured on winpc 2026-11-12 with OST Test 2's card in a chat
// header): 340 wide, at most 446 tall (it scrolls), white, its left at the
// hovered item's and its top 8 under it.
// - the 72 px picture with presence at 24, 29; the name (14/700) at
//   116, 52.5;
// - 44 x 32 actions every 52 from 24, 106: Start a chat, Navigate to the
//   org chart, Start a video call, Start an audio call;
// - "Send a quick message" (255.3 x 32, #F3F2F1) at 13.7, 163.3 with Send
//   (44 x 32) at 273.7;
// - the availability box (AvailabilityBox, 304.7 wide at 13, 206.7;
//   remeasured 2026-11-30): "Last seen 9 m ago • Free at 8:00 AM" (12/600)
//   over "Work hours: 8:00 AM - 5:00 PM", a rule, then "12:08 AM - Same
//   time zone as you" with a clock (86.3 tall; 38 with the status alone);
// - "Profile ›" (12/700) 16 under the box (25, 309 then); the email row 30
//   under that (32 tall at 1: a 16 px mail glyph at 25, the address 12 px
//   brand at 57, Copy at 290.7); "Show more" (12 px brand) 36 under that.
// Profile ›, Show more and the org chart open the full card (ProfileCard)
// on their tab. It opens about 640 ms after the pointer reaches the
// picture or name and closes 500 ms after it leaves both (Fluent's
// mouseLeaveDelay), as Teams' does.
// Not in OST yet: the LinkedIn button and tab.
Popup {
    id: root
    // (Closed when a meeting's masking tightens: it shows a person. TASK-0642.)
    property bool keepOnMasking: false
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    onAboutToShow: inside.active = true
    parent: Overlay.overlay
    modal: false; focus: false
    padding: 0
    width: 340
    height: Math.min(446, bodyHeight)
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
    background: FluentSurface { depth: 16; radius: 0; color: root.th.surface }

    /// The full card, which Profile ›, Show more and the org chart open.
    property var fullCard: null
    signal startChat(string mri, string name)
    signal startCall(string mri, string name, bool video)
    signal quickMessage(string mri, string name, string text)

    property string who: ""
    property Item pendingItem: null
    property string pendingWho: ""
    // Only the card loaded for `who` (profile_card.mjs, review H7a).
    readonly property var card: cardForTest && Mri.work(cardForTest.id) === who ? cardForTest : ProfileCardJs.cardFor(Backends.core.profileCardJson, who)
    /// Test harness: a made-up card shown instead of a loaded one (showCardForTest).
    property var cardForTest: null
    readonly property string mri: card.id ? Mri.work(card.id) : who
    // Their data once it has loaded for this person (the full card shares
    // it), else what the hovered item showed.
    readonly property bool loaded: !!card.id && Mri.work(card.id) === who
    readonly property var p: (loaded && card.presence) || (fallbackPresence ? { availability: fallbackPresence } : ({}))
    readonly property bool hovered: cardHovered
    /// The email row (test harness: the overlap scan hovers it, TASK-0877; set when the
    /// card's content is made).
    property Item emailRowForTest: null
    // What it shows, made while the pointer rests on a person (the card
    // opens 640 ms later) or when it first opens (TASK-0492), sets these.
    property real bodyHeight: 0
    property bool cardHovered: false
    property var quickRef: null
    /// The availability box's bottom: what's under it moves with its
    /// height (Profile › 16 under it, the email row 30 under that, Show
    /// more 36 under that, the org sections 64 under that).
    property real below: 0
    /// Their direct reports (Loki's org chart, else Graph's) and whether
    /// there's an org chart to show.
    readonly property var directs: loaded ? ((card.org && card.org.directs && card.org.directs.length ? card.org.directs : card.reports) || []).map(d => ({ name: d.name || d.displayName || "", mri: d.mri || (d.id ? Mri.work(d.id) : "") })) : []
    readonly property bool hasOrg: loaded && !!card.org && ((card.org.managers || []).length > 0 || (card.org.directs || []).length > 0)

    /// The pointer reached a person's picture or name.
    /// The hovered person's name, shown until the card's data loads.
    property string pendingName: ""
    property string fallbackName: ""
    property string pendingPresence: ""
    property string fallbackPresence: ""
    readonly property string displayName: loaded ? (card.displayName || fallbackName) : fallbackName
    function hoverEnter(id, item, name, presence) {
        if (!id || id.indexOf("8:orgid:") !== 0) return
        closeTimer.stop()
        if (opened && id === who) return
        inside.active = true
        pendingWho = id; pendingItem = item; pendingName = name || ""; pendingPresence = presence || ""
        openTimer.restart()
    }
    /// It left it.
    function hoverLeave() {
        openTimer.stop()
        if (opened && !cardHovered) closeTimer.restart()
    }
    /// Test harness (the overlap scan's hover-card fixture, TASK-0877; no account needed): shows
    /// `fixture`, a made-up card ({ id, displayName, mail, presence }), under `item` as showFor
    /// shows a person's, without loading anything.
    function showCardForTest(fixture, item) {
        cardForTest = fixture
        inside.active = true
        who = Mri.work(fixture.id); fallbackName = fixture.displayName || ""; fallbackPresence = ""
        if (quickRef) quickRef.text = ""
        const p = item.mapToItem(Overlay.overlay, 0, item.height)
        x = Math.max(8, Math.min(Overlay.overlay.width - width - 8, p.x))
        y = Math.max(8, Math.min(Overlay.overlay.height - 446 - 8, p.y + 8))
        open()
    }
    function showFor(id, item) {
        inside.active = true
        who = id; quickRef.text = ""; fallbackName = pendingName; fallbackPresence = pendingPresence
        Backends.core.loadProfileCard(id)
        const p = item.mapToItem(Overlay.overlay, 0, item.height)
        x = Math.max(8, Math.min(Overlay.overlay.width - width - 8, p.x))
        y = Math.max(8, Math.min(Overlay.overlay.height - 446 - 8, p.y + 8))
        open()
    }
    /// A meeting's masking changed (TASK-0642): what it copied from the
    /// hovered item (the name, the presence) and the photo it shows may be
    /// someone now hidden, which its masked card can't overwrite (an empty
    /// card falls back to them): it closes, and what it kept goes (Codex).
    function invalidate() {
        openTimer.stop()
        closeTimer.stop()
        root.fallbackName = ""
        root.fallbackPresence = ""
        root.pendingName = ""
        root.pendingPresence = ""
        root.pendingWho = ""
        root.pendingItem = null
        if (root.opened) root.close()
        root.who = ""
    }
    function full(tab) {
        close()
        if (!fullCard) return
        // (what the compact card shows goes with it: the full card's first
        // frame names them; TASK-0853)
        fullCard.show(who, { who: who, name: root.displayName, presence: root.p.availability || "" })
        fullCard.tab = tab
    }
    Timer { id: openTimer; interval: 640; onTriggered: if (root.pendingItem) root.showFor(root.pendingWho, root.pendingItem) }
    Timer { id: closeTimer; interval: 500; onTriggered: if (!root.cardHovered) root.close() }

    // The box's lines, worded as the full card words them (ProfileCard's
    // Teams logic) with the compact card's short units ("Last seen 2 h ago
    // • Free on 11/30"); only the status until their data loads.
    readonly property string availability: !fullCard ? "" : loaded ? fullCard.availabilityLine(p, card.schedule, false) : fullCard.presenceLine(p, false)
    readonly property string workHours: loaded && fullCard ? fullCard.workHoursOf(card.schedule) : ""
    readonly property string localTime: loaded && fullCard ? fullCard.localTimeOf(card.schedule) : ""

    // What it shows, made when it first opens (TASK-0492).
    contentItem: Loader {
        id: inside
        active: false
        sourceComponent: Component {
            Flickable {
                Binding { target: root; property: "bodyHeight"; value: body.implicitHeight }
                Binding { target: root; property: "cardHovered"; value: cardHover.hovered }
                Binding { target: root; property: "below"; value: availBox.y + availBox.height }
                Component.onCompleted: root.quickRef = quick
                clip: true
                contentHeight: body.implicitHeight
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                HoverHandler { id: cardHover; onHoveredChanged: if (hovered) closeTimer.stop(); else closeTimer.restart() }
                Item {
                    id: body
                    width: 340
                    implicitHeight: orgSection.visible ? orgSection.y + orgSection.height + 16 : root.below + 82 + 32 + 16
                    Avatar {
                        x: 24; y: 29; size: 72
                        name: root.displayName
                        photoId: root.who
                        presence: root.p.availability || ""
                    }
                    Text {
                        x: 116; y: 52.5; width: 340 - 116 - 16; height: 20; elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: root.displayName
                        font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Bold; color: root.th.text
                        Accessible.role: Accessible.Heading
                        Accessible.name: text
                    }
                    Row {
                        x: 24; y: 106; spacing: 8
                        Repeater {
                            model: [
                                { icon: "chat-20", label: qsTr("Start a chat with %1"), act: "chat" },
                                { icon: "org-20", label: qsTr("Navigate to %1's org chart"), act: "org" },
                                { icon: "video-20", label: qsTr("Start a video call with %1"), act: "video" },
                                { icon: "call-20", label: qsTr("Start an audio call with %1"), act: "call" },
                                // LinkedIn's logo, as the full card's: its people search.
                                { icon: "linkedin-logo", label: qsTr("Find LinkedIn profile for %1"), act: "linkedin" }
                            ]
                            Rectangle {
                                id: hcFill1
                                required property var modelData
                                width: 44; height: 32; radius: 4
                                color: hah.hovered ? root.th.menuHover : "transparent"
                                FluentIcon { anchors.centerIn: parent; name: hcFill1.modelData.icon; size: 16; color: root.th.onFill(hcFill1, hcFill1.modelData.act === "linkedin" ? root.th.hc("#1177B3", "#FFFF00") : hah.hovered ? root.th.brand : root.th.textStrong) }
                                HoverHandler { id: hah; cursorShape: Qt.PointingHandCursor }
                                TapHandler {
                                    onTapped: {
                                        const n = root.displayName
                                        if (hcFill1.modelData.act === "chat") { root.close(); root.startChat(root.mri, n) }
                                        else if (hcFill1.modelData.act === "org") root.full("organization")
                                        else if (hcFill1.modelData.act === "linkedin") Backends.core.openExternal("https://www.linkedin.com/search/results/people/?keywords=" + encodeURIComponent(n))
                                        else { root.close(); root.startCall(root.mri, n, hcFill1.modelData.act === "video") }
                                    }
                                }
                                ToolTip.visible: hah.hovered; ToolTip.delay: 500; ToolTip.text: modelData.label.arg(root.displayName)
                                Accessible.role: Accessible.Button
                                Accessible.name: modelData.label.arg(root.displayName)
                            }
                        }
                    }
                    Rectangle {
                        x: 13.7; y: 163.3; width: 255.3; height: 32; radius: 4
                        color: root.th.pick("#F3F2F1", "#3B3A39", "#000000")
                        TextInput {
                            id: quick
                            x: 10; width: parent.width - 20; anchors.verticalCenter: parent.verticalCenter
                            clip: true; font.family: root.th.font; font.pixelSize: 14; color: root.th.text
                            Text { visible: !quick.text; text: qsTr("Send a quick message"); font: quick.font; color: root.th.textSecondary }
                            Keys.onReturnPressed: send.go()
                            Accessible.role: Accessible.EditableText
                            Accessible.name: qsTr("Send a quick message")
                        }
                    }
                    Rectangle {
                        id: send
                        x: 273.7; y: 162.7; width: 44; height: 32; radius: 4
                        color: sh.hovered ? root.th.menuHover : "transparent"
                        function go() { if (!quick.text.trim()) return; const t = quick.text.trim(); root.close(); root.quickMessage(root.mri, root.displayName, t) }
                        FluentIcon { anchors.centerIn: parent; name: "send-20"; size: 16; color: root.th.onFill(send, quick.text.trim() ? root.th.brand : root.th.textStrong) }
                        HoverHandler { id: sh; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: send.go() }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Send")
                    }
                    AvailabilityBox {
                        id: availBox
                        x: 13; y: 206.7; width: 304.7
                        presence: root.p.availability || ""
                        line: root.availability
                        workHours: root.workHours
                        localTime: root.localTime
                    }
                    Row {
                        x: 25; y: root.below + 16; height: 22; spacing: 6
                        Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Profile"); font.family: root.th.font; font.pixelSize: 12; font.weight: Font.Bold; color: root.th.text }
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "chevron-right-12"; size: 12; color: root.th.text }
                        HoverHandler { cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.full("profile") }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Profile")
                    }
                    Rectangle {
                        id: hcFill2
                        Component.onCompleted: root.emailRowForTest = hcFill2
                        readonly property string mail: root.loaded ? (root.card.mail || "") : ""
                        visible: !!mail
                        x: 1; y: root.below + 46; width: 312.7; height: 32
                        color: mh.hovered ? root.th.menuHover : "transparent"
                        FluentIcon { x: 25; anchors.verticalCenter: parent.verticalCenter; name: "mail-20"; size: 16; color: root.th.onFill(hcFill2, root.th.textStrong) }
                        Text { x: 57; width: 290.7 - 57 - 8; anchors.verticalCenter: parent.verticalCenter; elide: Text.ElideRight; textFormat: Text.PlainText; text: parent.mail; font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(hcFill2, root.th.brand) }
                        HoverHandler { id: mh; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: Backends.core.openExternal("mailto:" + parent.mail) }
                        Rectangle {
                            id: hcFill3
                            x: 290.7 - 5; anchors.verticalCenter: parent.verticalCenter; width: 24; height: 24; radius: 4
                            color: ch.hovered ? root.th.menuHover : "transparent"
                            FluentIcon { anchors.centerIn: parent; name: "copy-16"; size: 14; color: root.th.onFill(hcFill3, root.th.textSecondary) }
                            HoverHandler { id: ch; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: Backends.core.copyText(hcFill2.mail) }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Copy email")
                        }
                        Accessible.role: Accessible.Link
                        Accessible.name: mail
                    }
                    Rectangle {
                        id: hcFill4
                        x: 9; y: root.below + 82; width: 92; height: 32; radius: 4
                        color: smh.hovered ? root.th.menuHover : "transparent"
                        Text { x: 16; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Show more"); font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(hcFill4, root.th.brand) }
                        HoverHandler { id: smh; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.full("profile") }
                        Accessible.role: Accessible.Link
                        Accessible.name: qsTr("Show more")
                    }
                    // Under Show more (measured on winpc 2026-11-20, OST Test 2's
                    // card): "Direct reports (n) ›" (12/16 bold) at 24, 392, their
                    // 40 px pictures from 24, 422 (one opens that person's card),
                    // then "Show organization" (12 px brand, 131 x 32) at 8, 466;
                    // the heading and the link open Organization.
                    Item {
                        id: orgSection
                        y: root.below + 146; width: parent.width
                        visible: root.directs.length > 0 || root.hasOrg
                        height: (root.directs.length > 0 ? 74 : 0) + 32
                        Row {
                            id: directsHead
                            visible: root.directs.length > 0
                            x: 24; height: 22; spacing: 2
                            Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: qsTr("Direct reports (%1)").arg(root.directs.length); font.family: root.th.font; font.pixelSize: 12; font.weight: Font.Bold; color: root.th.text }
                            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "chevron-right-12"; size: 12; color: root.th.text }
                            HoverHandler { cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: root.full("organization") }
                            Accessible.role: Accessible.Link
                            Accessible.name: qsTr("Direct reports (%1)").arg(root.directs.length)
                        }
                        Row {
                            visible: root.directs.length > 0
                            x: 24; y: 30; spacing: 8
                            Repeater {
                                model: root.directs.slice(0, 6)
                                Avatar {
                                    required property var modelData
                                    size: 40
                                    name: modelData.name || ""
                                    photoId: modelData.mri || ""
                                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: { const m = parent.modelData.mri; root.close(); if (root.fullCard && m) root.fullCard.show(m) } }
                                    Accessible.role: Accessible.Button
                                    Accessible.name: modelData.name || ""
                                }
                            }
                        }
                        Rectangle {
                            id: showOrg
                            x: 8; y: root.directs.length > 0 ? 74 : 0; width: 131; height: 32; radius: 4
                            color: soh.hovered ? root.th.menuHover : "transparent"
                            Text { x: 16; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Show organization"); font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(showOrg, root.th.brand) }
                            HoverHandler { id: soh; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: root.full("organization") }
                            Accessible.role: Accessible.Link
                            Accessible.name: qsTr("Show organization")
                        }
                    }
                }
            }
        }
    }
}
