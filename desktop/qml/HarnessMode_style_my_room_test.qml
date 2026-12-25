// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --style-my-room-test --style-my-room-live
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

    // --style-my-room-test: Teams' Style my room (TASK-0778), with the
    // camera off (nothing a camera sees is drawn or saved) and nothing
    // generated (no still is taken, nothing is sent). In a Meet now's
    // pre-join, never joined: logs the gate and opens the Video effects
    // pane. First the whole path after Generate, with the two pictures the
    // flag has the backend draw (style_my_room.rs HARNESS_RESULTS, as if
    // made with Fancy): Apply and save on the first; the view goes back,
    // the background is the first of your own tiles ("Fancy-<8 hex>"),
    // chosen; its menu (as the menu key opens it) and Remove; then it is
    // gone from the tiles and the disk, the background is None, and what
    // was chosen before is put back (Apply chooses a background: the
    // videoBackground setting is written and put back, in the run's own
    // settings file; the app refuses this flag without OST_HARNESS_SETTINGS
    // or in the default profile, main.rs style_my_room_test_error). Then,
    // in each theme: finds the Decorate tile and opens Style my
    // room's view; checks that the line about the still picture is shown
    // and read before "Generate backgrounds"; chooses a theme; checks that
    // opening the view and choosing sent nothing (the backend's asks,
    // stills and calls unchanged); then pictures the results view (empty
    // pictures) and OST's own error, and goes back, in the light, dark and
    // high contrast themes (forced on the window's Theme for this run
    // only, so the saved Appearance setting is never written), then puts
    // the theme back. Logs SMR lines; anything missing is "SMR FAIL".
    Timer {
        running: Qt.application.arguments.indexOf("--style-my-room-test") >= 0 && backend.signedIn
        interval: 1500; repeat: true
        property int step: 0
        property var before: null
        property var counts: null
        readonly property var themes: ["light", "dark", "highContrast"]
        readonly property int per: 10
        /// The save path's steps, before the themes.
        readonly property int saveSteps: 7
        property var uploadsBefore: []
        property string backgroundBefore: ""
        property string savedId: ""
        function find(item, name) {
            if (!item) return null
            if (item.objectName === name && item.visible) return item
            const kids = item.children || []
            for (let i = 0; i < kids.length; i++) { const f = find(kids[i], name); if (f) return f }
            return null
        }
        /// `a` comes before `b` among their common column's children (the
        /// order a screen reader reads them in).
        function readBefore(a, b) {
            if (!a || !b || a.parent !== b.parent && a.parent !== b.parent.parent) return false
            const kids = a.parent.children
            let ia = -1, ib = -1
            for (let i = 0; i < kids.length; i++) { if (kids[i] === a) ia = i; if (kids[i] === b || kids[i] === b.parent) ib = i }
            return ia >= 0 && ib > ia && a.y < (b.parent === a.parent ? b.y : b.parent.y)
        }
        function sent() {
            const i = JSON.parse(callBackend.styleMyRoomInfo())
            return { asks: i.asks, stills: i.stills, requests: i.requests }
        }
        onTriggered: {
            const log = (...a) => console.warn("SMR", ...a.map(x => typeof x === "string" ? x : JSON.stringify(x)))
            const pre = () => needPreJoin()
            const cap = tag => pre().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-" + tag + ".png")))
            // A failure ends the run (the done step tidies up).
            const fail = why => { log("FAIL " + why); step = 2 + saveSteps + themes.length * per }
            const view = () => { var t = find(pre().contentItem, "styleMyRoomTitle"); return t ? t.parent.parent : null }
            const s0 = 2 + saveSteps
            const theme = step < s0 ? "save" : themes[Math.floor((step - s0) / per)]
            const k = step < s0 ? step - 2 : (step - s0) % per
            const ids = json => JSON.parse(json).map(u => u.id)
            if (step === 0) {
                before = window.appTheme.forced
                counts = sent()
                log("gate", { styleMyRoom: videoEffects.policy.styleMyRoom, policy: videoEffects.policy.policy, shown: videoEffects.showStyleMyRoom }, "sent", counts)
                pre().openMeetNow("", "OST style my room test")
            } else if (step === 1) {
                pre().cameraOn = false
                pre().effectsPaneKind = "effects"
                pre().effectsPaneOpen = true
            } else if (theme === "save" && k === 0) {
                uploadsBefore = ids(callBackend.videoUploads())
                backgroundBefore = videoEffects.background
                log("save: before", { uploads: uploadsBefore.length, background: backgroundBefore })
                const tile = find(pre().contentItem, "styleMyRoomTile")
                if (!tile) { fail("no Decorate tile"); return }
                tile.picked()
            } else if (theme === "save" && k === 1) {
                const v = view()
                if (!v) { fail("no view"); return }
                v.results = [{ key: "style-my-room-harness-1", mood: "fancy" }, { key: "style-my-room-harness-2", mood: "fancy" }]
                v.selected = "style-my-room-harness-1"
                v.phase = "results"
            } else if (theme === "save" && k === 2) {
                const apply = find(pre().contentItem, "styleMyRoomApply")
                log("save: results; Apply enabled", apply ? apply.enabledButton : null)
                if (!apply || !apply.enabledButton) { fail("Apply isn't there or isn't enabled"); return }
                cap("save-results")
                apply.clicked()
            } else if (theme === "save" && k === 3) {
                const now = ids(callBackend.videoUploads())
                const added = now.filter(i => uploadsBefore.indexOf(i) < 0)
                savedId = added.length === 1 ? added[0] : ""
                const first = videoEffects.generated.length ? videoEffects.generated[0] : null
                const tile = savedId ? find(pre().contentItem, "generatedTile_" + savedId) : null
                log("save: saved", { added: added.length, first: first ? first.id === savedId : false, label: tile ? tile.label : null,
                    chosen: videoEffects.background === savedId, selected: tile ? tile.selected : null, view: !!view(), sent: sent() })
                if (!savedId || !first || first.id !== savedId || !tile || !/^(Fancy|Greenhouse)-[0-9a-f]{8}$/.test(tile.label) || !tile.selected || view()) {
                    fail("not saved as the first chosen tile, or the view stayed"); return
                }
                if (JSON.stringify(sent()) !== JSON.stringify(counts)) { fail("Apply and save sent something"); return }
                cap("saved")
            } else if (theme === "save" && k === 4) {
                find(pre().contentItem, "generatedTile_" + savedId).openMenu(null)
            } else if (theme === "save" && k === 5) {
                // The menu's picture, then Remove (what its item does).
                cap("menu")
                const tile = find(pre().contentItem, "generatedTile_" + savedId)
                tile.removeRequested()
            } else if (theme === "save" && k === 6) {
                const now = ids(callBackend.videoUploads())
                const gone = now.indexOf(savedId) < 0 && JSON.stringify(now) === JSON.stringify(uploadsBefore)
                log("save: removed", { gone: gone, tile: !!find(pre().contentItem, "generatedTile_" + savedId), background: videoEffects.background })
                if (!gone || find(pre().contentItem, "generatedTile_" + savedId) || videoEffects.background !== "none") { fail("not removed whole, or the background isn't None"); return }
                cap("removed")
                if (backgroundBefore !== "none") videoEffects.setBackground(backgroundBefore)
                log("save: background put back", videoEffects.background)
            } else if (theme === undefined) {
                // A failed run leaves nothing saved and the background as
                // it was.
                if (savedId && ids(callBackend.videoUploads()).indexOf(savedId) >= 0) log("left over removed", videoEffects.removeUpload(savedId))
                if (backgroundBefore && videoEffects.background !== backgroundBefore) videoEffects.setBackground(backgroundBefore)
                pre().effectsPaneOpen = false
                pre().cancel()
                window.appTheme.forced = before
                const now = sent()
                log("nothing sent in the whole run", JSON.stringify(now) === JSON.stringify(counts), now)
                log("done; theme put back", before || "(the saved setting)")
                Qt.quit()
                return
            } else if (k === 0) {
                window.appTheme.forced = theme
            } else if (k === 1) {
                const tile = find(pre().contentItem, "styleMyRoomTile")
                log(theme, "tile", !!tile)
                if (!tile) { fail("no Decorate tile"); return }
                // The picture is drawn on the next frame: open the view
                // on the next tick, or the picture shows it.
                cap("tile-" + theme)
            } else if (k === 2) {
                find(pre().contentItem, "styleMyRoomTile").picked()
            } else if (k === 3) {
                const v = view()
                const line = find(pre().contentItem, "styleMyRoomDisclosure")
                const gen = find(pre().contentItem, "styleMyRoomGenerate")
                log(theme, "view", v ? v.phase : null, "line", line ? line.text : null, "read before Generate", readBefore(line, gen))
                if (!v || !line || !gen || !readBefore(line, gen)) { fail("no view, line or Generate, or the line after it"); return }
                cap("view-" + theme)
            } else if (k === 4) {
                // Choosing a theme (what the chip's tap does) sends nothing.
                view().mood = "fancy"
                const now = sent()
                log(theme, "chose", view().mood, "sent nothing", JSON.stringify(now) === JSON.stringify(counts), now)
                if (JSON.stringify(now) !== JSON.stringify(counts)) { fail("something was asked before the button"); return }
                cap("chosen-" + theme)
            } else if (k === 5) {
                // The results view, laid out with two empty pictures.
                const v = view()
                v.results = [{ key: "style-my-room-harness-1", mood: "fancy" }, { key: "style-my-room-harness-2", mood: "fancy" }]
                v.selected = "style-my-room-harness-1"
                v.phase = "results"
            } else if (k === 6) {
                const line = find(pre().contentItem, "styleMyRoomDisclosure")
                const more = find(pre().contentItem, "styleMyRoomGenerateMore")
                log(theme, "results", !!find(pre().contentItem, "styleMyRoomResults"), "line read before Generate more", readBefore(line, more))
                if (!readBefore(line, more)) { fail("the line isn't before Generate more"); return }
                // The picture is drawn on the next frame: change the view
                // on the next tick, or the picture shows the change.
                cap("results-" + theme)
            } else if (k === 7) {
                view().clearAll()
                view().error = "service"
            } else if (k === 8) {
                const err = find(pre().contentItem, "styleMyRoomError")
                log(theme, "error", err ? err.text : null)
                if (!err) { fail("no error shown"); return }
                cap("error-" + theme)
            } else if (k === 9) {
                view().back()
                log(theme, "back; tile again", !!find(pre().contentItem, "styleMyRoomTile"))
            }
            step++
        }
    },

    // --style-my-room-live --style-my-room-camera=<camera id> (TASK-0778's
    // live run, in a profile and with a settings file of its own; main.rs
    // refuses it otherwise): Style my room as you'd use it, with a drawn
    // picture as the camera. Before anything opens the camera, the camera that would open
    // must be the one named (a virtual camera showing a drawn room, never a
    // real one); otherwise the run stops ("SMRL FAIL not the drawn
    // camera"). Then, in a Meet now's pre-join, never joined: camera on,
    // the Video effects pane, Decorate, Fancy, and Generate pressed once
    // (one still of that camera is sent, as the view says above the
    // button). If that gave no pictures but the service answered (and not
    // 429, which stops the run), Generate once more with Greenhouse; never
    // a third time. It waits for the pictures (or the view's error), pictures
    // them, presses Apply and save, checks that nothing more was sent and
    // that the background is the first of your tiles and chosen, pictures
    // the pre-join with it in use, then removes it and reads back that it's
    // gone from the tiles and the disk and the background is what it was.
    // Then the camera goes off and the pre-join closes. Logs SMRL lines.
    Timer {
        running: Qt.application.arguments.indexOf("--style-my-room-live") >= 0 && backend.signedIn
        interval: 1500; repeat: true
        property int step: 0
        property int wait: 0
        property var counts: null
        property var uploadsBefore: []
        property string backgroundBefore: ""
        property string savedId: ""
        property int presses: 0
        function find(item, name) {
            if (!item) return null
            if (item.objectName === name && item.visible) return item
            const kids = item.children || []
            for (let i = 0; i < kids.length; i++) { const f = find(kids[i], name); if (f) return f }
            return null
        }
        function sent() {
            const i = JSON.parse(callBackend.styleMyRoomInfo())
            return { asks: i.asks, stills: i.stills, requests: i.requests }
        }
        onTriggered: {
            const log = (...a) => console.warn("SMRL", ...a.map(x => typeof x === "string" ? x : JSON.stringify(x)))
            const pre = () => needPreJoin()
            const cap = tag => pre().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-live-" + tag + ".png")))
            const view = () => { var t = find(pre().contentItem, "styleMyRoomTitle"); return t ? t.parent.parent : null }
            const ids = json => JSON.parse(json).map(u => u.id)
            const end = 20
            const fail = why => { log("FAIL " + why); step = end }
            const want = (Qt.application.arguments.find(a => a.indexOf("--style-my-room-camera=") === 0) || "").split("=").slice(1).join("=")
            if (step === 0) {
                counts = sent()
                uploadsBefore = ids(callBackend.videoUploads())
                backgroundBefore = videoEffects.background
                const d = JSON.parse(callBackend.videoDevices())
                log("gate", { styleMyRoom: videoEffects.policy.styleMyRoom, policy: videoEffects.policy.policy }, "sent", counts,
                    "cameras", (d.devices || []).map(c => c.name), "opens", d.opens, "wanted", want)
                // The camera that would open must be the drawn one, before
                // anything opens it.
                if (!want || d.opens !== want) { log("FAIL not the drawn camera"); step = end + 1; Qt.quit(); return }
                pre().openMeetNow("", "OST style my room live")
            } else if (step === 1) {
                pre().cameraOn = true
            } else if (step === 2) {
                const d = JSON.parse(callBackend.videoDevices())
                log("camera on", pre().cameraOn, "opens", d.opens)
                if (!pre().cameraOn || d.opens !== want) { fail("not the drawn camera, or it didn't open"); return }
                pre().effectsPaneKind = "effects"
                pre().effectsPaneOpen = true
            } else if (step === 3) {
                const tile = find(pre().contentItem, "styleMyRoomTile")
                log("tile", !!tile)
                if (!tile) { fail("no Decorate tile (the gate: ECS and the licence)"); return }
                tile.picked()
            } else if (step === 4) {
                const v = view()
                if (!v) { fail("no view"); return }
                // (Not a meeting: no confirmation to press. Anything else
                // in the view's way stops the run.)
                if (v.phase !== "choose") { fail("the view is at " + v.phase + ", not choose"); return }
                v.mood = "fancy"
                const line = find(pre().contentItem, "styleMyRoomDisclosure")
                log("chose", v.mood, "line", line ? line.text : null)
                if (!line) { fail("the line about the still picture isn't shown"); return }
                cap("choose")
            } else if (step === 5) {
                // Generate: once, or a second time with another theme
                // (step 6), never more.
                if (presses >= 2) { fail("Generate would be pressed a third time"); return }
                // The camera, checked again right before.
                const d = JSON.parse(callBackend.videoDevices())
                if (d.opens !== want) { fail("not the drawn camera before Generate: " + d.opens); return }
                presses++
                const gen = find(pre().contentItem, "styleMyRoomGenerate")
                if (!gen || !gen.enabledButton) { fail("Generate isn't there or isn't enabled"); return }
                gen.clicked()
                log("Generate pressed", sent())
            } else if (step === 6) {
                const v = view()
                if (v && v.phase === "generating" && ++wait < 60) return
                wait = 0
                const statuses = JSON.parse(callBackend.styleMyRoomInfo()).statuses || []
                log("answer", { mood: v ? v.mood : null, phase: v ? v.phase : null, results: v ? v.results.length : 0, error: v ? v.error : null, statuses: statuses }, "sent", sent())
                if (!v || v.phase !== "results") {
                    if (statuses.indexOf(429) >= 0) { fail("throttled (429): stopped"); return }
                    // Answered (any status), the first press, the view back
                    // at its choice: once more, with another theme.
                    if (v && presses === 1 && v.phase === "choose" && statuses.some(s => s > 0)) {
                        v.mood = "greenhouse"
                        log("chose", v.mood, "for the second press")
                        step = 5
                        return
                    }
                    fail("no pictures: " + (v ? v.error : "no view")); return
                }
                cap("results")
            } else if (step === 7) {
                const apply = find(pre().contentItem, "styleMyRoomApply")
                if (!apply || !apply.enabledButton) { fail("Apply isn't there or isn't enabled"); return }
                apply.clicked()
            } else if (step === 8) {
                if (view() && ++wait < 20) return
                wait = 0
                const now = ids(callBackend.videoUploads())
                const added = now.filter(i => uploadsBefore.indexOf(i) < 0)
                savedId = added.length === 1 ? added[0] : ""
                const first = videoEffects.generated.length ? videoEffects.generated[0] : null
                const tile = savedId ? find(pre().contentItem, "generatedTile_" + savedId) : null
                log("saved", { added: added.length, first: !!first && first.id === savedId, label: tile ? tile.label : null,
                    chosen: videoEffects.background === savedId, sent: sent() })
                if (!savedId || !first || first.id !== savedId || !tile || !/^(Fancy|Greenhouse)-[0-9a-f]{8}$/.test(tile.label) || !tile.selected) { fail("not saved as the first chosen tile"); return }
                if (sent().requests !== counts.requests + presses * JSON.parse(callBackend.styleMyRoomInfo()).parallel) { fail("Apply and save sent something, or Generate sent more than asked"); return }
                pre().effectsPaneOpen = false
            } else if (step === 9 || step === 10) {
                // The background in use, in the pre-join's preview (the
                // drawn room's picture with it; two pictures, 3 s apart).
                cap("in-use-" + (step - 8))
            } else if (step === 11) {
                pre().effectsPaneOpen = true
            } else if (step === 12) {
                const tile = find(pre().contentItem, "generatedTile_" + savedId)
                if (!tile) { fail("the saved tile isn't there"); return }
                tile.openMenu(null)
            } else if (step === 13) {
                cap("menu")
                find(pre().contentItem, "generatedTile_" + savedId).removeRequested()
            } else if (step === 14) {
                const now = ids(callBackend.videoUploads())
                const gone = now.indexOf(savedId) < 0 && JSON.stringify(now) === JSON.stringify(uploadsBefore)
                log("removed", { gone: gone, background: videoEffects.background, sent: sent() })
                if (!gone || find(pre().contentItem, "generatedTile_" + savedId) || videoEffects.background !== "none") { fail("not removed whole, or the background isn't None"); return }
                cap("removed")
                step = end
                return
            } else if (step === end) {
                // Tidy up, also after a failure: nothing saved left, the
                // background as it was, camera off, pre-join closed.
                if (savedId && ids(callBackend.videoUploads()).indexOf(savedId) >= 0) log("left over removed", videoEffects.removeUpload(savedId))
                if (backgroundBefore && videoEffects.background !== backgroundBefore) videoEffects.setBackground(backgroundBefore)
                pre().effectsPaneOpen = false
                pre().cameraOn = false
                pre().cancel()
                log("done", { sent: sent(), background: videoEffects.background, uploads: ids(callBackend.videoUploads()).length === uploadsBefore.length })
                Qt.quit()
                return
            }
            step++
        }
    }
    ]
}
