// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// Style my room's view (StyleMyRoomView.qml, TASK-0778). In a meeting,
// Teams' confirmation says your meeting video goes off: Start turns it off
// first (as VideoEffectsPane wires it, its turnOffVideo, which CallWindow
// turns into the camera going off), and closing the view never turns it
// on. Each request's tag comes from the backend (unique across the
// pre-join's view and the meeting's); a request whose view closed is
// cancelled, and an answer that still comes for it has its pictures
// forgotten; another view's answer isn't touched. Apply and save keeps the
// selected picture with its theme, then goes back and forgets the others;
// a save that fails says why (a full disk, a folder OST can't write) and
// keeps the pictures. In a meeting Apply is "Apply and turn on video": the
// saved background is chosen first and the video goes on only once it is
// in use; if it can't be loaded the video stays off and the view says so.
// Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 360
    height: 700

    Ost.Theme { id: theme }
    Backend {
        id: core
        Component.onCompleted: Backends.core = core
    }
    CallBackend {
        id: call
        Component.onCompleted: Backends.call = call
    }

    // The pane's side of the wiring (VideoEffectsPane.qml): Start's video
    // off reaches the call as the camera going off.
    property bool cameraOn: true
    property int cameraOns: 0
    property var savedIds: []
    /// Saves given up that came back: listed only.
    property var listedIds: []
    property int backs: 0
    /// What the view asked of the pane, in order: "saved:<id>", "on".
    property var order: []
    /// The background's state as the backend gives it.
    property string bgState: "loading"

    Ost.StyleMyRoomView {
        id: view
        th: theme
        inCall: true
        visible: false
        onVideoOff: root.cameraOn = false
        onWantCamera: if (root.cameraOn) root.cameraOns++
        onSaved: id => { root.savedIds = root.savedIds.concat([id]); root.order = root.order.concat(["saved:" + id]) }
        onTurnOnVideo: { root.cameraOn = true; root.order = root.order.concat(["on"]) }
        onListed: id => root.listedIds = root.listedIds.concat([id])
        onBack: root.backs++
    }

    TestCase {
        name: "StyleMyRoomView"
        when: windowShown

        function find(name) {
            const walk = it => {
                if (it.objectName === name) return it
                for (const c of it.children) { const r = walk(c); if (r) return r }
                return null
            }
            return walk(view)
        }
        function shown(name) {
            const walk = it => {
                if (!it.visible) return null
                if (it.objectName === name) return it
                for (const c of it.children) { const r = walk(c); if (r) return r }
                return null
            }
            return walk(view)
        }
        /// Generated pictures shown, the second one selected.
        function twoResults() {
            open(false)
            mouseClick(find("styleMyRoomGenerate"))
            core.eventsReply("styleMyRoom:1", JSON.stringify({ frames: ["style-my-room-1", "style-my-room-2"] }))
            view.selected = "style-my-room-2"
            waitForRendering(view)
        }
        function calls(name) { return call.mockCalls.filter(c => c[0] === name) }
        // The view as a pane shows it: in a meeting or before joining.
        function open(inCall) {
            view.inCall = inCall
            view.phase = inCall ? "confirm" : "choose"
            view.visible = true
            waitForRendering(view)
        }

        function init() {
            // Every warning fails but the icon provider's, which only the
            // app has (the checkmark on the chosen picture).
            failOnWarning(/^(?![\s\S]*Invalid image provider: image:\/\/fluent)/)
            view.visible = false
            view.sent = []
            view.results = []
            root.cameraOn = true
            root.cameraOns = 0
            root.savedIds = []
            root.listedIds = []
            view.givenUp = []
            root.backs = 0
            root.order = []
            root.bgState = "loading"
            view.activating = ""
            view.savedKey = ""
            view.savedId = ""
            view.activeWaitTicks = 100
            view.saving = ""
            view.error = ""
            view.mood = "fancy"
            let n = 0, m = 0
            call.mockReturns = ({
                styleMyRoomInfo: JSON.stringify({ generationLimit: 100, generatedToday: 0, parallel: 2 }),
                styleMyRoomGenerate: () => "styleMyRoom:" + (++n),
                styleMyRoomSave: () => "styleMyRoomSave:" + (++m),
                videoBackgroundState: () => root.bgState
            })
            call.mockCalls = []
        }

        function test_start_in_a_meeting_turns_the_video_off_first() {
            open(true)
            compare(view.phase, "confirm")
            verify(root.cameraOn, "nothing turns the video off before Start")
            mouseClick(find("styleMyRoomStart"))
            verify(!root.cameraOn, "after Start no video goes out")
            compare(view.phase, "choose")
            waitForRendering(view)
            // Generate takes the pane's preview, never the call's camera.
            mouseClick(find("styleMyRoomGenerate"))
            compare(calls("styleMyRoomGenerate").length, 1)
            compare(root.cameraOns, 0)
            // Closing the view leaves it off.
            view.visible = false
            verify(!root.cameraOn)
        }

        function test_a_late_answer_to_a_closed_view_is_forgotten() {
            open(false)
            mouseClick(find("styleMyRoomGenerate"))
            compare(view.pending, "styleMyRoom:1")
            view.visible = false
            compare(calls("styleMyRoomCancel"), [["styleMyRoomCancel", "styleMyRoom:1"]])
            // Another view's answer: not this view's to forget.
            core.eventsReply("styleMyRoom:7", JSON.stringify({ frames: ["style-my-room-70"] }))
            compare(calls("styleMyRoomClear").length, 0)
            // Its own answer that still came: its pictures forgotten.
            core.eventsReply("styleMyRoom:1", JSON.stringify({ frames: ["style-my-room-1", "style-my-room-2"] }))
            compare(calls("styleMyRoomClear"), [["styleMyRoomClear", JSON.stringify(["style-my-room-1", "style-my-room-2"])]])
            compare(view.results.length, 0)
            compare(view.sent.length, 0)
        }

        function test_apply_and_save_keeps_the_selected_and_forgets_the_rest() {
            twoResults()
            const apply = shown("styleMyRoomApply")
            // Not in a meeting: it saves; the video is left as it is.
            compare(apply.label, "Apply and save background")
            verify(apply.enabledButton)
            mouseClick(apply)
            compare(calls("styleMyRoomSave"), [["styleMyRoomSave", "style-my-room-2", "fancy"]])
            // Once: pressed again while it saves, nothing more is asked.
            verify(!apply.enabledButton)
            mouseClick(apply)
            compare(calls("styleMyRoomSave").length, 1)
            // Another request's answer isn't this save's.
            core.eventsReply("styleMyRoomSave:9", JSON.stringify({ id: "53df6282-6b2d-451b-a148-a2f33f482c53" }))
            compare(root.savedIds.length, 0)
            core.eventsReply("styleMyRoomSave:1", JSON.stringify({ id: "1b7136b3-71e1-4b1c-bf86-70fc7a066e42" }))
            compare(root.savedIds, ["1b7136b3-71e1-4b1c-bf86-70fc7a066e42"])
            compare(root.backs, 1)
            compare(calls("styleMyRoomClear"), [["styleMyRoomClear", JSON.stringify(["style-my-room-1", "style-my-room-2"])]])
            compare(view.results.length, 0)
            // Nothing more was generated or sent for it.
            compare(calls("styleMyRoomGenerate").length, 1)
            compare(calls("videoBackgroundState").length, 0)
            verify(root.order.indexOf("on") < 0)
        }

        readonly property string savedId: "1b7136b3-71e1-4b1c-bf86-70fc7a066e42"
        /// In a meeting, after Start: two pictures, the second selected.
        function meetingResults() {
            open(true)
            mouseClick(find("styleMyRoomStart"))
            waitForRendering(view)
            mouseClick(find("styleMyRoomGenerate"))
            // (The request just sent: the first, or a later one after the
            // view was opened again.)
            core.eventsReply(view.pending, JSON.stringify({ frames: ["style-my-room-1", "style-my-room-2"] }))
            view.selected = "style-my-room-2"
            waitForRendering(view)
            verify(!root.cameraOn)
        }

        function test_in_a_meeting_apply_turns_the_video_on_only_once_the_background_is_in_use() {
            meetingResults()
            const apply = shown("styleMyRoomApply")
            compare(apply.label, "Apply and turn on video")
            mouseClick(apply)
            compare(calls("styleMyRoomSave"), [["styleMyRoomSave", "style-my-room-2", "fancy"]])
            core.eventsReply("styleMyRoomSave:1", JSON.stringify({ id: savedId }))
            // Chosen at once; while it loads the video stays off.
            compare(root.order, ["saved:" + savedId])
            wait(400)
            verify(calls("videoBackgroundState").length >= 2)
            compare(calls("videoBackgroundState")[0], ["videoBackgroundState", savedId])
            verify(!root.cameraOn, "no video while the background loads")
            verify(!apply.enabledButton, "Apply isn't pressed twice meanwhile")
            compare(root.backs, 0)
            // In use: now the video goes on, then the view goes back.
            root.bgState = "ready"
            tryVerify(() => root.cameraOn)
            compare(root.order, ["saved:" + savedId, "on"])
            compare(root.backs, 1)
            compare(view.results.length, 0)
        }

        function test_in_a_meeting_a_background_that_cant_load_leaves_the_video_off() {
            meetingResults()
            root.bgState = "failed"
            mouseClick(shown("styleMyRoomApply"))
            core.eventsReply("styleMyRoomSave:1", JSON.stringify({ id: savedId }))
            tryCompare(view, "error", "apply-load")
            waitForRendering(view)
            verify(!root.cameraOn)
            compare(root.order, ["saved:" + savedId])
            compare(view.results.length, 2)
            compare(root.backs, 0)
            verify(shown("styleMyRoomError").text.indexOf("your video is still off") >= 0, shown("styleMyRoomError").text)
            // Again: the saved background is chosen again, not saved again.
            root.bgState = "ready"
            mouseClick(shown("styleMyRoomApply"))
            tryVerify(() => root.cameraOn)
            compare(calls("styleMyRoomSave").length, 1)
            compare(root.order, ["saved:" + savedId, "saved:" + savedId, "on"])
        }

        function test_in_a_meeting_a_background_that_takes_too_long_leaves_the_video_off() {
            meetingResults()
            view.activeWaitTicks = 3
            mouseClick(shown("styleMyRoomApply"))
            core.eventsReply("styleMyRoomSave:1", JSON.stringify({ id: savedId }))
            tryCompare(view, "error", "apply-load")
            verify(!root.cameraOn)
            // In use too late: the video stays off all the same.
            root.bgState = "ready"
            wait(300)
            verify(!root.cameraOn)
        }

        function test_closing_the_view_while_the_background_loads_leaves_the_video_off() {
            meetingResults()
            mouseClick(shown("styleMyRoomApply"))
            core.eventsReply("styleMyRoomSave:1", JSON.stringify({ id: savedId }))
            view.visible = false
            root.bgState = "ready"
            wait(300)
            verify(!root.cameraOn)
            compare(root.order, ["saved:" + savedId])
        }

        // Codex on #970: the view closed while Apply's save ran must not
        // choose the background or turn the video on when the save's answer
        // comes after; the background stays among yours (listed). Left
        // open, the same answer turns the video on.
        function test_closing_the_view_while_the_save_runs_turns_nothing_on() {
            meetingResults()
            root.bgState = "ready"
            mouseClick(shown("styleMyRoomApply"))
            compare(calls("styleMyRoomSave").length, 1)
            view.visible = false
            core.eventsReply("styleMyRoomSave:1", JSON.stringify({ id: savedId }))
            wait(400)
            verify(!root.cameraOn, "no video after the view closed")
            compare(root.order, [])
            compare(root.listedIds, [savedId])
            compare(view.activating, "")
            // The counter-case: left open, the answer turns the video on.
            meetingResults()
            mouseClick(shown("styleMyRoomApply"))
            core.eventsReply("styleMyRoomSave:2", JSON.stringify({ id: savedId }))
            tryVerify(() => root.cameraOn)
            compare(root.order, ["saved:" + savedId, "on"])
        }

        // Reopened before the old answer comes, and a second save started:
        // only the second one is chosen and turns the video on (correlated by
        // the save's tag).
        function test_a_reopened_views_second_save_is_the_only_one_applied() {
            meetingResults()
            root.bgState = "ready"
            mouseClick(shown("styleMyRoomApply"))
            view.visible = false
            meetingResults()
            mouseClick(shown("styleMyRoomApply"))
            compare(calls("styleMyRoomSave").length, 2)
            core.eventsReply("styleMyRoomSave:1", JSON.stringify({ id: "old-id" }))
            wait(300)
            verify(!root.cameraOn, "the old answer turns nothing on")
            compare(root.order, [])
            compare(root.listedIds, ["old-id"])
            compare(view.saving, "styleMyRoomSave:2")
            core.eventsReply("styleMyRoomSave:2", JSON.stringify({ id: savedId }))
            tryVerify(() => root.cameraOn)
            compare(root.order, ["saved:" + savedId, "on"])
        }

        // The meeting ends (the view's inCall changes) while the save runs:
        // nothing is chosen for the pre-join either.
        function test_leaving_the_meeting_while_the_save_runs_chooses_nothing() {
            meetingResults()
            root.bgState = "ready"
            mouseClick(shown("styleMyRoomApply"))
            view.inCall = false
            core.eventsReply("styleMyRoomSave:1", JSON.stringify({ id: savedId }))
            wait(300)
            verify(!root.cameraOn)
            compare(root.order, [])
            compare(root.listedIds, [savedId])
        }

        // Codex on #970 (06:29): nothing pressed while Apply runs may turn
        // the camera on later. Each control, while the save runs and while
        // the background loads; then the save's late answer and the "ready"
        // tick come. Clear and closing the view are the ways out: no video.
        // Everything else waits while Apply runs (disabled): it changes
        // nothing, and Apply goes on with its own picture, video on once.
        function test_a_control_pressed_while_apply_runs_data() {
            const rows = []
            for (const stage of ["saving", "loading"])
                for (const c of [["clear", 0], ["close", 0], ["another picture", 1], ["generate more", 1], ["a theme", 1], ["apply again", 1]])
                    rows.push({ tag: c[0] + " while " + stage, control: c[0], stage: stage, ons: c[1] })
            return rows
        }
        function test_a_control_pressed_while_apply_runs(d) {
            meetingResults()
            root.bgState = "loading"
            mouseClick(shown("styleMyRoomApply"))
            verify(view.applying)
            if (d.stage === "loading") {
                core.eventsReply("styleMyRoomSave:1", JSON.stringify({ id: savedId }))
                compare(view.activating, savedId)
            }
            const generates = calls("styleMyRoomGenerate").length
            if (d.control === "clear") mouseClick(shown("styleMyRoomClear"))
            else if (d.control === "close") view.visible = false
            else if (d.control === "another picture") view.pick("style-my-room-1")
            else if (d.control === "generate more") mouseClick(shown("styleMyRoomGenerateMore"))
            else if (d.control === "a theme") view.chooseMood("greenhouse")
            else if (d.control === "apply again") mouseClick(shown("styleMyRoomApply"))
            if (d.ons === 1) compare(view.selected, "style-my-room-2", "the picture Apply took stays selected")
            if (d.stage === "saving") core.eventsReply("styleMyRoomSave:1", JSON.stringify({ id: savedId }))
            root.bgState = "ready"
            wait(500)
            compare(root.order.filter(o => o === "on").length, d.ons, "turnOnVideo")
            compare(root.cameraOn, d.ons === 1)
            compare(calls("styleMyRoomGenerate").length, generates, "nothing generated meanwhile")
            compare(calls("styleMyRoomSave").length, 1, "saved once")
            compare(view.mood, "fancy", "the theme stays")
            if (d.ons === 1) compare(root.savedIds, [savedId], "Apply's own picture")
            else compare(view.applying, false)
        }

        // The gate before your video goes on: a background wait that isn't
        // this Apply's any more (a path that changed it without giving Apply
        // up) turns nothing on.
        function test_the_video_goes_on_only_for_this_applys_background() {
            meetingResults()
            root.bgState = "loading"
            mouseClick(shown("styleMyRoomApply"))
            core.eventsReply("styleMyRoomSave:1", JSON.stringify({ id: savedId }))
            view.activating = "someone-elses"
            root.bgState = "ready"
            wait(400)
            verify(!root.cameraOn, "no video for a background this Apply didn't choose")
            compare(root.order, ["saved:" + savedId])
            // Given up, not stuck: Apply works again.
            compare(view.applying, false)
            verify(shown("styleMyRoomApply").enabledButton)
            mouseClick(shown("styleMyRoomApply"))
            tryVerify(() => root.cameraOn)
            compare(root.order.filter(o => o === "on").length, 1)
        }

        function test_a_failed_save_says_why_and_keeps_the_pictures() {
            twoResults()
            mouseClick(shown("styleMyRoomApply"))
            core.eventsReply("styleMyRoomSave:1", JSON.stringify({ error: "disk", folder: "/home/u/.local/share/ost/backgrounds/uploads" }))
            waitForRendering(view)
            compare(view.phase, "results")
            compare(view.results.length, 2)
            compare(calls("styleMyRoomClear").length, 0)
            compare(root.savedIds.length, 0)
            verify(shown("styleMyRoomError").text.indexOf("disk is full") >= 0, shown("styleMyRoomError").text)
            // Try again: the folder can't be written, and it's named.
            verify(shown("styleMyRoomApply").enabledButton)
            mouseClick(shown("styleMyRoomApply"))
            core.eventsReply("styleMyRoomSave:2", JSON.stringify({ error: "folder", folder: "/home/u/.local/share/ost/backgrounds/uploads" }))
            waitForRendering(view)
            verify(shown("styleMyRoomError").text.indexOf("/home/u/.local/share/ost/backgrounds/uploads") >= 0, shown("styleMyRoomError").text)
            mouseClick(shown("styleMyRoomApply"))
            core.eventsReply("styleMyRoomSave:3", JSON.stringify({ error: "limit" }))
            waitForRendering(view)
            compare(shown("styleMyRoomError").text, "Max of 200 images has been saved.")
            compare(view.results.length, 2)
        }

        function test_the_still_picture_line_is_read_before_generate() {
            open(false)
            const line = shown("styleMyRoomDisclosure")
            const gen = shown("styleMyRoomGenerate")
            verify(line && gen)
            verify(line.mapToItem(view, 0, 0).y < gen.mapToItem(view, 0, 0).y)
        }

        function test_the_answer_to_the_waiting_request_is_shown() {
            open(false)
            mouseClick(find("styleMyRoomGenerate"))
            core.eventsReply("styleMyRoom:1", JSON.stringify({ frames: ["style-my-room-1"] }))
            compare(view.phase, "results")
            compare(view.results.length, 1)
            compare(calls("styleMyRoomClear").length, 0)
        }
    }
}
