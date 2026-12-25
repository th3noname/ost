// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// Whether the keyboard is inside an item: the window's active focus item is
// the item or one of its descendants. QML's own activeFocus is true for a
// focus scope with focus in it, but not for a plain Item: LoopCard's Loop
// page is a plain Item, so its activeFocus stays false while its web view
// has the keyboard (TASK-0936: the calendar card's glow while focus is
// inside, Teams' outerHoverFocus).
// desktop/tests/focus_within.test.mjs runs it under Node.

/// True when `focused` is `ancestor` or inside it.
export function within(focused, ancestor) {
    if (!ancestor) return false;
    for (let i = focused; i; i = i.parent) if (i === ancestor) return true;
    return false;
}
