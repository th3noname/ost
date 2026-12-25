// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import "roving.mjs" as Roving

// A Column that is a bar by keyboard, as Teams' app bar is (TASK-0857): one
// Tab stop, Up / Down through `items`, Home / End, Enter or Space pressing
// the focused item, stopping at the ends unless `wrap` (roving.mjs). Use it
// in place of the Column that holds the items:
// `RovingColumn { items: [rep]; Repeater { id: rep … } }`.
Column {
    id: group
    activeFocusOnTab: true
    /// The items, in order (a Repeater stands for its items).
    property list<Item> items
    /// Past the last item the arrows go round to the first, and back.
    property bool wrap: false
    /// The item Tab lands on: the one the arrows left, or set it (a tab
    /// list's selected tab). None yet, or hidden or disabled, the first.
    property Item current: null
    /// (current's place, for when it's made anew.)
    property int lastIndex: -1
    onActiveFocusChanged: if (activeFocus) Roving.entered(group)
    Keys.onPressed: e => {
        e.accepted = Roving.keyPressed(group, e, group.Window.activeFocusItem, true, Application.layoutDirection === Qt.RightToLeft, it => it.Accessible.pressAction())
    }
}
