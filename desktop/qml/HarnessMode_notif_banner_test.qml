// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --notif-banner-test
// harness-no-account: --notif-banner-test => NBT-DONE 0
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

    // --notif-banner-test: Teams' notification banners, step by step every 3 s
    // (photograph the screen at each BANNERS line): an incoming call, a
    // chat message with its quick reply, an @mention and a meeting that started
    // (BR, Comfy); then the same Compact in the top left, then the top
    // right. BANNERS lines give each card's place in the window. Puts the
    // position and size settings back as they were. "NBT-DONE <failures>" and
    // quit: a report without the call, the meeting and the first message
    // (Teams shows three; the @mention, fourth, waits off screen), or a
    // setting not back as it was, is a failure. (The settings it writes are
    // the run's own, TASK-1047: a run that wrote the device's exits 6.)
    Timer {
        id: bannerTest
        running: Qt.application.arguments.some(a => a === "--notif-banner-test" || a === "--notif-banner-test=hold")
        interval: 3000; repeat: true
        property int step: 0
        property string corner0
        property string size0
        property int fails: 0
        function fill() {
            banners.add({ id: "call", kind: "call", title: "OST Test 2", senderMri: "8:orgid:9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5", silent: true })
            banners.add({ id: "t1", kind: "standard", title: "OST Test 2", text: "Here is a longer message that needs two lines to show all of it in the banner, and then some more", chatId: "19:x@unq.gbl.spaces", messageId: "1", senderMri: "8:orgid:9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5", senderName: "OST Test 2", quickReply: true, seconds: 300, silent: true })
            banners.add({ id: "t2", kind: "msn", title: "OST group test", text: "OST Test 2 started a meeting", chatId: "19:y@thread.v2", senderMri: "8:orgid:9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5", senderName: "OST Test 2", seconds: 300, silent: true, actions: [{ id: "join", label: qsTr("Join") }, { id: "message", label: qsTr("Message") }] })
        }
        function report(tag) {
            const cards = []
            for (let i = 0; i < banners.contentItem.children.length; i++) {
                const col = banners.contentItem.children[i]
                for (let j = 0; j < (col.children ? col.children.length : 0); j++) {
                    const c = col.children[j]
                    if (c.toast) cards.push([c.toast.id, Math.round(c.mapToItem(banners.contentItem, 0, 0).x * 10) / 10, Math.round(c.mapToItem(banners.contentItem, 0, 0).y * 10) / 10, c.width, c.height])
                }
            }
            console.warn("BANNERS", tag, banners.corner, banners.compact, banners.width, banners.height, JSON.stringify(cards))
            // Teams' three slots (generateUpdatedActiveState): the call, the
            // meeting and the oldest message; the @mention comes fourth, so it
            // waits off screen.
            const ids = cards.map(c => c[0]).sort().join(",")
            if (ids !== "call,t1,t2") { fails++; console.warn("NBT-FAIL " + tag + ": cards " + (ids || "none") + ", not call,t1,t2") }
            banners.contentItem.grabToImage(r => r.saveToFile("/tmp/act/banner-" + tag + ".png"))
        }
        onTriggered: {
            const st = step++
            const clear = () => { for (var id of Object.keys(banners.toasts)) banners.dismiss(id) }
            // --notif-banner-test=hold: show them (BR, Comfy) and report every
            // 3 s for 45 s, for clicking at them.
            if (Qt.application.arguments.indexOf("--notif-banner-test=hold") >= 0 && st > 0) {
                if (st < 16) { report("hold-" + st); return }
                clear(); settingsBackend.setSetting("notificationCorner", corner0); settingsBackend.setSetting("notificationSize", size0); Qt.quit(); return
            }
            if (st === 0) {
                corner0 = settingsBackend.setting("notificationCorner"); size0 = settingsBackend.setting("notificationSize")
                settingsBackend.setSetting("notificationCorner", "BR"); settingsBackend.setSetting("notificationSize", "COMFY")
                fill()
            } else if (st === 1) report("br-comfy")
            else if (st === 2) banners.add({ id: "t3", kind: "standard", title: "OST Test 2 @mentioned you", subtitle: "OST group test", text: "@OST Test 1 have a look", urgent: true, chatId: "19:y@thread.v2", messageId: "2", senderMri: "8:orgid:9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5", senderName: "OST Test 2", seconds: 300, silent: true })
            else if (st === 3) report("br-comfy-3")
            else if (st === 4) { clear(); settingsBackend.setSetting("notificationCorner", "TL"); settingsBackend.setSetting("notificationSize", "COMPACT"); fill() }
            else if (st === 5) report("tl-compact")
            else if (st === 6) { clear(); settingsBackend.setSetting("notificationCorner", "BL"); fill() }
            else if (st === 7) report("bl-compact")
            else if (st === 8) { clear(); settingsBackend.setSetting("notificationCorner", "TR"); settingsBackend.setSetting("notificationSize", "COMFY"); fill() }
            else if (st === 9) report("tr-comfy")
            else if (st === 10) { clear(); settingsBackend.setSetting("notificationCorner", corner0); settingsBackend.setSetting("notificationSize", size0) }
            else {
                if (settingsBackend.setting("notificationCorner") !== corner0 || settingsBackend.setting("notificationSize") !== size0) { fails++; console.warn("NBT-FAIL the settings aren't back as they were") }
                console.warn("NBT-DONE " + fails)
                Qt.quit()
            }
        }
    }
    ]
}
