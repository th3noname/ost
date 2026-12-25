// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window
import QtQuick.Controls.Basic as QC
import QtQuick.Effects
import com.ost.desktop

// The pre-join window, as Teams desktop shows it before a meeting
// (measured at 1x): "Meeting join | <title>", the logo, title and time;
// the camera panel (off) on the left; the audio choices on the right
// (Computer audio with the mic switch and your devices); Cancel and
// Join now. Choices OST can't offer yet are shown disabled.
Window {
    id: win
    // The theme and the backends Main.qml and Rust register, typed for this
    // window's newer code (qmllint sees them through these).
    readonly property Theme th: theme
    readonly property var calls: callBackend
    readonly property var settings: settingsBackend
    readonly property var core: backend

    // Qt WebEngine loaded ahead of this file's first web page, as soon as
    // the intent is known (TASK-0492): loading VideoFilterWeb.qml by its address
    // in the background imports QtWebEngine, which the open then finds
    // loaded. Nothing is made: no profile, no web processes.
    property var webWarm: null
    function warmWeb() { if (!win.webWarm) win.webWarm = ["WebProfile.qml", "VideoFilterWeb.qml"].map(f => Qt.createComponent(f, Component.Asynchronous)) }
    // (When the window shows: video filters can only be chosen here, and
    // PowerPoint Live and the filters' pages open from here; the window
    // takes longer to show than the load.)
    Connections { target: win; function onVisibleChanged() { if (win.visible) win.warmWeb() } }
    // Teams' "Always use dark theme for calls and meetings" (Settings ▸
    // Appearance): this window's own theme, dark then even in Light.
    Theme {
        id: theme
        dark: window.appTheme.dark || window.callsDark
        classic: window.appTheme.classic
        highContrast: window.appTheme.highContrast
        hoverCard: window.appTheme.hoverCard
        // (The app's zoom, as this window's title row applies it.)
        zoom: titleRow.zoom
    }
    property string subject
    property string joinUrl
    property date startTime
    property date endTime
    /// The scheduled times are known (from the calendar, or once the
    /// meeting tells us, in the lobby); Teams shows no date line before.
    property bool timesKnown: false
    function setTimes(start, end) {
        if (!start || !end) return
        startTime = new Date(start); endTime = new Date(end); timesKnown = true
    }
    property bool micOn: true
    /// Your camera (Teams' pre-join switch): a live preview while on.
    property bool cameraOn: false
    /// Why the camera didn't turn on when the desktop's privacy settings
    /// block it (and where to allow it), else "" (Teams' permission
    /// coachmark and its camera toggle's tooltip).
    property string cameraBlocked: ""
    /// The coachmark's text under its title while blocked.
    property string cameraBlockedDetail: ""
    /// The camera didn't turn on: blocked by the desktop's privacy
    /// settings, Teams' coachmark says so (each time it's turned on).
    function cameraRefused() {
        win.cameraBlocked = win.calls.cameraBlockedText()
        win.cameraBlockedDetail = win.calls.cameraBlockedDetail()
        if (win.cameraBlocked) cameraCoachmark.open()
    }
    /// You switched the mic here: Teams keeps the mic's state for the next
    /// pre-join only then (cachePrejoinSettings' wasMuteToggledByUser).
    property bool micToggled: false
    /// Teams' pre-join speaker switch: joining with it off joins with the
    /// speaker off (TASK-0605).
    property bool speakerOn: true
    readonly property string speakerTip: speakerOn ? qsTr("Turn speaker off (%1)").arg("Ctrl+Shift+U") : qsTr("Turn speaker on (%1)").arg("Ctrl+Shift+U")
    /// Your meeting policy turned video off (Teams' isVideoAllowedByPolicy,
    /// Settings' mt.callingPolicy): the camera switch off and disabled with
    /// Teams' reason (calling-app's camera toggle: on `u&&g`,
    /// `disabled:!u||…`, tooltip calling_video_disabled_by_admin; TASK-0642).
    readonly property bool videoPolicyOff: {
        let s = {}
        try { s = JSON.parse(win.settings.settingsJson || "{}") } catch (e) {}
        return ((s.mt || {}).callingPolicy || {}).videoAllowedByPolicy === false
    }
    onVideoPolicyOffChanged: if (videoPolicyOff) cameraOn = false
    readonly property string videoAdminTip: qsTr("Video sharing is disabled by the administrator")
    Shortcut {
        sequence: "Ctrl+Shift+U"
        enabled: win.visible && win.audio === "computer" && !win.connecting
        onActivated: win.speakerOn = !win.speakerOn
    }
    /// Teams' cached pre-join state (prejoinScreenVideoState, always
    /// saved on Join now; prejoinScreenMicState, saved when you switched
    /// the mic): applied as a pre-join opens (TASK-0605).
    function applyCachedState() {
        micToggled = false
        speakerOn = true
        autoMuted = false
        connecting = false
        // (The last meeting's details go: the preheat brings this one's.)
        meetingType = ""; alertType = ""; presentCount = 0; meetingTheme = null
        joinChecks = ({}); consentGiven = false; captchaAnswered = false; captchaRequired = false; attendeeAfterChecks = false; consentRefused = false
        // (Another meeting's check dialogs don't stay open over this one.)
        consentDialog.close(); captchaDialog.close()
        waitingForChecks = false; checksWait.stop()
        prejoinPeople = { present: 0, organizers: 0, lobby: 0, people: [] }
        micOn = win.settings.setting("prejoinMicState") !== "false"
        // (Not while it's covered by the companion choice: no camera
        // running behind it.)
        cameraOn = !companion && !videoPolicyOff && win.settings.setting("prejoinVideoState") === "true"
    }
    /// Join now was pressed (Teams' Connecting state, preset aN): the
    /// title reads "Connecting" with its animated dots, everything but
    /// Cancel is disabled and Cancel has focus, until the call connects
    /// (the window closes) or the lobby holds it.
    property bool connecting: false
    /// Cancel while connecting: Teams' tryStopCall.
    signal stopJoining()
    // Join now that never started a call (the backend refused it: another
    // call began, the link didn't parse): Connecting gives way after the
    // preheat's longest wait (15 s) and a margin.
    Timer {
        interval: 25000
        running: win.connecting && !win.lobby && win.calls.callState === ""
        onTriggered: win.connecting = false
    }
    /// Teams' auto-mute (shouldParticipantBeMuted): the meeting already
    /// has preJoinAutoMuteParticipantThreshold (4) people, so your mic goes
    /// off once and the mic switch says why ("There are already {n}
    /// people in the meeting. We have muted your mic.").
    property int autoMuteThreshold: 4
    property bool autoMuted: false
    property int presentCount: 0
    /// Teams enables Join now only while you're online.
    property bool online: true
    Timer {
        interval: 2000; repeat: true; triggeredOnStart: true
        running: win.visible
        onTriggered: win.online = win.calls.networkOnline()
    }
    /// Teams' audio choices: "computer", "room" or "none" (Don't use audio).
    property string audio: "computer"
    /// The audio choices fill the preview's height (Teams, measured
    /// 2026-11-15): unselected choices are 41 tall under Computer audio's
    /// devices, else 44.7.
    readonly property real otherCardHeight: audio === "computer" ? (compactLayout ? 43 : 41) : 44.7
    /// Teams' room devices (Backend::room_devices): {devices, select,
    /// suggest}.
    property var rooms: ({ devices: [], select: null, suggest: false })
    /// The room Room audio joins with (a connected room device), or null.
    property var room: null
    /// Teams' "(suggested)": a room device it knows was found.
    readonly property bool roomSuggested: !!rooms.select || rooms.suggest
    /// Teams' BYOD pick: Room audio with that device, its speaker and
    /// microphone (and camera) chosen at once.
    function pickRoom(d) {
        room = d
        audio = "room"
        if (!d) return
        settingsBackend.setSetting("speakerDevice", d.speaker)
        settingsBackend.setSetting("micDevice", d.microphone)
        if (d.camera) settingsBackend.setSetting("cameraDevice", d.camera)
    }
    signal roomPickerOpenForTest()
    function roomPickerForTest() { roomPickerOpenForTest() }
    /// The split Join now's menu (an event we present in), opened.
    signal joinMenuOpenForTest()
    function findRooms() {
        room = null
        try { rooms = JSON.parse(callBackend.roomDevices()) } catch (e) { rooms = { devices: [], select: null, suggest: false } }
        if (rooms.select && !backend.personalAccount) pickRoom(rooms.select)
        // Teams' Other Suggestions (the tenant's rooms) and Nearby.
        suggestedRooms = []; searchedRooms = []; roomQuery = ""
        callBackend.tenantRooms("")
        refreshNearby()
    }
    /// Teams' tenant rooms (api::rooms): Other Suggestions, and the rooms
    /// found for what's typed in "Search for a room" (`roomQuery`).
    property var suggestedRooms: []
    property var searchedRooms: []
    property string roomQuery: ""
    /// Teams' Nearby: Teams Rooms heard over Bluetooth while Room audio is
    /// open, and the Bluetooth state its hint follows.
    property var nearby: ({ supported: false, radioOn: false, rooms: [] })
    function refreshNearby() {
        try { nearby = JSON.parse(callBackend.nearbyRooms(win.visible && audio === "room")) } catch (e) {}
    }
    Timer { interval: 2000; repeat: true; running: win.visible && win.audio === "room"; onTriggered: win.refreshNearby() }
    onAudioChanged: refreshNearby()
    Connections {
        target: callBackend
        function onTenantRoomsReady(query, json) {
            let list = []
            try { list = JSON.parse(json) } catch (e) {}
            if (!query) win.suggestedRooms = list
            else if (query.trim() === win.roomQuery.trim()) win.searchedRooms = list
        }
    }
    /// Teams' search: 300 ms after typing stops.
    Timer { id: roomSearchDebounce; interval: 300; onTriggered: if (win.roomQuery.trim()) callBackend.tenantRooms(win.roomQuery.trim()) }
    function searchRooms(text) {
        if (text === roomQuery) return
        roomQuery = text
        searchedRooms = []
        if (text.trim()) roomSearchDebounce.restart()
    }
    /// Pick a tenant room (Teams' RoomAudio with a room participant to add
    /// once joined); `code`: its Bluetooth validation code, if heard.
    function pickTenantRoom(r, isNearby) {
        room = { label: r.name, mri: r.mri, code: r.code === undefined || r.code === null ? -1 : r.code, nearby: !!isNearby }
        audio = "room"
    }
    /// Held in the meeting's lobby (Teams' InLobby pre-join state): the
    /// title says someone will let you in, Join now and the audio choices
    /// are disabled; the mic and camera switches still work.
    property bool lobby: false
    /// High contrast in the lobby: Teams 26334 fills the options you
    /// didn't choose #3FF23F (its disabled colour), border and all, with
    /// black labels (s40, 2026-12-19).
    readonly property bool hcLobby: theme.highContrast && lobby
    /// Teams 26334's pre-join (s40, 2026-12-19, without a theme): the page
    /// #F5F5F5 (Dark #1F1F1F) and its cards, the account card, the video
    /// panel and the audio options, #FFFFFF (Dark #292929, with #525252
    /// edges). The app's panes and surfaces are a step darker in Dark
    /// (#1A1A1A and #1F1F1F).
    readonly property color pageFill: theme.pick("#F5F5F5", "#1F1F1F", "#000000")
    readonly property color cardFill: theme.pick("#FFFFFF", "#292929", "#000000")
    /// The audio options' radios: their ring 23.17 in from the card's edge,
    /// the label 55.17 (Teams 26334's, s40 at 1184 and 1008: ring from 653
    /// and label at 685.17 on a card at 630.17).
    readonly property real radioX: 23.17
    /// Someone is in the meeting (else Teams says "when the meeting
    /// starts").
    property bool presenterConnected: true
    property string userName: ""
    // Teams greets you by your first name ("Hi, OST." for OST Test 1).
    readonly property string firstName: userName.trim().split(/\s+/)[0] || userName
    /// Starting a meeting now (a channel's Meet now, measured on winpc
    /// 2026-11-09): Teams heads it "Microsoft Teams meeting" (here, OST's
    /// name) with the title in a field under it (prejoin-title-input:
    /// 270 x 32, 16/20 medium, "Meeting in \"<channel>\"" to start with),
    /// and no time; Join now starts the meeting with that title.
    property bool meetNow: false
    /// The channel a Meet now starts in.
    property string meetChannel: ""
    /// A channel reply's Meet Now: the post whose thread the meeting goes
    /// in (TASK-0420), else empty.
    property string meetRoot: ""
    signal join(bool micOn, bool withAudio, bool cameraOn)
    signal cancelled()
    /// "Preview as Attendee" (a town hall's organizer or presenter).
    signal joinAsAttendee()
    /// A town hall we present in (Backend prejoin_event_json): Teams'
    /// split Join now (prejoin-join-button-event-etm, 96 + 26.67 wide)
    /// with "Join as Organizer" / "Join as Presenter" and "Preview as
    /// Attendee" (measured in Teams desktop 2026-11-18).
    readonly property var eventJoin: callBackend.prejoinEventJson ? JSON.parse(callBackend.prejoinEventJson) : null
    /// Opened from a link (TASK-0369) with no calendar event: the title
    /// and times come from the meeting once its call is preheated, as
    /// Teams' pre-join shows them.
    property bool titleFromDetails: false
    onTitleFromDetailsChanged: takeDetails()
    function takeDetails() {
        if (!win.visible) return
        // (Cleared for a new meeting: nothing of the last one stays.)
        if (!win.calls.prejoinInfoJson) {
            win.meetingType = ""; win.alertType = ""; win.meetingTheme = null
            win.prejoinPeople = { present: 0, organizers: 0, lobby: 0, people: [] }
            return
        }
        const i = JSON.parse(callBackend.prejoinInfoJson)
        if (win.titleFromDetails && i.title) win.subject = i.title
        if (!win.timesKnown) win.setTimes(i.start, i.end)
        win.meetingType = i.meetingType || ""
        win.meetingTheme = i.theme || null
        // (Join now was waiting for these: it goes on.)
        Qt.callLater(win.checksKnown)
        // (A refusal that asked for the consent keeps asking for it.)
        win.joinChecks = Object.assign({}, i.checks || {}, win.consentRefused ? { consent: true } : {})
        // The consent dialog open while its text was on its way: it shows
        // the text now.
        if (consentDialog.visible && consentDialog.status !== "")
            consentDialog.show(win.joinChecks.consentTitle || "", win.joinChecks.consentContent || "", false)
        win.alertType = i.alert || ""
        win.prejoinPeople = { present: i.present || 0, organizers: i.organizers || 0, lobby: i.lobby || 0, people: i.people || [] }
        // Teams mutes you once when the meeting already has its threshold
        // of people (not in the lobby or while joining).
        if (!win.autoMuted && !win.lobby && !win.connecting && (i.present || 0) >= win.autoMuteThreshold) {
            win.autoMuted = true
            win.presentCount = i.present
            if (win.micOn) { win.micOn = false; autoMuteTip.open() }
        }
    }
    Connections {
        target: callBackend
        function onPrejoinInfoJsonChanged() { win.takeDetails() }
    }
    /// The preheated meeting's type ("Scheduled", "Recurring", "MeetNow"…)
    /// and who's in it ({present, organizers, lobby, people}).
    property string meetingType: ""
    /// The meeting's theme (Teams Premium's meeting customization policy,
    /// TASK-0780: the organizer's default theme from the meeting's
    /// brandingInfo): {name, accent, light, dark, logoLight, logoDark,
    /// backgroundLight, backgroundDark}; light and dark are Teams' shades of
    /// the accent there (null: its own colours), the pictures file:// once
    /// fetched. null without a theme.
    property var meetingTheme: null
    // Teams draws it outside High contrast (its theme is the system's there).
    readonly property bool themed: !!meetingTheme && !theme.highContrast
    readonly property string themeLogo: !themed ? "" : theme.dark
        ? (meetingTheme.logoDark || meetingTheme.logoLight || "") : (meetingTheme.logoLight || meetingTheme.logoDark || "")
    readonly property string themeBackground: !themed ? "" : theme.dark
        ? (meetingTheme.backgroundDark || "") : (meetingTheme.backgroundLight || "")
    // Teams' shades of the theme's accent (FAST's adaptive colours on its
    // reference colour, meeting_palette.rs): Join now takes the accent fill,
    // the toggles, the chosen radio and the links the accent foreground.
    // Without them (ECS turned the theme's colours off) Teams' own colours.
    readonly property var shades: themed ? (theme.dark ? meetingTheme.dark : meetingTheme.light) || null : null
    readonly property color brand: shades ? shades.foregroundRest : theme.brand
    readonly property color brandFill: shades ? shades.fillRest : theme.brandFill
    readonly property color brandHover: shades ? shades.fillHover : theme.brandHover
    readonly property color brandForeground1: shades ? shades.foregroundRest : theme.brandForeground1
    /// A link's hover colour: the theme's accent foreground hover, or
    /// Fluent's colorBrandForegroundLinkHover in Teams 26334's own themes
    /// (#444791, Dark #9299F7, High contrast #FFFF00; read from its code,
    /// 2026-12-20, and live in Light, s40).
    readonly property color brandLinkHover: shades ? shades.foregroundHover : theme.pick("#444791", "#9299F7", "#FFFF00")
    readonly property color checkedFill: shades ? shades.foregroundRest : theme.checkedFill
    readonly property color brandOnFill: shades ? shades.onFill : "white"
    /// Teams' pre-join alert for the meeting (calling-app fO;
    /// meeting_options::prejoin_alert): "preventScreenCaptureAudioOnly",
    /// "watermarkUnsupported", "watermarkAnonymous" or "".
    property string alertType: ""
    property var prejoinPeople: ({ present: 0, organizers: 0, lobby: 0, people: [] })
    /// Teams' meeting context under the title (TASK-0625): the date line
    /// and the participant summary, for Scheduled, Recurring and Broadcast
    /// meetings only (prejoinMeetingContextDetailsSupportedMeetingTypes),
    /// 5 s after the pre-join opens (prejoinMeetingContextDetailsDelayInMs).
    property bool contextShown: false
    Timer { id: contextDelay; interval: 5000; onTriggered: win.contextShown = true }
    // (A meeting from the calendar whose type the preheat didn't tell: its
    // times make it a scheduled one.)
    readonly property bool contextType: meetingType === "" ? timesKnown : ["Scheduled", "Recurring", "Broadcast"].indexOf(meetingType) >= 0
    /// Teams' participant summary (hW): the organizer counted apart;
    /// "Organizer joined", "1 other joined", "{n} others joined", "over 99
    /// others joined", "Organizer +…"; nothing when nobody's there.
    readonly property string participantSummary: {
        const org = Math.max(0, prejoinPeople.organizers || 0)
        const others = Math.max(0, (prejoinPeople.present || 0) - (org > 0 ? 1 : 0))
        if (others === 0 && org === 0) return ""
        if (others === 0) return qsTr("Organizer joined")
        const s = others === 1 ? qsTr("1 other joined") : others > 99 ? qsTr("over 99 others joined") : qsTr("%1 others joined").arg(others)
        return org > 0 ? qsTr("Organizer +%1").arg(s) : s
    }
    /// Leave the lobby (Cancel, Escape).
    signal leaveLobby()
    /// The service ended the join (denied from the lobby, or nobody let us
    /// in): Teams turns this window into its retry screen.
    property string retryReason: ""
    signal rejoin()

    // Teams' lobby chat for people waiting (measured on winpc 2026-11-11):
    // once an organizer has written, "Lobby chat" (a secondary button with
    // the chat glyph) follows Join now, and the Lobby pane opens at the
    // right (360 wide: "Lobby" 18/700 in a 58 header with Close, a #F0F0F0
    // banner "Only organizers and people in the lobby can view these
    // messages." 12/17 between 0.67 #E0E0E0 lines, padding 5 16, then the
    // messages from "Meeting Organizer"); the rest centres in what's left.
    readonly property var lobbyMessages: {
        if (!lobby || !callBackend.callLobbyThread) return []
        const all = chatBackend.threadWindowsJson ? JSON.parse(chatBackend.threadWindowsJson) : {}
        return (all["win:" + callBackend.callLobbyThread] || []).filter(m => m.kind === "message" && !m.mine)
            .map(m => Object.assign({}, m, { sender: qsTr("Meeting Organizer"), sender_mri: "" }))
    }
    property bool lobbyPaneOpen: false
    readonly property real lobbyPaneW: lobbyPaneOpen && lobby ? 360 : 0
    /// Teams' effects picker under the camera panel ("Video effects"), and
    /// its "More video effects" pane at the right (instead of the lobby's).
    property bool effectsOpen: false
    property bool effectsPaneOpen: false
    /// The pane's kind: "effects" (More video effects) or "avatars"
    /// (Teams' pre-join "Avatars" pane, from More avatar settings).
    property string effectsPaneKind: "effects"
    // Teams' avatars (TASK-0140): with its Avatars app the effects button
    // is "Effects and avatars" and the picker has the tabs Video effects |
    // Avatars (Video effects while your camera is on, else Avatars; it
    // follows the camera). On the Avatars tab with your camera off the
    // avatar is the camera: the panel previews your avatar ("Select an
    // avatar" until you choose one), and you join with it as your video.
    readonly property bool avatarsOffered: !!avatarHost.app.url
    /// Your video effects (read through this, qualified).
    readonly property var fx: videoEffects
    property string pickerTab: "effects"
    readonly property bool avatarsShown: visible && effectsOpen && avatarsOffered && pickerTab === "avatars"
    onAvatarsShownChanged: {
        videoEffects.avatarViews += avatarsShown ? 1 : -1
        if (avatarsShown && !cameraOn && !videoEffects.avatarCamera) videoEffects.setAvatarCamera(true)
    }
    /// The avatar is previewed in the camera panel.
    readonly property bool avatarPreview: visible && !cameraOn && avatarsOffered && videoEffects.avatarCamera && !!videoEffects.avatarId
    onAvatarPreviewChanged: if (!cameraOn) callBackend.setCameraPreview(avatarPreview)
    onEffectsPaneOpenChanged: if (effectsPaneOpen) lobbyPaneOpen = false
    onLobbyPaneOpenChanged: if (lobbyPaneOpen) effectsPaneOpen = false
    readonly property real sidePaneW: lobbyPaneW > 0 ? lobbyPaneW : effectsPaneOpen ? 360 : 0
    // Teams opens the pane when the first message arrives.
    onLobbyMessagesChanged: if (lobbyMessages.length > 0 && !lobbySeen) { lobbySeen = true; lobbyPaneOpen = true }
    property bool lobbySeen: false
    // (Held in the lobby: no longer connecting.)
    onLobbyChanged: if (!lobby) { lobbyPaneOpen = false; lobbySeen = false } else connecting = false
    property string lobbyChatOpen: ""
    Connections {
        target: callBackend
        function onCallLobbyThreadChanged() {
            if (!win.lobby) return
            if (win.lobbyChatOpen) chatBackend.closeChatWindow(win.lobbyChatOpen)
            win.lobbyChatOpen = callBackend.callLobbyThread
            if (win.lobbyChatOpen) chatBackend.openChatWindow(win.lobbyChatOpen)
        }
    }
    /// Teams 26334's two wide layouts (testpc2, 2026-12-12, read at 1008,
    /// 1012, 1020, 1024, 1040 ... 1184 wide): from 1024 the large one (a
    /// 20/28 heading; the preview 509 and the audio column 449 wide, 16
    /// apart, centred); below it the compact one (a 16/22 heading; the two
    /// columns share the width less 20 a side, at most 974, 8 apart, the
    /// preview 2 wider).
    readonly property bool compactLayout: contentItem.width - sidePaneW < 1024
    readonly property real columnsW: compactLayout ? Math.min(974, contentItem.width - sidePaneW - 40) : 974
    readonly property real previewW: compactLayout ? (columnsW - 8) / 2 + 1 : 509
    readonly property real audioW: compactLayout ? (columnsW - 8) / 2 - 1 : 449
    /// Both columns are as tall as the preview: its video 16:9 over the 44
    /// tall bar (331 at 509 wide, 315 at 481).
    readonly property real columnH: Math.ceil(previewW * 9 / 16) + 44
    /// The block (the logo down to the buttons) is centred under the title
    /// row and any banner: 564 tall in the large layout, 542 in the compact
    /// one, at least 31 (25) under them (Teams, read at 650, 692, 712 and
    /// 800 tall).
    readonly property real blockTop: {
        const t0 = 32 + bannerHeight
        return t0 + Math.max(compactLayout || !meetNow ? 25 : 31, (contentItem.height - t0 - blockH) / 2)
    }
    /// The block's height: Meet now's 564 (compact 542); a scheduled
    /// meeting's, with no title field, 550 (528) (Teams 26334, read at 650,
    /// 712 and 800 tall under the account card, 2026-12-12).
    readonly property real blockH: (meetNow ? (compactLayout ? 542 : 564) : (compactLayout ? 528 : 550)) - noLogoCut
    /// High contrast: Teams draws no logo at all there, for any meeting
    /// (a theme's or its own), and closes the block up, still centred
    /// (Teams 26334.1703.5459.7547, 1184 and 1008 wide):
    /// - with a theme its title and panels sat 28.2-28.5 higher (s36, s37;
    ///   TASK-0884): the block 57 shorter, the heading 2 under its top;
    /// - without one they sat 30.5 higher (s40, s42; TASK-0905), half a
    ///   pixel of it the 1 px window frame (the content 1 in, 3 shorter):
    ///   the panels 30 higher is the block 60 shorter, the logo's 59 and
    ///   1 more, and the heading 1 over where the logo's gap ended.
    readonly property bool noLogo: theme.highContrast
    readonly property real noLogoCut: !noLogo ? 0 : meetingTheme ? logoBlockH - 2 : logoBlockH + 1
    /// The heading's place in the closed-up block (see noLogoCut).
    readonly property real noLogoHeadingShift: !noLogo ? 0 : meetingTheme ? 2 : -1
    /// The logo and the gaps under it down to the heading: 40 + 6 + 7 + 6
    /// (Meet now's large layout 13 for the 7).
    readonly property real logoBlockH: 40 + 6 + (meetNow && !compactLayout ? 13 : 7) + 6
    /// Computer audio's header (its label centred in it) and the device
    /// rows under it: 52 and 139 large, 68 and 105 compact (Teams).
    readonly property real audioHeaderH: compactLayout ? 68 : 52
    /// The header column's top: under the account card when it shows,
    /// else the centred block's top; the panels follow it.
    /// The narrow layout's top: under the account card when it shows.
    readonly property real narrowTop: accountCard.visible ? accountCard.y + accountCard.height : 32 + bannerHeight
    readonly property real headerTop: {
        if (!accountCard.visible) return blockTop
        // Under the account card the block is centred below it, at least 25
        // under it (Teams 26334).
        const t0 = accountCard.y + accountCard.height
        return t0 + Math.max(25, (contentItem.height - t0 - blockH) / 2)
    }

    width: 1280; height: 680
    // (Teams' pre-join reflows below 720, down to its 374 wide window: TASK-0625.)
    minimumWidth: 374; minimumHeight: 640
    /// Teams' reflow: below 720 the pre-join stacks (isMinWidthBreakpointAtLeast720).
    /// (The space beside a side pane counts: the effects or lobby pane
    /// leaving under 720 stacks the content too.)
    readonly property bool narrow: contentItem.width - sidePaneW < 720
    /// The side pane's width the narrow layout leaves free beside it: the
    /// whole pane while that leaves the narrow minimum (374), else none (the
    /// pane then lies over the content rather than squeezing it to nothing).
    readonly property real reservedPaneW: contentItem.width - sidePaneW >= 374 ? sidePaneW : 0
    /// The narrow layout's content width (28 in from each side).
    readonly property real narrowW: contentItem.width - reservedPaneW - 56
    // The content scrolls when it's taller than the window (Teams' pre-join
    // scrolls, in either layout), by the wheel or the scroll bar: narrow,
    // down to "Need help?"; wide, down to the buttons.
    property real narrowScroll: 0
    readonly property real narrowScrollMax: narrow ? Math.max(0, helpLink.y + narrowScroll + helpLink.height + 16 - contentItem.height)
        : Math.max(0, buttonsRow.y + narrowScroll + buttonsRow.height + 16 - contentItem.height)
    onNarrowScrollMaxChanged: narrowScroll = Math.min(narrowScroll, narrowScrollMax)
    onNarrowChanged: narrowScroll = 0
    WheelHandler {
        enabled: win.narrowScrollMax > 0
        target: null
        onWheel: e => win.narrowScroll = Math.max(0, Math.min(win.narrowScrollMax, win.narrowScroll - e.angleDelta.y / 2))
    }
    QC.ScrollBar {
        visible: win.narrowScrollMax > 0
        orientation: Qt.Vertical
        anchors.right: parent.right
        y: titleRow.height; height: parent.height - titleRow.height
        size: (height) / (height + win.narrowScrollMax)
        position: win.narrowScroll / (height + win.narrowScrollMax)
        onPositionChanged: if (pressed) win.narrowScroll = position * (height + win.narrowScrollMax)
        policy: QC.ScrollBar.AlwaysOn
        z: 5
    }
    color: win.pageFill
    title: qsTr("Meeting join | %1").arg(subject)

    function openMeetNow(channel, subj, rootId) {
        fromLink = false; accountsDialog.close()
        companion = false; transfer = false
        meetNow = true; meetChannel = channel; meetRoot = rootId || ""; joinUrl = ""; subject = subj; createdSubject = subj
        applyCachedState(); audio = "computer"
        effectsOpen = false; effectsPaneOpen = false
        findRooms()
        // A meeting started now has no dial-in to look up yet.
        callBackend.checkPrejoinPhone("")
        show(); raise(); requestActivate()
        titleField.forceActiveFocus(); titleField.cursorPosition = titleField.text.length
    }
    /// The subject a Meet now was created with (its pre-join may rename it).
    property string createdSubject: ""
    /// Calendar's Meet now: the meeting exists (its link), so its pre-join
    /// preheats it as any meeting's (Teams' Meet now pre-join, measured on
    /// winpc 2026-11-27: "Microsoft Teams meeting" over the title field,
    /// no time, and Phone audio offered from the meeting's dial-in).
    function openMeetNowLink(url, subj) {
        fromLink = false; accountsDialog.close()
        companion = false; transfer = false
        meetNow = true; meetChannel = ""; meetRoot = ""; joinUrl = url; subject = subj; createdSubject = subj
        applyCachedState(); audio = "computer"
        effectsOpen = false; effectsPaneOpen = false
        retryReason = ""
        findRooms()
        callBackend.checkPrejoinPhone(url)
        show(); raise(); requestActivate()
        titleField.forceActiveFocus(); titleField.cursorPosition = titleField.text.length
    }
    signal narrowAudioMenuForTestSignal(bool open)
    function narrowAudioMenuForTest(open) { narrowAudioMenuForTestSignal(open) }
    function changeAccountForTest(on) { if (on) accountsDialog.open(); else accountsDialog.close() }
    /// Opened from a meeting link (Teams free's "Meeting join" window):
    /// the account card at the top, with Change (`accountCard`).
    property bool fromLink: false
    /// Teams' companion selection (TASK-0408): this account is in the
    /// meeting on another device, so the window asks "How would you like
    /// to join on this device?" instead (CompanionSelection.qml). Teams
    /// preheats only an intent opened with its pre-join (showPrejoin, which
    /// the companion selection turns off), so nothing is preheated while
    /// it asks.
    property bool companion: false
    /// Its "Transfer to this device" led here (Teams' TransferPreJoin):
    /// Join now joins with the audio chosen, then our other devices leave.
    property bool transfer: false
    function openFor(url, subj, start, end) {
        meetNow = false; meetChannel = ""; meetRoot = ""; titleFromDetails = false; fromLink = false
        accountsDialog.close()
        joinUrl = url; subject = subj
        startTime = start ? new Date(start) : new Date()
        endTime = end ? new Date(end) : new Date()
        timesKnown = !!start && !!end
        companion = win.calls.inMeetingElsewhere(url)
        applyCachedState(); audio = "computer"
        effectsOpen = false; effectsPaneOpen = false
        retryReason = ""
        transfer = false
        if (!companion) {
            findRooms()
            callBackend.checkPrejoinPhone(url)
        }
        show(); raise(); requestActivate()
    }
    /// Add this device: joined at once without audio either way, the
    /// camera off; the other device stays in (Teams' joinContentOnly; the
    /// call's media starts held, so no sound goes either way).
    function addThisDevice() {
        companion = false
        micOn = false; audio = "none"; cameraOn = false
        win.close()
        win.join(false, false, false)
    }
    /// Transfer to this device: Teams' TransferPreJoin, the ordinary
    /// pre-join (its Phone audio offered from the meeting, as any pre-join).
    function transferToThisDevice() {
        companion = false
        transfer = true
        findRooms()
        callBackend.checkPrejoinPhone(joinUrl)
    }
    /// Teams' PSTN state for this meeting before joining
    /// (Backend::check_prejoin_phone): checked, then available.
    readonly property var phoneState: callBackend.prejoinPhoneJson ? JSON.parse(callBackend.prejoinPhoneJson) : ({ checked: false, available: false })
    readonly property bool phoneChecked: !!phoneState.checked
    readonly property bool phoneAvailable: !!phoneState.available
    // Teams keeps your last audio choice (prejoinScreenSelectedAudio):
    // Phone audio comes back once the meeting is known to offer it.
    onPhoneAvailableChanged: if (phoneAvailable && audio === "computer" && settingsBackend.setting("prejoinAudio") === "phone") audio = "phone"
    // Teams' Join now: the state allows joining (not held in the lobby,
    // not already connecting), an audio choice is made (a room picked for
    // Room audio), and you're online.
    readonly property bool canJoin: !lobby && !connecting && online && (audio !== "room" || !!room)
    // Teams names the devices in use (the system's default by its own
    // name), as their pickers do.
    property int devicesRev: 0
    readonly property var audioDevices: { devicesRev; try { return JSON.parse(callBackend.audioDevices()) } catch (e) { return {} } }
    // (A saved device that isn't connected: the one in use, the default.)
    readonly property string mic: { devicesRev; const v = settingsBackend.setting("micDevice"); return v && v !== "default" && (audioDevices.inputs || []).indexOf(v) >= 0 ? v : audioDevices.defaultInput || qsTr("Default microphone") }
    readonly property string speaker: { devicesRev; const v = settingsBackend.setting("speakerDevice"); return v && v !== "default" && (audioDevices.outputs || []).indexOf(v) >= 0 ? v : audioDevices.defaultOutput || qsTr("Default speaker") }
    /// More audio settings (the device flyouts): Settings ▸ Devices.
    signal moreAudioSettings()
    /// The camera flyout's "More video settings": Settings ▸ Devices.
    signal moreVideoSettings()

    // (Not while the branding note is open: Escape closes just the note.)
    Shortcut { sequence: "Escape"; enabled: !brandNote.opened; onActivated: win.cancel() }
    /// Join now.
    /// What the meeting asks before it lets us in (TASK-0625: the preheat's
    /// {captcha, consent, consentTitle, consentContent, otpIdentity}), and
    /// what's answered so far for this pre-join.
    property var joinChecks: ({})
    property bool consentGiven: false
    /// Teams' dialog manager: Join now stops while the pre-meeting consent
    /// (first) or a CAPTCHA is required, and goes on once both are
    /// answered (calling-app vH). A CAPTCHA asked again after a failed
    /// one (isCaptchaEnabledOnRetry) counts too.
    property bool captchaRequired: false
    /// The meeting refused a join for want of the consent (consentRequired).
    property bool consentRefused: false
    /// The join the checks stopped was Preview as Attendee (else Join now).
    property bool attendeeAfterChecks: false
    /// The checks answered: on with the join they stopped.
    /// Join now (or the preview) pressed before the preheat said what the
    /// meeting asks: Connecting until it does (or a few seconds pass),
    /// then on through the checks. True while waiting.
    property bool waitingForChecks: false
    function awaitChecks(attendee) {
        // (Not in another call: Join now leaves that case as it was.)
        if (win.waitingForChecks || win.meetNow || !win.joinUrl || win.calls.prejoinInfoJson || checksWait.expired
                || win.calls.callState !== "") return false
        win.waitingForChecks = true
        win.attendeeAfterChecks = attendee
        win.connecting = true
        checksWait.expired = false
        checksWait.restart()
        return true
    }
    function checksKnown() {
        if (!win.waitingForChecks) return
        win.waitingForChecks = false
        checksWait.stop()
        win.connecting = false
        win.continueAfterChecks()
        checksWait.expired = false
    }
    Timer {
        id: checksWait
        interval: 8000
        // (Waited long enough: the join goes on without the details.)
        property bool expired: false
        onTriggered: { checksWait.expired = true; win.checksKnown() }
    }
    function continueAfterChecks() {
        if (win.attendeeAfterChecks) win.previewAsAttendee()
        else win.joinNow()
    }
    function checksPending() {
        if (win.joinChecks.consent && !win.consentGiven) {
            consentDialog.show(win.joinChecks.consentTitle || "", win.joinChecks.consentContent || "", !win.calls.prejoinInfoJson)
            return true
        }
        if ((win.joinChecks.captcha || win.captchaRequired) && !win.captchaAnswered) {
            captchaDialog.show("Visual")
            return true
        }
        return false
    }
    property bool captchaAnswered: false
    /// The join was refused for the meeting's checks: the pre-join again,
    /// asking for them (Teams' isCaptchaEnabledOnRetry; the consent).
    function retryChecks(reason) {
        win.connecting = false
        // (The refused call is over: its "ended" doesn't block the retry.)
        if (win.calls.callState === "ended") win.calls.callState = ""
        win.show(); win.raise(); win.requestActivate()
        if (reason === "captchaRequired") { win.captchaRequired = true; win.captchaAnswered = false }
        else { win.consentRefused = true; win.joinChecks = Object.assign({}, win.joinChecks, { consent: true }); win.consentGiven = false }
        win.checksPending()
    }
    /// The harness's --prejoin-review=consent.
    function consentDialogForTest(): PreMeetingConsentDialog { return consentDialog }
    PreMeetingConsentDialog {
        id: consentDialog
        th: win.th
        core: win.core
        onAccepted: { win.consentGiven = true; win.calls.setPrejoinAnswers("", true); win.continueAfterChecks() }
        // (Declining or closing it leaves the pre-join as it was.)
    }
    CaptchaDialog {
        id: captchaDialog
        th: win.th
        calls: win.calls
        onSubmit: solution => { win.captchaAnswered = true; win.calls.setPrejoinAnswers(solution, win.consentGiven); win.continueAfterChecks() }
    }
    function joinNow() {
        if (!win.canJoin) return
        if (win.awaitChecks(false)) return
        if (win.checksPending()) { win.attendeeAfterChecks = false; return }
        if (win.audio === "computer" || win.audio === "phone") settingsBackend.setSetting("prejoinAudio", win.audio)
        // Teams caches the camera's state, and the mic's when you switched it.
        win.settings.setSetting("prejoinVideoState", win.cameraOn ? "true" : "false")
        if (win.micToggled) win.settings.setSetting("prejoinMicState", win.micOn ? "true" : "false")
        autoMuteTip.hide()
        win.effectsOpen = false
        // In another call, OST doesn't hold it to join (the join does
        // nothing, as before): no Connecting, whose Cancel would hang that
        // call up.
        const otherCall = win.calls.callState !== ""
        if (otherCall) win.close()
        else { win.connecting = true; cancelButton.forceActiveFocus() }
        // Teams joins with the computer's audio only for Computer audio or a
        // connected room device; a tenant room brings its own (added once in
        // the meeting).
        const computer = win.audio === "computer" || (win.audio === "room" && !!win.room && !!win.room.speaker)
        // An avatar chosen: you join with it as your video (Teams); none:
        // your camera stays the camera.
        const avatar = win.avatarsOffered && videoEffects.avatarCamera && !!videoEffects.avatarId
        if (videoEffects.avatarCamera && !videoEffects.avatarId) videoEffects.setAvatarCamera(false)
        win.join(computer && win.micOn, computer, !win.videoPolicyOff && (win.cameraOn || avatar))
    }
    /// Preview as Attendee: Connecting too, until the call connects.
    function previewAsAttendee() {
        if (!win.canJoin) return
        // (The meeting's checks first, then the preview: Teams' dialog
        // manager stops either join.)
        if (win.awaitChecks(true)) return
        if (win.checksPending()) { win.attendeeAfterChecks = true; return }
        win.settings.setSetting("prejoinVideoState", win.cameraOn ? "true" : "false")
        autoMuteTip.hide()
        win.effectsOpen = false
        // (In another call: as Join now.)
        const otherCall = win.calls.callState !== ""
        if (otherCall) win.close()
        else { win.connecting = true; cancelButton.forceActiveFocus() }
        win.joinAsAttendee()
    }
    /// Cancel's stop is under way: the call state it ends doesn't finish
    /// Connecting by itself.
    property bool stopping: false
    /// Stop the join while still Connecting, so the call view never shows
    /// the cancelled join (window.prejoinConnecting holds it hidden).
    function stopWhileConnecting() {
        win.stopping = true
        win.stopJoining()
        win.stopping = false
    }
    function cancel() {
        // (Still waiting for the meeting's checks: nothing was placed, so
        // there's nothing to stop.)
        if (win.waitingForChecks) { win.waitingForChecks = false; checksWait.stop(); win.connecting = false }
        // (Connecting: Teams stops the call it's placing.)
        const joining = win.connecting
        if (joining && !win.lobby) win.stopWhileConnecting()
        win.connecting = false
        win.close()
        if (win.lobby) win.leaveLobby(); else if (!joining) win.cancelled()
    }
    /// The call connected (or failed): the pre-join goes, as Teams' turns
    /// into the meeting.
    // Closing the window while connecting is Cancel.
    onClosing: {
        // (A join still waiting for the meeting's checks goes with it.)
        if (waitingForChecks) { waitingForChecks = false; checksWait.stop(); connecting = false }
        if (connecting) { stopWhileConnecting(); connecting = false }
    }
    function finishConnecting() {
        if (!connecting || stopping) return
        connecting = false
        close()
    }
    onCameraOnChanged: {
        // Your camera on: your camera again, not the avatar ("To enable
        // avatars, turn off camera").
        if (cameraOn && videoEffects.avatarCamera) { callBackend.setCameraPreview(false); videoEffects.setAvatarCamera(false) }
        pickerTab = cameraOn || !avatarsOffered ? "effects" : "avatars"
        if (cameraOn && !callBackend.setCameraPreview(true)) { cameraOn = false; win.cameraRefused() }
        else if (!cameraOn) callBackend.setCameraPreview(avatarPreview)
        // (On: allowed again, the coachmark goes.)
        if (win.cameraOn) { win.cameraBlocked = ""; cameraCoachmark.close() }
    }
    // The camera is free again for the call (or for nobody) once we go
    // (closed by the time setCameraPreview returns). Shown again for the
    // lobby with the camera on: your preview again, as Teams.
    onVisibleChanged: {
        // The device rows name what's in use now.
        if (visible) devicesRev++
        // (The meeting context waits its 5 s again each time.)
        if (visible) { contextShown = false; contextDelay.restart() } else contextDelay.stop()
        if (!visible && (cameraOn || avatarPreview)) callBackend.setCameraPreview(false)
        else if (visible && cameraOn && !callBackend.setCameraPreview(true)) { cameraOn = false; win.cameraRefused() }
        if (!visible) cameraCoachmark.close()
        // Bluetooth room discovery stops with the pre-join screen.
        if (!visible) callBackend.nearbyRooms(false)
    }
    // The page (Teams 26334: #F5F5F5, Dark #1F1F1F; s40, s42).
    Rectangle { anchors.fill: parent; color: win.pageFill }
    // A meeting theme's background picture behind the page (TASK-0780), as
    // Teams' calling-screen-background (read live 2026-12-17/18, 26304 and
    // 26334): the picture covers the page (cover, centred) under a gradient
    // to clear at 70%, from rgb(240, 240, 240) in Light and rgb(20, 20, 20)
    // in Dark (TASK-0884), and the footer band below keeps the background's
    // own colour (#F5F5F5, #1F1F1F). High contrast has no theme.
    Image {
        anchors.fill: parent
        visible: !!win.themeBackground
        source: win.themeBackground
        fillMode: Image.PreserveAspectCrop; smooth: true; asynchronous: true
    }
    Rectangle {
        id: themeShade
        anchors.fill: parent
        visible: !!win.themeBackground
        readonly property real tone: theme.dark ? 20 / 255 : 240 / 255
        gradient: Gradient {
            GradientStop { position: 0; color: Qt.rgba(themeShade.tone, themeShade.tone, themeShade.tone, 1) }
            GradientStop { position: 0.7; color: Qt.rgba(themeShade.tone, themeShade.tone, themeShade.tone, 0) }
        }
    }
    Rectangle {
        anchors.bottom: parent.bottom
        width: parent.width; height: 36
        visible: !!win.themeBackground && !win.narrow
        color: theme.pick("#F5F5F5", "#1F1F1F", "#000000")
    }

    // Teams' child-window title row: "Meeting join | <title>" and Settings
    // and more (Pin window on top, Zoom, Report a problem; Teams 26304 on
    // winpc, 2026-11-29). The page's places below are Teams' page places,
    // which count this row.
    property bool pinned: false
    flags: Qt.Window | (pinned ? Qt.WindowStaysOnTopHint : 0)
    readonly property Item titleRowForTest: titleRow
    /// The branding disclaimer's button and note, for the live checks
    /// (TASK-0884).
    readonly property Item brandInfoForTest: brandInfo
    readonly property QtObject brandNoteForTest: brandNote
    /// The other-device banner under the title row, and the meeting's
    /// alert under it, push the page down.
    readonly property real bannerHeight: titleRow.height - 32 + alertBar.height
    readonly property Item titleBoxForTest: titleBox
    ChildWindowTitleBar {
        id: titleRow
        meetingTitle: true
        z: 3
        title: win.title
        pinned: win.pinned
        onTogglePin: win.pinned = !win.pinned
    }
    // Teams' pre-join alert (PreJoinAlertSlot, the page's first child, full
    // width; a Fluent MessageBar, intent warning, its filled warning glyph)
    // where the meeting protects its video in a way OST can't keep:
    // Prevent screen capture, or a watermark (TASK-0625). Its look is
    // Fluent's warning MessageBar; not seen live (the test tenant has no
    // Teams Premium meetings).
    Rectangle {
        id: alertBar
        visible: win.alertType !== "" && !win.lobby
        y: titleRow.height
        width: parent.width - win.sidePaneW
        height: visible ? Math.max(36, alertText.implicitHeight + 16) : 0
        color: theme.pick("#FDF6F3", "#4A1504", "#000000")
        border.width: 1; border.color: theme.pick("#F4BFAB", "#8A3302", "#FFFFFF")
        z: 2
        FluentIcon {
            x: 12; y: 8; size: 20
            name: "warning-20-filled"
            color: theme.pick("#DA3B01", "#E9835E", "#FFFFFF")
        }
        Text {
            id: alertText
            x: 40; y: 8; width: parent.width - 52
            wrapMode: Text.Wrap
            textFormat: Text.StyledText
            linkColor: win.brandForeground1
            font.family: theme.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
            color: theme.text
            text: {
                switch (win.alertType) {
                // (With its Learn more link: ECS
                // preventScreenCaptureLearnMoreLink.)
                case "preventScreenCaptureAudioOnly":
                    return theme.esc(qsTr("This Teams platform doesn't have protection against screenshots, so video will be turned off."))
                        + " <a href=\"https://support.microsoft.com/en-us/office/prevent-screen-captures-in-microsoft-teams-meetings-e0ebf537-79df-4489-8aaa-1d5c6670b1a8\">" + theme.esc(qsTr("Learn more")) + "</a>"
                case "watermarkUnsupported":
                    return theme.esc(qsTr("You won't see meeting video. A watermark will be applied, which isn't supported on the Teams platform you're using."))
                case "watermarkAnonymous":
                    return theme.esc(qsTr("You'll only have audio for this meeting. Video is protected by a watermark, which isn't supported for people who aren't signed in."))
                }
                return ""
            }
            onLinkActivated: link => win.core.openExternal(link)
            HoverHandler { cursorShape: alertText.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
            Accessible.role: Accessible.AlertMessage
            Accessible.name: win.th.plain(alertText.text)
        }
    }
    function alertBarForTest() { return alertBar }
    function cameraCoachmarkForTest() { return { visible: cameraCoachmark.visible, blocked: win.cameraBlocked, detail: win.cameraBlockedDetail, openSettings: win.settings.hasOsSettings("camera") } }
    function autoMuteTipForTest() { return { visible: autoMuteTip.visible, text: autoMuteTip.text, parent: autoMuteTip.parent === micToggle ? "wide" : "narrow" } }

    // Teams free's account card, when a meeting link opened the pre-join
    // (Teams 26304, a teams.live.com/meet link clicked in a chat, testpc2
    // 2026-11-29): a card hanging from the top, centred (shadow4, radius 4
    // at the bottom), sized to its content: your picture (40) 13 in, your
    // name (14/20 semibold) and address (12/16) 12 after it, and "Change"
    // (12, brand, underlined) 12 after them and 13 from the right edge.
    // Change opens "Change account or org" (accountsDialog).
    FluentSurface {
        id: accountCard
        // Teams 26334 shows it for a scheduled meeting too (an invitee's,
        // opened from its calendar or a link; none for Meet now), as its
        // code's meetings-only rule says (testpc2, 2026-12-12).
        // (It stays in the lobby, its Change disabled: Teams 26334, s39.)
        visible: win.fromLink || (!win.meetNow && win.contextType)
        depth: 4; radius: 4
        color: win.cardFill
        // (Hanging from the title row, or the alert under it.)
        y: titleRow.height + alertBar.height - 4
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.horizontalCenterOffset: -(win.narrow ? win.reservedPaneW : win.sidePaneW) / 2
        width: 13 + 40 + 12 + Math.max(cardName.implicitWidth, cardMail.implicitWidth) + 12 + changeLink.implicitWidth + 13
        height: 66 + 4
        z: 2
        Avatar {
            x: 13; y: 4 + 12.5; size: 40
            name: backend.userName || "?"; photoId: "me"
        }
        Column {
            x: 65; y: 4 + 14
            Text { id: cardName; textFormat: Text.PlainText; text: backend.userName; font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: theme.text }
            Text { id: cardMail; textFormat: Text.PlainText; text: backend.userMail; font.family: theme.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: theme.text }
        }
        Text {
            id: changeLink
            x: parent.width - 13 - width; anchors.verticalCenter: parent.verticalCenter; anchors.verticalCenterOffset: 2 + 1
            text: qsTr("Change")
            font.family: theme.font; font.pixelSize: 12; font.underline: true
            // (High contrast: the system's link colour, yellow, as Teams'
            // Change; s36, 2026-12-18.)
            // (Light: #4F52B2, the links' colour, not the brand fill; s40
            // and s42, 2026-12-19.)
            color: win.lobby ? theme.disabled : theme.highContrast ? theme.hcLink : changeHover.hovered ? win.brandLinkHover : win.brandForeground1
            HoverHandler { id: changeHover; enabled: !win.lobby; cursorShape: Qt.PointingHandCursor }
            TapHandler { enabled: !win.lobby; onTapped: accountsDialog.open() }
            Accessible.role: Accessible.Link
            Accessible.name: qsTr("Change account or org")
            // (Disabled in the lobby for assistive technology too.)
            Accessible.onPressAction: if (!win.lobby) accountsDialog.open()
        }
    }
    // "Change account or org" (Teams 26304, 2026-11-29): a 440 x 540
    // dialog over the dimmed window, its title (24/32 bold) centred 51
    // down, the close button at the top right; the accounts on this device
    // (picture 40 at 88, the name and address 14/20 after it, 66 apart)
    // from 126; then "Add another account" (a brand circle of 40 with the
    // person-add glyph, the words 14/20 semibold in brand) 399 down.
    // Teams also lists your work accounts and "or" / "Join without signing
    // in"; OST joins a Teams (free) meeting only with your personal
    // account and has no anonymous join, so they aren't offered.
    QC.Popup {
        id: accountsDialog
        parent: QC.Overlay.overlay
        modal: true; dim: true
        x: (win.contentItem.width - width) / 2; y: (win.contentItem.height - height) / 2
        width: 440; height: 540; padding: 0
        QC.Overlay.modal: Rectangle { color: theme.pick("#66000000", "#99000000", "#CC000000") }
        background: FluentSurface { depth: 64; radius: 8; color: theme.surface }
        property var accounts: []
        onOpened: {
            let others = []
            try { others = JSON.parse(backend.otherAccountsJson()) } catch (e) {}
            const me = { profile: "", me: true, name: backend.userName, upn: backend.userMail, personal: backend.personalAccount }
            // Only the accounts that can join it: a Teams (free) meeting
            // is joined with your personal account (a work account hands
            // its link to it).
            // (In the order they were added, as Teams lists them.)
            const can = others.filter(a => !!a.personal === !!backend.personalAccount)
            accounts = can.filter(a => a.before).concat([me], can.filter(a => !a.before))
        }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter; y: 51
            text: qsTr("Change account or org")
            font.family: theme.font; font.pixelSize: 24; font.weight: Font.Bold
            lineHeight: 32; lineHeightMode: Text.FixedHeight
            color: theme.text
            Accessible.role: Accessible.Heading; Accessible.name: text
        }
        BarButton {
            x: parent.width - 20 - width; y: 16
            icon: "dismiss-20"; tip: qsTr("Close")
            onClicked: accountsDialog.close()
            Accessible.role: Accessible.Button; Accessible.name: tip
        }
        // (Many accounts scroll above Add another account.)
        Flickable {
            x: 76; y: 126; width: parent.width - 152; height: 399 - 8 - y
            contentHeight: acctCol.height
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            interactive: contentHeight > height
            QC.ScrollBar.vertical: QC.ScrollBar { policy: QC.ScrollBar.AsNeeded }
        Column {
            id: acctCol
            width: parent.width
            spacing: 0
            Repeater {
                model: accountsDialog.accounts
                Rectangle {
                    id: acct
                    required property var modelData
                    width: parent.width; height: 66; radius: 4
                    color: acctHover.hovered ? theme.rowHover : "transparent"
                    Avatar {
                        x: 12; anchors.verticalCenter: parent.verticalCenter; size: 40
                        name: acct.modelData.name || acct.modelData.upn || "?"
                        photoId: acct.modelData.me ? "me" : (acct.modelData.objectId || "")
                    }
                    Column {
                        x: 64; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 76
                        Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: acct.modelData.name || acct.modelData.upn; font.family: theme.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: theme.onFill(acct, theme.text) }
                        Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: acct.modelData.upn || ""; font.family: theme.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: theme.onFill(acct, theme.textSecondary) }
                    }
                    HoverHandler { id: acctHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler {
                        onTapped: {
                            accountsDialog.close()
                            if (acct.modelData.me) return
                            // That account's window joins it.
                            backend.openLinkInAccount(acct.modelData.profile, win.joinUrl)
                            win.cancel()
                        }
                    }
                    Accessible.role: Accessible.Button
                    Accessible.name: (acct.modelData.name || "") + " " + (acct.modelData.upn || "")
                }
            }
        }
        }
        Rectangle {
            id: addAccountRow
            x: 76; y: 399; width: parent.width - 152; height: 52; radius: 4
            color: addHover.hovered ? theme.rowHover : "transparent"
            Rectangle {
                x: 6; anchors.verticalCenter: parent.verticalCenter; width: 40; height: 40; radius: 20
                color: win.brandFill
                FluentIcon { anchors.centerIn: parent; name: "person-add-20"; size: 20; color: theme.onFill(parent, "white") }
            }
            Text {
                x: 58; anchors.verticalCenter: parent.verticalCenter
                text: qsTr("Add another account")
                font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold
                color: win.brand
            }
            HoverHandler { id: addHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { accountsDialog.close(); backend.addAccount() } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Add another account")
        }
    }

    // Teams' narrow header (below 720): the logo and the title on one
    // row, the meeting's details behind an info icon.
    Row {
        visible: win.narrow
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.horizontalCenterOffset: -win.reservedPaneW / 2
        y: win.narrowTop + 18 - win.narrowScroll
        spacing: 14
        // (A meeting theme's logo overhangs the same slot, as below; none
        // in High contrast with a theme.)
        Item {
            anchors.verticalCenter: parent.verticalCenter
            visible: !win.noLogo
            width: 40; height: 40
            Image {
                anchors.centerIn: parent
                source: win.themeLogo || "../assets/logo.png"
                width: win.themeLogo ? 44 : 40; height: width
                sourceSize: Qt.size(88, 88); fillMode: Image.PreserveAspectFit; smooth: true
            }
        }
        Text {
            anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, win.narrowW - 40 - 14 - 30)
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: win.connecting ? qsTr("Connecting") : win.lobby ? (win.presenterConnected ? qsTr("Hi, %1. Someone will let you in shortly.").arg(win.firstName) : qsTr("Hi, %1. Someone will let you in when the meeting starts.").arg(win.firstName)) : win.meetNow ? qsTr("OST meeting") : win.subject
            font.family: theme.font; font.pixelSize: 16; font.weight: Font.DemiBold
            color: theme.text
        }
        FluentIcon {
            visible: !win.meetNow && win.timesKnown
            anchors.verticalCenter: parent.verticalCenter
            name: "info-16"; size: 16; color: theme.textStrong
            HoverHandler { id: narrowInfoHover }
            QC.ToolTip.visible: narrowInfoHover.hovered
            QC.ToolTip.text: theme.fmtDate(win.startTime, "dddd, MMM d") + "  •  " + theme.time(win.startTime) + " – " + theme.time(win.endTime) + " " + theme.fmtDateTime(win.endTime, "t")
                             + (win.participantSummary.length > 0 ? "  •  " + win.participantSummary : "")
            Accessible.role: Accessible.Graphic
            Accessible.name: QC.ToolTip.text
        }
    }
    Column {
        visible: !win.narrow
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.horizontalCenterOffset: -win.sidePaneW / 2
        // (Under the account card when it shows.)
        y: win.headerTop - win.narrowScroll + win.noLogoHeadingShift
        spacing: 6
        // A meeting theme's logo is 44 x 44 in Teams' branded pre-join,
        // centred on the same 40 x 40 slot: it overhangs it by 2 all round
        // and the title stays put (read live 2026-12-17 at 1184 and 1008
        // wide; Teams' logo, title, panels and Join now all sat another
        // 1-2 px higher than OST's there, so that part isn't the theme's).
        Item {
            anchors.horizontalCenter: parent.horizontalCenter
            visible: !win.noLogo
            width: 40; height: 40
            Image {
                anchors.centerIn: parent
                source: win.themeLogo || "../assets/logo.png"
                width: win.themeLogo ? 44 : 40; height: width
                sourceSize: Qt.size(88, 88); fillMode: Image.PreserveAspectFit; smooth: true
            }
        }
        // The heading 65 under the logo's top for Meet now in the large
        // layout, 59 otherwise (Teams 26334).
        Item { visible: !win.noLogo; width: 1; height: win.meetNow && !win.compactLayout ? 13 : 7 }
        // The title, or in the lobby Teams' lobby text in its place.
        Text {
            id: headingText
            anchors.horizontalCenter: parent.horizontalCenter
            height: win.meetNow ? (win.compactLayout ? 22 : 28) : implicitHeight
            verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
            text: win.connecting ? qsTr("Connecting")
                : win.meetNow ? qsTr("OST meeting") : !win.lobby ? win.subject
                : win.presenterConnected ? qsTr("Hi, %1. Someone will let you in shortly.").arg(win.firstName)
                : qsTr("Hi, %1. Someone will let you in when the meeting starts.").arg(win.firstName)
            font.family: theme.font; font.pixelSize: win.compactLayout ? 16 : 20; font.weight: Font.DemiBold
            color: theme.text
            // (Room for the dots, so "Connecting" and its dots centre together.)
            rightPadding: win.connecting ? 22 : 0
            Row {
                visible: win.connecting
                x: parent.contentWidth + 4
                y: parent.baselineOffset - 4
                spacing: 3
                Repeater {
                    model: 3
                    Rectangle {
                        required property int index
                        width: 4; height: 4; radius: 2
                        color: win.brand
                        opacity: connectingDots.lit === index ? 1 : 0.35
                    }
                }
            }
        }
        // Connecting, and in the lobby: the meeting's title under it, in
        // the date line's place (Teams 26334's lobby: 37 under the heading's
        // top, compact 31; s39 2026-12-19). OST's 16 px heading is a pixel
        // taller than Teams' at compact (22, Teams 21), so the gap is kept
        // from the heading's top.
        Text {
            visible: win.connecting || win.lobby
            topPadding: win.lobby && !win.connecting ? (win.compactLayout ? 31 : 37) - headingText.height - 6 : 0
            anchors.horizontalCenter: parent.horizontalCenter
            textFormat: Text.PlainText
            text: win.subject
            font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold
            color: theme.textStrong
        }
        // Meet now: the meeting's title, to edit before joining. Teams'
        // Fluent Input (Teams 26304 on winpc, 2026-11-29): a white box
        // 301.33 x 33.33 (radius 4, a 0.67 NeutralStroke1 edge, #C7C7C7
        // under the pointer) 176.76 down, its text (16/500, padded 3) 270
        // wide 15.67 in; a 2 px brand line along its bottom while focused.
        Item {
            visible: win.meetNow && !win.connecting
            anchors.horizontalCenter: parent.horizontalCenter
            width: 302; height: visible ? 3 + 34 : 0
            Rectangle {
                id: titleBox
                y: 3; width: parent.width; height: 34; radius: 4
                color: theme.surface
                border.width: theme.highContrast ? 1 : 0.67
                border.color: titleHover.hovered && !titleField.activeFocus ? theme.strokeHover : theme.stroke
                clip: true
                HoverHandler { id: titleHover; cursorShape: Qt.IBeamCursor }
                TextInput {
                    id: titleField
                    x: 15.67; y: 1; width: 270; height: 32
                    leftPadding: 3; rightPadding: 3
                    verticalAlignment: TextInput.AlignVCenter
                    text: win.subject
                    onTextEdited: win.subject = text
                    font.family: theme.font; font.pixelSize: 16; font.weight: Font.Medium
                    color: theme.text
                    selectionColor: win.brand; selectedTextColor: theme.textOnBrand
                    clip: true
                    maximumLength: 256
                    Accessible.name: qsTr("Meeting title")
                }
                // Fluent's focus underline: inside the box's rounded bottom.
                Rectangle {
                    visible: titleField.activeFocus
                    anchors.bottom: parent.bottom
                    width: parent.width; height: 2
                    bottomLeftRadius: 4; bottomRightRadius: 4
                    color: win.brand
                }
            }
        }
        // Teams' meeting context (testpc2, 2026-12-09): "Tuesday, Dec 8 •
        // 7:32 PM – 9:02 PM PST", then " • " and the participant summary (a
        // button opening "In this meeting"), and a series' icon.
        Row {
            visible: !win.meetNow && !win.connecting && !win.lobby && win.contextShown && win.contextType && (win.timesKnown || win.participantSummary.length > 0)
            anchors.horizontalCenter: parent.horizontalCenter
            // (Teams 26334: its text 34 under the heading's, compact 30.)
            topPadding: win.compactLayout ? 2 : 3
            spacing: 0
            FluentIcon {
                visible: win.meetingType === "Recurring"
                anchors.verticalCenter: parent.verticalCenter
                name: "arrow-repeat-all-16"; size: 16; color: theme.textStrong
                HoverHandler { id: seriesHover }
                QC.ToolTip.visible: seriesHover.hovered
                QC.ToolTip.text: qsTr("This is an occurrence of a series.")
                Accessible.role: Accessible.Graphic
                Accessible.name: qsTr("This is an occurrence of a series.")
            }
            Item { visible: win.meetingType === "Recurring"; width: 6; height: 1 }
            Text {
                visible: win.timesKnown
                // Teams: "Friday, Nov 6 • 3:00 PM – 3:30 PM PST".
                textFormat: Text.PlainText
                text: theme.fmtDate(win.startTime, "dddd, MMM d") + "  •  " + theme.time(win.startTime) + " – " + theme.time(win.endTime) + " " + theme.fmtDateTime(win.endTime, "t")
                font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold
                color: theme.textStrong
            }
            Text {
                visible: win.timesKnown && win.participantSummary.length > 0
                textFormat: Text.PlainText
                text: "  •  "
                font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold
                color: theme.textStrong
            }
            Text {
                id: summaryText
                visible: win.participantSummary.length > 0
                textFormat: Text.PlainText
                text: win.participantSummary
                font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold
                font.underline: summaryHover.hovered
                color: theme.textStrong
                HoverHandler { id: summaryHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: participantsPopover.opened ? participantsPopover.close() : participantsPopover.open() }
                Accessible.role: Accessible.Button
                Accessible.name: text
                Accessible.onPressAction: participantsPopover.open()
                // Teams' "In this meeting" popover (enablePrejoinParticipantsPopover).
                QC.Popup {
                    id: participantsPopover
                    y: summaryText.height + 6
                    x: (summaryText.width - width) / 2
                    padding: 12
                    width: 260
                    background: FluentSurface { depth: 16; radius: 8; color: theme.surface }
                    contentItem: Column {
                        spacing: 8
                        Text {
                            textFormat: Text.PlainText
                            text: qsTr("In this meeting")
                            font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold
                            color: theme.text
                        }
                        Repeater {
                            model: win.prejoinPeople.people || []
                            Row {
                                required property var modelData
                                spacing: 8
                                Avatar { size: 24; name: modelData.name || ""; photoId: modelData.id || "" }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    width: 200; elide: Text.ElideRight
                                    textFormat: Text.PlainText
                                    text: modelData.name || ""
                                    font.family: win.th.font; font.pixelSize: 14
                                    color: win.th.text
                                }
                            }
                        }
                        Text {
                            visible: (win.prejoinPeople.lobby || 0) > 0
                            textFormat: Text.PlainText
                            text: qsTr("+%1 waiting in lobby").arg(win.prejoinPeople.lobby || 0)
                            font.family: theme.font; font.pixelSize: 12
                            color: theme.textSecondary
                        }
                    }
                }
            }
        }
    }

    // Teams' Connecting title (testpc2, 2026-12-09): "Connecting" and
    // three 4 px brand dots 3 apart on its baseline, one darker in turn.
    Timer {
        id: connectingDots
        property int lit: 0
        interval: 300; repeat: true
        running: win.connecting && win.visible
        onTriggered: lit = (lit + 1) % 3
    }
    // Teams' cards carry shadow 2 (0 0.8 1.8 0.13, 0 0.15 0.45 0.11, the
    // same in every theme), drawn under the panels.
    Repeater {
        model: win.narrow ? [] : [cameraPanel, computerCard, phoneCard, roomCard, noneCard]
        delegate: Item {
            id: cardShadow
            required property Item modelData
            readonly property bool inAudio: modelData !== cameraPanel
            visible: modelData.visible && panels.visible
            x: panels.x + (inAudio ? audioColumn.x : 0) + modelData.x
            y: panels.y + (inAudio ? audioColumn.y : 0) + modelData.y
            width: modelData.width; height: modelData.height
            RectangularShadow { anchors.fill: parent; radius: 4; offset.y: 0.8; blur: 1.8; color: Qt.rgba(0, 0, 0, 0.13) }
            RectangularShadow { anchors.fill: parent; radius: 4; offset.y: 0.15; blur: 0.45; color: Qt.rgba(0, 0, 0, 0.11) }
        }
    }
    Grid {
        id: panels
        // Below 720 the camera and the audio stack (Teams' reflow).
        columns: win.narrow ? 1 : 2
        rowSpacing: 9
        // Connecting: everything but Cancel is disabled.
        enabled: !win.connecting
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.horizontalCenterOffset: -(win.narrow ? win.reservedPaneW : win.sidePaneW) / 2
        // (Teams reflows rather than scales: the compact layout below 1024.)
        // The panels 152 under the logo's top (compact: 140) under Meet
        // now's field; a scheduled meeting's 132 (126), 73 (67) under its
        // heading (26334, read 2026-12-12).
        y: win.narrow ? win.narrowTop + 78 - win.narrowScroll : win.headerTop + (win.meetNow ? (win.compactLayout ? 140 : 152) : (win.compactLayout ? 126 : 132)) - win.noLogoCut - win.narrowScroll
        columnSpacing: win.compactLayout ? 8 : 16
        // Camera: off, or your live preview (Teams' prejoin-v2-video-
        // preview: mirrored, filling the panel above its bar, inside the
        // 1 px edge).
        Rectangle {
            id: cameraPanel
            // (Narrow: the content's width, the video 16:9 over its bar.)
            width: win.narrow ? win.narrowW : win.previewW
            readonly property real barY: win.narrow ? Math.round(width * 9 / 16) : win.columnH - 44
            height: barY + 44 + (win.effectsOpen ? picker.height : 0); radius: 4
            // Teams: a 1 px NeutralStroke2 edge and shadow 2 on each card.
            color: win.cardFill; border.color: theme.divider
            VideoFrame {
                id: preview
                visible: (win.cameraOn || win.avatarPreview) && hasFrame
                source: win.cameraOn || win.avatarPreview ? "self" : ""
                x: 1; y: 1; width: parent.width - 2; height: cameraPanel.barY - 1
                radius: 3
                transform: Scale { origin.x: preview.width / 2; xScale: videoEffects.mirror ? -1 : 1 }
            }
            // Avatars: "Select an avatar", or the avatar loading.
            Text {
                visible: !preview.visible && !win.cameraOn && win.avatarsOffered && videoEffects.avatarCamera && !videoEffects.avatarId
                anchors.horizontalCenter: parent.horizontalCenter
                y: (cameraPanel.barY - height) / 2
                text: qsTr("Select an avatar")
                font.family: theme.font; font.pixelSize: 14; font.weight: Font.Bold
                color: theme.textSecondary
            }
            QC.BusyIndicator {
                visible: !preview.visible && win.avatarPreview
                running: visible
                anchors.horizontalCenter: parent.horizontalCenter
                y: (cameraPanel.barY - height) / 2
            }
            Column {
                visible: !preview.visible && !(!win.cameraOn && win.avatarsOffered && videoEffects.avatarCamera)
                anchors.horizontalCenter: parent.horizontalCenter
                y: (cameraPanel.barY - height) / 2
                spacing: 8
                FluentIcon { anchors.horizontalCenter: parent.horizontalCenter; name: "video-off"; size: 20; color: theme.textStrong }
                // (Teams 26334: 14/700 NeutralForeground3.)
                Text { text: win.cameraOn ? qsTr("Starting camera...") : qsTr("Your camera is turned off"); font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.Bold; color: theme.textSecondary }
            }
            Rectangle { y: cameraPanel.barY; width: parent.width; height: 1; color: theme.dividerSoft }
            Row {
                x: 16; y: cameraPanel.barY; height: 44
                spacing: 12
                // The camera glyph and its ⌄ (Teams' camera picker).
                Rectangle {
                    id: camTrigger
                    anchors.verticalCenter: parent.verticalCenter
                    width: 44; height: 32; radius: 4
                    color: camHover.hovered ? theme.rowHover : "transparent"
                    FluentIcon { x: 2; anchors.verticalCenter: parent.verticalCenter; name: win.cameraOn ? "video-20-filled" : "video-off"; size: 20; color: theme.textStrong }
                    FluentIcon { x: 28; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 12; color: theme.textStrong }
                    HoverHandler { id: camHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { cameraFlyout.parent = camTrigger; cameraFlyout.open() } }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Open video options")
                }
                Toggle {
                    id: camToggle
                    anchors.verticalCenter: parent.verticalCenter
                    on: win.cameraOn
                    blocked: win.videoPolicyOff
                    usable: !win.videoPolicyOff
                    onToggled: v => win.cameraOn = v
                    Accessible.name: qsTr("Camera")
                    // (Video turned off by your meeting policy: Teams' admin
                    // reason first; TASK-0642.)
                    Accessible.description: win.videoPolicyOff ? win.videoAdminTip : win.cameraBlocked
                    // Teams' camera toggle without camera access: "Allow
                    // Teams to access your camera. Go to your privacy
                    // settings to allow it." (here naming the desktop's page).
                    QC.ToolTip.visible: camToggle.hovered && (win.videoPolicyOff || (win.cameraBlocked !== "" && !cameraCoachmark.visible))
                    QC.ToolTip.text: win.videoPolicyOff ? win.videoAdminTip : win.cameraBlocked
                    // Teams' device permission coachmark (PreJoinDevicePermissionCoachmark):
                    // a bold title and its close button, the text, and "Open
                    // privacy settings" where the desktop has that page.
                    // Turning the camera on again asks again (allowed by
                    // then, it comes on: no restart, unlike Teams' "close
                    // this window and join again").
                    CameraPermissionCoachmark {
                        id: cameraCoachmark
                        th: theme
                        x: -camToggle.x; y: -height - 12
                        detail: win.cameraBlockedDetail
                        canOpenSettings: win.settings.hasOsSettings("camera")
                        onOpenSettings: win.settings.openOsSettings("camera")
                    }
                }
                // Teams' divider (18 x 32) and its effects button (14/600,
                // brand while the picker is open). Teams calls it "Effects
                // and avatars" where it can run Microsoft's Avatars app (its
                // desktop app, and OST once it has the app's definition);
                // elsewhere "Video effects" (docs/spec/call-and-meeting-
                // window.md, Avatars).
                Item {
                    width: 18; height: 32
                    anchors.verticalCenter: parent.verticalCenter
                    Rectangle { anchors.centerIn: parent; width: 1; height: 20; color: theme.divider }
                }
                Rectangle {
                    id: hcFill1
                    anchors.verticalCenter: parent.verticalCenter
                    width: fxRow.implicitWidth + 24; height: 31.3; radius: 4
                    color: fxHover.hovered ? theme.rowHover : "transparent"
                    Row {
                        id: fxRow
                        anchors.centerIn: parent
                        spacing: 8
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "video-background-effect-20"; size: 20; color: theme.onFill(hcFill1, win.connecting ? theme.disabled : win.effectsOpen ? win.brand : theme.textStrong) }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: win.avatarsOffered ? qsTr("Effects and avatars") : qsTr("Video effects")
                            font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold
                            color: theme.onFill(hcFill1, win.connecting ? theme.disabled : win.effectsOpen ? win.brand : theme.textStrong)
                        }
                    }
                    HoverHandler { id: fxHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler {
                        onTapped: {
                            win.effectsOpen = !win.effectsOpen
                            if (win.effectsOpen) { win.effectsPaneOpen = false; win.pickerTab = win.cameraOn || !win.avatarsOffered ? "effects" : "avatars"; videoEffects.load() }
                        }
                    }
                    Accessible.role: Accessible.Button
                    Accessible.name: win.avatarsOffered
                        ? (win.effectsOpen ? qsTr("Hide effects and avatars options") : win.cameraOn ? qsTr("Camera is on, show effects and avatars options") : qsTr("Camera is off, show effects and avatars options"))
                        : (win.effectsOpen ? qsTr("Hide video effect options") : win.effectsPaneOpen ? qsTr("Hide video effects panel") : qsTr("Show video effect options"))
                }
            }
            // Teams' quick picker (video-effects-quick-picker): "Backgrounds"
            // (12 px) over a row of 74 x 42 tiles in 82 x 50 cells from 10
            // in (None, the blur tile, Teams' first four backgrounds),
            // "Filters" and its row (None, Teams' quick-picker filters) and
            // "More video effects" (12 px, brand) at the end; with the
            // camera off, "To enable video effects, turn on camera".
            Rectangle {
                id: picker
                visible: win.effectsOpen
                x: 1; y: cameraPanel.barY + 44; width: parent.width - 2
                readonly property real tabsH: win.avatarsOffered ? 46 : 0
                // (Backgrounds 71.2 and Filters 80 within; under No filters
                // the Backgrounds part is left out, TASK-0721.)
                height: tabsH + (win.pickerTab === "avatars" ? avatarsPart.height
                    : !win.cameraOn ? 114 : 114 - (win.fx.backgroundsPart ? 0 : 71.2) + (win.fx.quickFilters.length > 0 ? 80 : 0))
                color: theme.inputFilledDark; border.color: theme.transparentStroke
                radius: 3
                Rectangle { width: parent.width; height: 4; color: parent.color }
                // Teams' tabs (two equal halves, 44 high, a hairline under).
                Row {
                    visible: win.avatarsOffered
                    width: parent.width; height: 46
                    Repeater {
                        model: [{ k: "effects", t: qsTr("Video effects") }, { k: "avatars", t: qsTr("Avatars") }]
                        Item {
                            id: ptb
                            required property var modelData
                            readonly property bool chosen: win.pickerTab === modelData.k
                            width: picker.width / 2; height: 44
                            Text {
                                id: ptbText
                                anchors.centerIn: parent
                                textFormat: Text.PlainText
                                text: ptb.modelData.t
                                font.family: theme.font; font.pixelSize: 14; font.weight: ptb.chosen ? Font.DemiBold : Font.Normal
                                color: ptb.chosen || ptbHover.hovered ? theme.text : theme.textStrong
                            }
                            Rectangle {
                                visible: ptb.chosen || ptbHover.hovered
                                anchors.horizontalCenter: parent.horizontalCenter
                                y: 40; width: ptbText.implicitWidth; height: 3; radius: 1.5
                                color: ptb.chosen ? win.brand : theme.strokeHover
                            }
                            HoverHandler { id: ptbHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: win.pickerTab = ptb.modelData.k }
                            Accessible.role: Accessible.PageTab
                            Accessible.name: ptb.modelData.t
                            Accessible.selected: ptb.chosen
                        }
                    }
                }
                Rectangle { visible: win.avatarsOffered; y: 45.3; width: parent.width; height: win.th.tableBorder; color: theme.pick(Qt.rgba(0, 0, 0, 0.12), Qt.rgba(0, 0, 0, 0.24)) }
                // Avatars: the notice, then your avatars (or Teams' "create
                // your avatar"); with your camera on, Teams' tip.
                Column {
                    id: avatarsPart
                    visible: win.pickerTab === "avatars"
                    y: picker.tabsH; width: parent.width
                    height: visible ? implicitHeight : 0
                    Item {
                        visible: win.cameraOn
                        width: parent.width; height: visible ? 192 : 0
                        Text {
                            anchors.centerIn: parent
                            text: qsTr("To enable avatars, turn off camera")
                            font.family: theme.font; font.pixelSize: 14
                            color: theme.text
                        }
                    }
                    AvatarNotice { visible: !win.cameraOn && !dismissed; width: parent.width }
                    Item {
                        visible: !win.cameraOn && !avatarHost.listed
                        width: parent.width; height: visible ? 192 : 0
                        QC.BusyIndicator { anchors.centerIn: parent; running: parent.visible }
                    }
                    Item {
                        visible: !win.cameraOn && avatarHost.listed && avatarHost.avatars.length > 0
                        width: parent.width; height: visible ? 192 : 0
                        AvatarPicker {
                            y: 12; width: parent.width
                            onCreateMore: window.openAvatarBuilder("AvatarStudioNewPersonaCreation")
                            onMoreSettings: { win.effectsPaneKind = "avatars"; win.effectsPaneOpen = true }
                        }
                    }
                    AvatarCreate {
                        visible: !win.cameraOn && avatarHost.listed && avatarHost.avatars.length === 0
                        width: parent.width; height: visible ? 179 : 0
                        onCreate: window.openAvatarBuilder("AvatarStudioNewPersonaCreation")
                    }
                }
                Text {
                    visible: !win.cameraOn && win.pickerTab === "effects"
                    y: picker.tabsH + (114 - height) / 2
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: qsTr("To enable video effects, turn on camera")
                    font.family: theme.font; font.pixelSize: 14
                    color: theme.text
                }
                Column {
                    visible: win.cameraOn && win.pickerTab === "effects"
                    y: picker.tabsH + 12; width: parent.width
                    // Teams leaves the Backgrounds part out under No filters
                    // unless the organization has images (TASK-0721).
                    Text {
                        visible: win.fx.backgroundsPart
                        x: 12; height: 18; verticalAlignment: Text.AlignVCenter
                        text: qsTr("Backgrounds")
                        font.family: theme.font; font.pixelSize: 12
                        color: theme.text
                    }
                    Row {
                        visible: win.fx.backgroundsPart
                        x: 9; height: 53.2
                        Cell {
                            visible: win.fx.showNone
                            EffectTile {
                                x: 4; y: 4; width: 74; height: 42
                                kind: "none"; label: qsTr("None"); accessibleName: qsTr("No background effect")
                                selected: win.fx.applied === "none"
                                onPicked: win.fx.setBackground("none")
                            }
                        }
                        Cell {
                            visible: win.fx.showOps
                            EffectTile {
                                x: 4; y: 4; width: 74; height: 42
                                kind: "blur"; label: win.fx.blurLabel
                                blurKind: win.fx.blurKind
                                selected: win.fx.applied === "blur"
                                onPicked: win.fx.setBackground("blur")
                                onBlurPicked: kind => win.fx.setBlur(kind)
                            }
                        }
                        // Teams' Style my room entry, after Blur (TASK-0778);
                        // the row keeps its six places until Teams' own
                        // quick picker with the tile is measured.
                        Cell {
                            visible: win.fx.showStyleMyRoom
                            EffectTile {
                                objectName: "styleMyRoomTile"
                                x: 4; y: 4; width: 74; height: 42
                                kind: "decorate"; label: qsTr("Decorate", "calling:kap897t9e")
                                onPicked: { win.effectsPaneKind = "effects"; effectsPane.styleMyRoomOpen = true; win.effectsPaneOpen = true }
                            }
                        }
                        Repeater {
                            model: win.fx.quickImages(win.fx.showStyleMyRoom ? 3 : 4)
                            Cell {
                                required property var modelData
                                EffectTile {
                                    x: 4; y: 4; width: 74; height: 42
                                    thumb: parent.modelData.thumb; animated: parent.modelData.animated
                                    label: parent.modelData.name; accessibleName: qsTr("%1 background effect").arg(parent.modelData.name)
                                    selected: win.fx.applied === parent.modelData.id
                                    onPicked: win.fx.setBackground(parent.modelData.id)
                                }
                            }
                        }
                    }
                    // Teams' Filters row: None and its quick-picker filters.
                    Text {
                        visible: win.fx.quickFilters.length > 0
                        x: 12; height: visible ? 30 : 0; verticalAlignment: Text.AlignVCenter
                        text: qsTr("Filters")
                        font.family: theme.font; font.pixelSize: 12
                        color: theme.text
                    }
                    Row {
                        visible: win.fx.quickFilters.length > 0
                        x: 9; height: visible ? 50 : 0
                        Cell {
                            EffectTile {
                                x: 4; y: 4; width: 74; height: 42
                                kind: "none"; label: qsTr("None"); accessibleName: qsTr("No video effect selected")
                                selected: win.fx.filter === ""
                                onPicked: win.fx.setFilter("")
                            }
                        }
                        Repeater {
                            model: win.fx.quickFilters
                            Cell {
                                required property var modelData
                                EffectTile {
                                    x: 4; y: 4; width: 74; height: 42
                                    thumb: parent.modelData.thumb
                                    label: parent.modelData.name; accessibleName: parent.modelData.name
                                    selected: win.fx.filter === parent.modelData.id
                                    onPicked: win.fx.setFilter(parent.modelData.id)
                                }
                            }
                        }
                    }
                    Item {
                        width: parent.width; height: 20.8
                        Text {
                            anchors.right: parent.right; anchors.rightMargin: 12
                            anchors.verticalCenter: parent.verticalCenter
                            text: qsTr("More video effects")
                            font.family: theme.font; font.pixelSize: 12
                            font.underline: mveHover.hovered
                            color: win.brand
                            HoverHandler { id: mveHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: { win.effectsPaneKind = "effects"; win.effectsPaneOpen = true } }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("More video effects")
                        }
                    }
                }
            }
        }
        // Audio
        // Narrow (Teams, 700 wide, testpc2 2026-12-09): only the chosen
        // option, its devices on one row, and "More audio options".
        NarrowAudio { id: narrowAudio; visible: win.narrow }
        Column {
            id: audioColumn
            visible: !win.narrow
            width: win.audioW
            spacing: win.compactLayout ? 4.5 : 6
            Rectangle {
                id: computerCard
                // Teams shows your devices only under Computer audio; the
                // column ends with the preview's bottom.
                // (Never shorter than its header and device rows: in a
                // narrow compact window the column then ends below the
                // preview.)
                width: parent.width; height: win.audio === "computer" ? Math.max(win.audioHeaderH + (win.compactLayout ? 105 : 139), win.columnH - 3 * (win.otherCardHeight + audioColumn.spacing)) : win.otherCardHeight; radius: 4
                clip: true
                // (High contrast in the lobby, not chosen: filled #3FF23F as
                // the other options Teams 26334 fills there, s40.)
                color: win.hcLobby && win.audio !== "computer" ? "#3FF23F" : win.cardFill
                // (High contrast: the chosen option's card edged #1AEBFF too;
                // Teams 26334, s40.)
                border.color: win.hcLobby && win.audio !== "computer" ? "#3FF23F" : theme.highContrast && win.audio === "computer" ? theme.hcHighlight : theme.divider
                // In the lobby Teams 26334 shades the chosen option's header:
                // #F5F5F5 in Light (s39), #1F1F1F in Dark; High contrast keeps
                // its #1AEBFF band (s40, 2026-12-19). The options not chosen
                // keep their card's colour.
                Rectangle {
                    visible: win.lobby && !theme.highContrast && win.audio === "computer"
                    x: 1; y: 1; width: parent.width - 2; height: win.audioHeaderH - 2; topLeftRadius: 3; topRightRadius: 3
                    color: theme.dark ? "#1F1F1F" : "#F5F5F5"
                }
                // High contrast: the chosen option's band is #1AEBFF (Teams).
                Rectangle {
                    visible: theme.highContrast && win.audio === "computer"
                    width: parent.width; height: win.audioHeaderH; topLeftRadius: 4; topRightRadius: 4
                    color: theme.hcHighlight
                }
                Radio {
                    x: win.radioX; y: win.compactLayout ? 24 : 16; on: win.audio === "computer"; label: qsTr("Computer audio")
                    highlighted: win.audio === "computer"; unusable: win.lobby
                    TapHandler { enabled: !win.lobby; onTapped: win.audio = "computer" }
                }
                // Teams: the header's own edge, then the device rows on
                // #FAFAFA (Dark #1A1A1A), names 24 under it (compact 10).
                Rectangle { y: win.audioHeaderH - 1; width: parent.width; height: 1; color: theme.divider }
                Rectangle { x: 1; y: win.audioHeaderH; width: parent.width - 2; height: parent.height - win.audioHeaderH - 1; color: theme.pick("#FAFAFA", "#1A1A1A", "#000000") }
                Row {
                    x: 18; y: win.compactLayout ? 76 : 74; spacing: 12
                    FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: win.micOn ? "mic-24" : "mic-off-24"; size: 20; color: win.connecting ? theme.disabled : theme.textStrong }
                    DeviceTrigger { id: micTrigger; anchors.verticalCenter: parent.verticalCenter; maxWidth: Math.min(300, computerCard.width - 50 - 12 - micToggle.width - 18); label: win.mic; mic: true; onClicked: win.openDeviceFlyout(micTrigger, "mic") }
                }
                Toggle {
                    id: micToggle
                    anchors.right: parent.right; anchors.rightMargin: 18; y: win.compactLayout ? 78 : 76
                    on: win.micOn
                    onToggled: v => { win.micOn = v; win.micToggled = true; autoMuteTip.hide() }
                    Accessible.name: qsTr("Microphone")
                    // Teams' auto-mute note on the mic switch
                    // (calling-pre-join-automute-tooltip).
                    QC.ToolTip {
                        id: autoMuteTip
                        // (On the narrow layout's mic switch there.)
                        parent: win.narrow ? narrowAudio.micToggle : micToggle
                        delay: 0
                        timeout: 5000
                        text: qsTr("There are already %1 people in the meeting. We have muted your mic.").arg(win.presentCount)
                    }
                }
                // Teams' speaker row (833394, testpc2 2026-12-09): the speaker
                // glyph is its on/off button (33 x 36 at 17, "Turn speaker
                // off (Ctrl+Shift+U)"; off: the muted speaker), then the
                // speaker's flyout. (Teams desktop shows no volume slider
                // here: enablePrejoinComputerAudioVolumeSlider is off for it.)
                Rectangle {
                    id: speakerButton
                    x: 17; y: win.compactLayout ? 113 : 115; width: 33; height: 36; radius: 4
                    color: spkBtnHover.hovered ? theme.rowHover : "transparent"
                    FluentIcon { anchors.centerIn: parent; name: win.speakerOn ? "speaker" : "speaker-mute-20"; size: 20; color: theme.onFill(speakerButton, win.connecting ? theme.disabled : theme.textStrong) }
                    HoverHandler { id: spkBtnHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: win.speakerOn = !win.speakerOn }
                    QC.ToolTip.visible: spkBtnHover.hovered
                    QC.ToolTip.delay: 500
                    QC.ToolTip.text: win.speakerTip
                    Accessible.role: Accessible.Button
                    Accessible.name: win.speakerTip
                    Accessible.onPressAction: win.speakerOn = !win.speakerOn
                }
                DeviceTrigger { id: speakerTrigger; x: 49; y: win.compactLayout ? 114 : 116; maxWidth: Math.min(300, computerCard.width - 49 - 18); label: win.speaker; onClicked: win.openDeviceFlyout(speakerTrigger, "speaker") }
                // Teams' "Test mic and speaker" (its audio test wizard; the
                // link at the card's end, 17 in, 14 px brand).
                Text {
                    id: testLink
                    anchors.right: parent.right; anchors.rightMargin: 17; y: win.compactLayout ? 150 : 156
                    text: qsTr("Test mic and speaker")
                    font.family: theme.font; font.pixelSize: 14
                    font.underline: testHover.hovered
                    // In the lobby too, as Teams 26334: its link colour (s39),
                    // and a click opens the test (s40, 2026-12-19); on hover
                    // the links' hover colour.
                    color: testHover.hovered ? win.brandLinkHover : win.brandForeground1
                    HoverHandler { id: testHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: audioTest.start() }
                    Accessible.role: Accessible.Button
                    Accessible.name: text
                }
            }
            // Teams' Phone audio (measured in Teams on the web, 2026-11-16):
            // offered when the meeting has dial-in (Audio Conferencing);
            // selected, its header fills the column as Room audio's does,
            // over "We'll give you a number to call after you join, or we
            // can call you." (14/20 #616161, padding 16 18, on #FAFAFA,
            // 89.3 tall). Disabled: "You don't have access to dial-in
            // information for this meeting".
            Rectangle {
                id: phoneCard
                readonly property bool selected: win.audio === "phone"
                readonly property bool usable: win.phoneAvailable && !win.lobby
                // High contrast: an option you can't choose (no dial-in, or
                // in the lobby) is filled #3FF23F, edge and all, with a black
                // label, as Teams 26334 draws it (s40, 2026-12-19).
                readonly property bool hcOff: theme.highContrast && !selected && !usable
                width: parent.width; radius: 4
                height: selected ? phoneHeader.height + 89.3 : win.otherCardHeight
                color: hcOff ? "#3FF23F" : theme.highContrast && selected ? theme.hcHighlight : win.cardFill
                border.color: hcOff ? "#3FF23F" : theme.highContrast && selected ? theme.hcHighlight : theme.divider; border.width: 1
                Item {
                    id: phoneHeader
                    width: parent.width
                    height: phoneCard.selected ? Math.max(44.7, win.columnH - 3 * win.otherCardHeight - 3 * audioColumn.spacing - 89.3) : parent.height
                    Radio {
                        x: win.radioX; anchors.verticalCenter: parent.verticalCenter
                        on: phoneCard.selected; label: qsTr("Phone audio")
                        highlighted: phoneCard.selected; unusable: !phoneCard.usable
                        opacity: phoneCard.usable || theme.highContrast || win.lobby ? 1 : 0.45
                    }
                    HoverHandler { id: phoneHover; cursorShape: phoneCard.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
                    TapHandler { enabled: phoneCard.usable; onTapped: win.audio = "phone" }
                    QC.ToolTip.visible: phoneHover.hovered && !phoneCard.usable && win.phoneChecked
                    QC.ToolTip.delay: 500
                    QC.ToolTip.text: qsTr("You don't have access to dial-in information for this meeting")
                }
                Rectangle {
                    visible: phoneCard.selected
                    x: 0.67; y: phoneHeader.height; width: parent.width - 1.33; height: win.th.tableBorder; color: theme.dividerSoft
                }
                Rectangle {
                    visible: phoneCard.selected
                    x: 0.67; y: phoneHeader.height + 0.67; width: parent.width - 1.33; height: 88.6
                    bottomLeftRadius: 4; bottomRightRadius: 4
                    color: theme.quoteFill
                    Text {
                        x: 18; width: parent.width - 36
                        anchors.verticalCenter: parent.verticalCenter
                        text: qsTr("We'll give you a number to call after you join, or we can call you.")
                        wrapMode: Text.Wrap
                        font.family: theme.font; font.pixelSize: theme.base
                        lineHeight: 20; lineHeightMode: Text.FixedHeight
                        color: theme.textSecondary
                    }
                }
                Accessible.role: Accessible.RadioButton
                Accessible.name: qsTr("Phone audio")
                Accessible.description: !win.phoneChecked ? qsTr("Checking for dial-in info…")
                    : win.phoneAvailable ? qsTr("Dial in from any phone, or we'll call you.")
                    : qsTr("You don't have access to dial-in information for this meeting")
                Accessible.checked: selected
            }
            // Teams' Room audio (measured on winpc 2026-11-15): selected, its
            // header fills the column (178.7 with the 89.2 pane) over Teams'
            // room picker. A connected room device (a USB speakerphone) is
            // listed under "Connected room devices"; one Teams knows is
            // picked for you ("meeting room mode") or only suggested.
            // (Teams free has no Room audio: Computer audio, Phone audio and
            // Don't use audio only; testpc2, 2026-11-29.)
            Rectangle {
                id: roomCard
                visible: !backend.personalAccount
                readonly property bool selected: win.audio === "room"
                width: parent.width; radius: 4
                height: selected ? roomHeader.height + 89.2 : win.otherCardHeight
                color: win.hcLobby && !selected ? "#3FF23F" : win.cardFill
                border.color: win.hcLobby && !selected ? "#3FF23F" : theme.divider; border.width: 1
                Item {
                    id: roomHeader
                    width: parent.width
                    height: roomCard.selected ? Math.max(44.7, win.columnH - 3 * win.otherCardHeight - 3 * audioColumn.spacing - 89.2) : parent.height
                    Radio {
                        id: roomRadio
                        x: win.radioX; anchors.verticalCenter: parent.verticalCenter
                        on: roomCard.selected; label: ""
                    }
                    Column {
                        x: win.radioX + 32; anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - x - 20
                        Item {
                            width: parent.width; height: 20
                            Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Room audio"); font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold; color: win.hcLobby && !roomCard.selected ? "#000000" : (win.connecting || win.lobby) && !roomCard.selected ? theme.disabled : theme.textStrong }
                            // Teams' "(suggested)" tag, at the title row's end.
                            Text {
                                visible: win.roomSuggested
                                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                                text: "(suggested)"
                                font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold; color: theme.text
                            }
                        }
                        Text {
                            visible: roomCard.selected && win.roomSuggested
                            text: qsTr("We've detected a room device.")
                            font.family: theme.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
                            color: win.brandForeground1
                        }
                    }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { enabled: !win.lobby; onTapped: win.audio = "room" }
                }
                Rectangle {
                    visible: roomCard.selected
                    x: 0.67; y: roomHeader.height; width: parent.width - 1.33; height: win.th.tableBorder; color: theme.dividerSoft
                }
                Rectangle {
                    visible: roomCard.selected
                    x: 0.67; y: roomHeader.height + 0.67; width: parent.width - 1.33; height: 88.5
                    color: theme.pane
                    // (Within the card as the compact column narrows.)
                    RoomPicker { x: 32.5 - 0.67; y: 16.6 - 0.67; width: Math.min(383.8, roomCard.width - 2 * 32.5) }
                    // Teams' line under the picker (its room-audio subtitle):
                    // what Room audio does once a room is picked; else what
                    // room discovery needs: Bluetooth on ("Enable Bluetooth
                    // to improve list of available rooms."), or none here at
                    // all ("Automatic room discovery isn't available on your
                    // device yet.").
                    Row {
                        x: 40.7 - 0.67; y: 48 - 0.67; spacing: 8
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: win.room ? "info-20-filled" : "bluetooth-20"; size: 14; color: theme.text }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: win.room ? qsTr("We'll add the room's audio system to the meeting after you join.")
                                : !win.nearby.supported ? qsTr("Automatic room discovery isn't available on your device yet.")
                                : win.nearby.radioOn ? qsTr("Requires a room with an audio system.")
                                : qsTr("Enable Bluetooth to improve list of available rooms.")
                            font.family: theme.font; font.pixelSize: 10; color: theme.textSecondary
                        }
                        Accessible.role: Accessible.AlertMessage
                    }
                }
                Accessible.role: Accessible.RadioButton
                Accessible.name: qsTr("Room audio") + (win.roomSuggested ? " (suggested)" : "")
                Accessible.checked: selected
            }
            // Teams' Don't use audio: selected, its header fills the column
            // as Phone audio's does, over "Join muted to avoid causing audio
            // disruption." (its content, 14/20 #616161 on #FAFAFA).
            Rectangle {
                id: noneCard
                readonly property bool selected: win.audio === "none"
                // (The header's height, worked out here so the card and its
                // header don't bind to each other.)
                readonly property real headerHeight: selected ? Math.max(44.7, win.columnH - 3 * win.otherCardHeight - 3 * audioColumn.spacing - 89.3) : win.otherCardHeight
                width: parent.width; radius: 4
                height: selected ? headerHeight + 89.3 : win.otherCardHeight
                color: win.hcLobby && !selected ? "#3FF23F" : theme.highContrast && selected ? theme.hcHighlight : win.cardFill
                border.color: win.hcLobby && !selected ? "#3FF23F" : theme.highContrast && selected ? theme.hcHighlight : theme.divider; border.width: 1
                Item {
                    id: noneHeader
                    width: parent.width
                    height: noneCard.headerHeight
                    Radio {
                        x: win.radioX; anchors.verticalCenter: parent.verticalCenter
                        on: noneCard.selected; label: qsTr("Don't use audio")
                        highlighted: noneCard.selected; unusable: win.lobby
                    }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { enabled: !win.lobby; onTapped: win.audio = "none" }
                }
                Rectangle {
                    visible: noneCard.selected
                    x: 0.67; y: noneHeader.height; width: parent.width - 1.33; height: win.th.tableBorder; color: theme.dividerSoft
                }
                Rectangle {
                    visible: noneCard.selected
                    x: 0.67; y: noneHeader.height + 0.67; width: parent.width - 1.33; height: 88.6
                    bottomLeftRadius: 4; bottomRightRadius: 4
                    color: theme.quoteFill
                    Text {
                        x: 18; width: parent.width - 36
                        anchors.verticalCenter: parent.verticalCenter
                        text: qsTr("Join with your microphone and speakers off to avoid audio disruptions.")
                        wrapMode: Text.Wrap
                        font.family: theme.font; font.pixelSize: theme.base
                        lineHeight: 20; lineHeightMode: Text.FixedHeight
                        color: theme.textSecondary
                    }
                }
                Accessible.role: Accessible.RadioButton
                Accessible.name: qsTr("Don't use audio")
                Accessible.description: qsTr("We'll mute your device when you join.")
                Accessible.checked: selected
            }
        }
    }

    Row {
        id: buttonsRow
        x: win.narrow ? panels.x : panels.x + panels.width - width
        // 24 under the columns (Teams; the effects picker may reach lower).
        y: win.narrow ? panels.y + panels.height + 16 : panels.y + Math.max(win.columnH, audioColumn.height) + 24
        spacing: 8
        // (Connecting puts the focus here, as Teams does.)
        PreJoinCancelButton {
            id: cancelButton
            th: theme
            restColor: win.pageFill
            hoverColor: theme.pick("#F5F5F5", "#3D3D3D", "#1AEBFF")
            width: win.narrow ? (win.narrowW - 8) / 2 : 96; height: 32
            onClicked: win.cancel()
        }
        Rectangle {
            id: hcFill3
            width: win.narrow ? (win.narrowW - 8) / 2 : 96; height: 32; radius: theme.radius
            // Fluent's shadow 2 under it, as Teams 26334's (s42, 2026-12-19):
            // 0 0 2px and 0 1px 2px.
            RectangularShadow { z: -1; anchors.fill: parent; radius: parent.radius; blur: 2; color: theme.shadowAmbient }
            RectangularShadow { z: -1; anchors.fill: parent; offset.y: 1; radius: parent.radius; blur: 2; color: theme.shadowKey }
            // The split button's left half: square on its right.
            Rectangle { visible: !!win.eventJoin; anchors.right: parent.right; width: theme.radius; height: parent.height; color: parent.color }
            // Disabled in the lobby (Fluent's disabled primary button).
            color: !win.canJoin ? theme.pick("#F0F0F0", "#141414", "#000000") : jnh.hovered ? win.brandHover : win.brandFill
            // (Teams' disabled button has no border, only its shadow: in
            // Light the edge stands in for it; Dark's shadow doesn't show
            // and High contrast has none; s40 2026-12-19.)
            border.color: !win.canJoin ? theme.pick("#E0E0E0", "transparent", "transparent") : "transparent"
            Text { anchors.centerIn: parent; text: qsTr("Join now"); font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold; color: theme.onFill(hcFill3, !win.canJoin ? theme.pick("#BDBDBD", "#5C5C5C", "#3FF23F") : win.brandOnFill) }
            HoverHandler { id: jnh; cursorShape: win.canJoin ? Qt.PointingHandCursor : Qt.ArrowCursor }
            // Room audio waits for a room (Teams disables Join until one is
            // picked); a connected room device joins with its own audio.
            // Phone audio joins without the computer's audio (Teams'
            // isPSTN), then offers Call me or the dial-in numbers. Teams
            // keeps the choice, except Room audio and Don't use audio.
            TapHandler {
                enabled: win.canJoin
                onTapped: win.joinNow()
            }
            // "More join options." (26.67 wide, a divider line on its left).
            Rectangle {
                id: joinMore
                visible: !!win.eventJoin
                width: 26.67; height: 32; radius: theme.radius
                x: parent.width
                color: !win.canJoin ? theme.pick("#F0F0F0", "#141414", "#000000") : jmh.hovered || joinMenu.visible ? win.brandHover : win.brandFill
                Rectangle { anchors.left: parent.left; width: theme.radius; height: parent.height; color: parent.color }
                Rectangle { anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter; width: 1; height: parent.height; color: Qt.rgba(1, 1, 1, 0.5) }
                FluentIcon { anchors.centerIn: parent; name: "chevron-down-16"; size: 16; color: win.brandOnFill }
                HoverHandler { id: jmh; cursorShape: Qt.PointingHandCursor }
                TapHandler { enabled: win.canJoin; onTapped: joinMenu.visible = !joinMenu.visible }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("More join options.")
                Connections { target: win; function onJoinMenuOpenForTest() { joinMenu.visible = true } }
                Item {
                    id: joinMenu
                    // Under the split button, from its left edge (Teams' menu,
                    // measured 2026-11-19: its items 1 + 4 in from Join now's
                    // left, 4.5 under it, 140.9 x 32, 2 apart, 14/400 #424242
                    // 6 in; no glyphs).
                    visible: false
                    z: 100
                    x: -parent.x + 1; y: parent.height + 0.5
                    width: joinMenuCol.width + 8; height: joinMenuCol.height + 8
                    FluentSurface { anchors.fill: parent; depth: 16; radius: 4; color: theme.surface }
                    Column {
                        id: joinMenuCol
                        x: 4; y: 4
                        spacing: 2
                        Repeater {
                            model: win.eventJoin ? [win.eventJoin.joinAs === "Organizer" ? qsTr("Join as Organizer") : qsTr("Join as Presenter"), qsTr("Preview as Attendee")] : []
                            Rectangle {
                                required property string modelData
                                required property int index
                                width: Math.max(140.9, jmText.implicitWidth + 12); height: 32; radius: 4
                                color: jmiHover.hovered ? theme.rowHover : "transparent"
                                Text { id: jmText; x: 6; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: parent.modelData
                                       font.family: theme.font; font.pixelSize: 14; color: theme.pick("#424242", "#D6D6D6", "#FFFFFF") }
                                HoverHandler { id: jmiHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: { joinMenu.visible = false; if (parent.index === 0) win.joinNow(); else win.previewAsAttendee() } }
                                Accessible.role: Accessible.MenuItem
                                Accessible.name: modelData
                            }
                        }
                    }
                }
            }
            Accessible.role: Accessible.Button
            Accessible.name: win.eventJoin ? qsTr("Join Live Event Split Button. Use alt+down to toggle through more join options.") : qsTr("Join now")
        }
        // Room for the split button's chevron (26.67, less the row's spacing).
        Item { visible: !!win.eventJoin; width: 18.67; height: 32 }
        Rectangle {
            id: hcFill4
            visible: win.lobby && win.lobbyMessages.length > 0
            width: lcRow.implicitWidth + 24; height: 32; radius: theme.radius
            color: lch.hovered ? theme.rowHover : theme.input; border.color: theme.stroke
            Row {
                id: lcRow
                anchors.centerIn: parent
                spacing: 8
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: lch.hovered ? "chat-20-filled" : "chat-20"; size: 20; color: theme.onFill(hcFill4, theme.text) }
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Lobby chat"); font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold; color: theme.onFill(hcFill4, theme.text) }
            }
            HoverHandler { id: lch; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: win.lobbyPaneOpen = !win.lobbyPaneOpen }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Lobby chat")
        }
    }


    // Teams' room picker (room-search-dropdown, measured): an editable
    // 383.8 x 30.7 combobox, "Search for a room", its listbox (radius 4,
    // shadow16, padding 4; options 32 tall 2 apart, the check 6 in and the
    // text at 28). Sections are greyed semibold headers: "Connected room
    // devices" with each device (Teams' USB plug, 20), "Nearby" (Teams
    // Rooms heard over Bluetooth, with Teams' signal glyph) and "Other
    // Suggestions" (the tenant's rooms), each "Unable to find any rooms"
    // when empty; a tenant room shows its presence under its name. Typing
    // searches the tenant's rooms (Teams' findmeetinglocations): its
    // results replace the list.
    component RoomPicker: Item {
        id: rp
        width: 383.8; height: 30.7
        readonly property var items: {
            const status = s => Presence.label(s) || (s ? s : qsTr("Offline"))
            if (win.roomQuery.trim() && win.searchedRooms.length)
                return win.searchedRooms.map(r => ({ header: r.name, content: status(r.status), tenant: r }))
            const out = []
            const devices = win.rooms.devices || []
            if (devices.length) {
                out.push({ header: qsTr("Connected room devices"), disabled: true })
                for (const d of devices) out.push({ header: d.label, device: d })
            }
            out.push({ header: qsTr("Nearby"), disabled: true })
            const near = (win.nearby.rooms || [])
            if (near.length) for (const r of near) out.push({ header: r.name, content: status(r.status), tenant: r, isNearby: true })
            else out.push({ header: qsTr("Unable to find any rooms"), disabled: true, note: true })
            out.push({ header: qsTr("Other Suggestions"), disabled: true })
            const others = win.suggestedRooms.filter(r => !near.some(n => n.mri === r.mri))
            if (others.length) for (const r of others) out.push({ header: r.name, content: status(r.status), tenant: r })
            else out.push({ header: qsTr("Unable to find any rooms"), disabled: true, note: true })
            return out
        }
        Connections {
            target: win
            function onRoomChanged() { field.text = win.room ? win.room.label : win.roomQuery; if (win.room) roomList.close() }
            function onRoomQueryChanged() { if (!win.room && field.text !== win.roomQuery) field.text = win.roomQuery }
        }
        Component.onCompleted: field.text = win.room ? win.room.label : ""
        Connections { target: win; function onRoomPickerOpenForTest() { roomList.open() } }
        Rectangle {
            anchors.fill: parent; radius: 4
            color: theme.surface
            border.color: fieldHover.hovered ? theme.strokeHover : theme.stroke; border.width: 0.67
            Rectangle { anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: field.activeFocus || roomList.opened ? 2 : theme.tableBorder; color: field.activeFocus || roomList.opened ? win.brand : theme.textSecondary }
            HoverHandler { id: fieldHover }
        }
        TextInput {
            id: field
            x: 12; width: parent.width - 12 - (clearButton.visible ? 52 : 32)
            anchors.verticalCenter: parent.verticalCenter
            clip: true
            font.family: theme.font; font.pixelSize: 14; color: theme.text
            selectByMouse: true
            enabled: !win.lobby
            onTextEdited: {
                if (win.room && text !== win.room.label) win.room = null
                win.searchRooms(text)
                if (!roomList.opened) roomList.open()
            }
            Text {
                visible: !field.text
                text: qsTr("Search for a room")
                font: field.font; color: theme.textSecondary
            }
            Accessible.role: Accessible.ComboBox
            Accessible.name: qsTr("Search for a room")
        }
        // Fluent's clear button once a room is chosen.
        FluentIcon {
            id: clearButton
            visible: !!win.room && !win.lobby
            anchors.right: chevron.left; anchors.rightMargin: 4; anchors.verticalCenter: parent.verticalCenter
            name: "dismiss-20"; size: 16; color: theme.textSecondary
            TapHandler { onTapped: { win.room = null; field.text = ""; win.searchRooms("") } }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Clear selection")
        }
        FluentIcon {
            id: chevron
            anchors.right: parent.right; anchors.rightMargin: 7; anchors.verticalCenter: parent.verticalCenter
            name: "chevron-down-20"; size: 20; color: theme.textSecondary
            TapHandler { enabled: !win.lobby; onTapped: roomList.opened ? roomList.close() : roomList.open() }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Open")
        }
        QC.Popup {
            id: roomList
            y: rp.height + 2; width: rp.width
            padding: 4
            height: roomView.contentHeight + 8
            background: FluentSurface { depth: 16; radius: 4; color: theme.surface }
            contentItem: ListView {
                id: roomView
                interactive: false
                spacing: 2
                model: rp.items
                delegate: Rectangle {
                    id: ro
                    required property var modelData
                    readonly property bool usable: !modelData.disabled
                    readonly property bool chosen: !!win.room && (modelData.device ? win.room.speaker === modelData.device.speaker : !!modelData.tenant && win.room.mri === modelData.tenant.mri)
                    width: roomView.width; height: modelData.content ? 48 : 32; radius: 4
                    color: roHover.hovered && usable ? theme.menuHover : "transparent"
                    FluentIcon { visible: ro.chosen; x: 6; anchors.verticalCenter: parent.verticalCenter; name: "checkmark-16"; size: 16; color: theme.onFill(ro, theme.text) }
                    Row {
                        x: 28; anchors.verticalCenter: parent.verticalCenter; spacing: 8
                        FluentIcon { visible: !!ro.modelData.device; anchors.verticalCenter: parent.verticalCenter; name: "usb-plug-20"; size: 20; color: theme.onFill(ro, theme.text) }
                        // Teams' signal glyph for a room heard nearby (fuller
                        // when it's adjacent).
                        FluentIcon { visible: !!ro.modelData.isNearby; anchors.verticalCenter: parent.verticalCenter; name: ro.modelData.tenant && ro.modelData.tenant.adjacent ? "cellular-data-1-20" : "cellular-data-3-20"; size: 20; color: theme.onFill(ro, theme.text) }
                        Column {
                            anchors.verticalCenter: parent.verticalCenter
                            Text {
                                textFormat: Text.PlainText
                                text: ro.modelData.header
                                font.family: theme.font; font.pixelSize: 14
                                font.weight: ro.usable || ro.modelData.note ? Font.Normal : Font.DemiBold
                                color: theme.onFill(ro, ro.usable ? theme.text : theme.disabled)
                            }
                            Text {
                                visible: !!ro.modelData.content
                                textFormat: Text.PlainText
                                text: ro.modelData.content || ""
                                font.family: theme.font; font.pixelSize: 12
                                color: theme.onFill(ro, theme.textSecondary)
                            }
                        }
                    }
                    HoverHandler { id: roHover; cursorShape: ro.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
                    TapHandler {
                        enabled: ro.usable
                        onTapped: {
                            if (ro.modelData.device) win.pickRoom(ro.modelData.device)
                            else if (ro.modelData.tenant) win.pickTenantRoom(ro.modelData.tenant, !!ro.modelData.isNearby)
                            roomList.close()
                        }
                    }
                    Accessible.role: Accessible.ListItem
                    Accessible.name: ro.modelData.header + (ro.modelData.content ? ", " + ro.modelData.content : "")
                }
            }
        }
    }

    /// The audio choices as Teams' narrow pre-join's popover lists them
    /// (its reflow subtitles; Room audio only where it's offered).
    readonly property var audioChoices: [
        { key: "computer", title: qsTr("Computer audio"), sub: qsTr("Use this device."), icon: "desktop-speaker-20", usable: true },
        { key: "phone", title: qsTr("Phone audio"), sub: qsTr("Dial in or receive a call on my phone."), icon: "call-20", usable: win.phoneAvailable },
        { key: "room", title: qsTr("Room audio"), sub: qsTr("Connect to a Teams room system."), icon: "device-meeting-room-20", usable: !win.core.personalAccount },
        { key: "none", title: qsTr("Don't use audio"), sub: qsTr("We'll mute your mic and speaker."), icon: "desktop-speaker-off-20", usable: true }
    ].filter(c => c.key !== "room" || !win.core.personalAccount)
    /// Teams' narrow header for Computer audio (currentCompositeDeviceName):
    /// the device's name when the mic and speaker are one device, else
    /// "Custom Setup".
    readonly property string compositeDevice: win.mic.length > 0 && win.mic === win.speaker ? win.mic : qsTr("Custom Setup")

    // Teams' narrow audio card (testpc2, 2026-12-09, a 700 wide window):
    // the chosen option's name 19 in (14/600) and "More audio options" (a
    // 32 x 23 chevron, 12 from the right) in a 54 tall header; under
    // Computer audio the mic (glyph at 22, its device at 54, its switch),
    // a divider, the speaker's button and device on one row, and "Test mic
    // and speaker" centred under them.
    component NarrowAudio: Rectangle {
        // (Its mic switch: the auto-mute note's anchor when narrow.)
        readonly property Item micToggle: narrowMicToggle
        id: na
        width: win.narrowW
        height: 54 + (win.audio === "computer" ? 86 : win.audio === "room" ? 89.2 : 89.3)
        radius: 4
        color: win.th.surface; border.color: win.th.dividerSoft; border.width: 0.67
        Text {
            x: 19; y: 17; height: 20
            width: parent.width - 19 - 56
            elide: Text.ElideRight
            verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
            text: win.audio === "computer" ? win.compositeDevice : (win.audioChoices.find(c => c.key === win.audio) || {}).title || ""
            font.family: win.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
            color: win.th.text
        }
        Rectangle {
            id: moreAudio
            x: parent.width - 12 - width; y: 15.5; width: 32; height: 23; radius: 4
            color: moreAudioHover.hovered ? win.th.rowHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "chevron-down-20"; size: 20; color: win.th.onFill(moreAudio, win.connecting ? win.th.disabled : win.brand) }
            HoverHandler { id: moreAudioHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { enabled: !win.lobby && !win.connecting; onTapped: audioMenu.opened ? audioMenu.close() : audioMenu.open() }
            QC.ToolTip.visible: moreAudioHover.hovered
            QC.ToolTip.delay: 500
            QC.ToolTip.text: qsTr("More audio options")
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("More audio options")
            Accessible.onPressAction: audioMenu.open()
            // Teams' popover: above the chevron, its right edge on the
            // chevron's; options 48 tall (glyph 20 at 12, the title 14 and
            // its subtitle 12 at 43, a check for the chosen one).
            Connections { target: win; function onNarrowAudioMenuForTestSignal(open) { if (open) audioMenu.open(); else audioMenu.close() } }
            QC.Popup {
                id: audioMenu
                x: moreAudio.width - width
                y: -height - 2
                width: 282; padding: 4
                background: FluentSurface { depth: 16; radius: 4; color: win.th.surface }
                contentItem: Column {
                    Repeater {
                        model: win.audioChoices
                        Rectangle {
                            id: ac
                            required property var modelData
                            readonly property bool chosen: win.audio === modelData.key
                            width: 274; height: 48; radius: 4
                            color: acHover.hovered && modelData.usable ? win.th.rowHover : "transparent"
                            opacity: modelData.usable ? 1 : 0.45
                            FluentIcon {
                                x: 9; anchors.verticalCenter: parent.verticalCenter
                                name: ac.chosen && ac.modelData.key === "computer" ? "desktop-speaker-20-filled" : ac.modelData.icon; size: 20
                                color: win.th.onFill(ac, ac.chosen ? win.brand : win.th.textStrong)
                            }
                            Column {
                                x: 39; anchors.verticalCenter: parent.verticalCenter
                                Text { textFormat: Text.PlainText; text: ac.modelData.title; font.family: win.th.font; font.pixelSize: 14; color: win.th.onFill(ac, win.th.text) }
                                Text { textFormat: Text.PlainText; text: ac.modelData.sub; font.family: win.th.font; font.pixelSize: 12; color: win.th.onFill(ac, win.th.textSecondary) }
                            }
                            FluentIcon {
                                visible: ac.chosen
                                anchors.right: parent.right; anchors.rightMargin: 12
                                anchors.verticalCenter: parent.verticalCenter
                                name: "checkmark-20"; size: 20; color: win.th.onFill(ac, win.brand)
                            }
                            HoverHandler { id: acHover; cursorShape: ac.modelData.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
                            TapHandler { enabled: ac.modelData.usable; onTapped: { win.audio = ac.modelData.key; audioMenu.close() } }
                            Accessible.role: Accessible.RadioButton
                            Accessible.name: ac.modelData.title + " " + ac.modelData.sub
                            Accessible.checked: ac.chosen
                        }
                    }
                }
            }
        }
        Rectangle { y: 54; width: parent.width; height: win.th.tableBorder; color: win.th.dividerSoft }
        // Computer audio: the devices on one row.
        Item {
            visible: win.audio === "computer"
            y: 54.67; width: parent.width; height: parent.height - y
            FluentIcon { x: 22; y: 13; name: win.micOn ? "mic-24" : "mic-off-24"; size: 20; color: win.connecting ? win.th.disabled : win.th.textStrong }
            DeviceTrigger { id: narrowMic; x: 54; y: 11; maxWidth: Math.max(40, na.width / 2 - 65 - 54 - 8); label: win.mic; mic: true; onClicked: win.openDeviceFlyout(narrowMic, "mic") }
            // (The mic's half and the speaker's meet at the middle.)
            Toggle {
                id: narrowMicToggle
                x: na.width / 2 - 65; y: 13
                on: win.micOn
                onToggled: v => { win.micOn = v; win.micToggled = true; autoMuteTip.hide() }
                Accessible.name: qsTr("Microphone")
            }
            Rectangle { x: na.width / 2; y: 9; width: 1; height: 28; color: win.th.dividerSoft }
            Rectangle {
                id: narrowSpeaker
                x: na.width / 2 + 25; y: 5; width: 33; height: 36; radius: 4
                color: nsHover.hovered ? win.th.rowHover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: win.speakerOn ? "speaker" : "speaker-mute-20"; size: 20; color: win.th.onFill(narrowSpeaker, win.connecting ? win.th.disabled : win.th.textStrong) }
                HoverHandler { id: nsHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: win.speakerOn = !win.speakerOn }
                Accessible.role: Accessible.Button
                Accessible.name: win.speakerTip
                Accessible.onPressAction: win.speakerOn = !win.speakerOn
            }
            DeviceTrigger { id: narrowSpk; x: na.width / 2 + 57; y: 11; maxWidth: Math.max(40, na.width / 2 - 57 - 12); label: win.speaker; onClicked: win.openDeviceFlyout(narrowSpk, "speaker") }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter; y: 47
                text: qsTr("Test mic and speaker")
                font.family: win.th.font; font.pixelSize: 14
                color: win.brandForeground1
                // (In the lobby too, as Teams 26334's; s40.)
                TapHandler { onTapped: audioTest.start() }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                Accessible.role: Accessible.Button
                Accessible.name: text
            }
        }
        // Phone audio and Don't use audio: their text.
        Text {
            visible: win.audio === "phone" || win.audio === "none"
            x: 18; y: 54.67 + (parent.height - 54.67 - height) / 2; width: parent.width - 36
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: win.audio === "phone" ? qsTr("We'll give you a number to call after you join, or we can call you.") : qsTr("Join with your microphone and speakers off to avoid audio disruptions.")
            font.family: win.th.font; font.pixelSize: win.th.base
            lineHeight: 20; lineHeightMode: Text.FixedHeight
            color: win.th.textSecondary
        }
        // Room audio: Teams' room picker.
        // (Its box fits the card: the window may be as narrow as 374.)
        RoomPicker { visible: win.audio === "room"; x: 18; y: 54.67 + 16; width: Math.min(383.8, na.width - 36) }
    }

    // Fluent switch: a 40 x 20 pill.
    component Toggle: Rectangle {
        id: tg
        property bool on
        property bool usable: true
        /// Turned off for good (your policy): drawn disabled.
        property bool blocked: false
        signal toggled(bool on)
        width: 40; height: 20; radius: 10
        // (Disabled while connecting: Fluent's disabled switch.)
        readonly property bool off: win.connecting || tg.blocked
        color: off ? (on ? win.th.disabled : "transparent") : on ? win.checkedFill : "transparent"
        border.color: off ? (on ? "transparent" : win.th.disabled) : on ? "transparent" : win.th.textStrong
        Rectangle {
            width: 14; height: 14; radius: 7
            anchors.verticalCenter: parent.verticalCenter
            x: tg.on ? parent.width - width - 3 : 3
            color: tg.off ? (tg.on ? win.th.hc("white", "#000000") : win.th.disabled) : tg.on ? win.th.hc("white", "#000000") : win.th.textStrong
        }
        readonly property bool hovered: tgHover.hovered
        TapHandler { enabled: tg.usable; onTapped: tg.toggled(!tg.on) }
        HoverHandler { id: tgHover; cursorShape: tg.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
        // (An assistive technology's toggle or press switches it as a
        // click does: TASK-0662.)
        Accessible.role: Accessible.CheckBox
        Accessible.checkable: true
        Accessible.checked: on
        Accessible.onToggleAction: if (tg.usable) tg.toggled(!tg.on)
        Accessible.onPressAction: if (tg.usable) tg.toggled(!tg.on)
    }

    component Radio: Row {
        id: radio
        property bool on
        property string label
        /// High contrast: on Teams' #1AEBFF selected card (black ring, dot
        /// and label), or unavailable (#3FF23F).
        property bool highlighted: false
        property bool unusable: false
        // High contrast in the lobby (Teams 26334, s40 2026-12-19): every
        // ring and dot #3FF23F (the chosen one's on its #1AEBFF band, the
        // others lost in their #3FF23F cards), every label black.
        readonly property string ink: !win.th.highContrast ? "" : win.lobby ? "#3FF23F" : highlighted ? "#000000" : unusable || win.connecting ? "#3FF23F" : "#FFFFFF"
        // Connecting (Teams, testpc2 2026-12-09) and in the lobby (Teams
        // 26334, s39 2026-12-19): the radios disabled, the chosen one's
        // label as it was, the others' greyed (#BDBDBD), rings grey.
        readonly property bool off: win.connecting || win.lobby
        spacing: 12
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: 20; height: 20; radius: 10
            color: "transparent"; border.color: radio.ink.length ? radio.ink : radio.off ? win.th.disabled : parent.on ? win.brand : win.th.textStrong; border.width: 1
            Rectangle { visible: radio.on; anchors.centerIn: parent; width: 12; height: 12; radius: 6; color: radio.ink.length ? radio.ink : radio.off ? win.th.disabled : win.brand }
        }
        Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: parent.label; font.family: win.th.font; font.pixelSize: win.th.base; font.weight: Font.DemiBold; color: win.th.highContrast && (win.lobby || radio.unusable) ? "#000000" : radio.ink.length ? radio.ink : radio.off && !radio.on ? win.th.disabled : win.th.textStrong }
        Accessible.role: Accessible.RadioButton
        Accessible.name: label
        Accessible.checked: on
    }
    // Teams' "More video effects" pane before joining.
    VideoEffectsPane {
        id: effectsPane
        visible: win.effectsPaneOpen && win.lobbyPaneW === 0
        anchors { top: titleRow.bottom; bottom: parent.bottom; right: parent.right }
        width: 360
        inCall: false
        avatarsOnly: win.effectsPaneKind === "avatars"
        cameraOn: win.cameraOn
        onClosed: win.effectsPaneOpen = false
        onGreenScreenSettings: win.greenScreenSettings()
    }
    /// The effects pane's "Green screen settings".
    signal greenScreenSettings()
    component Cell: Item { width: 82; height: 50 }
    // The Lobby pane.
    Rectangle {
        visible: win.lobbyPaneW > 0
        anchors { top: titleRow.bottom; bottom: parent.bottom; right: parent.right }
        width: 360
        color: theme.surface
        Item {
            width: parent.width; height: 58
            Text {
                x: 20; anchors.verticalCenter: parent.verticalCenter
                text: qsTr("Lobby")
                font.family: theme.font; font.pixelSize: 18; font.weight: Font.Bold
                color: theme.text
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            Rectangle {
                id: hcFill5
                x: parent.width - 16 - 32; anchors.verticalCenter: parent.verticalCenter
                width: 32; height: 30; radius: 4
                color: lpClose.hovered ? theme.hover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: theme.onFill(hcFill5, theme.textStrong) }
                HoverHandler { id: lpClose; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: win.lobbyPaneOpen = false }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Close chat pane")
            }
        }
        Rectangle {
            id: lpBanner
            y: 61; width: parent.width; height: lpBannerText.implicitHeight + 10 + 1.33
            color: theme.pick("#F0F0F0", "#2E2E2E", "#000000")
            Rectangle { width: parent.width; height: win.th.tableBorder; color: theme.divider }
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: win.th.tableBorder; color: theme.divider }
            Text {
                id: lpBannerText
                x: 16.7; y: 5.67; width: parent.width - 33.3
                wrapMode: Text.Wrap
                text: qsTr("Only organizers and people in the lobby can view these messages.")
                font.family: theme.font; font.pixelSize: 12; lineHeight: 17.14; lineHeightMode: Text.FixedHeight
                color: theme.textStrong
            }
        }
        // (Made the first time the pane opens; TASK-0484.)
        Loader {
            anchors { top: lpBanner.bottom; left: parent.left; right: parent.right; bottom: parent.bottom }
            property bool made: false
            readonly property bool wanted: win.lobbyPaneW > 0
            onWantedChanged: if (wanted) made = true
            active: made || wanted
            sourceComponent: Conversation {
                pane: true; popout: true
                readOnly: true
                noAvatars: true
                chatId: callBackend.callLobbyThread
                chatName: qsTr("Lobby")
                isGroup: true
                messages: win.lobbyMessages
                paneTitle: ""
                hideHeader: true
            }
        }
    }
    // Teams' pre-join footer: "Need help?" (12 px, underlined, its
    // needHelpLink), centred 16 from the bottom.
    Text {
        id: helpLink
        // Wide: Teams 26334's footer link is a 76.3-wide box (the text, then
        // 16.3 to spare) centred in the footer, or 20 left of centre with the
        // theme's info button after it; the text sits at the box's left (ink
        // read 2026-12-18/19 with and without a theme: 534 and 554 of 1184,
        // where OST's was centred, 8 further right).
        x: win.narrow ? (parent.width - width) / 2 : parent.width / 2 + (brandInfo.visible ? -20 : 0) - 38.15
        // (Narrow: in the flow, 28 under the buttons, as Teams' reflow.)
        // (Wide: Teams 26334's footer row is 32 tall, 8 above and below the
        // link, at the window's foot: the link at 688 of 712 in Light and
        // Dark (s39, s40). The theme's 24 px info button makes the row
        // taller, the link at 686 (s37, s38). High contrast draws a 1 px
        // frame round the window, so its row ends 2 higher: 686 (s40, the
        // footer's DOM read 2026-12-19).)
        y: win.narrow ? buttonsRow.y + 32 + 28 : parent.height - (brandInfo.visible || theme.highContrast ? 10 : 8) - height
        text: qsTr("Need help?")
        font.family: theme.font; font.pixelSize: 12; font.underline: true
        color: win.brandForeground1
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: backend.openExternal("https://support.microsoft.com/en-us/office/join-a-teams-meeting-078e9868-f1aa-4414-8bb9-ee88e9236ee4") }
        Accessible.role: Accessible.Link
        Accessible.name: text
    }
    // A themed meeting's branding disclaimer (TASK-0884): Teams' footer adds
    // Fluent's InfoButton after "Need help?" when the meeting is branded
    // (calling-app's footer, isMeetingBranded; none in High contrast, where
    // there's no theme). 24 x 24, named "information", its Info 16 icon
    // NeutralForeground2 (#424242, #D6D6D6 read live, s36 2026-12-18), the
    // brand's link hover when hovered or open. Its popover reads "Custom
    // images aren't reviewed by Microsoft. Learn more", the link ECS
    // brandingDisclaimerLearnMoreLink (opened in the browser).
    QC.AbstractButton {
        id: brandInfo
        visible: helpLink.visible && win.themed && !win.narrow
        x: parent.width / 2 + 18.14
        anchors.verticalCenter: helpLink.verticalCenter
        width: 24; height: 24
        padding: 0
        focusPolicy: Qt.StrongFocus
        hoverEnabled: true
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("information")
        readonly property bool lit: hovered || brandNote.opened
        contentItem: Item {
            FluentIcon {
                anchors.centerIn: parent
                name: brandInfo.lit ? "info-16" : "info-16-regular"; size: 16
                color: brandInfo.lit ? win.brandLinkHover : theme.pick("#424242", "#D6D6D6", "#FFFFFF")
            }
        }
        background: Rectangle {
            color: "transparent"; radius: 4
            border.width: brandInfo.visualFocus ? 2 : 0
            border.color: theme.pick("#000000", "#FFFFFF", "#FFFFFF")
        }
        Keys.onReturnPressed: brandInfo.click()
        Keys.onEnterPressed: brandInfo.click()
        onClicked: brandNote.opened ? brandNote.close() : brandNote.open()
    }
    /// ECS calling.brandingDisclaimerLearnMoreLink (Teams' production value
    /// by default).
    readonly property string brandingLearnMoreLink: {
        try {
            const v = JSON.parse(core.ecsSetting("calling", "brandingDisclaimerLearnMoreLink") || "null")
            if (typeof v === "string" && /^https:\/\//.test(v)) return v
        } catch (e) {}
        return "https://support.microsoft.com/office/use-meeting-themes-for-teams-meetings-fbfd826d-1112-4790-918a-5a82cac8250e"
    }
    QC.Popup {
        id: brandNote
        parent: brandInfo
        // Fluent InfoButton's popover as Teams 26334 draws it (s37,
        // 2026-12-19): 264 wide (its max), 12 padding inside a 1 px clear
        // border, radius 4, shadow 16, #FFFFFF / #292929; Caption 12/16
        // text in NeutralForeground1, "Learn more" the accent foreground,
        // underlined. It sits 6 above the button from 1.14 left of it, its
        // 8.5 px arrow centred on the button.
        x: -1.14; y: -height - 6
        width: Math.min(264, noteText.implicitWidth + 26)
        padding: 13
        // (Focus, so Escape reaches it and closes only the note.)
        focus: true
        closePolicy: QC.Popup.CloseOnEscape | QC.Popup.CloseOnPressOutsideParent
        background: Item {
            FluentSurface { anchors.fill: parent; depth: 16; radius: 4; color: theme.pick("#FFFFFF", "#292929", "#000000") }
            Rectangle {
                x: 13.14 - width / 2; y: parent.height - 1 - height / 2
                width: 8.49; height: 8.49; rotation: 45
                color: theme.pick("#FFFFFF", "#292929", "#000000")
            }
        }
        // The note as one keyboard stop, a link named with the whole note as
        // Teams' (its Learn more's aria-label is the sentence and the link):
        // Tab reaches it, Enter or Space opens Learn more, its focus ring
        // only for the keyboard; the mouse opens it from the inline link.
        contentItem: QC.Control {
            id: noteLink
            padding: 0
            focusPolicy: Qt.TabFocus
            focus: true
            Accessible.role: Accessible.Link
            Accessible.name: qsTr("Custom images aren't reviewed by Microsoft.") + " " + qsTr("Learn more")
            Accessible.onPressAction: win.core.openExternal(win.brandingLearnMoreLink)
            Keys.onReturnPressed: win.core.openExternal(win.brandingLearnMoreLink)
            Keys.onEnterPressed: win.core.openExternal(win.brandingLearnMoreLink)
            Keys.onSpacePressed: win.core.openExternal(win.brandingLearnMoreLink)
            contentItem: Text {
                id: noteText
                width: Math.min(implicitWidth, 238)
                wrapMode: Text.Wrap
                textFormat: Text.StyledText
                linkColor: win.brandForeground1
                font.family: theme.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
                color: theme.text
                text: theme.esc(qsTr("Custom images aren't reviewed by Microsoft.")) + " <a href=\"learn-more\">" + theme.esc(qsTr("Learn more")) + "</a>"
                onLinkActivated: win.core.openExternal(win.brandingLearnMoreLink)
                HoverHandler { cursorShape: noteText.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
                Accessible.ignored: true
            }
            background: Rectangle {
                visible: noteLink.visualFocus
                anchors.fill: parent; anchors.margins: -2; radius: 2
                color: "transparent"; border.width: 2
                border.color: theme.pick("#000000", "#FFFFFF", "#FFFFFF")
            }
        }
    }
    // The device rows' pickers: Teams' audio flyout in its speakerOnly /
    // microphoneOnly mode, under the row.
    function openDeviceFlyout(trigger, mode) {
        deviceFlyout.mode = mode
        // Its meter needs the microphone open (no call yet).
        callBackend.audioTestMeter(mode === "mic")
        deviceFlyout.parent = trigger
        deviceFlyout.x = 0; deviceFlyout.y = trigger.height + 4
        deviceFlyout.open()
    }
    AudioFlyout {
        id: deviceFlyout
        muted: !win.micOn
        onToggleMute: win.micOn = !win.micOn
        onMoreAudioSettings: win.moreAudioSettings()
        onClosed: { win.devicesRev++; callBackend.audioTestMeter(false) }
    }
    // The camera ⌄: "Camera", your cameras, a divider and "More video
    // settings" (Teams' video flyout in its pre-join mode, measured on
    // testpc2 2026-12-09: 360 wide, 17 in; the divider 9 under the list,
    // the button 125 x 33 under it, 11 from the bottom).
    QC.Popup {
        id: cameraFlyout
        x: 0; y: parent ? parent.height + 4 : 0
        width: 359.3; padding: 0
        height: camCol.implicitHeight + 13.7 + 11
        background: FluentSurface { depth: 16; radius: 4; color: theme.surface }
        property var cameras: []
        property string current: ""
        /// Why there's no camera when the desktop's privacy settings block
        /// it (and where to allow it), else "".
        property string blocked: ""
        onOpened: { try { const d = JSON.parse(callBackend.videoDevices()); cameras = d.devices || []; current = d.current || ""; cameraFlyout.blocked = cameraFlyout.cameras.length ? "" : d.blocked || "" } catch (e) { cameras = [] } }
        Column {
            id: camCol
            x: 16.7; y: 13.7; width: 326
            Text {
                width: 326; height: 16; verticalAlignment: Text.AlignVCenter
                text: qsTr("Camera")
                font.family: theme.font; font.pixelSize: 12
                color: theme.text
            }
            Text {
                visible: cameraFlyout.cameras.length === 0
                width: 326; height: visible ? Math.max(34.3, implicitHeight + 8) : 0; verticalAlignment: Text.AlignVCenter
                wrapMode: Text.Wrap
                // (Blocked by the desktop's privacy settings: said as such.)
                text: cameraFlyout.blocked || qsTr("No camera is connected")
                textFormat: Text.PlainText
                font.family: theme.font; font.pixelSize: 14
                color: theme.textSecondary
            }
            Repeater {
                model: cameraFlyout.cameras
                Item {
                    id: camRow
                    required property var modelData
                    readonly property bool chosen: cameraFlyout.current === modelData.path
                    width: 326; height: 34.3
                    FluentIcon { x: 4; anchors.verticalCenter: parent.verticalCenter; name: camRow.chosen ? "radio-on-20" : "radio-off-20"; size: 20; color: camRow.chosen ? win.brand : theme.textSecondary }
                    Text {
                        x: 26; anchors.verticalCenter: parent.verticalCenter; width: 300
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: camRow.modelData.name
                        font.family: theme.font; font.pixelSize: 14
                        color: camRow.chosen ? theme.text : theme.textSecondary
                    }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler {
                        onTapped: {
                            if (camRow.chosen) return
                            cameraFlyout.current = camRow.modelData.path
                            callBackend.setCameraDevice(camRow.modelData.path)
                            // The preview follows the new camera (off if it
                            // can't open).
                            if (win.cameraOn) {
                                callBackend.setCameraPreview(false)
                                if (!callBackend.setCameraPreview(true)) win.cameraOn = false
                            }
                        }
                    }
                    Accessible.role: Accessible.RadioButton
                    Accessible.name: camRow.modelData.name
                    Accessible.checked: camRow.chosen
                }
            }
            Item { width: 326; height: 9 }
            Rectangle { width: 326; height: 1; color: theme.dividerSoft }
            Item { width: 326; height: 8 }
            Rectangle {
                id: moreVideo
                width: 125; height: 33; radius: 4
                color: moreVideoHover.hovered ? theme.menuHover : "transparent"
                Text {
                    x: 2; anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("More video settings")
                    font.family: theme.font; font.pixelSize: 14
                    color: theme.onFill(moreVideo, theme.textSecondary)
                }
                HoverHandler { id: moreVideoHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { cameraFlyout.close(); win.moreVideoSettings() } }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("More video settings")
                Accessible.onPressAction: { cameraFlyout.close(); win.moreVideoSettings() }
            }
        }
    }
    function audioTestForTest() { return audioTest }
    /// Open a device picker ("mic", "speaker", "camera"), or close them ("").
    function deviceFlyoutForTest(which) {
        deviceFlyout.close(); cameraFlyout.close()
        if (which === "mic") openDeviceFlyout(micTrigger, "mic")
        else if (which === "speaker") openDeviceFlyout(speakerTrigger, "speaker")
        else if (which === "camera") { cameraFlyout.parent = camTrigger; cameraFlyout.open() }
    }
    AudioTestDialog {
        id: audioTest
        onClosed: win.devicesRev++
    }
    // A device row's picker trigger (Teams' transparent popover button:
    // the device's name, then a 12 px ⌄ 6 after it).
    component DeviceTrigger: Item {
        id: dt
        property string label
        property real maxWidth: 300
        property bool mic: false
        signal clicked()
        width: Math.min(dtText.implicitWidth, maxWidth - 18) + 18; height: 24
        Text {
            id: dtText
            width: Math.min(implicitWidth, dt.maxWidth - 18)
            anchors.verticalCenter: parent.verticalCenter
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: dt.label
            font.family: theme.font; font.pixelSize: theme.base
            color: win.connecting ? win.th.disabled : dtHover.hovered ? win.brandForeground1 : win.th.textStrong
        }
        FluentIcon { x: dtText.width + 6; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 12; color: win.connecting ? win.th.disabled : dtHover.hovered ? win.brandForeground1 : win.th.textStrong }
        HoverHandler { id: dtHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: dt.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: dt.mic ? qsTr("Selected microphone: %1, open microphone options").arg(dt.label) : qsTr("Selected speaker: %1, open speaker options").arg(dt.label)
    }
    CompanionSelection {
        id: companionView
        anchors.fill: parent; anchors.topMargin: titleRow.height
        z: 9
        visible: win.companion && win.retryReason === ""
        onAddDevice: win.addThisDevice()
        onTransfer: win.transferToThisDevice()
    }
    function companionForTest() { return companionView }
    RetryScreen {
        anchors.fill: parent; anchors.topMargin: titleRow.height
        z: 10
        visible: win.retryReason !== ""
        reason: win.retryReason
        onRetry: { win.retryReason = ""; win.rejoin() }
        onDismiss: { win.retryReason = ""; win.close() }
    }
    // High contrast: Teams 26334 draws a 1 px #FFFFFF frame round the whole
    // window (s40, 2026-12-19: its edge pixels white all round). Teams'
    // content sits inside it, 1 px in; OST's isn't moved, so it sits 1 px
    // higher and further left there (the footer link already takes
    // Teams' 686).
    Rectangle {
        visible: theme.highContrast
        anchors.fill: parent
        z: 1000
        color: "transparent"
        border.width: 1; border.color: "#FFFFFF"
    }
}
