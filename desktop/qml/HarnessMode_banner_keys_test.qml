// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --banner-keys-test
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

    // --banner-keys-test (signed out is enough; no account): a banner takes
    // the keyboard only when asked and gives it back to the main window when
    // it lets go (#456: the banner isn't the main window's transient). Its
    // steps, each a BANNERKEYS line: a banner shown (the main window keeps
    // the keyboard); Ctrl+Alt+T's path (focusNewest) takes it; the banner
    // dismissed: back to the main window; a second banner, a click's path in
    // Send a quick reply (takeKeys on the field) takes it; the main window
    // activated meanwhile (a chat opened from the banner): back; dismissed.
    // --banner-keys-test=manual: a quick-reply banner kept up for 90 s (another
    // 2 s after one is dismissed) and nothing done here; a BANNERKEYS line on every change of who has the
    // keyboard, and the banner's and its reply field's sizes and offsets, for
    // input injected from outside (clicks, Ctrl+Alt+T, typing, Escape).
    Timer {
        readonly property string mode: (Qt.application.arguments.find(a => a.startsWith("--banner-keys-test")) || "").slice(18)
        running: Qt.application.arguments.some(a => a.startsWith("--banner-keys-test"))
        interval: mode === "=manual" ? 250 : 700; repeat: true
        property int step: 0
        property string last: ""
        property real started: 0
        property real gone: 0
        onTriggered: {
            const st = step++
            const log = (...a) => console.warn("BANNERKEYS", ...a.map(x => typeof x === "string" ? x : JSON.stringify(x)))
            const name = f => f ? (f.Accessible.name || f.objectName || String(f).split("(")[0]) : "none"
            const state = () => "main active " + window.active + " main focus " + name(window.activeFocusItem) + " banner active " + banners.active
                + " takesKeys " + banners.takesKeys + " banner focus " + name(banners.activeFocusItem) + " banner visible " + banners.visible
            const findReply = () => {
                var find = it => { if (!it) return null; if (it.Accessible && it.Accessible.name === "Send a quick reply" && it.visible) return it; for (var ch of it.children) { var f = find(ch); if (f) return f } return null }
                return find(banners.contentItem)
            }
            const toast = id => ({ id: id, kind: "standard", title: "OST Test", text: "Banner keys check", chatId: "19:bannerkeys@unq.gbl.spaces", messageId: "1", senderMri: "", senderName: "OST Test", quickReply: true, seconds: 120, silent: true })
            if (mode === "=manual") {
                if (st === 0) { started = Date.now(); log("ready", "platform", Qt.platform.pluginName, "banner support", backend.bannerSupport(), state()); banners.add(toast("bk-m")); return }
                const s = state()
                if (s !== last) {
                    last = s
                    const f = findReply()
                    const at = f ? f.mapToItem(null, 0, 0) : null
                    log(Math.round((Date.now() - started) / 100) / 10 + "s", s, "banner", banners.width + "x" + banners.height, "reply field", f && at ? Math.round(at.x) + "," + Math.round(at.y) + " " + Math.round(f.width) + "x" + Math.round(f.height) : "none")
                }
                // (dismissed: another one 2 s later, for the next round.
                // Escape dismisses the banner too, so for those 2 s there is
                // no banner: a click then lands on the window below whatever
                // the pointer rests on. A check of "a click after Escape"
                // waits for "another banner" and its new layer surface first;
                // the 2026-12-25 00:05 sway run read such a click as the
                // banner's own.)
                if (!banners.visible && !gone) gone = Date.now()
                if (gone && Date.now() - gone > 2000) { gone = 0; banners.add(toast("bk-m" + st)); log("another banner") }
                if (Date.now() - started > 90000) { log("done"); Qt.quit() }
                return
            }
            if (st === 0) { log("ready", "platform", Qt.platform.pluginName, "banner support", backend.bannerSupport(), state()); return }
            if (st === 2) { banners.add(toast("bk-1")); return }
            if (st === 4) { log("shown", state()); return }
            if (st === 5) { log("ctrl+alt+t", banners.focusNewest()); return }
            if (st === 7) { log("ctrl+alt+t took keys", !!banners.activeFocusItem && banners.active, state()); return }
            if (st === 8) { banners.dismiss("bk-1"); return }
            if (st === 10) { log("dismissed: main back", window.active && !banners.takesKeys, state()); return }
            if (st === 11) { banners.add(toast("bk-2")); return }
            if (st === 13) { const f = findReply(); log("reply field", !!f); if (f) banners.takeKeys(f); return }
            if (st === 15) { const f = findReply(); log("quick reply took keys", !!f && f.activeFocus && banners.active, state()); return }
            // (OST activating its main window while the banner holds the
            // keyboard: opening a chat from it)
            if (st === 16) { window.requestActivate(); return }
            if (st === 18) { log("main activated: main back", window.active && !banners.takesKeys, state()); return }
            if (st === 19) { banners.dismiss("bk-2"); return }
            if (st === 21) { log("dismissed: main still", window.active && !banners.takesKeys, state()); return }
            if (st === 22) { log("done"); Qt.quit() }
        }
    }
    ]
}
