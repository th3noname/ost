// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls
import QtMultimedia


// Teams' join CAPTCHA (calling-app "HIP-Captcha" dialog, TASK-0625):
// "Verify you're a real person", the challenge (a picture, or a recording
// with its play button), the box for the answer, "Verify with audio
// instead" / "Verify with an image instead" (ECS
// enableMeetingJoinCaptchaAudio), then Submit and Refresh. Close (or
// Escape) cancels the join. The challenge comes from
// callBackend.fetchPrejoinCaptcha. Its size follows OST's Fluent dialogs;
// not measured against Teams (the test tenant's meetings don't ask).
Popup {
    id: root
    /// The window's theme and call backend (its creator passes them in).
    property Theme th
    property var calls: null
    parent: Overlay.overlay
    modal: true; focus: true
    padding: 0
    width: Math.min(480, parent ? parent.width - 32 : 480)
    height: content.implicitHeight + 49.33
    anchors.centerIn: Overlay.overlay
    closePolicy: Popup.CloseOnEscape
    background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
    Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }
    /// {loading, error, dataUrl, kind} from callBackend.prejoinCaptchaJson.
    readonly property var captcha: root.calls.prejoinCaptchaJson ? JSON.parse(root.calls.prejoinCaptchaJson) : ({})
    readonly property bool audio: captcha.kind === "Audio"
    readonly property bool ready: !captcha.loading && !captcha.error && !!captcha.dataUrl
    property bool submitted: false
    // (No meeting's people, and closing it cancels the join: it stays when
    // a meeting's masking tightens; TASK-0642.)
    property bool keepOnMasking: true
    signal submit(string solution)
    signal cancelled()
    onClosed: if (!submitted) cancelled()
    function show(kind) { submitted = false; field.text = ""; root.calls.fetchPrejoinCaptcha(kind || "Visual"); open(); field.forceActiveFocus() }
    function send() { if (!field.text.trim() || !ready) return; submitted = true; close(); submit(field.text.trim()) }

    Column {
        id: content
        x: 24.67; y: 24.67; width: root.width - 49.33
        spacing: 12
        Item {
            width: parent.width; height: 31.33
            Text {
                width: parent.width - 40; height: parent.height
                verticalAlignment: Text.AlignVCenter
                text: qsTr("Verify you're a real person")
                font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold
                color: root.th.text
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            Rectangle {
                id: hcFill1
                anchors.right: parent.right; width: 32; height: 31.33; radius: 4
                color: closeHover.hovered ? root.th.menuHover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(hcFill1, root.th.textStrong) }
                HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.close() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Close")
            }
        }
        Text {
            width: parent.width
            wrapMode: Text.Wrap
            text: root.audio ? qsTr("Click the play button to hear a short audio clip. Then enter the words you hear into the box below, in any order. Use of capitals and spaces is optional.")
                             : qsTr("Type the characters you see")
            font.family: root.th.font; font.pixelSize: 14
            color: root.th.text
        }
        // The challenge: the picture, or the recording's play button.
        Rectangle {
            id: hcFill2
            width: parent.width; height: root.audio ? 56 : 120; radius: 4
            color: root.th.inputFilled
            BusyIndicator { anchors.centerIn: parent; running: !!root.captcha.loading; visible: running; width: 28; height: 28 }
            Text {
                visible: !!root.captcha.error
                anchors.centerIn: parent; width: parent.width - 24
                horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
                text: qsTr("Something went wrong. Please try again later.")
                font.family: root.th.font; font.pixelSize: 14
                color: root.th.danger
            }
            Image {
                visible: root.ready && !root.audio
                anchors.centerIn: parent
                width: Math.min(parent.width - 16, sourceSize.width); height: Math.min(parent.height - 16, sourceSize.height)
                fillMode: Image.PreserveAspectFit
                source: visible ? root.captcha.dataUrl : ""
                Accessible.role: Accessible.Graphic
                Accessible.name: qsTr("CAPTCHA Image")
            }
            MediaPlayer {
                id: player
                source: root.ready && root.audio ? root.captcha.dataUrl : ""
                audioOutput: AudioOutput {}
            }
            Rectangle {
                id: hcFill3
                visible: root.ready && root.audio
                anchors.centerIn: parent; width: 40; height: 40; radius: 20
                color: playHover.hovered ? root.th.brandHover : root.th.brandFill
                FluentIcon { anchors.centerIn: parent; name: player.playbackState === MediaPlayer.PlayingState ? "pause-20" : "play-20"; size: 20; color: root.th.onFill(hcFill3, root.th.textOnBrand) }
                HoverHandler { id: playHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: player.playbackState === MediaPlayer.PlayingState ? player.pause() : player.play() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Play captcha audio")
            }
        }
        Rectangle {
            id: hcFill4
            width: parent.width; height: 32; radius: 4
            color: root.th.surface
            border.color: root.th.stroke; border.width: 0.67
            Rectangle {
                anchors.bottom: parent.bottom; anchors.horizontalCenter: parent.horizontalCenter
                width: parent.width - 2; height: field.activeFocus ? 2 : root.th.tableBorder
                color: field.activeFocus ? root.th.brand : root.th.textSecondary
            }
            TextInput {
                id: field
                x: 12; width: parent.width - 24; height: 32
                verticalAlignment: TextInput.AlignVCenter
                enabled: root.ready
                font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFill4, root.th.text)
                selectByMouse: true; clip: true
                onAccepted: root.send()
                Accessible.role: Accessible.EditableText
                Accessible.name: placeholder.text
                Text {
                    id: placeholder
                    visible: !field.text.length
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.audio ? qsTr("Type what you hear") : qsTr("Type the characters you see")
                    font: field.font; color: root.th.onFill(hcFill4, root.th.textSecondary)
                }
            }
        }
        // Teams' switch to the other kind (its HIP-Captcha-Switch-Type link).
        Text {
            visible: root.audioAllowed
            text: root.audio ? qsTr("Verify with an image instead") : qsTr("Verify with audio instead")
            font.family: root.th.font; font.pixelSize: 14; font.underline: switchHover.hovered
            color: root.th.brandForeground1
            HoverHandler { id: switchHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { field.text = ""; root.calls.fetchPrejoinCaptcha(root.audio ? "Visual" : "Audio") } }
            Accessible.role: Accessible.Link
            Accessible.name: text
        }
        Row {
            width: parent.width; spacing: 8
            Rectangle {
                id: hcFill5
                width: (parent.width - 8) / 2; height: 32; radius: 4
                readonly property bool on: root.ready && field.text.trim().length > 0
                color: !on ? root.th.bgDisabled : submitHover.hovered ? root.th.brandHover : root.th.brandFill
                Row {
                    anchors.centerIn: parent; spacing: 6
                    FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "checkmark-20"; size: 20; color: root.th.onFill(hcFill5, hcFill5.on ? root.th.textOnBrand : root.th.disabled) }
                    Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Submit"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill5, hcFill5.on ? root.th.textOnBrand : root.th.disabled) }
                }
                HoverHandler { id: submitHover; cursorShape: hcFill5.on ? Qt.PointingHandCursor : Qt.ArrowCursor }
                TapHandler { enabled: hcFill5.on; onTapped: root.send() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Submit the Captcha challenge")
            }
            Rectangle {
                id: hcFill6
                width: (parent.width - 8) / 2; height: 32; radius: 4
                color: refreshHover.hovered ? root.th.menuHover : root.th.surface
                border.color: root.th.stroke; border.width: 0.67
                Row {
                    anchors.centerIn: parent; spacing: 6
                    FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "arrow-clockwise-20"; size: 20; color: root.th.onFill(hcFill6, root.th.textStrong) }
                    Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Refresh"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill6, root.th.text) }
                }
                HoverHandler { id: refreshHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { field.text = ""; root.calls.fetchPrejoinCaptcha(root.audio ? "Audio" : "Visual") } }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Refresh the Captcha challenge")
            }
        }
    }
    /// ECS enableMeetingJoinCaptchaAudio (the audio challenge offered).
    property bool audioAllowed: true
}
