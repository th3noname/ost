// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Controls
import com.ost.desktop
import "raised_hands.mjs" as RaisedHands
import "meeting_stage.mjs" as Stage

// One person's meeting tile, as Teams draws it: a 2 px inset, rounded
// surface; their camera cropped to fill it (yours mirrored), else their
// picture; the name tag; and the outline while they speak.
Item {
    id: mt
    /// The window's theme, typed: read it as mt.th.<token> (TASK-0666).
    readonly property Theme th: theme
    /// The call window (its roster state: videos, hands, speaker, you).
    property var call
    /// High contrast (the call window's theme; TASK-0712).
    readonly property bool hc: !!call && !!call.tilesHighContrast
    property var person: ({})
    readonly property bool self: !!person.self
    /// In a meeting that hides attendees' names (TASK-0642), the backend
    /// names this person as the meeting shows them and marks whether their
    /// identity is hidden (backend_identity_mask.rs): then no photo.
    readonly property bool masked: !self && !!person.identity_hidden
    /// The name the tile shows (as the roster names them).
    readonly property string shownName: person.name || ""
    /// A bot in the call (Teams' isBot: the id starts with "28:").
    readonly property bool bot: !self && String(person.id || "").indexOf("28:") === 0
    /// Call Monitor and side gallery: name tags without the name, 4 px in.
    property bool compact: false
    /// Your tile floating over the stage (two people): the name tag
    /// without your name, 8 px in.
    property bool overlay: false
    /// Teams shows the names of tiles under 250 x 140 only while the tile
    /// is hovered (or has the keyboard).
    readonly property bool smallTile: width < 250 || height < 140
    /// The Call Monitor's tiles never show names.
    property bool hoverNames: true
    readonly property bool nameless: overlay || (compact && !hoverNames) || ((compact || smallTile) && !tileHover.hovered && !mt.activeFocus)
    /// Optimize for room shows the videos on the shared display only;
    /// "Turn off other videos" stops theirs.
    property bool forRoom: false
    readonly property string videoKey: !call || (call.roomMode && !forRoom) ? ""
        : self ? (call.cameraOn ? "self" : "")
        : call.incomingVideoOff ? "" : (call.videoKeys[person.id] || "")
    readonly property int handAt: call ? call.hands.indexOf(person.id) : -1
    /// Sign language mode: they are actively signing (their detection
    /// events), and Teams' badge for it (with a tethered interpreter).
    readonly property bool signing: !!call && call.isSigning(self ? call.selfId : person.id)
    readonly property var tethered: !call || !signing ? [] : call.tetheredOf(self ? call.selfEntry : person)
    readonly property var reaction: { if (!call) return null; call.reactions; return call.reactionFor(self ? call.selfId : (person.id || "")) }
    /// Teams' tile ··· menu (VideoTileMenu.qml): on the people tiles of a
    /// meeting or group call, not the compact view's or the room's own.
    readonly property bool menuOffered: !!call && !compact && !forRoom && !call.roomMode && !bot && !person.calling && person.id !== undefined
                                        && (call.meeting || !call.oneOnOne || videoKey !== "")
    readonly property string menuKey: self ? "me" : (person.id || "")
    readonly property bool menuOpen: !!call && call.tileMenuFor !== "" && call.tileMenuFor === menuKey
    // Test hook: the call asks a shown tile to open its menu from its ···.
    Connections {
        target: mt.call && mt.menuOffered ? mt.call : null
        function onTileMenuRequested(key) { if (key === mt.menuKey && mt.visible && moreButton.visible) mt.call.openTileMenu(moreButton, mt.person) }
    }
    HoverHandler { id: tileHover }
    // Right-click: the same menu at the pointer.
    TapHandler {
        acceptedButtons: Qt.RightButton
        enabled: mt.menuOffered
        onTapped: (ev, button) => mt.call.openTileMenuAt(mt, ev.position.x, ev.position.y, mt.person)
    }

    Rectangle {
        id: surface
        anchors { fill: parent; margins: 2 }
        radius: 6
        color: mt.th.callBackground
        // High contrast (Teams 26304): a black tile with a 1 px outline in
        // the text colour.
        border.width: mt.hc ? 1 : 0.67; border.color: mt.hc ? mt.call.tileOutlineHighContrast : mt.th.tileBorder
        // Teams' camera-off background: four radial gradients, each an
        // ellipse to the farthest corner, CSS-style.
        Canvas {
            id: backdrop
            anchors.fill: parent
            // (None in High contrast: Teams' tiles are plain black there.)
            visible: !video.visible && !mt.hc
            readonly property var spec: mt.call && mt.person.id !== undefined ? mt.call.tileBackground(mt.person.id || "me") : []
            onSpecChanged: requestPaint()
            onWidthChanged: requestPaint()
            onHeightChanged: requestPaint()
            onPaint: {
                const ctx = getContext("2d")
                ctx.reset()
                const w = width, h = height
                // Round the corners as the surface does.
                ctx.beginPath(); ctx.roundedRect(0, 0, w, h, 6, 6); ctx.clip()
                for (const g of spec) {
                    const cx = w * g.x / 100, cy = h * g.y / 100
                    const rx = Math.max(Math.abs(cx), Math.abs(w - cx)) * Math.SQRT2
                    const ry = Math.max(Math.abs(cy), Math.abs(h - cy)) * Math.SQRT2
                    if (rx <= 0 || ry <= 0) continue
                    ctx.save()
                    ctx.translate(cx, cy)
                    ctx.scale(1, ry / rx)
                    const grad = ctx.createRadialGradient(0, 0, 0, 0, 0, rx)
                    grad.addColorStop(0, g.color)
                    grad.addColorStop(Math.min(1, g.stop / 100), "transparent")
                    ctx.fillStyle = grad
                    ctx.fillRect(-cx, -cy * rx / ry, w, h * rx / ry)
                    ctx.restore()
                }
            }
        }
        Avatar {
            id: tileAvatar
            ring: false
            anchors.centerIn: parent
            // Someone being rung: the avatar moves up over Teams'
            // "Calling..." line.
            anchors.verticalCenterOffset: mt.person.calling ? -(callingText.height + 8) / 2 : 0
            // Teams' tile avatar: about half the tile's height, at most
            // 200 (a whole-stage tile, measured on winpc 2026-11-10).
            size: Math.min(200, Math.round(parent.height * 0.4975))
            name: mt.shownName
            // A phone number (`4:`): Teams' phone picture (TASK-0347).
            phone: !mt.self && (mt.person.id || "").indexOf("4:") === 0
            photoId: mt.self ? "me" : phone || mt.masked ? "" : (mt.person.id || "")
            visible: !video.visible && !mt.bot
        }
        Text {
            id: callingText
            visible: !!mt.person.calling && !mt.nameless
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.top: tileAvatar.bottom; anchors.topMargin: 8
            text: qsTr("Calling...")
            font.family: mt.th.font; font.pixelSize: 16; font.weight: Font.DemiBold
            color: mt.th.text
        }
        // A bot (a 28: participant: the Echo bot in the test call) gets
        // Teams' agent avatar instead, at the same size.
        BotAvatar {
            anchors.centerIn: parent
            size: Math.min(200, Math.round(parent.height * 0.4975))
            visible: !video.visible && mt.bot
        }
        VideoFrame {
            id: video
            source: mt.videoKey
            anchors.fill: parent
            radius: 6
            visible: video.source !== "" && video.hasFrame
            // Fit to frame (the tile ··· menu): the whole picture, the
            // tile's own background around it (as Teams shows it).
            fit: !!mt.call && mt.call.fitted(mt.self ? "me" : (mt.person.id || ""))
            transform: Scale { origin.x: video.width / 2; xScale: mt.self ? -1 : 1 }
        }
        // Teams' actively signing badge (293537; on video tiles only):
        // the 5-bar waveform in a pill at the tile's top-left indicator
        // slot (10, 10): 3.5 padding, NeutralBackground2 with a 1 px
        // NeutralStroke1 border, radius 20, the bars in brand. Its tooltip
        // names the voice interpreter.
        Rectangle {
            id: signingBadge
            visible: mt.signing && mt.tethered.length > 0 && video.visible
            x: 10; y: 10; z: 2
            width: 18 + 7 + 2; height: 18 + 7 + 2; radius: 20
            color: mt.th.quoteFill
            border.width: 1; border.color: mt.th.stroke
            Row {
                anchors.centerIn: parent
                spacing: 2
                Repeater {
                    model: [1.0, 1.4, 1.8, 1.4, 1.0]
                    Rectangle {
                        id: bar
                        required property real modelData
                        width: 2; height: 10; radius: 1.5
                        anchors.verticalCenter: parent ? parent.verticalCenter : undefined
                        color: mt.th.brand
                        // Teams' keyframes: scaleY .5 (opacity .8) to the
                        // bar's peak (opacity 1) and back, each bar 0.30 to
                        // 0.55 s, ease-in-out, forever.
                        property real level: 0.5
                        opacity: 0.8 + 0.2 * (level - 0.5) / Math.max(0.01, modelData - 0.5)
                        transform: Scale { origin.y: 5; yScale: bar.level }
                        readonly property int half: Math.round((300 + Math.random() * 250) / 2)
                        SequentialAnimation on level {
                            running: signingBadge.visible
                            loops: Animation.Infinite
                            NumberAnimation { to: bar.modelData; duration: bar.half; easing.type: Easing.InOutQuad }
                            NumberAnimation { to: 0.5; duration: bar.half; easing.type: Easing.InOutQuad }
                        }
                    }
                }
            }
            HoverHandler { id: badgeHover }
            ToolTip.visible: badgeHover.hovered
            ToolTip.text: mt.call ? mt.call.signingTooltip(mt.tethered) : ""
            Accessible.role: Accessible.Graphic
            Accessible.name: ToolTip.text
        }
        // Teams' stream outlines (measured on testpc2 2026-12-08): a 4 px
        // ring, radius 6, and over its inner pixel a 1 px line of the call
        // screen's colour (its ::after, inset 4 with radius 3, outlined).
        component StreamOutline: Rectangle {
            id: streamOutline
            /// The window's theme, typed: read it as streamOutline.th.<token> (TASK-0666).
            readonly property Theme th: theme
            anchors.fill: parent
            radius: 6; color: "transparent"
            border.width: 4
            Rectangle {
                anchors { fill: parent; margins: 3 }
                radius: 4; color: "transparent"
                border.width: 1; border.color: streamOutline.th.callBackground
            }
        }
        // Speaking: Teams' voice-level outline (brand: #5B5FC7, #7F85F5 in
        // the dark, #1AEBFF in High contrast); a signer actively signing
        // gets it too (Teams' isActivelySigning; on your own tile,
        // signingParticipantStreamOutline, with your video on).
        StreamOutline {
            visible: !!mt.call && (!mt.self && mt.call.speakingIds.indexOf(mt.person.id) >= 0
                                   || mt.signing && (!mt.self || video.visible))
            border.color: mt.th.brand
        }
        // A raised hand: Teams' gold outline and "1 ✋" badge.
        StreamOutline {
            visible: mt.handAt >= 0
            border.width: mt.th.handRaisedWidth; border.color: mt.th.handRaised
        }
        Rectangle {
            visible: mt.handAt >= 0
            anchors { left: parent.left; top: parent.top; margins: 10 }
            width: handRow.implicitWidth + 12; height: 27; radius: height / 2
            color: mt.th.handBadge; border.color: mt.th.handBadgeBorder
            Row {
                id: handRow
                anchors.centerIn: parent; spacing: 4
                Text { anchors.verticalCenter: parent.verticalCenter; visible: RaisedHands.handNumber(mt.handAt) > 0; textFormat: Text.PlainText; text: RaisedHands.handNumber(mt.handAt); font.family: mt.th.font; font.pixelSize: mt.th.base; font.weight: Font.DemiBold; color: mt.th.handBadgeText }
                Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: mt.call ? mt.call.handGlyph(mt.self ? mt.call.mySkinTone : (mt.person.hand_tone || 0)) : "\u270B"; font.pixelSize: 16 }
            }
            Accessible.role: Accessible.StaticText
            Accessible.name: qsTr("Hand raised")
        }
        // A reaction (Teams' MeetingReaction on the tile, 926327; measured
        // in Teams web 2026-12-09): the tile washed with NeutralBackground2
        // at 50%, and the latest reaction centred across, its top at the
        // tile's middle, sized by the tile (Stage.tileReactionSize), fading
        // in and out over its 4.25 s (keyframes: 0 to 15.68%, 1 from
        // 31.37% to 81.37%, 0 at the end).
        Rectangle {
            visible: !!mt.reaction
            anchors.fill: parent
            radius: 6
            color: mt.call ? mt.call.reactionWash : "transparent"
            opacity: 0.5
        }
        ReactionSprite {
            id: tileReaction
            visible: !!mt.reaction
            call: mt.call
            name: mt.reaction ? mt.reaction.name : ""
            tone: mt.reaction ? mt.reaction.tone : 0
            key: mt.reaction ? mt.reaction.key : 0
            size: Stage.tileReactionSize(parent.width, parent.height, !!mt.call && mt.call.stageVisualRefresh)
            x: (parent.width - width) / 2; y: parent.height / 2
            opacity: 0
            onKeyChanged: if (tileReaction.key) fade.restart()
            SequentialAnimation {
                id: fade
                readonly property real ms: Stage.REACTION_LIFETIME_MS
                PropertyAction { target: tileReaction; property: "opacity"; value: 0 }
                PauseAnimation { duration: fade.ms * 0.1568 }
                NumberAnimation { target: tileReaction; property: "opacity"; to: 1; duration: fade.ms * (0.3137 - 0.1568); easing.type: Easing.BezierSpline; easing.bezierCurve: [0.25, 0.1, 0.25, 1, 1, 1] }
                PauseAnimation { duration: fade.ms * (0.8137 - 0.3137) }
                NumberAnimation { target: tileReaction; property: "opacity"; to: 0; duration: fade.ms * (1 - 0.8137); easing.type: Easing.BezierSpline; easing.bezierCurve: [0.25, 0.1, 0.25, 1, 1, 1] }
            }
        }
        // Teams' name tag (participant-info-nametag): 24 tall, 50% black,
        // radius 4, padding 6, 8 px in from the corner. The name is 12 px
        // white; a guest's person-question glyph follows 4 px on; the
        // mic-off glyph (16 px, filled) 8 px on, after 6 more for you.
        Rectangle {
            id: hcFill2
            anchors { left: parent.left; bottom: parent.bottom; leftMargin: mt.compact ? 4 : 8; bottomMargin: mt.compact ? 4 : 8 }
            height: 24; radius: 4
            width: tagRow.implicitWidth + 12
            // (High contrast: the name is plain text on the black tile.)
            color: mt.hc ? "transparent" : Qt.rgba(0, 0, 0, 0.5)
            Row {
                id: tagRow
                anchors { left: parent.left; leftMargin: 6; verticalCenter: parent.verticalCenter }
                readonly property bool pinned: !!mt.call && !mt.self && !!mt.call.pinnedIds && mt.call.pinnedIds.indexOf(mt.person.id) >= 0
                readonly property bool micOff: mt.self ? (!!mt.call && (mt.call.muted || !mt.call.hasAudio)) : !!mt.person.muted
                // Your network strength (Teams' local-nsi): three 2 px bars
                // at 4/8/12 in an 18 px glyph, unlit ones at 30 %, then 3 px.
                // Someone else's once their client says it's poor or bad,
                // and for 120 s after it's good again (Teams'
                // CallingParticipantNsi, from their clientMediaUfd state;
                // CallWindow.remoteStrength; TASK-0646).
                Item {
                    id: nsi
                    readonly property string remote: mt.self || !mt.call ? "" : mt.call.remoteStrength(mt.person)
                    visible: !!mt.call && (mt.self ? mt.call.nsiVisible : remote !== "")
                    width: 21; height: 18
                    anchors.verticalCenter: parent.verticalCenter
                    readonly property string strength: mt.self ? (mt.call ? mt.call.networkStrength : "Good") : remote
                    readonly property int lit: strength === "Bad" ? 1 : strength === "Poor" ? 2 : 3
                    Repeater {
                        model: 3
                        Rectangle {
                            required property int index
                            x: 4 + index * 4; y: 16 - height
                            width: 2; height: [4, 7, 10][index]; radius: 1
                            color: mt.th.hc("white", "#000000")
                            opacity: index < nsi.lit ? 1 : 0.3
                        }
                    }
                    HoverHandler {
                        onHoveredChanged: if (hovered) mt.call.showNetworkPopover(nsi, nsi.remote, mt.call.remoteFeedback(mt.person)); else mt.call.leaveNetworkPopover()
                    }
                    Accessible.role: Accessible.Graphic
                    Accessible.name: nsi.strength === "Bad" ? qsTr("Connection is weak") : nsi.strength === "Poor" ? qsTr("Connection is unstable") : qsTr("Connection is good")
                }
                Text {
                    visible: !mt.nameless
                    anchors.verticalCenter: parent.verticalCenter
                    height: 16; verticalAlignment: Text.AlignVCenter
                    textFormat: Text.PlainText
                    text: mt.shownName; color: mt.th.onFill(hcFill2, "white")
                    font.family: mt.th.font; font.pixelSize: 12
                }
                // Sign language mode (Teams' tile icons, 119108 Fa, filled
                // at 16 px): a signer's HandMultipleStack ("sign-language-
                // icon", Teams' own glyph, when they share their status or
                // you're their interpreter) or an interpreter's
                // PersonSupport ("equitable-presence-interpreter-icon"),
                // for people in the mode.
                readonly property string signIcon: !mt.call || !mt.call.signMode || mt.self ? ""
                    : mt.call.signerShown(mt.person) ? "hand-multiple-stack-20-filled"
                    : mt.person.sign_role === "signLanguageInterpreter" ? "person-support-20-filled" : ""
                Item { visible: !!tagRow.signIcon; width: 4; height: 1 }
                FluentIcon {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: !!tagRow.signIcon
                    name: tagRow.signIcon; size: 16; color: mt.th.onFill(hcFill2, "white")
                    Accessible.role: Accessible.Graphic
                    Accessible.name: mt.person.sign_role === "dhhSigner" ? qsTr("Signer participant") : qsTr("Sign language interpreter participant")
                }
                Item { visible: !!mt.person.guest; width: 4; height: 1 }
                FluentIcon {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: !!mt.person.guest
                    name: "person-unverified-16-filled"; size: 16; color: mt.th.onFill(hcFill2, "white")
                    Accessible.role: Accessible.Graphic
                    Accessible.name: qsTr("Unverified")
                }
                // Compact (no name): Teams' measured gaps are 8 after a
                // guest's glyph and 6 before your own mic.
                Item { visible: tagRow.micOff && (!mt.nameless || !!mt.person.guest || mt.self); width: mt.self ? (mt.nameless ? 6 : 14) : 8; height: 1 }
                FluentIcon {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: tagRow.micOff
                    name: "mic-off-20-filled"; size: 16; color: mt.th.onFill(hcFill2, "white")
                }
                // Pinned for you: Teams' 16 px pin, 6 on.
                Item { visible: tagRow.pinned; width: 6; height: 1 }
                FluentIcon {
                    anchors.verticalCenter: parent.verticalCenter
                    visible: tagRow.pinned
                    name: "pin-20"; size: 16; color: mt.th.onFill(hcFill2, "white")
                }
                // Teams' More options (measured on winpc 2026-11-24): while
                // the tile is hovered or its menu is open, a 20 x 24 button
                // 4 after the last glyph, the tag 6 on past it; someone
                // else's ··· is 16 px (2 in, 4 down), yours 20 (2 down);
                // white, brand while the menu is open.
                readonly property bool moreShown: mt.menuOffered && (tileHover.hovered || mt.menuOpen || (!!mt.call.tileHoverForTest && mt.call.tileHoverForTest === mt.menuKey))
                Item { visible: tagRow.moreShown; width: 4; height: 1 }
                Item {
                    id: moreButton
                    visible: tagRow.moreShown
                    width: 20; height: 24
                    anchors.verticalCenter: parent.verticalCenter
                    FluentIcon {
                        x: mt.self ? 0 : 2; y: mt.self ? 2 : 4
                        name: mt.self ? "more-horizontal-20" : "more-horizontal-16"; size: mt.self ? 20 : 16
                        color: mt.th.onFill(hcFill2, mt.menuOpen ? mt.th.brand : "white")
                    }
                    TapHandler { onTapped: mt.call.openTileMenu(moreButton, mt.person) }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    ToolTip.visible: moreHover.hovered && !mt.menuOpen
                    ToolTip.delay: 500
                    ToolTip.text: qsTr("More options")
                    HoverHandler { id: moreHover }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("More options")
                }
            }
        }
    }
    Accessible.role: Accessible.Grouping
    Accessible.name: mt.shownName
}
