// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A call's tile (MeetingTile.qml) with the file's component behaviour bound
// (TASK-0782): the actively signing badge's five bars read their own peak
// and half-period (bar.modelData, bar.half), the network bars their own
// index, the video its own source and frame. Your own tile, camera on with
// a frame, signing with a voice interpreter tethered, and the network
// indicator shown: the badge and its bars, and the three network bars
// (Poor: two lit), draw with nothing warning.
Item {
    // The views read their backends through the Backends registry
    // (TASK-0846): its members are these stand-ins.
    Component.onCompleted: { Backends.core = backend }

    id: top
    width: 640
    height: 400

    // What MeetingTile and its avatar read from Main.qml's context (the
    // backend's QML stand-in).
    Ost.Theme { id: theme }
    Backend { id: backend; mockReturns: ({ regionalFormatsJson: "{}" }) }

    // The call window's side of a tile (CallWindow.qml), only what a tile reads.
    QtObject {
        id: call
        signal tileMenuRequested(string key)
        property bool tilesHighContrast: false
        property bool roomMode: false
        property bool incomingVideoOff: false
        property var videoKeys: ({})
        property bool cameraOn: true
        property var hands: []
        property var speakingIds: []
        property var pinnedIds: []
        property int reactions: 0
        property color reactionWash: "transparent"
        property string selfId: "8:orgid:me"
        property var selfEntry: ({ id: "8:orgid:me", self: true })
        property bool meeting: true
        property bool oneOnOne: false
        property bool muted: false
        property bool hasAudio: true
        property bool nsiVisible: true
        property string networkStrength: "Poor"
        property bool signMode: false
        property bool stageVisualRefresh: false
        property string tileMenuFor: ""
        property var tileHoverForTest: null
        property color tileOutlineHighContrast: "white"
        property string mySkinTone: ""
        function isSigning(id) { return id === selfId }
        function tetheredOf(p) { return [{ id: "8:orgid:vi", name: "Vi" }] }
        function signingTooltip(t) { return "Vi is voicing for you" }
        function fitted(key) { return false }
        function reactionFor(id) { return null }
        function reactionSpriteUrl(name, tone, sheet) { return "" }
        function tileBackground(id) { return [] }
        function handGlyph(tone) { return "" }
        function signerShown(p) { return false }
        function remoteStrength(p) { return "" }
        function remoteFeedback(p) { return null }
        function showNetworkPopover() {}
        function leaveNetworkPopover() {}
        function openTileMenu() {}
        function openTileMenuAt() {}
    }

    TestCase {
        name: "MeetingTileBound"
        when: windowShown

        function all(item, pred, out) {
            if (pred(item)) out.push(item)
            for (const k of item.children) all(k, pred, out)
            return out
        }

        function test_own_tile_draws_its_badge_and_network_bars() {
            failOnWarning(/ReferenceError|TypeError|is not defined|Cannot read/)
            const c = Qt.createComponent(Qt.resolvedUrl("../qml/MeetingTile.qml"))
            compare(c.status, Component.Ready, c.errorString())
            const t = createTemporaryObject(c, top, {
                width: 640, height: 360, call: call,
                person: { id: "8:orgid:me", name: "Me", self: true }
            })
            verify(t)
            compare(t.videoKey, "self")
            // The video shows once a frame has come (the stand-in's setter).
            const video = all(t, i => i.hasFrame !== undefined && i.setHasFrame !== undefined, [])[0]
            verify(video, "the tile's video")
            video.setHasFrame(true)
            tryVerify(() => video.visible)
            // The signing badge: five bars, each with its own peak.
            const bars = all(t, i => i.level !== undefined && i.half !== undefined, [])
            compare(bars.length, 5)
            compare(bars.map(b => b.modelData), [1.0, 1.4, 1.8, 1.4, 1.0])
            for (const b of bars) verify(b.half >= 150 && b.half <= 275, "half " + b.half)
            // The network indicator: three bars, Poor lights two.
            const net = all(t, i => i.lit !== undefined && i.strength !== undefined, [])[0]
            verify(net && net.visible, "the network indicator")
            compare(net.lit, 2)
            const netBars = all(net, i => i.index !== undefined && i !== net, [])
            compare(netBars.length, 3)
            compare(netBars.map(b => b.opacity), [1, 1, 0.3])
            compare(netBars.map(b => b.height), [4, 7, 10])
        }
    }
}
