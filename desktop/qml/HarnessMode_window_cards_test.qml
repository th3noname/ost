// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --window-cards-test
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

    // --window-cards-test[=own] [--shots=<dir>] (TASK-0675): Settings ▸ General's
    // window cards for each set of ECS answers (windowFlagsForTest) as Teams
    // 26334's General page picks them: Teams' defaults (Starting chats
    // only), the consolidated card with two and three rows, a card each,
    // chat off by policy, and a consolidated card with no row. "WCC ok|FAIL
    // <case> <cards>" each (the window cards' titles, and the consolidated
    // card's rows, and the cards Find in Settings finds and opens) and a
    // picture (wcc-<case>.png). Then ECS loading with the
    // General page open (late-ecs: a first sign-in's, where the page showed
    // Teams' defaults until it was opened again). No account needed: it
    // runs signed out too. Signed in, last your own ("WCC own <cards> flags
    // <values> unset <keys>"). "WCC-DONE <failures>" and quit. Nothing is
    // chosen or saved.
    Timer {
        readonly property var args: Qt.application.arguments
        // (=own: your own cards only, once signed in and your settings and
        // ECS are in, with the run's --theme: the live check's side by
        // side.)
        readonly property bool ownOnly: args.indexOf("--window-cards-test=own") >= 0
        // (Its flag as given, or =own: then it waits up to 240 s for your
        // sign-in and settings (--window-cards-wait), and without them fails and ends: a run that
        // never starts must not pass for one that found nothing.)
        running: args.indexOf("--window-cards-test") >= 0 || ownOnly
        property int waited: 0
        // (--window-cards-wait=<s> shortens it: the runner's own check that
        // the mode starts and ends.)
        readonly property int ownWait: Number((args.find(a => a.startsWith("--window-cards-wait=")) || "--window-cards-wait=240").slice(20)) || 240
        interval: 1500; repeat: true
        readonly property string dir: (args.find(a => a.startsWith("--shots=")) || "--shots=.").slice(8) + "/"
        property int step: 0
        property int fails: 0
        readonly property string content: "Opening content in OST windows"
        readonly property var titles: [content, "Open pages in OST window", "Starting chats"]
        readonly property string rowContent: "Notifications and links to chats, channels, and messages"
        // [case, ECS answers, the window cards' titles, the consolidated card's rows]
        readonly property var cases: [
            ["defaults", {}, ["Starting chats"], []],
            ["consolidated", { "core.enableConsolidatedWindowModeSetting": true, "core.enableWindowModeLayout": true }, [content], [rowContent, "New chats"]],
            ["consolidated-pages", { "core.enableConsolidatedWindowModeSetting": true, "core.enableWindowModeLayout": true, "core.enableFCMWindowModeSetting": true }, [content], [rowContent, "Pages", "New chats"]],
            ["separate", { "core.enableWindowModeLayout": true, "core.enableFCMWindowModeSetting": true }, [content, "Open pages in OST window", "Starting chats"], []],
            ["chat-off-by-policy", { "messaging.enableComposeDisabledBasedOnPolicy": true, "messaging.allowUserChat": false }, [], []],
            ["consolidated-no-row", { "core.enableConsolidatedWindowModeSetting": true, "chat.enableNewChatPopOut": false }, [], []]
        ]
        function sv() { return needSettings() }
        // (Signed out, the sign-in page covers the window: Settings itself
        // then, which renders under it.)
        function shot(n) { (backend.hasCredentials ? window.contentItem : sv()).grabToImage(r => r.saveToFile(dir + "wcc-" + n + ".png")) }
        // Find in Settings' "new window" (Teams' wording in every window
        // card's subtitle): each window card it finds, by title, and each
        // result opening a card shown with that title (searchTargetItem, as
        // a picked result finds it), or "<title>: nowhere".
        readonly property var windowIds: ["window-mode-section", "new-window-section", "new-fcm-window-section", "new-chat-section"]
        function found() {
            const s = sv()
            const hits = JSON.parse(settingsBackend.settingsSearch("new window", JSON.stringify(s.searchContext()))).filter(h => windowIds.indexOf(h.id) >= 0)
            return hits.map(h => { var t = s.searchTargetItem(h.sectionTitle, h.title); return t && t.visible && t.radius === 8 && t.title === h.title ? h.title : h.title + ": nowhere" })
        }
        function check(name, want) {
            const got = shown()
            got.found = found()
            const w = { cards: want[0], rows: want[1].map(r => r.slice(0, 40)), found: want[0] }
            const ok = JSON.stringify(got) === JSON.stringify(w)
            if (!ok) fails++
            console.warn("WCC " + (ok ? "ok  " : "FAIL") + " " + name + " " + JSON.stringify(got) + (ok ? "" : " want " + JSON.stringify(w)))
            shot(name)
        }
        function shown() {
            const s = sv()
            const cards = s.cardsForTest().map(c => c[2]).filter(t => titles.indexOf(t) >= 0)
            const rows = cards.indexOf(content) >= 0 && s.windowCardsForTest().cards.consolidated
                ? s.cardRowsForTest(content).map(r => r[2]).filter(t => [rowContent.slice(0, 40), "Pages", "New chats"].indexOf(t) >= 0)
                : []
            return { cards: cards, rows: rows }
        }
        onTriggered: {
            const s = sv()
            const n = cases.length
            // (The step your own cards are read at; before it, late-ecs.)
            const own = 2 * n + 4
            // (Your own cards wait for ECS too: read before it, they were
            // Teams' defaults, the 05:22 run's light read.)
            const missing = [backend.signedIn ? "" : "signed in", settingsBackend.settingsJson.indexOf("\"loaded\":true") >= 0 ? "" : "settings", settingsBackend.ecsLoads > 0 ? "" : "ECS"].filter(m => m)
            if (ownOnly && step === 0 && missing.length) {
                waited++
                if (waited === 1) console.warn("WCC own: waiting for the sign-in, your settings and ECS")
                if (waited * interval < ownWait * 1000) return
                fails++
                console.warn("WCC FAIL own: not signed in with settings and ECS after " + ownWait + " s (missing: " + missing.join(", ") + ")")
                console.warn("WCC-DONE " + fails)
                Qt.quit()
                return
            }
            if (step === 0) {
                rail.current = "settings"
                s.pageForTest("general")
                if (ownOnly) step = own - 1
            } else if (step >= 1 && step <= 2 * n) {
                const c = cases[Math.floor((step - 1) / 2)]
                if (step % 2 === 1) { s.windowFlagsForTest = c[1]; s.pageForTest("notifications"); s.pageForTest("general") }
                else check(c[0], [c[2], c[3]])
            } else if (step === 2 * n + 1) {
                // ECS loads with the General page open: the page shows
                // Teams' defaults, then ECS turns the content card on.
                s.windowFlagsForTest = Object.create(null)
                s.pageForTest("notifications"); s.pageForTest("general")
            } else if (step === 2 * n + 2) {
                // (In place, as ECS's own answers change: only the load
                // tells the cards.)
                s.windowFlagsForTest["core.enableWindowModeLayout"] = true
                settingsBackend.ecsLoads = settingsBackend.ecsLoads + 1
            } else if (step === 2 * n + 3) {
                check("late-ecs", [[content, "Starting chats"], []])
            } else if (step === own - 1) {
                s.windowFlagsForTest = null
                s.pageForTest("notifications"); s.pageForTest("general")
            } else if (step === own) {
                const f = s.windowCardsForTest().flags
                console.warn("WCC own " + JSON.stringify(shown()) + " flags " + JSON.stringify(f.values) + " unset " + JSON.stringify(f.unset) + " chat " + f.chatPolicy + (backend.signedIn ? "" : " (signed out: ECS as kept)"))
                shot("own" + ((args.find(a => a.startsWith("--theme=")) || "").replace("--theme=", "-")))
            } else {
                console.warn("WCC-DONE " + fails)
                Qt.quit()
                return
            }
            step++
        }
    }
    ]
}
