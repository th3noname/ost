// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

// The availability box of Teams' profile cards (the live persona card's
// RichAvailability panel, measured on winpc 2026-11-30 with OST Test 2's
// cards): a 0.67 #E0E0E0 hairline, radius 4, padding 8 by 10.
// - The 16 px presence glyph (margins 2) and, 12 to its right (42.7 in),
//   their presence and next free time ("Last seen 9 m ago • Free at 8:00
//   AM", 12/16 semibold; 14/19 on the full card) over "Work hours: …"
//   (12/16).
// - When their time zone is known: 8 under, a 1 px #E0E0E0 rule, then 8
//   under it a 20 px row with the 20 px clock and "{their time} - Same time
//   zone as you" (12/16).
// The compact card's box is 304.7 wide at 13, 206.7 (86.3 tall with work
// hours and the time); the full card's is 772.7 wide (89.3 tall).
Rectangle {
    id: box
    /// The window's theme, typed: read it as box.th.<token> (TASK-0666).
    readonly property Theme th: theme
    /// The full card's (14/19 first line) or the compact card's (12/16).
    property bool large: false
    property string presence: ""
    property string line: ""
    property string workHours: ""
    property string localTime: ""
    /// The full card's extra rows: their status message and where they
    /// work today.
    property string note: ""
    property string noteHtml: ""
    property string workLocation: ""
    readonly property real headerH: Math.max(20, first.height + (workHours ? 16 : 0))
    height: 0.67 + 8 + headerH + extras.height + (localTime ? 8 + 1 + 8 + 20 : 0) + 8 + 0.67
    radius: 4
    color: "transparent"
    border.width: 0.67; border.color: box.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF")

    PresenceBadge { x: 12.67; y: 10.67; total: 16; presence: box.presence || "Offline" }
    Column {
        x: 42.67; y: 8.67; width: box.width - x - 10.67
        Text {
            id: first
            width: parent.width; elide: Text.ElideRight
            textFormat: Text.PlainText
            text: box.line
            font.family: box.th.font; font.pixelSize: box.large ? 14 : 12; font.weight: Font.DemiBold
            lineHeight: box.large ? 19 : 16; lineHeightMode: Text.FixedHeight
            color: box.th.text
        }
        Text {
            visible: !!box.workHours
            width: parent.width; elide: Text.ElideRight
            textFormat: Text.PlainText
            text: box.workHours
            font.family: box.th.font; font.pixelSize: 12
            lineHeight: 16; lineHeightMode: Text.FixedHeight
            color: box.th.text
        }
    }
    Column {
        id: extras
        y: 8.67 + box.headerH
        width: box.width
        Item {
            visible: !!box.note
            width: parent.width; height: noteText.height + 8
            FluentIcon { x: 10.67; y: 8; name: "status-20"; size: 20; color: box.th.textStrong }
            Text { id: noteText; x: 42.67; y: 10; width: parent.width - 60; wrapMode: Text.Wrap; textFormat: Text.StyledText; text: box.noteHtml || box.th.esc(box.note); font.family: box.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: box.th.text }
        }
        Item {
            visible: box.workLocation === "Office" || box.workLocation === "Remote"
            width: parent.width; height: 28
            FluentIcon { x: 10.67; y: 8; name: box.workLocation === "Office" ? "building-20" : "home-20"; size: 20; color: box.th.textStrong }
            Text { x: 42.67; y: 10; text: box.workLocation === "Office" ? qsTr("In the office") : qsTr("Working remotely"); font.family: box.th.font; font.pixelSize: 12; color: box.th.text }
        }
    }
    Rectangle {
        visible: !!box.localTime
        x: 10.67; y: extras.y + extras.height + 8; width: box.width - 21.33; height: 1
        color: box.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF")
    }
    Item {
        visible: !!box.localTime
        y: extras.y + extras.height + 17; width: box.width; height: 20
        FluentIcon { x: 10.67; anchors.verticalCenter: parent.verticalCenter; name: "clock-20"; size: 20; color: box.th.textStrong }
        Text {
            x: 42.67; width: parent.width - x - 10.67; anchors.verticalCenter: parent.verticalCenter; elide: Text.ElideRight
            textFormat: Text.PlainText
            text: box.localTime
            font.family: box.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
            color: box.th.text
        }
    }
    Accessible.role: Accessible.Grouping
    Accessible.name: qsTr("Availability area")
    Accessible.description: [box.line, box.workHours, box.localTime].filter(x => x).join(". ")
}
