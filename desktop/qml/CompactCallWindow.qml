// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window
import com.ost.desktop

// Teams' compact meeting view (call monitor, measured on winpc
// 2026-11-08): while the meeting window is minimised, a 521.33 x 248
// window at the screen's bottom right with
// - a 32 px title bar: Minimize, "Show only active speaker" and
//   "Maximize meeting window" (24 x 23.33, radius 4, 16 px #424242
//   glyphs, filled on hover) at 434.33, 464.33 and 494.33;
// - a 40 px toolbar: Camera, Mic, Share, Raise, React and People (32 px,
//   radius 4, 20 px glyphs at 6; the People count 14 px at 22.23) from
//   106.67, 46 apart, then Leave at 382.67;
// - the stage: tiles 170 square (inset 2) from 5.66 at y 72, name tags
//   without the name, 4 px in.
// On Wayland an app can neither place its windows nor keep them above
// others, so there (KDE Plasma, Hyprland and other compositors with a
// layer shell) the view is a layer-shell surface at the work area's
// bottom right, over other windows; dragging its title bar moves it, and
// Minimize puts it away until the meeting window is shown again. GNOME
// has no layer shell: it is an ordinary window there.
Window {
    id: cw
    /// The call window (state and actions).
    property var call
    /// The app's theme (a context property), here by name.
    readonly property Theme th: theme
    property bool activeSpeakerOnly: false
    signal restore()
    /// While you present: Teams' gallery call monitor (data-cm-mode
    /// "gallery", measured on testpc1 2026-12-10 sharing a window in a Meet
    /// now, Teams desktop 26334): 190 x 285, the call duration and three
    /// title buttons, a toolbar of Mic, Camera, Stop sharing and People,
    /// then a preview of what you share above your own video
    /// (useCallMonitorData's canRenderSharingPreview: the gallery mode, a
    /// screen or window share).
    /// ("Show only active speaker" leaves it for the speaker's view.)
    readonly property bool gallery: !!call && call.sharing && call.shareKind !== "camera" && !activeSpeakerOnly
    // (Window sizes are whole logical pixels: 521.33 rounds to 521.)
    width: gallery ? 190 : 521; height: gallery ? 285 : 248
    flags: Qt.Window | Qt.FramelessWindowHint | Qt.WindowStaysOnTopHint
    title: qsTr("Meeting compact view | %1").arg(call ? call.peer : "") + " | OST"
    color: cw.th.menu
    // Where it was dragged: its distance from the work area's right and
    // bottom edges (Teams keeps the last position).
    property real rightGap: 6.67
    property real bottomGap: 35
    x: screen ? screen.virtualX + screen.desktopAvailableWidth - width - rightGap : 0
    y: screen ? screen.virtualY + screen.desktopAvailableHeight - height - bottomGap : 0
    /// A layer-shell surface (Wayland with a layer shell).
    property bool layered: false
    /// Minimize on a layer-shell surface (which can't be minimized): put
    /// away until the meeting window shows again (CallWindow).
    property bool putAway: false
    WindowTool { id: windowTool }
    Component.onCompleted: layered = windowTool.layerPrepare("ost-call-monitor", 2)
    onVisibleChanged: if (visible) place()
    function place() {
        // Anchored bottom (2) and right (8).
        if (layered) windowTool.layerPlace(2 | 8, 0, 0, Math.round(rightGap), Math.round(bottomGap))
    }
    /// The title bar's Minimize: Teams counts the click towards "Don't
    /// need the floating window?" (call_monitor.rs), then minimizes.
    /// Whether starting a share minimizes the meeting window at (x, y,
    /// width, height) for the call monitor (call_monitor.rs: a window
    /// share always; otherwise by how much of the window the share covers).
    function shareMinimizes(x, y, width, height, window) { return Backends.core.shareMinimizes(x, y, width, height, window) }
    function minimizeClicked() {
        if (Backends.core.callMonitorMinimized(cw.call.sharing, true)) {
            cw.call.showMonitorSuggestion()
            Backends.core.callMonitorSuggestionHandled()
        }
        if (cw.layered) cw.putAway = true; else cw.showMinimized()
    }
    function moveBy(dx, dy) {
        const sw = screen ? screen.desktopAvailableWidth : 1920, sh = screen ? screen.desktopAvailableHeight : 1080
        rightGap = Math.max(0, Math.min(sw - width, rightGap - dx))
        bottomGap = Math.max(0, Math.min(sh - height, bottomGap - dy))
        place()
    }

    readonly property var people: {
        if (!call) return []
        const all = [call.selfEntry].concat(call.othersOrdered)
        if (!activeSpeakerOnly) return all.slice(0, 3)
        const sp = call.others.find(p => p.id === call.speakerId) || call.othersOrdered[0]
        return sp ? [sp] : [call.selfEntry]
    }

    // Title bar (call-monitor-titlebar): drag to move.
    Rectangle {
        width: parent.width; height: 32; color: cw.color
        // A layer surface moves by its margins: each move brings the point
        // you took it by back under the pointer. The pointer's positions
        // are relative to where the surface is, which changes only once the
        // compositor has the new margins, so after each move the positions
        // reported in the next 60 ms (still from the old place) are let go.
        DragHandler {
            target: null
            property point grab
            onActiveChanged: if (active) { if (cw.layered) grab = centroid.position; else cw.startSystemMove() }
            onCentroidChanged: {
                if (!active || !cw.layered || settle.running) return
                const dx = centroid.position.x - grab.x, dy = centroid.position.y - grab.y
                if (Math.abs(dx) < 1 && Math.abs(dy) < 1) return
                cw.moveBy(dx, dy)
                cw.update()
                settle.restart()
            }
        }
        Timer { id: settle; interval: 60 }
        // The gallery's call duration (call-duration, 11 in).
        Text {
            visible: cw.gallery
            x: 11; y: 7.44; height: 17.14; verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
            text: cw.call ? cw.call.clock(cw.call.seconds) : ""
            font.family: cw.th.font; font.pixelSize: 12
            color: cw.th.textStrong
        }
        Repeater {
            model: cw.gallery ? [
                { x: 108, icon: "subtract-20", tip: qsTr("Minimize"), act: "min" },
                { x: 136, icon: "rectangle-landscape-20", tip: qsTr("Show only active speaker"), act: "speaker" },
                { x: 164, icon: "picture-in-picture-exit-20", tip: qsTr("Maximize meeting window"), act: "max" }
            ] : [
                { x: 434.33, icon: "subtract-20", tip: qsTr("Minimize"), act: "min" },
                { x: 464.33, icon: "rectangle-landscape-20", tip: qsTr("Show only active speaker"), act: "speaker" },
                { x: 494.33, icon: "picture-in-picture-exit-20", tip: qsTr("Maximize meeting window"), act: "max" }
            ]
            Rectangle {
                id: hcFill1
                required property var modelData
                x: modelData.x; y: cw.gallery ? 3.5 : 4.33; width: 24; height: cw.gallery ? 24 : 23.33; radius: 4
                color: tbHover.hovered ? cw.th.pick("#F5F5F5", "#383838", "#1AEBFF") : "transparent"
                FluentIcon {
                    anchors.centerIn: parent; size: 16
                    name: parent.modelData.icon + (tbHover.hovered ? "-filled" : "")
                    color: cw.th.onFill(hcFill1, cw.th.textStrong)
                }
                HoverHandler { id: tbHover; cursorShape: Qt.PointingHandCursor }
                TapHandler {
                    onTapped: {
                        var a = parent.modelData.act
                        if (a === "min") cw.minimizeClicked()
                        else if (a === "speaker") cw.activeSpeakerOnly = !cw.activeSpeakerOnly
                        else cw.restore()
                    }
                }
                Accessible.role: Accessible.Button
                Accessible.name: modelData.tip
            }
        }
    }

    // Toolbar (ubar-toolbar-wrapper).
    Item {
        visible: !cw.gallery
        y: 32; width: parent.width; height: 40
        Repeater {
            model: cw.call ? [
                { icon: cw.call.cameraOn ? "call-camera-filled" : "call-camera-off-filled", tip: cw.call.cameraOn ? qsTr("Turn camera off") : qsTr("Turn camera on"), strong: true, act: "camera" },
                { icon: !cw.call.hasAudio ? "speaker-mute-20-filled" : cw.call.muted ? "call-mic-off-filled" : "call-mic-filled", tip: !cw.call.hasAudio ? qsTr("Turn audio on") : cw.call.muted ? qsTr("Unmute mic") : qsTr("Mute mic"), strong: true, act: "mic" },
                // Teams' ShareButton, as on the bar (share_gate): disabled
                // with its reason.
                { icon: cw.call.sharing ? "call-share-stop-filled" : "call-share-filled", tip: cw.call.shareTip(cw.call.shareGate.tip), strong: true, act: "share",
                  disabled: !cw.call.controlEnabled("ShareButton") },
                { icon: "call-raise", tip: cw.call.handRaised ? qsTr("Lower your hand") : qsTr("Raise your hand"), act: "raise" },
                { icon: "call-react", tip: qsTr("React"), act: "react" },
                { icon: "call-people", tip: qsTr("People"), act: "people", count: cw.call.roster.filter(p => p.active !== false).length }
            ] : []
            Rectangle {
                id: hcFill2
                required property var modelData
                required property int index
                x: 106.67 + index * 46; y: 4; width: 32; height: 32; radius: 4
                color: btHover.hovered && !hcFill2.modelData.disabled ? cw.th.rowHover : "transparent"
                opacity: hcFill2.modelData.disabled ? 0.45 : 1
                FluentIcon {
                    x: parent.modelData.count !== undefined ? 2.23 : 6; y: 6; size: 20
                    name: parent.modelData.icon
                    color: cw.th.onFill(hcFill2, parent.modelData.strong || btHover.hovered ? cw.th.text : cw.th.textStrong)
                }
                Text {
                    visible: parent.modelData.count !== undefined
                    x: 22.23; y: 6; height: 20; verticalAlignment: Text.AlignVCenter
                    textFormat: Text.PlainText
                    text: parent.modelData.count || ""
                    font.family: cw.th.font; font.pixelSize: 14
                    color: cw.th.onFill(hcFill2, cw.th.textStrong)
                }
                HoverHandler { id: btHover; cursorShape: parent.modelData.disabled ? Qt.ArrowCursor : Qt.PointingHandCursor }
                TapHandler {
                    onTapped: {
                        const a = parent.modelData.act, w = cw, c = w.call
                        if (a === "camera") c.toggleCamera()
                        // Teams' call monitor in no audio mode shows the
                        // call window instead of turning audio on.
                        else if (a === "mic" && !c.hasAudio) w.restore()
                        else if (a === "mic") c.toggleMute()
                        // Teams: Stop sharing stops it; Share shows the call
                        // window with its share tray.
                        else if (a === "share" && parent.modelData.disabled) return
                        else if (a === "share" && c.sharing) c.runControl("ShareButton")
                        else if (a === "share") { w.restore(); c.runControl("ShareButton") }
                        else if (a === "raise") c.toggleHand()
                        else { c.side = a === "people" ? "people" : c.side; w.restore() }
                    }
                }
                Accessible.role: Accessible.Button
                Accessible.name: modelData.tip
            }
        }
        Rectangle {
            id: hcFill3
            x: 382.67; y: 4; width: 32; height: 32; radius: 4
            color: leaveHover.hovered ? cw.th.rowHover : "transparent"
            FluentIcon { x: 6; y: 6; size: 20; name: "call-leave-filled"; color: cw.th.onFill(hcFill3, cw.th.nmcLeave) }
            HoverHandler { id: leaveHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: cw.call.leave() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Leave")
        }
    }

    // The gallery's toolbar while you present: Mic and Camera (core
    // controls, from 4), Stop sharing and People (from 106), 32 square, 48
    // apart.
    Item {
        visible: cw.gallery
        y: 32; width: parent.width; height: 40
        Repeater {
            model: cw.gallery ? [
                { x: 4, icon: !cw.call.hasAudio ? "speaker-mute-20-filled" : cw.call.muted ? "call-mic-off-filled" : "call-mic-filled", tip: !cw.call.hasAudio ? qsTr("Turn audio on") : cw.call.muted ? qsTr("Unmute mic") : qsTr("Mute mic"), act: "mic" },
                { x: 52, icon: cw.call.cameraOn ? "call-camera-filled" : "call-camera-off-filled", tip: cw.call.cameraOn ? qsTr("Turn camera off") : qsTr("Turn camera on"), act: "camera" },
                { x: 106, icon: "call-share-stop-filled", tip: qsTr("Stop sharing"), act: "share", danger: true },
                { x: 154, icon: "call-people", tip: qsTr("People"), act: "people" }
            ] : []
            Rectangle {
                id: hcFill4
                required property var modelData
                x: modelData.x; y: 4; width: 32; height: 32; radius: 4
                color: gbHover.hovered ? cw.th.rowHover : "transparent"
                FluentIcon {
                    x: 6; y: 6; size: 20
                    name: parent.modelData.icon
                    color: cw.th.onFill(hcFill4, parent.modelData.danger ? cw.th.nmcLeave : gbHover.hovered ? cw.th.text : cw.th.textStrong)
                }
                HoverHandler { id: gbHover; cursorShape: Qt.PointingHandCursor }
                TapHandler {
                    onTapped: {
                        var a = parent.modelData.act
                        if (a === "camera") cw.call.toggleCamera()
                        else if (a === "mic" && !cw.call.hasAudio) cw.restore()
                        else if (a === "mic") cw.call.toggleMute()
                        // Stop sharing, as the bar's Share does while you share.
                        else if (a === "share") cw.call.runControl("ShareButton")
                        else { cw.call.side = "people"; cw.restore() }
                    }
                }
                Accessible.role: Accessible.Button
                Accessible.name: modelData.tip
            }
        }
    }
    // The gallery's stage (Shared content view, 3 in, from 75): the preview
    // of what you share (SharingPreview, 184 x 103), then your own video
    // (MyselfVideo, 180 x 99, 2 in): your camera, or your picture.
    Item {
        visible: cw.gallery
        x: 3; y: 75; width: 184; height: 207
        // (The frames are made at run time: qmllint can't see OST's own
        // types.)
        Item {
            id: previewHost
            width: 184; height: 103
            Component.onCompleted: Qt.createQmlObject('import com.ost.desktop\nVideoFrame { anchors.fill: parent; source: "myshare"; fit: true; letterbox: false }', previewHost, "sharePreview")
        }
        Rectangle {
            id: hcFill5
            x: 2; y: 105; width: 180; height: 99
            // (Your tile's soft gradient, as in the call window.)
            gradient: Gradient {
                GradientStop { position: 0.0; color: cw.th.hc("#F6EEF2", "#000000") }
                GradientStop { position: 1.0; color: cw.th.hc("#EEF0F8", "#000000") }
            }
            property var selfFrame: null
            Avatar {
                visible: !hcFill5.selfFrame || !hcFill5.selfFrame.visible
                x: (parent.width - width) / 2; y: 25.25; size: 48
                name: cw.call ? cw.call.selfEntry.name : ""; photoId: "me"
            }
            Component.onCompleted: {
                // (Mirrored, as your own video is everywhere: MeetingTile.)
                var f = Qt.createQmlObject('import QtQuick\nimport com.ost.desktop\nVideoFrame { id: v; anchors.fill: parent; source: "self"; transform: Scale { origin.x: v.width / 2; xScale: -1 } }', hcFill5, "galleryself")
                f.visible = Qt.binding(() => cw.gallery && !!cw.call && cw.call.cameraOn && f.hasFrame)
                selfFrame = f
            }
            // Its name tag: the signal and the mic (participant-info-nametag).
            Rectangle {
                id: hcFill6
                // (Over the video, made after it.)
                z: 1
                x: 4; y: 71; width: 55; height: 24; radius: 4
                color: Qt.rgba(0, 0, 0, 0.5)
                Row {
                    anchors.centerIn: parent; spacing: 6
                    FluentIcon { name: "cellular-data-1-20"; size: 16; color: cw.th.onFill(hcFill6, "white") }
                    FluentIcon { name: cw.call && cw.call.muted ? "mic-off-20-filled" : "mic-20-filled"; size: 16; color: cw.th.onFill(hcFill6, "white") }
                }
            }
        }
    }

    // Stage: up to three tiles, or the active speaker only.
    Row {
        visible: !cw.gallery
        x: 5.66; y: 72
        Repeater {
            model: cw.visible ? cw.people : []
            MeetingTile {
                required property var modelData
                call: cw.call
                person: modelData
                compact: true
                hoverNames: false
                width: 170; height: 170
            }
        }
    }
}
