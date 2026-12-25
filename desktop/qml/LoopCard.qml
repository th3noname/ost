// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window
import QtQuick.Controls.Basic
import QtQuick.Shapes
import "focus_within.mjs" as FocusWithin
import "loop_card_frame.mjs" as LoopCardFrame

// A Loop component as Teams shows it in the compose box and in a message
// (measured on winpc 2026-11-20, "OST TEST 85 loop" in OST group test):
// - a white card, radius 12, 0.67 #E0E0E0 (a brand glow while you are in
//   it), 372 tall: a 48 px header and Loop's frame (320 tall, Teams'
//   messaging maxHeight 20rem) 2.67 in and 50.7 down;
// - the header: the component's name as a button (28 tall at 22, 12; the
//   20 px Loop icon at +2, +4; the name 12/16 semibold #424242 at +30);
// - compose: a line, then the link's description (12 #424242, a button
//   that opens the link's settings), and Discard (a 32 x 31.3 trash
//   button 18 from the right);
// - a message: Shared locations, Copy component and See who has access
//   (32 x 31.3, 20 px #616161 glyphs), the last 18 from the right.
// The component itself is Loop's own (LoopPage, docs/spec/loop-host.md).
Rectangle {
    id: root
    /// The window's theme, typed: read it as root.th.<token> (TASK-0666).
    readonly property Theme th: theme
    /// The app's backend (the page's icon, links).
    readonly property var be: backend

    // Qt WebEngine loaded ahead of this file's first web page, as soon as
    // the intent is known (TASK-0492): loading LoopPageWeb.qml by its address
    // in the background imports QtWebEngine, which the open then finds
    // loaded. Nothing is made: no profile, no web processes.
    property var webWarm: null
    function warmWeb() { if (!root.webWarm) root.webWarm = ["WebProfile.qml", "LoopPageWeb.qml"].map(f => Qt.createComponent(f, Component.Asynchronous)) }
    // (The pointer on the card: its page may open next.)
    HoverHandler { id: cardHover; onHoveredChanged: if (hovered) root.warmWeb() }
    // (A touch has no hover: the press, before the tap.)
    PointHandler { onActiveChanged: if (active) root.warmWeb() }
    /// "compose" (made here; `conversation` is where), "message" (a Loop
    /// component sent with the message) or "embed" (a Loop link Teams
    /// unfurls in the text, as an agent's Loop page: measured on winpc
    /// 2026-11-22, the card across the text's width with a #D1D1D1 edge,
    /// the page's name, then Pin for everyone and the message's three
    /// buttons, which fold into "More actions" ··· when the card is narrow).
    property string mode: "message"
    /// A meeting's notes being made here (mode "notes").
    property bool notesCreate: false
    /// The frame's height: 320 (Teams' messaging maxHeight 20rem), 481 for a
    /// meeting's notes.
    property real frameHeight: mode === "notes" ? 481 : 320
    readonly property bool makesPage: mode === "compose" || (mode === "notes" && notesCreate)
    /// "edit": a message's own component in its edit box (measured
    /// 2026-11-24): the compose header (the link's description, Discard)
    /// over the component as it is.
    /// "notes": a meeting's notes on its invitation's page (Teams 26334,
    /// cal44: the message's header and buttons over the meeting's Loop page,
    /// its frame 481 tall, the card 605.5 x 533; TASK-0936). `notesCreate`
    /// makes the page (Loop's meeting blueprint) instead of loading one.
    readonly property bool composeHeader: mode === "compose" || mode === "edit"
    signal pinRequested()
    signal copyLinkRequested()
    function copyLink() { copyLinkRequested() }
    readonly property bool narrow: width < 420
    property string conversation: ""
    /// The component's link (a message's; a compose one once made).
    property string componentUrl: ""
    /// The header's name: the file's (a message), Loop's title as typed
    /// (compose), "Loop paragraph" until then.
    property string name: ""
    /// The link's description (compose).
    property string description: ""
    /// The link is being made (compose).
    property bool linking: false
    readonly property alias page: loop.item
    /// The component is loaded (a compose box sets it while one is in it).
    property bool live: true
    /// Which compose component it is; another one loads afresh.
    property string loopKey: ""
    /// A compose component made from a code block ({text, lang}).
    property var createCode: null
    property bool resetting: false
    onLoopKeyChanged: { resetting = true; Qt.callLater(() => resetting = false) }
    /// Teams' title read when the component is sent: answered by
    /// titleRead ("" when it has none).
    signal titleRead(string title)
    function requestTitle() { if (loop.item) loop.item.requestTitle(); else root.titleRead("") }
    signal discardRequested()
    /// Make this collaborative's code put in the new component (or not).
    signal codeInserted(string how)
    signal linkSettingsRequested()
    signal created(var info)
    /// The page couldn't be loaded or made (Loop's host failed).
    signal pageFailed(string message)
    signal titleChanged(string title)
    /// A meeting's notes as the calendar draws them (Teams 26334, cal45):
    /// a 1 px edge, Loop's frame 2 in and 50 down, 32 px header buttons.
    readonly property bool calendarCard: mode === "notes"
    width: 616.7; height: calendarCard ? 50 + frameHeight + 2 : loop.y + frameHeight + 1.3
    radius: 12
    color: root.th.pick("#FFFFFF", "#292929", "#000000")
    border.width: calendarCard ? 1 : 0.67
    border.color: calendarCard ? root.th.pick("#616161", "#ADADAD", "#FFFFFF")
        : focusInside ? root.th.brand
        : mode === "embed" ? root.th.pick("#D1D1D1", "#666666", "#FFFFFF") : root.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF")
    // The keyboard is in the card's Loop page (its web view or anything
    // else inside the loader): Teams' Loop glow (loopGlowBorderEnabled,
    // outerHoverFocus) and a brand edge. (The page is a plain Item, whose
    // own activeFocus stays false while its web view has the keyboard.)
    readonly property bool focusInside: !!loop.item && FocusWithin.within(root.Window.activeFocusItem, loop)

    Item {
        id: header
        width: parent.width; height: 48
        Rectangle {
            id: nameButton
            x: 22; y: 12; height: 28
            width: Math.min(nameRow.implicitWidth + 6, header.width - 22 - (root.composeHeader ? 60 : root.mode === "embed" ? headerButtons.width + 26 : 130))
            radius: 4
            color: nameHover.hovered ? root.th.rowHover : "transparent"
            Row {
                id: nameRow
                x: 2; anchors.verticalCenter: parent.verticalCenter; spacing: 8
                // (The calendar's card shows the page's own icon, its
                // ComponentProperties.iconUrl, which is Loop's logo, fetched
                // as LoopChromeBar does; Loop's logo until it is known or
                // when it doesn't load.)
                Image {
                    id: pageIcon
                    readonly property string url: root.calendarCard && root.page ? (root.page as LoopPage).iconUrl : ""
                    property bool failed: false
                    onUrlChanged: failed = false
                    anchors.verticalCenter: parent.verticalCenter; width: 20; height: 20; sourceSize: Qt.size(40, 40)
                    fillMode: Image.PreserveAspectFit
                    source: { root.be.emoticonsVersion
                        return url && !failed ? root.be.cardImage(url)
                            : root.calendarCard ? "../assets/icons/brand-loop-20.svg" : "../assets/icons/ft-loop-20.svg" }
                    onStatusChanged: if (status === Image.Error && url && !failed) failed = true
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    // (The calendar's card: its "Main actions" half of the header,
                    // (width - 52) / 2, less its 28 px end and the name's
                    // padding; 208.8 at 605.5 wide.)
                    width: Math.min(implicitWidth, root.calendarCard ? (header.width - 52) / 2 - 68
                                    : header.width - 22 - 34 - (root.composeHeader ? 260 : root.mode === "embed" ? headerButtons.width + 26 : 130))
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: root.name || qsTr("Loop paragraph")
                    lineHeight: 16; lineHeightMode: Text.FixedHeight
                    font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold
                    // (High contrast: the calendar's card names its page in yellow.)
                    color: root.th.pick("#424242", "#D6D6D6", root.calendarCard ? "#FFFF00" : "#FFFFFF")
                }
            }
            HoverHandler { id: nameHover; cursorShape: Qt.PointingHandCursor }
            // Teams opens the component in Loop (the browser here).
            TapHandler { onTapped: if (root.componentUrl) root.be.openExternal(root.componentUrl) }
            Accessible.role: Accessible.Button
            Accessible.name: root.name || qsTr("Loop paragraph")
        }
        // Compose: the link's description after a line.
        Rectangle {
            visible: root.composeHeader && (root.description || root.linking)
            x: nameButton.x + nameButton.width + 8; y: 16; width: root.th.tableBorder; height: 20
            color: root.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF")
        }
        Text {
            id: desc
            visible: root.composeHeader
            x: nameButton.x + nameButton.width + 16.7; y: 13.3
            width: Math.min(implicitWidth, header.width - x - 60)
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: root.linking ? qsTr("Updating link settings...") : root.description
            lineHeight: 20; lineHeightMode: Text.FixedHeight
            font.family: root.th.font; font.pixelSize: 12; font.underline: descHover.hovered
            color: descHover.hovered ? root.th.pick("#4F52B2", "#7F85F5", "#FFFF00") : root.th.pick("#424242", "#D6D6D6", "#FFFFFF")
            HoverHandler { id: descHover; enabled: !!root.description && !root.linking; cursorShape: Qt.PointingHandCursor }
            TapHandler { enabled: !!root.description && !root.linking; onTapped: root.linkSettingsRequested() }
            Accessible.role: Accessible.Button
            Accessible.name: text
        }
        Row {
            id: headerButtons
            anchors { right: parent.right; rightMargin: root.mode === "embed" ? 16 : 18 }
            y: root.composeHeader ? 10.4 : root.calendarCard ? 10 : 10.3
            readonly property bool full: root.mode === "message" || root.mode === "notes" || (root.mode === "embed" && !root.narrow)
            HeaderButton { visible: root.composeHeader; icon: "delete-20"; tip: qsTr("Discard"); onClicked: root.discardRequested() }
            HeaderButton { visible: root.mode === "embed"; icon: "pin-20"; tip: qsTr("Pin for everyone", "messaging:k4e5qoudc"); onClicked: root.pinRequested() }
            HeaderButton { visible: headerButtons.full; square: root.calendarCard; icon: root.calendarCard ? "clover-20" : "apps"; tip: qsTr("Shared locations"); onClicked: locations.open() }
            HeaderButton { visible: headerButtons.full; square: root.calendarCard; icon: root.calendarCard ? "copy-select-20" : "select-object-20"; tip: qsTr("Copy component"); onClicked: root.copyLink() }
            HeaderButton { visible: headerButtons.full; square: root.calendarCard; icon: "people-checkmark-20"; tip: qsTr("See who has access"); onClicked: if (root.componentUrl) accessPop.openFor(this, root.componentUrl) }
            HeaderButton {
                id: moreButton
                visible: root.mode === "embed" && root.narrow
                icon: "more-horizontal-20"; tip: qsTr("More actions")
                onClicked: { moreMenu.parent = moreButton; moreMenu.x = moreButton.width - moreMenu.width; moreMenu.y = moreButton.height + 4; moreMenu.open() }
                MenuPopup {
                    id: moreMenu
                    items: [{ label: qsTr("Shared locations"), icon: "apps" }, { label: qsTr("Copy component"), icon: "select-object-20" }, { label: qsTr("See who has access"), icon: "people-checkmark-20" }]
                    onPicked: i => {
                        if (i === 0) locations.open()
                        else if (i === 1) root.copyLink()
                        else if (root.componentUrl) accessPop.openFor(moreButton, root.componentUrl)
                    }
                }
            }
        }
        function noop() {}
        TextEdit { id: copier; visible: false }
        Connections { target: root; function onCopyLinkRequested() { copier.text = root.componentUrl; copier.selectAll(); copier.copy() } }
        LoopAccessPopover { id: accessPop }
        Popup {
            id: locations
            x: parent.width - width - 16; y: parent.height
            padding: 12
            background: Rectangle { radius: 8; color: root.th.menu; border.color: root.th.dividerSoft }
            contentItem: Text { text: qsTr("Shared locations"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.text }
        }
    }
    // A sent component in a timeline (a chat, a post, its thread): its web
    // view (about 60 ms to make) is made after a frame has drawn the card
    // on screen, with the loading indicator meanwhile. So a thread or chat
    // shows its messages first, and a card above or below the view makes
    // nothing until it's scrolled to. Once made, it's kept. A compose or
    // edit box's is made at once (its page is asked for its title when
    // it's sent).
    readonly property bool inTimeline: mode === "embed" || mode === "message"
    property bool framed: !inTimeline
    function onScreen() {
        const w = root.Window.window
        if (!w || !root.visible) return false
        const p = root.mapToItem(w.contentItem, 0, 0)
        return p.y + root.height > 0 && p.y < w.contentItem.height && p.x + root.width > 0 && p.x < w.contentItem.width
    }
    Connections {
        target: root.Window.window
        enabled: !root.framed
        function onFrameSwapped() { if (root.onScreen()) root.framed = true }
    }
    // (No window to draw it, as in a card made off screen: at once.)
    Component.onCompleted: if (!root.Window.window) root.framed = true
    Loader {
        id: loop
        // (loop_card_frame.mjs: in the calendar's card, inside a 1 px
        // transparent border as Teams', so Loop's canvas is under 600 px and
        // its side margins 24 px.)
        readonly property var rect: LoopCardFrame.frameRect(root.width, root.frameHeight, root.calendarCard)
        x: rect.x; y: rect.y
        width: rect.width; height: rect.height
        // Only while shown (a compose box keeps its card hidden until a
        // component is inserted).
        active: root.live && !root.resetting && root.framed && (root.makesPage || root.componentUrl.length > 0)
        asynchronous: root.inTimeline
        sourceComponent: LoopPage {
            kind: root.mode === "embed" || root.mode === "edit" ? "message" : root.mode === "notes" ? "calendarNotes" : root.mode
            create: root.makesPage
            // (A meeting's notes are named after the meeting, as Teams names them.)
            title: root.mode === "notes" ? root.name : ""
            createCode: root.createCode
            channel: root.conversation
            componentUrl: root.makesPage ? "" : root.componentUrl
            onCreated: url => root.created(createdInfo)
            onFailed: m => root.pageFailed(m)
            onComponentTitleChanged: root.titleChanged(componentTitle)
            onTitleText: t => root.titleRead(t)
            onCodeInserted: how => root.codeInserted(how)
        }
    }
    // The calendar's card glows while the pointer is on it or it has the
    // keyboard (Teams' Loop container, loopGlowBorderEnabled: its "outer"
    // layer's conic gradient, from 180deg, shown in the 1 px between the
    // card's edge and its background, the --ms-themeColorPaletteComponent-
    // GlowBorder1-5 colours, in every theme). Qt's conical gradient turns
    // the other way from 3 o'clock: the stops reversed, from 270.
    Shape {
        anchors.fill: parent
        visible: root.calendarCard && (cardHover.hovered || root.focusInside)
        ShapePath {
            strokeWidth: -1
            fillRule: ShapePath.OddEvenFill
            fillGradient: ConicalGradient {
                centerX: root.width / 2; centerY: root.height / 2; angle: 270
                GradientStop { position: 0; color: "#57DCFF" }
                GradientStop { position: 0.01; color: "#57DCFF" }
                GradientStop { position: 0.2517; color: "#8230FF" }
                GradientStop { position: 0.7079; color: "#47059E" }
                GradientStop { position: 0.75; color: "#4939B4" }
                GradientStop { position: 0.875; color: "#51E6FF" }
                GradientStop { position: 1; color: "#57DCFF" }
            }
            PathRectangle { x: 0; y: 0; width: root.width; height: root.height; radius: 12 }
            PathRectangle { x: 1; y: 1; width: root.width - 2; height: root.height - 2; radius: 11 }
        }
    }
    // Loop's loading indicator while the component isn't drawn.
    BusyIndicator {
        anchors.centerIn: loop
        running: root.live && (!loop.item || loop.item.state_ === "loading")
        visible: running
    }
    Text {
        visible: !!loop.item && loop.item.state_ === "error"
        anchors.centerIn: loop
        width: loop.width - 40
        horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
        text: qsTr("This Loop component is temporarily not available.")
        font.family: root.th.font; font.pixelSize: 14; color: root.th.textSecondary
    }
    Accessible.role: Accessible.Grouping
    Accessible.name: qsTr("Loop component")

    component HeaderButton: Rectangle {
        id: hb
        /// The window's theme, typed: read it as hb.th.<token> (TASK-0666).
        readonly property Theme th: theme
        property string icon
        property string tip
        /// The calendar's card: 32 x 32, radius 6.
        property bool square: false
        signal clicked()
        width: 32; height: square ? 32 : 31.3; radius: square ? 6 : 4
        color: hbh.hovered ? hb.th.rowHover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: hb.icon; size: 20; color: hb.th.onFill(hb, hb.th.pick("#616161", "#ADADAD", "#FFFFFF")) }
        HoverHandler { id: hbh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: hb.clicked() }
        ToolTip.visible: hbh.hovered
        ToolTip.text: hb.tip
        ToolTip.delay: 500
        Accessible.role: Accessible.Button
        Accessible.name: hb.tip
    }
}
