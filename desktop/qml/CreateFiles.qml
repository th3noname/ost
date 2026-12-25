// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls.Basic

// Create or upload's menu and new files, as Teams' Files apps (TASK-0638,
// docs/spec/file-actions.md "Create or upload"; measured in Teams 26304 on
// testpc1, 2026-12-09):
// - the menu: Folder | Files upload, Folder upload | Word document, Excel
//   workbook, PowerPoint presentation, OneNote notebook, Forms survey,
//   Visio drawing, Markdown document, Text document, Link; a channel's
//   library adds | Edit New menu, Add Template;
// - OneDrive names a new Office file first (its "Word document" dialog:
//   "Enter your new name", the extension after the box, Create), a
//   channel's library makes it at once and SharePoint names it
//   (Document.docx); either way it opens as Teams opens files;
// - Text and Markdown documents take a name in both (OneDrive's dialog
//   titles: "Plain text document", Markdown's is left blank in Teams;
//   OST titles it "Markdown document");
// - Link: "Add shortcut" (Enter URL, Name filled with the address's host);
// - Forms survey opens Microsoft Forms' new form in the browser.
// A refusal shows SharePoint's own message in red under the name, and
// Create stays off until the name changes.
Item {
    id: root
    /// A channel's library (else OneDrive).
    property bool channel: false
    /// The folder new files go in: {drive_id, id}.
    property var folder: null
    /// The folder's address (Edit New menu and Add Template open the
    /// library in SharePoint, where they live).
    property string folderUrl
    // (Each instance its own: the main window's and a pop-out's.)
    readonly property string tag: (channel ? "chcreate-" : "odcreate-") + Math.floor(Math.random() * 1e9) + ":"
    /// The window's theme, filesBackend and backend, given by the view
    /// (Main.qml's ids, so this file names them qualified).
    property var ui: null
    property var filesApi: null
    property var mainApi: null
    signal newFolder()
    signal uploadFiles()
    signal uploadFolder()
    /// A file was made (the view reloads).
    signal created()
    /// A notice for the view's notice bar (state, title, detail).
    signal notice(string state, string title, string detail)

    readonly property var kinds: [
        { kind: "word", label: qsTr("Word document"), icon: "ft-docx-20" },
        { kind: "excel", label: qsTr("Excel workbook"), icon: "ft-xlsx-20" },
        { kind: "powerpoint", label: qsTr("PowerPoint presentation"), icon: "ft-pptx-20" },
        { kind: "onenote", label: qsTr("OneNote notebook"), icon: "ft-one-20" },
        { kind: "forms", label: qsTr("Forms survey"), icon: "ft-form-20" },
        { kind: "visio", label: qsTr("Visio drawing"), icon: "ft-vsdx-20" },
        { kind: "markdown", label: qsTr("Markdown document"), icon: "ft-md-20" },
        { kind: "text", label: qsTr("Text document"), icon: "ft-txt-20" },
        { kind: "link", label: qsTr("Link"), icon: "link-20" }
    ]
    /// The menu's rows (MenuPopup items), with `key` for pick().
    readonly property var items: {
        const L = [{ key: "folder", label: qsTr("Folder"), icon: "ft-folder-20" }, { separator: true },
                   { key: "files", label: qsTr("Files upload"), icon: "document-arrow-up-20" },
                   { key: "folders", label: qsTr("Folder upload"), icon: "folder-arrow-up-20" }, { separator: true }]
        for (const k of kinds) L.push({ key: k.kind, label: k.label, icon: k.icon })
        if (channel) L.push({ separator: true }, { key: "editnew", label: qsTr("Edit New menu"), icon: "edit-20" }, { key: "template", label: qsTr("Add Template"), icon: "add-20" })
        return L
    }
    function pick(index) {
        const it = items[index]
        if (!it || it.separator) return
        act(it.key)
    }
    function act(key) {
        if (key === "folder") root.newFolder()
        else if (key === "files") root.uploadFiles()
        else if (key === "folders") root.uploadFolder()
        else if (key === "forms") make("forms_url", {})
        else if (key === "editnew" || key === "template") { if (root.folderUrl) root.mainApi.openExternal(root.folderUrl) }
        else if (key === "link") linkDialog.openNew()
        else if (key === "text" || key === "markdown") nameDialog.openFor(key)
        else if (root.channel) make("create_doc", { kind: key, name: "" })
        else nameDialog.openFor(key)
    }
    function titleOf(kind) {
        if (kind === "text") return qsTr("Plain text document")
        const k = kinds.find(x => x.kind === kind)
        return k ? k.label : ""
    }
    function extOf(kind) {
        return ({ word: ".docx", excel: ".xlsx", powerpoint: ".pptx", visio: ".vsdx", markdown: ".md", text: ".txt" })[kind] || ""
    }
    property int req: 0
    property bool busy: false
    /// The last file made (its name).
    property string lastMade: ""
    function make(op, args) {
        if (!root.folder) return
        busy = true
        req++
        root.filesApi.driveAction(root.tag + "c" + req + ":" + op, JSON.stringify({ drive_id: root.folder.drive_id || "", id: root.folder.id || "" }), JSON.stringify(args))
    }
    /// Open what was made, as the Files lists open a file.
    function openMade(r) {
        const it = r.item
        if (it && !it.is_folder && it.web_url) root.filesApi.openFile(it.web_url, it.name, JSON.stringify(it))
        else if (r.url) root.filesApi.openFile(r.url, r.name, it ? JSON.stringify(it) : "{}")
    }
    Connections {
        target: root.filesApi
        function onDriveActionDone(op, result, error) {
            if (!op.startsWith(root.tag)) return
            const parts = op.slice(root.tag.length).split(":")
            if (parts[0] !== "c" + root.req) return
            root.busy = false
            let r = null
            try { r = result ? JSON.parse(result) : null } catch (e) { r = null }
            const kind = parts[1]
            // Forms survey: Microsoft Forms' new form for the library.
            if (kind === "forms_url") { if (r && r.url) root.mainApi.openExternal(r.url); else if (error) root.notice("error", qsTr("Something went wrong"), error); return }
            if (error || !r) {
                if (nameDialog.opened && kind !== "create_link") { nameDialog.error = error || qsTr("Something went wrong"); return }
                if (linkDialog.opened && kind === "create_link") { linkDialog.error = error || qsTr("Something went wrong"); return }
                root.notice("error", qsTr("The file wasn't created"), error)
                return
            }
            nameDialog.close(); linkDialog.close()
            root.lastMade = r.name || ""
            root.created()
            if (kind !== "create_link") root.openMade(r)
        }
    }

    // OneDrive's colours (Fluent, as its pages in Teams draw them).
    readonly property color ink: root.ui.pick("#424242", "#D6D6D6", "#FFFFFF")
    readonly property color strong: root.ui.pick("#424242", "#D6D6D6")
    readonly property color accent: root.ui.pick("#5B5FC7", "#7F85F5")
    readonly property color line: root.ui.pick("#D1D1D1", "#666666")
    readonly property color danger: root.ui.pick("#C50F1F", "#F1707B", "#FFFFFF")

    // The name dialog: 440 x 240, padding 24, radius 8; the title 20/28
    // 600 and a 32 px Close; the name in a 32 px box 34 under the title,
    // the extension after it; a refusal in red (12/16, a 12 px error
    // glyph) 4 under the box; Create (80 x 32) at the bottom right.
    Popup {
        id: nameDialog
        // (No meeting's people: a new file; what is typed in it stays when a
        // meeting's masking tightens. TASK-0642.)
        property bool keepOnMasking: true
        property string kind: ""
        property string error: ""
        /// The name the error was for (Create stays off until it changes).
        property string errorFor: ""
        parent: Overlay.overlay
        anchors.centerIn: Overlay.overlay
        modal: true; focus: true; padding: 0
        width: 440; height: 240
        closePolicy: Popup.CloseOnEscape
        Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }
        background: FluentSurface { depth: 64; radius: 8; color: root.ui.surface }
        readonly property bool canCreate: nameInput.text.trim().length > 0 && !root.busy && !(error && nameInput.text === errorFor)
        function openFor(k) {
            kind = k; error = ""; errorFor = ""
            nameInput.text = ""
            open()
            nameInput.forceActiveFocus()
        }
        function accept() {
            if (!canCreate) return
            error = ""
            errorFor = nameInput.text
            root.make(kind === "text" || kind === "markdown" ? "create_text" : "create_doc", { kind: kind, name: nameInput.text.trim() })
        }
        onErrorChanged: if (error) nameInput.selectAll()
        contentItem: Item {
            Text {
                x: 24; y: 24; width: 350.67; height: 31.33
                textFormat: Text.PlainText
                text: root.titleOf(nameDialog.kind); elide: Text.ElideRight
                font.family: root.ui.font; font.pixelSize: 20; font.weight: Font.DemiBold
                lineHeight: 28; lineHeightMode: Text.FixedHeight
                color: root.ink
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            CloseButton { owner: root; onClicked: nameDialog.close() }
            Rectangle {
                id: nameBox
                x: 24; y: 24 + 31.33 + 33.67; width: 392 - extText.width; height: 32; radius: 4
                color: root.ui.pick("#FFFFFF", "#292929", "#000000")
                border.width: 0.67; border.color: root.line
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: nameInput.activeFocus ? 2 : root.ui.tableBorder; radius: 1; color: nameInput.activeFocus ? root.accent : root.strong }
                TextInput {
                    id: nameInput
                    x: 12; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter
                    font.family: root.ui.font; font.pixelSize: 14; color: root.ink; clip: true
                    selectByMouse: true
                    Keys.onReturnPressed: nameDialog.accept()
                    Keys.onEnterPressed: nameDialog.accept()
                    Text { visible: !nameInput.text; text: qsTr("Enter your new name"); color: root.ui.pick("#707070", "#ADADAD", "#FFFFFF"); font: nameInput.font }
                    Accessible.name: qsTr("Enter your new name")
                    Accessible.description: nameDialog.error
                }
            }
            Text {
                id: extText
                x: 24 + 392 - width; y: nameBox.y
                width: text ? implicitWidth : 0
                leftPadding: 5; rightPadding: 5; topPadding: 10
                textFormat: Text.PlainText
                text: root.extOf(nameDialog.kind)
                font.family: root.ui.font; font.pixelSize: 14; color: root.ink
            }
            Row {
                visible: !!nameDialog.error
                x: 24; y: nameBox.y + nameBox.height + 4; width: 392
                spacing: 4
                FluentIcon { y: 2; name: "dismiss-circle-20-filled"; size: 12; color: root.danger }
                Text {
                    width: parent.width - 16
                    wrapMode: Text.Wrap; textFormat: Text.PlainText
                    text: nameDialog.error
                    font.family: root.ui.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
                    color: root.danger
                    Accessible.role: Accessible.AlertMessage
                    Accessible.name: text
                }
            }
            OdspButton {
                owner: root
                x: parent.width - 24 - width; y: parent.height - 24 - 32
                label: qsTr("Create"); enabled2: nameDialog.canCreate
                onClicked: nameDialog.accept()
            }
        }
    }

    // Link ▸ Add shortcut: 440 wide, "Enter URL" (https://example.com) and
    // "Name" (the URL's host until one is typed), Add shortcut and Cancel.
    Popup {
        id: linkDialog
        // (No meeting's people: a link; what is typed in it stays when a
        // meeting's masking tightens. TASK-0642.)
        property bool keepOnMasking: true
        property string error: ""
        property bool nameTyped: false
        parent: Overlay.overlay
        anchors.centerIn: Overlay.overlay
        modal: true; focus: true; padding: 0
        width: 440; height: 288
        closePolicy: Popup.CloseOnEscape
        Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }
        background: FluentSurface { depth: 64; radius: 8; color: root.ui.surface }
        readonly property bool canAdd: /^https?:\/\/[^\s\/]+/i.test(urlInput.text.trim()) && !/[\x00-\x1f\x7f]/.test(urlInput.text.trim()) && linkName.text.trim().length > 0 && !root.busy
        function openNew() {
            error = ""; nameTyped = false
            urlInput.text = ""; linkName.text = ""
            open()
            urlInput.forceActiveFocus()
        }
        function hostOf(u) { const m = /^https?:\/\/([^\/?#:\s]+)/i.exec(u.trim()); return m ? m[1] : "" }
        function accept() {
            if (!canAdd) return
            error = ""
            root.make("create_link", { url: urlInput.text.trim(), name: linkName.text.trim() })
        }
        contentItem: Item {
            Text {
                x: 24; y: 24; width: 350.67; height: 31.33
                textFormat: Text.PlainText
                text: qsTr("Add shortcut")
                font.family: root.ui.font; font.pixelSize: 20; font.weight: Font.DemiBold
                lineHeight: 28; lineHeightMode: Text.FixedHeight
                color: root.ink
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            CloseButton { owner: root; onClicked: linkDialog.close() }
            Column {
                x: 24; y: 24 + 31.33 + 12; width: 392
                spacing: 4
                Text { text: qsTr("Enter URL"); textFormat: Text.PlainText; font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.ink }
                Field {
                    id: urlField
                    owner: root
                    input: urlInput
                    TextInput {
                        id: urlInput
                        x: 12; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter
                        font.family: root.ui.font; font.pixelSize: 14; color: root.ink; clip: true
                        selectByMouse: true
                        onTextChanged: { linkDialog.error = ""; if (!linkDialog.nameTyped) linkName.text = linkDialog.hostOf(text) }
                        Keys.onReturnPressed: linkDialog.accept()
                        Text { visible: !urlInput.text; text: "https://example.com"; color: root.ui.pick("#707070", "#ADADAD", "#FFFFFF"); font: urlInput.font }
                        Accessible.name: qsTr("Enter URL")
                    }
                }
                Item { width: 1; height: 12 }
                Text { text: qsTr("Name"); textFormat: Text.PlainText; font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.ink }
                Field {
                    owner: root
                    input: linkName
                    TextInput {
                        id: linkName
                        x: 12; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter
                        font.family: root.ui.font; font.pixelSize: 14; color: root.ink; clip: true
                        selectByMouse: true
                        onTextEdited: { linkDialog.nameTyped = true; linkDialog.error = "" }
                        Keys.onReturnPressed: linkDialog.accept()
                        Accessible.name: qsTr("Name")
                    }
                }
                Text {
                    visible: !!linkDialog.error
                    width: parent.width; topPadding: 4
                    wrapMode: Text.Wrap; textFormat: Text.PlainText
                    text: linkDialog.error
                    font.family: root.ui.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
                    color: root.danger
                    Accessible.role: Accessible.AlertMessage
                    Accessible.name: text
                }
            }
            Row {
                anchors.right: parent.right; anchors.rightMargin: 24
                y: parent.height - 24 - 32
                spacing: 8
                OdspButton { owner: root; label: qsTr("Add shortcut"); enabled2: linkDialog.canAdd; onClicked: linkDialog.accept() }
                OdspButton { owner: root; label: qsTr("Cancel"); secondary: true; onClicked: linkDialog.close() }
            }
        }
    }

    component Field: Rectangle {
        id: fld
        /// The CreateFiles whose theme and colours it uses.
        property var owner
        property Item input
        width: 392; height: 32; radius: 4
        color: fld.owner.ui.pick("#FFFFFF", "#292929", "#000000")
        border.width: 0.67; border.color: fld.owner.line
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: parent.input && parent.input.activeFocus ? 2 : fld.owner.ui.tableBorder; radius: 1; color: parent.input && parent.input.activeFocus ? fld.owner.accent : fld.owner.strong }
    }
    component CloseButton: Rectangle {
        id: cb
        property var owner
        signal clicked()
        x: parent.width - 24 - 32; y: 24; width: 32; height: 31.33; radius: 4
        color: cbh.hovered ? cb.owner.ui.menuHover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: cb.owner.ui.onFill(cb, cb.owner.strong) }
        HoverHandler { id: cbh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: cb.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Close")
    }
    component OdspButton: Rectangle {
        id: ob
        property var owner
        property string label
        property bool enabled2: true
        property bool secondary: false
        signal clicked()
        width: Math.max(80, obText.implicitWidth + 24); height: 32; radius: 4
        color: ob.secondary ? (obh.hovered ? ob.owner.ui.menuHover : ob.owner.ui.surface)
             : !enabled2 ? ob.owner.ui.pick("#F0F0F0", "#3D3D3D", "#000000") : obh.hovered ? ob.owner.ui.brandHover : ob.owner.ui.brandFill
        border.width: ob.secondary ? 0.67 : 0; border.color: ob.owner.line
        Text {
            id: obText
            anchors.centerIn: parent
            textFormat: Text.PlainText
            text: ob.label
            font.family: ob.owner.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold
            color: ob.owner.ui.onFill(ob, ob.secondary ? ob.owner.ink : ob.enabled2 ? "white" : ob.owner.ui.pick("#BDBDBD", "#5C5C5C", "#3FF23F"))
        }
        HoverHandler { id: obh; cursorShape: ob.enabled2 ? Qt.PointingHandCursor : Qt.ArrowCursor }
        TapHandler { enabled: ob.enabled2; onTapped: ob.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: label
    }

    // Test harness hooks
    function stateForTest() {
        return { name: nameDialog.opened, kind: nameDialog.kind, title: root.titleOf(nameDialog.kind), ext: extText.text, error: nameDialog.error,
                 canCreate: nameDialog.canCreate, link: linkDialog.opened, linkName: linkName.text, canAdd: linkDialog.canAdd, busy: root.busy }
    }
    function typeNameForTest(t) { nameInput.text = t }
    function closeForTest() { nameDialog.close(); linkDialog.close() }
    function createForTest() { nameDialog.accept() }
    function typeLinkForTest(u, n) { urlInput.text = u; if (n) { linkName.text = n; linkDialog.nameTyped = true } }
    function addLinkForTest() { linkDialog.accept() }
}
