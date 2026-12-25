// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls

// Teams' Transfer the call dialog (V2) and its Consult then transfer the
// call (unified-bar-container-manager's transfer dialog; measured in Teams
// on the web 26304 as ost-test3 in a call with ost-test1, 2026-12-09).
// A 600-wide Fluent dialog (padding 24, radius 8) over the held call:
// - the title (20/28 semibold), 9 under it the people picker ("Type a name
//   or number", 32 tall, filled), whose list opens under it: before you
//   type, Teams' zero-query people (the add-participant picker's: its
//   top-N people with their second line, the uppercase alias or a guest's
//   address, and the Guest tag; Teams 26334 as ost-test2 and 26304 as
//   ost-test1, 2026-12-13), the directory's matches as you type (50 px
//   rows: a 32 picture, the name 14/20 and a 12/16 line under it); you and
//   the person on the call are left out;
// - once the picker loses focus with nobody picked, "Suggested" over up to
//   4 people from your pinned items (Teams' suggestedTransferTargets);
// - once someone is picked, their chip (picture, presence, name, Remove)
//   in the picker's place and, 9 under it, where to send the call (Transfer
//   to an audio call / their work voicemail);
// - Ring back if there's no answer. (when Teams allows a safe transfer:
//   ECS enableSafeTransfer and safeTransferPolicy, and the call's
//   isSafeTransferAllowed);
// - Include a call topic for the recipient (shown in a transfer, greyed
//   until someone is picked and the call goes to them, not their
//   voicemail: Teams' call-topic-toggle): ticked, "Topic of the call *" with the topic box (48
//   characters, counted under it); Transfer waits for a topic then;
// - 20 under the last, [Cancel] [Transfer] at the right.
// Consult: the title and picker, then [Cancel] at the left and [Start a
// call] [Open chat] at the right. Cancel and Esc close it and leave the
// call held, as Teams.
Popup {
    id: root
    // (No meeting's people: a call's transfer target from the directory; what is typed in it stays when a
    // meeting's masking tightens. TASK-0642.)
    property bool keepOnMasking: true
    parent: Overlay.overlay
    modal: true; focus: true
    padding: 0
    width: 600
    height: buttons.y + 32 + 24
    anchors.centerIn: Overlay.overlay
    closePolicy: Popup.CloseOnEscape
    background: FluentSurface { depth: 64; radius: 8; color: root.look.surface }
    Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }

    /// The window's theme (its colours, fonts and icons).
    required property Theme look
    /// "transfer" or "consult".
    property string mode: "transfer"
    /// The directory's matches for what's typed ({id, name, job_title, mail}).
    property var directory: []
    /// Teams' zero-query people before anything is typed ({id, name, sub,
    /// guest}).
    property var suggestions: []
    /// Teams' Suggested list once the picker blurs ({id, name}; ids as MRIs
    /// or object ids).
    property var suggested: []
    /// Left out of the picker: you and the person on the call (object ids).
    property var excluded: []
    /// Ring back if there's no answer is offered.
    property bool ringBackAllowed: false
    signal search(string query)
    signal transferTo(string oid, string name, string to, string topic, bool ringBack)
    signal consultByCall(string oid, string name)
    signal consultByChat(string oid, string name)

    property var chosen: null
    property string to: "audio"
    property bool withTopic: false
    property bool ringBack: false
    readonly property bool transferring: mode === "transfer"
    /// A topic goes with an audio transfer only.
    readonly property bool topicOn: withTopic && to === "audio"
    readonly property bool canTransfer: !!chosen && (!topicOn || topicBox.text.trim().length > 0)

    function openAs(m) {
        mode = m
        chosen = null; to = "audio"; withTopic = false; ringBack = false
        who.text = ""; topicBox.text = ""
        open()
    }
    onOpened: who.forceActiveFocus()
    // (the directory's matches come in after the search)
    // (nothing found: no empty list left open)
    onRowsChanged: {
        if (!rows.length) list.close()
        else if (who.activeFocus && !chosen) list.open()
    }

    // The person taken off: their destination and options go too.
    function unpick() { chosen = null; to = "audio"; withTopic = false; ringBack = false }
    function pick(p) {
        chosen = { id: p.id, name: p.name }
        who.text = ""
        list.close()
    }
    // (object ids or MRIs: compared by the object id)
    function oidOf(id) { const t = String(id || "").toLowerCase(); return t.slice(t.lastIndexOf(":") + 1) }
    function excludedId(id) {
        const x = oidOf(id)
        return x.length > 0 && root.excluded.some(e => oidOf(e) === x)
    }
    readonly property var rows: {
        const typed = who.text.trim()
        if (typed.length >= 2)
            return root.directory.filter(p => !root.excludedId(p.id)).slice(0, 6)
                .map(p => ({ id: p.id, name: p.name, sub: p.job_title || p.mail || "" }))
        return root.suggestions.filter(p => !root.excludedId(p.id))
    }
    readonly property var suggestedRows: root.suggested.filter(p => !root.excludedId(p.id)).slice(0, 4)
        .map(p => ({ id: root.oidOf(p.id), name: p.name }))
    readonly property bool suggestedShown: root.transferring && !root.chosen && !who.activeFocus && !list.visible && root.suggestedRows.length > 0
    function done() {
        if (!canTransfer) return
        const c = chosen
        close()
        root.transferTo(c.id, c.name, root.to, root.topicOn ? topicBox.text.trim() : "", root.ringBackAllowed && root.ringBack && root.to === "audio")
    }
    // (--transfer-dialog-test)
    function typeForTest(t) { who.text = t }
    function pickForTest(i) { if (rows[i]) pick(rows[i]) }
    function rowsForTest() { return rows.map(r => r.name) }
    function suggestedForTest() { return suggestedShown ? suggestedRows.map(r => r.name) : [] }
    function setToForTest(v) { to = v }
    function topicForTest(t) { withTopic = true; topicBox.text = t }

    Text {
        id: title
        x: 24; y: 24; width: root.width - 48; height: 32
        textFormat: Text.PlainText
        text: root.transferring ? qsTr("Transfer the call", "calling:k4846d9y") : qsTr("Consult then transfer the call", "calling:ka9ejqdhd")
        font.family: root.look.font; font.pixelSize: 20; font.weight: Font.DemiBold
        lineHeight: 28; lineHeightMode: Text.FixedHeight
        elide: Text.ElideRight
        color: root.look.text
        Accessible.role: Accessible.Heading; Accessible.name: text
    }

    // The picker, or the chosen person's chip.
    Rectangle {
        id: field
        x: 24; y: title.y + title.height + 9; width: root.width - 48; height: 32
        radius: 4
        color: root.look.inputFilledDark
        Rectangle {
            visible: !root.chosen
            anchors.bottom: parent.bottom; width: parent.width
            height: who.activeFocus ? 2 : root.look.tableBorder
            color: who.activeFocus ? root.look.brand : root.look.textSecondary
        }
        TextInput {
            id: who
            visible: !root.chosen
            x: 13; width: parent.width - 26; height: parent.height
            verticalAlignment: TextInput.AlignVCenter
            font.family: root.look.font; font.pixelSize: 14; color: root.look.text; clip: true
            selectByMouse: true
            Text {
                visible: !who.text
                anchors.verticalCenter: parent.verticalCenter
                text: qsTr("Type a name or number", "calling:kbqwtxob6")
                color: root.look.textSecondary; font: who.font
            }
            onTextChanged: { if (text.trim().length >= 2) root.search(text.trim()); if (activeFocus && root.rows.length) list.open() }
            onActiveFocusChanged: if (activeFocus && root.rows.length) list.open()
            Keys.onDownPressed: if (list.visible) listView.forceActiveFocus()
            Keys.onReturnPressed: if (root.rows.length) root.pick(root.rows[0])
            Accessible.role: Accessible.EditableText
            Accessible.name: root.transferring ? qsTr("Transfer the call", "calling:k4846d9y") : qsTr("Consult then transfer the call", "calling:ka9ejqdhd")
            Accessible.description: qsTr("Type a name or number", "calling:kbqwtxob6")
        }
        Row {
            visible: !!root.chosen
            x: 5; height: parent.height; spacing: 10
            Avatar {
                anchors.verticalCenter: parent.verticalCenter
                size: 32
                name: root.chosen ? root.chosen.name : ""
                photoId: root.chosen ? "8:orgid:" + root.chosen.id : ""
            }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.PlainText
                text: root.chosen ? root.chosen.name : ""
                font.family: root.look.font; font.pixelSize: 14; color: root.look.textStrong
            }
            Rectangle {
                id: removeBtn
                anchors.verticalCenter: parent.verticalCenter
                width: 24; height: 24; radius: 4
                color: rmH.hovered ? root.look.menuHover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.look.onFill(removeBtn, root.look.textStrong) }
                HoverHandler { id: rmH; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { root.unpick(); Qt.callLater(() => who.forceActiveFocus()) } }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Remove %1").arg(root.chosen ? root.chosen.name : "")
                Accessible.onPressAction: root.unpick()
            }
        }
    }
    // The picker's list: suggestions, then matches.
    Popup {
        id: list
        parent: field
        y: field.height
        width: field.width
        padding: 4
        height: Math.min(4 * 50 + 8, root.rows.length * 50 + 8)
        visible: false
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
        background: FluentSurface { depth: 16; radius: 4; color: root.look.surface }
        ListView {
            id: listView
            anchors.fill: parent
            clip: true
            model: root.rows
            keyNavigationEnabled: true
            boundsBehavior: Flickable.StopAtBounds
            delegate: Rectangle {
                id: rowFill
                required property var modelData
                required property int index
                width: ListView.view.width; height: 50; radius: 4
                color: rH.hovered || (listView.activeFocus && listView.currentIndex === rowFill.index) ? root.look.rowHover : "transparent"
                Avatar { x: 12; anchors.verticalCenter: parent.verticalCenter; size: 32; name: rowFill.modelData.name; photoId: "8:orgid:" + rowFill.modelData.id }
                Column {
                    x: 60; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 68
                    Row {
                        width: parent.width; spacing: 4
                        Text { width: Math.min(implicitWidth, parent.width - (guestTag.visible ? guestTag.width + 4 : 0)); elide: Text.ElideRight; textFormat: Text.PlainText; text: rowFill.modelData.name; font.family: root.look.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.look.onFill(rowFill, root.look.textStrong) }
                        // Teams' Guest tag beside a guest's name.
                        Rectangle {
                            id: guestTag
                            visible: rowFill.modelData.guest === true
                            anchors.verticalCenter: parent.verticalCenter
                            width: 12 + 16 + 2 + guestText.implicitWidth; height: 20; radius: 4
                            color: root.look.pick("#EBEBEB", "#3D3D3D", "transparent")
                            FluentIcon { x: 6; anchors.verticalCenter: parent.verticalCenter; name: "guest-16-filled"; size: 16; color: root.look.onFill(guestTag, root.look.textSecondary) }
                            Text { id: guestText; x: 24; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: qsTr("Guest"); font.family: root.look.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.look.onFill(guestTag, root.look.textSecondary) }
                        }
                    }
                    Text { width: parent.width; elide: Text.ElideRight; visible: text.length > 0; textFormat: Text.PlainText; text: rowFill.modelData.sub || ""; font.family: root.look.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.look.onFill(rowFill, root.look.textSecondary) }
                }
                HoverHandler { id: rH; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.pick(rowFill.modelData) }
                Keys.onReturnPressed: root.pick(rowFill.modelData)
                Accessible.role: Accessible.ListItem
                Accessible.name: rowFill.modelData.sub ? rowFill.modelData.name + ", " + rowFill.modelData.sub : rowFill.modelData.name
                Accessible.onPressAction: root.pick(rowFill.modelData)
            }
            Keys.onReturnPressed: if (root.rows[currentIndex]) root.pick(root.rows[currentIndex])
            Keys.onUpPressed: { if (currentIndex === 0) who.forceActiveFocus(); else decrementCurrentIndex() }
        }
    }

    // Teams' Suggested list (calling_suggested_users), once the picker
    // blurs with nobody picked.
    Column {
        id: suggestedBox
        visible: root.suggestedShown
        x: 24; y: field.y + field.height + 11
        width: root.width - 48
        Text {
            height: 28; verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
            text: qsTr("Suggested")
            font.family: root.look.font; font.pixelSize: 14; font.weight: Font.DemiBold
            color: root.look.text
            Accessible.role: Accessible.Heading; Accessible.name: text
        }
        Repeater {
            model: suggestedBox.visible ? root.suggestedRows : []
            Rectangle {
                id: sugRow
                required property var modelData
                width: suggestedBox.width; height: 40; radius: 4
                color: sugH.hovered ? root.look.rowHover : "transparent"
                Avatar { x: 4; anchors.verticalCenter: parent.verticalCenter; size: 32; name: sugRow.modelData.name; photoId: "8:orgid:" + sugRow.modelData.id }
                Text {
                    x: 46; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 54
                    elide: Text.ElideRight; textFormat: Text.PlainText
                    text: sugRow.modelData.name
                    font.family: root.look.font; font.pixelSize: 14; color: root.look.onFill(sugRow, root.look.textStrong)
                }
                HoverHandler { id: sugH; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.pick(sugRow.modelData) }
                Accessible.role: Accessible.ListItem
                Accessible.name: sugRow.modelData.name
                Accessible.onPressAction: root.pick(sugRow.modelData)
            }
        }
    }

    Column {
        id: options
        visible: root.transferring
        x: 24; y: suggestedBox.visible ? suggestedBox.y + suggestedBox.height + 11 : field.y + field.height + (root.chosen ? 9 : 11)
        width: root.width - 48
        spacing: 0
        // Where the call goes.
        Dropdown {
            id: dest
            visible: !!root.chosen
            x: 1; width: parent.width - 2
            label: root.to === "voicemail" ? qsTr("Transfer to their work voicemail", "calling:kb0tu2isu") : qsTr("Transfer to an audio call", "calling:k137mshnf")
            options: [["audio", qsTr("Transfer to an audio call", "calling:k137mshnf")], ["voicemail", qsTr("Transfer to their work voicemail", "calling:kb0tu2isu")]]
            accessibleName: label
            onPicked: code => { root.to = code; if (code === "voicemail") root.withTopic = false }
        }
        Item { visible: !!root.chosen; width: 1; height: 13 }
        Check {
            visible: root.ringBackAllowed && root.to === "audio"
            text: qsTr("Ring back if there's no answer.", "calling:k1069en7d")
            checked: root.ringBack
            usable: !!root.chosen
            onToggled: root.ringBack = !root.ringBack
        }
        Check {
            // (Teams' call-topic-toggle: in every transfer, usable for a
            // person picked, not their voicemail)
            text: qsTr("Include a call topic for the recipient", "calling:k16zg9zjx")
            checked: root.withTopic && root.to === "audio"
            usable: !!root.chosen && root.to === "audio"
            onToggled: { root.withTopic = !root.withTopic; if (root.withTopic) Qt.callLater(() => topicBox.forceActiveFocus()) }
        }
        Item { visible: root.topicOn; width: 1; height: 12 }
        Row {
            visible: root.topicOn
            height: 19; spacing: 0
            Text { textFormat: Text.PlainText; text: qsTr("Topic of the call", "calling:k4dbh3cpf"); font.family: root.look.font; font.pixelSize: 14; color: root.look.text }
            Text { textFormat: Text.PlainText; text: " *"; font.family: root.look.font; font.pixelSize: 14; color: root.look.redForeground3 }
            Item {
                width: 21; height: 19
                FluentIcon { anchors.centerIn: parent; name: "info-12"; size: 12; color: root.look.text }
                HoverHandler { id: infoH }
                ToolTip.visible: infoH.hovered
                ToolTip.text: qsTr("This information will appear in the recipient's call notification.", "calling:k9s2p3paf")
                Accessible.role: Accessible.StaticText
                Accessible.name: qsTr("Topic of the call. More information")
            }
        }
        Item { visible: root.topicOn; width: 1; height: 8 }
        Rectangle {
            visible: root.topicOn
            x: 1; width: parent.width - 2; height: 30; radius: 4
            color: root.look.surface
            border.color: root.look.stroke; border.width: 0.67
            Rectangle { anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: topicBox.activeFocus ? 2 : root.look.tableBorder; color: topicBox.activeFocus ? root.look.brand : root.look.textSecondary }
            TextInput {
                id: topicBox
                x: 11; width: parent.width - 22; height: parent.height
                verticalAlignment: TextInput.AlignVCenter
                maximumLength: 48
                font.family: root.look.font; font.pixelSize: 14; color: root.look.text; clip: true
                selectByMouse: true
                Text { visible: !topicBox.text; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Describe the topic of the call", "calling:k238zh7i2"); color: root.look.textSecondary; font: topicBox.font }
                Keys.onReturnPressed: root.done()
                Accessible.role: Accessible.EditableText
                Accessible.name: qsTr("Topic of the call. Describe the topic of the call")
            }
        }
        Item { visible: root.topicOn; width: 1; height: 3 }
        Text {
            visible: root.topicOn
            textFormat: Text.PlainText
            text: qsTr("%1/%2 characters").arg(topicBox.length).arg(48)
            font.family: root.look.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
            color: root.look.textSecondary
        }
    }

    component Check: Item {
        id: ck
        property string text
        property bool checked: false
        property bool usable: true
        signal toggled()
        width: parent.width; height: 32
        Rectangle {
            id: box
            x: 8; y: 8; width: 16; height: 16; radius: 2
            color: ck.checked ? root.look.brandFill : "transparent"
            border.color: !ck.usable ? root.look.disabled : ck.checked ? root.look.brandFill : root.look.textSecondary; border.width: 0.67
            FluentIcon { visible: ck.checked; anchors.centerIn: parent; name: "checkmark-12"; size: 12; color: root.look.onFill(box, "white") }
        }
        Text {
            x: 36; anchors.verticalCenter: parent.verticalCenter
            width: parent.width - 36; elide: Text.ElideRight
            textFormat: Text.PlainText
            text: ck.text
            font.family: root.look.font; font.pixelSize: 14
            color: !ck.usable ? root.look.disabled : ck.checked ? root.look.text : root.look.textSecondary
        }
        HoverHandler { enabled: ck.usable; cursorShape: Qt.PointingHandCursor }
        TapHandler { enabled: ck.usable; onTapped: ck.toggled() }
        Accessible.role: Accessible.CheckBox
        Accessible.name: ck.text
        Accessible.checked: ck.checked
        Accessible.onToggleAction: if (ck.usable) ck.toggled()
        Accessible.onPressAction: if (ck.usable) ck.toggled()
    }
    component DialogButton: Rectangle {
        id: db
        property string label
        property bool primary: false
        property bool usable: true
        signal clicked()
        // (Teams' buttons: the label plus 26, as Cancel 72.3 and Transfer 84.2)
        width: Math.ceil(dbText.implicitWidth) + 26; height: 32; radius: 4
        color: !usable ? root.look.bgDisabled : primary ? (dbH.hovered ? root.look.brandHover : root.look.brandFill) : (dbH.hovered ? root.look.menuHover : root.look.surface)
        border.color: primary || !usable ? "transparent" : root.look.stroke; border.width: 0.67
        Text {
            id: dbText
            anchors.centerIn: parent
            textFormat: Text.PlainText
            text: db.label
            font.family: root.look.font; font.pixelSize: 14; font.weight: Font.DemiBold
            color: !db.usable ? root.look.disabled : root.look.onFill(db, db.primary ? root.look.textOnBrand : root.look.text)
        }
        HoverHandler { id: dbH; enabled: db.usable; cursorShape: Qt.PointingHandCursor }
        TapHandler { enabled: db.usable; onTapped: db.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: db.label
        Accessible.onPressAction: if (db.usable) db.clicked()
    }
    Item {
        id: buttons
        x: 24; width: root.width - 48; height: 32
        y: root.transferring ? options.y + options.height + 20 : field.y + field.height + 31
        DialogButton {
            id: cancelBtn
            x: root.transferring ? transferBtn.x - 8 - width : 0
            label: qsTr("Cancel", "calling:k6z5fen3k")
            onClicked: root.close()
        }
        DialogButton {
            id: transferBtn
            visible: root.transferring
            x: parent.width - width
            primary: true; usable: root.canTransfer
            label: qsTr("Transfer", "calling:kbtxsfbl5")
            onClicked: root.done()
        }
        DialogButton {
            id: callBtn
            visible: !root.transferring
            x: chatBtn.x - 8 - width
            primary: true; usable: !!root.chosen
            label: qsTr("Start a call", "calling:k8y8c7nwg")
            onClicked: { const c = root.chosen; root.close(); root.consultByCall(c.id, c.name) }
        }
        DialogButton {
            id: chatBtn
            visible: !root.transferring
            x: parent.width - width
            usable: !!root.chosen
            label: qsTr("Open chat", "calling:k35ys1psy")
            onClicked: { const c = root.chosen; root.close(); root.consultByChat(c.id, c.name) }
        }
    }
}
