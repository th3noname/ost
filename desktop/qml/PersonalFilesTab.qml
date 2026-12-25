// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic
import QtQuick.Dialogs

// A personal account's chat Files tab, as Teams free draws it (measured on
// teams.live.com as OST Personal 1, 2026-11-28): the chat's files from
// Teams' message search (msgsearch v3, 50 at a time).
// - Empty: Teams' folder-files illustration (256), "Share files in this
//   chat" (16/22 semibold), "When you upload files to this files tab, they
//   will show up in chat." (14/20) and a primary Upload button.
// - Otherwise an Upload button (outline, 32 tall, 30 in and 17 down), then
//   the list: a 40 tall header (select all, the type column, Name, "Shared
//   on" with its down arrow, "Sent by") and 42 tall rows (a checkbox on
//   hover or when selected, the type glyph, the name, More options on
//   hover, the time, the sender). Clicking a row opens the file in the
//   browser; its menu has Open in Browser, Download and Copy link.
// - With a selection, Upload gives way to Open (Open in Browser), Copy link
//   and Download, and "N selected" with a clear button at the end.
// Upload posts the picked files to the chat, as Teams does ("they will show
// up in chat"). Checked again in a group chat on teams.live.com
// (2026-11-29, TASK-0387): Upload opens a menu under the button, Attach
// cloud files (OneDrive's picker; the picked files go at once) and Upload
// from this device. Each file goes to the chat as a message of its own; a
// name already in your Microsoft Teams Chat Files stops at "This file
// already exists" ("Looks like you recently shared this file in Teams",
// the file, Upload a copy and Replace): a copy is named "name (1).ext".
Item {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    property string chatId: ""
    property var stamp: t => t
    signal toastRequested(var data)

    property var files: []
    property bool loading: false
    property bool loaded: false
    property var selected: ({})
    readonly property var selectedFiles: files.filter(f => !!selected[keyOf(f)])
    readonly property string tag: "pfiles-" + Math.floor(Math.random() * 1e9) + ":"
    function keyOf(f) { return f.message_id + "|" + (f.share_url || f.object_url || f.name) }
    function load() {
        if (!chatId) return
        loading = true
        Backends.files.driveAction(tag + "personal_files", "{}", JSON.stringify({ chat: chatId }))
    }
    onChatIdChanged: { files = []; selected = ({}); loaded = false; load() }
    Component.onCompleted: load()
    /// An upload from this tab failed: the sender's OneDrive is full
    /// (Teams free's storage banner, here since the tab has no compose box).
    property bool storageFull: false
    Connections {
        target: Backends.files
        function onDriveActionDone(op, result, error) {
            if (op === "personal-storage-full") { if (JSON.parse(result || "{}").chat === root.chatId) root.storageFull = true; return }
            if (op === root.tag + "personal_tab_upload" || op === root.tag + "personal_tab_cloud") { root.uploadDone(op, result, error); return }
            if (op !== root.tag + "personal_files") return
            root.loading = false
            root.loaded = true
            if (error) { console.warn("personal files:", error); return }
            const v = JSON.parse(result)
            if (v.chat !== root.chatId) return
            root.files = v.files || []
        }
    }
    // The search finds a message a moment after it is sent: read the list
    // again after the chat's messages change (a sent or arrived file).
    Timer { id: reloadSoon; interval: 4000; onTriggered: root.load() }
    property int messageCount: 0
    onMessageCountChanged: if (loaded) reloadSoon.restart()

    function attachment(f) {
        return { name: f.name, file_type: f.file_type, object_url: f.object_url, share_url: f.share_url, item_id: "", location: "", site_url: f.site_url || "" }
    }
    function act(f, what) {
        if (what === "open") Backends.core.openExternal(f.share_url || f.object_url)
        else if (what === "download") Backends.files.downloadFile(JSON.stringify(attachment(f)))
        else if (what === "copy") { Backends.core.copyText(f.share_url || f.object_url); root.toastRequested({ text: qsTr("Link copied"), intent: "success" }) }
    }
    function toggle(f) { const m = Object.assign({}, selected); if (m[keyOf(f)]) delete m[keyOf(f)]; else m[keyOf(f)] = true; selected = m }
    function typeIcon(t) {
        const k = String(t || "").toLowerCase()
        return ["png", "jpg", "jpeg", "gif", "bmp", "webp", "heic"].indexOf(k) >= 0 ? "image-20"
             : root.isVideo(k) ? "ft-video-32" : "document-20"
    }
    // (Teams free draws a video as the file type's purple play icon.)
    function isVideo(k) { return ["mp4", "mov", "avi", "mkv", "webm", "wmv", "m4v"].indexOf(String(k || "").toLowerCase()) >= 0 }

    FileDialog {
        id: uploadDialog
        title: qsTr("Upload")
        fileMode: FileDialog.OpenFiles
        onAccepted: {
            const paths = selectedFiles.map(u => decodeURIComponent(u.toString().replace(/^file:\/\//, "")))
            if (!paths.length) return
            root.upload(paths)
        }
    }
    // To this tab's own chat (a chat window's tab too, not the main
    // window's open chat), one file after another; a taken name waits for
    // the conflict dialog's answer.
    // Each file keeps the chat it was picked in, and the tab stays loaded
    // while any is on its way (`busy`), so leaving the tab or the chat
    // doesn't drop or misroute them.
    property var queue: []         // [{path, chat}]
    property string uploading: ""
    property string uploadChat: ""
    readonly property bool busy: uploading.length > 0 || queue.length > 0 || conflictDialog.opened
    function upload(paths) { root.storageFull = false; root.queue = root.queue.concat(paths.map(p => ({ path: p, chat: root.chatId }))); if (!root.uploading) root.next() }
    function next() {
        if (!root.queue.length) { root.uploading = ""; reloadSoon.restart(); return }
        const q = root.queue[0]
        root.queue = root.queue.slice(1)
        root.send(q.path, "fail", q.chat)
    }
    function send(path, mode, chat) {
        root.uploading = path
        root.uploadChat = chat || root.uploadChat || root.chatId
        Backends.files.driveAction(tag + "personal_tab_upload", "{}", JSON.stringify({ chat: root.uploadChat, path: path, mode: mode }))
    }
    function uploadDone(op, result, error) {
        const v = result ? JSON.parse(result) : {}
        if (op.endsWith("personal_tab_cloud")) {
            if (error) root.toastRequested({ text: qsTr("Couldn't attach the file. Please try again."), intent: "error" })
            reloadSoon.restart()
            return
        }
        if (error) { console.warn("personal tab upload:", error); root.toastRequested({ text: qsTr("Couldn't upload the file. Please try again."), intent: "error" }); root.next(); return }
        if (v.storage_full) { root.storageFull = true; root.queue = []; root.uploading = ""; return }
        if (v.conflict) { conflictDialog.name = v.conflict; conflictDialog.path = v.path; conflictDialog.open(); return }
        root.next()
    }
    function uploadForTest(paths) { root.upload(paths) }
    function conflictForTest() { return conflictDialog.opened ? { name: conflictDialog.name } : null }
    function answerConflictForTest(mode) { conflictDialog.answer(mode) }
    function uploadMenuForTest() { return uploadMenu }
    // Upload's menu (Teams free's: under the button, its start at the
    // button's).
    MenuPopup {
        id: uploadMenu
        items: [{ act: "cloud", label: qsTr("Attach cloud files"), icon: "cloud-20" }, { act: "device", label: qsTr("Upload from this device"), icon: "arrow-upload-20" }]
        onPicked: i => { if (items[i].act === "cloud") cloudPicker.open(); else uploadDialog.open() }
        function popupUnder(anchor) { const p = anchor.mapToItem(root, 0, anchor.height + 4); x = p.x; y = p.y; open() }
    }
    PersonalCloudPicker {
        id: cloudPicker
        onAttached: files => Backends.files.driveAction(root.tag + "personal_tab_cloud", "{}", JSON.stringify({ chat: root.chatId, files: files.map(f => ({ id: f.id || "", drive_id: f.drive_id || "" })) }))
    }
    // "This file already exists" (teams.live.com, 2026-11-29): the title
    // with Close, "Looks like you recently shared this file in Teams", the
    // file (its glyph and name, semibold), then Upload a copy and Replace.
    Popup {
        id: conflictDialog
        property string name: ""
        property string path: ""
        property bool answered: false
        parent: Overlay.overlay
        anchors.centerIn: Overlay.overlay
        modal: true; focus: true
        padding: 0
        width: Math.min(910, (parent ? parent.width : 1000) - 48)
        height: 217
        closePolicy: Popup.CloseOnEscape
        background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
        Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }
        onAboutToShow: answered = false
        // Close (or Esc) skips this file.
        onClosed: if (!answered) root.next()
        function answer(mode) { answered = true; close(); root.send(path, mode, root.uploadChat) }
        Text {
            x: 32; y: 26; width: parent.width - 32 - 64
            text: qsTr("This file already exists")
            elide: Text.ElideRight
            font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold
            color: root.th.text
        }
        Rectangle {
            id: cdClose
            x: parent.width - 24 - 32; y: 24; width: 32; height: 32; radius: 4
            color: cdCloseHover.hovered ? root.th.menuHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(cdClose, root.th.textStrong) }
            HoverHandler { id: cdCloseHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: conflictDialog.close() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Close")
        }
        Text {
            x: 32; y: 66
            text: qsTr("Looks like you recently shared this file in Teams")
            font.family: root.th.font; font.pixelSize: 14
            color: root.th.text
        }
        Row {
            x: 32; y: 102; spacing: 16
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 20; name: root.isVideo(conflictDialog.name.split(".").pop()) ? "ft-video-32" : "document-20"; color: root.th.textSecondary }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                width: conflictDialog.width - 32 - 36 - 32
                textFormat: Text.PlainText
                text: conflictDialog.name
                elide: Text.ElideMiddle
                font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                color: root.th.text
            }
        }
        Row {
            anchors.right: parent.right; anchors.rightMargin: 32
            y: 153; spacing: 8
            Repeater {
                model: [{ mode: "copy", label: qsTr("Upload a copy"), primary: false }, { mode: "replace", label: qsTr("Replace"), primary: true }]
                Rectangle {
                    id: cdb
                    required property var modelData
                    width: Math.max(96, cdbText.implicitWidth + 40); height: 32; radius: 4
                    color: modelData.primary ? (cdbHover.hovered ? root.th.brandHover : root.th.brandFill) : (cdbHover.hovered ? root.th.menuHover : root.th.surface)
                    border.color: modelData.primary ? "transparent" : root.th.stroke; border.width: 0.67
                    Text { id: cdbText; anchors.centerIn: parent; textFormat: Text.PlainText; text: cdb.modelData.label; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                        color: root.th.onFill(cdb, cdb.modelData.primary ? root.th.textOnBrand : root.th.text) }
                    HoverHandler { id: cdbHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: conflictDialog.answer(cdb.modelData.mode) }
                    Accessible.role: Accessible.Button
                    Accessible.name: cdb.modelData.label
                }
            }
        }
    }
    function stateForTest() { return { loaded: loaded, files: files.map(f => f.name), selected: selectedFiles.map(f => f.name) } }

    Rectangle { anchors.fill: parent; color: root.th.surface }

    // Empty.
    Column {
        visible: root.loaded && root.files.length === 0
        anchors.centerIn: parent
        spacing: 0
        Image {
            anchors.horizontalCenter: parent.horizontalCenter
            width: 256; height: 256
            source: { Backends.core.emoticonsVersion; return Backends.core.picture("https://tflteams.public.onecdn.static.microsoft/evergreen-assets/illustrations/v2/folder-files-" + (root.th.dark || root.th.highContrast ? "d" : "l") + "-standard.svg") }
            sourceSize: Qt.size(256, 256)
            asynchronous: true
        }
        Item { width: 1; height: 12 }
        Text { anchors.horizontalCenter: parent.horizontalCenter; text: qsTr("Share files in this chat"); font.family: root.th.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: root.th.text }
        Item { width: 1; height: 8 }
        Text { anchors.horizontalCenter: parent.horizontalCenter; text: qsTr("When you upload files to this files tab, they will show up in chat."); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
        Item { width: 1; height: 96 }
        Rectangle {
            id: emptyUpload
            anchors.horizontalCenter: parent.horizontalCenter
            width: emptyRow.implicitWidth + 24; height: 32; radius: 4
            color: euHover.hovered ? root.th.brandHover : root.th.brandFill
            Row {
                id: emptyRow
                anchors.centerIn: parent
                spacing: 6
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 20; name: "arrow-upload-20"; color: root.th.textOnBrand }
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Upload"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.textOnBrand }
            }
            HoverHandler { id: euHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: uploadMenu.popupUnder(emptyUpload) }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Upload")
        }
    }

    // The command bar.
    Item {
        id: bar
        visible: root.files.length > 0
        x: 0; y: 0; width: parent.width; height: 66
        Rectangle {
            id: barUpload
            visible: root.selectedFiles.length === 0
            x: 30; y: 17; width: upRow.implicitWidth + 24; height: 32; radius: 4
            color: upHover.hovered ? root.th.menuHover : root.th.surface
            border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 1
            Row {
                id: upRow
                anchors.centerIn: parent
                spacing: 6
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 20; name: "arrow-upload-20"; color: root.th.text }
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Upload"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text }
            }
            HoverHandler { id: upHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: uploadMenu.popupUnder(barUpload) }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Upload")
        }
        Row {
            visible: root.selectedFiles.length > 0
            x: 12; y: 10; height: 32
            spacing: 4
            BarAction { id: openAction; icon: "document-20"; label: qsTr("Open"); chevron: true; onClicked: openMenu.popup(openAction, 0, openAction.height + 4) }
            BarAction { icon: "link-20"; label: qsTr("Copy link"); onClicked: if (root.selectedFiles.length) root.act(root.selectedFiles[0], "copy") }
            BarAction { icon: "arrow-download-20"; label: qsTr("Download"); onClicked: root.selectedFiles.forEach(f => root.act(f, "download")) }
        }
        Row {
            visible: root.selectedFiles.length > 0
            anchors.right: parent.right; anchors.rightMargin: 14
            y: 10; height: 32
            spacing: 6
            Rectangle {
                width: 28; height: 28; radius: 4; anchors.verticalCenter: parent.verticalCenter
                color: clrHover.hovered ? root.th.menuHover : "transparent"
                FluentIcon { anchors.centerIn: parent; size: 16; name: "dismiss-16"; color: root.th.textSecondary }
                HoverHandler { id: clrHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.selected = ({}) }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Clear selection")
            }
            Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: qsTr("%1 selected").arg(root.selectedFiles.length); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
        }
    }
    MenuPopup {
        id: openMenu
        items: [{ act: "open", label: qsTr("Open in Browser"), icon: "globe-20" }]
        onPicked: i => { if (root.selectedFiles.length) root.act(root.selectedFiles[0], "open") }
        function popup(anchor, dx, dy) { const p = anchor.mapToItem(root, dx, dy); x = p.x; y = p.y; open() }
    }

    // The columns as room allows: Sent by goes first, then Shared on, so
    // the name keeps at least ~200 px.
    readonly property bool showSent: width >= 760
    readonly property bool showShared: width >= 560
    readonly property real sentX: showSent ? width - 232 : width
    readonly property real sharedX: showShared ? (showSent ? width - 431 : width - 200) : width - 14
    // The header.
    Item {
        id: head
        visible: root.files.length > 0
        y: 66; width: parent.width; height: 40
        Check { x: 22; anchors.verticalCenter: parent.verticalCenter; checked: root.files.length > 0 && root.selectedFiles.length === root.files.length
            onToggled: { const m = {}; if (!checked) for (const f of root.files) m[root.keyOf(f)] = true; root.selected = m } }
        FluentIcon { x: 96; anchors.verticalCenter: parent.verticalCenter; size: 16; name: "document-16"; color: root.th.textSecondary }
        Text { x: 172; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Name"); font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
        Row {
            visible: root.showShared
            x: root.sharedX; anchors.verticalCenter: parent.verticalCenter
            spacing: 2
            Text { text: qsTr("Shared on"); font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 12; name: "arrow-down-12"; color: root.th.textSecondary }
        }
        Text { visible: root.showSent; x: root.sentX; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Sent by"); font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
        Rectangle { y: parent.height - 1; width: parent.width - 14; height: 1; color: root.th.divider }
    }
    ListView {
        id: list
        visible: root.files.length > 0
        y: 106; width: parent.width; height: parent.height - y
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        model: root.files
        delegate: Rectangle {
            id: row
            required property var modelData
            readonly property bool sel: !!root.selected[root.keyOf(modelData)]
            width: list.width - 14; height: 42
            color: sel ? root.th.pick("#EBEBEB", "#3D3D3D", "#000000") : rowHover.hovered ? root.th.rowHover : "transparent"
            Check { visible: row.sel || rowHover.hovered; x: 22; anchors.verticalCenter: parent.verticalCenter; checked: row.sel; onToggled: root.toggle(row.modelData) }
            FluentIcon { x: 94; anchors.verticalCenter: parent.verticalCenter; size: root.isVideo(row.modelData.file_type) ? 24 : 20; name: root.typeIcon(row.modelData.file_type); color: root.th.textSecondary }
            Text {
                x: 172; anchors.verticalCenter: parent.verticalCenter
                width: root.sharedX - 172 - 44
                textFormat: Text.PlainText
                text: row.modelData.name; elide: Text.ElideMiddle
                font.family: root.th.font; font.pixelSize: 14; color: root.th.text
            }
            Rectangle {
                id: more
                visible: rowHover.hovered || row.sel
                x: root.sharedX - 29 - 14; anchors.verticalCenter: parent.verticalCenter
                width: 30; height: 30; radius: 4
                color: moreHover.hovered ? root.th.menuHover : "transparent"
                FluentIcon { anchors.centerIn: parent; size: 20; name: "more-horizontal-20"; color: root.th.brand }
                HoverHandler { id: moreHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { rowMenu.file = row.modelData; const p = more.mapToItem(root, 0, more.height + 4); rowMenu.x = p.x; rowMenu.y = p.y; rowMenu.open() } }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("More options")
            }
            Text { visible: root.showShared; x: root.sharedX + 10; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: stamp(row.modelData.time); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
            Text { visible: root.showSent; x: root.sentX + 10; anchors.verticalCenter: parent.verticalCenter; width: parent.width - x - 8; elide: Text.ElideRight
                textFormat: Text.PlainText
                text: row.modelData.sender; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
            Rectangle { y: parent.height - 1; width: parent.width; height: 1; color: root.th.divider }
            HoverHandler { id: rowHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.act(row.modelData, "open") }
            Accessible.role: Accessible.Row
            Accessible.name: row.modelData.name
        }
    }
    MenuPopup {
        id: rowMenu
        property var file: null
        items: [{ act: "open", label: qsTr("Open in Browser"), icon: "globe-20" }, { act: "download", label: qsTr("Download"), icon: "arrow-download-20" },
                { act: "copy", label: qsTr("Copy link"), icon: "link-20" }]
        onPicked: i => { if (file) root.act(file, items[i].act) }
    }
    BusyIndicator { anchors.centerIn: parent; running: root.loading && !root.loaded; visible: running }

    // "Attachment storage is full", with Manage and Get more storage, as
    // the compose box shows it.
    Rectangle {
        id: storageBanner
        visible: root.storageFull
        z: 5
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 16 }
        height: 44; radius: 6
        color: root.th.pick("#FDF3F4", "#3E1F25", "#000000")
        border.color: root.th.pick("#EEACB2", "#6E0811", "#FFFFFF"); border.width: 0.67
        Row {
            x: 12; height: parent.height; spacing: 8
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 20; name: "error-circle-20-filled"; color: root.th.pick("#C4314B", "#E73550", "#FFFFFF") }
            Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Attachment storage is full"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text }
        }
        Row {
            anchors.right: parent.right; anchors.rightMargin: 12; height: parent.height; spacing: 8
            Repeater {
                model: [{ key: "manage", label: qsTr("Manage") }, { key: "more", label: qsTr("Get more storage") }]
                Rectangle {
                    id: sb
                    required property var modelData
                    anchors.verticalCenter: parent.verticalCenter
                    width: sbl.implicitWidth + 16; height: 24; radius: 4
                    color: sbh.hovered ? root.th.menuHover : "transparent"
                    border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
                    Text { id: sbl; anchors.centerIn: parent; textFormat: Text.PlainText; text: sb.modelData.label; font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.th.text }
                    HoverHandler { id: sbh; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: Backends.core.openExternal(sb.modelData.key === "manage" ? "https://onedrive.live.com/?gologin=true" : "https://aka.ms/GetMoreStorage") }
                    Accessible.role: Accessible.Button
                    Accessible.name: sb.modelData.label
                }
            }
        }
        Accessible.role: Accessible.AlertMessage
        Accessible.name: qsTr("Attachment storage is full")
    }

    component BarAction: Rectangle {
        id: ba
        property string icon
        property string label
        property bool chevron: false
        signal clicked()
        width: baRow.implicitWidth + 16; height: 32; radius: 4
        color: baHover.hovered ? root.th.menuHover : "transparent"
        Row {
            id: baRow
            anchors.centerIn: parent
            spacing: 6
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 20; name: ba.icon; color: root.th.text }
            Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: ba.label; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
            FluentIcon { visible: ba.chevron; anchors.verticalCenter: parent.verticalCenter; size: 16; name: "chevron-down-16"; color: root.th.text }
        }
        HoverHandler { id: baHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: ba.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: ba.label
    }
    component Check: Rectangle {
        id: ck
        property bool checked: false
        signal toggled()
        width: 20; height: 20; radius: 4
        color: checked ? root.th.brandFill : "transparent"
        border.color: checked ? root.th.brand : root.th.textSecondary; border.width: 1
        FluentIcon { visible: ck.checked; anchors.centerIn: parent; size: 16; name: "checkmark-16"; color: root.th.textOnBrand }
        TapHandler { onTapped: ck.toggled() }
        Accessible.role: Accessible.CheckBox
        Accessible.checked: ck.checked
        Accessible.name: qsTr("Select")
    }
}
