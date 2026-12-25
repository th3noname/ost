// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

import com.ost.desktop
// In control of a presenter's screen: our mouse and keys go to it (Teams'
// control capturer: positions over the picture from 0 to 65535, moves at
// most every 30–50 ms). Laid over `frame`, the VideoFrame showing their
// screen (a meeting's share tile, or a 1:1 call's shared screen).
MouseArea {
    id: area
    /// The VideoFrame with the shared screen.
    property VideoFrame frame
    property bool active: false
    enabled: active
    visible: active
    x: frame ? frame.x : 0; y: frame ? frame.y : 0
    width: frame ? frame.width : 0; height: frame ? frame.height : 0
    hoverEnabled: true
    acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
    cursorShape: Qt.ArrowCursor
    focus: active
    // The picture inside the frame (fitted, letterboxed).
    readonly property real fw: frame && frame.frameWidth > 0 ? frame.frameWidth : width
    readonly property real fh: frame && frame.frameHeight > 0 ? frame.frameHeight : height
    readonly property real pictureScale: Math.min(width / fw, height / fh)
    readonly property real px: (width - fw * pictureScale) / 2
    readonly property real py: (height - fh * pictureScale) / 2
    property real lastMove: 0
    // A point over the picture, in the frame's own coordinates: the frame
    // reads unmirrored in a right-to-left layout while this area is laid
    // out mirrored, so its x runs the other way (src/i18n.cpp).
    function fx(mx) { return frame ? area.mapToItem(frame, mx, 0).x : mx }
    function nx(mx) { return (fx(mx) - px) / (fw * pictureScale) }
    // (Through the frame's own transform too: the viewer's share zoom.)
    function fy(my) { return frame ? area.mapToItem(frame, 0, my).y : my }
    function ny(my) { return (fy(my) - py) / (fh * pictureScale) }
    function inside(mx, my) { const x = nx(mx), y = ny(my); return x >= 0 && x < 1 && y >= 0 && y < 1 }
    function button(b) { return b === Qt.RightButton ? 1 : b === Qt.MiddleButton ? 2 : 0 }
    onPositionChanged: mouse => {
        if (!inside(mouse.x, mouse.y)) return
        const now = Date.now()
        if (now - lastMove < (pressed ? 30 : 50)) return
        lastMove = now
        Backends.call.controlMouse(0, 0, false, nx(mouse.x), ny(mouse.y), 0)
    }
    // Buttons pressed on the picture: their release goes too, even off the
    // picture (at its edge), so nothing stays held down on the presenter's
    // screen after a drag out.
    property int downButtons: 0
    onPressed: mouse => {
        forceActiveFocus()
        if (!inside(mouse.x, mouse.y)) return
        downButtons |= mouse.button
        Backends.call.controlMouse(2, button(mouse.button), true, nx(mouse.x), ny(mouse.y), 0)
    }
    onReleased: mouse => {
        if (!(downButtons & mouse.button)) return
        downButtons &= ~mouse.button
        Backends.call.controlMouse(2, button(mouse.button), false, nx(mouse.x), ny(mouse.y), 0)
    }
    // Teams' capturer sends a notch (±120) per wheel event, whatever its
    // size: a wheel click is a notch here too (WSLg and some mice report
    // less than 120 a click). A touchpad's small steps add up to a notch
    // instead of each being one, and a sideways scroll isn't sent (Teams
    // sends it as a vertical notch up).
    property real wheelRest: 0
    onWheel: wheel => {
        wheel.accepted = true
        const dy = wheel.angleDelta.y
        if (dy === 0) return
        const at = [nx(wheel.x), ny(wheel.y)]
        if (Math.abs(dy) >= 60) {
            wheelRest = 0
            Backends.call.controlMouse(1, 0, false, at[0], at[1], dy > 0 ? 120 : -120)
            return
        }
        wheelRest = (Math.sign(dy) === Math.sign(wheelRest) ? wheelRest : 0) + dy
        if (Math.abs(wheelRest) >= 120) {
            Backends.call.controlMouse(1, 0, false, at[0], at[1], wheelRest > 0 ? 120 : -120)
            wheelRest = 0
        }
    }
    // While the picture has the keyboard, every key is the presenter's
    // (Teams stops its own shortcuts there too).
    Keys.onShortcutOverride: event => { event.accepted = true }
    Keys.onPressed: event => { Backends.call.controlKey(event.key, event.nativeScanCode, false, event.isAutoRepeat); event.accepted = true }
    Keys.onReleased: event => { if (!event.isAutoRepeat) Backends.call.controlKey(event.key, event.nativeScanCode, true, false); event.accepted = true }
    // Losing the focus lets go of held keys (Teams' blur).
    onActiveFocusChanged: if (!activeFocus && active) Backends.call.controlReleaseKeys()
    onActiveChanged: { downButtons = 0; wheelRest = 0 }
}
