// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --search-page-test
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
    property list<QtObject> timers: [

    // --search-page-test[=<words>]: Teams' results page: All, each tab,
    // a Type filter, then the first message opened; captures each.
    Timer {
        running: Qt.application.arguments.some(a => a.startsWith("--search-page-test")) && chatList.chats.length > 1
        interval: 3500
        property int step: 0
        repeat: true
        onTriggered: {
            const arg = (Qt.application.arguments.find(a => a.startsWith("--search-page-test=")) || "").slice(19) || "OST test"
            const cap = tag => window.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-" + tag + ".png")))
            const log = tag => { var p = needSearch().page; console.warn("SEARCH", tag, JSON.stringify({ geo: needSearch().geometryForTest(), rows: needSearch().rowsForTest().map(r => r.t), loading: needSearch().result ? needSearch().result.loading : null, error: needSearch().result ? needSearch().result.error : null,
                                   order: p ? p.order : null, n: p ? { m: p.messages.hits.length, mt: p.messages.total, f: p.files.hits.length, c: p.chats.length, ch: p.channels.length, e: p.events.length, i: p.images.hits.length, pe: p.people.length } : null })) }
            const tabs = ["messages", "files", "people", "channels", "groupchats", "meetings", "images"]
            if (step === 0) window.openSearch(arg)
            else if (step === 2) { log("all"); cap("sp-all") }
            else if (step >= 3 && step < 3 + tabs.length * 2) {
                const i = Math.floor((step - 3) / 2), t = tabs[i]
                if ((step - 3) % 2 === 0) needSearch().setTab(t)
                else { log(t); cap("sp-" + t) }
            }
            else if (step === 17) { needSearch().setTab("messages"); needSearch().kind = "chat"; needSearch().run() }
            else if (step === 18) { log("type-chat"); cap("sp-type-chat") }
            else if (step === 19) { const r = needSearch().rowsForTest().find(r => r.t === "message"); if (r) needSearch().preview = r.h }
            else if (step === 22) { cap("sp-preview"); console.warn("SEARCH preview", JSON.stringify(needSearch().preview ? { id: needSearch().preview.id, thread: needSearch().preview.thread } : null)) }
            else if (step === 23) { needSearch().kind = ""; needSearch().run() }
            else if (step === 25) { const r = needSearch().rowsForTest().find(r => r.t === "message" && String(r.h.thread).endsWith("@thread.tacv2")); console.warn("SEARCH channel hit", !!r); if (r) needSearch().preview = r.h }
            else if (step === 28) cap("sp-preview-channel")
            else if (step === 29) { const r = needSearch().rowsForTest().find(r => r.t === "message"); if (r) needSearch().openHit(r.h) }
            else if (step === 31) { cap("sp-open"); console.warn("SEARCH open", chatBackend.currentChatName, JSON.stringify(conversation.findMark)) }
            else if (step === 32) Qt.quit()
            step++
        }
    }
    ]
}
