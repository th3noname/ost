import QtQuick
import QtQuick.Window
import QtQuick.Controls.Basic as QC
import com.ost.desktop

// The pre-join window, as Teams desktop shows it before a meeting
// (measured at 1x): "Meeting join | <title>", the logo, title and time;
// the camera panel (off) on the left; the audio choices on the right
// (Computer audio with the mic switch and your devices); Cancel and
// Join now. Choices OST can't offer yet are shown disabled.
Window {
    id: win
    // Teams' "Always use dark theme for calls and meetings" (Settings ▸
    // Appearance): this window's own theme, dark then even in Light.
    Theme {
        id: theme
        dark: window.appTheme.dark || window.callsDark
        classic: window.appTheme.classic
        highContrast: window.appTheme.highContrast
        hoverCard: window.appTheme.hoverCard
        zoom: window.appTheme.zoom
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
    /// Teams' audio choices: "computer", "room" or "none" (Don't use audio).
    property string audio: "computer"
    /// The audio choices fill the preview's height (Teams, measured
    /// 2026-11-15): unselected choices are 41 tall under Computer audio's
    /// devices, else 44.7.
    readonly property real otherCardHeight: audio === "computer" ? 41 : 44.7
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
        backend.setSetting("speakerDevice", d.speaker)
        backend.setSetting("micDevice", d.microphone)
        if (d.camera) backend.setSetting("cameraDevice", d.camera)
    }
    signal roomPickerOpenForTest()
    function roomPickerForTest() { roomPickerOpenForTest() }
    /// The split Join now's menu (an event we present in), opened.
    signal joinMenuOpenForTest()
    function findRooms() {
        room = null
        try { rooms = JSON.parse(backend.roomDevices()) } catch (e) { rooms = { devices: [], select: null, suggest: false } }
        if (rooms.select && !backend.personalAccount) pickRoom(rooms.select)
        // Teams' Other Suggestions (the tenant's rooms) and Nearby.
        suggestedRooms = []; searchedRooms = []; roomQuery = ""
        backend.tenantRooms("")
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
        try { nearby = JSON.parse(backend.nearbyRooms(win.visible && audio === "room")) } catch (e) {}
    }
    Timer { interval: 2000; repeat: true; running: win.visible && win.audio === "room"; onTriggered: win.refreshNearby() }
    onAudioChanged: refreshNearby()
    Connections {
        target: backend
        function onTenantRoomsReady(query, json) {
            let list = []
            try { list = JSON.parse(json) } catch (e) {}
            if (!query) win.suggestedRooms = list
            else if (query.trim() === win.roomQuery.trim()) win.searchedRooms = list
        }
    }
    /// Teams' search: 300 ms after typing stops.
    Timer { id: roomSearchDebounce; interval: 300; onTriggered: if (win.roomQuery.trim()) backend.tenantRooms(win.roomQuery.trim()) }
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
    readonly property var eventJoin: backend.prejoinEventJson ? JSON.parse(backend.prejoinEventJson) : null
    /// Opened from a link (TASK-0369) with no calendar event: the title
    /// and times come from the meeting once its call is preheated, as
    /// Teams' pre-join shows them.
    property bool titleFromDetails: false
    onTitleFromDetailsChanged: takeDetails()
    function takeDetails() {
        if (!backend.prejoinInfoJson || !win.visible) return
        const i = JSON.parse(backend.prejoinInfoJson)
        if (win.titleFromDetails && i.title) win.subject = i.title
        if (!win.timesKnown) win.setTimes(i.start, i.end)
    }
    Connections {
        target: backend
        function onPrejoinInfoJsonChanged() { win.takeDetails() }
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
        if (!lobby || !backend.callLobbyThread) return []
        const all = backend.threadWindowsJson ? JSON.parse(backend.threadWindowsJson) : {}
        return (all["win:" + backend.callLobbyThread] || []).filter(m => m.kind === "message" && !m.mine)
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
    property string pickerTab: "effects"
    readonly property bool avatarsShown: visible && effectsOpen && avatarsOffered && pickerTab === "avatars"
    onAvatarsShownChanged: {
        videoEffects.avatarViews += avatarsShown ? 1 : -1
        if (avatarsShown && !cameraOn && !videoEffects.avatarCamera) videoEffects.setAvatarCamera(true)
    }
    /// The avatar is previewed in the camera panel.
    readonly property bool avatarPreview: visible && !cameraOn && avatarsOffered && videoEffects.avatarCamera && !!videoEffects.avatarId
    onAvatarPreviewChanged: if (!cameraOn) backend.setCameraPreview(avatarPreview)
    onEffectsPaneOpenChanged: if (effectsPaneOpen) lobbyPaneOpen = false
    onLobbyPaneOpenChanged: if (lobbyPaneOpen) effectsPaneOpen = false
    readonly property real sidePaneW: lobbyPaneW > 0 ? lobbyPaneW : effectsPaneOpen ? 360 : 0
    // Teams opens the pane when the first message arrives.
    onLobbyMessagesChanged: if (lobbyMessages.length > 0 && !lobbySeen) { lobbySeen = true; lobbyPaneOpen = true }
    property bool lobbySeen: false
    onLobbyChanged: if (!lobby) { lobbyPaneOpen = false; lobbySeen = false }
    property string lobbyChatOpen: ""
    Connections {
        target: backend
        function onCallLobbyThreadChanged() {
            if (!win.lobby) return
            if (win.lobbyChatOpen) backend.closeChatWindow(win.lobbyChatOpen)
            win.lobbyChatOpen = backend.callLobbyThread
            if (win.lobbyChatOpen) backend.openChatWindow(win.lobbyChatOpen)
        }
    }
    // The pre-join content shrinks to fit beside the pane, as Teams' does.
    readonly property real fit: Math.min(1, (contentItem.width - sidePaneW - 48) / (508 + 16 + 449))

    width: 1280; height: 680
    minimumWidth: 1000; minimumHeight: 640
    color: theme.pane
    title: qsTr("Meeting join | %1").arg(subject)

    function openMeetNow(channel, subj, rootId) {
        fromLink = false; accountsDialog.close()
        companion = false; transfer = false
        meetNow = true; meetChannel = channel; meetRoot = rootId || ""; joinUrl = ""; subject = subj; createdSubject = subj
        micOn = true; audio = "computer"; cameraOn = false
        effectsOpen = false; effectsPaneOpen = false
        findRooms()
        // A meeting started now has no dial-in to look up yet.
        backend.checkPrejoinPhone("")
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
        micOn = true; audio = "computer"; cameraOn = false
        effectsOpen = false; effectsPaneOpen = false
        retryReason = ""
        findRooms()
        backend.checkPrejoinPhone(url)
        show(); raise(); requestActivate()
        titleField.forceActiveFocus(); titleField.cursorPosition = titleField.text.length
    }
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
        micOn = true; audio = "computer"; cameraOn = false
        effectsOpen = false; effectsPaneOpen = false
        retryReason = ""
        transfer = false
        companion = backend.inMeetingElsewhere(url)
        if (!companion) {
            findRooms()
            backend.checkPrejoinPhone(url)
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
        backend.checkPrejoinPhone(joinUrl)
    }
    /// Teams' PSTN state for this meeting before joining
    /// (Backend::check_prejoin_phone): checked, then available.
    readonly property var phoneState: backend.prejoinPhoneJson ? JSON.parse(backend.prejoinPhoneJson) : ({ checked: false, available: false })
    readonly property bool phoneChecked: !!phoneState.checked
    readonly property bool phoneAvailable: !!phoneState.available
    // Teams keeps your last audio choice (prejoinScreenSelectedAudio):
    // Phone audio comes back once the meeting is known to offer it.
    onPhoneAvailableChanged: if (phoneAvailable && audio === "computer" && backend.setting("prejoinAudio") === "phone") audio = "phone"
    readonly property bool canJoin: !lobby && (audio !== "room" || !!room)
    // Teams names the devices in use (the system's default by its own
    // name), as their pickers do.
    property int devicesRev: 0
    readonly property var audioDevices: { devicesRev; try { return JSON.parse(backend.audioDevices()) } catch (e) { return {} } }
    // (A saved device that isn't connected: the one in use, the default.)
    readonly property string mic: { devicesRev; const v = backend.setting("micDevice"); return v && v !== "default" && (audioDevices.inputs || []).indexOf(v) >= 0 ? v : audioDevices.defaultInput || qsTr("Default microphone") }
    readonly property string speaker: { devicesRev; const v = backend.setting("speakerDevice"); return v && v !== "default" && (audioDevices.outputs || []).indexOf(v) >= 0 ? v : audioDevices.defaultOutput || qsTr("Default speaker") }
    /// More audio settings (the device flyouts): Settings ▸ Devices.
    signal moreAudioSettings()

    Shortcut { sequence: "Escape"; onActivated: win.cancel() }
    /// Join now.
    function joinNow() {
        if (win.audio === "computer" || win.audio === "phone") backend.setSetting("prejoinAudio", win.audio)
        win.close()
        // Teams joins with the computer's audio only for Computer audio or a
        // connected room device; a tenant room brings its own (added once in
        // the meeting).
        const computer = win.audio === "computer" || (win.audio === "room" && !!win.room && !!win.room.speaker)
        // An avatar chosen: you join with it as your video (Teams); none:
        // your camera stays the camera.
        const avatar = win.avatarsOffered && videoEffects.avatarCamera && !!videoEffects.avatarId
        if (videoEffects.avatarCamera && !videoEffects.avatarId) videoEffects.setAvatarCamera(false)
        win.join(computer && win.micOn, computer, win.cameraOn || avatar)
    }
    function cancel() {
        win.close()
        if (win.lobby) win.leaveLobby(); else win.cancelled()
    }
    onCameraOnChanged: {
        // Your camera on: your camera again, not the avatar ("To enable
        // avatars, turn off camera").
        if (cameraOn && videoEffects.avatarCamera) { backend.setCameraPreview(false); videoEffects.setAvatarCamera(false) }
        pickerTab = cameraOn || !avatarsOffered ? "effects" : "avatars"
        if (cameraOn && !backend.setCameraPreview(true)) cameraOn = false
        else if (!cameraOn) backend.setCameraPreview(avatarPreview)
    }
    // The camera is free again for the call (or for nobody) once we go
    // (closed by the time setCameraPreview returns). Shown again for the
    // lobby with the camera on: your preview again, as Teams.
    onVisibleChanged: {
        // The device rows name what's in use now.
        if (visible) devicesRev++
        if (!visible && (cameraOn || avatarPreview)) backend.setCameraPreview(false)
        else if (visible && cameraOn && !backend.setCameraPreview(true)) cameraOn = false
        // Bluetooth room discovery stops with the pre-join screen.
        if (!visible) backend.nearbyRooms(false)
    }
    Rectangle { anchors.fill: parent; color: theme.pane }

    // Teams' child-window title row: "Meeting join | <title>" and Settings
    // and more (Pin window on top, Zoom, Report a problem; Teams 26304 on
    // winpc, 2026-11-29). The page's places below are Teams' page places,
    // which count this row.
    property bool pinned: false
    flags: Qt.Window | (pinned ? Qt.WindowStaysOnTopHint : 0)
    readonly property Item titleRowForTest: titleRow
    /// The other-device banner under the title row pushes the page down.
    readonly property real bannerHeight: titleRow.height - 32
    readonly property Item titleBoxForTest: titleBox
    ChildWindowTitleBar {
        id: titleRow
        z: 3
        title: win.title
        pinned: win.pinned
        onTogglePin: win.pinned = !win.pinned
    }

    // Teams free's account card, when a meeting link opened the pre-join
    // (Teams 26304, a teams.live.com/meet link clicked in a chat, testpc2
    // 2026-11-29): a card hanging from the top, centred (shadow4, radius 4
    // at the bottom), sized to its content: your picture (40) 13 in, your
    // name (14/20 semibold) and address (12/16) 12 after it, and "Change"
    // (12, brand, underlined) 12 after them and 13 from the right edge.
    // Change opens "Change account or org" (accountsDialog).
    FluentSurface {
        id: accountCard
        visible: win.fromLink && !win.lobby
        depth: 4; radius: 4
        color: theme.surface
        // (Hanging from the title row.)
        y: titleRow.height - 4
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.horizontalCenterOffset: -win.sidePaneW / 2
        width: 13 + 40 + 12 + Math.max(cardName.implicitWidth, cardMail.implicitWidth) + 12 + changeLink.implicitWidth + 13
        height: 65 + 4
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
            color: changeHover.hovered ? theme.brandHover : theme.brand
            HoverHandler { id: changeHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: accountsDialog.open() }
            Accessible.role: Accessible.Link
            Accessible.name: qsTr("Change account or org")
            Accessible.onPressAction: accountsDialog.open()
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
                color: theme.brandFill
                FluentIcon { anchors.centerIn: parent; name: "person-add-20"; size: 20; color: theme.onFill(parent, "white") }
            }
            Text {
                x: 58; anchors.verticalCenter: parent.verticalCenter
                text: qsTr("Add another account")
                font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold
                color: theme.brand
            }
            HoverHandler { id: addHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { accountsDialog.close(); backend.addAccount() } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Add another account")
        }
    }

    Column {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.horizontalCenterOffset: -win.sidePaneW / 2
        // (Under the account card when it shows.)
        y: accountCard.visible ? titleRow.height + accountCard.height - 4 + 24 : 73 + win.bannerHeight
        spacing: 6
        Image {
            anchors.horizontalCenter: parent.horizontalCenter
            source: "../assets/logo.png"; width: 40; height: 40
            sourceSize: Qt.size(80, 80); fillMode: Image.PreserveAspectFit; smooth: true
        }
        Item { width: 1; height: 8 }
        // Meet now: Teams' 28 tall heading 139.76 down (the field under it).
        Item { visible: win.meetNow; width: 1; height: 0.76 }
        // The title, or in the lobby Teams' lobby text in its place.
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            height: win.meetNow ? 28 : implicitHeight
            verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
            text: win.meetNow ? qsTr("OST meeting") : !win.lobby ? win.subject
                : win.presenterConnected ? qsTr("Hi, %1. Someone will let you in shortly.").arg(win.firstName)
                : qsTr("Hi, %1. Someone will let you in when the meeting starts.").arg(win.firstName)
            font.family: theme.font; font.pixelSize: 20; font.weight: Font.DemiBold
            color: theme.text
        }
        // Meet now: the meeting's title, to edit before joining. Teams'
        // Fluent Input (Teams 26304 on winpc, 2026-11-29): a white box
        // 301.33 x 33.33 (radius 4, a 0.67 NeutralStroke1 edge, #C7C7C7
        // under the pointer) 176.76 down, its text (16/500, padded 3) 270
        // wide 15.67 in; a 2 px brand line along its bottom while focused.
        Item {
            visible: win.meetNow
            anchors.horizontalCenter: parent.horizontalCenter
            width: 301.33; height: visible ? 3 + 33.33 : 0
            Rectangle {
                id: titleBox
                y: 3; width: parent.width; height: 33.33; radius: 4
                color: theme.surface
                border.width: theme.highContrast ? 1 : 0.67
                border.color: titleHover.hovered && !titleField.activeFocus ? theme.strokeHover : theme.stroke
                clip: true
                HoverHandler { id: titleHover; cursorShape: Qt.IBeamCursor }
                TextInput {
                    id: titleField
                    x: 15.67; y: 0.67; width: 270; height: 32
                    leftPadding: 3; rightPadding: 3
                    verticalAlignment: TextInput.AlignVCenter
                    text: win.subject
                    onTextEdited: win.subject = text
                    font.family: theme.font; font.pixelSize: 16; font.weight: Font.Medium
                    color: theme.text
                    selectionColor: theme.brand; selectedTextColor: theme.textOnBrand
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
                    color: theme.brand
                }
            }
        }
        Text {
            visible: !win.meetNow && win.timesKnown
            anchors.horizontalCenter: parent.horizontalCenter
            // Teams: "Friday, Nov 6 • 3:00 PM – 3:30 PM PST".
            textFormat: Text.PlainText
            text: theme.fmtDate(win.startTime, "dddd, MMM d") + "  •  " + theme.time(win.startTime) + " – " + theme.time(win.endTime) + " " + theme.fmtDateTime(win.endTime, "t")
            font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold
            color: theme.textStrong
        }
    }

    Row {
        id: panels
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.horizontalCenterOffset: -win.sidePaneW / 2
        scale: win.fit
        transformOrigin: Item.Top
        // (Meet now's field pushes the panels down: Teams' 226.76.)
        y: (win.meetNow ? 226.76 : 211) + win.bannerHeight
        spacing: 16
        // Camera: off, or your live preview (Teams' prejoin-v2-video-
        // preview: mirrored, filling the panel above its bar, inside the
        // 1 px edge).
        Rectangle {
            id: cameraPanel
            width: 508; height: 329 + (win.effectsOpen ? picker.height : 0); radius: 4
            color: theme.surface; border.color: theme.dividerSoft
            VideoFrame {
                id: preview
                visible: (win.cameraOn || win.avatarPreview) && hasFrame
                source: win.cameraOn || win.avatarPreview ? "self" : ""
                x: 1; y: 1; width: parent.width - 2; height: 329 - 45
                radius: 3
                transform: Scale { origin.x: preview.width / 2; xScale: videoEffects.mirror ? -1 : 1 }
            }
            // Avatars: "Select an avatar", or the avatar loading.
            Text {
                visible: !preview.visible && !win.cameraOn && win.avatarsOffered && videoEffects.avatarCamera && !videoEffects.avatarId
                anchors.horizontalCenter: parent.horizontalCenter
                y: (329 - 44 - height) / 2
                text: qsTr("Select an avatar")
                font.family: theme.font; font.pixelSize: 14; font.weight: Font.Bold
                color: theme.textSecondary
            }
            QC.BusyIndicator {
                visible: !preview.visible && win.avatarPreview
                running: visible
                anchors.horizontalCenter: parent.horizontalCenter
                y: (329 - 44 - height) / 2
            }
            Column {
                visible: !preview.visible && !(!win.cameraOn && win.avatarsOffered && videoEffects.avatarCamera)
                anchors.horizontalCenter: parent.horizontalCenter
                y: (329 - 44 - height) / 2
                spacing: 8
                FluentIcon { anchors.horizontalCenter: parent.horizontalCenter; name: "video-off"; size: 20; color: theme.textStrong }
                Text { text: win.cameraOn ? qsTr("Starting camera...") : qsTr("Your camera is turned off"); font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold; color: theme.textStrong }
            }
            Rectangle { y: 329 - 44; width: parent.width; height: 1; color: theme.dividerSoft }
            Row {
                x: 16; y: 329 - 44; height: 44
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
                    anchors.verticalCenter: parent.verticalCenter
                    on: win.cameraOn
                    onToggled: v => win.cameraOn = v
                    Accessible.name: qsTr("Camera")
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
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "video-background-effect-20"; size: 20; color: theme.onFill(hcFill1, win.effectsOpen ? theme.brand : theme.textStrong) }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: win.avatarsOffered ? qsTr("Effects and avatars") : qsTr("Video effects")
                            font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold
                            color: theme.onFill(hcFill1, win.effectsOpen ? theme.brand : theme.textStrong)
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
                x: 1; y: 329; width: parent.width - 2
                readonly property real tabsH: win.avatarsOffered ? 46 : 0
                height: tabsH + (win.pickerTab === "avatars" ? avatarsPart.height : win.cameraOn && videoEffects.quickFilters.length > 0 ? 194 : 114)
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
                                color: ptb.chosen ? theme.brand : theme.strokeHover
                            }
                            HoverHandler { id: ptbHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: win.pickerTab = ptb.modelData.k }
                            Accessible.role: Accessible.PageTab
                            Accessible.name: ptb.modelData.t
                            Accessible.selected: ptb.chosen
                        }
                    }
                }
                Rectangle { visible: win.avatarsOffered; y: 45.3; width: parent.width; height: 0.67; color: theme.pick(Qt.rgba(0, 0, 0, 0.12), Qt.rgba(0, 0, 0, 0.24)) }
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
                    Text {
                        x: 12; height: 18; verticalAlignment: Text.AlignVCenter
                        text: qsTr("Backgrounds")
                        font.family: theme.font; font.pixelSize: 12
                        color: theme.text
                    }
                    Row {
                        x: 9; height: 53.2
                        Cell {
                            EffectTile {
                                x: 4; y: 4; width: 74; height: 42
                                kind: "none"; label: qsTr("None"); accessibleName: qsTr("No background effect")
                                selected: videoEffects.background === "none"
                                onPicked: videoEffects.setBackground("none")
                            }
                        }
                        Cell {
                            EffectTile {
                                x: 4; y: 4; width: 74; height: 42
                                kind: "blur"; label: videoEffects.blurLabel
                                blurKind: videoEffects.blurKind
                                selected: videoEffects.background === "blur"
                                onPicked: videoEffects.setBackground("blur")
                                onBlurPicked: kind => videoEffects.setBlur(kind)
                            }
                        }
                        Repeater {
                            model: videoEffects.catalog.slice(0, 4)
                            Cell {
                                required property var modelData
                                EffectTile {
                                    x: 4; y: 4; width: 74; height: 42
                                    thumb: parent.modelData.thumb; animated: parent.modelData.animated
                                    label: parent.modelData.name; accessibleName: qsTr("%1 background effect").arg(parent.modelData.name)
                                    selected: videoEffects.background === parent.modelData.id
                                    onPicked: videoEffects.setBackground(parent.modelData.id)
                                }
                            }
                        }
                    }
                    // Teams' Filters row: None and its quick-picker filters.
                    Text {
                        visible: videoEffects.quickFilters.length > 0
                        x: 12; height: visible ? 30 : 0; verticalAlignment: Text.AlignVCenter
                        text: qsTr("Filters")
                        font.family: theme.font; font.pixelSize: 12
                        color: theme.text
                    }
                    Row {
                        visible: videoEffects.quickFilters.length > 0
                        x: 9; height: visible ? 50 : 0
                        Cell {
                            EffectTile {
                                x: 4; y: 4; width: 74; height: 42
                                kind: "none"; label: qsTr("None"); accessibleName: qsTr("No video effect selected")
                                selected: videoEffects.filter === ""
                                onPicked: videoEffects.setFilter("")
                            }
                        }
                        Repeater {
                            model: videoEffects.quickFilters
                            Cell {
                                required property var modelData
                                EffectTile {
                                    x: 4; y: 4; width: 74; height: 42
                                    thumb: parent.modelData.thumb
                                    label: parent.modelData.name; accessibleName: parent.modelData.name
                                    selected: videoEffects.filter === parent.modelData.id
                                    onPicked: videoEffects.setFilter(parent.modelData.id)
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
                            color: theme.brand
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
        Column {
            id: audioColumn
            width: 449
            spacing: 6
            Rectangle {
                // Teams shows your devices only under Computer audio.
                width: parent.width; height: win.audio === "computer" ? 189 : win.otherCardHeight; radius: 4
                clip: true
                color: theme.surface; border.color: theme.dividerSoft
                // High contrast: the chosen option's band is #1AEBFF (Teams).
                Rectangle {
                    visible: theme.highContrast && win.audio === "computer"
                    width: parent.width; height: 54; topLeftRadius: 4; topRightRadius: 4
                    color: theme.hcHighlight
                }
                Radio {
                    x: 16; y: 18; on: win.audio === "computer"; label: qsTr("Computer audio")
                    highlighted: win.audio === "computer"; unusable: win.lobby
                    opacity: win.lobby && !theme.highContrast ? 0.45 : 1
                    TapHandler { enabled: !win.lobby; onTapped: win.audio = "computer" }
                }
                Rectangle { y: 54; width: parent.width; height: 1; color: theme.dividerSoft }
                Rectangle { y: 55; width: parent.width; height: parent.height - 56; color: theme.pane }
                Row {
                    x: 18; y: 74; spacing: 12
                    FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: win.micOn ? "mic-24" : "mic-off-24"; size: 20; color: theme.textStrong }
                    DeviceTrigger { id: micTrigger; anchors.verticalCenter: parent.verticalCenter; maxWidth: 300; label: win.mic; mic: true; onClicked: win.openDeviceFlyout(micTrigger, "mic") }
                }
                Toggle {
                    anchors.right: parent.right; anchors.rightMargin: 18; y: 76
                    on: win.micOn
                    onToggled: v => win.micOn = v
                    Accessible.name: qsTr("Microphone")
                }
                Row {
                    x: 18; y: 112; spacing: 12
                    FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "speaker"; size: 20; color: theme.textStrong }
                    DeviceTrigger { id: speakerTrigger; anchors.verticalCenter: parent.verticalCenter; maxWidth: 300; label: win.speaker; onClicked: win.openDeviceFlyout(speakerTrigger, "speaker") }
                }
                // Teams' "Test mic and speaker" (its audio test wizard; the
                // link at the card's end, 17 in, 14 px brand).
                Text {
                    id: testLink
                    anchors.right: parent.right; anchors.rightMargin: 17; y: 152
                    text: qsTr("Test mic and speaker")
                    font.family: theme.font; font.pixelSize: 14
                    font.underline: testHover.hovered
                    color: win.lobby ? theme.disabled : theme.brandForeground1
                    HoverHandler { id: testHover; enabled: !win.lobby; cursorShape: Qt.PointingHandCursor }
                    TapHandler { enabled: !win.lobby; onTapped: audioTest.start() }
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
                width: 449; radius: 4
                height: selected ? phoneHeader.height + 89.3 : win.otherCardHeight
                color: theme.highContrast && selected ? theme.hcHighlight : theme.surface
                border.color: theme.dividerSoft; border.width: 0.67
                Item {
                    id: phoneHeader
                    width: parent.width
                    height: phoneCard.selected ? Math.max(44.7, 330.2 - 3 * win.otherCardHeight - 3 * audioColumn.spacing - 89.3) : parent.height
                    Radio {
                        x: 16; anchors.verticalCenter: parent.verticalCenter
                        on: phoneCard.selected; label: qsTr("Phone audio")
                        highlighted: phoneCard.selected; unusable: !phoneCard.usable
                        opacity: phoneCard.usable || theme.highContrast ? 1 : 0.45
                    }
                    HoverHandler { id: phoneHover; cursorShape: phoneCard.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
                    TapHandler { enabled: phoneCard.usable; onTapped: win.audio = "phone" }
                    QC.ToolTip.visible: phoneHover.hovered && !phoneCard.usable && win.phoneChecked
                    QC.ToolTip.delay: 500
                    QC.ToolTip.text: qsTr("You don't have access to dial-in information for this meeting")
                }
                Rectangle {
                    visible: phoneCard.selected
                    x: 0.67; y: phoneHeader.height; width: parent.width - 1.33; height: 0.67; color: theme.dividerSoft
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
                width: 449; radius: 4
                height: selected ? roomHeader.height + 89.2 : win.otherCardHeight
                color: theme.surface; border.color: theme.dividerSoft; border.width: 0.67
                Item {
                    id: roomHeader
                    width: parent.width
                    height: roomCard.selected ? Math.max(44.7, 330.2 - 3 * win.otherCardHeight - 3 * audioColumn.spacing - 89.2) : parent.height
                    Radio {
                        id: roomRadio
                        x: 16; anchors.verticalCenter: parent.verticalCenter
                        on: roomCard.selected; label: ""
                        opacity: win.lobby ? 0.45 : 1
                    }
                    Column {
                        x: 48; anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - 48 - 20
                        Item {
                            width: parent.width; height: 20
                            Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Room audio"); font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold; color: theme.text }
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
                            color: theme.brandForeground1
                        }
                    }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { enabled: !win.lobby; onTapped: win.audio = "room" }
                }
                Rectangle {
                    visible: roomCard.selected
                    x: 0.67; y: roomHeader.height; width: parent.width - 1.33; height: 0.67; color: theme.dividerSoft
                }
                Rectangle {
                    visible: roomCard.selected
                    x: 0.67; y: roomHeader.height + 0.67; width: parent.width - 1.33; height: 88.5
                    color: theme.pane
                    RoomPicker { x: 32.5 - 0.67; y: 16.6 - 0.67 }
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
            OptionCard { key: "none"; label: qsTr("Don't use audio"); usable: true }
        }
    }

    Row {
        x: panels.x + panels.width / 2 + panels.width * win.fit / 2 - width
        // Under the audio choices (the effects picker may reach lower).
        y: panels.y + Math.max(329, audioColumn.height) * win.fit + 24
        spacing: 8
        Rectangle {
            id: hcFill2
            width: 96; height: 32; radius: theme.radius
            color: cxh.hovered ? theme.rowHover : theme.input; border.color: theme.stroke
            Text { anchors.centerIn: parent; text: qsTr("Cancel"); font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold; color: theme.onFill(hcFill2, theme.text) }
            HoverHandler { id: cxh; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: win.cancel() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Cancel")
        }
        Rectangle {
            id: hcFill3
            width: 96; height: 32; radius: theme.radius
            // The split button's left half: square on its right.
            Rectangle { visible: !!win.eventJoin; anchors.right: parent.right; width: theme.radius; height: parent.height; color: parent.color }
            // Disabled in the lobby (Fluent's disabled primary button).
            color: !win.canJoin ? theme.pick("#F0F0F0", "#141414", "#000000") : jnh.hovered ? theme.brandHover : theme.brandFill
            border.color: !win.canJoin ? theme.pick("#E0E0E0", "#424242", "#FFFFFF") : "transparent"
            Text { anchors.centerIn: parent; text: qsTr("Join now"); font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold; color: theme.onFill(hcFill3, !win.canJoin ? theme.pick("#BDBDBD", "#5C5C5C", "#3FF23F") : "white") }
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
                color: !win.canJoin ? theme.pick("#F0F0F0", "#141414", "#000000") : jmh.hovered || joinMenu.visible ? theme.brandHover : theme.brandFill
                Rectangle { anchors.left: parent.left; width: theme.radius; height: parent.height; color: parent.color }
                Rectangle { anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter; width: 1; height: parent.height; color: Qt.rgba(1, 1, 1, 0.5) }
                FluentIcon { anchors.centerIn: parent; name: "chevron-down-16"; size: 16; color: "white" }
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
                                TapHandler { onTapped: { joinMenu.visible = false; if (parent.index === 0) win.joinNow(); else win.joinAsAttendee() } }
                                Accessible.role: Accessible.MenuItem
                                Accessible.name: parent.modelData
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

    // An audio choice without a body (Phone audio, Don't use audio).
    component OptionCard: Rectangle {
        id: oc
        property string key
        property string label
        property bool usable: true
        width: 449; height: win.otherCardHeight; radius: 4
        color: theme.highContrast && win.audio === oc.key ? theme.hcHighlight : theme.surface; border.color: theme.dividerSoft; border.width: 0.67
        Radio {
            x: 16; anchors.verticalCenter: parent.verticalCenter
            on: win.audio === oc.key; label: oc.label
            highlighted: win.audio === oc.key; unusable: !oc.usable || win.lobby
            opacity: oc.usable && !win.lobby || theme.highContrast ? 1 : 0.45
        }
        HoverHandler { cursorShape: oc.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
        TapHandler { enabled: oc.usable && !win.lobby; onTapped: win.audio = oc.key }
        Accessible.role: Accessible.RadioButton
        Accessible.name: label
        Accessible.checked: win.audio === key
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
            const status = s => ({ Available: qsTr("Available"), Busy: qsTr("Busy"), DoNotDisturb: qsTr("Do not disturb"), BeRightBack: qsTr("Be right back"), Away: qsTr("Away"), Offline: qsTr("Offline"), OffWork: qsTr("Offline"), PresenceUnknown: qsTr("Offline") })[s] || (s ? s : qsTr("Offline"))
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
            Rectangle { anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: field.activeFocus || roomList.opened ? 2 : 0.67; color: field.activeFocus || roomList.opened ? theme.brand : theme.textSecondary }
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

    // Fluent switch: a 40 x 20 pill.
    component Toggle: Rectangle {
        id: tg
        property bool on
        property bool usable: true
        signal toggled(bool on)
        width: 40; height: 20; radius: 10
        color: on ? theme.checkedFill : "transparent"
        border.color: on ? "transparent" : theme.textStrong
        Rectangle {
            width: 14; height: 14; radius: 7
            anchors.verticalCenter: parent.verticalCenter
            x: tg.on ? parent.width - width - 3 : 3
            color: tg.on ? theme.hc("white", "#000000") : theme.textStrong
        }
        TapHandler { enabled: tg.usable; onTapped: tg.toggled(!tg.on) }
        HoverHandler { cursorShape: tg.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
        Accessible.role: Accessible.CheckBox
        Accessible.checked: on
    }

    component Radio: Row {
        id: radio
        property bool on
        property string label
        /// High contrast: on Teams' #1AEBFF selected card (black ring, dot
        /// and label), or unavailable (#3FF23F).
        property bool highlighted: false
        property bool unusable: false
        readonly property string ink: !theme.highContrast ? "" : highlighted ? "#000000" : unusable ? "#3FF23F" : "#FFFFFF"
        spacing: 12
        Rectangle {
            anchors.verticalCenter: parent.verticalCenter
            width: 20; height: 20; radius: 10
            color: "transparent"; border.color: radio.ink.length ? radio.ink : parent.on ? theme.brand : theme.textStrong; border.width: 1
            Rectangle { visible: parent.parent.on; anchors.centerIn: parent; width: 12; height: 12; radius: 6; color: radio.ink.length ? radio.ink : theme.brand }
        }
        Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: parent.label; font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold; color: radio.ink.length ? radio.ink : theme.text }
        Accessible.role: Accessible.RadioButton
        Accessible.name: label
        Accessible.checked: on
    }
    // Teams' "More video effects" pane before joining.
    VideoEffectsPane {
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
            Rectangle { width: parent.width; height: 0.67; color: theme.divider }
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 0.67; color: theme.divider }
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
                chatId: backend.callLobbyThread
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
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom; anchors.bottomMargin: 8
        visible: !win.lobby
        text: qsTr("Need help?")
        font.family: theme.font; font.pixelSize: 12; font.underline: true
        color: theme.brandForeground1
        HoverHandler { cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: backend.openExternal("https://support.microsoft.com/en-us/office/join-a-teams-meeting-078e9868-f1aa-4414-8bb9-ee88e9236ee4") }
        Accessible.role: Accessible.Link
        Accessible.name: text
    }
    // The device rows' pickers: Teams' audio flyout in its speakerOnly /
    // microphoneOnly mode, under the row.
    function openDeviceFlyout(trigger, mode) {
        deviceFlyout.mode = mode
        // Its meter needs the microphone open (no call yet).
        backend.audioTestMeter(mode === "mic")
        deviceFlyout.parent = trigger
        deviceFlyout.x = 0; deviceFlyout.y = trigger.height + 4
        deviceFlyout.open()
    }
    AudioFlyout {
        id: deviceFlyout
        muted: !win.micOn
        onToggleMute: win.micOn = !win.micOn
        onMoreAudioSettings: win.moreAudioSettings()
        onClosed: { win.devicesRev++; backend.audioTestMeter(false) }
    }
    // The camera ⌄: "Camera" and your cameras (Teams' video flyout in its
    // pre-join mode).
    QC.Popup {
        id: cameraFlyout
        x: 0; y: parent ? parent.height + 4 : 0
        width: 359.3; padding: 0
        height: camCol.implicitHeight + 27.4
        background: FluentSurface { depth: 16; radius: 4; color: theme.surface }
        property var cameras: []
        property string current: ""
        onOpened: { try { const d = JSON.parse(backend.videoDevices()); cameras = d.devices || []; current = d.current || "" } catch (e) { cameras = [] } }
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
                height: visible ? 34.3 : 0; verticalAlignment: Text.AlignVCenter
                text: qsTr("No camera is connected")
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
                    FluentIcon { x: 4; anchors.verticalCenter: parent.verticalCenter; name: camRow.chosen ? "radio-on-20" : "radio-off-20"; size: 20; color: camRow.chosen ? theme.brand : theme.textSecondary }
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
                            backend.setCameraDevice(camRow.modelData.path)
                            // The preview follows the new camera (off if it
                            // can't open).
                            if (win.cameraOn) {
                                backend.setCameraPreview(false)
                                if (!backend.setCameraPreview(true)) win.cameraOn = false
                            }
                        }
                    }
                    Accessible.role: Accessible.RadioButton
                    Accessible.name: camRow.modelData.name
                    Accessible.checked: camRow.chosen
                }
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
            color: dtHover.hovered ? theme.brandForeground1 : theme.text
        }
        FluentIcon { x: dtText.width + 6; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 12; color: dtHover.hovered ? theme.brandForeground1 : theme.textStrong }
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
}
