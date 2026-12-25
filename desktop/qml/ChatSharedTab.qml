// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Dialogs
import com.ost.desktop

// A chat's Shared tab, as Teams 26304 shows it (TASK-0639; measured on
// winpc's Teams, OST group test, 2026-12-09):
// - a 68 px toolbar: the Recent, Files, Links and Media pills (32 tall,
//   radius 16, padding 16; 14/20, a 20 px glyph 6 before the label;
//   #F5F5F5 with a 0.67 #D1D1D1 edge, the picked one #E8EBFA, edged
//   #5B5FC7, 600 and its glyph filled) 8 in and 20 down, then at the right
//   "Filter by keyword" (180 x 32, #F5F5F5, radius 4) and Upload (white,
//   0.67 #D1D1D1, radius 4: Teams' Attach popover; picked files are sent
//   to the chat at once), 20 in; a 1 px line under it;
// - Recent: "Recent" (16/23 600) over the newest pictures (108 px tiles,
//   radius 6, 8 apart, then a See all tile), then everything in a table:
//   the select box, the type, Name (a link's address over its host, 12/20
//   #616161), the row's buttons on hover, Date shared and Shared by, 56
//   px rows in a 0.67 #E0E0E0 card (radius 4);
// - Files: the files in the table; Links: 760 x 80 cards 16 apart (the
//   page's picture, its description 14/20 600 and "host · Shared by name
//   · date" 12/20, Copy link, Go to chat and More options); Media: the
//   pictures by month;
// - every item the service has, not only the messages loaded (Substrate's
//   AllFiles, api::chat_shared);
// - none: the folder picture over "No content shared in this chat" and
//   "Start sharing files or links in this chat, and they will appear here".
// The row menus: a file's Open in Browser, Download, Share, Copy link,
// Favorite (FileCardMenu, as a message's file card); a link's Open in
// Browser and Copy link; a picture's Open, Share, Copy image, Go to chat
// and Download.
Item {
    id: root
    /// The window's theme and backends (Main.qml's ids), given by the
    /// conversation so this file names them qualified.
    property Theme ui: null
    property var mainApi: null
    property var filesApi: null
    property var chatApi: null
    /// Whether files can be sent here (the conversation's: not where files
    /// are off, nor a read-only or closed chat).
    property bool canUpload: true
    /// The chat shown.
    property string chatId: ""
    /// Whether the tab shows (it loads when it first shows for a chat).
    property bool shown: false
    /// Open message `id` in the chat (Go to chat).
    signal goToMessage(string id)
    /// Open pictures in the viewer ([{local_path, width, height}], index,
    /// the message as the viewer takes it: {sender, time, id}).
    signal openImages(var list, int index, var message)

    property var items: []
    property bool loading: false
    property string error: ""
    property string loadedFor: ""
    property string pill: "recent"
    /// Teams' narrow toolbar (the tab under about 670 wide): the pills fold
    /// into one menu pill (Recent ▾: Recent, Files, Media, Links) and
    /// Upload is its 32 px glyph only.
    readonly property bool compact: width < 670
    readonly property var pills: [{ key: "recent", label: qsTr("Recent"), icon: "history-20" }, { key: "files", label: qsTr("Files"), icon: "document-20" },
                                  { key: "links", label: qsTr("Links"), icon: "globe-20" }, { key: "media", label: qsTr("Media"), icon: "image-multiple-20" }]
    property string filter: ""
    property var selected: ({})
    readonly property string tag: "chat-shared-" + Math.floor(Math.random() * 1e9) + ":"
    property int req: 0

    function reload() {
        if (!chatId) return
        req++
        loading = true; error = ""
        loadedFor = chatId
        root.filesApi.driveAction(root.tag + "s" + req + ":chat_shared", "{}", JSON.stringify({ chat: chatId }))
    }
    onShownChanged: { if (!shown) wantedPicture = null; else if (loadedFor !== chatId) reload() }
    onChatIdChanged: {
        // (The last chat's answer, if it's still coming, no longer matches.)
        req++; loading = false; error = ""; again.stop()
        attach.clear(); looked = ({}); wantedPicture = null; items = []; selected = ({}); filter = ""; filterInput.text = ""; loadedFor = ""
        if (shown) reload()
    }
    Connections {
        target: root.filesApi
        function onDriveActionDone(op, result, error) {
            if (op !== root.tag + "s" + root.req + ":chat_shared") return
            root.loading = false
            root.error = error || ""
            if (!error) { try { root.items = JSON.parse(result) || [] } catch (e) { root.items = [] } }
        }
    }
    // A meeting's masking changed (TASK-0642): who shared each item was
    // shown as it was then, so the tab is read again through the masking as
    // it is now (the name fields' audit).
    Connections {
        target: Backends.chat
        // (An answer still coming was masked as it was: its request is let
        // go, shown or not; Codex.)
        function onMaskingGenerationChanged() { root.req++; root.loading = false; root.items = []; if (root.shown) root.reload(); else root.loadedFor = "" }
    }
    // Shared items take a moment to reach the service: look again after
    // something was sent from here.
    Timer { id: again; interval: 6000; onTriggered: if (root.shown) root.reload(); else root.loadedFor = "" }

    function matches(it) {
        const q = root.filter.trim().toLowerCase()
        if (!q) return true
        return [it.name, it.title, it.description, it.host, it.by_name].some(s => String(s || "").toLowerCase().indexOf(q) >= 0)
    }
    readonly property var shownItems: items.filter(matches)
    readonly property var files: shownItems.filter(i => i.kind === "file")
    readonly property var links: shownItems.filter(i => i.kind === "link")
    readonly property var media: shownItems.filter(i => i.kind === "media")
    /// What the pill shown lists (Recent: everything).
    readonly property var pillItems: pill === "files" ? files : pill === "links" ? links : pill === "media" ? media : shownItems
    readonly property var tableRows: pill === "files" ? files : shownItems
    readonly property bool empty: !loading && !error && items.length === 0

    // OneDrive / Fluent colours, as Teams' tab draws them.
    readonly property color ink: root.ui.pick("#242424", "#FFFFFF", "#FFFFFF")
    readonly property color ink2: root.ui.pick("#424242", "#D6D6D6", "#FFFFFF")
    readonly property color ink3: root.ui.pick("#616161", "#ADADAD", "#FFFFFF")
    readonly property color edge: root.ui.pick("#D1D1D1", "#666666", "#FFFFFF")
    readonly property color soft: root.ui.pick("#F5F5F5", "#292929", "#000000")
    readonly property color cardEdge: root.ui.pick("#E0E0E0", "#3D3D3D", "#FFFFFF")

    function shortDate(t) { return t ? root.ui.date(t) : "" }
    function longDate(t) { return t ? root.ui.fmtDate(t, "dddd, MMMM d, yyyy") : "" }
    function fileIcon(ext) {
        const k = String(ext || "").toLowerCase()
        if (["doc", "docx"].indexOf(k) >= 0) return "ft-docx-32"
        if (["xls", "xlsx", "csv"].indexOf(k) >= 0) return "ft-xlsx-32"
        if (["ppt", "pptx"].indexOf(k) >= 0) return "ft-pptx-32"
        if (k === "pdf") return "ft-pdf-32"
        if (k === "one") return "ft-one-32"
        if (k === "loop") return "ft-loop-32"
        if (k === "md") return "ft-md-32"
        if (["txt", "log", "json"].indexOf(k) >= 0) return "ft-txt-32"
        if (["htm", "html"].indexOf(k) >= 0) return "ft-html-32"
        if (["png", "jpg", "jpeg", "gif", "bmp", "heic", "webp"].indexOf(k) >= 0) return "ft-photo-32"
        if (["mp4", "mov", "avi", "wmv", "webm", "mkv"].indexOf(k) >= 0) return "ft-video-32"
        return "ft-genericfile-32"
    }
    /// A picture opened before it was fetched: it opens when it arrives
    /// (backend.picture bumps emoticonsVersion), or not after 20 s.
    property var wantedPicture: null
    Connections {
        target: root.mainApi
        function onEmoticonsVersionChanged() { if (root.shown && root.wantedPicture && root.mainApi.picture(root.wantedPicture.ams)) root.openPicture(root.wantedPicture) }
    }
    Timer { id: wantedGiveUp; interval: 20000; onTriggered: root.wantedPicture = null }
    /// A file's key in FileCardMenu: its file address, else its link.
    function cardKey(it) { return it.file_url || it.url }
    /// Files whose favorite state was asked for (once each, on hover).
    property var looked: ({})
    function lookUpOnce(it) {
        const k = root.cardKey(it)
        if (!k || root.looked[k] || cardMenu.items[k]) return
        const l = Object.assign({}, root.looked); l[k] = true; root.looked = l
        cardMenu.lookUp(root.asCardFile(it))
    }
    /// A message file card's shape, for FileCardMenu and the downloads.
    function asCardFile(it) {
        return { name: it.name, object_url: root.cardKey(it), share_url: it.url, site_url: it.site_url, file_type: it.ext }
    }
    function copy(text) { copier.text = text; copier.selectAll(); copier.copy() }
    function toast(text) { root.mainApi.showToast(text, "") }
    function open(it) {
        if (it.kind === "file") root.filesApi.openFile(it.url, it.name, "")
        else if (it.kind === "link") root.mainApi.openExternal(it.url)
        else root.openPicture(it)
    }
    /// The viewer steps through the picture's own message's pictures, as
    /// from the message (so its sender, time and Show message fit each),
    /// the ones already fetched and the one opened.
    function openPicture(it) {
        if (!root.mainApi.picture(it.ams)) { root.wantedPicture = it; wantedGiveUp.restart(); return }
        root.wantedPicture = null
        const list = []
        let at = 0
        for (const m of root.media) {
            if (m !== it && (!it.message_id || m.message_id !== it.message_id)) continue
            const p = root.mainApi.picture(m.ams)
            if (m === it) at = list.length
            if (p || m === it) list.push({ local_path: p, width: 0, height: 0 })
        }
        root.openImages(list, at, { sender: it.by_name, time: it.shared, id: it.message_id })
    }
    function act(it, label) {
        if (label === "Open in Browser") root.mainApi.openExternal(it.url)
        else if (label === "Copy link") { root.copy(it.url); root.toast(qsTr("Link copied")) }
        else if (label === "Open") root.open(it)
        else if (label === "Go to chat") root.goToMessage(it.message_id)
        else if (label === "Copy image") root.mainApi.copyPicture(root.mainApi.picture(it.ams))
        else if (label === "Download") { if (it.kind === "media") root.chatApi.imageDownload(root.mainApi.picture(it.ams).replace(/^file:\/\//, ""), "Image"); else root.filesApi.downloadFile(JSON.stringify(root.asCardFile(it))) }
        else if (label === "Share") { if (it.kind === "file") cardMenu.act(root.asCardFile(it), "Share"); else root.goToMessage(it.message_id) }
        else if (it.kind === "file") cardMenu.act(root.asCardFile(it), label)
    }
    function menuFor(it) {
        if (it.kind === "link") return [{ label: qsTr("Open in Browser"), key: "Open in Browser", icon: "globe-20" }, { label: qsTr("Copy link"), key: "Copy link", icon: "link-20" }]
        if (it.kind === "media") return [{ label: qsTr("Open"), key: "Open", icon: "open-20" }, { label: qsTr("Share"), key: "Share", icon: "share-20" },
            { label: qsTr("Copy image"), key: "Copy image", icon: "copy-20" }, { label: qsTr("Go to chat"), key: "Go to chat", icon: "chat-20" },
            { label: qsTr("Download"), key: "Download", icon: "arrow-download-20" }]
        return cardMenu.menuItems(root.asCardFile(it)).map(m => ({ label: m.label, key: m.act, icon: m.icon }))
    }
    property var menuItem: null
    function popupMenu(it, anchor) {
        menuItem = it
        rowMenu.items = menuFor(it)
        const p = anchor.mapToItem(root, 0, anchor.height)
        rowMenu.x = Math.max(0, Math.min(root.width - rowMenu.implicitWidth - 8, p.x + anchor.width - rowMenu.implicitWidth))
        rowMenu.y = p.y + rowMenu.implicitHeight > root.height ? Math.max(0, p.y - anchor.height - rowMenu.implicitHeight) : p.y
        rowMenu.open()
        if (it.kind === "file") cardMenu.lookUp(root.asCardFile(it))
    }

    Rectangle { anchors.fill: parent; color: root.ui.surface }
    TextEdit { id: copier; visible: false }
    FileCardMenu { id: cardMenu }
    Connections {
        target: cardMenu
        function onItemsChanged() { if (rowMenu.opened && root.menuItem && root.menuItem.kind === "file") rowMenu.items = root.menuFor(root.menuItem) }
    }
    MenuPopup {
        id: rowMenu
        onPicked: i => { const m = rowMenu.items[i]; if (m && root.menuItem) root.act(root.menuItem, m.key) }
    }

    // The toolbar.
    Item {
        id: bar
        width: parent.width; height: 68
        // Narrow: one pill naming the view, its menu the four views.
        Rectangle {
            id: pillMenuButton
            visible: root.compact
            x: 9; y: 21; width: pmRow.implicitWidth + 24; height: 30; radius: 15
            color: root.ui.pick("#E8EBFA", "#3D3E66", "#1AEBFF")
            border.width: 0.67; border.color: root.ui.pick("#5B5FC7", "#7F85F5", "#1AEBFF")
            Row {
                id: pmRow
                anchors.centerIn: parent; spacing: 4
                Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: (root.pills.find(p => p.key === root.pill) || root.pills[0]).label; font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ui.onFill(pillMenuButton, root.ink) }
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-16"; size: 16; color: root.ui.onFill(pillMenuButton, root.ink) }
            }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: pillMenu.open() }
            activeFocusOnTab: true
            Keys.onReturnPressed: pillMenu.open()
            Keys.onSpacePressed: pillMenu.open()
            Accessible.role: Accessible.ButtonMenu
            Accessible.name: qsTr("Shared items toolbar")
            MenuPopup {
                id: pillMenu
                y: parent.height + 4
                opener: pillMenuButton
                checkColumn: true
                readonly property var order: ["recent", "files", "media", "links"]
                items: order.map(k => { var p = root.pills.find(x => x.key === k); return { label: p.label, icon: p.icon, checked: root.pill === k } })
                onPicked: i => root.pill = order[i]
            }
        }
        Row {
            visible: !root.compact
            x: 8; y: 20; spacing: 8
            Accessible.role: Accessible.PageTabList
            Accessible.name: qsTr("Shared items toolbar")
            Repeater {
                model: root.pills
                Rectangle {
                    id: pillItem
                    required property var modelData
                    readonly property bool on: root.pill === modelData.key
                    width: pillRow.implicitWidth + 32; height: 32; radius: 16
                    color: on ? root.ui.pick("#E8EBFA", "#3D3E66", "#1AEBFF") : ph.hovered ? root.ui.pick("#EBEBEB", "#3D3D3D", "#000000") : root.soft
                    border.width: 0.67; border.color: on ? root.ui.pick("#5B5FC7", "#7F85F5", "#1AEBFF") : root.edge
                    Row {
                        id: pillRow
                        anchors.centerIn: parent; spacing: 6
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: pillItem.modelData.icon + (pillItem.on ? "-filled" : ""); size: 20; color: root.ui.onFill(pillItem, pillItem.on ? root.ink : root.ink2) }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            textFormat: Text.PlainText
                            text: pillItem.modelData.label
                            font.family: root.ui.font; font.pixelSize: 14; font.weight: pillItem.on ? Font.DemiBold : Font.Normal
                            color: root.ui.onFill(pillItem, pillItem.on ? root.ink : root.ink2)
                        }
                    }
                    HoverHandler { id: ph; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.pill = pillItem.modelData.key }
                    activeFocusOnTab: true
                    Keys.onSpacePressed: root.pill = modelData.key
                    Keys.onReturnPressed: root.pill = modelData.key
                    Accessible.role: Accessible.PageTab
                    Accessible.name: modelData.label
                    Accessible.selected: on
                }
            }
        }
        Row {
            anchors.right: parent.right; anchors.rightMargin: 20
            y: 18; spacing: 13
            Rectangle {
                width: 180; height: 32; radius: 4
                color: root.soft
                border.width: 0.67; border.color: root.edge
                Rectangle { visible: filterInput.activeFocus; anchors.bottom: parent.bottom; width: parent.width; height: 2; radius: 1; color: root.ui.brand }
                TextInput {
                    id: filterInput
                    x: 12; width: parent.width - 14; anchors.verticalCenter: parent.verticalCenter
                    font.family: root.ui.font; font.pixelSize: 14; color: root.ink; clip: true
                    selectByMouse: true
                    onTextChanged: root.filter = text
                    Text { visible: !filterInput.text; text: qsTr("Filter by keyword"); color: root.ink3; font: filterInput.font }
                    Accessible.name: qsTr("Filter by keyword")
                }
            }
            Rectangle {
                id: uploadButton
                visible: root.pill !== "media" && root.canUpload
                width: root.compact ? 32 : upRow.implicitWidth + 24; height: 32; radius: 4
                color: uh.hovered ? root.ui.pick("#F5F5F5", "#3D3D3D", "#1AEBFF") : root.ui.surface
                border.width: 0.67; border.color: root.edge
                Row {
                    id: upRow
                    anchors.centerIn: parent; spacing: 6
                    FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "arrow-upload-20"; size: 20; color: root.ui.onFill(uploadButton, root.ink) }
                    Text { visible: !root.compact; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Upload"); textFormat: Text.PlainText; font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ui.onFill(uploadButton, root.ink) }
                }
                HoverHandler { id: uh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: attach.openMenu(uploadButton) }
                activeFocusOnTab: true
                Keys.onReturnPressed: attach.openMenu(uploadButton)
                Keys.onSpacePressed: attach.openMenu(uploadButton)
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Upload")
            }
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: root.ui.dividerSoft }
    }

    // Upload: Teams' Attach popover; what's picked goes to the chat at once.
    CloudAttach {
        id: attach
        chatId: root.chatId
        onUploadRequested: devicePicker.open()
        onBusyChanged: root.sendPicked()
        onPendingChanged: root.sendPicked()
    }
    function sendPicked() {
        if (attach.busy || !attach.hasFiles) return
        const lines = attach.lines()
        attach.clear()
        root.chatApi.sendChatWindowFiles(root.chatId, lines.join("\n"), "")
        again.restart()
    }
    FileDialog {
        id: devicePicker
        title: qsTr("Upload from this device")
        fileMode: FileDialog.OpenFiles
        onAccepted: {
            root.chatApi.sendChatWindowFiles(root.chatId, selectedFiles.map(u => u.toString()).join("\n"), "")
            again.restart()
        }
    }

    // The content.
    Flickable {
        id: flick
        anchors { top: bar.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        visible: !root.empty
        contentHeight: content.implicitHeight + 24
        // The table keeps its columns and scrolls sideways when the tab is
        // narrower (Teams'), the other views fit the tab.
        readonly property real tableWidth: 40 + 50 + 200 + 131 + 164 + 200
        contentWidth: root.pill === "recent" || root.pill === "files" ? Math.max(width, tableWidth + 16) : width
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        ScrollBar.horizontal: ScrollBar { policy: ScrollBar.AsNeeded }
        Column {
            id: content
            x: 8; y: 12; width: flick.contentWidth - 16
            spacing: 0
            // Recent: the newest pictures, then everything.
            Text {
                visible: root.pill === "recent" && root.media.length > 0
                x: 2; height: 23 + 18
                text: qsTr("Recent")
                textFormat: Text.PlainText
                font.family: root.ui.font; font.pixelSize: 16; font.weight: Font.DemiBold
                color: root.ink
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            Flow {
                visible: root.pill === "recent" && root.media.length > 0
                x: 2; width: parent.width - 2; spacing: 8
                bottomPadding: 16
                readonly property int fits: Math.max(1, Math.floor((width + 8) / 116) - 1)
                Repeater {
                    model: root.media.slice(0, parent.fits)
                    MediaTile { required property var modelData; item: modelData }
                }
                Rectangle {
                    id: seeAll
                    width: 108; height: 108; radius: 6
                    color: sah.hovered ? root.ui.pick("#EBEBEB", "#3D3D3D", "#000000") : root.soft
                    border.width: 0.67; border.color: root.ui.pick("#F0F0F0", "#3D3D3D", "#FFFFFF")
                    Column {
                        anchors.centerIn: parent; spacing: 4
                        FluentIcon { anchors.horizontalCenter: parent.horizontalCenter; name: "image-multiple-20"; size: 20; color: root.ui.onFill(seeAll, root.ink2) }
                        Text { anchors.horizontalCenter: parent.horizontalCenter; text: qsTr("See all"); textFormat: Text.PlainText; font.family: root.ui.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.ui.onFill(seeAll, root.ink2) }
                    }
                    HoverHandler { id: sah; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.pill = "media" }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("See all")
                }
            }
            // The table (Recent and Files).
            Rectangle {
                id: grid
                visible: (root.pill === "recent" || root.pill === "files") && root.tableRows.length > 0
                width: parent.width; height: visible ? 56 + root.tableRows.length * 56 : 0
                radius: 4; color: root.ui.surface
                border.width: 0.67; border.color: root.cardEdge
                readonly property real wName: Math.max(200, width - 40 - 50 - 131 - 164 - 200)
                Accessible.role: Accessible.Table
                Accessible.name: qsTr("Files list")
                Row {
                    height: 56
                    Item {
                        width: 40; height: 56
                        CheckBox2 {
                            x: 12; anchors.verticalCenter: parent.verticalCenter
                            checked: root.tableRows.length > 0 && root.tableRows.every(i => !!root.selected[i.url + i.ams])
                            onToggled: on => { const s = {}; if (on) root.tableRows.forEach(i => s[i.url + i.ams] = true); root.selected = s }
                            name: qsTr("Select all")
                        }
                    }
                    Item { width: 50; height: 56; FluentIcon { anchors.centerIn: parent; name: "document-20"; size: 20; color: root.ink2 } }
                    Head { width: grid.wName + 131; label: qsTr("Name") }
                    Head { width: 164; label: qsTr("Date shared"); sortDown: true; leftPad: 12 }
                    Head { width: 200; label: qsTr("Shared by") }
                }
                Rectangle { y: 56; width: parent.width; height: root.ui.tableBorder; color: root.cardEdge }
                Column {
                    y: 56
                    Repeater {
                        model: root.tableRows
                        Rectangle {
                            id: row
                            required property var modelData
                            required property int index
                            readonly property var it: modelData
                            readonly property bool picked: !!root.selected[it.url + it.ams]
                            readonly property bool hot: rh.hovered || root.menuItem === it && rowMenu.opened
                            // (Its star shows whether it's a favorite already.)
                            onHotChanged: if (hot && it.kind === "file") root.lookUpOnce(it)
                            width: grid.width; height: 56
                            color: picked ? root.ui.pick("#EBEBEB", "#3D3D3D", "#1AEBFF") : hot ? root.ui.pick("#F5F5F5", "#333333", "#000000") : "transparent"
                            radius: index === root.tableRows.length - 1 ? 4 : 0
                            Rectangle { visible: row.index > 0; width: parent.width; height: root.ui.tableBorder; color: root.ui.pick("#F0F0F0", "#3D3D3D", "#FFFFFF") }
                            HoverHandler { id: rh }
                            TapHandler { onTapped: root.open(row.it) }
                            // The keyboard: Tab reaches each row (Teams' grid
                            // rows), Enter opens, Space selects, the menu key
                            // or Shift+F10 its menu; a 2 px outline.
                            activeFocusOnTab: true
                            Keys.onReturnPressed: root.open(row.it)
                            Keys.onEnterPressed: root.open(row.it)
                            Keys.onSpacePressed: { const s = Object.assign({}, root.selected); if (row.picked) delete s[row.it.url + row.it.ams]; else s[row.it.url + row.it.ams] = true; root.selected = s }
                            Keys.onMenuPressed: root.popupMenu(row.it, rowMore)
                            Keys.onPressed: e => { if (e.key === Qt.Key_F10 && (e.modifiers & Qt.ShiftModifier)) { root.popupMenu(row.it, rowMore); e.accepted = true } }
                            Rectangle { anchors.fill: parent; color: "transparent"; border.width: row.activeFocus ? 2 : 0; border.color: root.ui.text; radius: 2 }
                            Row {
                                height: 56
                                Item {
                                    width: 40; height: 56
                                    CheckBox2 {
                                        x: 12; anchors.verticalCenter: parent.verticalCenter
                                        visible: row.hot || row.picked
                                        checked: row.picked
                                        onToggled: on => { const s = Object.assign({}, root.selected); if (on) s[row.it.url + row.it.ams] = true; else delete s[row.it.url + row.it.ams]; root.selected = s }
                                        name: row.it.kind === "link" ? qsTr("Select link") : qsTr("Select file")
                                    }
                                }
                                Item {
                                    width: 50; height: 56
                                    FluentIcon { visible: row.it.kind === "file"; anchors.centerIn: parent; name: root.fileIcon(row.it.ext); size: 32 }
                                    Image {
                                        visible: row.it.kind !== "file" && status === Image.Ready
                                        anchors.centerIn: parent
                                        width: row.it.kind === "media" ? 44 : 32; height: row.it.kind === "media" ? 44 : 32
                                        fillMode: Image.PreserveAspectCrop; asynchronous: true; smooth: true
                                        sourceSize: Qt.size(88, 88)
                                        source: { root.mainApi.emoticonsVersion; return row.it.kind === "media" ? root.mainApi.picture(row.it.ams) : row.it.preview ? root.mainApi.cardImage(row.it.preview) : "" }
                                    }
                                    FluentIcon { visible: row.it.kind === "link" && !row.it.preview; anchors.centerIn: parent; name: "link-20"; size: 20; color: root.ink2 }
                                }
                                Item {
                                    width: grid.wName; height: 56
                                    Column {
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: parent.width - 8
                                        Text {
                                            width: parent.width
                                            textFormat: Text.PlainText; elide: Text.ElideRight
                                            text: row.it.name
                                            font.family: root.ui.font; font.pixelSize: 14; lineHeight: 16; lineHeightMode: Text.FixedHeight
                                            font.underline: nameHover.hovered
                                            color: root.ink
                                            HoverHandler { id: nameHover; cursorShape: Qt.PointingHandCursor }
                                        }
                                        Text {
                                            visible: row.it.kind === "link"
                                            width: parent.width
                                            textFormat: Text.PlainText; elide: Text.ElideRight
                                            text: row.it.host
                                            font.family: root.ui.font; font.pixelSize: 12; lineHeight: 20; lineHeightMode: Text.FixedHeight
                                            color: root.ink3
                                        }
                                    }
                                }
                                // The row's buttons: ···, Go to chat, Favorite and Share
                                // (as its kind has them; ··· always shows on a link).
                                Row {
                                    width: 131; height: 56
                                    RowButton { id: rowMore; icon: "more-horizontal-20"; tip: qsTr("More options"); shown: row.hot || row.it.kind === "link"; onClicked: root.popupMenu(row.it, rowMore) }
                                    RowButton { icon: "chat-20"; tip: qsTr("Go to chat"); shown: row.hot && row.it.kind !== "link"; onClicked: root.goToMessage(row.it.message_id) }
                                    RowButton {
                                        icon: cardMenu.items[root.cardKey(row.it)] && cardMenu.items[root.cardKey(row.it)].favorite ? "star-20-filled" : "star-20"
                                        tip: qsTr("Favorite"); shown: row.hot && row.it.kind === "file"
                                        onClicked: { const k = cardMenu.items[root.cardKey(row.it)]; cardMenu.setFavorite(root.asCardFile(row.it), !(k && k.favorite)) }
                                    }
                                    RowButton { icon: "share-20"; tip: qsTr("Share"); shown: row.hot && row.it.kind !== "link"; onClicked: root.act(row.it, "Share") }
                                }
                                Item {
                                    width: 164; height: 56
                                    Text { x: 12; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: root.shortDate(row.it.shared); font.family: root.ui.font; font.pixelSize: 14; color: root.ink2 }
                                }
                                Item {
                                    width: 200; height: 56
                                    Text { anchors.verticalCenter: parent.verticalCenter; width: parent.width - 8; elide: Text.ElideRight; textFormat: Text.PlainText; text: row.it.by_name; font.family: root.ui.font; font.pixelSize: 14; color: root.ink2
                                        Accessible.name: qsTr("sent by %1").arg(row.it.by_name) }
                                }
                            }
                            Accessible.role: Accessible.Row
                            Accessible.name: row.it.name + ", " + root.shortDate(row.it.shared) + ", " + row.it.by_name
                        }
                    }
                }
            }
            // Links: cards.
            Column {
                visible: root.pill === "links"
                anchors.horizontalCenter: parent.horizontalCenter
                width: Math.min(760, parent.width - 16)
                topPadding: 6
                spacing: 16
                Repeater {
                    model: root.pill === "links" ? root.links : []
                    Rectangle {
                        id: card
                        required property var modelData
                        readonly property var it: modelData
                        width: parent.width; height: 80; radius: 4
                        color: root.ui.pick("#FAFAFA", "#292929", "#000000")
                        border.width: root.ui.highContrast ? 1 : 0; border.color: "#FFFFFF"
                        FluentSurface { anchors.fill: parent; z: -1; depth: 2; radius: 4; color: parent.color }
                        Item {
                            width: 120; height: 80
                            Image {
                                id: cardPic
                                anchors.centerIn: parent
                                width: status === Image.Ready && card.it.preview ? 102 : 32; height: status === Image.Ready && card.it.preview ? 80 : 32
                                fillMode: Image.PreserveAspectCrop; asynchronous: true; smooth: true
                                sourceSize: Qt.size(204, 160)
                                source: { root.mainApi.emoticonsVersion; return card.it.preview ? root.mainApi.cardImage(card.it.preview) : "" }
                            }
                            FluentIcon { visible: cardPic.status !== Image.Ready; anchors.centerIn: parent; name: "link-20"; size: 32; color: root.ink2 }
                        }
                        Column {
                            x: 120; anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - 120 - 112
                            spacing: 10
                            Text {
                                width: parent.width
                                textFormat: Text.PlainText; elide: Text.ElideRight
                                text: card.it.description || card.it.title || card.it.url
                                font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; lineHeight: 20; lineHeightMode: Text.FixedHeight
                                color: root.ink2
                            }
                            Text {
                                width: parent.width
                                textFormat: Text.PlainText; elide: Text.ElideRight
                                text: [card.it.host, qsTr("Shared by %1").arg(card.it.by_name), root.longDate(card.it.shared)].filter(s => !!s).join(" · ")
                                font.family: root.ui.font; font.pixelSize: 12; lineHeight: 20; lineHeightMode: Text.FixedHeight
                                color: root.ink
                            }
                        }
                        Row {
                            anchors.right: parent.right; anchors.rightMargin: 10
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 4
                            RowButton { icon: "link-20"; iconSize: 16; tip: qsTr("Copy link"); onClicked: root.act(card.it, "Copy link") }
                            RowButton { icon: "chat-20"; tip: qsTr("Go to chat"); onClicked: root.goToMessage(card.it.message_id) }
                            RowButton { id: cardMore; icon: "more-horizontal-20"; tip: qsTr("More options"); onClicked: root.popupMenu(card.it, cardMore) }
                        }
                        HoverHandler { cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.mainApi.openExternal(card.it.url) }
                        activeFocusOnTab: true
                        Keys.onReturnPressed: root.mainApi.openExternal(card.it.url)
                        Keys.onMenuPressed: root.popupMenu(card.it, cardMore)
                        Rectangle { anchors.fill: parent; color: "transparent"; border.width: card.activeFocus ? 2 : 0; border.color: root.ui.text; radius: 4 }
                        Accessible.role: Accessible.Button
                        Accessible.name: (card.it.description || card.it.url) + ", " + card.it.host
                    }
                }
            }
            // Media: the pictures by month.
            Repeater {
                model: root.pill === "media" ? root.mediaGroups : []
                Column {
                    id: mediaMonth
                    required property var modelData
                    x: 2; width: parent.width - 2
                    Text {
                        height: 23 + 18
                        text: mediaMonth.modelData.title
                        textFormat: Text.PlainText
                        font.family: root.ui.font; font.pixelSize: 16; font.weight: Font.DemiBold
                        color: root.ink
                        Accessible.role: Accessible.Heading
                        Accessible.name: text
                    }
                    Flow {
                        width: parent.width; spacing: 8; bottomPadding: 16
                        Repeater { model: mediaMonth.modelData.items; MediaTile { required property var modelData; item: modelData } }
                    }
                }
            }
            Text {
                visible: !root.loading && !root.error && root.items.length > 0 && root.pillItems.length === 0
                x: 2; topPadding: 24
                text: qsTr("No results found")
                textFormat: Text.PlainText
                font.family: root.ui.font; font.pixelSize: 14; color: root.ink3
            }
            Text {
                visible: !!root.error
                x: 2; topPadding: 24
                text: qsTr("We couldn't load what was shared in this chat.")
                textFormat: Text.PlainText
                font.family: root.ui.font; font.pixelSize: 14; color: root.ink3
            }
        }
    }
    /// The pictures by month: "This month", "Last month", then "MMMM yyyy".
    readonly property var mediaGroups: {
        const now = new Date()
        const groups = []
        for (const m of root.media) {
            const d = new Date(m.shared)
            const months = (now.getFullYear() - d.getFullYear()) * 12 + now.getMonth() - d.getMonth()
            const title = months <= 0 ? qsTr("This month") : months === 1 ? qsTr("Last month") : root.ui.fmtDate(m.shared, "MMMM yyyy")
            const g = groups.find(x => x.title === title)
            if (g) g.items.push(m); else groups.push({ title: title, items: [m] })
        }
        return groups
    }

    // Nothing shared yet: Teams' folder picture (183 px) over the two
    // lines (16/23 700, then 14/20 8 under it), centred under the bar.
    Column {
        visible: root.empty
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.verticalCenter: parent.verticalCenter
        anchors.verticalCenterOffset: bar.height / 2
        Image {
            anchors.horizontalCenter: parent.horizontalCenter
            source: "../assets/illustrations/shared-empty.svg"
            width: 183; height: 183; sourceSize: Qt.size(366, 366)
            fillMode: Image.PreserveAspectFit
        }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: qsTr("No content shared in this chat")
            textFormat: Text.PlainText
            font.family: root.ui.font; font.pixelSize: 16; font.weight: Font.Bold; lineHeight: 23; lineHeightMode: Text.FixedHeight
            color: root.ink
        }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            topPadding: 8
            text: qsTr("Start sharing files or links in this chat, and they will appear here")
            textFormat: Text.PlainText
            font.family: root.ui.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
            color: root.ink
        }
    }
    BusyIndicator { anchors.centerIn: parent; running: root.loading && root.items.length === 0; visible: running }

    component Head: Item {
        id: headCell
        property string label
        property bool sortDown: false
        property real leftPad: 0
        height: 56
        Row {
            x: headCell.leftPad; anchors.verticalCenter: parent.verticalCenter; spacing: 4
            Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: headCell.label; font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ink2 }
            FluentIcon { visible: headCell.sortDown; anchors.verticalCenter: parent.verticalCenter; name: "arrow-down-16"; size: 16; color: root.ink2 }
        }
        Accessible.role: Accessible.ColumnHeader
        Accessible.name: label
    }
    component RowButton: Rectangle {
        id: rb
        property string icon
        property int iconSize: 20
        property string tip
        property bool shown: true
        signal clicked()
        width: 32; height: 32; radius: 4
        y: parent && parent.height > height ? (parent.height - height) / 2 : 0
        opacity: shown ? 1 : 0
        enabled: shown
        color: rbh.hovered ? root.ui.pick("#EBEBEB", "#3D3D3D", "#1AEBFF") : "transparent"
        FluentIcon { anchors.centerIn: parent; name: rb.icon; size: rb.iconSize; color: root.ui.onFill(rb, rbh.hovered ? root.ui.brand : root.ink2) }
        HoverHandler { id: rbh; cursorShape: Qt.PointingHandCursor }
        // (An exclusive grab: the row, card or tile under it doesn't open.)
        TapHandler { gesturePolicy: TapHandler.ReleaseWithinBounds; onTapped: rb.clicked() }
        ToolTip.visible: rbh.hovered && tip.length > 0
        ToolTip.text: tip
        ToolTip.delay: 600
        Accessible.role: Accessible.Button
        Accessible.name: tip
    }
    component CheckBox2: Rectangle {
        id: cb
        property bool checked: false
        property string name
        signal toggled(bool on)
        width: 16; height: 16; radius: 2
        color: checked ? root.ui.brandFill : "transparent"
        border.width: checked ? 0 : 1; border.color: root.ink2
        FluentIcon { visible: cb.checked; anchors.centerIn: parent; name: "checkmark-12"; size: 12; color: root.ui.onFill(cb, "white") }
        TapHandler { gesturePolicy: TapHandler.ReleaseWithinBounds; onTapped: cb.toggled(!cb.checked) }
        Accessible.role: Accessible.CheckBox
        Accessible.name: name
        Accessible.checked: checked
    }
    component MediaTile: Rectangle {
        id: tile
        property var item
        width: 108; height: 108; radius: 6
        color: root.soft
        border.width: 0.67; border.color: root.ui.pick("#F0F0F0", "#3D3D3D", "#FFFFFF")
        clip: true
        Image {
            anchors.fill: parent; anchors.margins: 0.67
            fillMode: Image.PreserveAspectCrop; asynchronous: true; smooth: true
            sourceSize: Qt.size(216, 216)
            source: { root.mainApi.emoticonsVersion; return tile.item ? root.mainApi.picture(tile.item.ams) : "" }
        }
        HoverHandler { id: th; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.openPicture(tile.item) }
        activeFocusOnTab: true
        Keys.onReturnPressed: root.openPicture(tile.item)
        Keys.onMenuPressed: root.popupMenu(tile.item, tileMore)
        Rectangle { anchors.fill: parent; color: "transparent"; border.width: tile.activeFocus ? 2 : 0; border.color: root.ui.text; radius: 6; z: 2 }
        RowButton { visible: th.hovered; x: 53; y: 76; width: 24; height: 23; icon: "share-20"; tip: qsTr("Share"); onClicked: root.act(tile.item, "Share") }
        RowButton { id: tileMore; visible: th.hovered; x: 79; y: 76; width: 24; height: 23; icon: "more-horizontal-20"; tip: qsTr("More options"); onClicked: root.popupMenu(tile.item, tileMore) }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Image shared by %1 on %2").arg(tile.item ? tile.item.by_name : "").arg(tile.item ? root.longDate(tile.item.shared) : "")
    }

    // Test harness hooks
    function stateForTest() {
        return { pill: pill, loading: loading, error: error, count: items.length, files: files.length, links: links.length, media: media.length,
                 shown: shownItems.length, empty: empty, menu: rowMenu.opened ? rowMenu.items.map(m => m.label) : [] }
    }
    function menuForTest(name) {
        const it = items.find(i => i.name === name)
        if (!it) return []
        menuItem = it; rowMenu.items = menuFor(it); rowMenu.x = 400; rowMenu.y = 200; rowMenu.open()
        return rowMenu.items.map(m => m.label)
    }
    function closeMenuForTest() { rowMenu.close() }
    function setFilterForTest(t) { filterInput.text = t }
    function openUploadForTest() { attach.openMenu(uploadButton) }
    function closeUploadForTest() { attach.closeMenu() }
}
