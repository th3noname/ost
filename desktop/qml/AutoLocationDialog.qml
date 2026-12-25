// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls

// Teams' "Why set my work location automatically?" dialog (Settings ▸
// Privacy ▸ Manage my work location ▸ "Learn about automatically setting a
// work location"; measured on winpc 2026-11-15): 600 wide, radius 8,
// centred on the window; Teams' illustration across the top (598.67 x
// 319.33, inset by the 0.67 border); the title (20/28 semibold) 24.67 in
// and 24 under the picture; two paragraphs (14/20) 16 and 20 apart; then
// the buttons (31.33 tall, 8 apart) 36 under the text at the bottom right,
// 24.67 from the edges. With the setting off: "Not now" (96) and the
// primary "Set my location automatically"; with it on: "Got it" (96,
// primary).
Popup {
    id: root
    /// The window's theme, typed: read it as root.th.<token> (TASK-0666).
    readonly property Theme th: theme
    onAboutToShow: inside.active = true
    parent: Overlay.overlay
    modal: true; focus: true
    padding: 0
    /// The automatic work location is on now.
    property bool settingOn: false
    /// "Set my location automatically" was chosen.
    signal turnOn()
    width: 600; height: buttonsBottom + 24.67
    // Where the buttons end (the dialog's height follows them).
    property real buttonsBottom: 0
    anchors.centerIn: Overlay.overlay
    closePolicy: Popup.CloseOnEscape
    background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
    Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }
    // What it shows, made when it first opens (TASK-0492).
    Loader {
        id: inside
        active: false
        width: root.availableWidth; height: root.availableHeight
        sourceComponent: Component {
            Item {
                width: root.availableWidth; height: root.availableHeight
                Binding { target: root; property: "buttonsBottom"; value: buttons.y + buttons.height }
                Item {
                    x: 0.67; y: 0.67; width: 598.67; height: 319.33
                    clip: true
                    // Rounded top corners, as the dialog's.
                    Rectangle {
                        anchors.fill: parent; anchors.bottomMargin: -8
                        radius: 7.33; color: "transparent"
                        clip: true
                        Image {
                            width: 598.67; height: 319.33
                            source: visible ? "../assets/illustrations/work-location-auto.png" : ""
                            fillMode: Image.PreserveAspectCrop
                            smooth: true; mipmap: true
                        }
                    }
                    Accessible.role: Accessible.Graphic
                    Accessible.name: qsTr("An office building on a desk")
                }
                Text {
                    id: title
                    x: 24.67; y: 343.9; width: 550.67
                    text: qsTr("Why set my work location automatically?")
                    wrapMode: Text.Wrap
                    font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; lineHeight: 28; lineHeightMode: Text.FixedHeight
                    color: root.th.text
                    Accessible.role: Accessible.Heading
                    Accessible.name: text
                }
                Text {
                    id: para1
                    x: 24.67; y: title.y + title.height + 16; width: 550.67
                    text: qsTr("Each time you connect to your organization's networks or devices, your profile card will show you're in the office.")
                    wrapMode: Text.Wrap
                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                    color: root.th.text
                }
                Text {
                    id: para2
                    x: 24.67; y: para1.y + para1.height + 20; width: 550.67
                    text: qsTr("Your admin provides this option to help everyone better connect with each other when in the office. You can turn this on or off in Settings.")
                    wrapMode: Text.Wrap
                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                    color: root.th.text
                }
                Row {
                    id: buttons
                    x: root.width - 24.67 - width; y: para2.y + para2.height + 36
                    spacing: 8
                    component DialogButton: Rectangle {
                        id: db
                        /// The window's theme, typed: read it as db.th.<token> (TASK-0666).
                        readonly property Theme th: theme
                        property string label
                        property bool primary: false
                        signal clicked()
                        width: Math.max(96, dbText.implicitWidth + 24); height: 31.33; radius: 4
                        color: primary ? (dbHover.hovered ? db.th.brandHover : db.th.brandFill) : (dbHover.hovered ? db.th.menuHover : db.th.surface)
                        border.color: db.th.stroke; border.width: primary ? 0 : 0.67
                        Text { id: dbText; anchors.centerIn: parent; textFormat: Text.PlainText; text: db.label; font.family: db.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: db.th.onFill(db, db.primary ? db.th.textOnBrand : db.th.text) }
                        HoverHandler { id: dbHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: db.clicked() }
                        Accessible.role: Accessible.Button
                        Accessible.name: label
                        Accessible.onPressAction: db.clicked()
                    }
                    DialogButton { visible: !root.settingOn; label: qsTr("Not now"); onClicked: root.close() }
                    DialogButton { visible: !root.settingOn; primary: true; label: qsTr("Set my location automatically"); onClicked: { root.close(); root.turnOn() } }
                    DialogButton { visible: root.settingOn; primary: true; label: qsTr("Got it"); onClicked: root.close() }
                }
            }
        }
    }
}
