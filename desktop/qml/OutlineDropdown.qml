// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic

// Fluent's Dropdown, outline appearance (Pause notifications until's Time):
// 32 tall, radius 4, a 0.67 NeutralStroke1 border with a NeutralStrokeAccessible
// bottom (2 px brand while open), the value 14 px 12 in, chevron-down (20,
// #616161) 10 from the right. Its listbox opens below: Fluent's surface
// (radius 4, shadow16, padding 4), options 32 tall with the chosen one's
// check (16) 6 in and the text at 30; disabled options greyed and inert.
Item {
    id: root
    /// The window's theme, typed (one context lookup for the whole file). Not
    /// `th`: views built on this one (or making one) keep their own `th`.
    readonly property Theme fluentTheme: theme
    /// [{label, sublabel?, display? (the button's text), disabled?}]
    property var options: []
    property int current: 0
    property string accessibleName: ""
    /// Shown (#616161) while nothing is chosen.
    property string placeholder: ""
    signal picked(int index)
    /// The list is about to open (its options can be refreshed).
    signal opening()
    /// Fluent's filled-darker look (#F5F5F5, no outline or underline).
    property bool filled: false
    /// Room kept right of the label (the chevron's 30 and a gap); a narrow
    /// dropdown keeps less so its text fits.
    property real labelRight: 40
    /// The listbox's tallest (Teams' language lists: 340 with padding).
    property real maxListHeight: 300
    implicitWidth: 277.3; implicitHeight: 32
    // Keyboard (Fluent's Dropdown): Tab reaches it; Space, Enter or Down
    // open the list, where Up/Down move, Enter or Space picks and Esc
    // closes; Fluent's 2 px focus outline while it has the focus.
    activeFocusOnTab: enabled
    Keys.onPressed: e => {
        if (e.key === Qt.Key_Space || e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Down) {
            root.openList()
            e.accepted = true
        }
    }
    Rectangle {
        visible: root.activeFocus && !list.opened
        z: 2
        anchors.fill: parent; radius: 4
        color: "transparent"
        border.width: 2; border.color: root.fluentTheme.dark || root.fluentTheme.highContrast ? "#FFFFFF" : "#000000"
    }
    function openList() {
        // (The options are made the first time the list opens: TASK-0484.)
        if (!list.built) { list.built = true; view.forceLayout() }
        root.opening()
        // Below when it fits, else above.
        const w = root.Window.window
        const h = Math.min(view.contentHeight, root.maxListHeight) + 8
        list.y = (w && root.mapToItem(null, 0, root.height).y + h + 2 > w.height && root.mapToItem(null, 0, 0).y > h + 2) ? -h - 2 : root.height + 2
        list.open()
    }

    Rectangle {
        id: hcFill1
        anchors.fill: parent; radius: 4
        // (Fluent's NeutralBackground1: white, #292929 in Dark, black in
        // High contrast; Teams 26334's Notifications dropdowns, TASK-0670.)
        color: root.filled ? root.fluentTheme.pick("#F5F5F5", "#141414", "#000000") : root.fluentTheme.input
        border.color: root.filled ? "transparent" : !root.enabled ? root.fluentTheme.pick("#E0E0E0", "#424242", "#FFFFFF") : hover.hovered ? root.fluentTheme.strokeHover : root.fluentTheme.stroke; border.width: 0.67
        Rectangle { visible: !root.filled || list.opened; anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: list.opened ? 2 : root.fluentTheme.tableBorder; color: list.opened ? root.fluentTheme.brand : root.enabled ? root.fluentTheme.textSecondary : root.fluentTheme.pick("#E0E0E0", "#424242", "#000000") }
        Text {
            x: 12; anchors.verticalCenter: parent.verticalCenter
            width: parent.width - 12 - root.labelRight; elide: Text.ElideRight
            textFormat: Text.PlainText
            text: root.options.length && root.current >= 0 ? (root.options[root.current].display || root.options[root.current].label) : root.placeholder
            font.family: root.fluentTheme.font; font.pixelSize: 14; color: root.fluentTheme.onFill(hcFill1, !root.enabled ? root.fluentTheme.disabled : root.current >= 0 ? root.fluentTheme.text : root.fluentTheme.textSecondary)
        }
        FluentIcon { anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-20"; size: 20; color: root.fluentTheme.onFill(hcFill1, root.enabled ? root.fluentTheme.textSecondary : root.fluentTheme.disabled) }
        HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: list.opened ? list.close() : root.openList() }
        Accessible.role: Accessible.ComboBox
        Accessible.name: root.accessibleName + (root.options.length && root.current >= 0 ? ", " + root.options[root.current].label : "")
    }
    Popup {
        id: list
        property bool built: false
        onAboutToShow: if (!built) { built = true; view.forceLayout() }
        // (takes the keyboard while open)
        focus: true
        y: root.height + 2; width: root.width
        padding: 4
        height: Math.min(view.contentHeight, root.maxListHeight) + 8
        // (The same #292929 in Dark: Teams 26334's listbox, TASK-0670.)
        background: FluentSurface { depth: 16; radius: 4; color: root.fluentTheme.menu }
        onOpened: { view.currentIndex = Math.max(0, root.current); view.positionViewAtIndex(Math.max(0, root.current), ListView.Center); view.forceActiveFocus() }
        onClosed: if (view.activeFocus) root.forceActiveFocus()
        contentItem: ListView {
            id: view
            clip: true
            function step(d) {
                for (let i = currentIndex + d; i >= 0 && i < count; i += d)
                    if (!(root.options[i] || {}).disabled) { currentIndex = i; positionViewAtIndex(i, ListView.Contain); return }
            }
            Keys.onUpPressed: step(-1)
            Keys.onDownPressed: step(1)
            Keys.onReturnPressed: pickCurrent()
            Keys.onEnterPressed: pickCurrent()
            Keys.onSpacePressed: pickCurrent()
            function pickCurrent() { if (currentIndex >= 0 && !(root.options[currentIndex] || {}).disabled) { root.picked(currentIndex); list.close() } }
            model: list.built ? root.options : []
            // Fluent's listbox: 2 px between options (measured on winpc
            // 2026-11-19: voicemail rules and shortcut profiles).
            spacing: 2
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            delegate: Rectangle {
                id: opt
                required property var modelData
                required property int index
                readonly property bool usable: !modelData.disabled
                // A long label wraps onto 20 px lines, 6 above and below
                // (Teams' voicemail rules: 32 or 52 tall, measured
                // 2026-11-19).
                // A sublabel (12/16 #616161) goes under the label (Teams'
                // shortcut profiles: 48 tall).
                width: view.width; height: Math.max(32, optCol.height + 12); radius: 4
                color: (optHover.hovered || (view.activeFocus && view.currentIndex === opt.index)) && usable ? root.fluentTheme.menuHover : "transparent"
                FluentIcon { visible: opt.index === root.current; x: 6; anchors.verticalCenter: parent.verticalCenter; name: "checkmark-16"; size: 16; color: root.fluentTheme.onFill(opt, root.fluentTheme.text) }
                Column {
                    id: optCol
                    x: 30; width: opt.width - 38; anchors.verticalCenter: parent.verticalCenter
                    Text { width: parent.width; wrapMode: Text.Wrap; lineHeight: 20; lineHeightMode: Text.FixedHeight; textFormat: Text.PlainText; text: opt.modelData.label; font.family: root.fluentTheme.font; font.pixelSize: 14; color: root.fluentTheme.onFill(opt, opt.usable ? root.fluentTheme.text : root.fluentTheme.disabled) }
                    Text { visible: !!opt.modelData.sublabel; width: parent.width; wrapMode: Text.Wrap; lineHeight: 16; lineHeightMode: Text.FixedHeight; textFormat: Text.PlainText; text: opt.modelData.sublabel || ""; font.family: root.fluentTheme.font; font.pixelSize: 12; color: root.fluentTheme.onFill(opt, root.fluentTheme.textSecondary) }
                }
                HoverHandler { id: optHover; cursorShape: opt.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
                TapHandler { enabled: opt.usable; onTapped: { root.picked(opt.index); list.close() } }
                Accessible.role: Accessible.ListItem
                Accessible.name: opt.modelData.label
            }
        }
    }
}
