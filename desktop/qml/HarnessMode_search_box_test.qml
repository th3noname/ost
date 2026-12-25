// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --search-box-test
//
// A test-harness mode (TASK-0945). Only test-harness builds have it
// (desktop/build.rs). HarnessTimers.qml makes it when the run has the
// flag above, in its own context: Main.qml's ids (window, titleBar, rail)
// are in scope here.

import QtQuick
// The names this file reads unqualified are HarnessTimers.qml's and
// Main.qml's (its context), which the linter can't see from here:
// qmllint disable unqualified
QtObject {
    property list<QtObject> timers: [

    // --search-box-test[=<words>]: the box at rest, focused and typed in
    // (its place and the popup's pills), then on the results
    // page (the query, as Teams), after leaving for Chat (empty), and
    // after Back to the results (still empty); a picture of each.
    Timer {
        running: Qt.application.arguments.some(a => a.startsWith("--search-box-test")) && chatList.chats.length > 1
        interval: 3000
        property int step: 0
        repeat: true
        onTriggered: {
            const arg = (Qt.application.arguments.find(a => a.startsWith("--search-box-test=")) || "").slice(18) || "ost"
            const cap = tag => window.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-" + tag + ".png")))
            const log = tag => console.warn("SEARCHBOX", tag, JSON.stringify({ app: rail.current, box: titleBar.boxForTest(), geo: titleBar.searchGeoForTest() }))
            // (First the box at rest and focused, empty: TASK-0687's
            // geometry and the empty-focus popup's pills.)
            if (step === 0) { log("rest"); cap("box-rest") }
            else if (step === 1) titleBar.focusForTest()
            else if (step === 2) { log("focused"); cap("box-focused") }
            else if (step === 3) { titleBar.setSearchText(arg); titleBar.focusForTest() }
            else if (step === 4) { log("typed"); cap("box-typed") }
            else if (step === 5) titleBar.submit(arg)
            else if (step === 7) { log("results"); cap("box-results") }
            else if (step === 8) rail.current = "chat"
            else if (step === 9) { log("chat"); cap("box-chat") }
            else if (step === 10) window.goBack()
            else if (step === 12) { log("back"); cap("box-back"); console.warn("SEARCHBOX done"); Qt.quit() }
            step++
        }
    }
    ]
}
