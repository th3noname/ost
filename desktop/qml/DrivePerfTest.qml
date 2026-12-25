// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

import com.ost.desktop
// --drive-perf-test (TASK-0470): times OneDrive and SharePoint the way you
// use them, on the test data examples/drive_perf_data.rs makes ("OST perf
// test": 300 small files, the pictures first by name, nested folders and
// three large files; the same in a channel's files). Logs one line per
// action, never a file name:
//   DPERF <action> <ms> [key=value …]
// A folder counts as shown at Graph's first page (200 rows; TASK-0468
// pages past it). Actions, in order: root (My files) cold, the test folder cold in Tiles
// with its first screen of thumbnails, scrolling the tiles and back,
// root and the folder warm in List, scrolling the list, Recent / Shared /
// Favorites cold then warm, Libraries and two libraries cold then warm,
// Preview (a picture, a text file), Copy link (the link is deleted
// again), uploads of 1 MB and 100 MB (deleted again) and the 100 MB
// download, the attach picker (Home cold and warm, My files, the test
// folder), the Move/Copy picker's search, and the channel's Files tab cold,
// its test folder and the tab warm.
// --drive-perf-channel=<team>/<channel> (~ for spaces) names the channel;
// --drive-perf-files=<dir> holds aa-upload-1.bin and aa-upload-100.bin (no
// uploads without it). Quits at the end unless --drive-perf-stay.
Item {
    id: perf
    visible: false
    property var win
    // The window's views by name (HarnessTests.qml).
    property var refs
    property var oneDrive
    property var rail
    property var conversation

    function arg(name) {
        const a = Qt.application.arguments.find(x => x.startsWith(name + "="))
        return a ? a.slice(name.length + 1).replace(/~/g, " ") : ""
    }
    function log(...a) { console.warn("DPERF", ...a) }
    readonly property string folderName: "OST perf test"

    // OneDrive's answer for the place asked, in and settled.
    function settled() {
        const o = oneDrive
        return !!o.asked && !o.busy && !!o.driveData && o.samePlace(o.driveData, o.asked)
    }
    function items() { return oneDrive.items || [] }
    function find(name) { return items().find(i => i.name === name) }
    function pictures() { return items().filter(i => /^art-\d+\.png$/.test(i.name)) }
    function thumbsIn(list) { return list.filter(i => !!oneDrive.perfThumb(i.id)).length }
    function folderShown() { return settled() && oneDrive.view === "folder" && oneDrive.here.name === folderName && items().length >= 200 }
    property var perfFolder: null
    property var libs: []
    property var uploaded: null

    // Frames while scrolling: each frame scrolls one step further.
    property var flick: null
    property real lastFrame: 0
    property var frames: []
    property bool scrolling: false
    Connections {
        // (null until HarnessTests sets the window: an undefined target falls
        // back to the parent, which has no frameSwapped; see PerfTest.qml.)
        target: perf.win || null
        function onFrameSwapped() {
            if (!perf.scrolling || !perf.flick) return
            const now = Date.now()
            if (perf.lastFrame) perf.frames.push(now - perf.lastFrame)
            perf.lastFrame = now
            const f = perf.flick
            const end = Math.max(0, f.contentHeight - f.height)
            if (f.contentY >= end - 1) { perf.scrolling = false; return }
            f.contentY = Math.min(end, f.contentY + 240)
        }
    }
    function startScroll(f) { flick = f; f.contentY = 0; frames = []; lastFrame = 0; scrolling = true; win.requestUpdate() }
    function frameStats() {
        const n = frames.length
        if (!n) return "frames=0"
        const s = frames.slice().sort((a, b) => a - b)
        return "frames=" + n + " avg=" + Math.round(frames.reduce((a, b) => a + b, 0) / n) + " p95=" + s[Math.min(n - 1, Math.floor(n * 0.95))] + " max=" + s[n - 1]
    }
    function counters() { return "tiles=" + oneDrive.perfTilesBuilt + " thumb_asks=" + oneDrive.perfThumbAsks + " thumb_gui_ms=" + Math.round(oneDrive.perfThumbGuiMs) }

    function team() {
        const spec = arg("--drive-perf-channel").split("/")
        let teams = []
        try { teams = JSON.parse(Backends.chat.teamsJson || "[]") } catch (e) {}
        const t = teams.find(x => x.name === spec[0])
        const ch = t && (t.channels || []).find(c => c.name === spec[1])
        return ch ? { id: ch.id, name: ch.name } : null
    }
    property var channel: null
    function cf() { return conversation.channelFilesForTest() }
    function cfSettled() { const c = cf(); return !!c && !c.busy && c.items.length > 0 && !!c.here }
    function picker() { return conversation.cloudPickerForTest() }

    // The steps: [name, start, done, info]; a null name runs start only.
    property var steps: []
    property int index: -1
    property real t0: 0
    property real nextAt: 0
    property bool started: false
    property real mark: 0
    function build() {
        const o = oneDrive, fa = o.fileActions
        const files = arg("--drive-perf-files")
        const s = []
        const go = (name, start, done, info) => s.push({ name: name, start: start, done: done, info: info || (() => "") })
        // My files cold, then the test folder in Tiles (cold): its first
        // screen of pictures, then all while scrolling the tiles.
        go("root-cold", () => { rail.current = "onedrive"; o.open("myfiles") }, () => settled() && items().length > 0, () => "items=" + items().length)
        go("folder-tiles-cold", () => {
            o.setViewForTest("tiles"); perf.perfFolder = find(folderName)
            perf.mark = Date.now()
            o.openFolder(perfFolder.name, perfFolder.drive_id, perfFolder.id)
        }, () => folderShown(), () => "items=" + items().length + " " + counters())
        go("thumbs-first-screen", () => { perf.t0 = perf.mark }, () => thumbsIn(pictures().slice(0, 10)) >= 10, () => counters())
        go("scroll-tiles", () => startScroll(o.perfFlick()), () => !scrolling, () => frameStats() + " " + counters())
        // Back at the top: the first screen's pictures again.
        go("thumbs-back-to-top", () => { o.perfFlick().contentY = 0 }, () => thumbsIn(pictures().slice(0, 10)) >= 10, () => counters())
        // List view: My files and the folder warm, then scrolling it.
        go(null, () => o.setViewForTest("list"))
        go("root-warm", () => o.back(0), () => settled() && o.view === "folder" && o.trail.length === 1 && items().length > 0)
        go("folder-warm", () => o.openFolder(perfFolder.name, perfFolder.drive_id, perfFolder.id), () => folderShown(), () => counters())
        go("scroll-list", () => startScroll(o.perfFlick()), () => !scrolling, () => frameStats() + " " + counters())
        // Home, Shared and Favorites, cold then warm.
        for (const pass of ["cold", "warm"])
            for (const v of ["recent", "shared", "favorites"])
                go(v + "-" + pass, () => o.open(v), () => settled() && o.view === v, () => "items=" + items().length)
        // Libraries, and switching between two of them.
        go("libraries-cold", () => o.open("libraries"), () => settled() && o.view === "libraries" && o.libraries.length > 0, () => "libraries=" + o.libraries.length)
        go(null, () => { perf.libs = o.libraries.slice(0, 2) })
        for (const pass of ["cold", "warm"])
            for (const k of [0, 1])
                go("library-" + k + "-" + pass, () => { var l = libs[k] || libs[0]; o.trail = []; o.openFolder(l.site + " · " + l.name, l.drive_id, "") },
                   () => settled() && o.view === "folder" && o.here.drive_id === (libs[k] || libs[0]).drive_id, () => "items=" + items().length)
        // Preview and Copy link in the test folder.
        // (Back into the test folder: My files first, then the folder once
        // My files is in.)
        go(null, () => { o.open("myfiles") }, () => settled() && o.view === "folder" && o.trail.length === 1 && items().length > 0)
        go(null, () => o.openFolder(perfFolder.name, perfFolder.drive_id, perfFolder.id), () => folderShown())
        go("preview-image", () => fa.actForTest(find("art-005.png"), "Preview"), () => { var p = o.previewForTest(); return p.item === "art-005.png" && !p.loading && !!(p.kind || p.error) }, () => JSON.stringify(o.previewForTest().kind || ""))
        go(null, () => o.previewCloseForTest())
        go("preview-text", () => fa.actForTest(find("note-001.txt"), "Preview"), () => { var p = o.previewForTest(); return p.item === "note-001.txt" && !p.loading && !!(p.kind || p.error) }, () => JSON.stringify(o.previewForTest().kind || ""))
        go(null, () => o.previewCloseForTest())
        // (Its menu opens first, as you'd open it to pick Copy link.)
        go(null, () => fa.popupForTest(find("data-003.json")))
        go(null, () => fa.closeAllForTest())
        go("share-link", () => fa.actForTest(find("data-003.json"), "Copy link"), () => !!fa.linkForTest().share_id)
        go(null, () => {
            var l = fa.linkForTest(); fa.closeAllForTest()
            if (l.share_id) Backends.files.shareAction("unlink", JSON.stringify(l.ref), JSON.stringify({ kind: l.kind, share_id: l.share_id }))
        })
        // Uploads (deleted again) and the 100 MB download.
        if (files) {
            for (const mb of [1, 100]) {
                go("upload-" + mb + "MB", () => { Backends.core.statusText = ""; o.upload(perfFolder.drive_id, perfFolder.id, files + "/aa-upload-" + mb + ".bin") },
                   () => String(Backends.core.statusText).indexOf("aa-upload-" + mb + ".bin") >= 0 && !!find("aa-upload-" + mb + ".bin"))
                s[s.length - 1].slow = true
                go(null, () => o.deleteForTest("aa-upload-" + mb + ".bin"), () => settled() && !find("aa-upload-" + mb + ".bin"))
            }
        }
        go("download-100MB", () => { Backends.core.statusText = ""; o.download(JSON.stringify(find("large-100.bin"))) },
           () => String(Backends.core.statusText).indexOf("downloaded") >= 0)
        s[s.length - 1].slow = true
        // The attach picker: Home cold, My files, the test folder, Home warm.
        go(null, () => { rail.current = "chat" })
        go(null, () => { perf.channel = team(); if (channel) Backends.chat.selectChat(channel.id, channel.name) }, () => !channel || Backends.chat.currentChatId === channel.id)
        go("picker-home-cold", () => { var p = picker(); p.entry = "home"; p.open() }, () => { var p = picker().stateForTest(); return !p.loading && p.rows.length > 0 }, () => "rows=" + picker().stateForTest().rows.length)
        go("picker-myfiles", () => picker().openForTest("myfiles"), () => { var p = picker().stateForTest(); return !p.loading && p.rows.length > 0 }, () => "rows=" + picker().stateForTest().rows.length)
        go("picker-folder", () => picker().pickForTest(folderName), () => { var p = picker().stateForTest(); return !p.loading && p.rows.length >= 200 }, () => "rows=" + picker().stateForTest().rows.length)
        go(null, () => picker().close())
        go("picker-home-warm", () => { var p = picker(); p.entry = "home"; p.open() }, () => { var p = picker().stateForTest(); return !p.loading && p.rows.length > 0 }, () => "rows=" + picker().stateForTest().rows.length)
        go(null, () => picker().close())
        // Search: the Move / Copy picker's folder search.
        go(null, () => { rail.current = "onedrive"; o.open("myfiles") }, () => settled() && items().length > 0)
        go(null, () => fa.actForTest(find(folderName), "Copy to"), () => { var p = fa.pickerStateForTest(); return !p.loading })
        go("search", () => fa.pickerSearchForTest("Level", true), () => { var p = fa.pickerStateForTest(); return p.searching && !p.loading }, () => "hits=" + fa.pickerStateForTest().items.length)
        go(null, () => fa.closeAllForTest())
        // The channel's Files tab cold, its test folder, the tab warm.
        go(null, () => { rail.current = "chat" })
        go("channel-files-cold", () => { if (channel) conversation.tab = "Shared" }, () => !channel || cfSettled(), () => "items=" + (cf() ? cf().items.length : 0))
        go("channel-folder", () => { var c = cf(); var f = c && c.items.find(i => i.name === folderName); if (f) c.open(f) },
           () => !channel || (cfSettled() && cf().items.length >= 200), () => "items=" + (cf() ? cf().items.length : 0))
        go(null, () => { if (channel) conversation.tab = conversation.tabNames[0] })
        go(null, () => { var c = chatList().find(x => x.id !== (channel ? channel.id : "") && !x.id.startsWith("48:")); if (c) Backends.chat.selectChat(c.id, c.name) })
        go(null, () => { if (channel) Backends.chat.selectChat(channel.id, channel.name) }, () => !channel || Backends.chat.currentChatId === channel.id)
        go("channel-files-warm", () => { if (channel) conversation.tab = "Shared" }, () => !channel || (cfSettled() && cf().trail.length === 1), () => "items=" + (cf() ? cf().items.length : 0))
        steps = s
    }
    function chatList() { return refs.kChatList ? refs.kChatList.chats : [] }

    Timer {
        interval: 20; repeat: true
        running: !!perf.oneDrive && Backends.core.signedIn && perf.index < perf.steps.length
        onTriggered: {
            if (perf.index < 0) {
                if (Backends.chat.teamsJson.length < 3) return
                perf.build()
                perf.index = 0
                perf.nextAt = Date.now() + 2000
                return
            }
            const st = perf.steps[perf.index]
            if (!perf.started) {
                if (Date.now() < perf.nextAt) return
                perf.started = true
                perf.t0 = Date.now()
                try { st.start() } catch (e) { perf.log("error", st.name || "-", e) }
                return
            }
            const took = Date.now() - perf.t0
            let done = false
            try { done = !st.done || st.done() } catch (e) { done = false }
            if (!done && took < (st.slow ? 300000 : 60000)) return
            if (st.name) perf.log(st.name, done ? Math.round(took) : "timeout", st.info())
            perf.started = false
            perf.index++
            // Each action starts 1.5 s after the last settled, so one's
            // follow-up requests don't slow the next.
            perf.nextAt = Date.now() + 1500
            if (perf.index >= perf.steps.length) {
                perf.log("done")
                if (Qt.application.arguments.indexOf("--drive-perf-stay") < 0) Qt.quit()
            }
        }
    }
}
