// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls

// Every `ToolTip.text: ...` shows in one tooltip the app shares, drawn by the
// Controls style's Text, which has no textFormat: Qt would guess rich text
// and load an <img> in a name someone typed. This makes that shared
// tooltip's text plain, as the app's own Texts are (TASK-0459, security
// review H-05; desktop/tests/qml_text_format.mjs).
Item {
    Component.onCompleted: {
        // (The style's text item, typed: a Text, or a Label, which is one.)
        const label = ToolTip.toolTip?.contentItem as Text
        if (label)
            label.textFormat = Text.PlainText
    }
}
