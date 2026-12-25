// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic
import QtQuick.Window
import QtMultimedia

// A video clip in a message, as Teams shows it (measured on winpc,
// 2026-11-14, "OST TEST 135"):
// - Preview: the poster at the clip's shape, 400 wide at most (1280 x 720
//   → 400 x 225), rounded 4; a 48 px play circle (black at 40 %, white
//   play icon) 12 in from the left and bottom; the length ("0:16", 14 px
//   white on black at 40 %, 5 / 8 padding, rounded 4) 12 in from the right
//   and bottom; on hover, Options (32 x 30, black at 40 %, rounded 4) 12
//   in at the top right, whose menu is "Download video".
// - Playing (Teams' media player): the video over black; the controls on a
//   dark fade along the bottom while the pointer is over it or it is
//   paused: the progress bar (384 x 12, 8 in, 4 above the buttons), then
//   32 px buttons 8 from the bottom: Play/Pause, Skip 10 seconds backward,
//   Skip 10 seconds forward and the sound ("This video has no sound" when
//   it has none) from the left; closed captions ("This video doesn't
//   contain closed captions."), Playback speed ("1x"), Playback options
//   and Full screen from the right, 8 in.
// - Its menus are dark (#292827 at 80 %, rounded 2, 3 padding, 32 px rows
//   of white 14 px text), 20 above the buttons: the speeds 2x, 1.8x, 1.5x,
//   1.2x, 1x and 0.8x; Playback options (269 wide): Quality ▸ (Auto and
//   the clip's renditions) and Keyboard shortcuts.
// - At the end: the poster dimmed and blurred, "Reply with a video clip"
//   (brand, 31.3 tall) and, 10 under it, "Play again" with the replay icon.
// `oneDrive`: a video file shared in a personal account's chat, which Teams
// free plays in OneDrive's player (embed.aspx, measured on teams.live.com
// 2026-11-29): the poster with a 48 px play circle in the middle and Open
// in browser (32, black at 40 %) 12 in at the bottom right; playing, the
// same controls with Open in browser after Full screen. No length, no
// Options.
Item {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    objectName: "videoClip-" + (videoClip.id || "")
    /// The clip as the backend lists it (api::messages::VideoClip).
    property var videoClip: ({})
    property real maxWidth: 400
    /// The colour around the card, for its rounded corners.
    property color background: root.th.surface
    /// "Reply with a video clip" was picked; the button shows only where
    /// OST can record a clip (`canReply`).
    signal replyWithClip()
    property bool canReply: false
    /// In the compose box: a recording on this computer (played from the
    /// file), "Processing..." while it is stored, and Remove video clip in
    /// place of Options.
    property string localPath: ""
    property bool processing: false
    property bool removable: false
    signal removeRequested()
    /// Storing it failed: Teams' "Re-upload video clip".
    property bool uploadFailed: false
    signal retryUpload()
    /// OneDrive's player (see above): `clip.url` is the file's link and
    /// `clip.name` its name.
    property bool oneDrive: false
    signal openInBrowser()

    readonly property real cardW: Math.min(400, maxWidth)
    width: cardW
    height: videoClip.width > 0 && videoClip.height > 0 ? cardW * videoClip.height / videoClip.width : cardW * 9 / 16

    /// "preview", "loading", "playback" or "ended".
    property string state_: "preview"
    property string quality: ""
    property var qualities: []
    property string error: ""
    property bool fullScreen: false

    function clock(s) {
        s = Math.max(0, Math.round(s))
        const h = Math.floor(s / 3600), m = Math.floor(s % 3600 / 60), ss = s % 60
        return (h > 0 ? h + ":" + String(m).padStart(2, "0") : m) + ":" + String(ss).padStart(2, "0")
    }
    function spokenLength(s) {
        s = Math.max(1, Math.round(s))
        const m = Math.floor(s / 60), ss = s % 60
        return (m > 0 ? qsTr("%n minutes", "", m) + (ss > 0 ? " " : "") : "") + (ss > 0 || m === 0 ? (ss === 1 ? qsTr("1 second") : qsTr("%1 seconds").arg(ss)) : "")
    }
    function play(fromQuality) {
        error = ""
        if (state_ === "ended") { root.player.position = 0; root.player.play(); state_ = "playback"; return }
        if (localPath) { needPlayer().source = localPath; state_ = "playback"; root.player.play(); surface.forceActiveFocus(); return }
        state_ = "loading"
        if (oneDrive) { Backends.chat.personalVideoLoad(videoClip.id || "", videoClip.url || "", videoClip.name || ""); return }
        Backends.chat.videoClipLoad(videoClip.id || "", videoClip.url || "", fromQuality === undefined ? quality : fromQuality)
    }
    function setQuality(q) {
        if (q === quality) return
        resumeAt = root.player.position
        resumePlaying = root.player.playbackState === MediaPlayer.PlayingState
        quality = q
        play(q)
    }
    property real resumeAt: 0
    property real seekOnLoad: 0
    property bool resumePlaying: true
    function skip(ms) { root.player.position = Math.max(0, Math.min(root.player.duration, root.player.position + ms)) }
    function closePopups() { speedMenu.close(); optionsMenu.close(); qualityMenu.close(); shortcuts.visible = false }
    readonly property var speeds: [2, 1.8, 1.5, 1.2, 1, 0.8]
    function stepSpeed(dir) {
        const i = speeds.indexOf(root.player.playbackRate)
        const j = Math.max(0, Math.min(speeds.length - 1, (i < 0 ? 4 : i) - dir))
        root.player.playbackRate = speeds[j]
    }

    Connections {
        target: Backends.chat
        function onVideoClipReady(id, json) {
            if (id !== root.videoClip.id || root.state_ !== "loading") return
            const r = JSON.parse(json)
            if (r.quality !== root.quality) return
            if (r.error) { root.error = r.error; root.state_ = "preview"; return }
            root.qualities = r.qualities || []
            root.needPlayer().source = r.path
            root.state_ = "playback"
            // A quality change carries on where it was (once the new file
            // has loaded: seeking before that is lost).
            root.seekOnLoad = root.resumeAt
            root.resumeAt = 0
            if (root.resumePlaying) root.player.play(); else root.player.pause()
            root.resumePlaying = true
            surface.forceActiveFocus()
        }
    }

    // The player and its video outputs are made when the pointer first
    // comes onto the card (or at the first play): a media player or video
    // output loads Qt Multimedia's backend when it's made, which no longer
    // loads at start-up, and a chat showing clips shouldn't wait for it
    // (TASK-0492). Until then `player` and `audio` are stand-ins that read
    // as stopped.
    property var mediaPlayer: null
    readonly property var player: mediaPlayer || idlePlayer
    readonly property var audio: mediaPlayer ? mediaPlayer.audioOutput : idleAudio
    /// Where the player draws: the card, or the full-screen window.
    readonly property var videoTarget: root.fullScreen ? fullVideoLoader.item : videoLoader.item
    function needPlayer() {
        if (!mediaPlayer) {
            videoLoader.active = true
            fullVideoLoader.active = true
            const p = playerMaker.createObject(root, { videoOutput: root.videoTarget })
            p.playbackStateChanged.connect(() => { if (p.playbackState === MediaPlayer.StoppedState && root.state_ === "playback" && p.duration > 0 && p.position >= p.duration - 250) root.state_ = "ended" })
            p.errorOccurred.connect((e, s) => { root.error = s; root.state_ = "preview" })
            p.mediaStatusChanged.connect(() => { if ((p.mediaStatus === MediaPlayer.LoadedMedia || p.mediaStatus === MediaPlayer.BufferedMedia) && root.seekOnLoad > 0) { p.position = root.seekOnLoad; root.seekOnLoad = 0 } })
            mediaPlayer = p
        }
        return mediaPlayer
    }
    onVideoTargetChanged: if (mediaPlayer) mediaPlayer.videoOutput = videoTarget
    QtObject {
        id: idlePlayer
        readonly property int playbackState: MediaPlayer.StoppedState
        property real position: 0
        readonly property real duration: 0
        readonly property bool hasAudio: false
        property real playbackRate: 1
        property url source
        function play() { root.needPlayer().play() }
        function pause() {}
        function stop() {}
    }
    QtObject { id: idleAudio; property bool muted: false; property real volume: 1 }
    Component {
        id: playerMaker
        MediaPlayer { audioOutput: AudioOutput {} }
    }

    Rectangle { id: hcFill1; anchors.fill: parent; color: "black"; visible: root.state_ === "playback" || root.state_ === "loading" }
    // The poster (preview, loading and the end screen).
    Image {
        id: poster
        anchors.fill: parent
        visible: root.state_ !== "playback"
        source: root.videoClip.thumb_local || ""
        fillMode: root.oneDrive ? Image.PreserveAspectFit : Image.PreserveAspectCrop
        asynchronous: true
    }
    // (OneDrive's player letterboxes the poster on black.)
    Rectangle { anchors.fill: parent; z: -1; visible: root.oneDrive; color: "black" }
    // The end screen's poster: drawn from a tiny copy, which blurs it.
    Image {
        anchors.fill: parent
        visible: root.state_ === "ended"
        source: root.videoClip.thumb_local || ""
        sourceSize: Qt.size(32, 18)
        fillMode: Image.PreserveAspectCrop
        smooth: true
    }
    Loader {
        id: videoLoader
        active: false
        anchors.fill: parent
        visible: root.state_ === "playback"
        sourceComponent: Component { VideoOutput { fillMode: VideoOutput.PreserveAspectFit } }
    }

    // Keys and hover over the whole card.
    Item {
        id: surface
        anchors.fill: parent
        focus: true
        Keys.onPressed: ev => {
            if (root.state_ !== "playback") return
            const alt = ev.modifiers & Qt.AltModifier
            if (ev.key === Qt.Key_Escape) { root.closePopups(); ev.accepted = true; return }
            if (!alt) {
                if (ev.key === Qt.Key_Space) { root.player.playbackState === MediaPlayer.PlayingState ? root.player.pause() : root.player.play(); ev.accepted = true }
                return
            }
            ev.accepted = true
            switch (ev.key) {
            case Qt.Key_K: root.player.playbackState === MediaPlayer.PlayingState ? root.player.pause() : root.player.play(); break
            case Qt.Key_Return: case Qt.Key_Enter: root.fullScreen = !root.fullScreen; break
            case Qt.Key_M: root.audio.muted = !root.audio.muted; break
            case Qt.Key_Up: root.audio.volume = Math.min(1, root.audio.volume + 0.1); break
            case Qt.Key_Down: root.audio.volume = Math.max(0, root.audio.volume - 0.1); break
            case Qt.Key_X: root.stepSpeed(1); break
            case Qt.Key_Z: root.stepSpeed(-1); break
            case Qt.Key_L: root.skip(10000); break
            case Qt.Key_J: root.skip(-10000); break
            case Qt.Key_Right: root.skip(15000); break
            case Qt.Key_Left: root.skip(-15000); break
            case Qt.Key_G: shortcuts.visible = true; break
            default:
                if (ev.key >= Qt.Key_0 && ev.key <= Qt.Key_9) root.player.position = root.player.duration * (ev.key - Qt.Key_0) / 10
                else ev.accepted = false
            }
        }
        HoverHandler { id: cardHover; onHoveredChanged: if (hovered) root.needPlayer() }
        // Clicking the video plays or pauses it (Teams' player).
        TapHandler {
            enabled: root.state_ === "playback"
            onTapped: { surface.forceActiveFocus(); root.player.playbackState === MediaPlayer.PlayingState ? root.player.pause() : root.player.play() }
        }
    }

    // ---- Preview ----
    Rectangle {
        visible: (root.state_ === "preview" || root.state_ === "loading") && !root.processing
        x: root.oneDrive ? (parent.width - width) / 2 : 12; y: root.oneDrive ? (parent.height - height) / 2 : parent.height - 12 - 48
        width: 48; height: 48; radius: 24
        color: root.th.hc("#66000000", "#000000")
        FluentIcon { visible: root.state_ === "preview"; anchors.centerIn: parent; anchors.horizontalCenterOffset: 1; name: "play-20-filled"; size: 22; color: "white" }
        BusyIndicator { visible: root.state_ === "loading"; anchors.centerIn: parent; width: 28; height: 28; running: visible; palette.dark: "white" }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        TapHandler { enabled: root.state_ === "preview"; onTapped: root.play() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Play video. %1 long").arg(root.spokenLength(root.videoClip.duration || 0))
        Accessible.onPressAction: root.play()
    }
    Rectangle {
        visible: (root.state_ === "preview" || root.state_ === "loading") && !root.processing && !root.oneDrive
        anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.margins: 12
        width: lengthText.implicitWidth + 16; height: 32; radius: 4
        color: root.th.hc("#66000000", "#000000")
        Text { id: lengthText; anchors.centerIn: parent; textFormat: Text.PlainText; text: root.clock(root.videoClip.duration || 0); font.family: root.th.font; font.pixelSize: 14; color: "white" }
    }
    // OneDrive's Open in browser (preview).
    Rectangle {
        id: odOpen
        visible: root.oneDrive && root.state_ === "preview"
        anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.margins: 12
        width: 32; height: 32; radius: 4
        color: root.th.hc(odOpenHover.hovered ? "#99000000" : "#66000000", "#000000")
        FluentIcon { anchors.centerIn: parent; name: "open-20"; size: 20; color: "white" }
        HoverHandler { id: odOpenHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.openInBrowser() }
        ToolTip.visible: odOpenHover.hovered; ToolTip.delay: 300; ToolTip.text: qsTr("Open in browser")
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Open in browser")
    }
    Text {
        visible: root.error.length > 0 && root.state_ === "preview"
        x: 72; y: parent.height - 12 - 40; width: parent.width - 72 - 80
        text: root.oneDrive ? qsTr("Couldn't load the video.") : qsTr("Couldn't load video clip.")
        font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(hcFill1, "white"); wrapMode: Text.Wrap
        style: Text.Raised; styleColor: "#80000000"
    }
    // Being stored (compose box): Teams' video-loader-wrapper.
    Rectangle {
        visible: root.processing
        anchors.fill: parent
        color: root.th.hc("#66000000", "#000000")
        BusyIndicator { x: 0; y: parent.height - 62; width: 62; height: 62; running: root.processing; padding: 15; palette.dark: "white" }
        Text { x: 62; y: parent.height - 62; height: 34; verticalAlignment: Text.AlignVCenter; text: qsTr("Processing..."); font.family: root.th.font; font.pixelSize: 14; color: "white" }
        Accessible.role: Accessible.Indicator
        Accessible.name: qsTr("Video processing")
    }
    Rectangle {
        visible: root.uploadFailed && !root.processing
        anchors.fill: parent
        color: root.th.hc("#66000000", "#000000")
        Rectangle {
            id: hcFill2
            anchors.centerIn: parent
            width: retryText.implicitWidth + 24; height: 31.3; radius: 4
            color: retryHover.hovered ? root.th.brandHover : root.th.brand
            Text { id: retryText; anchors.centerIn: parent; text: qsTr("Re-upload video clip"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill2, "white") }
            HoverHandler { id: retryHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.retryUpload() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Re-upload video clip")
        }
    }
    // Remove video clip (compose box, hover).
    Rectangle {
        visible: root.removable && (cardHover.hovered || removeHover.hovered)
        anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 12
        width: 32; height: 30; radius: 4
        color: root.th.hc("#66000000", "#000000")
        z: 7
        FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: "white" }
        HoverHandler { id: removeHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: { root.player.stop(); root.removeRequested() } }
        ToolTip.visible: removeHover.hovered; ToolTip.delay: 500; ToolTip.text: qsTr("Remove video clip")
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Remove video clip")
    }
    // Options (hover): Download video.
    Rectangle {
        id: optionsBtn
        visible: !root.removable && !root.oneDrive && root.state_ !== "ended" && (cardHover.hovered || clipMenu.opened)
        anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 12
        width: 32; height: 30; radius: 4
        color: root.th.hc("#66000000", "#000000")
        FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: "white" }
        HoverHandler { id: optHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: clipMenu.popup(optionsBtn, optionsBtn.width - clipMenu.width, optionsBtn.height + 4) }
        ToolTip.visible: optHover.hovered && !clipMenu.opened
        ToolTip.text: qsTr("More video clip options")
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Options")
    }
    MenuPopup {
        id: clipMenu
        items: [{ label: qsTr("Download video"), icon: "arrow-download-20" }]
        // (Placed in the card's own coordinates, under the button, its end
        // at the button's.)
        function popup(item, px, py) { const p = item.mapToItem(root, px, py); x = p.x; y = p.y; open() }
        onPicked: Backends.chat.videoClipDownload(root.videoClip.url || "")
    }

    // ---- End screen ----
    Rectangle { anchors.fill: parent; visible: root.state_ === "ended"; color: root.th.hc("#80000000", "#000000") }
    Column {
        visible: root.state_ === "ended"
        anchors.centerIn: parent
        spacing: 10
        Rectangle {
            id: hcFill3
            visible: root.canReply
            anchors.horizontalCenter: parent.horizontalCenter
            width: replyText.implicitWidth + 24; height: 31.3; radius: 4
            color: replyHover.hovered ? root.th.brandHover : root.th.brand
            Text { id: replyText; anchors.centerIn: parent; text: qsTr("Reply with a video clip"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill3, root.th.textOnBrand) }
            HoverHandler { id: replyHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.replyWithClip() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Reply with a video clip")
        }
        Item {
            anchors.horizontalCenter: parent.horizontalCenter
            width: againRow.implicitWidth + 24; height: 31.3
            Row {
                id: againRow
                anchors.centerIn: parent; spacing: 6
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "replay-20"; size: 20; color: root.th.onFill(hcFill1, "white") }
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Play again"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill1, "white") }
            }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.play() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Play again")
        }
    }

    // ---- Player controls ----
    Item {
        id: controls
        anchors.fill: parent
        visible: root.state_ === "playback" && !shortcuts.visible && (cardHover.hovered || root.player.playbackState !== MediaPlayer.PlayingState || speedMenu.opened || optionsMenu.opened || qualityMenu.opened)
        Rectangle {
            anchors.bottom: parent.bottom; width: parent.width; height: 64
            gradient: Gradient {
                GradientStop { position: 0; color: "#00000000" }
                GradientStop { position: 1; color: root.th.hc("#99000000", "#000000") }
            }
        }
        // The progress bar.
        Item {
            id: bar
            x: 8; y: parent.height - 8 - 32 - 4 - 12
            width: parent.width - 16; height: 12
            readonly property real frac: root.player.duration > 0 ? root.player.position / root.player.duration : 0
            Rectangle { anchors.verticalCenter: parent.verticalCenter; width: parent.width; height: 4; radius: 2; color: root.th.hc("#66FFFFFF", "#000000") }
            Rectangle { anchors.verticalCenter: parent.verticalCenter; width: parent.width * bar.frac; height: 4; radius: 2; color: root.th.hc("white", "#000000") }
            Rectangle { x: parent.width * bar.frac - 6; width: 12; height: 12; radius: 6; color: root.th.hc("white", "#000000") }
            MouseArea {
                anchors.fill: parent; anchors.topMargin: -4; anchors.bottomMargin: -4
                cursorShape: Qt.PointingHandCursor
                function seek(mx) { if (root.player.duration > 0) root.player.position = Math.max(0, Math.min(1, mx / bar.width)) * root.player.duration }
                onPressed: m => seek(m.x)
                onPositionChanged: m => { if (pressed) seek(m.x) }
            }
            Accessible.role: Accessible.Slider
            Accessible.name: qsTr("Progress bar")
        }
        component CtlButton: Item {
            id: cb
            property string icon
            property string label
            property string text
            property bool enabledCtl: true
            signal clicked()
            width: 32; height: 32
            // (FluentIcon writes its colour into the SVG, which takes no
            // alpha: a disabled control is dimmed instead.)
            FluentIcon { visible: !cb.text; anchors.centerIn: parent; name: cb.icon; size: 20; color: root.th.onFill(hcFill1, "white"); opacity: cb.enabledCtl ? 1 : 0.6 }
            Text { visible: !!cb.text; anchors.centerIn: parent; textFormat: Text.PlainText; text: cb.text; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill1, "white") }
            HoverHandler { id: cbHover; cursorShape: cb.enabledCtl ? Qt.PointingHandCursor : Qt.ArrowCursor }
            TapHandler { onTapped: { surface.forceActiveFocus(); if (cb.enabledCtl) cb.clicked() } }
            ToolTip.visible: cbHover.hovered
            ToolTip.delay: 300
            ToolTip.text: cb.label
            Accessible.role: Accessible.Button
            Accessible.name: cb.label
        }
        Row {
            x: 8; y: parent.height - 8 - 32
            CtlButton {
                readonly property bool playing: root.player.playbackState === MediaPlayer.PlayingState
                icon: playing ? "pause-20" : "play-20"
                label: playing ? qsTr("Pause") : qsTr("Play")
                onClicked: playing ? root.player.pause() : root.player.play()
            }
            CtlButton { icon: "skip-back-10-20"; label: qsTr("Skip 10 seconds backward"); onClicked: root.skip(-10000) }
            CtlButton { icon: "skip-forward-10-20"; label: qsTr("Skip 10 seconds forward"); onClicked: root.skip(10000) }
            CtlButton {
                enabledCtl: root.player.hasAudio
                icon: !root.player.hasAudio || root.audio.muted || root.audio.volume === 0 ? "speaker-mute-20" : "speaker-2-20"
                label: !root.player.hasAudio ? qsTr("This video has no sound") : root.audio.muted ? qsTr("Unmute (%1 + M)").arg("Alt") : qsTr("Mute (%1 + M)").arg("Alt")
                onClicked: root.audio.muted = !root.audio.muted
            }
        }
        Row {
            anchors.right: parent.right; anchors.rightMargin: 8
            y: parent.height - 8 - 32
            CtlButton { enabledCtl: false; icon: "closed-caption-20"; label: qsTr("This video doesn't contain closed captions.") }
            CtlButton {
                id: speedBtn
                text: root.player.playbackRate + "x"
                label: qsTr("Playback speed is %1").arg(root.player.playbackRate)
                onClicked: speedMenu.opened ? speedMenu.close() : speedMenu.openAt(speedBtn)
            }
            CtlButton {
                id: optionsCtl
                icon: "settings-20"; label: qsTr("Playback options")
                onClicked: optionsMenu.opened ? optionsMenu.close() : optionsMenu.openAt(optionsCtl)
            }
            CtlButton { icon: "full-screen-maximize-20"; label: root.fullScreen ? qsTr("Exit Fullscreen") : qsTr("Full screen"); onClicked: root.fullScreen = !root.fullScreen }
            CtlButton { visible: root.oneDrive; icon: "open-20"; label: qsTr("Open in browser"); onClicked: { root.player.pause(); root.openInBrowser() } }
        }
    }

    // The player's dark menus, 20 above the buttons, centred on the
    // button that opened them and kept within the card.
    component DarkMenu: Popup {
        id: dm
        property var rows: []   // [{ label, value?, chevron?, checked? }]
        signal pickedRow(int index)
        parent: root
        padding: 3
        width: implicitWidth
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
        background: Rectangle { color: root.th.hc("#CC292827", "#000000"); radius: 2 }
        // Placed above the buttons, as tall as the room there allows (the
        // rest scrolls, as in Teams' player).
        property real anchorX: 0
        property real anchorY: 0
        x: Math.max(0, Math.min(root.width - width, anchorX - width / 2))
        height: Math.min(implicitHeight, anchorY - 20 - 8)
        y: anchorY - 20 - height
        function openAt(btn) {
            const p = btn.mapToItem(root, btn.width / 2, 0)
            anchorX = p.x
            anchorY = p.y
            open()
        }
        contentItem: Flickable {
            implicitWidth: menuCol.implicitWidth
            implicitHeight: menuCol.implicitHeight
            contentHeight: menuCol.implicitHeight
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            // (Teams' rows sit 5 in from the menu's top and bottom.)
            Column {
            id: menuCol
            topPadding: 5; bottomPadding: 5
            Repeater {
                model: dm.rows
                Rectangle {
                    id: hcFill4
                    required property var modelData
                    required property int index
                    width: Math.max(dm.minRow, rowLabel.implicitWidth + (rowValue.visible ? rowValue.implicitWidth + 32 : 0) + 16)
                    height: 32
                    color: rowHover.hovered ? "#33FFFFFF" : "transparent"
                    Text { id: rowLabel; x: 8; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: parent.modelData.label; font.family: root.th.font; font.pixelSize: 14; font.weight: parent.modelData.checked ? Font.DemiBold : Font.Normal; color: root.th.onFill(hcFill4, "white") }
                    Row {
                        anchors.right: parent.right; anchors.rightMargin: 6; anchors.verticalCenter: parent.verticalCenter; spacing: 2
                        Text { id: rowValue; visible: !!hcFill4.modelData.value; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: hcFill4.modelData.value || ""; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFill4, "white") }
                        FluentIcon { visible: !!hcFill4.modelData.chevron; anchors.verticalCenter: parent.verticalCenter; name: "chevron-right-20"; size: 20; color: root.th.onFill(hcFill4, "white") }
                        FluentIcon { visible: !!hcFill4.modelData.checked; anchors.verticalCenter: parent.verticalCenter; name: "checkmark-20"; size: 20; color: root.th.onFill(hcFill4, "white") }
                    }
                    HoverHandler { id: rowHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: dm.pickedRow(parent.index) }
                    Accessible.role: Accessible.MenuItem
                    Accessible.name: modelData.label
                }
            }
            }
        }
        property real minRow: 80.7
    }
    DarkMenu {
        id: speedMenu
        minRow: 80.7
        rows: root.speeds.map(s => ({ label: s + "x", checked: root.player.playbackRate === s }))
        onPickedRow: i => { root.player.playbackRate = root.speeds[i]; close() }
    }
    readonly property string qualityLabel: {
        if (!quality) return qsTr("Auto")
        const q = qualities.find(q => q.id === quality)
        return q ? q.height + "p" : qsTr("Auto")
    }
    DarkMenu {
        id: optionsMenu
        minRow: 265
        rows: [{ label: qsTr("Quality"), value: root.qualityLabel, chevron: true }, { label: qsTr("Keyboard shortcuts") }]
        onPickedRow: i => {
            close()
            if (i === 0) qualityMenu.openAt(optionsCtl)
            else shortcuts.visible = true
        }
    }
    DarkMenu {
        id: qualityMenu
        minRow: 160
        rows: [{ label: qsTr("Auto"), checked: !root.quality }].concat(root.qualities.map(q => ({ label: q.height + "p", checked: root.quality === q.id })))
        onPickedRow: i => { close(); root.setQuality(i === 0 ? "" : root.qualities[i - 1].id) }
    }

    // Keyboard shortcuts (Teams' player lists them in a white panel).
    Rectangle {
        id: shortcuts
        visible: false
        anchors.fill: parent
        color: root.th.surface
        z: 5
        readonly property var rows: [
            [qsTr("Play or pause media"), "Alt + K"], [qsTr("Close open popups"), "Esc"], [qsTr("Enter or exit full screen mode"), "Alt + Enter"],
            [qsTr("Mute or unmute sound"), "Alt + M"], [qsTr("Increase sound volume"), qsTr("Alt + up arrow key")], [qsTr("Decrease sound volume"), qsTr("Alt + down arrow key")],
            [qsTr("Toggle noise suppression on and off"), "Alt + A"], [qsTr("Toggle between audio tracks"), "Alt + H"], [qsTr("Toggle between caption languages"), "Alt + C"],
            [qsTr("Enter or exit captions reposition mode"), "Alt + R"], [qsTr("Move captions while in reposition mode"), qsTr("%1 + arrow keys").arg("Alt")],
            [qsTr("Increase playback speed"), "Alt + X"], [qsTr("Decrease playback speed"), "Alt + Z"], [qsTr("Skip 10 seconds forward"), "Alt + L"],
            [qsTr("Skip 10 seconds backward"), "Alt + J"], [qsTr("Skip 15 seconds forward"), qsTr("Alt + right arrow key")], [qsTr("Skip 15 seconds backward"), qsTr("Alt + left arrow key")],
            [qsTr("Go to 0% to 90% of the media"), qsTr("Alt + 0 to 9 number keys")], [qsTr("Access keyboard shortcuts"), "Alt + G"]
        ]
        Text { x: 24; y: 22; text: qsTr("Keyboard shortcuts"); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
        Rectangle {
            id: hcFill5
            x: parent.width - 24 - 32; y: 16; width: 32; height: 31.3; radius: 4
            color: closeHover.hovered ? root.th.menuHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(hcFill5, root.th.textStrong) }
            HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { shortcuts.visible = false; surface.forceActiveFocus() } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Close keyboard shortcuts modal")
        }
        Flickable {
            x: 24; y: 48; width: parent.width - 48; height: parent.height - 48
            contentHeight: table.height; clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            Column {
                id: table
                width: parent.width
                Row {
                    Text { width: table.width * 0.54; padding: 12; text: qsTr("Shortcut name"); font.family: root.th.font; font.pixelSize: 14; font.bold: true; color: root.th.text; wrapMode: Text.Wrap }
                    Text { width: table.width * 0.46; padding: 12; text: qsTr("Keyboard command");
 font.family: root.th.font; font.pixelSize: 14; font.bold: true; color: root.th.text; wrapMode: Text.Wrap }
                }
                Repeater {
                    model: shortcuts.rows
                    Row {
                        required property var modelData
                        Text { width: table.width * 0.54; padding: 12; textFormat: Text.PlainText; text: parent.modelData[0]; font.family: root.th.font; font.pixelSize: 14; color: root.th.text; wrapMode: Text.Wrap }
                        Text { width: table.width * 0.46; padding: 12; textFormat: Text.PlainText; text: parent.modelData[1]; font.family: root.th.font; font.pixelSize: 14; color: root.th.text; wrapMode: Text.Wrap }
                    }
                }
            }
        }
    }

    RoundedCorners { anchors.fill: parent; radius: 4; background: root.background; z: 6 }

    // Full screen: the same player in a window of its own; Esc or the
    // button leaves it.
    Window {
        id: fullWin
        visible: root.fullScreen
        visibility: root.fullScreen ? Window.FullScreen : Window.Hidden
        color: "black"
        title: qsTr("Video Clip")
        onClosing: root.fullScreen = false
        Loader {
            id: fullVideoLoader
            active: false
            anchors.fill: parent
            sourceComponent: Component { VideoOutput { fillMode: VideoOutput.PreserveAspectFit } }
        }
        Item {
            anchors.fill: parent
            focus: true
            Keys.onEscapePressed: root.fullScreen = false
            Keys.onSpacePressed: root.player.playbackState === MediaPlayer.PlayingState ? root.player.pause() : root.player.play()
            TapHandler { onTapped: root.player.playbackState === MediaPlayer.PlayingState ? root.player.pause() : root.player.play() }
            TapHandler { acceptedButtons: Qt.LeftButton; onDoubleTapped: root.fullScreen = false }
        }
    }

    // Test hooks (--videoclip-test).
    function stateForTest() { return { state: state_, quality: quality, qualities: qualities, error: error, position: root.player.position, duration: root.player.duration, hasAudio: root.player.hasAudio, rate: root.player.playbackRate, source: String(root.player.source) } }
    function openSpeedForTest() { speedMenu.openAt(speedBtn) }
    function openOptionsForTest() { optionsMenu.openAt(optionsCtl) }
    function openQualityForTest() { qualityMenu.openAt(optionsCtl) }
    function closeMenusForTest() { closePopups() }
    function showShortcutsForTest(on) { shortcuts.visible = on }
    function pauseForTest() { root.player.pause() }
    function resumeForTest() { root.player.play() }
    function seekForTest(frac) { root.player.position = root.player.duration * frac }
    function openClipMenuForTest() { clipMenu.popup(optionsBtn, optionsBtn.width - clipMenu.width, optionsBtn.height + 4) }

    Accessible.role: Accessible.Grouping
    Accessible.name: qsTr("Media player. Press enter, spacebar, or otherwise activate player controls to play or pause the video.")
}
