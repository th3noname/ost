// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import com.ost.desktop
import QtQuick.Window

// Teams' Record video clip for a window's compose boxes: the recorder,
// opened for the box that asked; its clip goes into that box and is stored
// at once (Teams uploads it as the recorder closes). A conversation view
// has one, and a channel in a window of its own has its own, so the
// recorder opens over that window (TASK-0434).
Item {
    id: root
    /// The conversation a recorded clip is stored for.
    property string chat: ""
    /// The box filled when none asked: the view's own compose box.
    property Item defaultBox: null
    /// The box the recorder fills: the view's own, a reply box or a
    /// message's edit box (Teams' edit box ▸ Actions and apps ▸ Record
    /// video clip).
    property Item clipBox: null
    /// The boxes whose clips are being rendered or stored (several reply
    /// boxes can each be waiting for theirs, TASK-0420); a result goes to
    /// the box whose clip it is.
    property var clipWaiting: []
    /// The boxes given a clip (a closing window's are discarded).
    property var filled: []
    /// A box's clip was stored (it can be sent now).
    signal stored(Item box)
    /// A clip recorded for `chat` finished after the view moved to another
    /// chat (a toast opens one over the recorder): it's that chat's, not a
    /// box's here (TASK-0953).
    signal recordedElsewhere(string chat, var clip)
    // Teams' recorder, made the first time it's used (TASK-0484: one per
    // conversation, each with its players and camera session, was made at
    // start-up).
    readonly property var recorder: recorderLoader.item
    function makeRecorder() { recorderLoader.active = true; return recorderLoader.item }

    /// Record a clip for `box`.
    function recordFor(box) {
        root.clipBox = box
        const clipRecorder = root.makeRecorder()
        root.fitRecorder()
        clipRecorder.openFor(root.chat)
    }
    /// The recorder is a fixed 800 x 584 dialog over its window: a smaller
    /// window (a channel's pop-out opens at 588 x 493) grows to hold it,
    /// within its screen, so Close and Continue stay in reach.
    function fitRecorder() {
        const w = root.Window.window
        const clipRecorder = root.recorder
        if (!w || !clipRecorder || w.visibility !== Window.Windowed) return
        const margin = 16
        const s = w.screen
        const maxW = s ? s.width : Infinity
        const maxH = s ? s.height : Infinity
        const wantW = Math.min(maxW, clipRecorder.width + 2 * margin)
        const wantH = Math.min(maxH, clipRecorder.height + 2 * margin)
        if (w.width < wantW) w.width = wantW
        if (w.height < wantH) w.height = wantH
        // (Kept on its screen.)
        if (s) {
            if (w.x + w.width > s.virtualX + maxW) w.x = Math.max(s.virtualX, s.virtualX + maxW - w.width)
            if (w.y + w.height > s.virtualY + maxH) w.y = Math.max(s.virtualY, s.virtualY + maxH - w.height)
        }
    }
    function clipWaitingFor(box) { if (box && root.clipWaiting.indexOf(box) < 0) root.clipWaiting = root.clipWaiting.concat([box]) }
    function clipDone(box) { root.clipWaiting = root.clipWaiting.filter(b => b !== box) }
    function clipBoxes() { return [root.clipBox || root.defaultBox].concat(root.clipWaiting).filter(b => !!b && !!b.videoClip) }
    /// A clip taken out of a box (its recordings deleted).
    function dropClip(box) {
        root.clipDone(box)
        if (!box || !box.videoClip) return
        if (box.videoClip.path) Backends.core.removeRecorderFile(box.videoClip.path)
        if (box.videoClip.spec) for (const sg of box.videoClip.spec.segments) Backends.core.removeRecorderFile(sg.path)
        box.videoClip = null
    }
    /// The view is closing: a recording under way and the clips its boxes
    /// still hold are deleted (the boxes go with it), except `keep`'s (a
    /// box whose Send was pressed while its clip was being stored: its
    /// recording stays for the next start, TASK-0973).
    function discardAll(keep) {
        if (root.recorder && root.recorder.opened) root.recorder.discard()
        for (const b of root.filled) if (b && b.videoClip && b !== keep) root.dropClip(b)
        root.filled = []
        root.clipWaiting = []
    }
    /// A box's clip rendered or stored again (after it failed).
    function retryClip(box) {
        root.clipBox = box
        box.videoClip = Object.assign({}, box.videoClip, { uploading: true, error: "", rendering: !box.videoClip.path })
        root.clipWaitingFor(box)
        if (box.videoClip.path) Backends.chat.videoClipUpload(root.chat, box.videoClip.path, box.videoClip.thumb)
        else Backends.core.renderClip(JSON.stringify(box.videoClip.spec))
    }

    Loader {
        id: recorderLoader
        active: false
        sourceComponent: VideoClipRecorder {
            onFinished: clip => root.recordingFinished(recorderLoader.item ? recorderLoader.item.chatId : "", clip)
        }
    }
    /// The recorder finished `clip`, recorded for `recordedFor`: into the
    /// box that asked, stored at once; recorded for another chat than the
    /// view shows now, that chat's (recordedElsewhere).
    function recordingFinished(recordedFor, clip) {
        if (recordedFor && recordedFor !== root.chat) { root.recordedElsewhere(recordedFor, clip); return }
        const box = root.clipBox || root.defaultBox
        if (!box) return
        box.videoClip = Object.assign({}, clip, { uploading: true, id: "", url: "", rendering: !!clip.spec })
        root.clipWaitingFor(box)
        if (root.filled.indexOf(box) < 0) root.filled = root.filled.concat([box])
        // An edited clip is made into one file first (Teams' recorder
        // does the same before it hands the clip over).
        if (clip.spec) Backends.core.renderClip(JSON.stringify(clip.spec))
        else Backends.chat.videoClipUpload(root.chat, clip.path, clip.thumb)
    }
    Connections {
        target: Backends.core
        function onClipRendered(json) {
            // (The box whose clip it is: its first recording, told back.)
            const r = JSON.parse(json)
            const first = c => c.spec && c.spec.segments && c.spec.segments.length ? String(c.spec.segments[0].path) : ""
            const box = root.clipBoxes().find(b => b.videoClip.rendering && (!r.source || first(b.videoClip) === r.source))
            if (!box) return
            if (r.error) { console.warn("CLIP render failed", r.error); box.videoClip = Object.assign({}, box.videoClip, { uploading: false, rendering: false, error: r.error }); root.clipDone(box); return }
            // The parts' recordings are no longer needed.
            for (const sg of box.videoClip.spec.segments) Backends.core.removeRecorderFile(sg.path)
            box.videoClip = Object.assign({}, box.videoClip, { rendering: false, path: r.path, duration: r.duration })
            Backends.chat.videoClipUpload(root.chat, r.path, box.videoClip.thumb)
        }
    }
    Connections {
        target: Backends.chat
        function onVideoClipUploaded(path, json) {
            const box = root.clipBoxes().find(b => b.videoClip.path === path)
            if (!box) return
            root.clipDone(box)
            const r = JSON.parse(json)
            if (r.error) { console.warn("CLIP upload failed", r.error); box.videoClip = Object.assign({}, box.videoClip, { uploading: false, error: r.error }); return }
            box.videoClip = Object.assign({}, box.videoClip, { uploading: false, id: r.id, url: r.url })
            console.info("CLIP stored", box === root.defaultBox ? "compose" : "edit")
            root.stored(box)
        }
    }
}
