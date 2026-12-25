// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --hide-bots-test
//
// A test-harness mode (TASK-0632 AC #6). Only test-harness builds have it
// (desktop/build.rs). HarnessTimers.qml makes it when the run has the flag
// above, in its own context: harness.<name>, HarnessTimers.qml's ids and
// Main.qml's (window, backend, ...) are in scope here.

import QtQuick
// The names this file reads unqualified are HarnessTimers.qml's and
// Main.qml's (its context), which the linter can't see from here:
// qmllint disable unqualified
QtObject {
    property list<QtObject> timers: [

    // --hide-bots-test[=<words>]: the results page's Messages for <words>
    // (default "OST"), then the same with More ▾ Hide apps & bots on (the
    // query sent with Teams' FilterBotMessagesOnTeamsFlight): HIDEBOTS lines
    // with each read's hits, how many an app or bot (28:) sent, and the
    // senders with their kinds, in order, as the service returned them
    // (before OST's own filter; OST keeps the service's order).
    Timer {
        running: Qt.application.arguments.some(a => a.startsWith("--hide-bots-test")) && chatList.chats.length > 1
        interval: 4000; repeat: true
        property int step: 0
        onTriggered: {
            var words = (Qt.application.arguments.find(a => a.startsWith("--hide-bots-test=")) || "").slice(17) || "OST"
            var log = function (tag) {
                var p = needSearch().page
                var hits = p ? p.messages.hits : []
                var bots = hits.filter(h => String(h.sender_mri || "").startsWith("28:"))
                console.warn("HIDEBOTS", tag, JSON.stringify({ words: words, hideBots: needSearch().hideBots, hits: hits.length, total: p ? p.messages.total : -1,
                    bots: bots.length, shown: needSearch().visibleMessages(hits).length,
                    // Each hit's sender and its kind (bot: an app or bot's 28: id; person: 8:; else the prefix), in order.
                    senders: hits.map(h => { var m = String(h.sender_mri || ""); return (m.startsWith("28:") ? "bot" : m.startsWith("8:") ? "person" : (m.split(":")[0] || "none")) + " " + (h.sender_name || "") }) }))
            }
            var st = step++
            if (st === 0) window.openSearch(words)
            else if (st === 1) needSearch().setTab("messages")
            else if (st === 3) { log("off"); window.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-hidebots-off.png"))) }
            else if (st === 4) { needSearch().hideBots = true; needSearch().run() }
            else if (st === 6) { log("on"); window.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-hidebots-on.png"))) }
            else if (st === 7) { needSearch().hideBots = false; console.warn("HIDEBOTS done"); Qt.quit() }
        }
    }
    ]
}
