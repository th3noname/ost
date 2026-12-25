// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Effects
import com.ost.desktop

// Teams' recording notice and its explicit recording consent prompts
// (TASK-0513; measured in Teams desktop on testpc1/testpc2, Windows 11,
// 2026-12-03):
// - When a recording or transcript starts, or we join while one runs, the
//   notice says who started it and, when the meeting requires participant
//   agreement, asks for it or says we gave it, with the privacy policy
//   link (callBackend.callRecordingNotice). Teams' card: 318 wide, radius 8;
//   the record glyph (20) at 12,13 and the title (14/20, #242424) at
//   40,13 on one row, Dismiss at the end of that row; the text (14/20,
//   secondary) from 11,41, 285 wide, its link underlined; 9 below.
// - While our agreement is needed, unmuting, the camera or sharing asks
//   "Do you agree to the use of your audio and video?" (600 wide: padding
//   32, the 20/28 semibold title at 27, the text at 60, No / Yes 96 x 33,
//   8 apart, 20 below the text, 32 above the bottom). Yes sends our
//   agreement and then does what we asked; No sends our refusal and
//   leaves us view-only (callBackend.recordingConsent).
// - Whoever starts a recording or transcript is told first "First we'll
//   need everyone to agree" (Cancel / Continue), then the start dialog.
// The parent places it at the top of the stage, as its other alerts.
Item {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    width: card.width
    height: card.visible ? card.height : 0

    readonly property var info: {
        const j = Backends.call.callRecordingNotice
        if (!j) return null
        try { return JSON.parse(j) } catch (e) { return null }
    }
    /// The start the notice was closed for: a new start shows it again,
    /// and so does the next recording once this one stops.
    property string closedKey: ""
    onInfoChanged: if (!info) closedKey = ""
    /// Sending our answer failed: Teams' error alert in the notice's place.
    property var failure: null
    /// What waits on our answer ("mic", "camera", "share").
    property string pendingAction: ""
    /// What runs once the starter continues.
    property var afterContinue: null

    /// The tenant's privacy statement, else Teams' default for recording.
    readonly property string privacyUrl: !Backends.call.callPrivacyUrl || Backends.call.callPrivacyUrl === "https://go.microsoft.com/fwlink/p/?linkid=857875"
                                         ? "https://aka.ms/teamsprivacy" : Backends.call.callPrivacyUrl

    /// Ask the starter first when the meeting needs everyone's agreement
    /// (Teams' initiator mode of its consent dialog), then `start()`.
    function beforeStart(start) {
        if (!Backends.call.callRecordingConsentEnabled) { start(); return }
        root.afterContinue = start
        starterDialog.open()
    }

    /// The notice's height while it shows, else 0 (alerts go under it).
    readonly property real noticeHeight: card.visible ? card.height : 0
    Item {
        id: card
        visible: !!root.failure || (!!root.info && root.info.key !== root.closedKey)
        width: 318.7
        height: body.y + body.height + 9.33
        RectangularShadow { anchors.fill: surface; radius: 8; offset.y: 0.6; blur: 1.8; color: root.th.shadowAmbient }
        RectangularShadow { anchors.fill: surface; radius: 8; offset.y: 3.2; blur: 7.2; color: root.th.shadowKey }
        Rectangle { id: surface; anchors.fill: parent; radius: 8; color: root.th.surface }
        FluentIcon {
            x: 12; y: 13; size: 20
            name: root.failure ? "warning-20-filled" : (root.info && root.info.key === "t" ? "call-transcript-20" : "record-20")
            color: root.th.textStrong
        }
        Text {
            id: heading
            x: 40; y: 13; width: card.width - x - 44
            elide: Text.ElideRight
            lineHeight: 20; lineHeightMode: Text.FixedHeight
            textFormat: Text.PlainText
            text: root.failure ? root.failure.title : root.info ? root.info.title : ""
            font.family: root.th.font; font.pixelSize: 14
            color: root.th.text
        }
        Text {
            id: body
            x: 11; y: 41; width: 285
            wrapMode: Text.Wrap
            lineHeight: 20; lineHeightMode: Text.FixedHeight
            textFormat: root.failure ? Text.PlainText : Text.RichText
            // The notice's HTML comes from Rust (recording_consent::notice),
            // which escapes the names and the link.
            text: root.failure ? root.failure.text : root.th.linkCss(root.th.brandLink) + (root.info ? root.info.text : "")
            onLinkActivated: link => Backends.core.openExternal(link)
            HoverHandler { cursorShape: body.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
            font.family: root.th.font; font.pixelSize: 14
            color: root.th.textSecondary
        }
        Item {
            id: dismiss
            x: card.width - 35.2; y: 9; width: 28; height: 28
            FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: dismissHover.hovered ? root.th.brand : root.th.textSecondary }
            HoverHandler { id: dismissHover; cursorShape: Qt.PointingHandCursor }
            TapHandler {
                onTapped: {
                    if (root.failure) root.failure = null
                    else if (root.info) root.closedKey = root.info.key
                }
            }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Dismiss")
        }
        Accessible.role: Accessible.AlertMessage
        Accessible.name: heading.text + " " + (root.failure ? root.failure.text : root.info ? root.th.plain(root.info.text) : "")
    }

    // Teams' recording consent dialogs (Fluent dialog, 600 wide, padding 32).
    component ConsentDialog: Popup {
        id: dlg
        property string title
        property string text
        property string confirmText
        property string cancelText
        property string cancelName: cancelText
        signal confirmed()
        signal cancelled()
        parent: Overlay.overlay
        modal: true; focus: true
        padding: 0
        width: 600; height: buttons.y + 33 + 32
        anchors.centerIn: Overlay.overlay
        closePolicy: Popup.CloseOnEscape
        background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
        Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }
        Text {
            x: 32; y: 26; width: dlg.width - 64
            elide: Text.ElideRight
            lineHeight: 28; lineHeightMode: Text.FixedHeight
            textFormat: Text.PlainText
            text: dlg.title
            font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold
            color: root.th.text
        }
        Text {
            id: dlgBody
            x: 32; y: 60; width: dlg.width - 64
            wrapMode: Text.Wrap
            lineHeight: 20; lineHeightMode: Text.FixedHeight
            textFormat: Text.RichText
            text: root.th.linkCss(root.th.brandLink, true) + dlg.text
            onLinkActivated: link => Backends.core.openExternal(link)
            HoverHandler { cursorShape: dlgBody.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
            font.family: root.th.font; font.pixelSize: 14
            color: root.th.text
        }
        Row {
            id: buttons
            x: dlg.width - 32 - width
            y: dlgBody.y + dlgBody.height + 20
            spacing: 8
            Repeater {
                model: [{ label: dlg.cancelText, name: dlg.cancelName, primary: false }, { label: dlg.confirmText, name: dlg.confirmText, primary: true }]
                delegate: Rectangle {
                    id: btn
                    required property var modelData
                    width: Math.max(96, btnText.implicitWidth + 24); height: 33; radius: 4
                    color: modelData.primary ? (btnHover.hovered ? root.th.brandHover : root.th.brandFill)
                                             : (btnHover.hovered ? root.th.menuHover : root.th.surface)
                    border.color: modelData.primary ? "transparent" : root.th.stroke; border.width: 0.67
                    function activate() { dlg.close(); if (btn.modelData.primary) dlg.confirmed(); else dlg.cancelled() }
                    // Keyboard: Tab between No and Yes, Enter or Space
                    // answers; the focused one shows Fluent's focus ring.
                    activeFocusOnTab: true
                    focus: modelData.primary
                    Keys.onReturnPressed: activate()
                    Keys.onEnterPressed: activate()
                    Keys.onSpacePressed: activate()
                    Rectangle {
                        visible: btn.activeFocus
                        anchors.fill: parent; anchors.margins: -2
                        radius: 6; color: "transparent"
                        border.width: 2; border.color: root.th.text
                    }
                    Text {
                        id: btnText
                        anchors.centerIn: parent
                        textFormat: Text.PlainText
                        text: btn.modelData.label
                        font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                        color: root.th.onFill(btn, btn.modelData.primary ? root.th.textOnBrand : root.th.text)
                    }
                    HoverHandler { id: btnHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: btn.activate() }
                    Accessible.role: Accessible.Button
                    Accessible.name: btn.modelData.name
                    Accessible.focusable: true
                    Accessible.onPressAction: btn.activate()
                }
            }
        }
    }

    ConsentDialog {
        id: dialog
        title: qsTr("Do you agree to the use of your audio and video?")
        text: qsTr("By unmuting, turning on your camera, or sharing your screen, you agree to allow your content to be processed for features like recording, transcription and Copilot.")
              + " <a href=\"" + root.th.esc(root.privacyUrl) + "\">" + qsTr("Privacy policy", "calling:k6tsx7gnk") + "</a>"
        confirmText: qsTr("Yes")
        cancelText: qsTr("No")
        cancelName: qsTr("No. Reject to be recorded and transcribed.")
        onConfirmed: Backends.call.recordingConsent(true, root.pendingAction)
        onCancelled: Backends.call.recordingConsent(false, "")
    }

    ConsentDialog {
        id: starterDialog
        title: qsTr("First we'll need everyone to agree")
        text: qsTr("We'll turn off others' mic, camera, and content sharing until they agree to the use of their audio and video.")
              + " <a href=\"" + root.th.esc(root.privacyUrl) + "\">" + qsTr("Privacy policy", "calling:k6tsx7gnk") + "</a>"
        confirmText: qsTr("Continue")
        cancelText: qsTr("Cancel")
        onConfirmed: { const f = root.afterContinue; root.afterContinue = null; if (f) f() }
        onCancelled: root.afterContinue = null
    }

    Connections {
        target: Backends.call
        function onRecordingConsentAsked(action) {
            root.pendingAction = action
            root.failure = null
            if (!dialog.opened) dialog.open()
        }
        function onRecordingConsentFailed(agree) {
            root.failure = { title: qsTr("Something went wrong"), text: qsTr("We couldn't process your request. Try again.") }
        }
    }

    function stateForTest() {
        return { notice: card.visible, title: heading.text, text: root.info ? root.info.text : "", dialog: dialog.opened,
                 starter: starterDialog.opened, pending: root.pendingAction, required: Backends.call.callRecordingConsentRequired,
                 w: card.width, h: card.height, dialogH: dialog.height }
    }
    function answerForTest(agree) { if (agree) { dialog.close(); dialog.confirmed() } else { dialog.close(); dialog.cancelled() } }
    function continueForTest(go) { starterDialog.close(); if (go) starterDialog.confirmed(); else starterDialog.cancelled() }
}
