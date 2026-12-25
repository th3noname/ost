// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic
import "channel_files.mjs" as ChannelFilesJs
import QtQuick.Dialogs

// A channel's Shared tab, as Teams shows it: the channel's folder in the
// team's SharePoint library with a breadcrumb, Share, Copy link, Add
// shortcut to OneDrive and Create or upload, then Name, Modified and
// Modified By, or "This folder is empty".
Item {
    id: root
    /// The window's theme, filesBackend and backend (Main.qml's ids), named
    /// once so the code below and CreateFiles read them qualified.
    readonly property Theme ui: theme
    readonly property var filesApi: Backends.files
    readonly property var mainApi: Backends.core
    /// The team (group id) and channel (thread id) shown.
    property string teamId
    property string channelId
    property string channelName
    /// The backend's channel_files_json, parsed.
    property var reply: ({})
    property bool busy: false
    signal load(string teamId, string channelId, string driveId, string itemId)
    signal change(string op, string driveId, string itemId, string arg)

    /// The folders opened, from the channel's own: [{name, drive_id, id, web_url}].
    property var trail: []
    readonly property var here: trail.length ? trail[trail.length - 1] : null
    // Only an answer for this channel (a load) or the folder open here (a
    // change); another channel's late one is not shown (review H7c).
    readonly property bool replyHere: ChannelFilesJs.replyIsHere(reply, channelId, here)
    readonly property var items: replyHere ? (reply.items || []) : []
    property string error: ""

    function reset() { trail = []; error = ""; if (teamId && channelId) load(teamId, channelId, "", "") }
    onChannelIdChanged: reset()
    onVisibleChanged: if (visible && !trail.length) reset()
    onReplyChanged: {
        const r = reply || {}
        error = replyHere ? (r.error || "") : ""
        if (r.root && r.channel === channelId) trail = [{ name: r.root.name || channelName, drive_id: r.root.drive_id, id: r.root.id, web_url: r.root.web_url, sp_site: r.root.sp_site, sp_list: r.root.sp_list, sp_item: r.root.sp_item }]
    }
    function open(it) {
        if (it.is_folder) { trail = trail.concat([{ name: it.name, drive_id: it.drive_id, id: it.id, web_url: it.web_url, sp_site: it.sp_site, sp_list: it.sp_list, sp_item: it.sp_item }]); load(teamId, channelId, it.drive_id, it.id) }
        else if (it.web_url) root.filesApi.openFile(it.web_url, it.name, JSON.stringify(it))
    }
    function back(i) { trail = trail.slice(0, i + 1); load(teamId, channelId, here.drive_id, here.id) }
    function ago(t) {
        if (!t) return ""
        const d = new Date(t), s = (Date.now() - d) / 1000
        if (s < 60) return qsTr("Just now")
        if (s < 3600) return qsTr("%n minutes ago", "", Math.floor(s / 60))
        if (s < 86400) return qsTr("%n hours ago", "", Math.floor(s / 3600))
        if (s < 172800) return qsTr("Yesterday")
        return root.ui.fmtDate(d, "MMMM d")
    }

    Rectangle { anchors.fill: parent; color: root.ui.surface }

    // Breadcrumb and actions
    Row {
        id: crumbs
        x: 24; y: 14; height: 36; spacing: 6
        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "folder-20"; size: 20; color: root.ui.textStrong }
        Repeater {
            model: root.trail
            Row {
                id: crumb
                required property var modelData
                required property int index
                anchors.verticalCenter: parent.verticalCenter; spacing: 6
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "chevron-right-12"; size: 12; color: root.ui.textStrong }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    textFormat: Text.PlainText
                    text: crumb.modelData.name
                    font.family: root.ui.font; font.pixelSize: crumb.index === root.trail.length - 1 ? 20 : root.ui.base + 1
                    font.weight: crumb.index === root.trail.length - 1 ? Font.Bold : Font.Normal
                    color: root.ui.text
                    TapHandler { enabled: crumb.index < root.trail.length - 1; onTapped: root.back(crumb.index) }
                    HoverHandler { cursorShape: crumb.index < root.trail.length - 1 ? Qt.PointingHandCursor : Qt.ArrowCursor }
                }
            }
        }
    }
    Row {
        anchors { right: parent.right; rightMargin: 24 }
        y: 14; height: 36; spacing: 4
        ToolButton2 { icon: "share-20"; label: qsTr("Share"); enabled: !!root.here && !!root.here.sp_item; onClicked: driveShare.openFor({ site: root.here.sp_site, list: root.here.sp_list, item: root.here.sp_item }, root.here.name, root.here.kind) }
        // Copy link: OneDrive's "Link created" sheet for the folder shown, as
        // Teams' Shared tab opens it (testpc2, 2026-12-08).
        ToolButton2 { icon: "link-20"; label: qsTr("Copy link"); enabled: !!root.here && (!!root.here.sp_item || !!root.here.web_url); onClicked: actions.copyLinkFor(root.here) }
        // ··· More (Teams 26304's library commands, TASK-0638): Add
        // shortcut to OneDrive ▸, Forms, Download, Edit in grid view,
        // Export to Excel, Workflows, Integrate, Sync, Open in SharePoint,
        // Add Document Library.
        ToolButton2 {
            id: moreTools
            icon: "more-horizontal-20"; label: ""
            enabled: !!root.here
            onClicked: moreMenu.open()
            Accessible.name: qsTr("More")
            MenuPopup {
                id: moreMenu
                y: parent.height + 4; x: parent.width - width
                opener: moreTools
                items: [
                    { label: qsTr("Add shortcut to OneDrive"), icon: "arrow-up-right-20", enabled: !!root.here && !!root.here.sp_item,
                      submenu: [{ label: qsTr("Shortcuts"), icon: "ft-companyfolder-20" }, { label: qsTr("My files"), icon: "folder-20" }] },
                    { label: qsTr("Forms"), icon: "form-20" },
                    { label: qsTr("Download"), icon: "arrow-download-20" },
                    { label: qsTr("Edit in grid view"), icon: "table-20" },
                    { label: qsTr("Export to Excel"), icon: "table-arrow-up-20" },
                    { label: qsTr("Workflows"), icon: "flow-20" },
                    { label: qsTr("Integrate"), icon: "apps-list-20" },
                    { label: qsTr("Sync"), icon: "arrow-sync-20" },
                    { label: qsTr("Open in SharePoint"), icon: "open-20" },
                    { label: qsTr("Add Document Library"), icon: "add-20" }
                ]
                onSubPicked: (i, j) => root.addShortcut(j === 0 ? "shortcuts" : "myfiles")
                onPicked: i => root.more(i)
            }
        }
        Rectangle { width: 1; height: 20; anchors.verticalCenter: parent.verticalCenter; color: root.ui.dividerSoft }
        Rectangle {
            id: hcFill1
            width: cuRow.implicitWidth + 24; height: 32; radius: root.ui.radius
            anchors.verticalCenter: parent.verticalCenter
            color: cuh.hovered ? root.ui.brandHover : root.ui.brandFill
            opacity: root.here ? 1 : 0.5
            Row { id: cuRow; anchors.centerIn: parent; spacing: 6
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "add-20"; size: 18; color: root.ui.onFill(hcFill1, "white") }
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Create or upload"); color: root.ui.onFill(hcFill1, "white"); font.family: root.ui.font; font.pixelSize: root.ui.base; font.weight: Font.DemiBold }
            }
            HoverHandler { id: cuh; cursorShape: Qt.PointingHandCursor }
            TapHandler { enabled: !!root.here; onTapped: createMenu.open() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Create or upload")
            // Teams' Create or upload (CreateFiles.qml): Folder | Files
            // upload, Folder upload | the new file types | Edit New menu,
            // Add Template.
            MenuPopup {
                id: createMenu
                y: parent.height + 4; x: parent.width - width
                items: createFiles.items
                onPicked: i => createFiles.pick(i)
            }
        }
    }

    // The table
    Rectangle {
        id: table
        anchors { fill: parent; topMargin: 64; leftMargin: 16; rightMargin: 16; bottomMargin: 12 }
        radius: 6; color: root.ui.surface; border.color: root.ui.dividerSoft
        clip: true
        // Files dragged from the desktop onto the list upload here (Teams
        // shows no drop mark of its own: the system's copy cursor).
        DropArea {
            anchors.fill: parent
            enabled: !!root.here
            onEntered: drag => { if (!drag.hasUrls) drag.accepted = false; else drag.acceptProposedAction() }
            onDropped: drop => {
                const paths = drop.urls.map(u => u.toString()).filter(u => u.startsWith("file://")).map(u => decodeURIComponent(u.replace(/^file:\/\//, "")))
                if (!paths.length) return
                root.uploadPaths(paths)
                drop.acceptProposedAction()
            }
        }
        readonly property real wName: Math.max(240, width * 0.42)
        Row {
            id: head
            x: 0; y: 6; height: 40
            Item { width: 64; height: 40; FluentIcon { anchors.centerIn: parent; name: "document-20"; size: 18; color: root.ui.textStrong } }
            HeadCell { width: table.wName; label: qsTr("Name") }
            HeadCell { width: 180; label: qsTr("Modified") }
            HeadCell { width: 200; label: qsTr("Modified By") }
        }
        Rectangle { x: 16; y: head.y + head.height; width: parent.width - 32; height: 1; color: root.ui.dividerSoft }
        ListView {
            anchors { top: head.bottom; topMargin: 1; left: parent.left; right: parent.right; bottom: parent.bottom }
            clip: true
            model: root.items
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            delegate: Rectangle {
                id: frow
                required property var modelData
                width: ListView.view.width; height: 48
                color: fh.hovered ? root.ui.rowHover : "transparent"
                Row {
                    height: parent.height
                    Item { width: 64; height: parent.height; FluentIcon { anchors.centerIn: parent; name: frow.modelData.is_folder ? "folder-20-filled" : "document-20"; size: 20; color: root.ui.onFill(frow, frow.modelData.is_folder ? root.ui.hc("#C19C00", "#FFFFFF") : root.ui.textSecondary) } }
                    Cell { width: table.wName; text: frow.modelData.name; strong: true }
                    Cell { width: 180; text: root.ago(frow.modelData.modified) }
                    Cell { width: 200; text: frow.modelData.modified_by }
                }
                Rectangle {
                    id: moreButton
                    visible: fh.hovered || actions.item === frow.modelData && actions.menuOpen
                    anchors.right: parent.right; anchors.rightMargin: 16; anchors.verticalCenter: parent.verticalCenter
                    width: 32; height: 32; radius: root.ui.radius
                    color: mh.hovered ? root.ui.hc(root.ui.pane, root.ui.hcHighlight) : "transparent"
                    FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: root.ui.onFill(moreButton, root.ui.textStrong) }
                    HoverHandler { id: mh; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: actions.popup(frow.modelData, moreButton, 0, moreButton.height) }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("More options for %1").arg(frow.modelData.name)
                }
                TapHandler {
                    acceptedButtons: Qt.RightButton
                    onTapped: (ev) => actions.popup(frow.modelData, frow, ev.position.x, ev.position.y)
                }
                HoverHandler { id: fh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onDoubleTapped: root.open(frow.modelData); onTapped: if (frow.modelData.is_folder) root.open(frow.modelData) }
                Accessible.role: Accessible.Button
                Accessible.name: (modelData.is_folder ? qsTr("Folder %1") : qsTr("File %1")).arg(modelData.name)
            }
        }
        Column {
            id: emptyState
            visible: !root.busy && !root.error && root.items.length === 0 && !!root.here
            anchors.centerIn: parent
            spacing: 12
            Text { anchors.horizontalCenter: parent.horizontalCenter; text: qsTr("This folder is empty"); font.family: root.ui.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: root.ui.text }
            FluentIcon { anchors.horizontalCenter: parent.horizontalCenter; name: "folder-20"; size: 96; color: root.ui.brandTint }
        }
        Text {
            visible: !!root.error
            anchors.centerIn: parent
            textFormat: Text.PlainText
            text: root.error
            font.family: root.ui.font; font.pixelSize: root.ui.base; color: root.ui.danger
        }
        BusyIndicator { anchors.centerIn: parent; running: root.busy; visible: root.busy }
    }

    FileDialog {
        id: uploadPicker
        title: qsTr("Upload files")
        fileMode: FileDialog.OpenFiles
        onAccepted: root.uploadPaths(selectedFiles.map(u => decodeURIComponent(u.toString().replace(/^file:\/\//, ""))))
    }
    // Create or upload ▸ Folder upload: a folder and all in it.
    FolderDialog {
        id: folderUploadPicker
        title: qsTr("Upload folder")
        onAccepted: root.uploadPaths([decodeURIComponent(selectedFolder.toString().replace(/^file:\/\//, ""))])
    }
    /// Upload local files and folders into the folder shown, with Teams'
    /// notice and bar ("Uploading <name> to <folder>"); it reloads when done.
    function uploadPaths(paths) {
        if (!root.here || !paths.length) return
        uploadFolderId = root.here.id
        root.filesApi.uploadTo(root.uploadTag, root.here.drive_id, root.here.id, paths.join("\n"))
    }
    property string uploadFolderId: ""
    /// This view's uploads (a pop-out's notices stay in the pop-out).
    readonly property string uploadTag: "channel-" + Math.floor(Math.random() * 1e9)
    Connections {
        target: root.filesApi
        function onDriveUploadProgress(json) {
            let p = null
            try { p = JSON.parse(json) } catch (e) { return }
            if (p.tag !== root.uploadTag) return
            const t = root.trail.find(f => f.id === p.folder_id)
            actions.uploadNotice(p, t ? t.name : root.channelName)
            if (p.state !== "progress" && root.here && root.here.id === p.folder_id) root.load(root.teamId, root.channelId, root.here.drive_id, root.here.id)
        }
    }
    /// The folder shown as a Files item (Download's zip, Forms).
    function hereItem() {
        const h = root.here
        return h ? { id: h.id, drive_id: h.drive_id, name: h.name, is_folder: true, web_url: h.web_url || "", sp_site: h.sp_site || "", sp_list: h.sp_list || "", sp_item: h.sp_item || "" } : null
    }
    /// ··· More's commands. Download zips the folder and Forms makes a form
    /// for the library, as in Teams; Edit in grid view, Export to Excel,
    /// Workflows, Integrate and Add Document Library are SharePoint's own
    /// pages for the library, so they open it in SharePoint; Sync needs
    /// OneDrive's sync app, which has no Linux version.
    function more(i) {
        const h = root.here
        if (!h) return
        if (i === 1) createFiles.act("forms")
        else if (i === 2) actions.zip([root.hereItem()])
        else if (i === 7) actions.notice("error", qsTr("Sync isn't available"), qsTr("OneDrive's sync app doesn't run on this device."))
        else if (i >= 3 && h.web_url) root.mainApi.openExternal(h.web_url)
    }
    // Create or upload's new files (TASK-0638).
    CreateFiles {
        id: createFiles
        channel: true
        ui: root.ui; filesApi: root.filesApi; mainApi: root.mainApi
        folder: root.here ? { drive_id: root.here.drive_id, id: root.here.id } : null
        folderUrl: root.here && root.here.web_url ? root.here.web_url : ""
        onNewFolder: folderDialog.open()
        onUploadFiles: uploadPicker.open()
        onUploadFolder: folderUploadPicker.open()
        onCreated: if (root.here) root.load(root.teamId, root.channelId, root.here.drive_id, root.here.id)
        onNotice: (state, title, detail) => actions.notice(state, title, detail)
    }
    Popup {
        id: folderDialog
        // (No meeting's people: a folder; what is typed in it stays when a
        // meeting's masking tightens. TASK-0642.)
        property bool keepOnMasking: true
        anchors.centerIn: parent
        width: 380; padding: 24; modal: true
        onOpened: { folderName.text = ""; folderName.forceActiveFocus() }
        background: Rectangle { radius: 8; color: root.ui.menu; border.color: root.ui.dividerSoft }
        contentItem: Column {
            spacing: 14
            Text { text: qsTr("Create a folder"); font.family: root.ui.font; font.pixelSize: 18; font.weight: Font.Bold; color: root.ui.text }
            Rectangle {
                width: 332; height: 32; radius: root.ui.radius
                color: root.ui.input; border.color: folderName.activeFocus ? root.ui.brand : root.ui.stroke
                TextInput {
                    id: folderName
                    x: 10; width: parent.width - 20; anchors.verticalCenter: parent.verticalCenter
                    font.family: root.ui.font; font.pixelSize: root.ui.base; color: root.ui.text; clip: true
                    Text { visible: !folderName.text; text: qsTr("Folder name"); color: root.ui.textTertiary; font: folderName.font }
                    Keys.onReturnPressed: folderDialog.done()
                    Accessible.name: qsTr("Folder name")
                }
            }
            Row {
                spacing: 8; layoutDirection: Qt.RightToLeft; width: 332
                Rectangle {
                    id: hcFill2
                    width: 90; height: 32; radius: root.ui.radius; color: root.ui.brandFill
                    Text { anchors.centerIn: parent; text: qsTr("Create"); color: root.ui.onFill(hcFill2, "white"); font.family: root.ui.font; font.pixelSize: root.ui.base; font.weight: Font.DemiBold }
                    TapHandler { onTapped: folderDialog.done() }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Create")
                }
                Rectangle {
                    width: 90; height: 32; radius: root.ui.radius; color: root.ui.input; border.color: root.ui.stroke
                    Text { anchors.centerIn: parent; text: qsTr("Cancel"); color: root.ui.text; font.family: root.ui.font; font.pixelSize: root.ui.base }
                    TapHandler { onTapped: folderDialog.close() }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Cancel")
                }
            }
        }
        function done() {
            if (!folderName.text.trim()) return
            root.change("folder", root.here.drive_id, root.here.id, folderName.text.trim())
            close()
        }
    }
    component ToolButton2: Rectangle {
        id: tb
        property string icon
        property string label
        property bool chevron: false
        signal clicked()
        width: tbRow.implicitWidth + 16; height: 32; radius: root.ui.radius
        anchors.verticalCenter: parent ? parent.verticalCenter : undefined
        color: tbh.hovered && enabled ? root.ui.rowHover : "transparent"
        opacity: enabled ? 1 : 0.45
        Row { id: tbRow; anchors.centerIn: parent; spacing: 6
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: tb.icon; size: 18; color: root.ui.onFill(tb, root.ui.textStrong) }
            Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: tb.label; font.family: root.ui.font; font.pixelSize: root.ui.base; color: root.ui.onFill(tb, root.ui.text) }
            FluentIcon { visible: tb.chevron; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 12; color: root.ui.onFill(tb, root.ui.textStrong) }
        }
        HoverHandler { id: tbh; cursorShape: tb.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor }
        TapHandler { enabled: tb.enabled; onTapped: tb.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: label
    }
    component HeadCell: Item {
        property string label
        height: 40
        Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: parent.label; font.family: root.ui.font; font.pixelSize: root.ui.base; font.weight: Font.DemiBold; color: root.ui.text }
    }
    component Cell: Item {
        property alias text: t.text
        property bool strong: false
        height: 48
        Text { id: t; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; width: parent.width - 12; elide: Text.ElideRight; font.family: root.ui.font; font.pixelSize: root.ui.base; color: parent.strong ? root.ui.text : root.ui.textStrong }
    }

    // Test harness hooks
    function emptyShownForTest() { return emptyState.visible + " " + emptyState.width + "x" + emptyState.height }
    /// Add this folder as a shortcut in your OneDrive's Shortcuts or My
    /// files (the backend reports "Added 1 shortcut to … in OneDrive" or
    /// why not).
    function addShortcut(place) {
        if (!root.here) return
        root.change("shortcut", root.here.drive_id, root.here.id, JSON.stringify({
            place: place, name: root.here.name, site: root.here.sp_site, list: root.here.sp_list, item: root.here.sp_item }))
    }
    // Create or upload and ··· More (TASK-0638).
    function createMenuForTest() { createMenu.open(); return createFiles.items.map(i => i.separator ? "|" : i.label) }
    function moreMenuForTest() { moreMenu.open(); return moreMenu.items.map(i => i.label) }
    function closeMenusForTest() { createMenu.close(); moreMenu.close() }
    function createForTest(key) { createMenu.close(); createFiles.act(key) }
    function createFilesForTest() { return createFiles }
    function noticeForTest() { return actions.stateForTest().toast }
    function uploadForTest(paths) { root.uploadPaths(paths) }
    function newFolderForTest(name) { root.change("folder", root.here.drive_id, root.here.id, name) }
    function deleteForTest(name) { const it = root.items.find(i => i.name === name); if (it) root.change("delete", root.here.drive_id, root.here.id, it.id); return !!it }
    function copyLinkForTest() { actions.copyLinkFor(root.here) }
    function copyLinkStateForTest() { return actions.copyLinkStateForTest() }
    function shareForTest() { driveShare.openFor({ site: root.here.sp_site, list: root.here.sp_list, item: root.here.sp_item }, root.here.name, root.here.kind) }
    // OneDrive's share dialog (Share), as Teams opens it.
    OneDriveShare { id: driveShare }
    // An item's More actions (Teams' Files context menu), dialogs and notices.
    FileActions {
        id: actions
        anchors.fill: parent
        folder: root.here ? { drive_id: root.here.drive_id, item_id: root.here.id } : { drive_id: "-", item_id: "-" }
        onChanged: if (root.here) root.load(root.teamId, root.channelId, root.here.drive_id, root.here.id)
        onDeleteItem: it => root.change("delete", root.here.drive_id, root.here.id, it.id)
        onFavoriteItem: (it, on) => Backends.files.driveFavorite(it.drive_id, it.id, on)
        onDownloadItem: it => Backends.files.driveDownload(JSON.stringify(it))
    }
}
