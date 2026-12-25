// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// Teams' Style my room ("Decorate your background", TASK-0778), measured
// in Teams 26334.1708.5530.6563 on 2026-12-22 (testpc2, pre-join, a drawn
// room on a virtual camera). In pre-join the Decorate tile opens the
// generation view directly; in a meeting Teams first asks (its kc2fagh61
// sentence and Start), and so does OST. The view: Go back and the title,
// your video, "Choose a theme" with five radio chips, and "Generate
// backgrounds". That button takes one still of your camera and sends it
// (src/style_my_room.rs); nothing is taken, built or sent before it.
// Results: "Select to preview" with Clear, the pictures, "Generate more"
// and "Apply and save background". Apply and save (measured 2026-12-24):
// nothing is sent; the selected picture becomes one of your backgrounds
// on this device (src/style_my_room.rs save), the others are forgotten,
// and Teams goes back to the backgrounds with it chosen, so it shows in
// your preview at once (the pane's saved(id)). In a meeting the button is
// "Apply and turn on video" (measured 2026-12-24: Teams saves the picture
// the same way, chooses it and turns your video on, which Start turned
// off). OST turns your video on only once the chosen background is loaded
// and in use (video_effects::background_state), not while it loads; if it
// can't be loaded, your video stays off and the view says so, with the
// pictures kept to try again.
//
// OST's own, where Teams has nothing (deliberate differences): the line
// saying a still picture is sent to Microsoft, always shown directly above
// "Generate backgrounds" and next to "Generate more", read before either;
// and a clear error when the calls fail, answer no picture or time out
// (Teams 26334 went back to the chooser silently); and when saving fails,
// why (a full disk, or a folder OST can't write), with the pictures kept
// so you can try again. Strings are Teams' en-us calling ones (keys in the
// qsTr comments).
pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Layouts
import com.ost.desktop

Column {
    id: view
    required property Theme th
    /// In a meeting: Teams asks first (its confirmation and Start).
    property bool inCall: false
    /// "Go back": to the backgrounds.
    signal back()
    /// "Generate backgrounds" needs your camera's picture: the pane starts
    /// its preview when your camera is off.
    signal wantCamera()
    /// In a meeting, Start: your meeting video goes off, as Teams'
    /// confirmation says, before anything else (the pane turns your camera
    /// off; Generate then uses the pane's own preview). Leaving the view
    /// doesn't turn it back on (only Apply and turn on video does; whether
    /// Teams does on leaving isn't measured yet).
    signal videoOff()
    /// Apply and save: the picture is your background `id` now (the pane
    /// lists and chooses it).
    signal saved(string id)
    /// In a meeting, Apply and turn on video: the background is shown now,
    /// so your video goes on (the pane turns the camera on).
    signal turnOnVideo()
    /// A save whose view closed (or whose meeting ended) came back: the
    /// background is kept among yours, but neither chosen nor turned on.
    signal listed(string id)
    width: 341.3
    spacing: 0

    /// confirm (a meeting's first step), choose, generating, results.
    property string phase: inCall ? "confirm" : "choose"
    /// The chosen chip's key (src/style_my_room.rs THEMES). Not named
    /// theme: that would hide the window's theme from the icons inside.
    property string mood: "clean_up"
    /// The generated pictures: [{key (a frame), mood}], newest last.
    property var results: []
    /// The picture selected to preview ("" none).
    property string selected: ""
    /// OST's own error: "" none, limit, camera or service.
    property string error: ""
    property var info: ({})
    /// The request waiting for its answer ("" none): its tag, unique
    /// across views (the backend gives it).
    property string pending: ""
    /// This view's requests not answered yet, kept after the view closes so
    /// a late answer's pictures are forgotten (with styleMyRoomCancel).
    property var sent: []
    /// Apply and save's request waiting ("" none): its tag.
    property string saving: ""
    /// The picture that request saves.
    property string savingKey: ""
    /// Saves given up (the view closed or the meeting changed while they
    /// ran), by their tags: their late answers only list the background.
    property var givenUp: []
    /// In a meeting, the picture saved last ("" none) and the background
    /// it became: Apply again after a failed load uses it, not a copy.
    property string savedKey: ""
    property string savedId: ""
    /// In a meeting, the saved background ("" none) waited for until it's
    /// shown, before your video goes on.
    property string activating: ""
    /// Apply runs (its save, or in a meeting the background loading before
    /// your video goes on): every other control that could change what it
    /// applies (another picture, Generate, a theme, Start) waits. Clear and
    /// Back are the ways out; both give Apply up.
    readonly property bool applying: saving !== "" || activating !== ""
    /// The backgrounds folder a failed save names.
    property string saveFolder: ""
    readonly property int contentX: 3
    readonly property real contentW: width - 6.3
    readonly property bool atLimit: (info.generatedToday || 0) + (info.parallel || 2) > (info.generationLimit || 100)

    function themeName(k) {
        return k === "clean_up" ? qsTr("Clean up", "calling:kag92f7r9")
            : k === "fancy" ? qsTr("Fancy", "calling:k5e8w7fi1")
            : k === "greenhouse" ? qsTr("Greenhouse", "calling:k85md2b9h")
            : k === "celebration" ? qsTr("Celebration", "calling:kma6akw6")
            : qsTr("Surprise me", "calling:kbyqsqqox")
    }
    function refresh() { info = JSON.parse(Backends.call.styleMyRoomInfo()) }
    /// "Generate backgrounds" / "Generate more": the only way anything is
    /// taken or sent.
    function generate() {
        if (phase === "generating" || atLimit || applying) return
        error = ""
        wantCamera()
        phase = "generating"
        pending = Backends.call.styleMyRoomGenerate(mood)
        sent = sent.concat([pending])
    }
    /// The view closes or goes: its request waiting has its pictures
    /// forgotten when they come.
    function abandon() {
        if (pending !== "") Backends.call.styleMyRoomCancel(pending)
        pending = ""
    }
    /// Clear: the pictures go, and a running Apply is given up first (once
    /// Apply is through, saving and activating are empty already).
    function clearAll() {
        giveUp()
        Backends.call.styleMyRoomClear(JSON.stringify(results.map(r => r.key)))
        results = []
        selected = ""
        savedKey = ""
        savedId = ""
        phase = "choose"
    }
    /// Apply and save background: the selected picture, with the theme it
    /// was made with. Nothing is sent.
    function save() {
        if (saving !== "" || activating !== "" || selected === "") return
        const r = results.find(x => x.key === selected)
        if (!r) return
        error = ""
        // Saved already and its load failed: chosen again, not saved again.
        if (inCall && savedKey === selected && savedId !== "") { activate(savedId); return }
        savingKey = selected
        saving = Backends.call.styleMyRoomSave(selected, r.mood)
    }
    /// In a meeting: choose the saved background `id`, and turn your video
    /// on once it's shown (activeWait).
    function activate(id) {
        if (!visible) return
        error = ""
        saved(id)
        activating = id
        activeWait.forId = id
        activeWait.ticks = 0
        activeWait.restart()
    }
    /// Another picture, a theme: not while Apply runs.
    function pick(key) { if (!applying) selected = key }
    function chooseMood(k) { if (phase === "choose" && !applying) mood = k }
    /// Apply's label: in a meeting it turns your video on too.
    readonly property string applyText: inCall ? qsTr("Apply and turn on video", "calling:kdxdj0u9e")
        : qsTr("Apply and save background", "calling:k9todnuuq")
    /// How long a chosen background may take to be shown (10 s).
    property int activeWaitTicks: 100
    Timer {
        id: activeWait
        interval: 100; repeat: true
        property int ticks: 0
        /// The background this Apply chose ("" once given up).
        property string forId: ""
        onTriggered: {
            // The one gate before your video goes on: the view is shown,
            // and the background waited for is still this Apply's; if not,
            // Apply is given up (so the other controls work again).
            if (!view.visible || forId === "" || view.activating !== forId) { view.giveUp(); return }
            const state = Backends.call.videoBackgroundState(view.activating)
            if (state === "ready") {
                stop()
                view.activating = ""
                view.turnOnVideo()
                if (view.visible) { view.clearAll(); view.back() }
            } else if (state === "failed" || ++ticks >= view.activeWaitTicks) {
                // Your video stays off; the pictures stay to try again.
                stop()
                view.activating = ""
                view.error = "apply-load"
            }
        }
    }
    function errorText(e) {
        return e === "apply-load" ? qsTr("Couldn't load this background, so your video is still off. Please try again.")
            : e === "save-limit" ? qsTr("Max of %1 images has been saved.", "calling:k72i7yl13").arg(info.storageLimit || 200)
            : e === "save-disk" ? qsTr("Failed to save background: the disk is full. Free up some space, then try again.")
            : e === "save-folder" ? qsTr("Failed to save background: OST can't write to %1.").arg(saveFolder)
            : e.indexOf("save-") === 0 ? qsTr("Failed to save background. Please try again.", "calling:k7q9ek4e8")
            : e === "limit" ? qsTr("Max of %1 backgrounds per day has been reached.", "calling:k2z6gnqh0").arg(info.generationLimit || 100)
            : e === "camera" ? qsTr("There was a problem generating options. Let's try again.", "calling:kcjdyduva")
            : qsTr("There was a problem generating options. Try again in a few minutes.", "calling:kaqwe2s2w")
    }
    /// The view closes, or its meeting changes, while Apply runs: its save
    /// is given up (a late answer chooses nothing and turns nothing on) and
    /// a background loading isn't waited for; your video stays off.
    function giveUp() {
        if (saving !== "") givenUp = givenUp.concat([saving])
        saving = ""
        activeWait.stop()
        activeWait.forId = ""
        activating = ""
    }
    onVisibleChanged: if (visible) refresh(); else { giveUp(); abandon(); if (results.length) clearAll(); phase = inCall ? "confirm" : "choose"; error = "" }
    onInCallChanged: giveUp()
    Component.onDestruction: { abandon(); if (results.length) Backends.call.styleMyRoomClear(JSON.stringify(results.map(r => r.key))) }
    Connections {
        target: Backends.core
        function onEventsReply(id, json) {
            if (view.givenUp.indexOf(id) >= 0) {
                view.givenUp = view.givenUp.filter(t => t !== id)
                let g = {}
                try { g = JSON.parse(json) } catch (e) { g = {} }
                if (g.id) view.listed(g.id)
                return
            }
            if (id === view.saving) {
                view.saving = ""
                let s = {}
                try { s = JSON.parse(json) } catch (e) { s = { error: "failed" } }
                if (s.id && view.inCall) {
                    // Chosen; your video goes on once it's shown.
                    view.savedKey = view.savingKey
                    view.savedId = s.id
                    view.activate(s.id)
                } else if (s.id) {
                    // Chosen and shown; the other pictures are forgotten.
                    view.saved(s.id)
                    if (view.visible) { view.clearAll(); view.back() }
                } else {
                    // The pictures stay: try again, or another one.
                    view.saveFolder = s.folder || ""
                    view.error = "save-" + (s.error || "failed")
                }
                return
            }
            if (view.sent.indexOf(id) < 0) return
            view.sent = view.sent.filter(t => t !== id)
            let r = {}
            try { r = JSON.parse(json) } catch (e) { r = { error: "service" } }
            // An answer to this view's request after it closed (or after
            // another one): its pictures are forgotten, not shown.
            if (id !== view.pending) {
                if (r.frames && r.frames.length) Backends.call.styleMyRoomClear(JSON.stringify(r.frames))
                return
            }
            view.pending = ""
            view.refresh()
            if (r.frames && r.frames.length) {
                view.results = view.results.concat(r.frames.map(k => ({ key: k, mood: view.mood })))
                view.selected = r.frames[0]
                view.phase = "results"
            } else {
                view.error = r.error || "service"
                view.phase = view.results.length ? "results" : "choose"
            }
        }
    }

    component Button: Rectangle {
        id: btn
        required property Theme th
        property string label
        property bool primary: false
        property bool enabledButton: true
        /// An outline button's fill at rest.
        property color rest: "transparent"
        signal clicked()
        height: 32; radius: 4
        opacity: btn.enabledButton ? 1 : 0.4
        color: btn.primary ? (hov.hovered && btn.enabledButton ? btn.th.brandHover : btn.th.brandFill)
            : hov.hovered && btn.enabledButton ? btn.th.menuHover : btn.rest
        border.width: btn.primary ? 0 : 1
        border.color: btn.th.stroke
        Text {
            anchors.centerIn: parent
            text: btn.label
            textFormat: Text.PlainText
            font.family: btn.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
            color: btn.primary ? btn.th.onFill(btn, btn.th.textOnBrand) : btn.th.onFill(btn, btn.th.text)
        }
        HoverHandler { id: hov; cursorShape: btn.enabledButton ? Qt.PointingHandCursor : Qt.ArrowCursor }
        TapHandler { enabled: btn.enabledButton; onTapped: btn.clicked() }
        activeFocusOnTab: true
        Keys.onReturnPressed: if (btn.enabledButton) btn.clicked()
        Keys.onEnterPressed: if (btn.enabledButton) btn.clicked()
        Keys.onSpacePressed: if (btn.enabledButton) btn.clicked()
        Rectangle { visible: btn.activeFocus; anchors.fill: parent; anchors.margins: -2; radius: btn.radius + 2; color: "transparent"; border.width: 2; border.color: btn.th.text }
        Accessible.role: Accessible.Button
        Accessible.name: btn.label
        Accessible.onPressAction: if (btn.enabledButton) btn.clicked()
    }
    /// OST's own disclosure (see the top): read before the button after it.
    component Disclosure: Text {
        id: disc
        required property Theme th
        objectName: "styleMyRoomDisclosure"
        text: qsTr("To make your backgrounds, a still picture from your camera is sent to Microsoft.")
        wrapMode: Text.WordWrap
        textFormat: Text.PlainText
        font.family: disc.th.font; font.pixelSize: 12
        lineHeight: 16; lineHeightMode: Text.FixedHeight
        color: disc.th.textStrong
        Accessible.role: Accessible.StaticText
        Accessible.name: disc.text
    }

    // Go back and the title.
    Item {
        width: view.width; height: 32
        Rectangle {
            id: backFill
            objectName: "styleMyRoomBack"
            x: view.contentX; width: 32; height: 32; radius: 4
            color: backHover.hovered ? view.th.menuHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "arrow-left-20"; size: 20; color: view.th.onFill(backFill, view.th.textStrong) }
            HoverHandler { id: backHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: view.back() }
            activeFocusOnTab: true
            Keys.onReturnPressed: view.back()
            Keys.onEnterPressed: view.back()
            Keys.onSpacePressed: view.back()
            Rectangle { visible: backFill.activeFocus; anchors.fill: parent; anchors.margins: -2; radius: backFill.radius + 2; color: "transparent"; border.width: 2; border.color: view.th.text }
            Accessible.role: Accessible.Button
            Accessible.name: view.phase === "generating" ? qsTr("Go back", "calling:k9x0jj3j4")
                : qsTr("Go back to video extensibility panel", "calling:k5zlvwkfj")
            Accessible.onPressAction: view.back()
        }
        Text {
            objectName: "styleMyRoomTitle"
            x: view.contentX + 36; width: view.width - x - 8; height: 32; verticalAlignment: Text.AlignVCenter
            text: qsTr("Decorate your background", "calling:k2y6cq3gn")
            elide: Text.ElideRight
            textFormat: Text.PlainText
            font.family: view.th.font; font.pixelSize: 14
            lineHeight: 20; lineHeightMode: Text.FixedHeight
            color: view.th.text
            Accessible.role: Accessible.Heading
            Accessible.name: text
        }
    }

    // A meeting's first step: Teams' confirmation.
    Column {
        visible: view.phase === "confirm"
        x: view.contentX + 6; width: view.contentW - 12
        spacing: 16
        topPadding: 8
        Text {
            objectName: "styleMyRoomConsent"
            width: parent.width
            text: qsTr("Your meeting video would be turned off as you generate, preview and select a background effect.", "calling:kc2fagh61")
            wrapMode: Text.WordWrap
            textFormat: Text.PlainText
            font.family: view.th.font; font.pixelSize: 12
            color: view.th.text
        }
        Disclosure { th: view.th; width: parent.width }
        Button {
            th: view.th
            objectName: "styleMyRoomStart"
            width: parent.width; primary: true
            label: qsTr("Start", "calling:k1wyjimzt")
            enabledButton: !view.applying
            onClicked: { view.videoOff(); view.phase = "choose" }
        }
    }

    // Your video, or the picture selected to preview.
    Item { visible: view.phase !== "confirm"; width: 1; height: 8 }
    Rectangle {
        visible: view.phase !== "confirm"
        x: view.contentX + 2.5; width: 330; height: 186; radius: 4
        color: "#000000"
        VideoFrame {
            objectName: "styleMyRoomVideo"
            anchors.fill: parent
            radius: 4
            source: view.selected !== "" && view.phase === "results" ? view.selected : "self"
        }
    }

    // Choose a theme and generate.
    Column {
        visible: view.phase === "choose" || view.phase === "generating"
        x: view.contentX; width: view.contentW
        topPadding: 16
        spacing: 8
        Text {
            text: qsTr("Choose a theme", "calling:k2dais6hq")
            font.family: view.th.font; font.pixelSize: 12; font.weight: Font.DemiBold
            lineHeight: 17; lineHeightMode: Text.FixedHeight
            color: view.th.text
            Accessible.role: Accessible.Heading
            Accessible.name: text
        }
        Flow {
            objectName: "styleMyRoomThemes"
            width: parent.width
            spacing: 8
            Accessible.role: Accessible.Grouping
            Accessible.name: qsTr("Choose a theme", "calling:k2dais6hq")
            Repeater {
                model: ["clean_up", "fancy", "greenhouse", "celebration", "surprise"]
                delegate: Rectangle {
                    id: chip
                    required property string modelData
                    readonly property bool on: view.mood === chip.modelData
                    objectName: "styleMyRoomTheme_" + chip.modelData
                    width: chipText.implicitWidth + 16; height: 24; radius: 12
                    color: chip.on ? view.th.brandFill : chipHover.hovered ? view.th.menuHover : "transparent"
                    border.width: chip.on ? 0 : 1
                    border.color: view.th.stroke
                    Text {
                        id: chipText
                        anchors.centerIn: parent
                        text: view.themeName(chip.modelData)
                        textFormat: Text.PlainText
                        font.family: view.th.font; font.pixelSize: 12
                        lineHeight: 16; lineHeightMode: Text.FixedHeight
                        color: chip.on ? view.th.onFill(chip, view.th.textOnBrand) : view.th.onFill(chip, view.th.text)
                    }
                    HoverHandler { id: chipHover; cursorShape: Qt.PointingHandCursor }
                    // Choosing a theme sends nothing.
                    TapHandler { enabled: view.phase === "choose" && !view.applying; onTapped: view.chooseMood(chip.modelData) }
                    activeFocusOnTab: true
                    Keys.onReturnPressed: view.chooseMood(chip.modelData)
                    Keys.onEnterPressed: view.chooseMood(chip.modelData)
                    Keys.onSpacePressed: view.chooseMood(chip.modelData)
                    Rectangle { visible: chip.activeFocus; anchors.fill: parent; anchors.margins: -2; radius: chip.radius + 2; color: "transparent"; border.width: 2; border.color: view.th.text }
                    Accessible.role: Accessible.RadioButton
                    Accessible.name: chipText.text
                    Accessible.checkable: true
                    Accessible.checked: chip.on
                    Accessible.onPressAction: view.chooseMood(chip.modelData)
                }
            }
        }
        Item { width: 1; height: 8 }
        Text {
            objectName: "styleMyRoomError"
            visible: view.error !== "" && view.phase === "choose"
            width: parent.width
            text: view.errorText(view.error)
            wrapMode: Text.WordWrap
            textFormat: Text.PlainText
            font.family: view.th.font; font.pixelSize: 12
            color: view.th.highContrast ? view.th.text : "#C50F1F"
            Accessible.role: Accessible.AlertMessage
            Accessible.name: qsTr("Something went wrong", "calling:kcopugr7n") + ". " + text
        }
        Text {
            visible: view.atLimit && view.error === ""
            width: parent.width
            text: view.errorText("limit")
            wrapMode: Text.WordWrap
            textFormat: Text.PlainText
            font.family: view.th.font; font.pixelSize: 12
            color: view.th.textStrong
        }
        Disclosure { th: view.th; width: parent.width }
        Button {
            th: view.th
            objectName: "styleMyRoomGenerate"
            width: parent.width; primary: true
            enabledButton: view.phase === "choose" && !view.atLimit && !view.applying
            label: view.phase === "generating" ? qsTr("Generating backgrounds", "calling:k2ntez59g")
                : qsTr("Generate backgrounds", "calling:kywe3sqt")
            onClicked: view.generate()
        }
    }

    // The results.
    Column {
        visible: view.phase === "results"
        x: view.contentX; width: view.contentW
        topPadding: 12
        spacing: 8
        Item {
            width: parent.width; height: 24
            Text {
                height: 24; verticalAlignment: Text.AlignVCenter
                text: qsTr("Select to preview", "calling:kd9e17ipq")
                font.family: view.th.font; font.pixelSize: 12; font.weight: Font.DemiBold
                color: view.th.text
            }
            Rectangle {
                id: clearBtn
                objectName: "styleMyRoomClear"
                anchors.right: parent.right
                width: clearText.implicitWidth + 16; height: 24; radius: 4
                color: clearHover.hovered ? view.th.menuHover : "transparent"
                border.width: 1; border.color: view.th.stroke
                Text {
                    id: clearText
                    anchors.centerIn: parent
                    text: qsTr("Clear", "calling:k3vhncs2g")
                    font.family: view.th.font; font.pixelSize: 12; font.weight: Font.DemiBold
                    color: view.th.onFill(clearBtn, view.th.text)
                }
                HoverHandler { id: clearHover; cursorShape: Qt.PointingHandCursor }
                // Clear: local only, nothing is sent.
                TapHandler { onTapped: view.clearAll() }
                activeFocusOnTab: true
                Keys.onReturnPressed: view.clearAll()
                Keys.onEnterPressed: view.clearAll()
                Keys.onSpacePressed: view.clearAll()
                Rectangle { visible: clearBtn.activeFocus; anchors.fill: parent; anchors.margins: -2; radius: clearBtn.radius + 2; color: "transparent"; border.width: 2; border.color: view.th.text }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Clear all generated backgrounds", "calling:k9nd7j7w8")
                Accessible.onPressAction: view.clearAll()
            }
        }
        Text {
            objectName: "styleMyRoomError"
            visible: view.error !== ""
            width: parent.width
            text: view.errorText(view.error)
            wrapMode: Text.WordWrap
            textFormat: Text.PlainText
            font.family: view.th.font; font.pixelSize: 12
            color: view.th.highContrast ? view.th.text : "#C50F1F"
            Accessible.role: Accessible.AlertMessage
            Accessible.name: qsTr("Something went wrong", "calling:kcopugr7n") + ". " + text
        }
        Grid {
            objectName: "styleMyRoomResults"
            columns: 2; spacing: 8
            Repeater {
                model: view.results
                delegate: Rectangle {
                    id: pic
                    required property var modelData
                    required property int index
                    readonly property bool on: view.selected === modelData.key
                    width: 158.5; height: 89; radius: 2
                    // Until its picture draws: an outline, not a fill (High
                    // contrast's hover fill is cyan).
                    color: "transparent"
                    border.width: 1; border.color: view.th.stroke
                    VideoFrame { anchors.fill: parent; radius: 2; source: pic.modelData.key }
                    Rectangle {
                        visible: pic.on
                        anchors.fill: parent; anchors.margins: -2; radius: 4
                        color: "transparent"
                        border.width: 2; border.color: view.th.checkedFill
                    }
                    FluentIcon {
                        visible: pic.on
                        x: parent.width - 18; y: 6
                        name: "checkmark-12"; size: 12; color: view.th.checkedFill
                    }
                    TapHandler { enabled: !view.applying; onTapped: view.pick(pic.modelData.key) }
                    activeFocusOnTab: true
                    Keys.onReturnPressed: view.pick(pic.modelData.key)
                    Keys.onEnterPressed: view.pick(pic.modelData.key)
                    Keys.onSpacePressed: view.pick(pic.modelData.key)
                    Rectangle { visible: pic.activeFocus; anchors.fill: parent; anchors.margins: -2; radius: pic.radius + 2; color: "transparent"; border.width: 2; border.color: view.th.text }
                    Accessible.role: Accessible.CheckBox
                    Accessible.name: view.themeName(pic.modelData.mood) + "-" + (pic.index + 1)
                    Accessible.checkable: true
                    Accessible.checked: pic.on
                    Accessible.onPressAction: view.pick(pic.modelData.key)
                }
            }
        }
        Text {
            width: parent.width
            text: view.atLimit ? view.errorText("limit")
                : qsTr("A max of %1 backgrounds can be generated per day.", "calling:kayz0xcod").arg(view.info.generationLimit || 100)
            wrapMode: Text.WordWrap
            textFormat: Text.PlainText
            font.family: view.th.font; font.pixelSize: 12
            color: view.th.textStrong
        }
        Disclosure { th: view.th; width: parent.width }
        RowLayout {
            width: parent.width; spacing: 8
            Button {
                th: view.th
                objectName: "styleMyRoomGenerateMore"
                Layout.fillWidth: true
                Layout.minimumWidth: 112
                enabledButton: !view.atLimit && !view.applying
                label: qsTr("Generate more", "calling:kc3qazs1b")
                // Teams' Dark fill for it.
                rest: view.th.dark && !view.th.highContrast ? "#292929" : "transparent"
                onClicked: { view.phase = "choose"; view.generate() }
            }
            Button {
                th: view.th
                objectName: "styleMyRoomApply"
                // Its label's width: the longer label keeps its words.
                Layout.preferredWidth: applyLabel.advanceWidth + 24
                primary: true
                TextMetrics { id: applyLabel; font.family: view.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; text: view.applyText }
                enabledButton: view.selected !== "" && !view.applying
                label: view.applyText
                onClicked: view.save()
            }
        }
    }
}
