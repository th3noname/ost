// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window
import QtQuick.Controls
import com.ost.desktop

// Teams' Audio settings pane (More ▸ Audio settings, "More audio
// settings" in Mic ▾; audio-settings-panel, measured in Teams on winpc,
// 2026-11-08): the 360-wide side pane, #F5F5F5, with Fluent accordion
// sections (32 px headers, a 16 px caret 4.67 in, 12 px titles 20.67 in):
// - Speaker: the output devices as radios (rows of their text + 10, the
//   20 px radio 2 px left of the column, names 26 in), then the speaker
//   button and the volume slider.
// - Microphone: the input devices, then the mic button and Teams' 17-bar
//   level meter.
// - Advanced settings: Noise suppression (and, with music mode, its
//   switch shows off), High fidelity music mode with "Recommended for
//   studio environment." and its two checkboxes.
// Advanced settings starts with Spatial audio (audio-settings-panel 311594:
// SpatialAudioContainer at SETTINGS_PANEL, shouldHideDescription with the
// info button; 358966): its label, the info button (Teams' AVF tooltip with
// Learn more) and the switch at the end; off and disabled where the
// speaker can't play it or in a 1:1 call (Teams' P2P), as in the Mic
// flyout (TASK-0231).
// Teams leaves out Spatial audio where the media stack can't render it
// (isSpatialAudioAvailable) and the Background noise only / Voice
// isolation choice where voice isolation isn't supported; Noise
// suppression then carries the info button. OST renders spatial audio and
// has its own voice isolation (TASK-0181), so it shows both, and the info
// sits on the choice's radios (NoiseSuppressionChoice).
// Each section's content sits 20.67 in, 305.33 wide.
Rectangle {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    property bool muted: false
    signal toggleMute()
    signal closed()
    color: root.th.pane

    property var devices: ({ inputs: [], outputs: [] })
    property string mic: ""
    property string speaker: ""
    property int volume: 50
    /// The speaker volume was set (kept as the speakerVolume setting by
    /// the call window).
    signal volumeKept(int volume)
    /// The speaker's mute was pressed: the call window mutes it, or puts
    /// back the volume it had (one volume to come back to for every
    /// control), and sets volume to what the speaker has now.
    signal speakerMuteToggled()
    property int level: 0
    property bool noiseSuppression: true
    /// Joined with Room audio (voice isolation is then unavailable).
    property bool roomAudio: false
    property bool musicMode: false
    property bool musicInFlyout: false
    property bool musicEcho: true
    property var expanded: ({ speaker: true, microphone: true, advanced: true })
    /// A 1:1 call (Teams' P2P call type): Spatial audio shows off and
    /// disabled there.
    property bool oneToOne: false
    property bool spatialCapable: false
    property bool spatialOn: false
    readonly property bool spatialUsable: spatialCapable && !oneToOne

    function reload() {
        devices = JSON.parse(Backends.call.audioDevices())
        mic = Backends.settings.setting("micDevice") || ""
        speaker = Backends.settings.setting("speakerDevice") || ""
        volume = Backends.call.speakerVolume()
        noiseSuppression = Backends.settings.setting("noiseSuppression") !== "off"
        musicMode = Backends.settings.setting("musicMode") === "on"
        musicInFlyout = Backends.settings.setting("musicModeInFlyout") === "on"
        musicEcho = Backends.settings.setting("musicModeEcho") !== "off"
        spatialCapable = Backends.call.spatialAudioCapable()
        spatialOn = Backends.settings.setting("spatialAudio") === "true"
    }
    // Teams' setSpatialAudio: the device setting Settings ▸ Devices and the
    // Mic flyout keep; mid-meeting the call switches at once
    // (calling::spatial).
    function setSpatial(on) {
        if (!spatialUsable) return
        spatialOn = on
        Backends.settings.setSetting("spatialAudio", on ? "true" : "false")
    }
    function spatialRowForTest() {
        const p = spatialSwitchRow.mapToItem(col, 0, 0)
        const n = noiseRow.mapToItem(col, 0, 0)
        return { shown: spatialSwitchRow.visible, usable: spatialUsable, on: spatialSwitchRow.checked, capable: spatialCapable, oneToOne: oneToOne,
                 setting: Backends.settings.setting("spatialAudio"), y: p.y, h: spatialSwitchRow.height, noiseY: n.y, info: spatialSwitchRow.info.length > 0 }
    }
    onVisibleChanged: if (visible) { reload(); flick.contentY = 0 }
    function scrollToEndForTest() { flick.contentY = Math.max(0, flick.contentHeight - flick.height) }
    Timer { running: root.visible; interval: 100; repeat: true; onTriggered: root.level = root.muted ? 0 : Backends.call.micLevel() }

    // Teams: turning music mode on turns noise suppression off, and
    // turning it off brings back what noise suppression was.
    function setMusic(on) {
        if (on === musicMode) return
        if (on) { Backends.settings.setSetting("noiseSuppressionBeforeMusic", noiseSuppression ? "on" : "off"); setNoise(false) }
        musicMode = on
        Backends.call.setMusicMode(on, musicEcho)
        if (!on) setNoise(Backends.settings.setting("noiseSuppressionBeforeMusic") !== "off")
    }
    function setNoise(on) {
        noiseSuppression = on
        Backends.call.setNoiseSuppression(on)
    }

    Item {
        id: header
        y: 3; width: parent.width; height: 58
        Text {
            x: 20.67; y: 16.67; height: 22
            verticalAlignment: Text.AlignVCenter
            text: qsTr("Audio settings")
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
            ToolTip.text: qsTr("Close audio pane")
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Close audio pane")
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.th.tableBorder; color: root.th.divider }
    }

    Flickable {
        id: flick
        anchors { top: header.bottom; topMargin: 10; left: parent.left; right: parent.right; bottom: parent.bottom }
        contentHeight: col.implicitHeight + 20
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        Column {
            id: col
            width: 326

            Banner {
                visible: (root.devices.outputs || []).length === 0
                text: qsTr("Couldn't find a speaker. Connect one, or make sure the driver for an existing device is properly installed.")
            }
            Banner {
                visible: (root.devices.inputs || []).length === 0
                text: qsTr("No microphone was found, plug one in or enjoy just listening in.")
            }

            SectionHeader { key: "speaker"; title: qsTr("Speaker") }
            Column {
                visible: root.expanded.speaker
                x: 20.67; width: 305.33
                Repeater {
                    // Each speaker; with none chosen, the system's default is.
                    model: root.devices.outputs || []
                    DeviceRow {
                        required property var modelData
                        name: modelData
                        chosen: (root.speaker || root.devices.defaultOutput || "") === modelData
                        onPicked: { root.speaker = modelData; Backends.settings.setSetting("speakerDevice", modelData) }
                    }
                }
                // Volume: the speaker button 6 px left of the column, then
                // the slider (track from 27 to the column's end).
                Item {
                    width: 305.33; height: 31.33
                    Rectangle {
                        id: hcFill2
                        x: -6; width: 32; height: 31.33; radius: 4
                        color: spkHover.hovered ? root.th.menuHover : "transparent"
                        FluentIcon { x: 6; anchors.verticalCenter: parent.verticalCenter; name: "flyout-speaker-20"; size: 20; color: root.th.onFill(hcFill2, root.th.textStrong) }
                        HoverHandler { id: spkHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.speakerMuteToggled() }
                        Accessible.role: Accessible.Button
                        Accessible.name: root.volume > 0 ? qsTr("Mute speaker") : qsTr("Unmute speaker")
                    }
                    Item {
                        id: slider
                        x: 19; width: 286.33; height: 24; y: 3.67
                        readonly property real trackX: 8
                        readonly property real trackW: width - 16
                        Rectangle { x: slider.trackX; y: 11; width: slider.trackW; height: 2; radius: 8; color: root.th.textSecondary }
                        Rectangle { x: slider.trackX; y: 11; width: slider.trackW * root.volume / 100; height: 2; radius: 8; color: root.th.brand }
                        Rectangle {
                            x: slider.trackX + slider.trackW * root.volume / 100 - 8; y: 4
                            width: 16; height: 16; radius: 8
                            color: root.th.brand
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            function setFrom(mx) {
                                root.volume = Math.round(Math.max(0, Math.min(1, (mx - slider.trackX) / slider.trackW)) * 100)
                                Backends.call.setSpeakerVolume(root.volume)
                            }
                            onPressed: m => setFrom(m.x)
                            onPositionChanged: m => { if (pressed) setFrom(m.x) }
                            // Kept once the drag ends (Teams remembers the volume).
                            onReleased: root.volumeKept(root.volume)
                        }
                        Accessible.role: Accessible.Slider
                        Accessible.name: qsTr("Speaker Volume control")
                    }
                }
                Item { width: 1; height: 16 }
            }

            SectionHeader { key: "microphone"; title: qsTr("Microphone") }
            Column {
                visible: root.expanded.microphone
                x: 20.67; width: 305.33
                Repeater {
                    model: root.devices.inputs || []
                    DeviceRow {
                        required property var modelData
                        name: modelData
                        chosen: (root.mic || root.devices.defaultInput || "") === modelData
                        onPicked: { root.mic = modelData; Backends.settings.setSetting("micDevice", modelData) }
                    }
                }
                // The mic button (mute) and Teams' 17-bar meter across the
                // column.
                Item {
                    width: 305.33; height: 31.33
                    Rectangle {
                        id: hcFill3
                        width: 32; height: 31.33; radius: 4
                        color: micHover.hovered ? root.th.menuHover : "transparent"
                        FluentIcon { x: 8; anchors.verticalCenter: parent.verticalCenter; name: root.muted ? "flyout-mic-off-16" : "flyout-mic-16"; size: 16; color: root.th.onFill(hcFill3, root.th.textStrong) }
                        HoverHandler { id: micHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.toggleMute() }
                        Accessible.role: Accessible.Button
                        Accessible.name: root.muted ? qsTr("Unmute") : qsTr("Mute")
                    }
                    Repeater {
                        model: 17
                        Rectangle {
                            required property int index
                            x: 35 + index * (305.33 - 41) / 16; anchors.verticalCenter: parent.verticalCenter
                            width: 6; height: 16; radius: 3
                            color: (index + 1) / 17 <= root.level / 100 ? root.th.brand : root.th.stroke
                        }
                    }
                }
                Item { width: 1; height: 16 }
            }

            SectionHeader { key: "advanced"; title: qsTr("Advanced settings") }
            Column {
                visible: root.expanded.advanced
                x: 20.67; width: 305.33
                // Noise suppression: its label with the info button, the
                // switch at the end (36 px row).
                // With voice isolation supported (OST's own isolator),
                // Teams moves its info to Background noise only: the
                // switch row has none, and the choice follows it.
                SwitchRow {
                    id: spatialSwitchRow
                    label: qsTr("Spatial audio")
                    info: qsTr("Enable this to experience audio to come from where the person speaking is positioned on your screen. Works well with Together mode, gallery and speaker view. Not available on wireless headphones yet. <0>Learn more</0>").replace("<0>", "<a href=\"https://support.microsoft.com/en-us/office/spatial-audio-in-teams-meetings-547b5f81-1825-4ee1-a1cf-f02e12db4fdb\">").replace("</0>", "</a>")
                    // Teams' avfTooltipInfoText: 12/16 NeutralForeground2.
                    infoColor: root.th.textStrong
                    checked: root.spatialUsable && root.spatialOn
                    usable: root.spatialUsable
                    onToggled: root.setSpatial(!root.spatialOn)
                }
                SwitchRow {
                    id: noiseRow
                    label: qsTr("Noise suppression")
                    checked: root.noiseSuppression
                    onToggled: root.setNoise(!root.noiseSuppression)
                }
                NoiseSuppressionChoice {
                    width: 305.33
                    noiseOn: root.noiseSuppression
                    roomAudio: root.roomAudio
                    showInfo: true
                    infoButton: Component { InfoButton {} }
                }
                SwitchRow {
                    label: qsTr("High fidelity music mode")
                    info: qsTr("Recommended for when you play music in meetings. If enabled, this enhances the experience for the participants when they listen to shared music. <0>Learn more</0>").replace("<0>", "<a href=\"https://go.microsoft.com/fwlink/?linkid=2168036\">").replace("</0>", "</a>")
                    checked: root.musicMode
                    height: 30
                    onToggled: root.setMusic(!root.musicMode)
                }
                Text {
                    width: 305.33; height: 16
                    text: qsTr("Recommended for studio environment.")
                    font.family: root.th.font; font.pixelSize: 12
                    lineHeight: 16; lineHeightMode: Text.FixedHeight
                    color: root.th.textStrong
                }
                CheckRow {
                    label: qsTr("Display in the microphone dropdown menu")
                    checked: root.musicInFlyout
                    enabled: root.musicMode
                    onToggled: { root.musicInFlyout = !root.musicInFlyout; Backends.settings.setSetting("musicModeInFlyout", root.musicInFlyout ? "on" : "off") }
                }
                CheckRow {
                    label: qsTr("Enable echo cancellation")
                    checked: root.musicEcho
                    enabled: root.musicMode
                    onToggled: { root.musicEcho = !root.musicEcho; Backends.call.setMusicMode(root.musicMode, root.musicEcho) }
                }
            }
        }
    }

    // A Fluent accordion header: 32 tall, the caret (down when open) 4.67
    // in and the 12 px title 20.67 in.
    component SectionHeader: Item {
        id: sh
        property string key
        property string title
        readonly property bool open: !!root.expanded[key]
        width: 326; height: 32
        FluentIcon {
            x: 4.67; y: 8; name: "accordion-caret"; size: 16; color: root.th.text
            rotation: sh.open ? 0 : -90
        }
        Text {
            x: 20.67; anchors.verticalCenter: parent.verticalCenter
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

    // One device: Teams' radio (20 px, brand when chosen, #616161 not) and
    // its name wrapping 26 in, 5 px down; rows are the text plus 10.
    component DeviceRow: Item {
        id: dr
        property string name
        property bool chosen: false
        signal picked()
        width: 305.33; height: Math.max(24.33, label.contentHeight) + 10
        FluentIcon { x: -2; y: 6; name: dr.chosen ? "radio-on-20" : "radio-off-20"; size: 20; color: dr.chosen ? root.th.brand : root.th.textSecondary }
        Text {
            id: label
            x: 26; y: 5; width: 271.33
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: dr.name
            font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
            color: dr.chosen ? root.th.text : root.th.textSecondary
        }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: dr.picked() }
        Accessible.role: Accessible.RadioButton
        Accessible.name: dr.name
        Accessible.checked: dr.chosen
    }

    // A label (with Fluent's 24 px info button after it) and a Fluent
    // switch: its 40 x 20 indicator ends at the column's edge; on, brand
    // with a white thumb; off, a #616161 outline and thumb; disabled, a
    // #E0E0E0 outline and #BDBDBD thumb (the label stays, as Teams').
    component SwitchRow: Item {
        id: sr
        property string label
        property string info: ""
        property bool checked: false
        property bool usable: true
        property color infoColor: root.th.text
        signal toggled()
        width: 305.33; height: 36
        Row {
            y: 9
            Text {
                id: srLabel
                height: 18.67
                verticalAlignment: Text.AlignVCenter
                textFormat: Text.PlainText
                text: sr.label
                font.family: root.th.font; font.pixelSize: 14
                color: root.th.text
            }
            InfoButton { y: -2.67; visible: sr.info.length > 0; info: sr.info; textColor: sr.infoColor }
        }
        Rectangle {
            x: 265.33; y: 8; width: 40; height: 20; radius: 10
            color: sr.checked ? (swHover.hovered ? root.th.brandHover : root.th.checkedFill) : "transparent"
            border.color: sr.checked ? "transparent" : sr.usable ? root.th.textSecondary : root.th.divider
            border.width: 0.67
            Rectangle {
                width: 14.4; height: 14.4; radius: 7.2
                anchors.verticalCenter: parent.verticalCenter
                x: (sr.checked ? 20.67 : 0.67) + 9 - 7.2
                color: sr.checked ? root.th.hc("white", "#1AEBFF") : sr.usable ? root.th.textSecondary : root.th.disabled
            }
            HoverHandler { id: swHover; enabled: sr.usable; cursorShape: Qt.PointingHandCursor }
            TapHandler { enabled: sr.usable; onTapped: sr.toggled() }
        }
        Accessible.role: Accessible.CheckBox
        Accessible.name: sr.label
        Accessible.checked: sr.checked
        Accessible.onToggleAction: if (sr.usable) sr.toggled()
    }

    // Fluent's checkbox row (32 tall, starting 7 left of the column): the
    // 16 px box 8 in with a 12 px check, the 12 px label after it. Disabled
    // (music mode off): #E0E0E0 box, #BDBDBD check and text.
    component CheckRow: Item {
        id: cr
        property string label
        property bool checked: false
        signal toggled()
        width: 305.33; height: 32
        Rectangle {
            id: hcFill4
            x: 1; y: 8; width: 16; height: 16; radius: 2
            color: cr.checked && cr.enabled ? root.th.checkedFill : "transparent"
            border.width: cr.checked && cr.enabled ? 0 : 0.67
            border.color: cr.enabled ? root.th.textSecondary : root.th.divider
            FluentIcon {
                visible: cr.checked
                anchors.centerIn: parent; name: "checkmark-12"; size: 12
                color: root.th.onFill(hcFill4, cr.enabled ? "white" : root.th.disabled)
            }
        }
        Text {
            x: 29; anchors.verticalCenter: parent.verticalCenter
            textFormat: Text.PlainText
            text: cr.label
            font.family: root.th.font; font.pixelSize: 12
            color: !cr.enabled ? root.th.disabled : cr.checked ? root.th.text : root.th.textStrong
        }
        HoverHandler { cursorShape: cr.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor }
        TapHandler { enabled: cr.enabled; onTapped: cr.toggled() }
        Accessible.role: Accessible.CheckBox
        Accessible.name: cr.label
        Accessible.checked: cr.checked
    }

    // Fluent's InfoButton: a 24 px button with the 16 px info glyph; its
    // popover (264 wide, padding 12, 12/16 text) opens above it.
    component InfoButton: Rectangle {
        id: ib
        property string info
        property color textColor: root.th.text
        width: 24; height: 24; radius: 4
        color: "transparent"
        // Regular at rest; filled and brand on hover and while open.
        FluentIcon { anchors.centerIn: parent; name: ibHover.hovered || pop.visible ? "info-16" : "info-16-regular"; size: 16; color: ibHover.hovered || pop.visible ? root.th.brand : root.th.textStrong }
        HoverHandler { id: ibHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: pop.visible ? pop.close() : pop.open() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Information")
        Popup {
            id: pop
            parent: Overlay.overlay
            width: 264; padding: 12
            closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
            background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
            onAboutToShow: {
                const p = ib.mapToItem(Overlay.overlay, 0, 0)
                const paneLeft = root.mapToItem(Overlay.overlay, 0, 0).x
                // Above the button, start-aligned; where that would leave
                // the pane, Teams sets it at the pane's left edge.
                x = p.x + width > paneLeft + root.width ? paneLeft + 0.67 : p.x
                y = p.y - implicitHeight - 6.24
            }
            contentItem: Text {
                text: "<style>a { color: " + root.th.brandLink + "; text-decoration: none; }</style>" + ib.info
                textFormat: Text.RichText
                wrapMode: Text.Wrap
                font.family: root.th.font; font.pixelSize: 12
                lineHeight: 16; lineHeightMode: Text.FixedHeight
                color: ib.textColor
                onLinkActivated: link => Backends.core.openExternal(link)
                HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
            }
        }
    }

    // Fluent's MessageBar (info): shown when no speaker or microphone is
    // found.
    component Banner: Rectangle {
        property alias text: bannerText.text
        x: 20.67; width: 305.33; height: bannerText.implicitHeight + 16
        radius: 4
        color: root.th.pane
        border.color: root.th.stroke; border.width: 0.67
        Text {
            id: bannerText
            textFormat: Text.PlainText
            x: 12; y: 8; width: parent.width - 24
            wrapMode: Text.Wrap
            font.family: root.th.font; font.pixelSize: 12
            lineHeight: 16; lineHeightMode: Text.FixedHeight
            color: root.th.text
        }
    }
}
