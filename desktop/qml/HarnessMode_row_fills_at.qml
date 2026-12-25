// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --row-fills-at
//
// A test-harness mode (TASK-0866), moved out of HarnessTimers.qml. Only
// test-harness builds have it (desktop/build.rs). HarnessTimers.qml makes
// it when the run has one of the flags above ("always": in every harness
// run), in its own context: harness.<name>, HarnessTimers.qml's ids and
// Main.qml's (window, backend, ...) are in scope here as they were there.
// tools/harness/harness_modes.py check keeps that line in step with the
// blocks' own running conditions.

import QtQuick
// The names this file reads unqualified are HarnessTimers.qml's and
// Main.qml's (its context), which the linter can't see from here:
// qmllint disable unqualified
QtObject {
    id: root
    /// The window's theme, typed: read it as root.th.<token> (TASK-0666).
    readonly property Theme th: theme
    property list<QtObject> timers: [

    // --row-fills-at (TASK-0759): once signed in with the list loaded, a
    // line "ROWFILL at <json>" (again whenever it changes), and the window
    // titled "OST rowfills <mode>": the window's device pixel ratio, the theme
    // (mode and the list rows' fills) and, for one row of each kind on screen
    // (a section header, Copilot, a quick view, a chat that isn't open, a
    // team, a channel, See more, See all channels, See all your teams, a
    // community), where its fill is in the window, in logical pixels. A live
    // check then hovers and presses them with the real pointer
    // (testinfra/wslpoint.sh) and reads the pixels. Read-only: nothing is
    // opened, and the list is left as it is.
    Timer {
        running: Qt.application.arguments.indexOf("--row-fills-at") >= 0 && backend.signedIn && chatList.chats.length > 1 && chatBackend.foldersJson.length > 2
        interval: 6000
        // (Again every 6 s, logged when it changed: a chat moving up moves
        // the rows.)
        repeat: true
        property string last: ""
        onTriggered: {
            // (A title only this run's window has: the pointer tool finds
            // the window by it.)
            window.title = "OST rowfills " + (root.th.highContrast ? "highContrast" : root.th.dark ? "dark" : "light")
            const rows = chatList.rowsForTest
            const kindOf = k => k.startsWith("sec:") ? "header" : k === "copilot" ? "copilot" : k.startsWith("slice:") ? "quick-view"
                : k.startsWith("team:") ? "team" : k.startsWith("ch:") ? "channel" : k.startsWith("seeMore:") ? "see-more"
                : k.startsWith("seeAllChannels:") ? "see-all-channels" : k === "seeAllTeams" ? "see-all-teams"
                // (A community before a chat: its id is a thread id too. And a
                // channel's row, also kept under its bare id, isn't a chat:
                // the 2026-12-23 slots read none of OST Test 2's community.)
                : (chatList.communities || []).some(c => c.id === k) ? "community"
                : /^19:/.test(k) && !rows["ch:" + k] ? "chat" : ""
            // (Each kind's fill: 16 in from the row's ends; a section header
            // and See all your teams 28 tall at the row's top, a team 32 (its
            // teamFill: the 2026-12-23 slots' pictures), See all channels 24,
            // the others the row's height.)
            const tall = { header: 28, team: 32, "see-all-teams": 28, "see-all-channels": 24 }
            const top = chatList.mapToItem(null, 0, 0).y
            const bottom = top + chatList.height
            const out = []
            const seen = {}
            for (const k of Object.keys(rows).sort()) {
                const r = rows[k], kind = kindOf(k)
                if (!kind || seen[kind] || !r || !r.visible || r.selected) continue
                const p = r.mapToItem(null, 0, 0)
                const h = tall[kind] || r.height
                if (p.y < top + 40 || p.y + h > bottom - 4 || r.width < 100) continue
                seen[kind] = true
                out.push({ kind: kind, key: k.length > 40 ? k.slice(0, 40) : k, x: Math.round(p.x + 16), y: Math.round(p.y), w: Math.round(r.width - 32), h: Math.round(h) })
            }
            const line = JSON.stringify({
                dpr: chatList.Screen.devicePixelRatio, mode: root.th.highContrast ? "highContrast" : root.th.dark ? "dark" : "light",
                pane: String(root.th.pane), hover: String(root.th.listRowHover), pressed: String(root.th.listRowPressed),
                selected: String(root.th.selected), rows: out })
            if (line !== last) { last = line; console.warn("ROWFILL at " + line) }
        }
    }
    ]
}
