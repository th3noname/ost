// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import com.ost.desktop
import "thumb_store.mjs" as Thumbs

// File pictures (Graph thumbnails, driveAction "thumb") for one view's
// tiles (TASK-0470). Each picture is asked for once and, when it comes in,
// reaches only the tiles showing that file (thumb_store.mjs): a folder's N
// pictures cost N updates, where a shared map copied on every answer cost
// N × N.
//
// A tile shows its picture with
//   stop = feed.watch(item, p => tile.thumb = p)
// (now when it came in already, else when it does) and calls stop() when
// it goes away.
QtObject {
    id: feed
    /// Graph's size ("medium", "c400x400").
    property string size: "medium"
    readonly property string tag: "thf" + Math.floor(Math.random() * 1e9) + ":"
    readonly property var store: Thumbs.create()
    /// The requests out: their number → the item id.
    readonly property var pending: Object.create(null)
    property int seq: 0
    /// For --drive-perf-test: pictures asked for, and the GUI time their
    /// answers took.
    property int asks: 0
    property real guiMs: 0

    /// The picture that came in for `id`, else "".
    function now(id) { return Thumbs.path(store, id) }
    function watch(it, set) {
        if (!it || !it.id || it.is_folder) return null
        const p = Thumbs.path(store, it.id)
        if (p) { set(p); return null }
        const stop = Thumbs.watch(store, it.id, set)
        if (Thumbs.claim(store, it.id)) {
            asks++
            seq++
            pending[seq] = it.id
            Backends.files.driveAction(tag + seq + ":thumb", JSON.stringify(it), JSON.stringify({ size: size }))
        }
        return stop
    }

    property Connections answers: Connections {
        target: Backends.files
        function onDriveActionDone(op, result, error) {
            if (!op.startsWith(feed.tag)) return
            const t0 = Date.now()
            const n = op.slice(feed.tag.length).split(":")[0]
            const id = feed.pending[n]
            delete feed.pending[n]
            if (error || !result) { if (id) Thumbs.release(feed.store, id); return }
            const v = JSON.parse(result)
            Thumbs.deliver(feed.store, v.id || id, v.path)
            feed.guiMs += Date.now() - t0
        }
    }
}
