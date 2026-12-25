// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Dialogs
import com.ost.desktop

// Teams' Video effects and settings pane (calling-right-side-panel,
// measured in a call on winpc, 2026-11-14): 360 wide, #F5F5F5. A 58 px
// header ("Video effects and settings", 16/700, 20.7 in; Close 32 x 30),
// then in a call the tabs Video effects | Settings (44 high, 8.7 in, 14 px,
// the chosen one 600 with a brand underline). Before joining Teams titles
// it "Video effects" and has no tabs.
// - Video effects: the "Backgrounds" accordion (32 px, 12 px title) over a
//   grid of 88 x 50 tiles, three to a 109.1 x 58 cell row from 16.7 in:
//   None, the blur tile (its menu picks Standard or Portrait blur), Add
//   new, 14 of Teams' catalog, then "Show all". Show all opens Teams'
//   Backgrounds view: a back button (32 x 25, "Back to all video effects")
//   and "Backgrounds" (14 px), then None, blur, Add new, your uploads and
//   the whole catalog. Add new takes a .png, .jpeg, .jpg or .bmp picture;
//   Teams' info bar over the grid (#EBEBEB, a #D1D1D1 edge, 37.3 high)
//   says "Background added.", "Background removed." or why it couldn't.
// - Settings: accordions Camera (the cameras as radios), Appearance
//   (Adjust brightness, Soft focus) and Advanced settings (Denoising,
//   Mirror my video), each row a 14 px #424242 label with Teams' info button and a
//   Fluent switch at the row's end.
// With the camera off in a call Teams adds a footer: "Others won't see
// your video while you preview." (12 px, an info glyph before it), Preview
// (white, 339.3 x 32) — which shows your preview (325.3 x 183) above the
// footer and becomes "Stop preview" — and "Apply and turn on video"
// (brand). The Filters accordion holds Teams' Custom Filters app's Frames
// and Styles (the app runs in VideoFilterHost.qml); Teams' Snapchat and
// Maybelline categories are third-party apps and aren't offered.
// "Green screen settings" opens Settings ▸ Devices at Green Screen.
// Avatars (TASK-0140): with Teams' Avatars app the tabs are Video effects
// | Avatars | Settings (AvatarPanel); "More avatar settings" opens the pane
// on Avatars. Before joining, Teams' "More avatar settings" opens the
// "Avatars" pane (avatarsOnly): that tab's content without Preview and
// Apply.
Rectangle {
    id: root
    /// Your video effects and the theme, read through these (qualified).
    readonly property var fx: videoEffects
    readonly property Theme th: theme
    /// In a call (tabs and the footer) or before joining.
    property bool inCall: true
    property bool cameraOn: false
    signal closed()
    /// Apply and turn on video.
    signal turnOnVideo()
    /// Apply avatars with none, or preview an avatar while your video is on.
    signal turnOffVideo()
    /// Teams' pre-join "Avatars" pane.
    property bool avatarsOnly: false
    readonly property bool avatarsOffered: !!avatarHost.app.url
    /// Teams' "Green screen settings": Settings ▸ Devices at Green Screen.
    signal greenScreenSettings()
    color: root.th.pane

    property string tab: "effects"
    /// In a call without video effects (Teams' pane when the policy offers
    /// no backgrounds, the organization no images and no effects app runs:
    /// "Video settings") there's no Video effects tab, and the pane shows
    /// Settings (TASK-0721).
    readonly property bool effectsTab: !inCall || fx.effectsOn
    readonly property string shownTab: tab === "effects" && !effectsTab ? "settings" : tab
    /// Teams' Show all view (the Backgrounds list with your uploads).
    property bool showAll: false
    /// Style my room's view, opened by the Decorate tile (TASK-0778);
    /// shown while the tile is offered.
    property bool styleMyRoomOpen: false
    readonly property bool styleMyRoomShown: styleMyRoomOpen && fx.showStyleMyRoom
    /// The info bar's text ("" hides it).
    property string notice: ""
    property bool previewing: false
    /// Decorate started the preview (Generate with your camera off): it
    /// ends it again when Decorate goes (back, saved, another tab, the pane
    /// closed). A preview you had on already isn't Decorate's.
    property bool decoratePreview: false
    onPreviewingChanged: if (!previewing) decoratePreview = false
    property var cameras: []
    property string currentCamera: ""
    property var expanded: ({ backgrounds: true, filters: true, camera: true, appearance: true, advanced: true })
    /// The Filters category shown (Teams' chips: Frames, Styles).
    property string filterCategory: "Frames"

    function reload() {
        const d = JSON.parse(callBackend.videoDevices())
        cameras = d.devices || []
        currentCamera = d.current || ""
        videoEffects.load()
    }
    function setPreview(on) {
        if (on === previewing) return
        previewing = on && callBackend.setCameraPreview(true)
        if (!on) callBackend.setCameraPreview(false)
    }
    onVisibleChanged: {
        if (visible) { reload(); flick.contentY = 0 }
        else { setPreview(false); showAll = false; styleMyRoomOpen = false; notice = "" }
    }
    // Turning the camera on ends the private preview (the call's video
    // shows the effects now).
    onCameraOnChanged: if (cameraOn) setPreview(false)
    Component.onDestruction: if (previewing) callBackend.setCameraPreview(false)

    /// (Not under Decorate: its own Apply and turn on video, with the
    /// picture, is the one there.)
    readonly property bool footer: inCall && !cameraOn && !avatarPanel.visible && !smrView.visible

    Item {
        id: header
        y: 3; width: parent.width; height: 58
        Text {
            x: 20.67; y: 17.67; height: 22
            verticalAlignment: Text.AlignVCenter
            text: root.avatarsOnly ? qsTr("Avatars") : !root.inCall ? qsTr("Video effects") : root.fx.effectsOn ? qsTr("Video effects and settings")
                : root.avatarsOffered ? qsTr("Video settings and avatar") : qsTr("Video settings")
            font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold
            color: root.th.text
            Accessible.role: Accessible.Heading
            Accessible.name: text
        }
        Rectangle {
            id: hcFill1
            x: parent.width - 52; y: 13.67; width: 32; height: 30; radius: 4
            color: closeHover.hovered ? root.th.menuHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "dismiss-16"; size: 16; color: root.th.onFill(hcFill1, root.th.textStrong) }
            HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.closed() }
            ToolTip.visible: closeHover.hovered
            ToolTip.delay: 250
            ToolTip.text: qsTr("Close video effects and settings pane")
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Close video effects and settings pane")
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.th.tableBorder; color: root.th.divider }
    }

    // Fluent's TabList: 44 px tabs, 10 px padding, the chosen one's text
    // 600 over a 3 px brand bar the text's width.
    Row {
        id: tabs
        visible: root.inCall && !root.avatarsOnly
        x: 8.67; y: header.y + header.height + 2
        height: visible ? 44 : 0
        Repeater {
            model: (root.effectsTab ? [{ k: "effects", t: qsTr("Video effects") }] : []).concat(root.avatarsOffered ? [{ k: "avatars", t: qsTr("Avatars") }] : []).concat([{ k: "settings", t: qsTr("Settings") }])
            Item {
                id: tb
                required property var modelData
                readonly property bool chosen: root.shownTab === modelData.k
                width: tabText.implicitWidth + 20; height: 44
                Text {
                    id: tabText
                    x: 10; anchors.verticalCenter: parent.verticalCenter
                    textFormat: Text.PlainText
                    text: tb.modelData.t
                    font.family: root.th.font; font.pixelSize: 14; font.weight: tb.chosen ? Font.DemiBold : Font.Normal
                    color: tb.chosen || tbHover.hovered ? root.th.text : root.th.textStrong
                }
                Rectangle {
                    visible: tb.chosen || tbHover.hovered
                    x: 10; y: 44 - 3 - 4; width: tabText.implicitWidth; height: 3; radius: 1.5
                    color: tb.chosen ? root.th.brand : root.th.strokeHover
                }
                HoverHandler { id: tbHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.tab = tb.modelData.k }
                Accessible.role: Accessible.PageTab
                Accessible.name: tb.modelData.t
                Accessible.selected: tb.chosen
            }
        }
    }

    function avatarPanelForTest() { return avatarPanel }
    function refreshFrames() { if (avatarPanel.visible) avatarPanel.refreshFrame() }
    AvatarPanel {
        id: avatarPanel
        visible: root.visible && (root.avatarsOnly || (root.inCall && root.shownTab === "avatars"))
        anchors { top: tabs.visible ? tabs.bottom : header.bottom; left: parent.left; right: parent.right; bottom: parent.bottom }
        inCall: root.inCall
        cameraOn: root.cameraOn
        onTurnOnVideo: root.turnOnVideo()
        onTurnOffVideo: root.turnOffVideo()
    }
    Flickable {
        id: flick
        visible: !avatarPanel.visible
        anchors { top: tabs.visible ? tabs.bottom : header.bottom; topMargin: 10; left: parent.left; right: parent.right; bottom: foot.top }
        contentHeight: (smrView.visible ? smrView.implicitHeight : root.shownTab === "effects" || !root.inCall ? effectsCol.implicitHeight : settingsCol.implicitHeight) + 10
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        // Style my room, in place of the effects.
        StyleMyRoomView {
            id: smrView
            objectName: "styleMyRoomView"
            visible: root.styleMyRoomShown && (root.shownTab === "effects" || !root.inCall)
            x: 2
            th: root.th
            inCall: root.inCall
            onBack: { root.styleMyRoomOpen = false; flick.contentY = 0 }
            // Generate needs your camera's picture: with your camera off,
            // the pane's own preview (it shows in the view too).
            onWantCamera: if (!root.cameraOn && !root.previewing) { root.setPreview(true); root.decoratePreview = root.previewing }
            // Every way out of Decorate (back, saved, another tab, the pane
            // closed) hides it: the preview it started stops with it, so the
            // camera isn't left running while it reads off.
            onVisibleChanged: if (!visible && root.decoratePreview) root.setPreview(false)
            // A meeting's Start: your meeting video off first (CallWindow
            // turns the camera off); it stays off when the view closes.
            onVideoOff: root.turnOffVideo()
            // Apply and save: the background is listed and chosen; the view
            // goes back to the backgrounds, where it is the first of yours.
            onSaved: id => root.fx.takeGenerated(id)
            // In a meeting, Apply and turn on video, once the background is
            // shown: the pane's preview stops and your camera goes on.
            onTurnOnVideo: { root.setPreview(false); root.turnOnVideo() }
            // A save given up (the view closed while it ran): listed among
            // yours, not chosen.
            onListed: root.fx.uploads = JSON.parse(Backends.call.videoUploads())
        }
        // Video effects.
        Column {
            id: effectsCol
            visible: !root.styleMyRoomShown && (root.shownTab === "effects" || !root.inCall)
            x: 2; width: 341.3
            // Show all: back to the main view.
            Item {
                visible: root.showAll
                width: 341.3; height: visible ? 31 : 0
                Rectangle {
                    id: hcFill2
                    x: 3; width: 32; height: 25; radius: 4
                    color: backHover.hovered ? root.th.menuHover : "transparent"
                    FluentIcon { anchors.centerIn: parent; name: "arrow-left-20"; size: 20; color: root.th.onFill(hcFill2, root.th.textStrong) }
                    HoverHandler { id: backHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { root.showAll = false; flick.contentY = 0 } }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Back to all video effects")
                }
                Text {
                    x: 35; y: 2.5; height: 20; verticalAlignment: Text.AlignVCenter
                    text: qsTr("Backgrounds")
                    font.family: root.th.font; font.pixelSize: 14
                    color: root.th.text
                }
            }
            SectionHeader { visible: !root.showAll; key: "backgrounds"; title: qsTr("Backgrounds") }
            // Teams' managed-background banner (TASK-0641): the org sets
            // Blur, or the policy limits you to its images.
            Item {
                visible: root.fx.bannerText.length > 0 && (root.expanded.backgrounds || root.showAll)
                width: 341.3; height: visible ? policyBar.height + 8 : 0
                Rectangle {
                    id: policyBar
                    x: 18.7; y: 0; width: 319.3; height: Math.max(37.3, policyText.implicitHeight + 17.3); radius: 4
                    color: root.th.pick("#EBEBEB", "#2E2E2E", "#000000")
                    border.color: root.th.stroke; border.width: 0.67
                    FluentIcon { x: 12; y: 8.67; name: "info-20-filled"; size: 20; color: root.th.textSecondary }
                    Text {
                        id: policyText
                        x: 40; width: parent.width - 52; anchors.verticalCenter: parent.verticalCenter
                        wrapMode: Text.Wrap
                        textFormat: Text.PlainText
                        text: root.fx.bannerText
                        font.family: root.th.font; font.pixelSize: 14
                        color: root.th.text
                    }
                    Accessible.role: Accessible.StaticText
                    Accessible.name: root.fx.bannerText
                }
            }
            // Teams' info bar (Fluent MessageBar).
            Item {
                visible: root.notice.length > 0 && (root.expanded.backgrounds || root.showAll)
                width: 341.3; height: visible ? bar.height + 0.7 : 0
                Rectangle {
                    id: bar
                    x: 18.7; y: 0; width: 319.3; height: Math.max(37.3, noticeText.implicitHeight + 17.3); radius: 4
                    color: root.th.pick("#EBEBEB", "#2E2E2E", "#000000")
                    border.color: root.th.stroke; border.width: 0.67
                    FluentIcon { x: 12; y: 8.67; name: "info-20-filled"; size: 20; color: root.th.textSecondary }
                    Text {
                        id: noticeText
                        x: 40; width: parent.width - 76; anchors.verticalCenter: parent.verticalCenter
                        wrapMode: Text.Wrap
                        textFormat: Text.PlainText
                        text: root.notice
                        font.family: root.th.font; font.pixelSize: 14
                        color: root.th.text
                    }
                    Rectangle {
                        id: hcFill3
                        x: parent.width - 30; y: 8.67
                        width: 20; height: 20; radius: 4
                        color: nxHover.hovered ? root.th.menuHover : "transparent"
                        FluentIcon { anchors.centerIn: parent; name: "dismiss-16"; size: 16; color: root.th.onFill(hcFill3, root.th.textStrong) }
                        HoverHandler { id: nxHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.notice = "" }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Dismiss")
                    }
                    Accessible.role: Accessible.AlertMessage
                    Accessible.name: root.notice
                }
            }
            Grid {
                visible: root.expanded.backgrounds || root.showAll
                x: 14.7; columns: 3
                bottomPadding: 20
                Cell {
                    visible: root.fx.showNone
                    EffectTile {
                        x: 4; y: 4
                        kind: "none"; label: qsTr("None"); accessibleName: qsTr("No background effect")
                        selected: root.fx.applied === "none"
                        onPicked: videoEffects.setBackground("none")
                    }
                }
                Cell {
                    visible: root.fx.showOps
                    EffectTile {
                        x: 4; y: 4
                        kind: "blur"; label: videoEffects.blurLabel
                        blurKind: videoEffects.blurKind
                        selected: root.fx.applied === "blur"
                        onPicked: videoEffects.setBackground("blur")
                        onBlurPicked: kind => videoEffects.setBlur(kind)
                    }
                }
                // Teams' Style my room entry, after Blur (TASK-0778).
                Cell {
                    visible: root.fx.showStyleMyRoom
                    EffectTile {
                        objectName: "styleMyRoomTile"
                        x: 4; y: 4
                        kind: "decorate"; label: qsTr("Decorate", "calling:kap897t9e")
                        onPicked: root.styleMyRoomOpen = true
                    }
                }
                Cell {
                    visible: root.fx.showAdd
                    EffectTile {
                        x: 4; y: 4
                        kind: "add"; label: qsTr("Add new")
                        accessibleName: qsTr("Add new background. Image requirements: Minimal size: 360 × 360 pixels; Maximal size: 2048 × 2048 pixels; File type: jpeg, jpg, png, bmp; Aspect ratio: Less than 4.")
                        onPicked: chooser.open()
                    }
                }
                // Your organization's backgrounds, before Microsoft's (Teams'
                // order for the policy; TASK-0641).
                Repeater {
                    model: root.fx.tenantShown
                    Cell {
                        id: orgCell
                        required property var modelData
                        EffectTile {
                            x: 4; y: 4
                            thumb: orgCell.modelData.thumb
                            label: orgCell.modelData.name; accessibleName: qsTr("%1 background effect").arg(orgCell.modelData.name)
                            selected: root.fx.applied === orgCell.modelData.id
                            onPicked: root.fx.setBackground(orgCell.modelData.id)
                        }
                    }
                }
                // The backgrounds Style my room made, newest first (in the
                // grid and in Show all: Teams shows the one you saved first
                // among yours), named by their theme; Remove as for uploads.
                Repeater {
                    model: root.fx.showUploads ? root.fx.generated : []
                    Cell {
                        id: genCell
                        required property var modelData
                        EffectTile {
                            objectName: "generatedTile_" + genCell.modelData.id
                            x: 4; y: 4
                            thumb: genCell.modelData.thumb
                            label: root.fx.generatedName(genCell.modelData)
                            accessibleName: qsTr("%1 background effect").arg(root.fx.generatedName(genCell.modelData))
                            removable: true
                            selected: root.fx.applied === genCell.modelData.id
                            onPicked: root.fx.setBackground(genCell.modelData.id)
                            onRemoveRequested: root.notice = root.fx.removeUpload(genCell.modelData.id)
                        }
                    }
                }
                // Your uploads (Show all only), as Teams names them.
                Repeater {
                    model: root.showAll && root.fx.showUploads ? root.fx.added : []
                    Cell {
                        id: uploadCell
                        required property var modelData
                        EffectTile {
                            x: 4; y: 4
                            thumb: uploadCell.modelData.thumb
                            label: uploadCell.modelData.id; accessibleName: qsTr("%1 background effect").arg(uploadCell.modelData.id)
                            removable: true
                            selected: root.fx.applied === uploadCell.modelData.id
                            onPicked: videoEffects.setBackground(uploadCell.modelData.id)
                            onRemoveRequested: root.notice = videoEffects.removeUpload(uploadCell.modelData.id)
                        }
                    }
                }
                Repeater {
                    model: !root.fx.showCatalog ? [] : root.showAll ? root.fx.catalog : root.fx.catalog.slice(0, 14)
                    Cell {
                        id: bgCell
                        required property var modelData
                        EffectTile {
                            x: 4; y: 4
                            thumb: bgCell.modelData.thumb; animated: bgCell.modelData.animated
                            label: bgCell.modelData.name; accessibleName: qsTr("%1 background effect").arg(bgCell.modelData.name)
                            selected: root.fx.applied === bgCell.modelData.id
                            onPicked: videoEffects.setBackground(bgCell.modelData.id)
                        }
                    }
                }
                Cell {
                    visible: !root.showAll && root.fx.showCatalog && root.fx.catalog.length > 14
                    EffectTile {
                        x: 4; y: 4
                        kind: "showall"; label: qsTr("Show all"); accessibleName: qsTr("Show all background effects")
                        onPicked: { root.showAll = true; flick.contentY = 0 }
                    }
                }
            }
            // "Green screen settings" (14/500, brand) and Teams' info
            // button, 8 above the grid's bottom padding ends.
            Item {
                visible: !root.showAll && root.expanded.backgrounds && root.fx.greenScreenShown
                width: 341.3; height: visible ? 28 : 0
                Row {
                    x: 18.7; y: -8
                    Text {
                        height: 24; verticalAlignment: Text.AlignVCenter
                        text: qsTr("Green screen settings")
                        font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Medium
                        font.underline: gsHover.hovered
                        color: root.th.brand
                        HoverHandler { id: gsHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.greenScreenSettings() }
                        Accessible.role: Accessible.Link
                        Accessible.name: text
                    }
                    InfoButton { info: qsTr("Turn on Green screen for a better look when you're using a virtual background.") }
                }
            }
            // Teams' Filters (its Custom Filters app): None, the category
            // chips (24 px pills, 12 px/500, brand when chosen, #E6E6E6
            // not; 20 in, 13 below) and the category's filters in the
            // same 88 x 50 grid.
            SectionHeader { visible: !root.showAll && (videoEffects.filters.filters || []).length > 0; key: "filters"; title: qsTr("Filters") }
            Column {
                visible: !root.showAll && root.expanded.filters && (videoEffects.filters.filters || []).length > 0
                width: 341.3
                Item {
                    width: 341.3; height: 54
                    EffectTile {
                        x: 18.7; y: 4
                        kind: "none"; label: qsTr("None"); accessibleName: qsTr("No video effect selected")
                        selected: videoEffects.filter === ""
                        onPicked: videoEffects.setFilter("")
                    }
                }
                Row {
                    x: 18.7; spacing: 5
                    bottomPadding: 13; topPadding: 12
                    Repeater {
                        model: ["Frames", "Styles"]
                        Rectangle {
                            id: chip
                            required property string modelData
                            readonly property bool chosen: root.filterCategory === modelData
                            width: chipText.implicitWidth + 14; height: 24; radius: 12
                            color: chosen ? root.th.brandForeground1 : chipHover.hovered ? root.th.hover : root.th.effectTile
                            Text {
                                id: chipText
                                anchors.centerIn: parent
                                text: chip.modelData === "Frames" ? qsTr("Frames") : qsTr("Styles")
                                font.family: root.th.font; font.pixelSize: 12; font.weight: Font.Medium
                                color: root.th.onFill(chip, chip.chosen ? root.th.pick("#FAFAFA", "#FFFFFF", "#FFFFFF") : root.th.textStrong)
                            }
                            HoverHandler { id: chipHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: root.filterCategory = chip.modelData }
                            Accessible.role: Accessible.RadioButton
                            Accessible.name: chip.modelData === "Frames" ? qsTr("Frames") : qsTr("Styles")
                            Accessible.checked: chip.chosen
                        }
                    }
                }
                Grid {
                    x: 14.7; columns: 3
                    bottomPadding: 20
                    Repeater {
                        model: (videoEffects.filters.filters || []).filter(f => f.category === root.filterCategory)
                        Cell {
                            id: filterCell
                            required property var modelData
                            EffectTile {
                                x: 4; y: 4
                                thumb: filterCell.modelData.thumb
                                label: filterCell.modelData.name; accessibleName: filterCell.modelData.name
                                selected: videoEffects.filter === filterCell.modelData.id
                                onPicked: videoEffects.setFilter(filterCell.modelData.id)
                            }
                        }
                    }
                }
            }
        }

        // Settings.
        Column {
            id: settingsCol
            visible: root.inCall && root.shownTab === "settings"
            x: 4; width: 337.3
            SectionHeader { key: "camera"; title: qsTr("Camera") }
            Column {
                visible: root.expanded.camera
                x: 16.7; width: 321.3
                Repeater {
                    model: root.cameras
                    Item {
                        id: cam
                        required property var modelData
                        readonly property bool chosen: root.currentCamera === modelData.path
                        width: 321.3; height: 34.3
                        FluentIcon { x: 4; anchors.verticalCenter: parent.verticalCenter; name: cam.chosen ? "radio-on-20" : "radio-off-20"; size: 20; color: cam.chosen ? root.th.brand : root.th.textSecondary }
                        Text {
                            x: 26; anchors.verticalCenter: parent.verticalCenter; width: 290
                            elide: Text.ElideRight
                            textFormat: Text.PlainText
                            text: cam.modelData.name
                            font.family: root.th.font; font.pixelSize: 14
                            color: cam.chosen ? root.th.text : root.th.textSecondary
                        }
                        HoverHandler { cursorShape: Qt.PointingHandCursor }
                        TapHandler {
                            onTapped: {
                                if (cam.chosen) return
                                root.currentCamera = cam.modelData.path
                                callBackend.setCameraDevice(cam.modelData.path)
                                if (root.previewing) { callBackend.setCameraPreview(false); callBackend.setCameraPreview(true) }
                            }
                        }
                        Accessible.role: Accessible.RadioButton
                        Accessible.name: cam.modelData.name
                        Accessible.checked: cam.chosen
                    }
                }
                Item { width: 1; height: 16 }
            }
            SectionHeader { key: "appearance"; title: qsTr("Appearance") }
            Column {
                visible: root.expanded.appearance
                x: 16.7; width: 321.3
                spacing: 8
                SettingSwitch {
                    label: qsTr("Adjust brightness")
                    info: qsTr("Enhance the quality of your video in low light conditions.")
                    checked: videoEffects.brightness
                    onToggled: videoEffects.setBrightness(!checked)
                }
                SettingSwitch {
                    label: qsTr("Soft focus")
                    info: qsTr("Smoothen your appearance for a polished look.")
                    checked: videoEffects.softFocus
                    onToggled: videoEffects.setSoftFocus(!checked)
                }
                Item { width: 1; height: 0 }
            }
            SectionHeader { key: "advanced"; title: qsTr("Advanced settings") }
            Column {
                visible: root.expanded.advanced
                x: 16.7; width: 321.3
                // Teams' advanced settings: Super resolution (not
                // offered), Denoising, then Mirror my video.
                SettingSwitch {
                    label: qsTr("Denoising")
                    info: qsTr("Enhance the quality of your video by reducing visual noise. This setting only works when your device has resources availlable.")
                    checked: videoEffects.denoising
                    onToggled: videoEffects.setDenoising(!checked)
                }
                SettingSwitch {
                    label: qsTr("Mirror my video")
                    info: qsTr("Changing this setting will only change the view for you. This setting doesn’t currently work in Together mode.")
                    checked: videoEffects.mirror
                    onToggled: videoEffects.setMirror(!checked)
                }
            }
        }
    }

    // The footer while your camera is off in a call.
    Column {
        id: foot
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; bottomMargin: root.footer ? 25 : 0 }
        height: root.footer ? implicitHeight : 0
        visible: root.footer
        Item {
            visible: root.previewing
            x: 10.7; width: 325.3; height: visible ? 196 : 0
            Rectangle {
                width: 325.3; height: 183; radius: 4
                color: root.th.stage
                clip: true
                VideoFrame {
                    id: preview
                    anchors.fill: parent
                    visible: hasFrame
                    source: root.previewing ? "self" : ""
                    radius: 4
                    transform: Scale { origin.x: preview.width / 2; xScale: videoEffects.mirror ? -1 : 1 }
                }
            }
        }
        Item {
            x: 10.7; width: 339.3; height: 26
            FluentIcon { y: 0; name: "info-16-regular"; size: 16; color: root.th.text }
            Text {
                x: 24; y: 0; height: 16; verticalAlignment: Text.AlignVCenter
                text: root.previewing && videoEffects.mirror ? qsTr("Others will see this image reversed.") : qsTr("Others won't see your video while you preview.")
                font.family: root.th.font; font.pixelSize: 12
                color: root.th.text
            }
        }
        Rectangle {
            id: hcFill4
            x: 10.7; width: 339.3; height: 32; radius: 4
            color: root.previewing ? root.th.pane : pvHover.hovered ? root.th.menuHover : root.th.surface
            border.color: pvHover.hovered ? root.th.strokeHover : root.th.stroke; border.width: 0.67
            Text {
                anchors.centerIn: parent
                text: root.previewing ? qsTr("Stop preview") : qsTr("Preview")
                font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                color: root.th.onFill(hcFill4, root.th.text)
            }
            HoverHandler { id: pvHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.setPreview(!root.previewing) }
            Accessible.role: Accessible.Button
            Accessible.name: root.previewing ? qsTr("Stop preview") : qsTr("Preview")
        }
        Item { width: 1; height: 10 }
        Rectangle {
            id: hcFill5
            x: 10.7; width: 339.3; height: 32; radius: 4
            color: apHover.hovered ? root.th.brandHover : root.th.brandFill
            Text {
                anchors.centerIn: parent
                text: qsTr("Apply and turn on video")
                font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                color: root.th.onFill(hcFill5, root.th.textOnBrand)
            }
            HoverHandler { id: apHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { root.setPreview(false); root.turnOnVideo() } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Apply and turn on video")
        }
    }

    // Teams' Add new picker ("Open", its "Custom files" filter).
    FileDialog {
        id: chooser
        title: qsTr("Open")
        nameFilters: [qsTr("Custom files (*.png *.jpeg *.jpg *.bmp)")]
        onAccepted: videoEffects.addUpload(selectedFile, m => root.notice = m)
    }
    /// Test hook: Add new with `path`, as if picked; `done` gets the message.
    function addForTest(path, done) { videoEffects.addUpload("file://" + path, m => { root.notice = m; if (done) done(m) }) }

    component Cell: Item { width: 109.1; height: 58 }

    // A Fluent accordion header: 32 tall, the caret (down when open) at the
    // start and the 12 px title 16 in.
    component SectionHeader: Item {
        id: sh
        property string key
        property string title
        readonly property bool open: !!root.expanded[key]
        width: 337.3; height: 32
        FluentIcon {
            x: 0; y: 8; name: "accordion-caret"; size: 16; color: root.th.text
            rotation: sh.open ? 0 : -90
        }
        Text {
            x: 16; anchors.verticalCenter: parent.verticalCenter
            textFormat: Text.PlainText
            text: sh.title
            font.family: root.th.font; font.pixelSize: 12
            color: root.th.text
        }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        TapHandler {
            onTapped: {
                const e = Object.assign({}, root.expanded)
                e[sh.key] = !sh.open
                root.expanded = e
            }
        }
        Accessible.role: Accessible.Button
        Accessible.name: sh.title
        Accessible.checkable: true
        Accessible.checked: sh.open
    }

    // A 14 px #424242 label with Teams' info button after it and a Fluent
    // switch (40 x 20) at the row's end; rows 36 tall.
    component SettingSwitch: Item {
        id: ss
        property string label
        property string info: ""
        property bool checked: false
        signal toggled()
        width: 321.3; height: 36
        Row {
            y: 8.7
            Text {
                height: 18.67
                verticalAlignment: Text.AlignVCenter
                textFormat: Text.PlainText
                text: ss.label
                font.family: root.th.font; font.pixelSize: 14
                color: root.th.textStrong
            }
            InfoButton { y: -2.67; visible: ss.info.length > 0; info: ss.info }
        }
        Rectangle {
            x: ss.width - 40; y: 8; width: 40; height: 20; radius: 10
            color: ss.checked ? (swHover.hovered ? root.th.brandHover : root.th.checkedFill) : "transparent"
            border.color: ss.checked ? "transparent" : root.th.textSecondary
            border.width: 0.67
            Rectangle {
                width: 14.4; height: 14.4; radius: 7.2
                anchors.verticalCenter: parent.verticalCenter
                x: (ss.checked ? 20.67 : 0.67) + 9 - 7.2
                color: ss.checked ? root.th.hc("white", "#1AEBFF") : root.th.textSecondary
            }
            HoverHandler { id: swHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: ss.toggled() }
        }
        Accessible.role: Accessible.CheckBox
        Accessible.name: ss.label
        Accessible.checked: ss.checked
        Accessible.onToggleAction: ss.toggled()
    }

    // Fluent's InfoButton: 24 px with the 16 px info glyph; its popover
    // (241.3 wide here, padding 12, 12 px text) opens above it, inside the
    // pane.
    component InfoButton: Rectangle {
        id: ib
        property string info
        width: 24; height: 24; radius: 4
        color: "transparent"
        FluentIcon { anchors.centerIn: parent; name: ibHover.hovered || pop.visible ? "info-16" : "info-16-regular"; size: 16; color: ibHover.hovered || pop.visible ? root.th.brand : root.th.textStrong }
        HoverHandler { id: ibHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: pop.visible ? pop.close() : pop.open() }
        Accessible.role: Accessible.Button
        Accessible.name: "information"
        Popup {
            id: pop
            parent: Overlay.overlay
            width: 241.3; padding: 12
            closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
            background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
            onAboutToShow: {
                const p = ib.mapToItem(Overlay.overlay, 0, 0)
                const paneRight = root.mapToItem(Overlay.overlay, root.width, 0).x
                x = Math.min(p.x, paneRight - width - 0.67)
                y = p.y - implicitHeight - 6.24
            }
            contentItem: Text {
                textFormat: Text.PlainText
                text: ib.info
                wrapMode: Text.Wrap
                font.family: root.th.font; font.pixelSize: 12
                lineHeight: 16; lineHeightMode: Text.FixedHeight
                color: root.th.text
            }
        }
    }
}
