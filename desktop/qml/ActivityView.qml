pragma ComponentBehavior: Bound
// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls.Basic
import "activity_menu.mjs" as ActivityMenu
import "activity_glyph.mjs" as ActivityGlyph

// Activity (Ctrl+1), laid out as Teams desktop's (measured at 1x): a
// 379 px list of what happened to you; the chosen item's chat opens
// beside it (Main places the conversation there), a channel's item its
// post view (Teams' channel L2, TASK-0409).
Rectangle {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// ActivityItem list, newest first.
    property var items: []
    property string selectedId: ""
    /// The open item's kind (a missed call or voicemail shows Calls beside
    /// the feed instead of a chat).
    property string selectedKind: ""
    // Chips and the filter box.
    property string chip: ""
    property string nameFilter: ""
    property bool filtering: false
    signal markAllRead()
    /// The ··· menu's Notification settings (Settings ▸ Notifications and
    /// activity).
    signal notificationSettings()
    /// What a row shows, as Teams' filter matches it: every line of the
    /// item (headline, preview, where), case-insensitively.
    function rowText(it) {
        return [it.title, (it.preview || "").replace(/\s+/g, " ").trim(), root.th.activityPlace(it.context), it.channel || ""].join("\n").toLowerCase()
    }
    readonly property var shown: items.filter(it =>
        (chip !== "unread" || it.unread)
        && (chip !== "mentions" || it.kind === "mention")
        && (chip !== "tags" || it.kind === "tagMention")
        && (!nameFilter || rowText(it).indexOf(nameFilter) >= 0))
    /// Teams' filter marks (feeditem_search_highlight): each match on a
    /// colorPaletteMarigoldBorder1 fill in NeutralForeground1 at regular
    /// weight, as rich text; plain text (with its elision) otherwise.
    readonly property color markFill: root.th.pick("#F9E2AE", "#EAA300", "#000000")
    function marked(t) {
        if (!nameFilter) return t
        const low = t.toLowerCase()
        let out = "", from = 0, i = low.indexOf(nameFilter)
        while (i >= 0) {
            out += root.th.esc(t.substring(from, i))
                + "<span style=\"background-color:" + markFill + ";color:" + root.th.text + ";font-weight:400\">"
                + root.th.esc(t.substring(i, i + nameFilter.length)) + "</span>"
            from = i + nameFilter.length
            i = low.indexOf(nameFilter, from)
        }
        return out + root.th.esc(t.substring(from))
    }
    function hasMark(t) { return !!nameFilter && (t || "").toLowerCase().indexOf(nameFilter) >= 0 }
    /// An item's ··· menu picked a row (activity_menu.mjs keys: read,
    /// remove, settings, offReactions, offMentions, offApp, callBack, chat).
    signal itemAction(var item, string action)
    /// The ··· menu's rows for an item, worded as Teams' (262631 `F`).
    function menuRows(item) {
        const red = root.th.redForeground1
        return ActivityMenu.menuFor(item).map(k => k === "-" ? { separator: true }
            : k === "read" ? { key: k, label: item.unread ? qsTr("Mark as read") : qsTr("Mark as unread"), icon: item.unread ? "glasses-20" : "glasses-off-20" }
            : k === "remove" ? { key: k, label: qsTr("Remove"), icon: "dismiss-20" }
            : k === "settings" ? { key: k, label: qsTr("Notification settings"), icon: "settings-20" }
            : k === "offReactions" ? { key: k, label: qsTr("Turn off all likes and reactions"), icon: "prohibited-20", iconColor: red }
            : k === "offMentions" ? { key: k, label: qsTr("Turn off all channel and team mentions"), icon: "prohibited-20", iconColor: red }
            : k === "offApp" ? { key: k, label: qsTr("Turn off %1").arg(item.app_name || ""), icon: "prohibited-20", iconColor: red }
            : k === "callBack" ? { key: k, label: qsTr("Call back"), icon: "call-20" }
            : { key: k, label: qsTr("Chat"), icon: "chat-20" })
    }
    /// Older items to read (Teams' 30 days), and the ask for them.
    property bool more: false
    signal loadOlder()
    signal openItem(var item)
    signal callBack(var item)
    signal chatWith(var item)
    color: root.th.pane
    width: 379
    // Up / Down / Home / End through the feed, as Teams' (ListKeys).
    property alias enterToOpen: keys.enterToOpen
    ListKeys {
        id: keys
        owner: root
        view: list
        items: root.shown
        onOpen: item => root.openItem(item)
    }
    Keys.onPressed: e => keys.handle(e, root.selectedId)
    function keysForTest() { return keys }
    // Teams puts the keyboard in the feed as Activity opens, and opens the
    // newest item beside it, each time (winpc 2026-11-29: the top item is
    // selected again after another item was open and you came back; the
    // main window and the Activity window alike). A feed still loading
    // opens its newest item once it arrives.
    onVisibleChanged: if (visible) { forceActiveFocus(); openNewest() }
    Component.onCompleted: if (visible) openNewest()
    property bool newestPending: false
    function openNewest() {
        newestPending = true
        Qt.callLater(openNewestNow)
    }
    function openNewestNow() {
        if (!newestPending || !visible || shown.length === 0) return
        newestPending = false
        keys.clicked(shown[0])
        autoOpening = true
        openItem(shown[0])
        autoOpening = false
    }
    /// While the newest item opens by itself (not your click or Enter).
    property bool autoOpening: false
    // The older page, when the end of the list shows (or nothing does)
    // and the feed has more; rechecked as pages arrive.
    function pageIfShort() {
        if (visible && more && (list.count === 0 || list.atYEnd)) loadOlder()
    }
    onItemsChanged: Qt.callLater(pageIfShort)
    onMoreChanged: Qt.callLater(pageIfShort)
    onShownChanged: { if (newestPending) Qt.callLater(openNewestNow); if (pendingId) Qt.callLater(openByIdNow) }
    // A banner's item (its click): open it once the feed shows it.
    property string pendingId: ""
    // (A filter that hides it is cleared first, as the banner's item must
    // show; one that isn't in the feed at all is let go.)
    function openById(id) {
        newestPending = false; pendingId = id
        if (!shown.some(i => i.id === id) && items.some(i => i.id === id)) { chip = ""; actFilter.text = ""; nameFilter = ""; filtering = false }
        Qt.callLater(openByIdNow)
    }
    function openByIdNow() {
        if (!pendingId) return
        const it = shown.find(i => i.id === pendingId)
        if (!it) { if (!items.some(i => i.id === pendingId)) pendingId = ""; return }
        pendingId = ""
        keys.clicked(it)
        openItem(it)
    }

    Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: root.th.edge }

    Text {
        x: 20; y: 17
        text: qsTr("Activity")
        font.family: root.th.font; font.pixelSize: 18; font.weight: Font.Bold
        color: root.th.text
    }
    // ··· (More options) and Filter, Teams' feed header buttons.
    Row {
        anchors.right: parent.right; anchors.rightMargin: 16
        y: 14
        spacing: 0
        Rectangle {
            id: moreButton
            width: 32; height: 32; radius: root.th.radius
            color: moreHover.hovered || actMenu.opened ? root.th.hover : "transparent"
            HoverHandler { id: moreHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: actMenu.opened ? actMenu.close() : actMenu.open() }
            FluentIcon { anchors.centerIn: parent; name: "more-20"; size: 20; color: root.th.onFill(moreButton, root.th.textStrong) }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("More options")
            // Teams' activity menu (generalMenuConfig): Mark all as read
            // with its shortcut, Notification settings; below the button,
            // its end level with the button's.
            MenuPopup {
                id: actMenu
                x: parent.width - width; y: parent.height + 1
                items: [{ label: qsTr("Mark all as read"), icon: "glasses-20", keys: "Shift+Esc" },
                        { label: qsTr("Notification settings"), icon: "settings-20" }]
                onPicked: i => { if (i === 0) root.markAllRead(); else root.notificationSettings() }
            }
        }
        Rectangle {
            id: filterButton
            width: 32; height: 32; radius: root.th.radius
            color: filterHover.hovered ? root.th.hover : "transparent"
            HoverHandler { id: filterHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.toggleFilter() }
            // On while the box is open: Teams' filled icon in brand.
            FluentIcon {
                anchors.centerIn: parent; size: 20
                name: root.filtering ? "search-20-filled" : "search-20"
                color: root.th.onFill(filterButton, root.filtering ? root.th.brand : root.th.textStrong)
            }
            ToolTip.visible: filterHover.hovered
            ToolTip.delay: 600
            // (Teams' open/close_feeds_filter_button_tooltip_with_shortcut)
            ToolTip.text: root.filtering ? qsTr("Close filter text box") + " (Ctrl+Shift+F)" : qsTr("Show filter text box") + " (Ctrl+Shift+F)"
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Filter")
        }
    }
    function toggleFilter() {
        filtering = !filtering
        if (!filtering) actFilter.text = ""
        else actFilter.forceActiveFocus()
    }
    function menuForTest() { return actMenu }
    function scrollToEndForTest() { list.positionViewAtEnd() }
    function filterFieldForTest() { return actFilter }
    // The pills; under the filter box while it's open (Teams keeps them).
    readonly property real filterBoxH: filtering ? 47 : 0
    Row {
        x: 16; y: 78 + root.filterBoxH
        spacing: 8
        Repeater {
            model: [{ l: qsTr("Unread"), k: "unread" }, { l: qsTr("@Mentions"), k: "mentions" }, { l: qsTr("Tag mentions"), k: "tags" }]
            delegate: Rectangle {
                id: chipRect
                required property var modelData
                readonly property bool on: root.chip === chipRect.modelData.k
                height: 24; radius: 12
                width: chip.implicitWidth + 16
                color: on ? root.th.hc(root.th.brandTint, root.th.hcHighlight) : (ach.hovered ? root.th.rowHover : "transparent")
                border.color: on ? root.th.brand : root.th.stroke
                HoverHandler { id: ach; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.chip = chipRect.on ? "" : chipRect.modelData.k }
                Text {
                    id: chip
                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    text: chipRect.modelData.l
                    font.family: root.th.font; font.pixelSize: root.th.small
                    color: root.th.onFill(chipRect, chipRect.on ? root.th.brand : root.th.textStrong)
                }
                Accessible.role: Accessible.CheckBox
                Accessible.name: modelData.l
                Accessible.checked: on
            }
        }
    }
    // Teams' activity filter box (measured on Teams web 2026-11-27 as
    // ost-test1): over the pills, 16 in and 72 down, 32 tall, white with
    // Fluent's shadow 2 and radius 4, no icon; "Filter by name or group
    // name" 13 in (14/20, NeutralForeground4); a 2 px brand line along its
    // bottom while it has the focus; with text, Clear filter text (24 px, a
    // 20 px dismiss, 6 from its end).
    Item {
        id: filterBox
        visible: root.filtering
        x: 16; y: 72; width: parent.width - 32; height: 32
        FluentSurface { anchors.fill: parent; depth: 2; radius: 4; color: root.th.input }
        Rectangle {
            visible: actFilter.activeFocus
            anchors.bottom: parent.bottom; width: parent.width; height: 2; radius: 1
            color: root.th.brand
        }
        TextInput {
            id: actFilter
            x: 13; width: parent.width - x - (clearFilter.visible ? 36 : 12)
            anchors.verticalCenter: parent.verticalCenter
            font.family: root.th.font; font.pixelSize: root.th.base
            color: root.th.text
            selectionColor: root.th.brand; selectedTextColor: "white"
            clip: true
            onTextChanged: root.nameFilter = text.trim().toLowerCase()
            Keys.onEscapePressed: { text = ""; root.filtering = false; root.forceActiveFocus() }
            Text { visible: !actFilter.text; width: actFilter.width; elide: Text.ElideRight; text: qsTr("Filter by name or group name"); color: root.th.textTertiary; font: actFilter.font }
            Accessible.role: Accessible.EditableText
            Accessible.name: qsTr("Filter by name or group name")
        }
        Rectangle {
            id: clearFilter
            visible: actFilter.text.length > 0
            x: parent.width - 6 - width; anchors.verticalCenter: parent.verticalCenter
            width: 24; height: 24; radius: 4
            color: clh.hovered ? root.th.hover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: clh.hovered ? "dismiss-20-filled" : "dismiss-20"; size: 20; color: root.th.onFill(clearFilter, root.th.textStrong) }
            HoverHandler { id: clh; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { actFilter.text = ""; actFilter.forceActiveFocus() } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Clear filter text")
        }
    }

    // Relative time as Teams shows it in the feed (854603, as its slice
    // items' formatTimestamp): the time today, else M/d, or M/d/yy before
    // this year. Never "Yesterday" or a weekday (TASK-0451).
    function when(t) { return root.th.sliceStamp(t) }

    ListView {
        id: list
        y: 111 + root.filterBoxH
        width: parent.width - 1; height: parent.height - y
        clip: true
        spacing: 0
        // (No rows while the view is hidden: they are made when it shows,
        // TASK-0492.)
        model: root.visible ? root.shown : []
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        // The end of the feed: its older notifications, back through Teams'
        // 30 days.
        // (Also when a filter leaves the view short or empty: the next
        // older page, until the view fills or the feed has no more.)
        onAtYEndChanged: root.pageIfShort()
        delegate: Item {
            id: it
            required property var modelData
            readonly property bool selected: modelData.id === root.selectedId
            readonly property bool call: modelData.kind === "missedCall"
            width: list.width
            height: Math.max(64, body.y + body.height + (call ? 34 : 0) + 10)
            Rectangle {
                x: 4; width: 358; height: parent.height; radius: root.th.radius
                color: it.selected ? root.th.selected : (hov.hovered ? root.th.rowHover : "transparent")
            }
            // The keyboard's focus ring (Teams: 2 px NeutralForeground1).
            Rectangle {
                visible: keys.ringOn(it.modelData)
                z: 2
                x: 4; width: 358; height: parent.height; radius: root.th.radius
                color: "transparent"; border.width: 2; border.color: root.th.text
            }
            // Unread: a small dot left of the picture.
            Rectangle {
                visible: it.modelData.unread
                x: 10; y: 24; width: 5; height: 5; radius: 2.5
                color: root.th.text
            }
            // People show their picture; apps (team owners, bots) an app tile.
            readonly property bool fromPerson: (modelData.actor_mri || "").startsWith("8:orgid:")
            Avatar {
                visible: it.fromPerson
                x: 20.7; y: 10.7
                size: 32; name: it.modelData.actor_name || "?"
                photoId: it.fromPerson ? it.modelData.actor_mri : ""
            }
            // An app's activity: the app's icon (Teams' customIconUrl).
            AppIcon {
                visible: !it.fromPerson && !!it.modelData.icon
                x: 20.7; y: 10.7; width: 32; height: 32
                source: it.modelData.icon || ""
            }
            Rectangle {
                id: hcFill2
                visible: !it.fromPerson && !it.modelData.icon
                x: 20.7; y: 10.7; width: 32; height: 32; radius: root.th.radius
                color: root.th.brand
                FluentIcon { anchors.centerIn: parent; name: "apps-20-filled"; size: 20; color: root.th.onFill(hcFill2, "white") }
            }
            // What happened, as a badge on the picture: the reaction itself,
            // or a coloured icon.
            Rectangle {
                id: badge
                // An app's activity by a person: the app's icon here (Teams'
                // customIconUrl); by the app itself: none.
                // A reaction: Teams' emoticon itself (the client's id, so the
                // service's like is the thumbs-up "yes"), 20 px in a 24 px
                // circle of the pane's colour, 18 right and 14 down from the
                // picture (measured on winpc 2026-11-23).
                readonly property bool reaction: !!it.modelData.reaction
                // Teams' badge for the item's type (activity_glyph.mjs): a
                // regular icon in its tone, on the tone's background
                // (genericOrange: colorPaletteDarkOrangeBackground1 /
                // Foreground3; the brand: colorBrandBackground2 /
                // colorBrandForeground1, from Teams 26334's tokens).
                readonly property var glyph: ActivityGlyph.glyphFor(it.modelData)
                readonly property bool orange: !!glyph && glyph.tone === "orange"
                visible: it.modelData.kind === "app" ? (it.fromPerson && !!it.modelData.icon)
                    : (reaction || it.modelData.emoji.length > 0 || !!glyph)
                x: reaction ? 20.7 + 18 : 20.7 + 32 - 14; y: reaction ? 10.7 + 14 : 10.7 + 32 - 14
                width: reaction ? 24 : 18; height: width; radius: width / 2
                color: reaction ? root.th.pane
                    : glyph && it.modelData.emoji.length === 0 ? root.th.pick(orange ? "#FDF6F3" : "#E8EBFA", orange ? "#411200" : "#2F2F4A", "#000000")
                    : root.th.surface
                Emoticon {
                    visible: badge.reaction
                    anchors.centerIn: parent; size: 20; named: "large"
                    key: badge.reaction ? it.modelData.reaction : ""
                }
                AppIcon {
                    visible: it.modelData.kind === "app"
                    anchors.centerIn: parent; width: 14; height: 14
                    source: visible ? it.modelData.icon : ""
                }
                Text {
                    visible: it.modelData.emoji.length > 0 && !badge.reaction
                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    text: it.modelData.emoji
                    font.pixelSize: 12
                }
                FluentIcon {
                    visible: it.modelData.emoji.length === 0 && it.modelData.kind !== "app" && !!badge.glyph
                    anchors.centerIn: parent; size: 14
                    name: badge.glyph ? badge.glyph.icon : ""
                    color: badge.orange ? root.th.pick("#DA3B01", "#E9835E", "#FFFFFF") : root.th.brandForeground1
                }
            }
            Column {
                id: body
                x: 72.7; y: 6.7
                width: 273
                Text {
                    width: 201
                    readonly property bool marks: root.hasMark(it.modelData.title)
                    textFormat: marks ? Text.RichText : Text.PlainText
                    text: marks ? root.marked(it.modelData.title) : it.modelData.title
                    wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
                    lineHeight: 20; lineHeightMode: Text.FixedHeight
                    font.family: root.th.font; font.pixelSize: root.th.base
                    font.weight: it.modelData.unread ? Font.Bold : Font.Normal
                    color: root.th.text
                }
                Text {
                    visible: text.length > 0
                    width: parent.width
                    // (one line, as Teams: a multi-line message runs on;
                    // an app's, such as a meeting's subject, wraps to two
                    // as Teams 26304 shows them, testpc2 2026-12-11)
                    readonly property string plain: (it.modelData.preview || "").replace(/\s+/g, " ").trim()
                    readonly property bool marks: root.hasMark(plain)
                    textFormat: marks ? Text.RichText : Text.PlainText
                    text: marks ? root.marked(plain) : plain
                    wrapMode: it.modelData.kind === "app" ? Text.Wrap : Text.NoWrap
                    maximumLineCount: it.modelData.kind === "app" ? 2 : 1; clip: marks
                    elide: Text.ElideRight
                    lineHeight: 20; lineHeightMode: Text.FixedHeight
                    font.family: root.th.font; font.pixelSize: root.th.base
                    // A deleted message's "This message has been deleted."
                    // (Teams' messagePreviewStyle ITALIC).
                    font.italic: !!it.modelData.deleted
                    color: root.th.textSecondary
                }
                // Where: a chat, an app's own place (its dates worded), or
                // a channel as Teams' "Team > Channel".
                Row {
                    visible: placeText.text.length > 0
                    width: parent.width
                    spacing: 4
                    Text {
                        id: placeText
                        width: Math.min(implicitWidth, parent.width - (channelText.visible ? Math.min(channelText.implicitWidth, parent.width / 2) + 20 : 0))
                        readonly property string plain: root.th.activityPlace(it.modelData.context)
                        readonly property bool marks: root.hasMark(plain)
                        textFormat: marks ? Text.RichText : Text.PlainText
                        text: marks ? root.marked(plain) : plain
                        clip: marks
                        elide: Text.ElideRight
                        font.family: root.th.font; font.pixelSize: root.th.small
                        color: root.th.textStrong
                    }
                    FluentIcon {
                        visible: channelText.visible
                        anchors.verticalCenter: parent.verticalCenter
                        size: 12; name: "chevron-right-12"; color: root.th.textStrong
                    }
                    Text {
                        id: channelText
                        visible: !!it.modelData.channel
                        width: Math.max(0, Math.min(implicitWidth, parent.width - placeText.width - 20))
                        readonly property bool marks: root.hasMark(it.modelData.channel)
                        textFormat: marks ? Text.RichText : Text.PlainText
                        text: marks ? root.marked(it.modelData.channel || "") : (it.modelData.channel || "")
                        clip: marks
                        elide: Text.ElideRight
                        font.family: root.th.font; font.pixelSize: root.th.small
                        color: root.th.textStrong
                    }
                }
            }
            // Teams' hover ··· (More options) in the time's place, its
            // menu below it, its end level with the button's.
            readonly property bool moreShown: hov.hovered || itemMenu.opened || moreBtn.activeFocus
            Rectangle {
                id: moreBtn
                readonly property Theme th: root.th
                visible: it.moreShown
                x: 345.5 - width; y: 4
                width: 24; height: 24; radius: 4
                color: moreBtnHover.hovered || itemMenu.opened ? moreBtn.th.hover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "more-20"; size: 20; color: moreBtn.th.onFill(moreBtn, itemMenu.opened || moreBtnHover.hovered ? moreBtn.th.brand : moreBtn.th.textStrong) }
                HoverHandler { id: moreBtnHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: itemMenu.opened ? itemMenu.close() : itemMenu.open() }
                activeFocusOnTab: false
                Keys.onReturnPressed: itemMenu.open()
                Keys.onSpacePressed: itemMenu.open()
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("More options")
                MenuPopup {
                    id: itemMenu
                    x: parent.width - width; y: parent.height + 2
                    items: root.menuRows(it.modelData)
                    onPicked: i => { const r = items[i]; if (r && r.key) root.itemAction(it.modelData, r.key) }
                }
            }
            Text {
                visible: !it.moreShown
                x: 345.5 - implicitWidth; y: 6.7
                textFormat: Text.PlainText
                text: root.when(it.modelData.time)
                font.family: root.th.font; font.pixelSize: root.th.small
                color: root.th.textStrong
            }
            // Missed calls: call back or chat, as in Teams.
            Row {
                visible: it.call
                x: 72.7; y: body.y + body.height + 8
                spacing: 8
                Repeater {
                    model: [qsTr("Call"), qsTr("Chat")]
                    Rectangle {
                        id: hcFill3
                        required property string modelData
                        width: 65; height: 24; radius: root.th.radius
                        color: bh.hovered ? root.th.hc(root.th.pane, root.th.hcHighlight) : root.th.surface
                        border.color: root.th.stroke
                        Text {
                            anchors.centerIn: parent
                            textFormat: Text.PlainText
                            text: parent.modelData
                            font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold
                            color: root.th.onFill(hcFill3, root.th.text)
                        }
                        HoverHandler { id: bh; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: hcFill3.modelData === qsTr("Call") ? root.callBack(it.modelData) : root.chatWith(it.modelData) }
                        Accessible.role: Accessible.Button
                        Accessible.name: hcFill3.modelData
                    }
                }
            }
            HoverHandler { id: hov }
            // (Not a tap on ··· (More options): that opens only its menu.)
            TapHandler {
                onTapped: eventPoint => {
                    if (moreBtn.visible && moreBtn.contains(moreBtn.mapFromItem(it, eventPoint.position))) return
                    keys.clicked(it.modelData); root.openItem(it.modelData)
                }
            }
            Accessible.role: Accessible.ListItem
            Accessible.name: it.modelData.title
        }
        Text {
            visible: root.shown.length === 0
            x: 20; y: 8
            text: root.items.length === 0 ? qsTr("You will see @mentions, reactions and other notifications here.") : qsTr("We didn't find any matches.", "activity:k53gfg4hr")
            font.family: root.th.font; font.pixelSize: root.th.base
            color: root.th.textSecondary
        }
    }
}
