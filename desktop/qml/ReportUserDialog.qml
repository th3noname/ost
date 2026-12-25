// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Report a concern about someone on Teams free (a personal account's
// profile card ▸ More options ▸ Report a concern; Teams for personal use's
// report-concern-dialog, measured on teams.live.com 2026-11-29,
// TASK-0386): 600 wide, radius 8, padding 24; "Report a concern" (20/28
// semibold) with Close (32) at its end; "This report will only include
// the user's avatar."; eleven reasons as radio buttons (32 tall, 42 apart,
// labels 14 #616161); a 4-row details box ("Include details about the
// offensive behavior", at most 1000 characters, #F5F5F5); "Please do not
// provide any personal or sensitive information. Privacy and cookies";
// Cancel and Send (96 x 32; Send once a reason is picked). Send posts
// `{groupsServiceV2}/v1/users/{mri}/report` and shows Teams' "Thank you
// for reporting". (Never sent while testing.)
Popup {
    id: root
    // (Closed when a meeting's masking tightens: it names the person reported. TASK-0642.)
    property bool keepOnMasking: false
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    parent: Overlay.overlay
    modal: true; focus: true
    padding: 0
    // (763 tall as Teams, less in a short window: the reasons and details
    // then scroll, the footer and Cancel / Send stay at the bottom.)
    width: 600; height: stage === "thanks" ? thanksCol.height + 48 : Math.min(763, (parent ? parent.height : 763) - 24)
    anchors.centerIn: Overlay.overlay
    closePolicy: Popup.CloseOnEscape
    background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
    Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }

    property string mri: ""
    /// "form" or "thanks".
    property string stage: "form"
    property string reason: ""
    property bool sending: false
    property string error: ""
    property int seq: 0
    readonly property string reqId: "reportUser" + seq
    readonly property var reasons: [
        { key: "AdultNudity", label: qsTr("Sexually inappropriate") },
        { key: "Terrorism", label: qsTr("Terrorist or violent extremist content") },
        { key: "ChildEndangermentExploitation", label: qsTr("Child sexual exploitation or abuse") },
        { key: "ThreatsCyberbullyingHarassment", label: qsTr("Harassment or threats") },
        { key: "ImminentHarmToPersonsOrProperty", label: qsTr("Harm to persons or property (suicide, self-harm, eating disorders)") },
        { key: "VirusSpywareMalware", label: qsTr("Malware or viruses") },
        { key: "Fraud", label: qsTr("Fraud or spam") },
        { key: "HateSpeech", label: qsTr("Hate Speech") },
        { key: "AlcoholTobaccoDrugs", label: qsTr("Harmful substances") },
        { key: "NonConsensualAdultImages", label: qsTr("Non-consensual intimate imagery") },
        { key: "Other", label: qsTr("Other") }
    ]
    function show(who) { mri = who; stage = "form"; reason = ""; sending = false; error = ""; details.text = ""; open() }
    function send() {
        if (!reason || sending) return
        sending = true; error = ""; seq++
        Backends.core.eventsRequest("tflReportUser", reqId, JSON.stringify({ mri: mri, category: reason, notes: details.text }))
    }
    Connections {
        target: Backends.core
        function onEventsReply(id, json) {
            if (id !== root.reqId) return
            root.sending = false
            let v = {}
            try { v = JSON.parse(json) } catch (e) { v = { error: "Bad reply" } }
            if (v.ok) root.stage = "thanks"
            else root.error = qsTr("Report didn't send. Try again.")
        }
    }
    function stateForTest() { return { open: root.opened, stage: stage, mri: mri, reason: reason, canSend: !!reason && !sending, reasons: reasons.map(r => r.label) } }
    function pickForTest(i) { reason = reasons[i].key }

    contentItem: Item {
        // ---- The form ----
        Item {
            id: formBox
            anchors.fill: parent
            visible: root.stage === "form"
            Flickable {
                id: formFlick
                width: parent.width; height: parent.height - 85
                contentWidth: width; contentHeight: 678
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            Text {
                x: 25; y: 25
                text: qsTr("Report a concern")
                font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; lineHeight: 28; lineHeightMode: Text.FixedHeight; color: root.th.text
                Accessible.role: Accessible.Heading; Accessible.name: text
            }
            CloseX { x: 543; y: 25 }
            Text {
                x: 25; y: 65; width: 550; wrapMode: Text.Wrap
                text: qsTr("This report will only include the user's avatar.")
                font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
            }
            Column {
                x: 25; y: 100; width: 550; spacing: 10
                Repeater {
                    model: root.reasons
                    Item {
                        id: radio
                        required property var modelData
                        readonly property bool on: root.reason === modelData.key
                        width: Math.min(550, 32 + radioLabel.implicitWidth); height: 32
                        Rectangle {
                            x: 8; anchors.verticalCenter: parent.verticalCenter
                            width: 16; height: 16; radius: 8; color: "transparent"
                            border.width: 1; border.color: radio.on ? root.th.brand : radioHover.hovered ? root.th.text : root.th.textSecondary
                            Rectangle { visible: radio.on; anchors.centerIn: parent; width: 10; height: 10; radius: 5; color: root.th.brand }
                        }
                        Text {
                            id: radioLabel
                            x: 32; anchors.verticalCenter: parent.verticalCenter
                            textFormat: Text.PlainText
                            text: radio.modelData.label
                            font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                            color: radio.on || radioHover.hovered ? root.th.text : root.th.textSecondary
                        }
                        HoverHandler { id: radioHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.reason = radio.modelData.key }
                        Accessible.role: Accessible.RadioButton
                        Accessible.name: modelData.label
                        Accessible.checkable: true
                        Accessible.checked: on
                        Accessible.onPressAction: root.reason = modelData.key
                    }
                }
            }
            Rectangle {
                x: 25; y: 568; width: 550; height: 94; radius: 4
                color: root.th.pick("#F5F5F5", "#1F1F1F", "#000000")
                border.width: details.activeFocus ? 1 : 0; border.color: root.th.brand
                Flickable {
                    id: detailsFlick
                    anchors { fill: parent; leftMargin: 12; rightMargin: 12; topMargin: 6; bottomMargin: 6 }
                    contentHeight: details.contentHeight; clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    TextEdit {
                        id: details
                        width: detailsFlick.width
                        wrapMode: TextEdit.Wrap
                        font.family: root.th.font; font.pixelSize: 14; color: root.th.text
                        selectByMouse: true
                        onTextChanged: if (text.length > 1000) { const p = cursorPosition; text = text.substring(0, 1000); cursorPosition = Math.min(p, 1000) }
                        Text { visible: !details.text && !details.preeditText; text: qsTr("Include details about the offensive behavior"); font: details.font; color: root.th.textSecondary }
                        Accessible.role: Accessible.EditableText
                        Accessible.name: qsTr("Include details about the offensive behavior")
                    }
                }
            }
            Text {
                visible: !!root.error
                x: 25; y: 666; width: 550
                textFormat: Text.PlainText
                text: root.error; font.family: root.th.font; font.pixelSize: 12; color: root.th.redForeground1
                Accessible.role: Accessible.AlertMessage; Accessible.name: text
            }
            }
            Text {
                x: 25; y: parent.height - 85; width: 550; wrapMode: Text.Wrap
                text: qsTr("Please do not provide any personal or sensitive information.") + " <a href=\"https://go.microsoft.com/fwlink/?LinkId=521839\">" + qsTr("Privacy and cookies") + "</a>"
                textFormat: Text.StyledText; linkColor: root.th.brandForeground1
                onLinkActivated: l => Backends.core.openExternal(l)
                font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
                HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
            }
            DlgButton { x: 375; y: parent.height - 57; label: qsTr("Cancel"); onClicked: root.close() }
            DlgButton { x: 479; y: parent.height - 57; label: qsTr("Send"); primary: true; enabled: !!root.reason && !root.sending; onClicked: root.send() }
        }
        // ---- Thank you ----
        Column {
            id: thanksCol
            visible: root.stage === "thanks"
            x: 24; y: 24; width: parent.width - 48; spacing: 8
            Text {
                text: qsTr("Thank you for reporting")
                font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; lineHeight: 28; lineHeightMode: Text.FixedHeight; color: root.th.text
                Accessible.role: Accessible.Heading; Accessible.name: text
            }
            Text {
                width: parent.width; wrapMode: Text.Wrap
                text: qsTr("Thank you for reporting a concern to Microsoft. We take your safety seriously and are investigating your submission in accordance with our %1.").arg("<a href=\"https://go.microsoft.com/fwlink/?linkid=2112224\">" + qsTr("Code of Conduct") + "</a>")
                textFormat: Text.StyledText; linkColor: root.th.brandForeground1
                onLinkActivated: l => Backends.core.openExternal(l)
                font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
            }
            Item { width: 1; height: 16 }
            Item {
                width: parent.width; height: 32
                DlgButton { anchors.right: parent.right; label: qsTr("Close"); primary: true; onClicked: root.close() }
            }
        }
    }

    component CloseX: Rectangle {
        id: cx
        width: 32; height: 32; radius: 4
        color: cxHover.hovered ? root.th.menuHover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(cx, root.th.textStrong) }
        HoverHandler { id: cxHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.close() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Close")
    }
    component DlgButton: Rectangle {
        id: db
        property string label
        property bool primary: false
        signal clicked()
        width: Math.max(96, dbText.implicitWidth + 24); height: 32; radius: 4
        color: !enabled ? root.th.pick("#F0F0F0", "#404040", "#000000")
            : primary ? (dbHover.hovered ? root.th.brandHover : root.th.brandFill)
            : (dbHover.hovered ? root.th.rowHover : root.th.surface)
        border.width: primary && enabled ? 0 : 1; border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF")
        Text {
            id: dbText
            anchors.centerIn: parent; textFormat: Text.PlainText; text: db.label
            font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
            color: !db.enabled ? root.th.pick("#BDBDBD", "#5C5C5C", "#3FF23F") : db.primary ? root.th.onFill(db, "white") : root.th.onFill(db, root.th.text)
        }
        HoverHandler { id: dbHover; enabled: db.enabled; cursorShape: Qt.PointingHandCursor }
        TapHandler { enabled: db.enabled; onTapped: db.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: db.label
    }
}
