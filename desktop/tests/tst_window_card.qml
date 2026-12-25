// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// Settings ▸ General's separate window cards (WindowCard.qml, TASK-0675), as
// Teams 26334's: clicking a tile saves the choice where Teams keeps it (the
// content's on this device, pages' and new chats' synced: window_cards.mjs'
// STORES), the card shows it, and so does a fresh one made afterwards (the
// page opened again, or OST started again). Then the tiles as a radio
// group as Teams' (named Main window and New window, no description, the
// group unnamed), Tab to the chosen one, and the
// arrows choosing the other. Settings' backend is the com.ost.desktop
// stand-in, keeping what is saved in `store`. Offscreen
// (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 900
    height: 700

    // What the card reads from Main.qml's context.
    QtObject {
        id: backend
        function regionalFormatsJson() { return "{}" }
        function rtlFlipIconsJson() { return "[]" }
        property int emoticonsVersion: 0
        function picture(p) { return "" }
    }
    Ost.Theme { id: theme }
    SettingsBackend { id: settingsBackend }
    // (The views read their backends through the Backends registry,
    // TASK-0846: its members are these stand-ins.)
    Component.onCompleted: { Backends.core = backend; Backends.settings = settingsBackend }

    // This device's settings and the synced props, as the backend keeps
    // them (changed in place, as the backend's own state).
    property var store: ({ local: {}, props: {} })
    function publish() { settingsBackend.settingsJson = JSON.stringify({ props: root.store.props, loaded: true }) }
    function merge(into, patch) {
        for (const k of Object.keys(patch)) {
            const v = patch[k]
            if (v !== null && typeof v === "object") { if (typeof into[k] !== "object" || into[k] === null) into[k] = {}; root.merge(into[k], v) }
            else into[k] = v
        }
    }

    Component { id: maker; Ost.WindowCard { width: 800; th: theme; settings: settingsBackend } }
    property var card: null
    function make(key) {
        if (root.card) root.card.destroy()
        root.card = maker.createObject(root, { key: key })
        return root.card
    }

    TestCase {
        name: "WindowCard"
        when: windowShown

        function init() {
            // (Any warning fails it but the icons' provider, which only the
            // app registers.)
            failOnWarning(/^(?![\s\S]*Invalid image provider: image:\/\/fluent)/)
            root.store = { local: {}, props: {} }
            settingsBackend.mockReturns = ({
                setting: n => root.store.local[n] || "",
                setSetting: (n, v) => { root.store.local[n] = v },
                changeSetting: (kind, name, json) => {
                    if (kind !== "prop") return
                    if (!root.store.props[name]) root.store.props[name] = {}
                    root.merge(root.store.props[name], JSON.parse(json))
                    root.publish()
                }
            })
            settingsBackend.mockCalls = []
            root.publish()
        }
        function cleanup() { if (root.card) { root.card.destroy(); root.card = null } }

        function saves() { return settingsBackend.mockCalls.filter(c => c[0] === "setSetting" || c[0] === "changeSetting") }

        function test_each_tile_saves_where_teams_keeps_it_and_a_fresh_card_shows_it_data() {
            return [
                { tag: "content", key: "content", title: "Opening content in OST windows",
                  popout: ["setSetting", "openContentIn", "popout"], main: ["setSetting", "openContentIn", "main"] },
                { tag: "pages", key: "pages", title: "Open pages in OST window",
                  popout: ["changeSetting", "prop", "userPersonalSettings", '{"messagingSettings":{"shouldOpenFCMInNewWindow":true}}'],
                  main: ["changeSetting", "prop", "userPersonalSettings", '{"messagingSettings":{"shouldOpenFCMInNewWindow":false}}'] },
                { tag: "chats", key: "chats", title: "Starting chats",
                  popout: ["changeSetting", "prop", "userPersonalSettings", '{"messagingSettings":{"alwaysPopOutNewChat":true}}'],
                  main: ["changeSetting", "prop", "userPersonalSettings", '{"messagingSettings":{"alwaysPopOutNewChat":false}}'] }
            ]
        }
        function test_each_tile_saves_where_teams_keeps_it_and_a_fresh_card_shows_it(d) {
            let c = root.make(d.key)
            compare(c.title, d.title)
            let t = c.tilesForTest()
            waitForRendering(c)
            // Nothing saved: the main window, as Teams.
            verify(t[0].checked && !t[1].checked, "the main window at first")
            mouseClick(t[1])
            compare(JSON.stringify(saves()), JSON.stringify([d.popout]), "the new window's save")
            verify(c.popout && t[1].checked && !t[0].checked, "the new window chosen")
            // A fresh card (Settings opened again): it reads it back.
            c = root.make(d.key)
            t = c.tilesForTest()
            waitForRendering(c)
            verify(c.popout && t[1].checked && !t[0].checked, "the new window after a fresh load")
            mouseClick(t[0])
            compare(JSON.stringify(saves()), JSON.stringify([d.popout, d.main]), "the main window's save")
            verify(!c.popout && t[0].checked, "the main window chosen")
            c = root.make(d.key)
            t = c.tilesForTest()
            verify(!c.popout && t[0].checked && !t[1].checked, "the main window after a fresh load")
        }

        function test_the_tiles_are_a_radio_group() {
            const c = root.make("chats")
            const t = c.tilesForTest()
            waitForRendering(c)
            // Names, role and state.
            compare(t.map(x => x.Accessible.name), ["Main window", "New window"])
            compare(t.map(x => x.Accessible.role), [Accessible.RadioButton, Accessible.RadioButton])
            compare(t.map(x => x.Accessible.checked), [true, false])
            // (Teams 26334, testpc2 2026-12-22: no description, and the
            // group has no name.)
            compare(t.map(x => x.Accessible.description), ["", ""])
            compare(t[0].parent.Accessible.role, Accessible.Grouping)
            compare(t[0].parent.Accessible.name, "")
            // The card's title and subtitle stay readable before the tiles,
            // as text (as on Teams' page), so a screen reader still has the
            // card's name. (Qt Quick's Text items are static text to a
            // screen reader once accessibility is on, which offscreen it
            // isn't: here, that they're there, shown and not ignored.)
            const texts = []
            const walk = it => { for (var i = 0; i < it.children.length; i++) { var k = it.children[i]; if (k.visible && typeof k.text === "string" && k.text) texts.push(k); walk(k) } }
            walk(c)
            const before = s => texts.find(k => k.text === s && !k.Accessible.ignored && k.mapToItem(c, 0, 0).y < t[0].mapToItem(c, 0, 0).y)
            verify(before("Starting chats"), "the title, as text before the tiles")
            verify(before("Create new chats in the main window or a new window. This will only apply to this account."), "the subtitle, as text before the tiles")
            // Tab reaches the chosen tile only.
            compare(t.map(x => x.activeFocusOnTab), [true, false])
            t[0].forceActiveFocus()
            // Each arrow, on either tile, chooses the other tile and moves
            // to it (radios wrap: with two, every arrow reaches the other).
            // Each key twice: once on each tile.
            const keys = [Qt.Key_Right, Qt.Key_Right, Qt.Key_Down, Qt.Key_Down, Qt.Key_Left, Qt.Key_Left, Qt.Key_Up, Qt.Key_Up]
            for (let i = 0; i < keys.length; i++) {
                keyClick(keys[i])
                const now = i % 2 === 0 ? 1 : 0
                verify(t[now].activeFocus, "focus on tile " + now + " after key " + i)
                verify(t[now].checked && !t[1 - now].checked, "tile " + now + " chosen after key " + i)
                compare(t.map(x => x.Accessible.checked), [now === 0, now === 1])
                compare(t.map(x => x.activeFocusOnTab), [now === 0, now === 1], "Tab reaches the chosen one")
            }
            compare(saves().length, 8, "one save per arrow")
            // Space on the focused, chosen tile keeps it.
            keyClick(Qt.Key_Space)
            verify(t[0].checked && t[0].activeFocus)
        }
    }
}
