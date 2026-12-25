// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic
import com.ost.desktop

// OneDrive's share dialog as Teams opens it (Share outside Teams, Files'
// Share), drawn natively over SharePoint's sharing service; measured on
// winpc 2026-11-11 (docs/spec/onedrive-share.md). Views: the share form,
// Link settings, Manage Access (People / Groups / Links), a person's Access
// summary, and the "You've invited" confirmation.
Popup {
    id: root
    // (No meeting's people: a file's sharing; what is typed in it stays when a
    // meeting's masking tightens. TASK-0642.)
    property bool keepOnMasking: true
    /// The window's theme, typed (one context lookup for the whole dialog).
    readonly property Theme th: theme
    parent: Overlay.overlay
    modal: true; focus: true
    padding: 0
    width: 480
    height: view === "manage" || view === "access" ? 650 : content ? content.height : 0
    anchors.centerIn: Overlay.overlay
    closePolicy: Popup.CloseOnEscape
    background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
    Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }

    // OneDrive's colours. Copy link's Link settings from a Files view (the
    // OneDrive app, a channel's Shared tab) use OneDrive's file browser
    // palette instead: text #616161, icons and lines #424242 (Teams
    // desktop on testpc2, 2026-12-08).
    readonly property color ink: root.th.pick(filesLook ? "#616161" : "#252424", filesLook ? "#D6D6D6" : "#F3F2F1", "#FFFFFF")
    readonly property color soft: root.th.pick(filesLook ? "#424242" : "#605E5C", filesLook ? "#D6D6D6" : "#C8C6C4", filesLook ? "#FFFFFF" : undefined)
    readonly property color edge: root.th.pick("#C8C8C8", "#605E5C")
    readonly property color accent: root.th.pick("#5B5FC7", "#7F85F5")
    readonly property color rule: root.th.pick("#F3F2F1", "#3B3A39")

    /// The file: {site, list, item}, its name and type.
    property var item: null
    property string fileName: ""
    property string fileType: ""
    property var info: null
    property string view: "main"
    // The form.
    property var picked: []
    property string query: ""
    property var suggestions: []
    property bool sendEdit: true
    property string message: ""
    property bool sending: false
    property string copied: ""
    property string error: ""
    // The link Copy link makes: scope (0 anyone, 1 organisation, 2 people
    // you choose, 3 existing access), edit, expiration (ISO) and password.
    property int linkScope: 1
    property bool linkEdit: false
    property string expiration: ""
    property string password: ""
    // Link settings' choices before Apply.
    property int pendScope: 1
    property bool pendEdit: false
    property string pendExpiration: ""
    property string pendPassword: ""
    // Manage Access.
    property string tab: "people"
    property string filter: ""
    property var person: null
    property int personRole: 0
    property var invited: []
    property bool invitedEdit: true
    // A question over the dialog: {title, text, ok, run}.
    property var ask: null
    /// Link settings alone, for Teams' "Share this file" (its file card's
    /// link line, Give access): no Back, "People currently in this chat"
    /// (scope 4) among the choices, and Apply hands the choice back.
    property bool chatMode: false
    /// Opened from Copy link's sheet (FileActions): Link settings or Manage
    /// Access over it, as Teams' sheet opens them. Back goes back to the
    /// sheet (sheetBack) and Link settings' Apply hands the choice to it
    /// (sheetApplied), which makes the link and shows "Link copied".
    property bool sheetMode: false
    /// The sheet came from a Files view: OneDrive's file browser palette.
    property bool filesLook: false
    /// The view the sheet opened ("settings" or "manage"). Going on from it
    /// (Grant Access, a link's own settings, Share with a group) is the
    /// share dialog's own flow again, so the sheet mode ends there; a
    /// person's Access summary is part of Manage Access and keeps it.
    property string sheetView: ""
    onViewChanged: if (sheetMode && view !== sheetView && !(sheetView === "manage" && view === "access")) sheetMode = false
    signal sheetBack()
    signal sheetApplied(int scope, bool edit, string expiration, string password, var people)
    /// Apply with "People you choose" and no one picked: OneDrive's
    /// "Please enter a name or an email address." and Apply off.
    property bool pickerError: false
    onPickedChanged: if (picked.length) pickerError = false
    onPendScopeChanged: pickerError = false
    /// Its box (set while Link settings shows), for the harness.
    property TextInput inlineInput: null
    /// Choices the opener leaves out (a Loop component's Link settings, as
    /// Teams' sharing dialog shows them for one: no Anyone, no People you
    /// choose).
    property var hiddenScopes: []
    signal linkChosen(int scope, bool edit, string expiration, string password)
    /// Anyone but the owners has access.
    readonly property bool shared: !!info && (info.links.length > 0 || info.people.some(p => p.role !== 3))

    function openLinkSettings(itemRef, name, type, scope, edit, expiry, pass, hidden) {
        openFor(itemRef, name, type)
        chatMode = true
        hiddenScopes = hidden || []
        pendScope = scope; pendEdit = edit; pendExpiration = expiry || ""; pendPassword = pass || ""
        view = "settings"
    }
    function openFor(itemRef, name, type) {
        chatMode = false; sheetMode = false; filesLook = false; pickerError = false
        hiddenScopes = []
        item = itemRef; fileName = name || ""; fileType = type || ""
        info = null; view = "main"; picked = []; query = ""; suggestions = []; message = ""; copied = ""; error = ""
        sending = false; tab = "people"; filter = ""; person = null; ask = null; expiration = ""; password = ""
        open()
        load()
    }
    function load() { Backends.files.shareAction("info", JSON.stringify(item), "{}") }
    Connections {
        target: Backends.files
        function onShareDone(op, result, error) {
            if (!root.opened) return
            const v = result ? JSON.parse(result) : null
            if (op === "info") {
                if (error) { root.error = error; return }
                const first = !root.info
                root.info = v
                if (first) {
                    root.linkScope = v.default_existing ? 3 : v.default_scope
                    root.linkEdit = v.default_edit
                    root.sendEdit = true
                }
            } else if (op === "people") {
                if (v && v.query === root.query.trim()) root.suggestions = v.people.filter(p => !root.picked.some(q => q.Key === p.Key))
            } else if (op === "send") {
                root.sending = false
                if (error) { root.error = error; return }
                root.view = "invited"
                root.load()
            } else if (op === "link") {
                if (error) { root.error = error; return }
                Backends.core.copyText(v.url)
                root.copied = root.linkSentence(root.linkScope, root.linkEdit, false)
                root.load()
            } else if (op === "role" || op === "unlink" || op === "stop") {
                if (error) root.error = error
                root.load()
            }
        }
    }

    // The organisation's name as OneDrive shortens it (more than 24
    // characters: the first and last 12).
    function org() { const n = info ? info.tenant : ""; return n.length > 24 ? n.slice(0, 12) + "..." + n.slice(-12) : n }
    function linkSentence(scope, edit, full) {
        if (scope === 3) return qsTr("People with existing access can use the link")
        if (scope === 0) return edit ? qsTr("Anyone with the link can edit") : qsTr("Anyone with the link can view")
        if (scope === 1) return (edit ? qsTr("People in %1 with the link can edit") : qsTr("People in %1 with the link can view")).arg(full ? (info ? info.tenant : "") : qsTr("your organization"))
        return edit ? qsTr("Only the people you specified can edit.") : qsTr("Only the people you specified can view.")
    }
    // A name shortened in the middle to fit, as OneDrive writes it ("...").
    TextMetrics { id: tm; font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; elide: Text.ElideMiddle }
    function middle(text, width, size) {
        tm.font.pixelSize = size; tm.text = text; tm.elideWidth = width
        return tm.elidedText.replace("…", "...")
    }
    function copyLink() {
        error = ""
        if (linkScope === 3) {
            if (!info) return
            Backends.core.copyText(info.direct_url)
            copied = linkSentence(3, false, false)
            return
        }
        Backends.files.shareAction("link", JSON.stringify(item), JSON.stringify({ scope: linkScope, edit: linkEdit, expiration: expiration, password: password }))
    }
    function send() {
        if (!picked.length || sending) return
        error = ""; sending = true
        invited = picked.map(p => p.DisplayText); invitedEdit = sendEdit
        Backends.files.shareAction("send", JSON.stringify(item), JSON.stringify({ people: picked, edit: sendEdit, message: message }))
    }
    function pick(p) {
        picked = picked.concat([p]); query = ""; suggestions = []
        if (content) { content.pickerInputItem.text = ""; content.pickerInputItem.forceActiveFocus() }
    }
    function unpick(i) { const a = picked.slice(); a.splice(i, 1); picked = a }
    function roleWord(r) { return r === 3 ? qsTr("Owner") : r === 2 ? qsTr("Can edit") : qsTr("Can view") }
    /// A person's picture here: SharePoint's (by their address), as its
    /// dialogs show it in Teams (Manage Access: its grey figure for someone
    /// without a photo), else Teams' by their directory id.
    function personPhoto(p) { return p && p.email && p.email.indexOf("@") > 0 ? "sp:" + p.email : p && p.oid ? Mri.work(p.oid) : "" }
    /// A people picker entry's picture as SharePoint's dialogs show it
    /// (its userphoto: their photo, else SharePoint's grey figure).
    function spPhoto(e) {
        const mail = e && (e.EntityData && e.EntityData.Email || e.Description || String(e.Key || "").split("|").pop()) || ""
        return mail.indexOf("@") > 0 ? "sp:" + mail : ""
    }

    // A 32 px OneDrive icon button (Help, Close, Back, Grant Access).
    component IconButton: Rectangle {
        id: ib
        property string icon
        property string label
        property int glyph: 16
        signal clicked()
        width: 32; height: 32; radius: 2
        color: ibh.hovered ? root.th.menuHover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: ib.icon; size: ib.glyph; color: root.th.onFill(ib, root.soft) }
        HoverHandler { id: ibh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: ib.clicked() }
        ToolTip.visible: ibh.hovered; ToolTip.delay: 600; ToolTip.text: label
        Accessible.role: Accessible.Button
        Accessible.name: label
    }
    // OneDrive's buttons: primary (#5B5FC7) or default (white, a #8A8886 edge).
    component DialogButton: Rectangle {
        id: db
        property string label
        property bool primary: false
        property bool enabled2: true
        signal clicked()
        height: 32; radius: 3
        width: Math.max(96, dbt.implicitWidth + 32)
        color: !enabled2 ? root.th.pick("#F3F2F1", "#323130", "#000000") : primary ? (dbh.hovered ? root.th.pick("#4F52B2", "#9297F7", "#1AEBFF") : root.accent) : (dbh.hovered ? root.th.menuHover : root.th.surface)
        border.width: primary || !enabled2 ? 0 : 0.67; border.color: root.th.pick("#8A8886", "#8A8886", "#FFFFFF")
        Text { id: dbt; anchors.centerIn: parent; textFormat: Text.PlainText; text: db.label; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(db, !db.enabled2 ? root.th.pick("#B6B4B4", "#797775", "#FFFFFF") : db.primary ? "white" : root.ink) }
        HoverHandler { id: dbh; cursorShape: db.enabled2 ? Qt.PointingHandCursor : Qt.ArrowCursor }
        TapHandler { enabled: db.enabled2; onTapped: db.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: label
    }
    // A link scope's 24 px round badge.
    component ScopeBadge: Rectangle {
        id: hcFill1
        property int scope: 0
        property int size: 24
        width: size; height: size; radius: size / 2
        readonly property var look: [["#F1F6F1", "#0B6A0B", "globe-20"], ["#F0F5F8", "#004E8C", "briefcase-20"], ["#F2F2F2", "#393939", "person-add-20"], ["#F4EFEB", "#8E562E", "person-20"], ["#F6F6FA", "#6365A8", "chat-20"]][scope]
        color: look[0]; border.width: 0.67; border.color: look[1]
        FluentIcon { anchors.centerIn: parent; name: parent.look[2]; size: Math.round(parent.size * 0.58); color: root.th.onFill(hcFill1, parent.look[1]) }
    }

    // The dialog's views, made while it shows (TASK-0484: ~60 of these
    // dialogs, one per file menu, were made at start-up).
    readonly property Item content: contentLoader.item as Item
    Loader {
        id: contentLoader
        active: root.visible
        width: root.width
        sourceComponent: Component {
            Item {
                id: content
                readonly property Item pickerInputItem: pickerInput
                readonly property Item msgEditItem: msgEdit
                width: root.width
                height: root.view === "main" ? mainView.height : root.view === "settings" ? settingsView.height : root.view === "invited" ? 288 : 650

                // ---- The share form ----
                Item {
                    id: mainView
                    visible: root.view === "main"
                    width: parent.width
                    height: footer.y + footer.height + (copiedBar.visible ? 12 + copiedBar.height : 0) + (errorText.visible ? 8 + errorText.height : 0) + 24
                    Text {
                        x: 24; y: 26.67; width: 356; height: 26.67
                        textFormat: Text.PlainText
                        text: qsTr("Share \"%1\"").arg(titleMetrics.elidedText.replace("\u2026", "..."))
                        TextMetrics { id: titleMetrics; font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; elide: Text.ElideMiddle; elideWidth: 276; text: root.fileName }
                        font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: root.ink
                        elide: Text.ElideRight
                    }
                    IconButton { x: 389; y: 24; width: 30; icon: "question-circle-20"; label: qsTr("Help"); onClicked: Backends.core.openExternal("https://go.microsoft.com/fwlink/?linkid=2103402") }
                    IconButton { x: 424; y: 24; icon: "dismiss-20"; label: qsTr("Close"); onClicked: root.close() }

                    // Recipients.
                    Rectangle {
                        id: box
                        x: 24; y: 66; width: 432
                        height: root.picked.length ? pills.height + 11 + 8 + 18.67 + 11.33 : 44
                        radius: 4; color: root.th.surface; border.width: 0.67; border.color: root.edge
                        FluentIcon { x: 12.67; y: 14; size: 16; name: "person-20"; color: root.ink }
                        Flow {
                            id: pills
                            visible: root.picked.length > 0
                            x: 39.67; y: 11; width: 318; spacing: 4
                            Repeater {
                                model: root.picked
                                Rectangle {
                                    id: pill
                                    required property var modelData
                                    required property int index
                                    width: pillName.implicitWidth + 28 + 8 + 32; height: 28; radius: 16
                                    color: root.th.pick("#F3F2F1", "#3B3A39", "#000000")
                                    Avatar { x: 1; size: 28; name: parent.modelData.DisplayText; photoId: parent.modelData.EntityData && parent.modelData.EntityData.ObjectId ? Mri.work(parent.modelData.EntityData.ObjectId) : "" }
                                    Text { id: pillName; x: 37; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: parent.modelData.DisplayText; font.family: root.th.font; font.pixelSize: 14; color: root.ink }
                                    Rectangle {
                                        id: hcFill2
                                        x: parent.width - 32; width: 32; height: 28; radius: 16; color: pxh.hovered ? root.th.menuHover : "transparent"
                                        FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 16; color: root.th.onFill(hcFill2, root.accent) }
                                        HoverHandler { id: pxh; cursorShape: Qt.PointingHandCursor }
                                        TapHandler { onTapped: root.unpick(pill.index) }
                                        Accessible.role: Accessible.Button
                                        Accessible.name: qsTr("Remove %1").arg(pill.modelData.DisplayText)
                                    }
                                }
                            }
                        }
                        TextInput {
                            id: pickerInput
                            x: 35.67; y: root.picked.length ? pills.y + pills.height + 8 : 12.67; width: 320.67; height: 18.67
                            font.family: root.th.font; font.pixelSize: 14; color: root.ink
                            clip: true
                            onTextChanged: {
                                root.query = text
                                if (text.trim().length) Backends.files.shareAction("people", JSON.stringify({ site: root.item ? root.item.site : "" }), JSON.stringify({ query: text.trim() }))
                                else root.suggestions = []
                            }
                            Keys.onReturnPressed: if (root.suggestions.length) root.pick(root.suggestions[0])
                            Text { visible: !parent.text; text: root.picked.length ? qsTr("Add more") : qsTr("Add a name, group, or email"); font: parent.font; color: root.soft }
                            Accessible.role: Accessible.EditableText
                            Accessible.name: qsTr("Add a name, group, or email")
                        }
                        Rectangle { x: 362.33; y: 3.67; width: 1; height: parent.height - 7.33; color: root.th.pick("#D1D1D1", "#605E5C", "#000000") }
                        Rectangle {
                            id: roleButton
                            x: 363.33; y: 0.67; width: 68; height: parent.height - 1.33; radius: 4
                            color: rbh.hovered ? root.th.menuHover : "transparent"
                            FluentIcon { x: 16; anchors.verticalCenter: parent.verticalCenter; name: root.sendEdit ? "edit-20" : "eye-20"; size: 16; color: root.th.onFill(roleButton, root.ink) }
                            FluentIcon { x: 40; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-20"; size: 12; color: root.th.onFill(roleButton, root.ink) }
                            HoverHandler { id: rbh; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: roleMenu.open() }
                            Accessible.role: Accessible.ComboBox
                            Accessible.name: qsTr("Select a role for the person you would like to grant access")
                        }
                        Rectangle { visible: pickerInput.activeFocus; anchors.bottom: parent.bottom; x: 0; width: parent.width; height: 2; radius: 1; color: root.accent }
                    }
                    // The role menu (182 wide, right-aligned under the role button).
                    Popup {
                        id: roleMenu
                        x: box.x + box.width - width; y: box.y + box.height
                        width: 182; padding: 0
                        height: 104
                        background: FluentSurface { depth: 16; radius: 2; color: root.th.surface }
                        Column {
                            Repeater {
                                model: [{ edit: true, name: qsTr("Can edit"), line: qsTr("Make any changes"), icon: "edit-20" }, { edit: false, name: qsTr("Can view"), line: qsTr("Can't make changes"), icon: "eye-20" }]
                                Rectangle {
                                    id: hcFill3
                                    required property var modelData
                                    width: 182; height: 52; color: rmh.hovered ? root.th.menuHover : "transparent"
                                    FluentIcon { visible: root.sendEdit === parent.modelData.edit; x: 8; y: 20; size: 12; name: "checkmark-12"; color: root.th.onFill(hcFill3, root.ink) }
                                    FluentIcon { x: 32; y: 18; size: 16; name: parent.modelData.icon; color: root.th.onFill(hcFill3, root.ink) }
                                    Text { x: 60; y: 8; textFormat: Text.PlainText; text: parent.modelData.name; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill3, root.ink) }
                                    Text { x: 60; y: 28; textFormat: Text.PlainText; text: parent.modelData.line; font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(hcFill3, root.soft) }
                                    HoverHandler { id: rmh; cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: { root.sendEdit = parent.modelData.edit; roleMenu.close() } }
                                    Accessible.role: Accessible.RadioButton
                                    Accessible.name: modelData.name
                                    Accessible.checked: root.sendEdit === modelData.edit
                                }
                            }
                        }
                    }
                    // Suggestions.
                    Rectangle {
                        id: suggest
                        visible: root.suggestions.length > 0 && pickerInput.activeFocus
                        z: 5
                        x: box.x; y: box.y + box.height; width: 432
                        height: Math.min(3, root.suggestions.length) * 54 + 40
                        color: root.th.surface
                        FluentSurface { anchors.fill: parent; depth: 8; radius: 0; color: root.th.surface; z: -1 }
                        ListView {
                            width: parent.width; height: parent.height - 40; clip: true
                            model: root.suggestions
                            boundsBehavior: Flickable.StopAtBounds
                            delegate: Rectangle {
                                id: hcFill4
                                required property var modelData
                                width: ListView.view.width; height: 54
                                color: sgh.hovered ? root.th.menuHover : "transparent"
                                Avatar { x: 12; y: 7; size: 40; name: parent.modelData.DisplayText; photoId: parent.modelData.EntityData && parent.modelData.EntityData.ObjectId && parent.modelData.EntityType === "User" ? Mri.work(parent.modelData.EntityData.ObjectId) : "" }
                                Text { x: 60; y: 17; textFormat: Text.PlainText; text: parent.modelData.DisplayText; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFill4, root.ink) }
                                HoverHandler { id: sgh; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: root.pick(parent.modelData) }
                                Accessible.role: Accessible.ListItem
                                Accessible.name: modelData.DisplayText
                            }
                        }
                        Rectangle {
                            id: hcFill5
                            y: parent.height - 40; width: parent.width; height: 40
                            color: sdh.hovered ? root.th.menuHover : "transparent"
                            Row {
                                anchors.centerIn: parent; spacing: 12
                                FluentIcon { size: 16; name: "search-20"; color: root.th.onFill(hcFill5, root.th.pick("#383966", "#C5C7F9", "#FFFFFF")) }
                                Text { text: qsTr("Search directory"); font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(hcFill5, root.ink) }
                            }
                            HoverHandler { id: sdh; cursorShape: Qt.PointingHandCursor }
                            // The directory search is the same people search, with
                            // what is typed.
                            TapHandler { onTapped: Backends.files.shareAction("people", JSON.stringify({ site: root.item ? root.item.site : "" }), JSON.stringify({ query: root.query.trim() })) }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Search directory")
                        }
                    }

                    // The message.
                    Rectangle {
                        id: msgBox
                        x: 24; y: box.y + box.height + 12; width: 432; height: 105.67
                        radius: 4; color: root.th.surface; border.width: 0.67; border.color: root.edge
                        FluentIcon { x: 13; y: 13; size: 16; name: "note-edit-20"; color: root.ink }
                        Flickable {
                            x: 35.67; y: 10; width: 388; height: parent.height - 16
                            contentHeight: msgEdit.height; clip: true
                            TextEdit {
                                id: msgEdit
                                width: parent.width; wrapMode: TextEdit.Wrap
                                font.family: root.th.font; font.pixelSize: 14; color: root.ink
                                onTextChanged: root.message = text
                                Text { visible: !parent.text; text: qsTr("Add a message"); font: parent.font; color: root.soft }
                                Accessible.role: Accessible.EditableText
                                Accessible.name: qsTr("Add a message")
                            }
                        }
                        Rectangle { visible: msgEdit.activeFocus; anchors.bottom: parent.bottom; width: parent.width; height: 2; color: root.accent }
                    }

                    // Manage access, Copy link, Link settings, Send.
                    Item {
                        id: footer
                        x: 24; y: msgBox.y + msgBox.height + 34; width: 432; height: 33.33
                        Rectangle {
                            visible: !!root.info
                            y: root.shared ? 4 : 0; width: root.shared ? 48 : 40; height: root.shared ? 25.33 : 33.33; radius: root.shared ? 2 : 16.67
                            color: mah.hovered ? root.th.menuHover : "transparent"
                            // A file only its owners have: a lock.
                            Rectangle {
                                visible: !root.shared; x: 4; anchors.verticalCenter: parent.verticalCenter; width: 26; height: 26; radius: 13
                                color: root.th.pick("#F3F2F1", "#3B3A39", "#000000")
                                FluentIcon { anchors.centerIn: parent; size: 16; name: "lock-closed-20"; color: root.soft }
                            }
                            Repeater {
                                model: root.shared ? root.info.people.filter(p => p.role !== 3).concat(root.info.people.filter(p => p.role === 3)).slice(0, 2) : []
                                Rectangle {
                                    required property var modelData
                                    required property int index
                                    x: 4 + 14 * index; y: 0.67; width: 24; height: 24; radius: 12; color: root.th.surface
                                    SharePointPicture { anchors.centerIn: parent; size: 20; source: Backends.core; name: parent.modelData.name; photoId: root.personPhoto(parent.modelData) }
                                }
                            }
                            HoverHandler { id: mah; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: { root.tab = "people"; root.view = "manage" } }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Manage access (%1 people) Select to manage access.").arg(root.info ? root.info.people.length : 0)
                        }
                        Rectangle {
                            id: hcFill6
                            x: 175.71; width: 116.63; height: 33.33
                            color: clh.hovered ? root.th.pick("#E8E9F7", "#3D3E66", "#1AEBFF") : root.th.pick("#F4F4F9", "#2B2B40", "#000000"); border.width: 0.67; border.color: root.th.pick("#696BAA", "#7F85F5", "#FFFFFF")
                            radius: 4
                            Rectangle { anchors.right: parent.right; width: 4; height: parent.height; color: parent.color; border.width: 0; visible: false }
                            Row {
                                anchors.centerIn: parent; spacing: 4
                                FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 16; name: "link-20"; color: root.th.onFill(hcFill6, root.th.pick("#383966", "#C5C7F9", "#FFFF00")) }
                                Text { text: qsTr("Copy link"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill6, root.th.pick("#383966", "#C5C7F9", "#FFFF00")) }
                            }
                            HoverHandler { id: clh; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: root.copyLink() }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Copy link")
                        }
                        Rectangle {
                            id: hcFill7
                            x: 292.33; width: 32.67; height: 33.33; radius: 4
                            color: lsh.hovered ? root.th.pick("#E8E9F7", "#3D3E66", "#1AEBFF") : root.th.pick("#F4F4F9", "#2B2B40", "#000000"); border.width: 0.67; border.color: root.th.pick("#696BAA", "#7F85F5", "#FFFFFF")
                            FluentIcon { anchors.centerIn: parent; size: 16; name: "settings-20"; color: root.th.onFill(hcFill7, root.accent) }
                            HoverHandler { id: lsh; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: root.openSettings() }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Link settings")
                        }
                        Rectangle {
                            id: hcFill8
                            x: 337; width: 95; height: 33.33; radius: 3
                            opacity: root.sending ? 0.6 : 1
                            color: sdbh.hovered ? root.th.pick("#4F52B2", "#9297F7", "#1AEBFF") : root.accent
                            Row {
                                anchors.centerIn: parent; spacing: 6
                                FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 16; name: "send-20"; color: root.th.onFill(hcFill8, "white") }
                                Text { text: qsTr("Send"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill8, "white") }
                            }
                            HoverHandler { id: sdbh; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: root.picked.length ? root.send() : pickerInput.forceActiveFocus() }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Send")
                        }
                    }
                    // "Link copied." and what the link does.
                    Rectangle {
                        id: copiedBar
                        visible: !!root.copied
                        x: 24; y: footer.y + footer.height + 12; width: 432; height: Math.max(31.33, copiedText.implicitHeight + 12)
                        radius: 2; color: root.th.pick("#DFF6DD", "#054B16", "#000000")
                        FluentIcon { x: 12; y: 8; size: 16; name: "checkmark-circle-20-filled"; color: root.th.pick("#107C10", "#92C353", "#FFFFFF") }
                        Text {
                            id: copiedText
                            x: 34; width: parent.width - 46; anchors.verticalCenter: parent.verticalCenter
                            wrapMode: Text.Wrap; textFormat: Text.StyledText
                            text: "<b>" + qsTr("Link copied.") + "</b> " + root.copied
                            font.family: root.th.font; font.pixelSize: 14; color: root.ink
                        }
                        Accessible.role: Accessible.AlertMessage
                        Accessible.name: qsTr("Link copied.") + " " + root.copied
                    }
                    Text {
                        id: errorText
                        visible: !!root.error
                        x: 24; y: (copiedBar.visible ? copiedBar.y + copiedBar.height : footer.y + footer.height) + 8; width: 432
                        wrapMode: Text.Wrap; textFormat: Text.PlainText; text: root.error
                        font.family: root.th.font; font.pixelSize: 12; color: root.th.pick("#A4262C", "#F1707B", "#FFFFFF")
                    }
                }

                // ---- Link settings ----
                Item {
                    id: settingsView
                    visible: root.view === "settings"
                    width: parent.width
                    height: applyRow.y + 32 + 32
                    IconButton { visible: !root.chatMode; x: 24; y: 30.67; icon: "arrow-left-20"; label: qsTr("Back"); onClicked: root.settingsBack() }
                    Text { x: root.chatMode ? 24 : 65; y: 24; width: 313; height: 26.67; text: qsTr("Link settings"); font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: root.ink }
                    Text { x: root.chatMode ? 24 : 65; y: 50.67; width: 313; elide: Text.ElideMiddle; textFormat: Text.PlainText; text: root.fileName; font.family: root.th.font; font.pixelSize: 14; color: root.ink }
                    IconButton { x: 387; y: 30.67; icon: "info-20"; label: qsTr("Learn more"); onClicked: Backends.core.openExternal("https://go.microsoft.com/fwlink/?linkid=2185222") }
                    IconButton { x: 424; y: 30.67; icon: "dismiss-20"; label: qsTr("Close"); onClicked: root.close() }
                    Text { x: 24; y: 93.33; text: qsTr("The link works for"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ink }
                    Column {
                        id: scopes
                        x: 24; y: 132; width: 432; spacing: 12
                        Repeater {
                            model: [
                                { scope: 0, name: qsTr("Anyone"), line: qsTr("Share with anyone, doesn't require sign-in") },
                                { scope: 1, name: qsTr("People in %1").arg(root.org()), line: qsTr("Share with people in %1, organization account required.").arg(root.org()) }
                            ].concat(root.chatMode ? [{ scope: 4, name: qsTr("People currently in this chat"), line: "", noInfo: true }] : []).concat([
                                { scope: 3, name: qsTr("Only people with existing access"), line: qsTr("Reshare with people in your organization who already have access.") },
                                { scope: 2, name: qsTr("People you choose"), line: qsTr("Share with specific people you choose inside or outside of %1, using their name, group, or email.").arg(root.org()) }
                            ]).filter(o => root.hiddenScopes.indexOf(o.scope) < 0)
                            Column {
                                id: srow
                                required property var modelData
                                required property int index
                                readonly property bool on: root.pendScope === modelData.scope
                                width: 432; spacing: 12
                                Rectangle { visible: srow.index > 0; width: 432; height: root.th.tableBorder; color: "transparent" }
                                Item {
                                    width: 432; height: srow.on && srow.modelData.line ? Math.max(24, scopeLine.y + scopeLine.height) : 24
                                    ScopeBadge { scope: srow.modelData.scope }
                                    Row {
                                        x: 40; y: 2; spacing: 0
                                        Text { textFormat: Text.PlainText; text: srow.modelData.name; font.family: root.th.font; font.pixelSize: 14; font.weight: srow.on ? (root.filesLook ? Font.DemiBold : Font.Bold) : Font.Normal; color: srow.on ? (root.filesLook ? root.soft : root.th.pick("#575454", "#E1DFDD", "#FFFFFF")) : root.ink }
                                        Item {
                                            visible: !srow.on && !srow.modelData.noInfo; width: 24; height: 20
                                            FluentIcon { anchors.centerIn: parent; size: 12; name: "info-12"; color: root.soft }
                                        }
                                    }
                                    Text {
                                        id: scopeLine
                                        visible: srow.on && !!srow.modelData.line
                                        x: 40; y: 21.33; width: 322.55
                                        wrapMode: Text.Wrap; lineHeight: 1.15
                                        textFormat: Text.PlainText
                                        text: srow.modelData.line
                                        font.family: root.th.font; font.pixelSize: 12; color: root.soft
                                    }
                                    // The radio.
                                    Rectangle {
                                        x: 412; anchors.verticalCenter: parent.verticalCenter; width: 20; height: 20; radius: 10
                                        color: "transparent"; border.width: 1; border.color: srow.on ? root.accent : root.th.pick("#605E5C", "#C8C6C4", "#FFFFFF")
                                        Rectangle { visible: srow.on; anchors.centerIn: parent; width: 10; height: 10; radius: 5; color: root.accent }
                                    }
                                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: root.pendScope = srow.modelData.scope }
                                    Accessible.role: Accessible.RadioButton
                                    Accessible.name: srow.modelData.name
                                    Accessible.checked: srow.on
                                }
                            }
                        }
                    }
                    // From Copy link's sheet, "People you choose" (the last
                    // choice) picks its people right under it, 32.63 in and
                    // 326.8 wide (Link settings in Teams desktop, testpc2
                    // 2026-12-08).
                    SharePeoplePicker {
                        id: inlinePicker
                        visible: root.sheetMode && root.pendScope === 2
                        x: 56.63; y: scopes.y + scopes.height; width: 326.8
                        people: root.picked
                        suggestions: root.suggestions
                        error: root.pickerError
                        ink: root.ink; soft: root.soft; accent: root.accent
                        hover: root.th.menuHover; surface: root.th.surface; fontFamily: root.th.font
                        chipFill: root.th.pick("#F3F2F1", "#3B3A39", "#000000")
                        errorColor: root.th.pick("#A4262C", "#F1707B", "#FFFFFF")
                        photoSource: Backends.core
                        onTyped: t => root.findPeople(t)
                        onChosen: p => root.pickInline(p)
                        onRemoved: i => root.unpick(i)
                        Component.onCompleted: root.inlineInput = input
                    }
                    // More settings (not for existing access).
                    Column {
                        id: more
                        visible: root.pendScope !== 3
                        x: 24; y: inlinePicker.visible ? inlinePicker.y + inlinePicker.height + 12 : scopes.y + scopes.height; width: 432
                        Item {
                            width: 432; height: 50.67
                            Text { y: 24; text: qsTr("More settings"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ink }
                        }
                        Rectangle {
                            id: roleCombo
                            width: 432; height: 42; color: rch.hovered ? root.th.menuHover : "transparent"
                            FluentIcon { x: 16; anchors.verticalCenter: parent.verticalCenter; size: 16; name: root.pendEdit ? "edit-20" : "eye-20"; color: root.th.onFill(roleCombo, root.soft) }
                            Text { x: 42; anchors.verticalCenter: parent.verticalCenter; text: root.pendEdit ? qsTr("Can edit") : qsTr("Can view"); font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(roleCombo, root.soft) }
                            FluentIcon { anchors.right: parent.right; anchors.rightMargin: 14; anchors.verticalCenter: parent.verticalCenter; size: 12; name: "chevron-down-20"; color: root.th.onFill(roleCombo, root.soft) }
                            HoverHandler { id: rch; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: linkRoleList.open() }
                            Accessible.role: Accessible.ComboBox
                            Accessible.name: qsTr("Select a role, %1").arg(root.pendEdit ? qsTr("Can edit") : qsTr("Can view"))
                            Popup {
                                id: linkRoleList
                                y: parent.height + 4; width: 432; height: 133.58; padding: 4
                                background: FluentSurface { depth: 16; radius: 2; color: root.th.surface }
                                Column {
                                    spacing: 2
                                    Repeater {
                                        model: [{ edit: true, name: qsTr("Can edit"), line: qsTr("Make any changes"), icon: "edit-20" }, { edit: false, name: qsTr("Can view"), line: qsTr("Can't make changes"), icon: "eye-20" }]
                                        Rectangle {
                                            id: hcFill9
                                            required property var modelData
                                            width: 424; height: 61.79; color: root.pendEdit === modelData.edit ? root.th.menuHover : lrh.hovered ? root.th.menuHover : "transparent"
                                            FluentIcon { x: 12; anchors.verticalCenter: parent.verticalCenter; size: 16; name: parent.modelData.icon; color: root.th.onFill(hcFill9, root.ink) }
                                            Text { x: 40; y: 12; textFormat: Text.PlainText; text: parent.modelData.name; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill9, root.ink) }
                                            Text { x: 40; y: 32; textFormat: Text.PlainText; text: parent.modelData.line; font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(hcFill9, root.soft) }
                                            HoverHandler { id: lrh; cursorShape: Qt.PointingHandCursor }
                                            TapHandler { onTapped: { root.pendEdit = parent.modelData.edit; linkRoleList.close() } }
                                            Accessible.role: Accessible.RadioButton
                                            Accessible.name: modelData.name
                                            Accessible.checked: root.pendEdit === modelData.edit
                                        }
                                    }
                                }
                            }
                        }
                        Item { width: 1; height: 12 }
                        Item {
                            width: 432; height: 32.67
                            FluentIcon { y: 8.33; size: 16; name: "calendar-20"; color: root.ink }
                            Rectangle {
                                x: 28; width: 404; height: 32.67; color: "transparent"
                                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.th.tableBorder; color: root.rule }
                                Text {
                                    x: 12.67; anchors.verticalCenter: parent.verticalCenter
                                    textFormat: Text.PlainText
                                    text: root.pendExpiration ? root.th.fmtDate(new Date(root.pendExpiration), "MM/dd/yyyy") : qsTr("Set expiration date (%1)").arg("MM/DD/YYYY")
                                    font.family: root.th.font; font.pixelSize: 14; color: root.pendExpiration ? root.ink : root.soft
                                }
                                // Remove expiration date: shown with no date too (Teams
                                // desktop, testpc2 2026-12-08).
                                Rectangle {
                                    x: parent.width - 16; anchors.verticalCenter: parent.verticalCenter; width: 16; height: 16; color: "transparent"
                                    FluentIcon { anchors.centerIn: parent; size: 12; name: "dismiss-20"; color: root.ink }
                                    TapHandler { onTapped: root.pendExpiration = "" }
                                    Accessible.role: Accessible.Button
                                    Accessible.name: qsTr("Remove expiration date")
                                }
                                HoverHandler { cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: expiryPicker.openPicker() }
                                Accessible.role: Accessible.ComboBox
                                Accessible.name: qsTr("Set expiration date")
                                DatePickerField {
                                    id: expiryPicker
                                    bare: true; width: parent.width; height: parent.height
                                    minDate: new Date()
                                    date: root.pendExpiration ? new Date(root.pendExpiration) : new Date()
                                    onPicked: d => root.pendExpiration = new Date(d.getFullYear(), d.getMonth(), d.getDate(), 23, 59, 59).toISOString()
                                }
                            }
                        }
                        Item { visible: root.pendScope === 0; width: 1; height: 12 }
                        Item {
                            visible: root.pendScope === 0
                            width: 432; height: 32.67
                            FluentIcon { y: 9.33; size: 14; name: "lock-closed-20"; color: root.ink }
                            Rectangle {
                                x: 26; width: 406; height: 32.67; color: "transparent"
                                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.th.tableBorder; color: root.rule }
                                TextInput {
                                    id: passwordInput
                                    x: 0; y: 2; width: parent.width; height: 28; verticalAlignment: TextInput.AlignVCenter
                                    echoMode: TextInput.Password
                                    text: root.pendPassword; onTextChanged: root.pendPassword = text
                                    font.family: root.th.font; font.pixelSize: 14; color: root.ink
                                    Text { visible: !parent.text; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Set password"); font: parent.font; color: root.th.pick("#3F3D3D", "#C8C6C4", "#FFFFFF") }
                                    Accessible.role: Accessible.EditableText
                                    Accessible.name: qsTr("Password field")
                                }
                            }
                        }
                    }
                    Item {
                        id: applyRow
                        x: 24; y: (more.visible ? more.y + more.height : scopes.y + scopes.height) + 36; width: 432; height: 32
                        DialogButton {
                            anchors.right: parent.right; label: qsTr("Apply"); primary: true
                            enabled2: !root.pickerError
                            onClicked: {
                                if (root.sheetMode) { root.applySheet(); return }
                                root.linkScope = root.pendScope; root.linkEdit = root.pendEdit
                                root.expiration = root.pendScope === 3 ? "" : root.pendExpiration
                                root.password = root.pendScope === 0 ? root.pendPassword : ""
                                root.copied = ""
                                if (root.chatMode) { root.linkChosen(root.pendScope, root.pendEdit, root.expiration, root.password); root.close() }
                                else root.view = "main"
                            }
                        }
                    }
                }

                // ---- You've invited … ----
                Item {
                    visible: root.view === "invited"
                    width: parent.width; height: 288
                    IconButton { x: 424; y: 24; icon: "dismiss-20"; label: qsTr("Close"); onClicked: root.close() }
                    Text {
                        x: 24; y: 70; width: 432; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
                        lineHeight: 26; lineHeightMode: Text.FixedHeight
                        textFormat: Text.PlainText
                        text: (root.invitedEdit ? qsTr("You've invited %1 to edit") : qsTr("You've invited %1 to view")).arg(root.invited.join(", ")) + "\n\"" + invitedMetrics.elidedText.replace("\u2026", "...") + "\""
                        TextMetrics { id: invitedMetrics; font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; elide: Text.ElideMiddle; elideWidth: 260; text: root.fileName }
                        font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: root.ink
                    }
                    Rectangle {
                        anchors.horizontalCenter: parent.horizontalCenter; y: 158.79; width: 44; height: 39.33; radius: 2
                        color: ivh.hovered ? root.th.menuHover : "transparent"
                        Avatar { anchors.centerIn: parent; size: 36; name: root.invited.length ? root.invited[0] : ""; photoId: root.picked.length && root.picked[0].EntityData && root.picked[0].EntityData.ObjectId ? Mri.work(root.picked[0].EntityData.ObjectId) : "" }
                        HoverHandler { id: ivh; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: { root.tab = "people"; root.view = "manage" } }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Shared with %1. Select to manage access.").arg(root.invited.join(", "))
                    }
                }

                // ---- Manage Access ----
                Item {
                    id: manageView
                    visible: root.view === "manage"
                    width: parent.width; height: 650
                    IconButton { x: 24; y: 24; icon: "arrow-left-20"; label: qsTr("Back"); onClicked: root.manageBack() }
                    Text { x: 65; y: 26.67; text: qsTr("Manage Access"); font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: root.ink }
                    IconButton { x: 387; y: 24; icon: "person-add-20"; label: qsTr("Grant Access"); onClicked: { root.view = "main"; pickerInput.forceActiveFocus() } }
                    IconButton { x: 424; y: 24; icon: "dismiss-20"; label: qsTr("Close"); onClicked: root.close() }
                    FluentIcon { x: 31; y: 68; size: 16; name: root.fileIconName(); color: root.ink }
                    Text { x: 55; y: 66.33; width: 400; elide: Text.ElideMiddle; textFormat: Text.PlainText; text: root.fileName; font.family: root.th.font; font.pixelSize: 14; color: root.ink }
                    Rectangle {
                        visible: root.shared
                        x: 30; y: 92; width: stopRow.implicitWidth + 4; height: 20; color: "transparent"
                        Row {
                            id: stopRow; x: 2; spacing: 8
                            FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 14; name: "subtract-circle-20"; color: root.th.pick("#383966", "#C5C7F9", "#FFFFFF") }
                            Text { text: qsTr("Stop sharing"); font.family: root.th.font; font.pixelSize: 14; color: root.accent; font.underline: ssh.hovered }
                        }
                        HoverHandler { id: ssh; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.ask = { title: qsTr("Stop sharing?"), text: qsTr("Only owners of this item will still have access."), ok: qsTr("Stop sharing"), run: () => Backends.files.shareAction("stop", JSON.stringify(root.item), "{}") } }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Stop sharing")
                    }
                    Row {
                        x: 24; y: root.shared ? 124 : 94
                        Repeater {
                            model: [
                                { key: "people", label: qsTr("People") + (root.info ? " • " + root.info.people.length : "") },
                                { key: "groups", label: qsTr("Groups") },
                                { key: "links", label: qsTr("Links") + (root.info && root.info.links.length ? " • " + root.info.links.length : "") }
                            ]
                            Item {
                                required property var modelData
                                readonly property bool on: root.tab === modelData.key
                                width: tabText.implicitWidth + 24; height: 44
                                Text { id: tabText; x: 12; y: 12; textFormat: Text.PlainText; text: parent.modelData.label; font.family: root.th.font; font.pixelSize: 14; font.weight: parent.on ? Font.DemiBold : Font.Normal; color: root.ink }
                                Rectangle { visible: parent.on; x: 12; y: 41; width: tabText.implicitWidth; height: 3; radius: 1.5; color: root.accent }
                                HoverHandler { cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: root.tab = parent.modelData.key }
                                Accessible.role: Accessible.PageTab
                                Accessible.name: modelData.label
                                Accessible.selected: on
                            }
                        }
                    }
                    // People.
                    Item {
                        visible: root.tab === "people"
                        x: 24; y: root.shared ? 180 : 150; width: 432; height: parent.height - y - 24
                        Item {
                            visible: root.shared
                            x: 12; width: 420; height: 28
                            FluentIcon { x: 0; y: 4; size: 16; name: "search-20"; color: root.accent }
                            TextInput {
                                x: 28; y: 4; width: 384; height: 19.17
                                font.family: root.th.font; font.pixelSize: 14; color: root.ink
                                onTextChanged: root.filter = text
                                Text { visible: !parent.text; text: qsTr("Search displayed names"); font: parent.font; color: root.soft }
                                Accessible.role: Accessible.EditableText
                                Accessible.name: qsTr("Search displayed names")
                            }
                            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: root.soft }
                        }
                        // Shared with no one: "This file has not been shared with
                        // anyone yet." and Start sharing.
                        Column {
                            visible: !!root.info && !root.shared
                            y: 76; width: 432; spacing: 10
                            Text { text: qsTr("This file has not been shared with anyone yet."); font.family: root.th.font; font.pixelSize: 14; color: root.ink }
                            Row {
                                spacing: 10
                                FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 16; name: "add-circle-20"; color: root.accent }
                                Text { text: qsTr("Start sharing"); font.family: root.th.font; font.pixelSize: 14; color: root.accent; font.underline: stsh.hovered; HoverHandler { id: stsh; cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: { root.view = "main"; pickerInput.forceActiveFocus() } } }
                            }
                        }
                        ListView {
                            y: root.shared ? 46 : 0; width: 432; height: root.shared ? parent.height - 46 : 60; clip: true
                            interactive: root.shared
                            model: root.info ? root.info.people.filter(p => !root.filter || p.name.toLowerCase().indexOf(root.filter.toLowerCase()) >= 0) : []
                            boundsBehavior: Flickable.StopAtBounds
                            delegate: Item {
                                id: prow
                                required property var modelData
                                width: 432; height: 58.67
                                SharePointPicture { x: 8; anchors.verticalCenter: parent.verticalCenter; size: 32; source: Backends.core; name: prow.modelData.name; photoId: root.personPhoto(prow.modelData) }
                                Text { x: 48; anchors.verticalCenter: parent.verticalCenter; width: 260; elide: Text.ElideRight; textFormat: Text.PlainText; text: prow.modelData.name; font.family: root.th.font; font.pixelSize: 14; color: root.ink }
                                Rectangle {
                                    id: hcFill10
                                    anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter
                                    width: roleRow.implicitWidth + 8; height: 28; radius: 2
                                    color: prow.modelData.role !== 3 && prh.hovered ? root.th.menuHover : "transparent"
                                    Row {
                                        id: roleRow; anchors.centerIn: parent; spacing: 6
                                        FluentIcon { visible: prow.modelData.role !== 3; anchors.verticalCenter: parent.verticalCenter; size: 14; name: prow.modelData.role === 2 ? "edit-20" : "eye-20"; color: root.th.onFill(hcFill10, root.ink) }
                                        Text { textFormat: Text.PlainText; text: root.roleWord(prow.modelData.role); font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFill10, root.ink) }
                                    }
                                    HoverHandler { id: prh; cursorShape: prow.modelData.role !== 3 ? Qt.PointingHandCursor : Qt.ArrowCursor }
                                    TapHandler {
                                        enabled: prow.modelData.role !== 3
                                        onTapped: { root.person = prow.modelData; root.personRole = root.person.direct ? root.person.role : 0; root.view = "access" }
                                    }
                                    Accessible.role: Accessible.Button
                                    Accessible.name: root.roleWord(prow.modelData.role)
                                }
                                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.th.tableBorder; color: root.rule }
                            }
                        }
                    }
                    // Groups.
                    Column {
                        visible: root.tab === "groups"
                        x: 24; y: 192; width: 432; spacing: 10
                        Text {
                            width: 432; wrapMode: Text.Wrap; textFormat: Text.StyledText
                            text: qsTr("This file has not been shared with a group yet.") + " <a href=\"learn\" style=\"color:" + root.accent + "\">" + qsTr("Learn more") + "</a>"
                            font.family: root.th.font; font.pixelSize: 14; color: root.ink
                            onLinkActivated: Backends.core.openExternal("https://go.microsoft.com/fwlink/?linkid=2185222")
                            HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
                        }
                        Row {
                            spacing: 10
                            FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 16; name: "add-circle-20"; color: root.ink }
                            Text { text: qsTr("Share with a group"); font.family: root.th.font; font.pixelSize: 14; color: root.accent; font.underline: sgg.hovered; HoverHandler { id: sgg; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: { root.view = "main"; pickerInput.forceActiveFocus() } } }
                        }
                    }
                    // Links.
                    Item {
                        visible: root.tab === "links"
                        x: 24; y: 192; width: 432; height: parent.height - y - 24
                        Column {
                            visible: !!root.info && root.info.links.length === 0
                            width: 432; spacing: 10
                            Text { width: 432; wrapMode: Text.Wrap; text: qsTr("A sharing link hasn't been created for this file yet. Create a new link to start sharing with others."); font.family: root.th.font; font.pixelSize: 14; color: root.ink }
                            Row {
                                spacing: 10
                                FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 16; name: "add-circle-20"; color: root.ink }
                                Text { text: qsTr("Create and share a new link"); font.family: root.th.font; font.pixelSize: 14; color: root.accent; font.underline: cnl.hovered; HoverHandler { id: cnl; cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: root.openSettings() } }
                            }
                        }
                        ListView {
                            width: 432; height: parent.height; clip: true
                            model: root.info ? root.info.links : []
                            boundsBehavior: Flickable.StopAtBounds
                            delegate: Item {
                                id: linkItem
                                required property var modelData
                                width: 432; height: linkSentence.y + linkSentence.height + 16
                                ScopeBadge { y: 0.5; size: 32; scope: parent.modelData.scope }
                                Rectangle {
                                    x: 42.67; y: 0.67; width: 270.67; height: 30.67; radius: 4; color: root.th.surface; border.width: 0.67; border.color: root.edge
                                    Text { x: 8; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 16; elide: Text.ElideRight; textFormat: Text.PlainText; text: linkItem.modelData.url; font.family: root.th.font; font.pixelSize: 14; color: root.ink }
                                }
                                Rectangle {
                                    id: hcFill11
                                    x: 314; width: 54; height: 32; radius: 3; color: lch.hovered ? root.th.menuHover : root.th.surface; border.width: 0.67; border.color: root.th.pick("#B6B4B4", "#8A8886", "#FFFFFF")
                                    Text { anchors.centerIn: parent; text: qsTr("Copy"); font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.th.onFill(hcFill11, root.ink) }
                                    HoverHandler { id: lch; cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: Backends.core.copyText(linkItem.modelData.url) }
                                    Accessible.role: Accessible.Button
                                    Accessible.name: qsTr("Copy link")
                                }
                                IconButton { x: 368; icon: "settings-20"; label: qsTr("More link options"); onClicked: { root.pendScope = parent.modelData.scope; root.pendEdit = parent.modelData.edit; root.openSettings() } }
                                IconButton { x: 400; icon: "delete-20"; label: qsTr("Remove link")
                                    onClicked: { const l = parent.modelData; root.ask = { title: qsTr("Delete link?"), text: qsTr("The link will not work for anyone anymore."), ok: qsTr("Remove"), run: () => Backends.files.shareAction("unlink", JSON.stringify(root.item), JSON.stringify({ kind: l.kind, share_id: l.share_id })) } } }
                                Text {
                                    id: linkSentence
                                    x: 42; y: 40; width: 382; wrapMode: Text.Wrap
                                    textFormat: Text.PlainText
                                    text: parent.modelData.scope === 0 ? (parent.modelData.edit ? qsTr("Anyone with the link can edit") : qsTr("Anyone with the link can view"))
                                        : parent.modelData.scope === 1 ? (parent.modelData.edit ? qsTr("People in %1 with the link can edit") : qsTr("People in %1 with the link can view")).arg(root.info ? root.info.tenant : "")
                                        : parent.modelData.edit ? qsTr("Only the people you specified can edit") : qsTr("Only the people you specified can view")
                                    font.family: root.th.font; font.pixelSize: 14; color: root.ink
                                }
                                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.th.tableBorder; color: root.rule }
                            }
                        }
                    }
                }

                // ---- Access summary ----
                Item {
                    visible: root.view === "access"
                    width: parent.width; height: 650
                    IconButton { x: 24; y: 24; icon: "arrow-left-20"; label: qsTr("Back"); onClicked: root.view = "manage" }
                    Text { x: 65; y: 32; text: qsTr("Manage Access"); font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.ink }
                    IconButton { x: 424; y: 24; icon: "dismiss-20"; label: qsTr("Close"); onClicked: root.close() }
                    Row {
                        x: 24; y: 83.61; spacing: 4
                        Text { text: qsTr("Access summary"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ink }
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 12; name: "info-16"; color: root.soft }
                    }
                    SharePointPicture { x: 24; y: 129.56; size: 32; source: Backends.core; name: root.person ? root.person.name : ""; photoId: root.personPhoto(root.person) }
                    Text {
                        x: 64; y: 129.56; height: 32; verticalAlignment: Text.AlignVCenter; textFormat: Text.StyledText
                        text: root.person ? root.th.esc(root.person.name || "") + " <b>" + (root.person.role === 2 ? qsTr("can edit") : qsTr("can view")) + "</b>" : ""
                        font.family: root.th.font; font.pixelSize: 18; color: root.ink
                    }
                    Text { x: 24; y: 210.23; text: qsTr("Ways this person has access"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ink }
                    Column {
                        x: 24; y: 254.51; width: 432; spacing: 16
                        // Through links first ("Anyone with this link: can edit"),
                        // each opening to the link with Copy and its settings.
                        Repeater {
                            model: root.info && root.person ? root.info.links.filter(l => l.members.some(m => m.login === root.person.login)) : []
                            Column {
                                id: way
                                required property var modelData
                                property bool expanded: false
                                width: 432; spacing: 10
                                Item {
                                    width: 432; height: 20
                                    FluentIcon { x: 6; anchors.verticalCenter: parent.verticalCenter; size: 8; name: way.expanded ? "chevron-up-20" : "chevron-down-20"; color: root.soft }
                                    Text {
                                        x: 22; anchors.verticalCenter: parent.verticalCenter
                                        textFormat: Text.PlainText
                                        text: (way.modelData.scope === 0 ? qsTr("Anyone with this link") : way.modelData.scope === 1 ? qsTr("People in %1 with this link").arg(root.info.tenant) : qsTr("Specific people with this link")) + ": " + (way.modelData.edit ? qsTr("can edit") : qsTr("can view"))
                                        font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ink
                                    }
                                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: way.expanded = !way.expanded }
                                    Accessible.role: Accessible.Button
                                    Accessible.name: parent.children[1].text
                                }
                                Item {
                                    visible: way.expanded
                                    x: 32; width: 400; height: 68
                                    ScopeBadge { y: 0; size: 32; scope: way.modelData.scope }
                                    Rectangle {
                                        x: 42.67; y: 0.67; width: 240; height: 30.67; radius: 4; color: root.th.surface; border.width: 0.67; border.color: root.edge
                                        Text { x: 8; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 16; elide: Text.ElideRight; textFormat: Text.PlainText; text: way.modelData.url; font.family: root.th.font; font.pixelSize: 14; color: root.ink }
                                    }
                                    Rectangle {
                                        id: hcFill12
                                        x: 283; width: 54; height: 32; radius: 3; color: wch.hovered ? root.th.menuHover : root.th.surface; border.width: 0.67; border.color: root.th.pick("#B6B4B4", "#8A8886", "#FFFFFF")
                                        Text { anchors.centerIn: parent; text: qsTr("Copy"); font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.th.onFill(hcFill12, root.ink) }
                                        HoverHandler { id: wch; cursorShape: Qt.PointingHandCursor }
                                        TapHandler { onTapped: Backends.core.copyText(way.modelData.url) }
                                        Accessible.role: Accessible.Button
                                        Accessible.name: qsTr("Copy link")
                                    }
                                    IconButton { x: 338; icon: "settings-20"; label: qsTr("More link options"); onClicked: { root.pendScope = way.modelData.scope; root.pendEdit = way.modelData.edit; root.openSettings() } }
                                    Text { x: 42.67; y: 44; text: qsTr("How do I modify this link?"); font.family: root.th.font; font.pixelSize: 12; color: root.ink }
                                }
                            }
                        }
                        // Direct access.
                        Column {
                            id: direct
                            property bool expanded: false
                            readonly property bool viaLink: !!root.person && !root.person.direct
                            width: 432; spacing: 10
                            Item {
                                width: 432; height: 20
                                FluentIcon { x: 6; anchors.verticalCenter: parent.verticalCenter; size: 8; name: direct.expanded ? "chevron-up-20" : "chevron-down-20"; color: root.soft }
                                Text {
                                    x: 22; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.StyledText
                                    text: (direct.expanded ? "<b>" + qsTr("Direct Access") + "</b>" : qsTr("Direct Access")) + ": <b>" + (root.person && root.person.direct ? (root.person.role === 2 ? qsTr("can edit") : qsTr("can view")) : qsTr("none")) + "</b>"
                                    font.family: root.th.font; font.pixelSize: 14; color: root.ink
                                }
                                HoverHandler { cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: direct.expanded = !direct.expanded }
                                Accessible.role: Accessible.Button
                                Accessible.name: qsTr("Direct Access")
                            }
                            Text {
                                visible: direct.expanded
                                x: 22; width: 410; wrapMode: Text.Wrap
                                text: direct.viaLink ? (root.person.role === 2 ? qsTr("Grant access is not available because this person can already edit this item.") : qsTr("Grant access is not available because this person can already view this item."))
                                                     : qsTr("Direct Access grants access permissions without the use of a link")
                                font.family: root.th.font; font.pixelSize: 14; color: root.soft
                            }
                            Repeater {
                                model: !direct.expanded ? [] : direct.viaLink ? [{ role: 2, name: qsTr("Can edit"), line: qsTr("Make any changes") }, { role: 1, name: qsTr("Can view"), line: qsTr("Can't make changes") }]
                                     : [{ role: 2, name: qsTr("Can edit"), line: qsTr("Make any changes") }, { role: 1, name: qsTr("Can view"), line: qsTr("Can't make changes") }, { role: 0, name: qsTr("No direct access"), line: "" }]
                                Item {
                                    id: opt
                                    required property var modelData
                                    x: 22; width: 410; height: modelData.line ? 52 : 26
                                    Rectangle {
                                        x: 12; y: 2; width: 20; height: 20; radius: 10; color: "transparent"
                                        border.width: 1; border.color: !direct.viaLink && root.personRole === opt.modelData.role ? root.accent : root.th.pick("#605E5C", "#C8C6C4", "#FFFFFF")
                                        Rectangle { visible: !direct.viaLink && root.personRole === opt.modelData.role; anchors.centerIn: parent; width: 10; height: 10; radius: 5; color: root.accent }
                                    }
                                    Text { x: 46; y: 2; textFormat: Text.PlainText; text: opt.modelData.name; font.family: root.th.font; font.pixelSize: 14; color: direct.viaLink ? root.soft : root.ink }
                                    Text { visible: !!opt.modelData.line; x: 46; y: 22; textFormat: Text.PlainText; text: opt.modelData.line; font.family: root.th.font; font.pixelSize: 14; color: direct.viaLink ? root.soft : root.ink }
                                    HoverHandler { cursorShape: direct.viaLink ? Qt.ArrowCursor : Qt.PointingHandCursor }
                                    TapHandler { enabled: !direct.viaLink; onTapped: root.personRole = opt.modelData.role }
                                    Accessible.role: Accessible.RadioButton
                                    Accessible.name: modelData.name
                                    Accessible.checked: !direct.viaLink && root.personRole === modelData.role
                                }
                            }
                        }
                    }
                    Row {
                        anchors.right: parent.right; anchors.rightMargin: 24; y: 520.23; spacing: 12
                        readonly property int was: root.person && root.person.direct ? root.person.role : 0
                        DialogButton {
                            label: qsTr("Apply"); primary: true; enabled2: root.personRole !== parent.was
                            onClicked: {
                                const p = root.person
                                if (root.personRole === 0) root.ask = { title: qsTr("Want to remove %1's direct access?").arg(p.name), text: qsTr("They may still have access to this item through a group or link."), ok: qsTr("Remove"),
                                                                       run: () => { Backends.files.shareAction("role", JSON.stringify(root.item), JSON.stringify({ login: p.login, role: 0 })); root.view = "manage" } }
                                else { Backends.files.shareAction("role", JSON.stringify(root.item), JSON.stringify({ login: p.login, role: root.personRole })); root.person = Object.assign({}, p, { role: root.personRole, direct: true }) }
                            }
                        }
                        DialogButton { label: qsTr("Cancel"); enabled2: root.personRole !== parent.was; onClicked: root.personRole = parent.was }
                    }
                }
            }
        }
    }

    // A question over the dialog (380 wide, padding 24, radius 8).
    Rectangle {
        visible: !!root.ask
        anchors.fill: parent; radius: 8; color: Qt.rgba(0, 0, 0, 0.4)
        TapHandler {}
        Rectangle {
            anchors.centerIn: parent; width: 380; height: askTitle.height + askText.height + 24 + 16 + 16 + 32 + 24
            radius: 8; color: root.th.surface
            Text { id: askTitle; x: 24; y: 24; width: 290.67; wrapMode: Text.Wrap; lineHeight: 28; lineHeightMode: Text.FixedHeight; textFormat: Text.PlainText; text: root.ask ? root.ask.title : ""; font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: root.ink }
            IconButton { x: 323.33; y: 24; height: 31.33; icon: "dismiss-20"; label: qsTr("Close"); onClicked: root.ask = null }
            Text { id: askText; x: 24; y: askTitle.y + askTitle.height + 8.67; width: 332; wrapMode: Text.Wrap; lineHeight: 20; lineHeightMode: Text.FixedHeight; textFormat: Text.PlainText; text: root.ask ? root.ask.text : ""; font.family: root.th.font; font.pixelSize: 14; color: root.ink }
            Row {
                anchors.right: parent.right; anchors.rightMargin: 24; y: askText.y + askText.height + 8.67; spacing: 8
                DialogButton { label: root.ask ? root.ask.ok : ""; primary: true; width: Math.max(80, implicitWidth); onClicked: { const r = root.ask.run; root.ask = null; r() } }
                DialogButton { label: qsTr("Cancel"); width: 83.19; onClicked: root.ask = null }
            }
        }
    }

    /// Files' Manage access: the dialog on its People tab.
    function openManage(itemRef, name, type) { openFor(itemRef, name, type); view = "manage"; tab = "people" }
    /// Copy link's Settings: Link settings over the share form.
    function openLinkSettingsFor(itemRef, name, type) { openFor(itemRef, name, type); openSettings() }
    /// Copy link's sheet: its Settings (the link's scope and role chosen,
    /// with the people of a "People you choose" link) …
    function openSheetSettings(itemRef, name, type, scope, edit, people, files) {
        openFor(itemRef, name, type)
        sheetMode = true; filesLook = !!files; sheetView = "settings"
        pendScope = scope; pendEdit = edit; pendExpiration = ""; pendPassword = ""
        picked = people || []
        view = "settings"
    }
    /// … and its people's pictures: Manage Access on People.
    function openSheetManage(itemRef, name, type, files) {
        openFor(itemRef, name, type)
        sheetMode = true; filesLook = !!files; sheetView = "manage"
        view = "manage"; tab = "people"
    }
    function backToSheet() { picked = []; close(); sheetBack() }
    /// Back: Link settings and Manage Access go back to the share form, or
    /// to Copy link's sheet when they came from it.
    function settingsBack() { if (sheetMode) backToSheet(); else view = "main" }
    function manageBack() { if (sheetMode) { backToSheet(); return } picked = []; view = "main" }
    function applySheet() {
        if (pendScope === 2 && !picked.length) { pickerError = true; return }
        const people = pendScope === 2 ? picked : []
        close()
        sheetApplied(pendScope, pendEdit, pendScope === 3 ? "" : pendExpiration, pendScope === 0 ? pendPassword : "", people)
    }
    /// Link settings' "People you choose": a person picked from the
    /// suggestions under its box.
    function pickInline(p) { picked = picked.concat([p]); query = ""; suggestions = [] }
    /// People matching what is typed (SharePoint's people picker).
    function findPeople(text) {
        query = text
        if (text.trim().length) Backends.files.shareAction("people", JSON.stringify({ site: item ? item.site : "" }), JSON.stringify({ query: text.trim() }))
        else suggestions = []
    }
    function openSettings() {
        pendScope = linkScope; pendEdit = linkEdit; pendExpiration = expiration; pendPassword = password
        view = "settings"
    }
    function fileIconName() {
        const t = String(fileType || fileName.split(".").pop()).toLowerCase()
        return t === "txt" ? "ft-txt-20" : t === "docx" || t === "doc" ? "ft-docx-20" : t === "xlsx" ? "ft-xlsx-20" : t === "pptx" ? "ft-pptx-20" : t === "pdf" ? "ft-pdf-20" : "ft-txt-20"
    }
    // Test hooks.
    function pickForTest(name) { const p = suggestions.find(p => p.DisplayText === name); if (p) pick(p) }
    function messageForTest(t) { content.msgEditItem.text = t }
    function typeForTest(q) { content.pickerInputItem.forceActiveFocus(); content.pickerInputItem.text = q }
    function typeInlineForTest(q) { if (!inlineInput) return; inlineInput.forceActiveFocus(); inlineInput.text = q }
    function pickInlineForTest(name) { const p = suggestions.find(p => p.DisplayText === name); if (p) { pickInline(p); if (inlineInput) inlineInput.text = "" } }
    function applyForTest() { if (sheetMode) applySheet() }
    function showForTest(v, t) { view = v; if (t) tab = t; if (v === "access" && info) { person = info.people.find(p => p.role !== 3) || null; personRole = person && person.direct ? person.role : 0 } }
    function stateForTest() { return { view: view, info: info, picked: picked.length, suggestions: suggestions.length, copied: copied, error: error, scope: linkScope, edit: linkEdit } }
}
