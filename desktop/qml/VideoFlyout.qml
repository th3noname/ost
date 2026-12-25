// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window
import QtQuick.Controls
import com.ost.desktop

// Teams' Camera ▾ flyout (video-button-configure-popover, measured in a
// call on winpc, 2026-11-14): 359.3 wide, content 326 at 16.7 — your live
// preview (326 x 180, mirrored unless Mirror my video is off) while it's
// open; "Camera" (12 px) with the cameras as radios (34.3 px rows); a
// divider; "Backgrounds" (12 px) over a row of 77 x 48 tiles 6 apart
// (None, the blur tile, Teams' first two catalog backgrounds); a divider;
// Adjust brightness and Soft focus (14 px #424242 labels, Fluent switches,
// 36 px rows); a divider and "More video effects and settings". Picking a
// camera moves a running call's video to it at once.
// Avatars (module 686534, measured 2026-11-17; TASK-0140): with Teams'
// Avatars app the tabs "Effects and settings" | "Avatars" (14 px, 32 high)
// sit under the preview (shown while your video is off); the Avatars tab
// shows the retirement notice, the avatar quick picker ("Avatars" and
// "Backgrounds" 12 px over rows of 77 x 48 tiles 6 apart, 12 above and
// below), a divider, "More avatar settings" and "Turn on avatars" (brand,
// 320 x 32). With your avatar on as your video, the
// flyout is only a 326 x 180 #F0F0F0 box — "Turn off Avatars" (25 high,
// 14/600) over "This removes your avatars from view, and starts video
// preview. Your video preview is only visible to you." (12/600 #616161,
// 240 wide) — and "More avatar settings" (14 px, a 32 px row).
Popup {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// The call's camera is on (the preview is then the call's own video).
    property bool cameraOn: false
    signal moreVideoSettings()
    /// Style my room's "Decorate" tile: the pane on Style my room
    /// (TASK-0778).
    signal styleMyRoom()
    /// "More avatar settings": the pane on its Avatars tab.
    signal moreAvatarSettings()
    signal turnOnVideo()
    signal turnOffVideo()
    readonly property bool avatarsOffered: !!avatarHost.app.url
    /// Your avatar is your video (Teams' box instead of the tabs).
    readonly property bool avatarOn: avatarsOffered && cameraOn && videoEffects.avatarCamera && !!videoEffects.avatarId
    /// "effects" or "avatars".
    property string tab: "effects"
    /// Your video effects (read through this, qualified).
    readonly property var fx: videoEffects
    width: 359.3
    height: col.implicitHeight + 27.4
    padding: 0
    background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }

    property var cameras: []
    property string current: ""
    /// Why there's no camera when the desktop's privacy settings block it
    /// (and where to allow it), else "".
    property string blocked: ""
    property bool previewing: false
    onOpened: {
        const d = JSON.parse(Backends.call.videoDevices())
        // Teams opens on Avatars when your avatar is your video, or when
        // there's no camera to show.
        tab = avatarsOffered && ((videoEffects.avatarCamera && cameraOn) || (d.devices || []).length === 0) ? "avatars" : "effects"
        cameras = d.devices || []
        current = d.current || ""
        root.blocked = root.cameras.length ? "" : d.blocked || ""
        videoEffects.load()
        // Teams previews the camera in the flyout while video is off.
        previewing = !cameraOn && (cameras.length > 0 || videoEffects.avatarCamera) && Backends.call.setCameraPreview(true)
        if (tab === "avatars") enterAvatars()
    }
    onClosed: if (previewing) { previewing = false; Backends.call.setCameraPreview(false) }
    readonly property bool avatarsShown: opened && tab === "avatars" && avatarsOffered
    onAvatarsShownChanged: videoEffects.avatarViews += avatarsShown ? 1 : -1
    // Teams: the Avatars tab with your video off makes the avatar the
    // camera (the preview is then your avatar); the Effects tab with your
    // video off brings your camera back.
    function enterAvatars() {
        if (cameraOn || videoEffects.avatarCamera) return
        if (previewing) Backends.call.setCameraPreview(false)
        videoEffects.setAvatarCamera(true)
        previewing = Backends.call.setCameraPreview(true)
    }
    function enterEffects() {
        if (cameraOn || !videoEffects.avatarCamera) return
        if (previewing) Backends.call.setCameraPreview(false)
        videoEffects.setAvatarCamera(false)
        previewing = cameras.length > 0 && Backends.call.setCameraPreview(true)
    }
    onTabChanged: if (opened) { if (tab === "avatars") enterAvatars(); else enterEffects() }

    Column {
        id: col
        x: 16.7; y: 16.7; width: 326
        // Your avatar is your video: Teams' box with Turn off Avatars.
        Rectangle {
            visible: root.avatarOn
            width: 326; height: visible ? 180 : 0; topLeftRadius: 4; topRightRadius: 4
            color: root.th.pick("#F0F0F0", "#1F1F1F", "#000000")
            Rectangle {
                id: offButton
                anchors.horizontalCenter: parent.horizontalCenter; y: 42.5
                width: offText.implicitWidth + 24; height: 25; radius: 4
                color: offHover.hovered ? root.th.rowHover : parent.color; border.color: root.th.stroke
                Text { id: offText; anchors.centerIn: parent; text: qsTr("Turn off Avatars"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(offButton, root.th.text) }
                HoverHandler { id: offHover; cursorShape: Qt.PointingHandCursor }
                // Teams: your video off, then your camera back.
                TapHandler { onTapped: { root.turnOffVideo(); videoEffects.setAvatarCamera(false); root.close() } }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Turn off Avatars")
            }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter; y: 77.5
                width: 240; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
                lineHeight: 20; lineHeightMode: Text.FixedHeight
                text: qsTr("This removes your avatars from view, and starts video preview. \u2060Your video preview is only visible to you.")
                font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold
                color: root.th.textSecondary
            }
        }
        Item {
            visible: root.avatarOn
            width: 326; height: visible ? 40 : 0
            Text {
                y: 8; height: 32; verticalAlignment: Text.AlignVCenter
                text: qsTr("More avatar settings")
                font.family: root.th.font; font.pixelSize: 14
                color: masHover.hovered ? root.th.text : root.th.textStrong
                HoverHandler { id: masHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { root.close(); root.moreAvatarSettings() } }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("More avatar settings")
            }
        }
        Rectangle {
            visible: !root.avatarOn
            width: 326; height: visible ? 180 : 0; radius: 4
            color: root.th.pane
            clip: true
            VideoFrame {
                id: preview
                anchors.fill: parent
                visible: hasFrame
                source: root.opened && (root.cameraOn || root.previewing) ? "self" : ""
                radius: 4
                transform: Scale { origin.x: preview.width / 2; xScale: videoEffects.mirror ? -1 : 1 }
            }
            Text {
                visible: !preview.visible
                anchors.centerIn: parent
                // (Blocked by the desktop's privacy settings: said as such,
                // not as no camera.)
                width: Math.min(implicitWidth, parent.width - 32)
                horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
                text: root.tab === "avatars" ? (videoEffects.avatarId ? "" : qsTr("Select an avatar")) : root.cameras.length === 0 ? (root.blocked || qsTr("No camera is connected")) : qsTr("Starting camera...")
                textFormat: Text.PlainText
                font.family: root.th.font; font.pixelSize: 14
                color: root.th.textSecondary
            }
        }
        // Teams' tabs (32 high) when it has avatars.
        Row {
            visible: root.avatarsOffered && !root.avatarOn
            x: -8; height: visible ? 42 : 0
            Repeater {
                model: [{ k: "effects", t: qsTr("Effects and settings") }, { k: "avatars", t: qsTr("Avatars") }]
                Item {
                    id: ftb
                    required property var modelData
                    readonly property bool chosen: root.tab === modelData.k
                    width: ftbText.implicitWidth + 12; height: 42
                    Text {
                        id: ftbText
                        x: 6; y: 6; height: 20; verticalAlignment: Text.AlignVCenter
                        textFormat: Text.PlainText
                        text: ftb.modelData.t
                        font.family: root.th.font; font.pixelSize: 14; font.weight: ftb.chosen ? Font.DemiBold : Font.Normal
                        color: ftb.chosen || ftbHover.hovered ? root.th.text : root.th.textStrong
                    }
                    Rectangle {
                        visible: ftb.chosen || ftbHover.hovered
                        x: 6; y: 28; width: ftbText.implicitWidth; height: 3; radius: 1.5
                        color: ftb.chosen ? root.th.brand : root.th.strokeHover
                    }
                    HoverHandler { id: ftbHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.tab = ftb.modelData.k }
                    Accessible.role: Accessible.PageTab
                    Accessible.name: ftb.modelData.t
                    Accessible.selected: ftb.chosen
                }
            }
        }
        // Avatars: the quick picker and Turn on avatars.
        Column {
            visible: root.avatarsShown && !root.avatarOn
            width: 326
            AvatarNotice { width: 326 + 32; x: -16; height: visible ? implicitHeight - 6 : 0 }
            AvatarPicker {
                visible: avatarHost.avatars.length > 0
                width: 326
                inFlyout: true
                showMore: false
                onCreateMore: { root.close(); window.openAvatarBuilder("AvatarStudioNewPersonaCreation") }
            }
            AvatarCreate {
                visible: avatarHost.listed && avatarHost.avatars.length === 0
                width: 326; height: visible ? implicitHeight : 0
                onCreate: { root.close(); window.openAvatarBuilder("AvatarStudioNewPersonaCreation") }
            }
            BusyIndicator { visible: !avatarHost.listed; running: visible; anchors.horizontalCenter: parent.horizontalCenter; height: visible ? 40 : 0 }
            Item { width: 326; height: 10 }
            Rectangle { width: 326; height: 1 / Screen.devicePixelRatio; color: root.th.divider }
            Item {
                width: 326; height: 32
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("More avatar settings")
                    font.family: root.th.font; font.pixelSize: 14
                    color: mas2Hover.hovered ? root.th.text : root.th.textStrong
                    HoverHandler { id: mas2Hover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { root.close(); root.moreAvatarSettings() } }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("More avatar settings")
                }
            }
            Item { width: 326; height: 8 }
            Rectangle {
                id: turnOn
                x: 3; width: 320; height: 32; radius: 4
                color: onHover.hovered ? root.th.brandHover : root.th.brandFill
                opacity: videoEffects.avatarId ? 1 : 0.5
                Text { anchors.centerIn: parent; text: qsTr("Turn on avatars"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(turnOn, "white") }
                HoverHandler { id: onHover; cursorShape: Qt.PointingHandCursor }
                // Teams: the avatar becomes the camera, your video goes on
                // with it, and the flyout closes.
                TapHandler {
                    onTapped: {
                        if (root.previewing) { root.previewing = false; Backends.call.setCameraPreview(false) }
                        videoEffects.setAvatarCamera(true)
                        videoEffects.saveAvatar()
                        if (!root.cameraOn && videoEffects.avatarId) root.turnOnVideo()
                        root.close()
                    }
                }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Turn on avatars")
            }
        }
        Column {
            id: effectsPart
            visible: !root.avatarOn && !root.avatarsShown
            width: 326
        Item { width: 326; height: 10 }
        Text {
            width: 326; height: 16; verticalAlignment: Text.AlignVCenter
            text: qsTr("Camera")
            font.family: root.th.font; font.pixelSize: 12
            color: root.th.text
        }
        Repeater {
            model: root.cameras
            Item {
                id: row
                required property var modelData
                readonly property bool chosen: root.current === modelData.path
                width: 326; height: 34.3
                FluentIcon { x: 4; anchors.verticalCenter: parent.verticalCenter; name: row.chosen ? "radio-on-20" : "radio-off-20"; size: 20; color: row.chosen ? root.th.brand : root.th.textSecondary }
                Text {
                    x: 26; anchors.verticalCenter: parent.verticalCenter; width: 300
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: row.modelData.name
                    font.family: root.th.font; font.pixelSize: 14
                    color: row.chosen ? root.th.text : root.th.textSecondary
                }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                TapHandler {
                    onTapped: {
                        if (row.chosen) return
                        root.current = row.modelData.path
                        Backends.call.setCameraDevice(row.modelData.path)
                        // The flyout's preview follows the new camera.
                        if (root.previewing) { Backends.call.setCameraPreview(false); Backends.call.setCameraPreview(true) }
                    }
                }
                Accessible.role: Accessible.RadioButton
                Accessible.name: row.modelData.name
                Accessible.checked: row.chosen
            }
        }
        // The Backgrounds part with its divider: Teams leaves it out under
        // No filters unless the organization has images (TASK-0721).
        Column {
            visible: root.fx.backgroundsPart
            width: 326
            Item { width: 326; height: 10 }
            Rectangle { width: 326; height: 1 / Screen.devicePixelRatio; color: root.th.divider }
            Item { width: 326; height: 10 }
            Text {
                width: 326; height: 16; verticalAlignment: Text.AlignVCenter
                text: qsTr("Backgrounds")
                font.family: root.th.font; font.pixelSize: 12
                color: root.th.text
            }
            Item { width: 326; height: 10 }
            Row {
                spacing: 6
                height: 50
                EffectTile {
                    visible: root.fx.showNone
                    width: 77; height: 48
                    kind: "none"; label: qsTr("None"); accessibleName: qsTr("No background effect")
                    selected: root.fx.applied === "none"
                    onPicked: root.fx.setBackground("none")
                }
                EffectTile {
                    visible: root.fx.showOps
                    width: 77; height: 48
                    kind: "blur"; label: root.fx.blurLabel
                    blurKind: root.fx.blurKind
                    selected: root.fx.applied === "blur"
                    onPicked: root.fx.setBackground("blur")
                    onBlurPicked: kind => root.fx.setBlur(kind)
                }
                // Teams' Style my room entry, after Blur (TASK-0778); the
                // row keeps its four places until Teams' own quick picker
                // with the tile is measured.
                EffectTile {
                    objectName: "styleMyRoomTile"
                    visible: root.fx.showStyleMyRoom
                    width: 77; height: 48
                    kind: "decorate"; label: qsTr("Decorate", "calling:kap897t9e")
                    onPicked: { root.close(); root.styleMyRoom() }
                }
                Repeater {
                    model: root.fx.quickImages(root.fx.showStyleMyRoom ? 1 : 2)
                    EffectTile {
                        required property var modelData
                        width: 77; height: 48
                        thumb: modelData.thumb; animated: modelData.animated
                        label: modelData.name; accessibleName: qsTr("%1 background effect").arg(modelData.name)
                        selected: root.fx.applied === modelData.id
                        onPicked: root.fx.setBackground(modelData.id)
                    }
                }
            }
        }
        Item { width: 326; height: 10 }
        Rectangle { width: 326; height: 1 / Screen.devicePixelRatio; color: root.th.divider }
        Item { width: 326; height: 10.6 }
        FlyoutSwitch {
            label: qsTr("Adjust brightness")
            checked: videoEffects.brightness
            onToggled: videoEffects.setBrightness(!checked)
        }
        FlyoutSwitch {
            label: qsTr("Soft focus")
            checked: videoEffects.softFocus
            onToggled: videoEffects.setSoftFocus(!checked)
        }
        Item { width: 326; height: 10 }
        Rectangle { width: 326; height: 1 / Screen.devicePixelRatio; color: root.th.divider }
        Item { width: 326; height: 8.7 }
        Item {
            width: 326; height: 32
            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: qsTr("More video effects and settings")
                font.family: root.th.font; font.pixelSize: 14
                color: mvHover.hovered ? root.th.text : root.th.textStrong
            }
            HoverHandler { id: mvHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { root.close(); root.moreVideoSettings() } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("More video effects and settings")
        }
        }
    }

    // A 14 px #424242 label and a Fluent switch (40 x 20 indicator at the
    // row's end): on, brand with a white thumb; off, a #616161 outline.
    component FlyoutSwitch: Item {
        id: fs
        property string label
        property bool checked: false
        signal toggled()
        width: 326; height: 36
        Text {
            y: 8.7; height: 18.7; verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
            text: fs.label
            font.family: root.th.font; font.pixelSize: 14
            color: root.th.textStrong
        }
        Rectangle {
            x: 286; y: 8; width: 40; height: 20; radius: 10
            color: fs.checked ? (swHover.hovered ? root.th.brandHover : root.th.checkedFill) : "transparent"
            border.color: fs.checked ? "transparent" : root.th.textSecondary
            border.width: 0.67
            Rectangle {
                width: 14.4; height: 14.4; radius: 7.2
                anchors.verticalCenter: parent.verticalCenter
                x: (fs.checked ? 20.67 : 0.67) + 9 - 7.2
                color: fs.checked ? root.th.hc("white", "#1AEBFF") : root.th.textSecondary
            }
            HoverHandler { id: swHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: fs.toggled() }
        }
        Accessible.role: Accessible.CheckBox
        Accessible.name: fs.label
        Accessible.checked: fs.checked
        Accessible.onToggleAction: fs.toggled()
    }
}
