// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick

import com.ost.desktop
// Teams' Device settings pane as the test call results show it (Show
// Device Settings; calling-right-side-panel "Device settings", measured on
// winpc 2026-11-16): a 58 tall header with "Device settings" (16/700),
// then "Audio Settings" (14/600): Speaker and Microphone (12 px labels
// over 308 x 30 dropdowns), Noise suppression with its switch and the
// Background noise only / Voice isolation choice; "Video Settings":
// Camera, Mirror my video, Adjust brightness and Soft focus (rows 52
// apart). Everything 22.7 in. Teams' Spatial audio row (between
// Microphone and Noise suppression) is left out: OST can't render
// spatial audio (as in Settings ▸ Devices).
Rectangle {
    id: pane
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// The window's video effects (Main's VideoEffectsState), typed (one
    /// context lookup for the whole file).
    readonly property VideoEffectsState effects: videoEffects
    color: pane.th.pane
    implicitHeight: 714
    Accessible.role: Accessible.Pane
    Accessible.name: qsTr("Device settings")

    property var audio: ({ inputs: [], outputs: [] })
    property var cameras: []
    property string camera: ""
    property bool noise: Backends.settings.setting("noiseSuppression") !== "off"
    function reload() {
        audio = JSON.parse(Backends.call.audioDevices())
        try { const v = JSON.parse(Backends.call.videoDevices()); cameras = v.devices || []; camera = v.current || "" } catch (e) { cameras = [] }
    }
    onVisibleChanged: if (visible) reload()

    component Label: Text {
        x: 22.7; height: 17.1
        font.family: pane.th.font; font.pixelSize: 12
        color: pane.th.textSecondary
    }
    component Heading: Text {
        x: 22.7; height: 20
        font.family: pane.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
        color: pane.th.text
        Accessible.role: Accessible.Heading
        Accessible.name: text
    }
    component SwitchLine: Item {
        id: sl
        property string label
        property bool on
        signal toggled(bool on)
        x: 22.7; width: 308.1; height: 36
        Text {
            anchors.verticalCenter: parent.verticalCenter
            textFormat: Text.PlainText
            text: sl.label
            font.family: pane.th.font; font.pixelSize: 14
            color: pane.th.text
        }
        SettingsParts.Toggle {
            anchors.right: parent.right; anchors.rightMargin: 8
            anchors.verticalCenter: parent.verticalCenter
            stateLabel: false
            on: sl.on; accessibleName: sl.label
            onToggled: v => sl.toggled(v)
        }
    }

    Text {
        x: 20.7; y: 20.7
        text: qsTr("Device settings")
        font.family: pane.th.font; font.pixelSize: 16; font.weight: Font.Bold
        color: pane.th.text
        Accessible.role: Accessible.Heading
        Accessible.name: text
    }

    Heading { y: 86; text: qsTr("Audio Settings") }
    Label { y: 122; text: qsTr("Speaker") }
    OutlineDropdown {
        x: 22.7; y: 144.1; width: 308.1; height: 30
        readonly property var values: ["default"].concat(pane.audio.outputs)
        options: values.map(v => ({ label: v === "default" ? (pane.audio.defaultOutput || qsTr("Default")) : v }))
        current: Math.max(0, values.indexOf(Backends.settings.setting("speakerDevice") || "default"))
        accessibleName: qsTr("Speaker")
        onPicked: i => Backends.settings.setSetting("speakerDevice", values[i])
    }
    Label { y: 190.1; text: qsTr("Microphone") }
    OutlineDropdown {
        x: 22.7; y: 212.3; width: 308.1; height: 30
        readonly property var values: ["default"].concat(pane.audio.inputs)
        options: values.map(v => ({ label: v === "default" ? (pane.audio.defaultInput || qsTr("Default")) : v }))
        current: Math.max(0, values.indexOf(Backends.settings.setting("micDevice") || "default"))
        accessibleName: qsTr("Microphone")
        onPicked: i => Backends.settings.setSetting("micDevice", values[i])
    }
    SwitchLine {
        y: 258.3; label: qsTr("Noise suppression"); on: pane.noise
        onToggled: v => { pane.noise = v; Backends.call.setNoiseSuppression(v) }
    }
    SettingsParts.RadioRow {
        x: 22.7; y: 294.3; width: 308.1
        readonly property var vi: Backends.call.voiceIsolationJson ? JSON.parse(Backends.call.voiceIsolationJson) : ({})
        label: qsTr("Background noise only"); checked: !(vi.profile === true && vi.mode === "Pns"); usable: pane.noise
        onPicked: { Backends.settings.setSetting("noiseSuppressionMode", "Auto"); Backends.core.applyVoiceIsolation() }
    }
    SettingsParts.RadioRow {
        x: 22.7; y: 326.3; width: 308.1
        readonly property var vi: Backends.call.voiceIsolationJson ? JSON.parse(Backends.call.voiceIsolationJson) : ({})
        label: qsTr("Voice isolation"); checked: vi.profile === true && vi.mode === "Pns"; usable: pane.noise && vi.profile === true
        onPicked: { Backends.settings.setSetting("noiseSuppressionMode", "Pns"); Backends.core.applyVoiceIsolation() }
    }

    Heading { y: 383.2; text: qsTr("Video Settings") }
    Label { y: 419.2; text: qsTr("Camera") }
    OutlineDropdown {
        x: 22.7; y: 441.3; width: 308.1; height: 30
        options: pane.cameras.map(c => ({ label: c.name }))
        current: Math.max(0, pane.cameras.findIndex(c => c.path === pane.camera))
        accessibleName: qsTr("Camera")
        onPicked: i => { const c = pane.cameras[i]; if (c) { pane.camera = c.path; Backends.call.setCameraDevice(c.path) } }
    }
    SwitchLine { y: 487.3; label: qsTr("Mirror my video"); on: pane.effects.mirror; onToggled: v => pane.effects.setMirror(v) }
    SwitchLine { y: 539.3; label: qsTr("Adjust brightness"); on: pane.effects.brightness; onToggled: v => pane.effects.setBrightness(v) }
    SwitchLine { y: 590.3; label: qsTr("Soft focus"); on: pane.effects.softFocus; onToggled: v => pane.effects.setSoftFocus(v) }
}
