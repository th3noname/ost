// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// The body's Editor button: Outlook's "Microsoft Editor Settings" (Teams
// desktop on winpc, 2026-11-24, CSS px): 600 wide and the page's height,
// radius 8, padding 24.67; the title 20/600 and Cancel's ✕ (32 x 31.33) at
// 543.33; Enable auto correct, Capitalize 'I' (English only) and Enable
// auto capitalization (14 px at 24.67, 40 apart from 74, their switches at
// 509.33); "Proofing language" 14/600 #616161 at 194 over its dropdown
// (300 x 32, 232 down: your Editor languages); a box (520.67 wide at 26.67,
// 280, a 0.67 #D1D1D1 edge, radius 4) with "Corrections" (Spelling,
// Grammar: 36 px rows, the label at 75.33, the switch at 474.67) and the
// greyed premium "Refinements" (Clarity, Conciseness, Formality,
// Inclusiveness, Punctuation Conventions, Sensitive Geopolitical
// References, Vocabulary) with "Try Editor's advanced writing suggestions.
// Go premium"; Reset to default, OK and Cancel at the bottom (577.33).
// The switches are kept where Outlook keeps them (captured 2026-11-24):
// your mailbox's Outlook options Proofing (Spelling, Grammar), AutoCorrect
// (auto correct, Capitalize 'I', auto capitalization) and TextPrediction,
// read as the dialog opens and written by OK (event_form::
// set_editor_options); the dialog closes once they're saved. The proofing
// language shows your Editor languages (none: empty, as Outlook).
Popup {
    id: dlg
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// The event page (its calendarCall).
    property var form: null
    parent: Overlay.overlay
    modal: true; padding: 0
    x: (parent.width - width) / 2; y: 0
    width: 600; height: Math.min(632, parent ? parent.height : 632)
    background: FluentSurface { depth: 64; radius: 8; color: dlg.th.surface }
    property var st: ({ languages: [], supported: [], critiques: {}, autocorrect: [] })
    property var opts: ({})
    property bool saving: false
    readonly property string lang: st.languages && st.languages.length ? st.languages[0] : ""
    readonly property var defaults: ({ autocorrect: true, capitalizeI: true, autoCapitalize: true, spelling: true, grammar: true })
    onOpened: {
        saving = false
        Backends.settings.editorReadSettings()
        try { st = JSON.parse(Backends.settings.editorSettingsJson()) } catch (e) {}
        opts = Object.assign({}, defaults)
        if (form) form.calendarCall("editorOptions", {})
    }
    Connections { target: Backends.settings; function onEditorSettingsChanged() { try { dlg.st = JSON.parse(Backends.settings.editorSettingsJson()) } catch (e) {} } }
    function answer(op, r, error) {
        if (op === "setEditorOptions") { saving = false; if (!error) close(); return }
        if (error) return
        const o = {}
        for (const k of Object.keys(defaults)) o[k] = r[k] !== false
        opts = o
    }
    function set(k, v) { const o = Object.assign({}, opts); o[k] = v; opts = o }
    function nameOf(code) { const l = (st.supported || []).find(x => x.code === code); return l ? l.native : code }
    function accept() {
        if (!form || saving) return
        saving = true
        form.calendarCall("setEditorOptions", { options: opts })
    }

    Text { x: 24.67; y: 24.67; height: 31.33; verticalAlignment: Text.AlignVCenter; text: qsTr("Microsoft Editor Settings"); font.family: dlg.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: dlg.th.text; Accessible.role: Accessible.Heading }
    Rectangle {
        x: 543.33; y: 24.67; width: 32; height: 31.33; radius: 4; color: xHover.hovered ? dlg.th.rowHover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: dlg.th.textStrong }
        HoverHandler { id: xHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: dlg.close() }
        Accessible.role: Accessible.Button; Accessible.name: qsTr("Cancel")
    }
    Flickable {
        x: 0; y: 74; width: 600; height: dlg.height - 74 - 78
        clip: true; contentHeight: body.height + 12
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}
        Item {
            id: body
            width: 600; height: 676
            Repeater {
                model: [["autocorrect", qsTr("Enable auto correct")], ["capitalizeI", qsTr("Capitalize 'I' (English only)")], ["autoCapitalize", qsTr("Enable auto capitalization")]]
                Item {
                    id: srow
                    required property var modelData
                    required property int index
                    y: index * 40; width: 600; height: 20
                    Text { x: 24.67; height: 20; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: srow.modelData[1]; font.family: dlg.th.font; font.pixelSize: 14; color: dlg.th.text }
                    EdSwitch { x: 509.33; on: !!dlg.opts[srow.modelData[0]]; label: srow.modelData[1]; onToggled: dlg.set(srow.modelData[0], !dlg.opts[srow.modelData[0]]) }
                }
            }
            Text { x: 24.67; y: 120; height: 30; verticalAlignment: Text.AlignVCenter; text: qsTr("Proofing language"); font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: dlg.th.textSecondary }
            Rectangle {
                x: 24.67; y: 158; width: 300; height: 32; radius: 2
                color: dlg.th.surface; border.width: 0.67; border.color: dlg.th.pick("#8A8A8A", "#ADADAD", "#FFFFFF")
                Text { x: 8; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: dlg.lang ? dlg.nameOf(dlg.lang) : ""; font.family: dlg.th.font; font.pixelSize: 14; color: dlg.th.text }
                FluentIcon { x: 276; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 12; color: dlg.th.textSecondary }
                Accessible.role: Accessible.ComboBox
                Accessible.name: qsTr("Proofing language")
            }
            Rectangle {
                x: 26.67; y: 206; width: 520.67; height: 457.33; radius: 4
                color: "transparent"; border.width: 0.67; border.color: dlg.th.stroke
                Text { x: 24.67; y: 12.67; height: 30; verticalAlignment: Text.AlignVCenter; text: qsTr("Corrections"); font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: dlg.th.text }
                Repeater {
                    model: [["spelling", qsTr("Spelling"), true], ["grammar", qsTr("Grammar"), true],
                            ["", qsTr("Clarity"), false], ["", qsTr("Conciseness"), false], ["", qsTr("Formality"), false], ["", qsTr("Inclusiveness"), false],
                            ["", qsTr("Punctuation Conventions"), false], ["", qsTr("Sensitive Geopolitical References"), false], ["", qsTr("Vocabulary"), false]]
                    Item {
                        id: trow
                        required property var modelData
                        required property int index
                        readonly property bool live: modelData[2]
                        x: 14.67; y: 42.67 + index * 36 + (index >= 2 ? 30 : 0); width: 491.33; height: 36
                        FluentIcon { x: 10; y: 10; name: "chevron-right-16"; size: 12; color: dlg.th.textStrong }
                        Text { x: 34; height: 36; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: trow.modelData[1]; font.family: dlg.th.font; font.pixelSize: 14; color: trow.live ? dlg.th.text : dlg.th.disabled }
                        EdSwitch { x: 433.33; y: 8; on: trow.live && !!dlg.opts[trow.modelData[0]]; enabledState: trow.live; label: trow.modelData[1]; onToggled: if (trow.live) dlg.set(trow.modelData[0], !dlg.opts[trow.modelData[0]]) }
                        Accessible.role: Accessible.CheckBox
                        Accessible.name: trow.modelData[1]
                    }
                }
                Text { x: 24.67; y: 114.67; height: 30; verticalAlignment: Text.AlignVCenter; text: qsTr("Refinements"); font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: dlg.th.disabled }
                Rectangle {
                    x: 0.67; y: 396.67; width: 519.33; height: 48; color: dlg.th.pick("#F5F5F5", "#2E2E2E", "#000000")
                    Row {
                        x: 56; anchors.verticalCenter: parent.verticalCenter; spacing: 4
                        Text { text: qsTr("Try Editor's advanced writing suggestions."); font.family: dlg.th.font; font.pixelSize: 12; color: dlg.th.text }
                        Text { text: qsTr("Go premium"); font.family: dlg.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: dlg.th.brandLink }
                    }
                }
            }
        }
    }
    Rectangle {
        x: 24.67; y: dlg.height - 54.67; width: resetText.implicitWidth + 24; height: 31.33; radius: 4
        color: resetHover.hovered ? dlg.th.rowHover : dlg.th.surface; border.width: 0.67; border.color: dlg.th.stroke
        Text { id: resetText; anchors.centerIn: parent; text: qsTr("Reset to default"); font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: dlg.th.text }
        HoverHandler { id: resetHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: dlg.opts = Object.assign({}, dlg.defaults) }
        Accessible.role: Accessible.Button; Accessible.name: resetText.text
    }
    Rectangle {
        x: 375.33; y: dlg.height - 54.67; width: 96; height: 31.33; radius: 4
        color: okHover.hovered ? dlg.th.brandHover : dlg.th.brandFill
        Text { anchors.centerIn: parent; text: qsTr("OK"); font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: "white" }
        HoverHandler { id: okHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: dlg.accept() }
        Accessible.role: Accessible.Button; Accessible.name: qsTr("OK")
    }
    Rectangle {
        x: 479.33; y: dlg.height - 54.67; width: 96; height: 31.33; radius: 4
        color: canHover.hovered ? dlg.th.rowHover : dlg.th.surface; border.width: 0.67; border.color: dlg.th.stroke
        Text { anchors.centerIn: parent; text: qsTr("Cancel"); font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: dlg.th.text }
        HoverHandler { id: canHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: dlg.close() }
        Accessible.role: Accessible.Button; Accessible.name: qsTr("Cancel")
    }

    // Fluent's switch (40 x 20): brand with a white knob at the right on,
    // a #616161 edge and knob at the left off, greyed #E0E0E0.
    component EdSwitch: Rectangle {
        id: es
        property bool on: false
        property bool enabledState: true
        property string label
        signal toggled()
        width: 40; height: 20; radius: 10
        color: on ? dlg.th.checkedFill : "transparent"
        border.width: on ? 0 : 0.67
        border.color: enabledState ? dlg.th.textSecondary : dlg.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF")
        Rectangle { x: es.on ? 23 : 3; anchors.verticalCenter: parent.verticalCenter; width: 14; height: 14; radius: 7; color: !es.enabledState ? dlg.th.disabled : es.on ? "white" : dlg.th.textSecondary }
        TapHandler { enabled: es.enabledState; onTapped: es.toggled() }
        Accessible.role: Accessible.CheckBox
        Accessible.name: es.label
        Accessible.checked: es.on
    }
}
