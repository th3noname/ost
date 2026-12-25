// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

import com.ost.desktop
// Teams' Undo after your deleted post's or reply's tombstone in a posts
// channel and its post view (message-undo-delete-btn, 4584 `W`; shown
// while the message can be restored, TASK-0418). Measured on winpc
// 2026-12-01 (Teams desktop 26304, OST test channel): a transparent button
// right after the italic "This message has been deleted.", its text 2
// after the tombstone's on the same line, 14/20 semibold, underlined,
// #4F52B2 (#444791 hovered). Restores the message (undeleteMessage).
Text {
    id: undo
    /// The window's theme, typed: read it as undo.th.<token> (TASK-0666).
    readonly property Theme th: theme
    property string messageId: ""
    /// Where the tombstone's text starts (the button follows its end).
    property real tombX: 0
    /// The width from there to the end of the row. Narrower than the
    /// tombstone and the button, the tombstone wraps beside the button
    /// (Teams' row doesn't wrap): its host gives it `room - reserve`.
    property real room: Infinity
    readonly property real reserve: implicitWidth + 2
    x: tombX + Math.min(tomb.advanceWidth, room - reserve) + 2
    text: qsTr("Undo")
    font.family: undo.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
    font.underline: true
    lineHeight: 20; lineHeightMode: Text.FixedHeight
    color: hover.hovered ? undo.th.brandForeground2 : undo.th.brandLink
    TextMetrics {
        id: tomb
        font.family: undo.th.font; font.pixelSize: undo.th.base; font.italic: true
        text: qsTr("This message has been deleted.")
    }
    function restore() { if (undo.messageId) Backends.chat.undoDeleteMessage(undo.messageId) }
    HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
    TapHandler { onTapped: undo.restore() }
    activeFocusOnTab: true
    Keys.onReturnPressed: undo.restore()
    Keys.onSpacePressed: undo.restore()
    Accessible.role: Accessible.Button
    Accessible.name: text
    Accessible.onPressAction: undo.restore()
}
