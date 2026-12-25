// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The message host (MessageHost.qml) with its components bound and its
// backends read through the Backends registry (lint round 3c): the menus it
// makes on demand (root.messageMenuNow() and the rest) read the host through
// its id. A right-click menu with its reaction strip, More actions, the
// translation menu, Who reacted and the reaction picker each open with no
// name that doesn't resolve and no required property left unset, which is
// how binding the components wrongly shows.
Item {
    id: top
    width: 900
    height: 700

    Ost.Theme { id: theme }
    // (Theme reads the regional formats from it.)
    Backend { id: backend; mockReturns: ({ regionalFormatsJson: JSON.stringify({ shortTime: "h:mm AP", longTime: "h:mm:ss AP", shortDate: "M/d/yyyy" }) }) }
    ChatBackend { id: chatBackend }
    SettingsBackend { id: settingsBackend; mockReturns: ({ translationSettingsJson: "{}" }) }
    AppHostBackend { id: appHostBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.chat = chatBackend
        Backends.settings = settingsBackend
        Backends.appHost = appHostBackend
    }

    Rectangle { id: anchor; x: 300; y: 200; width: 200; height: 60 }

    TestCase {
        name: "MessageHostBoundRows"
        when: windowShown

        readonly property var bad: /ReferenceError|is not defined|Required property|Cannot assign|Unable to assign \[undefined\]|is not a function|Cannot read property|Parse error/
        readonly property var message: ({ id: "1797900000001", sender: "OST Test 1", sender_mri: "8:orgid:a", text: "Hello", time: "2026-12-24T10:00:00Z", mine: false, reactions: [{ key: "like", variants: ["like"], count: 1, mine: false, users: [{ mri: "8:orgid:b", name: "OST Test 2", me: false, key: "like" }] }] })
        function host() {
            // Made here, so its type loads inside the test, where a warning
            // fails it.
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/MessageHost.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const h = createTemporaryObject(c, top, { width: 900, height: 700, messages: [message] })
            verify(h)
            return h
        }
        function find(item, test) {
            if (!item) return null
            if (test(item)) return item
            const kids = item.children || []
            for (let i = 0; i < kids.length; ++i) {
                const f = find(kids[i], test)
                if (f) return f
            }
            return null
        }
        function pick(menu, key) {
            const i = menu.items.findIndex(it => it.key === key)
            verify(i >= 0, key + " in " + JSON.stringify(menu.items.map(it => it.key)))
            menu.picked(i)
        }

        function test_the_menus_open_through_the_hosts_id() {
            failOnWarning(bad)
            const h = host()
            h.openMessageMenu(message, anchor, true, 10, 10, "chat", false)
            const menu = h.messageMenuNow()
            tryVerify(() => menu.opened, 3000, "the right-click menu")
            // Its reaction strip: a button per quick reaction, each with its
            // reaction handed in (modelData).
            const btn = find(menu.contentItem ? menu.contentItem.parent : null, o => o.modelData === h.quickReactions[0])
            verify(!!btn, "a quick reaction's button in the strip")
            // More actions, then the translation menu.
            pick(menu, "more")
            tryVerify(() => h.moreActionsMenuNow().items.length > 0, 3000, "More actions' items")
            menu.close()
            h.openMessageMenu(message, anchor, false, 0, 0, "chat", false)
            pick(h.messageMenuNow(), "translation")
            verify(h.translationMenuNow().items.length > 0, "the translation menu's items")
            h.messageMenuNow().close()
        }

        function test_who_reacted_and_the_picker_open_through_the_hosts_id() {
            failOnWarning(bad)
            const h = host()
            h.openWhoReacted(anchor, message.id, message.reactions[0], false, [])
            tryVerify(() => h.whoReactedNow().opened, 3000, "Who reacted")
            compare(h.whoReactedNow().messageId, message.id)
            h.whoReactedNow().close()
            h.openReactionPicker(message.id, anchor)
            tryVerify(() => h.reactionPickerNow().opened, 3000, "the reaction picker")
            h.reactionPickerNow().close()
        }
    }
}
