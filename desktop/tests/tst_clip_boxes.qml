// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// ClipBoxes (TASK-0953): a finished recording goes into the box that asked
// for it in the chat it was recorded for, or, when a toast opened another
// chat over the recorder, to the chat it was recorded for (never this
// chat's box); and a closing view's clips go, except a box whose Send was
// pressed. Driven with made-up recordings (no camera). Offscreen
// (tools/ci/qml-tests.sh).
Item {
    // The views read their backends through the Backends registry
    // (TASK-0846): its members are these stand-ins.
    Component.onCompleted: { Backends.core = backend; Backends.chat = chatBackend }

    id: root

    // ClipBoxes reads the window's chatBackend and backend.
    QtObject {
        id: chatBackend
        signal videoClipUploaded(string path, string json)
        property var uploads: []
        function videoClipUpload(chat, path, thumb) { uploads = uploads.concat([[chat, path]]) }
    }
    QtObject {
        id: backend
        signal clipRendered(string json)
        property var removed: []
        property var renders: []
        function removeRecorderFile(path) { removed = removed.concat([path]) }
        function renderClip(spec) { renders = renders.concat([JSON.parse(spec).segments[0].path]) }
    }
    // Two compose boxes (the view's own and a reply box).
    Item { id: box; property var videoClip: null }
    Item { id: replyBox; property var videoClip: null }
    Ost.ClipBoxes { id: clips; chat: "19:me_t1@unq.gbl.spaces"; defaultBox: box }
    SignalSpy { id: elsewhere; target: clips; signalName: "recordedElsewhere" }

    TestCase {
        name: "ClipBoxes"
        function init() {
            box.videoClip = null; replyBox.videoClip = null
            clips.clipBox = null; clips.filled = []; clips.clipWaiting = []
            chatBackend.uploads = []; backend.removed = []; backend.renders = []
            elsewhere.clear()
        }
        function test_a_recording_for_this_chat_goes_into_its_box() {
            clips.recordingFinished(clips.chat, { path: "/rec/a.mp4", thumb: "/rec/a.jpg" })
            compare(box.videoClip.path, "/rec/a.mp4")
            compare(box.videoClip.uploading, true)
            compare(chatBackend.uploads, [[clips.chat, "/rec/a.mp4"]])
            compare(elsewhere.count, 0)
        }
        // The case a toast makes: recorded for test3, finished with test1
        // open. test3's, never in test1's box or stored for test1.
        function test_a_recording_for_another_chat_is_that_chats() {
            clips.recordingFinished("19:new-test3@thread.v2", { path: "/rec/b.mp4", thumb: "/rec/b.jpg" })
            compare(box.videoClip, null)
            compare(chatBackend.uploads, [])
            compare(elsewhere.count, 1)
            compare(elsewhere.signalArguments[0][0], "19:new-test3@thread.v2")
            compare(elsewhere.signalArguments[0][1].path, "/rec/b.mp4")
        }
        // An edited one for this chat: made into one file first.
        function test_an_edited_recording_is_rendered_first() {
            clips.recordingFinished(clips.chat, { spec: { segments: [{ path: "/rec/c.webm" }] }, thumb: "/rec/c.jpg" })
            compare(box.videoClip.rendering, true)
            compare(backend.renders, ["/rec/c.webm"])
        }
        // Closing (or quitting): the boxes' clips go, except the box whose
        // Send was pressed while its clip was being stored.
        function test_closing_keeps_only_the_sent_boxs_recording() {
            clips.recordingFinished(clips.chat, { path: "/rec/a.mp4", thumb: "/rec/a.jpg" })
            clips.clipBox = replyBox
            clips.recordingFinished(clips.chat, { path: "/rec/r.mp4", thumb: "/rec/r.jpg" })
            clips.discardAll(box)
            compare(backend.removed, ["/rec/r.mp4"])
            compare(box.videoClip.path, "/rec/a.mp4")
            compare(replyBox.videoClip, null)
        }
        function test_closing_with_no_send_pressed_removes_every_recording() {
            clips.recordingFinished(clips.chat, { path: "/rec/a.mp4", thumb: "/rec/a.jpg" })
            clips.discardAll(null)
            compare(backend.removed, ["/rec/a.mp4"])
            compare(box.videoClip, null)
        }
    }
}
