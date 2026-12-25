// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls
import QtTest
import "../qml" as Ost

// MessageStatusIcons.qml with its component behaviour bound (TASK-0782):
// the saved and reminder icons' tooltips, made on hover from components,
// read the row's message and theme through its id: Teams' "Saved by you"
// text, and "Reminder due on M/D." for a reminder on another day.
Item {
    id: top
    width: 300
    height: 200

    Ost.Theme { id: theme }

    TestCase {
        name: "MessageStatusIcons"
        when: windowShown

        function loaders(item, out) {
            if (item instanceof Loader) out.push(item)
            for (let i = 0; i < item.children.length; ++i) loaders(item.children[i], out)
            return out
        }

        function test_the_icons_tooltips_say_what_teams_says() {
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/MessageStatusIcons.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const due = new Date(2030, 2, 7, 9, 30).getTime()
            const row = createTemporaryObject(c, top, { x: 50, y: 100, message: { saved: true, reminder_due: due } })
            verify(row)
            compare(row.children.filter(i => i.visible).length, 2)
            const [saved, reminder] = loaders(row, [])
            verify(saved && reminder)
            mouseMove(row.children[0], 8, 8)
            tryVerify(() => !!saved.item, 2000, "the saved tooltip is made on hover")
            compare(saved.item.contentItem.text, "Saved by you. Others won't see that it was saved.")
            mouseMove(row.children[1], 8, 8)
            tryVerify(() => !!reminder.item, 2000, "the reminder tooltip is made on hover")
            compare(reminder.item.contentItem.text, "Reminder due on 3/7.")
        }
    }
}
