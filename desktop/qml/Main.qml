import QtQuick
import QtMultimedia
import QtQuick.Window
import QtWebEngine
import QtQuick.Dialogs
import com.ost.desktop
import "calendar_place.mjs" as CalPlace
import "sign_in_nav.mjs" as SignInNav

Window {
    id: window
    // --size=WxH (test harness): start at that size, e.g. to line up with a
    // reference capture of Teams.
    readonly property var startSize: {
        const a = Qt.application.arguments.find(x => x.startsWith("--size="))
        const m = a ? a.slice(7).match(/^(\d+)x(\d+)$/) : null
        return m ? [parseInt(m[1]), parseInt(m[2])] : [1280, 800]
    }
    width: startSize[0]
    height: startSize[1]
    // Teams desktop won't shrink below 800 px wide (measured on winpc).
    minimumWidth: Math.min(800, startSize[0])
    minimumHeight: Math.min(600, startSize[1])
    visible: true
    // As Teams titles its window (and so its taskbar button): the app,
    // what's open in it, then the product: "Chat | OST group test | OST",
    // "Chat | OST Test Team | General | OST", "Calendar | OST".
    title: {
        const app = rail.apps.concat(rail.extraApps).find(a => a.key === rail.current)
        const item = rail.current !== "chat" || !conversation.visible || !backend.currentChatName ? ""
            : conversation.isChannel && conversation.teamName ? conversation.teamName + " | " + backend.currentChatName
            : backend.currentChatName
        // With another account on the device each window also names its
        // account, as Teams: "Chat | Personal | <email> | …" or
        // "Chat | <org> | <email> | …".
        const who = window.otherAccounts.length > 0 && backend.signedIn
            ? [backend.personalAccount ? qsTr("Personal") : backend.orgName, backend.userMail] : []
        // Settings: "<page> | Settings | …", as Teams titles it.
        const settings = rail.current === "settings" ? [((settingsView && settingsView.pages || []).find(p => p.key === settingsView.page) || {}).label || "", qsTr("Settings")] : []
        return (app ? [app.label] : settings).concat([item]).concat(who).concat(["OST"]).filter(Boolean).join(" | ")
    }
    color: theme.surface
    // Teams desktop draws its own title bar and window buttons.
    flags: (backend.systemFrame ? Qt.Window : (Qt.Window | Qt.FramelessWindowHint))
        | (pinned ? Qt.WindowStaysOnTopHint : 0)

    // Light or dark, as chosen in Settings > Appearance (default: the
    // system's, like Teams' "Follow operating system theme"). --theme=dark
    // forces one for captures.
    // The one web profile every embedded page shares (apps, channel
    // Pages): signed in once, stored on disk. Qt allows one profile per
    // storage name, so the views all take this one. Each OST profile
    // (account) has its own storage, and signing out clears it.
    // The profile, and with it Qt WebEngine and its zygote processes, is
    // made only when the first view takes it (shared()): making the
    // WebEngineProfilePrototype alone starts them (TASK-0492).
    Component {
        id: webAppsProfileMaker
        WebEngineProfilePrototype {
            storageName: backend.webStorageName()
            // As a browser keeps them: persistent cookies on disk
            // (Microsoft's "Stay signed in" session, which the silent
            // renewal uses), session cookies only for this run.
            persistentCookiesPolicy: WebEngineProfile.AllowPersistentCookies
            httpCacheType: WebEngineProfile.DiskHttpCache
            // Every permission request reaches OST's own check (the app,
            // its pages, its App permissions), so turning a permission off
            // takes effect: Qt would otherwise remember a site's location
            // and notification grants on disk and stop asking.
            persistentPermissionsPolicy: WebEngineProfile.PersistentPermissionsPolicy.AskEveryTime
        }
    }
    QtObject {
        id: webAppsProfile
        // (A child of the window, so the quit closes it in order:
        // src/webengine.cpp.)
        property QtObject prototype: null
        // Every page and frame: no camera device is touched until the page
        // holds the camera or microphone (src/media_gate.js). Added when the
        // first view takes the profile, before any of them has a document.
        property bool gated: false
        function shared() {
            if (!prototype) prototype = webAppsProfileMaker.createObject(window)
            const p = prototype.instance()
            if (gated) return p
            gated = true
            const gate = WebEngine.script()
            gate.name = "ost-media-gate"
            gate.sourceCode = (Qt.application.arguments.indexOf("--media-gate-log") >= 0 ? "const __OST_MEDIA_LOG = true;\n" : "") + backend.mediaGateScript()
            gate.injectionPoint = WebEngineScript.DocumentCreation
            gate.worldId = WebEngineScript.MainWorld
            gate.runsOnSubFrames = true
            p.userScripts.insert(gate)
            return p
        }
    }
    Theme {
        id: theme
        readonly property string forced: (Qt.application.arguments.find(a => a.startsWith("--theme=")) || "").slice(8)
        readonly property string mode: forced || backend.themeMode
        dark: mode === "dark" || mode === "highContrast" || (mode === "system" && Qt.styleHints.colorScheme === Qt.ColorScheme.Dark)
        classic: mode === "classic"
        highContrast: mode === "highContrast"
        zoom: window.zoom
    }
    // The app's theme (call windows keep their own, see callsDark).
    readonly property QtObject appTheme: theme
    /// Teams' "Always use dark theme for calls and meetings" (its
    /// isCallingWindowDarkTheme, kept on this device); only in Light.
    property bool darkCallSetting: backend.setting("darkCallTheme") === "true"
    readonly property bool callsDark: darkCallSetting && !theme.dark && !theme.classic
    /// Teams' App bar settings (its appBar client preferences, kept on this
    /// device): app names under the icons, and folding the bar away after
    /// you pick an app.
    property bool appBarNames: backend.setting("appBarShowNames") === "true"
    property bool appBarAutoCollapse: backend.setting("appBarAutoCollapse") === "true"
    // Teams' "Green screen settings": Settings ▸ Devices at Green Screen,
    // in the main window.
    function showGreenScreenSettings() {
        rail.current = "settings"
        needSettings().showGreenScreen()
        window.show(); window.raise(); window.requestActivate()
    }
    // Links into Settings (TASK-0088 AC3): Teams' settings.launchSection(id,
    // command, options) in the main window (SettingsView.launchSection).
    function launchSettings(id, opts) {
        rail.current = "settings"
        needSettings().launchSection(id, opts || {})
        window.show(); window.raise(); window.requestActivate()
    }
    // Settings and more ▸ Settings and Ctrl+,: always General, the search
    // box focused (Teams' launch(command, General)).
    function launchSettingsGeneral() {
        rail.current = "settings"
        needSettings().launchGeneral()
        window.show(); window.raise(); window.requestActivate()
    }
    // The Editor card's Editor settings... / Manage languages...: Settings ▸
    // General at Editor spellcheck, or its Manage spellcheck languages page.
    function showEditorSettings(manage) {
        rail.current = "settings"
        needSettings().showEditor(manage)
        window.show(); window.raise(); window.requestActivate()
    }
    // Your video effects (Camera ▾, pre-join, the Video effects pane).
    VideoEffectsState { id: videoEffects }
    // Teams' Filters: its Custom Filters app, hosted out of sight.
    VideoFilterHost {
        id: videoFilterHost
        z: -100
        effectId: videoEffects.filter
        appUrl: videoEffects.filters.url || ""
    }
    // Teams' avatars: its Avatars app, hosted out of sight.
    AvatarHost {
        id: avatarHost
        z: -100
        Connections {
            target: backend
            function onAvatarsAppReady() { avatarHost.app = JSON.parse(backend.avatarsApp()) }
            // Teams offers avatars once it has the app's definition.
            function onSignedInChanged() { if (backend.signedIn && !avatarHost.app.url) avatarHost.app = JSON.parse(backend.avatarsApp()) }
        }
        Component.onCompleted: if (backend.signedIn) app = JSON.parse(backend.avatarsApp())
        onWantedChanged: if (wanted && !app.url) app = JSON.parse(backend.avatarsApp())
        // Teams runs it while avatars are shown or the avatar is the
        // camera, and lets it go 10 s after that ends.
        readonly property bool inUse: videoEffects.avatarViews > 0 || videoEffects.avatarCamera
        onInUseChanged: if (inUse) { avatarRelease.stop(); wanted = true } else avatarRelease.restart()
        Timer { id: avatarRelease; interval: 10000; onTriggered: avatarHost.wanted = false }
        // The chosen avatar once the app runs.
        onRunningChanged: if (running) select(videoEffects.avatarId, videoEffects.avatarBackground)
        // Muted (in a call, or before joining with the mic off): Teams drops
        // the lip sync.
        muted: callWindow && callWindow.visible ? callWindow.muted : !(preJoin ? preJoin.micOn : true)
        thread: !!callWindow && callWindow.visible && backend.callMeeting ? backend.callThreadId : ""
        // Your raised hand: Teams' meeting.raiseHandStateChanged, which the
        // app plays as its hand-raise emote while the hand is up.
        readonly property bool handUp: !!callWindow && callWindow.visible && callWindow.handRaised
        onHandUpChanged: send("meeting.raiseHandStateChanged", [{ raiseHandState: { isHandRaised: handUp } }])
    }
    /// Teams' "Customize Avatar" deep link (Create More, Create your
    /// avatar, Edit my avatar): the Avatars app's builder from the app bar,
    /// or the app in the Store until it's added.
    property string avatarBuilderSubEntity: ""
    // Teams' Present now in a personal app's header: in a call, "Share
    // <app>" — "You'll be sharing this app for everyone in the meeting to
    // view." (Start sharing, the app's window); else "Start a meeting and
    // share <app>" (Start meeting: an instant meeting, "Meeting with
    // <you>", then the share once you're in).
    property bool presentAfterJoin: false
    function presentApp(name) {
        const inCall = backend.callState === "connected"
        presentDialog.inCall = inCall
        presentDialog.title = inCall ? qsTr("Share %1").arg(name) : qsTr("Start a meeting and share %1").arg(name)
        presentDialog.body = inCall ? qsTr("You'll be sharing this app for everyone in the meeting to view.")
                                    : qsTr("After the meeting starts, you'll be sharing this app for everyone to view.")
        presentDialog.confirmText = inCall ? qsTr("Start sharing", "extensibility:k9ukx0eo7") : qsTr("Start meeting")
        presentDialog.open()
    }
    ConfirmDialog {
        id: presentDialog
        property bool inCall: false
        dialogWidth: 480
        onConfirmed: {
            if (inCall) backend.startShare("window")
            else {
                window.presentAfterJoin = true
                backend.calendarAction("meetNow", JSON.stringify({ subject: "Meeting with " + backend.userName, start: true }))
            }
        }
    }
    Connections {
        target: backend
        enabled: window.presentAfterJoin
        function onCallStateChanged() {
            if (backend.callState === "connected") { window.presentAfterJoin = false; backend.startShare("window") }
            else if (backend.callState === "" && !(!!preJoin && preJoin.visible)) window.presentAfterJoin = false
        }
    }
    function openAvatarBuilder(subEntity) {
        avatarBuilderSubEntity = subEntity || ""
        if (avatarHost.listed || avatarHost.app.url) {
            rail.openApp("avatars")
            window.show(); window.raise(); window.requestActivate()
        } else needAppDetails().show("96a116ab-6847-4d22-90f3-f4dd6af74938")
    }
    // Teams desktop's shortcuts: Ctrl+E search, Ctrl+G go to a chat.
    Shortcut { sequence: "Ctrl+E"; onActivated: titleBar.focusSearch() }
    Shortcut { sequence: "Ctrl+G"; onActivated: titleBar.gotoMode() }
    Shortcut { sequence: "Alt+Left"; onActivated: window.goBack() }
    Shortcut { sequence: "Alt+Right"; onActivated: window.goForward() }
    // Rail apps, as in Teams desktop.
    // Teams' keyboard shortcut profile (Settings ▸ General; the synced
    // keyboardShortcutsSettings.shortcutProfile): "default" (Teams only),
    // "chats_alt" (Teams + Slack), "meetings_alt" (Teams + Zoom) or
    // "chats_meetings_alt" (combined), with Teams' Windows desktop key maps.
    readonly property var syncedProps: backend.settingsJson ? (JSON.parse(backend.settingsJson).props || {}) : ({})
    /// Copilot's surfaces for this account (backend compose_copilot_state:
    /// the licence and Teams' ECS flags) and whether the Microsoft 365
    /// Copilot app is installed for you (your personal apps).
    readonly property var copilotState: { try { return JSON.parse(backend.composeCopilotJson || "{}") } catch (e) { return {} } }
    /// Workplace check-in over Wi-Fi (TASK-0149): the tenant's work-location
    /// policy with Teams' Wi-Fi flight, and your Privacy switch (unset: the
    /// policy's default with adlEnableDefaultOptIn), as Teams decides it.
    /// (ECS lands with the Copilot state, so that re-runs this.)
    /// Teams' convertAutoUpdateLocationPreferenceToBool: set, or for an
    /// unset switch the policy's default with adlEnableDefaultOptIn (unless
    /// you dismissed the first-run banner), else adlSettingDefaultEnabled/tpp.
    readonly property bool workLocationAuto: {
        void backend.composeCopilotJson
        let p = {}
        try { p = JSON.parse(backend.workLocationPolicyJson || "{}") } catch (e) {}
        if (p.detection !== true || backend.ecsSetting("places", "enableAutoDetectPlaceWifi") !== "true") return false
        const ps = syncedProps.placesSettings || {}
        if (ps.autoUpdateLocationPreference === "Enabled") return true
        if (ps.autoUpdateLocationPreference === "Disabled") return false
        if (p.userDefault === "Enabled" && backend.ecsSetting("places", "adlEnableDefaultOptIn") === "true")
            return ps.autoLocationFirstEngagement !== "FIRST_RUN"
        return backend.ecsSetting("places", "adlSettingDefaultEnabled") === "true" || backend.ecsSetting("places", "tpp") === "true"
    }
    /// The check-in's mode (TASK-0249): "on" with your consent; "ask" while
    /// you haven't consented, never answered (autoLocationFirstEngagement
    /// FIRST_RUN or SETTING_TOGGLE) and never saw the first-run banner
    /// (Teams' collect step), so an office network brings that banner.
    readonly property string workLocationMode: {
        void backend.composeCopilotJson
        if (workLocationAuto) return "on"
        let p = {}
        try { p = JSON.parse(backend.workLocationPolicyJson || "{}") } catch (e) {}
        if (p.detection !== true || backend.ecsSetting("places", "enableAutoDetectPlaceWifi") !== "true") return "off"
        const ps = syncedProps.placesSettings || {}
        const acknowledged = ps.autoLocationFirstEngagement === "FIRST_RUN" || ps.autoLocationFirstEngagement === "SETTING_TOGGLE"
        return !acknowledged && !ps.autoLocationFirstRunBannerLastIncrementDate ? "ask" : "off"
    }
    onWorkLocationModeChanged: backend.setWorkLocationDetection(workLocationMode)
    readonly property bool copilotInstalled: rail.barApps.some(a => (a.id || "").toLowerCase() === "b5abf2ae-c16b-4310-8f8a-d3bcdb52f162")
    readonly property bool copilotInChatList: !!copilotState.chatList && copilotInstalled
        && (((syncedProps.userPersonalSettings || {}).messagingSettings || {}).shouldShowMetaOSCopilotApp !== false)
    readonly property string shortcutProfile: {
        let v = syncedProps.keyboardShortcutsSettings
        if (typeof v === "string") { try { v = JSON.parse(v) } catch (e) { v = null } }
        return (v && v.shortcutProfile) || "default"
    }
    readonly property bool slackShortcuts: shortcutProfile === "chats_alt" || shortcutProfile === "chats_meetings_alt"
    readonly property bool zoomShortcuts: shortcutProfile === "meetings_alt" || shortcutProfile === "chats_meetings_alt"
    Connections { target: backend; function onSignedInChanged() { if (backend.signedIn) { backend.loadSettings(); backend.loadUrlPreviewPolicy(); backend.loadWorkLocationPolicy(); backend.loadPremium(); backend.loadVoiceIsolation() } } }
    // A voice profile made or removed (Recognition) changes Voice isolation.
    Connections { target: backend; function onRecognitionJsonChanged() { if (backend.signedIn) backend.loadVoiceIsolation() } }
    // Settings ▸ General ▸ Starting chats (Teams' synced
    // userPersonalSettings.messagingSettings.alwaysPopOutNewChat): a new
    // chat in the main window, or in Teams' "New Message" window; once
    // sent, the chat opens in its own chat window.
    readonly property bool newChatInWindow: ((syncedProps.userPersonalSettings || {}).messagingSettings || {}).alwaysPopOutNewChat === true
    /// Settings ▸ General ▸ "Use Enter or Spacebar to show content" (Teams'
    /// synced messagingSettings.disableAutomaticConvSwitchOnKeyboardNav):
    /// in the chat list, Activity, @mentions and the quick views Up / Down
    /// only move, and Enter or Space opens.
    /// Settings ▸ Accessibility ▸ "Turn on single pointer controls" (kept
    /// on this device, as Teams' clientPreferences): Start reordering.
    property bool singlePointReordering: backend.setting("singlePointReordering") === "true"
    readonly property bool enterToShow:((syncedProps.userPersonalSettings || {}).messagingSettings || {}).disableAutomaticConvSwitchOnKeyboardNav === true
    /// Teams' "Viewing chats, teams, and channels": Separate gives Teams its
    /// own app on the rail (simpleCollabUserSettings' adaptive rail without
    /// the unified app); collabPane says which list Chat shows then.
    readonly property bool splitView: { const s = syncedProps.simpleCollabUserSettings || {}; return s.hasUserEnabledAdaptiveRailForDesktop === true && s.hasUserEnabledUnifiedAppForDesktop === false }
    property string collabPane: "chats"
    function openCollab(pane) { collabPane = pane; rail.current = "chat" }
    // Opening a channel shows the Teams app, a chat Chat.
    Connections {
        target: backend
        function onCurrentChatIdChanged() { if (window.splitView && backend.currentChatId) window.collabPane = backend.currentChatId.endsWith("@thread.tacv2") ? "teams" : "chats" }
    }
    property var newChatWin: null
    property string popOutChatName: ""
    /// A new message, in place or (`inWindow`, Teams' "New message in new
    /// window", Ctrl+Shift+N) in a window of its own.
    function startNewChat(inWindow) {
        if (!(inWindow === true || window.newChatInWindow)) { rail.current = "chat"; window.composing = true; return }
        if (window.newChatWin) { window.newChatWin.raise(); window.newChatWin.requestActivate(); return }
        const c = Qt.createComponent("NewChatWindow.qml")
        const w = c.createObject(null, { people: Qt.binding(() => backend.peopleJson ? JSON.parse(backend.peopleJson) : []) })
        w.search.connect(q => backend.newChatPeople(q))
        // The message goes from the chat's compose box (the main window's
        // conversation, which opens the chat too), then the chat window opens.
        w.chosen.connect((oid, name, message) => {
            // (Who was asked, for a refusal: the form in the main window.)
            window.newChatAsked = { people: w.pickedPeople(), topic: "" }
            window.popOutChatName = name; w.close()
            // (Someone on Teams free: their chat is made with the first message.)
            const existing = Mri.isConsumer(oid) || backend.personalAccount ? needNewChat().chatWith(oid) : ""
            if ((Mri.isConsumer(oid) || backend.personalAccount) && !existing) { if (message) { window.newGroupMessage = message; backend.startExternalChat(oid, name) }; return }
            if (existing) backend.selectChat(existing, name); else backend.openChatWith(oid, name)
            if (message) window.sendFirstMessages(message)
        })
        w.group.connect((oids, topic, message) => { window.newChatAsked = { people: w.pickedPeople(), topic: topic }; window.popOutChatName = topic || qsTr("Group chat"); window.newGroupMessage = message; w.close(); backend.createGroupChat(oids, topic, "") })
        w.scheduleMeetingWith.connect(attendees => { w.close(); rail.current = "calendar"; needCalendar().newMeetingWith(attendees, "", "") })
        w.closing.connect(() => { window.newChatWin = null; w.destroy() })
        window.newChatWin = w
        w.show()
    }
    Connections {
        target: backend
        function onCurrentChatIdChanged() {
            if (!window.popOutChatName || !backend.currentChatId) return
            window.openChatWindow(backend.currentChatId, backend.currentChatName || window.popOutChatName, "", "")
            window.popOutChatName = ""
        }
    }
    // Settings ▸ General ▸ Opening content in OST windows: New window.
    Connections { target: backend; function onOpenChatWindowRequested(id, name) { window.openChatWindow(id, name, "", "") } }
    // Teams + Slack: Ctrl+Shift+1… the app bar's apps, Ctrl+; shortcuts,
    // Ctrl+K Go to, Ctrl+. the info pane, Ctrl+Alt+A unread, Ctrl+Alt+U
    // channels.
    Repeater {
        model: window.slackShortcuts ? ["activity", "chat", "calendar", "calls", "onedrive"] : []
        Item { required property string modelData; required property int index
            Shortcut { sequence: "Ctrl+Shift+" + (index + 1); onActivated: rail.current = modelData } }
    }
    Shortcut { enabled: window.slackShortcuts; sequence: "Ctrl+;"; onActivated: needShortcutsDialog().open() }
    Shortcut { enabled: window.slackShortcuts; sequence: "Ctrl+K"; onActivated: titleBar.focusSearch() }
    // Teams + Zoom: Ctrl+U the message pane, Alt+H the chat list, Alt+A mute,
    // Alt+V video, Alt+Y raise hand, Alt+S share, Alt+Q / Ctrl+Shift+E leave,
    // Ctrl+Shift+V / Ctrl+Shift+A answer with video / audio.
    Shortcut { enabled: window.zoomShortcuts; sequence: "Ctrl+U"; onActivated: { rail.current = "chat"; conversation.focusCompose() } }
    Shortcut { enabled: window.zoomShortcuts; sequence: "Alt+H"; onActivated: rail.current = "chat" }
    Shortcut { enabled: window.zoomShortcuts; sequence: "Alt+A"; context: Qt.ApplicationShortcut; onActivated: if (backend.callState === "connected") needCallWindow().pressMic(false) }
    Shortcut { enabled: window.zoomShortcuts; sequence: "Alt+V"; context: Qt.ApplicationShortcut; onActivated: if (backend.callState === "connected" && backend.callCanVideo) backend.toggleCamera() }
    Shortcut { enabled: window.zoomShortcuts; sequence: "Alt+Y"; context: Qt.ApplicationShortcut; onActivated: if (backend.callState === "connected") needCallWindow().runControl("RaiseHandsButton") }
    Shortcut { enabled: window.zoomShortcuts; sequence: "Alt+S"; context: Qt.ApplicationShortcut; onActivated: if (backend.callState === "connected") needCallWindow().runControl("ShareButton") }
    Shortcut { enabled: window.zoomShortcuts; sequences: ["Alt+Q", "Ctrl+Shift+E"]; context: Qt.ApplicationShortcut; onActivated: if (backend.callState === "connected") needCallWindow().leaveAsked() }
    Shortcut { enabled: window.zoomShortcuts; sequence: "Ctrl+Shift+V"; context: Qt.ApplicationShortcut; onActivated: if (backend.callState === "ringing") backend.acceptCall(backend.callVideoOffered) }
    // Teams' "Open 1st app on app bar" …: Ctrl+1 … the bar's apps in their
    // order (Separate view's Teams included).
    Repeater {
        model: 9
        Item { required property int index
            Shortcut { sequence: "Ctrl+" + (index + 1); onActivated: rail.pickAt(index) } }
    }
    Shortcut { sequence: "Ctrl+Shift+N"; onActivated: { chatList.draftsOpen = false; chatList.mentionsOpen = false; window.startNewChat(true) } }
    Shortcut { sequence: "Ctrl+,"; onActivated: window.launchSettingsGeneral() }
    Shortcut { sequence: "Ctrl+N"; onActivated: { chatList.draftsOpen = false; chatList.mentionsOpen = false; window.startNewChat() } }
    Shortcut { sequence: "Ctrl+Shift+T"; onActivated: window.pinned = !window.pinned }
    // The rest of Teams' shortcuts that OST supports (listed by Ctrl+.).
    Shortcut { sequence: "Ctrl+."; onActivated: if (window.slackShortcuts) { if (conversation.visible) conversation.toggleDetails() } else needShortcutsDialog().open() }
    // (In Activity, Teams' OpenLeftRailFilter opens or closes its filter.)
    Shortcut { sequence: "Ctrl+Shift+F"; onActivated: { if (rail.current === "activity") { activityView.toggleFilter(); return } rail.current = "chat"; chatList.openFilter() } }
    Shortcut { sequence: "Ctrl+R"; onActivated: { rail.current = "chat"; conversation.focusCompose() } }
    Shortcut { sequence: "Ctrl+F"; onActivated: if (conversation.visible) conversation.openFind() }
    // Help (F1) and Feedback ▸ Report a problem (Ctrl+Alt+Shift+R), as Teams.
    Shortcut { sequence: "F1"; onActivated: window.openHelp() }
    Shortcut { sequence: "Ctrl+Alt+Shift+R"; onActivated: window.openFeedback("problem", window.feedbackArea(), "") }
    // Help (F1): Teams' Help window, one at a time.
    property var helpWindow: null
    function openHelp() {
        if (helpWindow) { helpWindow.raise(); helpWindow.requestActivate(); return helpWindow }
        helpWindow = Qt.createComponent("HelpWindow.qml").createObject(null)
        helpWindow.closing.connect(() => { const w = helpWindow; helpWindow = null; if (w) w.destroy() })
        helpWindow.show()
        helpWindow.requestActivate()
        return helpWindow
    }
    // Where Report a problem was sent from (the view in front).
    function feedbackArea() {
        const names = { chat: "Chat", activity: "Activity", calendar: "Calendar", calls: "Calls", onedrive: "OneDrive", settings: "Settings", people: "People", planner: "Planner", onenote: "OneNote", add: "Apps" }
        return names[rail.current] || rail.current || "OST"
    }
    // Feedback ▸ Report a problem / Give a compliment: Teams' feedback
    // window, sent to OST's GitHub (FeedbackWindow.qml).
    property var feedbackWindow: null
    function openFeedback(kind, area, context, initialText) {
        if (feedbackWindow) feedbackWindow.close()
        const c = Qt.createComponent("FeedbackWindow.qml")
        feedbackWindow = c.createObject(null, { kind: kind, area: area, context: context, initialText: initialText || "", captureTarget: window.contentItem })
        feedbackWindow.closing.connect(() => { const w = feedbackWindow; feedbackWindow = null; if (w) w.destroy() })
        feedbackWindow.show()
        feedbackWindow.requestActivate()
        return feedbackWindow
    }
    Connections {
        target: backend
        function onFeedbackRequested(kind, area, context) { window.openFeedback(kind, area, context) }
    }
    Shortcut { sequence: "Ctrl+J"; onActivated: if (conversation.visible) conversation.jumpToNewest() }
    // Teams' React to the last message: Ctrl+Alt+R, Ctrl+Shift+\ with
    // Slack's shortcuts.
    Shortcut { sequences: window.slackShortcuts ? ["Ctrl+Shift+\\", "Ctrl+|"] : ["Ctrl+Alt+R"]; onActivated: if (conversation.visible) conversation.reactToLatest() }
    Shortcut { sequence: "Alt+P"; onActivated: if (conversation.visible) conversation.toggleDetails() }
    Shortcut { sequence: "Alt+Shift+O"; onActivated: if (conversation.visible) conversation.attachFile() }
    // Teams' Mark all as read (Shift+Esc) and Collapse all sections (Alt+Q)
    // are the chat list header's commands: they act while the list shows.
    // Shift+Esc asks first (enableMAARConfirmDialog) until "Don't ask
    // again" (clientPreferences simpleCollab.skipMarkAllAsReadConfirmDialog,
    // kept on this device).
    Shortcut { sequence: "Shift+Esc"; enabled: chatList.visible; onActivated: window.shiftEscMarkAll() }
    // In Activity, Shift+Esc is the feed's Mark all as read (Teams'
    // MarkAllAsReadInActivity: the menu's action, no confirmation).
    Shortcut { sequence: "Shift+Esc"; enabled: activityView.visible; onActivated: activityView.markAllRead() }
    Shortcut { sequence: "Alt+Q"; enabled: chatList.visible && !window.zoomShortcuts; onActivated: chatList.collapseAll() }
    function shiftEscMarkAll() {
        if (backend.setting("skipMarkAllAsReadConfirmDialog") === "true") backend.markAllRead(chatList.markAllAppType)
        else markAllDialog.open()
    }
    // Teams' SimpleCollabMarkAllAsReadConfirmDialog: a plain Fluent dialog
    // (600 wide). Its title passes the entities as "entitiesToBeMarked" to
    // a string that wants "entities", so Teams shows none there.
    ConfirmDialog {
        id: markAllDialog
        dialogWidth: 600
        title: qsTr("Are you sure you want to mark all %1 as read?").arg("").replace("  ", " ")
        body: qsTr("This will mark all your %1 as read. This action can't be undone.").arg(chatList.markAllEntities)
        confirmText: qsTr("Confirm")
        checkText: qsTr("Don't ask again")
        onConfirmed: { if (checked) backend.setSetting("skipMarkAllAsReadConfirmDialog", "true"); backend.markAllRead(chatList.markAllAppType) }
        onCancelled: if (checked) backend.setSetting("skipMarkAllAsReadConfirmDialog", "true")
    }
    // Teams' headset call controls (HID telephony; TASK-0156). The call's
    // state (and the pre-join screen's mic) goes to the headset's lights;
    // its mute button in the pre-join screen turns that mic off or on; its
    // Teams button brings OST (and the meeting window) forward, or opens
    // Calls for a missed call.
    function syncHeadset() { backend.headsetState(!!preJoin && preJoin.visible, !(preJoin ? preJoin.micOn : true)) }
    Connections {
        target: backend
        function onCallStateChanged() { window.syncHeadset() }
        function onCallMutedChanged() { window.syncHeadset() }
        function onCallHeldChanged() { window.syncHeadset() }
        function onHeadsetPrejoinMute(muted) { if (preJoin && preJoin.visible) preJoin.micOn = !muted }
        function onHeadsetTeamsButton(what) {
            window.show(); window.raise(); window.requestActivate()
            if (what === "calls" || what === "voicemail") rail.current = "calls"
            else if (callWindow && callWindow.visible) { callWindow.raise(); callWindow.requestActivate() }
        }
        function onHeadsetTransferPrompt() { hidTransferDialog.open() }
    }
    Connections {
        target: window.preJoin
        function onVisibleChanged() { window.syncHeadset() }
        function onMicOnChanged() { window.syncHeadset() }
    }
    // Teams' Better Together pairing prompt (its pair command, V9e; texts read
    // from Teams on winpc 2026-11-20): a Teams
    // phone signed in as you asks to pair; Connect keeps it (Settings ▸
    // Devices ▸ Manage devices), Cancel or 50 s without an answer turns it
    // down.
    ConfirmDialog {
        id: btPairDialog
        property string deviceName: ""
        title: qsTr("Connection request")
        body: qsTr("%1 would like to pair with your PC.\nClick on \"Connect\" to approve.").arg(deviceName)
        confirmText: qsTr("Connect")
        property bool answered: false
        onAboutToShow: answered = false
        onConfirmed: { answered = true; backend.betterTogetherAnswer(true) }
        onClosed: if (!answered) { answered = true; backend.betterTogetherAnswer(false) }
    }
    Connections {
        target: backend
        function onBetterTogetherPairRequest(name) {
            if (name.length > 0) { btPairDialog.deviceName = name; btPairDialog.open() }
            else if (btPairDialog.opened) { btPairDialog.answered = true; btPairDialog.close() }
        }
    }
    // Teams' HidControlTransferWorkflow: another OST answers the headset's
    // buttons; take them here.
    ConfirmDialog {
        id: hidTransferDialog
        dialogWidth: 600
        title: qsTr("Transfer audio device buttons to this app?")
        body: qsTr("Buttons on your connected audio device, such as mute, answer, and hang up, will control this OST app. Other OST apps will no longer respond to these buttons.")
        confirmText: qsTr("Transfer controls")
        onConfirmed: backend.headsetTakeControl()
    }
    Shortcut { sequence: "Ctrl+Alt+Z"; onActivated: chatList.clearFilters() }
    Shortcut { sequence: "Ctrl+Alt+C"; onActivated: { rail.current = "chat"; chatList.setChip("chats") } }
    Shortcut { sequence: "Ctrl+Alt+A"; onActivated: { rail.current = "chat"; chatList.setChip(window.slackShortcuts ? "unread" : "channels") } }
    Shortcut { sequence: "Ctrl+Alt+U"; onActivated: { rail.current = "chat"; chatList.setChip(window.slackShortcuts ? "channels" : "unread") } }
    Shortcut { sequence: "Ctrl+Alt+B"; onActivated: { rail.current = "chat"; chatList.setChip("meetings") } }
    Shortcut { sequence: "Ctrl+Alt+Z"; onActivated: { rail.current = "chat"; chatList.clearFilters() } }
    Repeater {
        model: 5
        Item {
            required property int index
            Shortcut { sequence: "Alt+" + (index + 1); onActivated: if (conversation.visible) conversation.openTab(index) }
        }
    }
    Shortcut { sequence: "Alt+N"; onActivated: { rail.current = "calendar"; needCalendar().newMeeting() } }
    Shortcut { sequence: "Alt+Shift+A"; onActivated: if (conversation.visible && !backend.callState && !conversation.callsDisabled) backend.startCall() }
    Shortcut { sequence: "Alt+Shift+V"; onActivated: if (conversation.visible && !backend.callState && !conversation.callsDisabled) backend.startVideoCall() }
    // Call keys work from the call window and the toast too.
    // (Without audio, Teams' Mic shortcut asks "Turn audio on?" as its button.)
    Shortcut { sequence: "Ctrl+Shift+M"; context: Qt.ApplicationShortcut; onActivated: if (backend.callState === "connected") needCallWindow().pressMic(false) }
    Shortcut { sequence: "Ctrl+Shift+H"; context: Qt.ApplicationShortcut; onActivated: if (["calling", "connecting", "connected", "lobby"].indexOf(backend.callState) >= 0) { if (backend.callState === "connected") needCallWindow().leaveAsked(); else backend.hangUp() } }
    Shortcut { sequence: "Ctrl+Shift+S"; context: Qt.ApplicationShortcut; onActivated: if (backend.callState === "ringing") backend.acceptCall(false) }
    Shortcut { sequence: "Ctrl+Shift+A"; context: Qt.ApplicationShortcut; onActivated: if (backend.callState === "ringing") backend.acceptCall(backend.callVideoOffered) }
    Shortcut { sequence: "Ctrl+Shift+D"; context: Qt.ApplicationShortcut; onActivated: if (backend.callState === "ringing") backend.declineCall() }
    Shortcut { sequence: "Ctrl+Shift+O"; context: Qt.ApplicationShortcut; onActivated: if (backend.callState === "connected" && backend.callCanVideo) backend.toggleCamera() }
    LazyObject {
        id: shortcutsDialogHolder
        parentItem: window.contentItem
        component: Component {
            KeyboardShortcuts { id: shortcutsDialogSelf; onApplyProfile: p => needSettings().setProp("keyboardShortcutsSettings", "shortcutProfile", p) }
        }
    }
    readonly property var shortcutsDialog: shortcutsDialogHolder.item
    function needShortcutsDialog() { return shortcutsDialogHolder.get() }
    // For --keys-test (needs access to these by name).
    readonly property var kShortcuts: shortcutsDialogHolder.item
    property alias kRail: rail
    property alias kChatList: chatList
    property alias kMentions: mentionsView
    property alias kQuickView: quickView
    property alias kConversation: conversation
    property alias kBackend: backend
    readonly property bool backendReady: backend.signedIn && chatList.chats.length > 0
    // The open chat's messages (backend.messagesJson), timed for the
    // conversation-open timing lines when they're on (TASK-0457).
    readonly property bool perfOn: backend.perfEnabled()
    function parseMessages(json) {
        if (!json) return []
        if (!perfOn) return JSON.parse(json)
        const t = Date.now()
        const out = JSON.parse(json)
        backend.perfMark("qml: JSON.parse", Date.now() - t, out.length)
        return out
    }
    // The harness's script runners (HarnessScript.qml): only in builds
    // with the test-harness feature, which alone have the file; a release
    // build has no code that runs a harness run's script.
    Loader {
        id: harnessScript
        active: backend.testHarness()
        source: "HarnessScript.qml"
    }
    // The harness's timers (HarnessTimers.qml): only in builds with the
    // test-harness feature, which alone have the file. Created in this
    // document's context, not a Loader's (whose own properties would hide
    // the window's), so they see this window's ids and properties.
    function createHarnessTimers() {
        const c = Qt.createComponent("HarnessTimers.qml")
        if (c.status !== Component.Ready) { console.warn("HarnessTimers.qml:", c.errorString()); return null }
        return c.createObject(window)
    }
    // (Not for a benchmark run, --perf-* flags only: it measures the app
    // as a release build makes it, without the harness's ~400 timers.)
    readonly property bool perfOnlyRun: Qt.application.arguments.length > 1
        && Qt.application.arguments.slice(1).every(a => /^--(perf-|open-perf|no-lazy-preload)/.test(a))
    readonly property QtObject harnessTimers: backend.testHarness() && !perfOnlyRun ? createHarnessTimers() : null
    Loader {
        active: Qt.application.arguments.indexOf("--keys-test") >= 0
        source: "KeysTest.qml"
        onLoaded: item.win = window
    }
    // --perf-test (TASK-0458): load timings, PERF lines.
    Loader {
        active: backend.testHarness() && Qt.application.arguments.indexOf("--perf-test") >= 0
        source: "PerfTest.qml"
        onLoaded: item.win = window
    }
    readonly property var kCallWindow: callWindowHolder.item
    property alias kTitleBar: titleBar
    readonly property var kCalendar: calendarHolder.item
    readonly property var kOneDrive: oneDriveHolder.item
    readonly property var kPreJoin: preJoinHolder.item
    Loader {
        active: Qt.application.arguments.indexOf("--flyouts-test") >= 0
        source: "FlyoutsTest.qml"
        onLoaded: item.win = window
    }
    Loader {
        active: Qt.application.arguments.indexOf("--kb-dialog-test") >= 0
        source: "KbDialogTest.qml"
        onLoaded: item.win = window
    }
    Loader {
        active: Qt.application.arguments.indexOf("--quick-views-check") >= 0
        source: "QuickViewsTest.qml"
        onLoaded: item.win = window
    }
    Loader {
        active: Qt.application.arguments.indexOf("--menu-keys-test") >= 0
        source: "MenuKeysTest.qml"
        onLoaded: item.win = window
    }
    Loader {
        active: Qt.application.arguments.indexOf("--thread-open-test") >= 0
        source: "ThreadOpenTest.qml"
        onLoaded: item.win = window
    }
    Loader {
        active: backend.testHarness() && Qt.application.arguments.some(a => a.startsWith("--open-perf"))
        source: "OpenPerfTest.qml"
        onLoaded: item.win = window
    }
    // Pin window on top.
    property bool pinned: false
    // Zoom (Teams' Settings and more ▸ Zoom, measured on winpc 2026-11-15):
    // 60% to 400% in 5% steps, Ctrl+- / Ctrl+= and Ctrl+0 to reset to
    // 100%. The whole window scales (popups too): its root item is drawn
    // scaled and laid out at the window's size divided by the zoom. Kept
    // across restarts (local setting "zoomPercent").
    property int zoomPercent: { const v = parseInt(backend.setting("zoomPercent")); return v >= 60 && v <= 400 ? v : 100 }
    readonly property real zoom: zoomPercent / 100
    function setZoom(p) {
        zoomPercent = Math.max(60, Math.min(400, Math.round(p / 5) * 5))
        backend.setSetting("zoomPercent", String(zoomPercent))
    }
    function zoomIn() { setZoom(zoomPercent + 5) }
    function zoomOut() { setZoom(zoomPercent - 5) }
    function zoomReset() { setZoom(100) }
    // The "on another device" banner's Join call (OtherDeviceBanner): a
    // meeting's pre-join (its join link from the call's chat, post,
    // organizer and tenant), a group chat's call joined as its Join does,
    // a 1:1 call's chat opened.
    function otherDeviceJoinUrl(c) {
        if (!c || !c.thread || !c.tenant || !c.organizer) return ""
        return "https://teams.microsoft.com/l/meetup-join/" + encodeURIComponent(c.thread) + "/" + (c.message || "0")
            + "?context=" + encodeURIComponent(JSON.stringify({ Tid: c.tenant, Oid: c.organizer }))
    }
    function joinOtherDeviceCall(c, chat, title) {
        const url = otherDeviceJoinUrl(c)
        if (url) { needPreJoin().openFor(url, title || qsTr("Meeting"), "", ""); return }
        window.show(); window.raise(); window.requestActivate()
        if (!chat) return
        rail.current = "chat"
        backend.selectChat(chat.id, chat.name)
        if (c.thread && chat.isGroup) backend.joinGroupCall()
    }
    // Teams reads the call store when the app becomes active again; OST
    // also reads it once a minute (it gets no SlimCore pushes) and when its
    // own call starts or ends.
    onActiveChanged: if (active && backend.signedIn) backend.refreshOtherDeviceCalls()
    // Memory back to the system (TASK-0492): the JS heap collected and the
    // allocator's free pages returned once the app is idle, 30 s after the
    // start or the last chat switch or view change, and when the window
    // is hidden or minimized (its scene graph's caches too). Nothing that
    // is shown changes.
    Timer {
        id: idleTrim
        interval: 30000
        running: true
        onTriggered: { gc(); backend.trimMemory("idle") }
    }
    Connections { target: backend; function onCurrentChatIdChanged() { idleTrim.restart() } }
    Connections { target: rail; function onCurrentChanged() { idleTrim.restart() } }
    onVisibilityChanged: v => {
        if (v !== Window.Hidden && v !== Window.Minimized) return
        window.releaseResources()
        gc()
        backend.trimWorkingSet("hidden")
    }
    // The working set back to the system once nobody has used OST for 5
    // minutes (no key, click or pointer movement in any of its windows)
    // and no call is on: the allocator's free pages and the pages of the
    // program's code and constants, which come back from the page cache
    // as they are used again (mem_trim.rs). Once per idle stretch
    // (TASK-0492).
    Timer {
        id: awayTrim
        interval: 60000; repeat: true
        running: backend.signedIn
        property bool done: false
        onTriggered: {
            const since = backend.msSinceInput()
            if (since >= 0 && since < 300000) { done = false; return }
            if (done || since < 0 || backend.callState) return
            done = true
            gc()
            backend.trimWorkingSet("away")
        }
    }
    Timer {
        interval: 60000; repeat: true; triggeredOnStart: true
        running: backend.signedIn
        onTriggered: backend.refreshOtherDeviceCalls()
    }
    Connections {
        target: backend
        function onCallStateChanged() { otherDeviceAfterCall.restart() }
        function onCallThreadIdChanged() { backend.updateOtherDeviceBanner() }
    }
    Timer { id: otherDeviceAfterCall; interval: 3000; onTriggered: backend.refreshOtherDeviceCalls() }
    function applyZoom() {
        contentItem.transformOrigin = Item.TopLeft
        contentItem.scale = zoom
        contentItem.width = width / zoom
        contentItem.height = height / zoom
    }
    onZoomChanged: applyZoom()
    onWidthChanged: Qt.callLater(applyZoom)
    onHeightChanged: Qt.callLater(applyZoom)
    Shortcut { sequences: ["Ctrl+=", "Ctrl++"]; context: Qt.WindowShortcut; onActivated: window.zoomIn() }
    Shortcut { sequence: "Ctrl+-"; context: Qt.WindowShortcut; onActivated: window.zoomOut() }
    Shortcut { sequence: "Ctrl+0"; context: Qt.WindowShortcut; onActivated: window.zoomReset() }
    // Settings > General > On close, keep the application running: closing
    // only hides the window; opening OST again brings it back.
    onClosing: close => {
        if (backend.setting("keepRunning") !== "false" && !window.reallyQuit) { close.accepted = false; window.hide() }
    }
    property bool reallyQuit: Qt.application.arguments.length > 1

    Connections {
        target: backend
        function onStatusNoteResultChanged() {
            const r = JSON.parse(backend.statusNoteResult || "{}")
            titleBar.statusNoteSaved(!!r.ok, r.message || "", !!r.pinned, r.html || "")
        }
    }
    // Calls and sharing set presence, as Teams' calling client state does.
    Connections {
        target: backend
        function onCallStateChanged() { backend.syncCallPresence() }
        function onCallSharingChanged() {
            backend.syncCallPresence()
            // Include sound: the computer's sound goes with the screen.
            backend.setShareSound(backend.callSharing && !!callWindow && callWindow.shareIncludeSound)
            // Presenter mode and give control follow the share.
            backend.presentingSharingChanged()
        }
        function onCallCameraOnChanged() { backend.presentingCameraChanged() }
    }
    // Bring the main window back (tray, or a second launch of OST).
    function showRaised() {
        window.show(); window.raise(); window.requestActivate()
    }
    // The tray, as Teams' (docs/spec/tray-and-lifecycle.md): the logo with
    // the presence badge; the account row, the status submenu (with Reset
    // Status), Help › Collect Support Files, and Quit, the only real quit.
    readonly property string myPresence: titleBar.presence
    readonly property string trayKind: {
        const p = myPresence.toLowerCase()
        return (p === "available" || p === "availableidle") ? "available"
            : (p === "away" || p === "berightback") ? "away"
            : (p === "busy" || p === "busyidle" || p === "inacall" || p === "inameeting" || p === "inaconferencecall") ? "busy"
            : (p === "donotdisturb" || p === "presenting" || p === "focusing" || p === "urgentinterruptionsonly") ? "dnd"
            : p === "outofoffice" ? "oof" : p === "offline" ? "offline" : "unknown"
    }
    function trayStatusLabel(p) {
        const s = titleBar.statuses.find(x => x.key.toLowerCase() === (p || "").toLowerCase())
        return s ? (s.key === "Away" ? qsTr("Away") : s.key === "Offline" ? qsTr("Offline") : s.label) : (p || qsTr("Available"))
    }
    // The tray (desktop/src/tray.rs): kept current from here; it calls
    // back for Show and Quit.
    readonly property bool trayShown: backend.signedIn && (Qt.application.arguments.length <= 1 || Qt.application.arguments.indexOf("--tray") >= 0)
    function refreshTray() {
        if (trayShown)
            backend.updateTray(trayKind, trayStatusLabel(myPresence), backend.userName + (backend.orgName ? " | " + backend.orgName : ""))
    }
    // Teams' taskbar badge (Windows' overlay on its taskbar button): the
    // app bar's badges added up (Activity, Chat), else your presence.
    readonly property int taskbarCount: !backend.signedIn ? 0
        : chatList.chats.filter(c => c.unread && !c.muted).length + backend.activityUnread
    function refreshTaskbarBadge() { backend.setTaskbarBadge(taskbarCount, backend.signedIn ? trayKind : "") }
    onTaskbarCountChanged: refreshTaskbarBadge()
    Component.onCompleted: {
        refreshTaskbarBadge(); backend.installLinkHandler(); Qt.callLater(applyZoom)
        // Your read receipts setting (Settings ▸ Privacy, which is made on
        // first use), as Teams reads it at start.
        backend.loadReadReceipts()
    }
    PlainToolTips {}

    // Settings ▸ Files and links ▸ "Always ask where to save downloaded
    // file": a download asks for its place (the download folder and the
    // file's name suggested).
    // Several downloads at once (a selection) ask one after another.
    FileDialog {
        id: saveAsDialog
        property int pending: 0
        property var queue: []
        title: qsTr("Save as")
        fileMode: FileDialog.SaveFile
        // (The file URL as it is: OST decodes it once, review M3a.)
        onAccepted: { backend.saveAsAnswer(pending, String(selectedFile)); Qt.callLater(next) }
        onRejected: { backend.saveAsAnswer(pending, ""); Qt.callLater(next) }
        function ask(r) {
            pending = r.id
            currentFolder = "file://" + r.folder
            selectedFile = "file://" + r.folder + "/" + r.name
            open()
        }
        function next() { if (visible || !queue.length) return; const r = queue[0]; queue = queue.slice(1); ask(r) }
    }
    Connections {
        target: backend
        function onSaveAsRequested(id, name, folder) {
            saveAsDialog.queue = saveAsDialog.queue.concat([{ id: id, name: name, folder: folder }])
            saveAsDialog.next()
        }
    }
    onTrayShownChanged: refreshTray()
    onTrayKindChanged: { refreshTray(); refreshTaskbarBadge() }
    onMyPresenceChanged: { refreshTray(); if (backend.signedIn) backend.noteAccountPresence(myPresence) }
    Connections {
        target: backend
        function onUserNameChanged() { window.refreshTray() }
        function onOrgNameChanged() { window.refreshTray() }
        function onTrayShow() { window.showRaised() }
        function onTrayQuit() { window.reallyQuit = true; Qt.quit() }
    }

    // Back/forward through the apps and chats you visited, as Teams does.
    property var navStack: []
    property int navIndex: -1
    property bool navApplying: false
    function navCurrent() {
        return { view: rail.current, chatId: backend.currentChatId, chatName: backend.currentChatName }
    }
    function navRecord() {
        if (navApplying) return
        const cur = navCurrent()
        const top = navIndex >= 0 ? navStack[navIndex] : null
        if (top && top.view === cur.view && (cur.view !== "chat" || top.chatId === cur.chatId)) return
        const stack = navStack.slice(0, navIndex + 1)
        stack.push(cur)
        navStack = stack.slice(-50)
        navIndex = navStack.length - 1
    }
    function navApply(i) {
        const e = navStack[i]
        if (!e) return
        navApplying = true
        navIndex = i
        rail.current = e.view
        if (e.view === "chat" && e.chatId && e.chatId !== backend.currentChatId) backend.selectChat(e.chatId, e.chatName)
        navApplying = false
    }
    function goBack() { if (conversation.channelAttendance) { conversation.channelAttendance = null; return } if (navIndex > 0) leaving(() => navApply(navIndex - 1)) }
    function goForward() { if (navIndex < navStack.length - 1) leaving(() => navApply(navIndex + 1)) }
    // Leaving the shown chat or channel while picking messages to forward
    // (Teams' multiselect speedbump, a blocking extension on the window's
    // next state change): it asks "Discard and leave" first; `go` runs on
    // Discard, or at once when nothing is being picked.
    function leaving(go) {
        if (conversation.visible && conversation.anySelecting) conversation.guardLeave(go)
        else if (followedPost && followedPost.visible && followedPost.selecting) followedPost.guardLeave(go)
        else if (activityPostView && activityPostView.visible && activityPostView.selecting) activityPostView.guardLeave(go)
        else go()
    }
    Connections {
        target: backend
        function onCurrentChatIdChanged() { window.navRecord() }
    }

    // --app-details=<appId>: Teams' app details dialog for an app: the page,
    // scrolled (sticky header), languages, All reviews (Sort), Permissions,
    // Write a review and Report review (never submitted), then an app from
    // More like this and Back. --share-app: the Share form for the app,
    // "OST group test" picked; --share-app-send then shares it there.
    // --open-chat: OST group test, where shared apps' cards are.
    readonly property string appDetailsTest: (Qt.application.arguments.find(a => a.startsWith("--app-details=")) || "").slice(14)
    // --draft-roam-test=<out|in|conflict>[,<chat name>] with --shots=<dir>
    // (run with OST_ROAM_DRAFTS=1, as Teams roams drafts only where
    // enableRoamMessageDraft is on). In that chat (default OST Test 2):
    // out: type a draft with a mention, capture it, wait for it to roam,
    //   switch chats (the Drafts view) and back, then clear it (it is
    //   deleted from the service);
    // in: wait for another device's draft to come in, capture the box and
    //   the Drafts view; --draft-roam-clear then clears it;
    // conflict: type a draft of OST's own, wait for the other device's one
    //   to show as a conflict, capture the banner and "Saved draft", then
    //   Discard it (or "Use this version" with --draft-roam-use) and clear.
    // Logs DRAFTROAM lines; nothing is sent.
    Timer {
        readonly property var args: Qt.application.arguments
        readonly property var opts: (args.find(a => a.startsWith("--draft-roam-test=")) || "").slice(18).split(",")
        running: opts[0].length > 0 && backend.signedIn && chatList.chats.length > 1
        interval: 2000; repeat: true
        property int step: 0
        property var chat: null
        onTriggered: {
            const mode = opts[0], want = opts[1] || "OST Test 2"
            const dir = (args.find(a => a.startsWith("--shots=")) || "--shots=/tmp/draftroam").slice(8) + "/"
            const cap = tag => window.contentItem.grabToImage(r => r.saveToFile(dir + "draft-roam-" + mode + "-" + tag + ".png"))
            const log = (tag, x) => console.warn("DRAFTROAM", mode, tag, JSON.stringify(x))
            const c = conversation.composeForTest()
            const kept = () => JSON.parse(backend.draftJson(chat.id) || "null")
            if (step === 0) {
                chat = chatList.chats.find(x => x.name === want) || null
                if (!chat) { log("no chat", want); Qt.quit(); return }
                backend.selectChat(chat.id, chat.name)
            } else if (mode === "out") {
                if (step === 2) {
                    c.clearForTest(); c.insertText("OST draft roam test ")
                    c.insertMentionOf({ mri: backend.userMri, name: "OST Test 1" })
                    c.insertText("with a mention")
                    conversation.saveDraft(chat.id)
                } else if (step === 3) { log("typed", kept()); cap("typed") }
                // A change: the same draft again (PUT).
                else if (step === 4) { c.insertText(" and a change"); conversation.saveDraft(chat.id) }
                else if (step === 6) {
                    const other = chatList.chats.find(x => x.id !== chat.id)
                    backend.selectChat(other.id, other.name); chatList.openDrafts()
                } else if (step === 7) { log("listed", (backend.draftsJson ? JSON.parse(backend.draftsJson) : []).find(x => x.id === chat.id)); cap("drafts") }
                else if (step === 8) { chatList.draftsOpen = false; backend.selectChat(chat.id, chat.name) }
                else if (step === 9) { log("back", c.plainText()); cap("back") }
                else if (step === 10) { c.clear(); conversation.saveDraft(chat.id) }
                else if (step === 13) { log("cleared", kept()); Qt.quit() }
            } else if (mode === "in") {
                if (step >= 2 && step < 20 && (c.plainText().trim() || step === 19)) {
                    log("box", c.plainText()); log("kept", kept()); cap("box")
                    chatList.openDrafts(); step = 20
                } else if (step === 21) {
                    log("listed", (backend.draftsJson ? JSON.parse(backend.draftsJson) : []).find(x => x.id === chat.id)); cap("drafts")
                } else if (step === 22) {
                    chatList.draftsOpen = false; backend.selectChat(chat.id, chat.name)
                } else if (step === 23) {
                    if (args.indexOf("--draft-roam-clear") >= 0) { c.clear(); conversation.saveDraft(chat.id) }
                } else if (step === 25) { log("end", kept()); Qt.quit() }
            } else if (mode === "conflict") {
                if (step === 2) { c.clearForTest(); c.insertText("OST draft roam conflict, this device's"); conversation.saveDraft(chat.id) }
                else if (step >= 3 && step < 30 && (c.draftConflict || step === 29)) {
                    log("banner", c.draftConflict); log("conflict", c.conflictDraft); cap("banner")
                    step = 29
                } else if (step === 30) c.viewConflict()
                else if (step >= 3 && step < 30) {
                    // Opening the chat again reads the service's drafts.
                    const other = chatList.chats.find(x => x.id !== chat.id)
                    if (step % 3 === 0) backend.selectChat(other.id, other.name)
                    else if (step % 3 === 1) backend.selectChat(chat.id, chat.name)
                } else if (step === 31) cap("dialog")
                else if (step === 32) { c.conflictDialogForTest().close(); c.conflictResolved(args.indexOf("--draft-roam-use") >= 0) }
                else if (step === 33) { log("resolved", kept()); log("box", c.plainText()); cap("resolved") }
                else if (step === 34) { c.clear(); conversation.saveDraft(chat.id) }
                else if (step === 37) { log("cleared", kept()); Qt.quit() }
            }
            step++
        }
    }
    KeyTyper { id: draftTyper }
    // --pointer-script="cmd;cmd;…" with --shots=<dir>: drive this window
    // with its own mouse events (nothing else on the screen is touched),
    // one command every 400 ms: hover:X,Y | click:X,Y (window
    // coordinates) | wait:MS | shot:NAME (NAME.png) | open:<chat id>.
    KeyTyper { id: pointerTyper; anchors.fill: parent }

    property var findTestWindow: null

    // --activity-watch: log each change to the feed (live-update check).
    Connections {
        target: backend
        enabled: Qt.application.arguments.indexOf("--activity-watch") >= 0
        function onActivityJsonChanged() {
            const items = backend.activityJson ? JSON.parse(backend.activityJson) : []
            console.warn("ACTIVITY-FEED", items.length, items.length ? items[0].title : "", "badge", backend.activityUnread)
        }
    }

    // --activity-calendar-test=<dir>: Activity's menu, filter and a missed
    // call, then the calendar's scroll, pane (collapsed, two months, Show
    // all) and a peek card (--peek=<subject>); --add-calendar opens
    // Outlook's Add calendar and keeps it. Captures in <dir>, state on the
    // log as T367.
    Timer {
        id: t367
        readonly property var args: Qt.application.arguments
        readonly property string dir: (args.find(a => a.startsWith("--activity-calendar-test=")) || "").slice(25)
        running: dir.length > 0 && backend.signedIn && backend.activityJson.length > 2
        interval: 2500
        repeat: true
        property int step: 0
        property int waited: 0
        function shot(name) { window.contentItem.grabToImage(g => g.saveToFile(dir + "/" + name + ".png")) }
        function arg(n) { const a = args.find(x => x.startsWith("--" + n + "=")); return a ? a.slice(n.length + 3) : "" }
        onTriggered: {
            const items = JSON.parse(backend.activityJson)
            const missed = items.find(i => i.kind === "missedCall")
            const only = arg("t367-only")
            if (only === "calendar" && step < 10) step = 10
            // (a capture lands a frame later: each state gets a step of its own)
            if (step === 0) { rail.current = "activity"; activityView.selectedId = ""; activityView.selectedKind = "" }
            else if (step === 1) { activityView.menuForTest().open(); console.warn("T367 menu", JSON.stringify(activityView.menuForTest().items)) }
            else if (step === 2) shot("act-menu")
            else if (step === 3) { activityView.menuForTest().close(); activityView.toggleFilter() }
            else if (step === 4) shot("act-filter-empty")
            else if (step === 5) activityView.filterFieldForTest().text = arg("filter") || "test 3"
            else if (step === 6) { shot("act-filter"); console.warn("T367 filter", activityView.nameFilter, "shown", activityView.shown.length, "of", items.length) }
            else if (step === 7) { activityView.toggleFilter(); if (missed) activityView.openItem(missed); console.warn("T367 missed", !!missed, missed ? missed.title : "") }
            else if (step === 8) { console.warn("T367 calls", window.activityCalls, needCalls().visible, needCalls().filter, needCalls().inActivity, "conversation", conversation.visible); shot("act-missed") }
            else if (step === 9) { if (needCalls().calls.length === 0 && waited++ < 12) return; console.warn("T367 calls rows", needCalls().calls.length, needCalls().shown.length); shot("act-missed-later") }
            else if (step === 10) { rail.current = "calendar" }
            else if (step === 11) { console.warn("T367 scroll", JSON.stringify(needCalendar().gridScrollForTest()), new Date().toTimeString()); shot("cal-open") }
            else if (step === 12) needCalendar().monthOpen = false
            else if (step === 13) shot("cal-collapsed")
            else if (step === 14) { needCalendar().monthOpen = true; needCalendar().miniMonths = 2 }
            else if (step === 15) shot("cal-two")
            else if (step === 16) { needCalendar().miniMonths = 1; needCalendar().showAllCalendars = true }
            else if (step === 17) { shot("cal-all"); console.warn("T367 groups", JSON.stringify(needCalendar().paneGroups.map(g => [g.kind, g.name, g.calendars.map(c => c.name)]))) }
            else if (step === 18) needCalendar().shift(1)
            else if (step === 19) { console.warn("T367 next week scroll", JSON.stringify(needCalendar().gridScrollForTest())); shot("cal-next") }
            else if (step === 20) needCalendar().shift(-1)
            else if (step === 21) { const p = arg("peek"); console.warn("T367 peek", p, needCalendar().cardForTest(p)) }
            else if (step === 22) shot("cal-peek")
            else if (step === 23) { needCalendar().detailsForTest.close(); if (args.indexOf("--add-calendar") >= 0) needCalendar().openAddCalendar() }
            else if (step === 30) { shot("cal-add"); if (args.indexOf("--add-calendar") < 0) Qt.quit() }
            else if (step > 30 && args.indexOf("--add-calendar") >= 0) { if (step % 4 === 0) { console.warn("T367 calendars", JSON.stringify(needCalendar().calendarList.map(c => c.name + "|" + c.section_kind))); shot("cal-add-" + step) } }
            step++
        }
    }

    // A big view or window made on first use (TASK-0505), not when the
    // main window is made: when it is first shown (`shown`), or when a
    // caller asks for it (`get()`, which makes it at once and returns it).
    // Once made it is kept, as the eager view was. `preload()` makes it
    // ahead of use, while the app is idle.
    component LazyView: Loader {
        /// The view is on screen (its app picked, its pane opened).
        property bool shown: false
        // (Set, never bound: once made it stays, and making it doesn't
        // re-enter a binding.)
        active: false
        /// Made just after the change that shows it has been handled
        /// (Qt.callLater), not inside it: the call window, which a call's
        /// start shows before the backend starts connecting, so the call
        /// connects while the window is made (TASK-0492).
        property bool deferShow: false
        onShownChanged: {
            if (!shown) return
            if (deferShow) Qt.callLater(() => { if (shown) active = true })
            else active = true
        }
        // (Checked once the window is made: the backend's start, which
        // runs as it completes, can still change what is shown, e.g. the
        // sign-in once credentials are found.)
        Component.onCompleted: Qt.callLater(() => { if (shown) active = true })
        /// The view, made now if it isn't yet.
        function get() {
            if (!item) {
                asynchronous = false
                active = true
            }
            return item
        }
        /// Make it now, ahead of use; returns how long that took (ms).
        /// (In one go, not as an asynchronous incubation: Calendar,
        /// incubated in slices while its data came in, sometimes made
        /// MeetingForm's objects without their parents' default property
        /// ("Cannot find member data") and then crashed in
        /// QQmlConnections::connectSignalsToMethods; so did asking for the
        /// view mid-incubation, whether Qt was made to finish it or it was
        /// dropped. TASK-0518.)
        function preload() {
            if (active) return 0
            const t = Date.now()
            asynchronous = false
            active = true
            return Date.now() - t
        }
    }
    // Resize from the edges when we draw our own frame.
    component Edge: MouseArea {
        property int edges
        enabled: !backend.systemFrame && window.visibility !== Window.Maximized
        z: 1000
        hoverEnabled: true
        onPressed: window.startSystemResize(edges)
    }
    Edge { edges: Qt.LeftEdge; x: 0; y: 6; width: 4; height: parent.height - 12; cursorShape: Qt.SizeHorCursor }
    Edge { edges: Qt.RightEdge; x: parent.width - 4; y: 6; width: 4; height: parent.height - 12; cursorShape: Qt.SizeHorCursor }
    Edge { edges: Qt.TopEdge; x: 6; y: 0; width: parent.width - 12; height: 4; cursorShape: Qt.SizeVerCursor }
    Edge { edges: Qt.BottomEdge; x: 6; y: parent.height - 4; width: parent.width - 12; height: 4; cursorShape: Qt.SizeVerCursor }
    Edge { edges: Qt.TopEdge | Qt.LeftEdge; x: 0; y: 0; width: 6; height: 6; cursorShape: Qt.SizeFDiagCursor }
    Edge { edges: Qt.TopEdge | Qt.RightEdge; x: parent.width - 6; y: 0; width: 6; height: 6; cursorShape: Qt.SizeBDiagCursor }
    Edge { edges: Qt.BottomEdge | Qt.LeftEdge; x: 0; y: parent.height - 6; width: 6; height: 6; cursorShape: Qt.SizeBDiagCursor }
    Edge { edges: Qt.BottomEdge | Qt.RightEdge; x: parent.width - 6; y: parent.height - 6; width: 6; height: 6; cursorShape: Qt.SizeFDiagCursor }
    FontLoader { source: "../assets/fonts/selawk.ttf" }
    FontLoader { source: "../assets/fonts/selawksb.ttf" }
    FontLoader { source: "../assets/fonts/selawkb.ttf" }
    FontLoader { source: "../assets/fonts/selawksl.ttf" }
    FontLoader { source: "../assets/fonts/CascadiaMono-Regular.ttf" }

    // The chat list, parsed once per change and shared by every view (each
    // used to parse chatsJson itself, the eagerly made Conversations about
    // ten times over).
    QtObject {
        id: chatStore
        readonly property var list: { try { return backend.chatsJson ? JSON.parse(backend.chatsJson) : [] } catch (e) { return [] } }
        readonly property var byId: { const m = ({}); for (const c of list) m[c.id] = c; return m }
    }

    Backend {
        id: backend
        // --assume-focused: captures run offscreen, where nothing has focus.
        windowActive: window.active || Qt.application.arguments.indexOf("--assume-focused") >= 0
        onWindowActiveChanged: if (windowActive) markCurrentRead()
        Component.onCompleted: start()
        onActivateRequested: { window.show(); window.raise(); window.requestActivate() }
        onRemindersRequested: { rail.current = "chat"; chatList.openQuick("reminders") }
        // A Teams link from the command line, the browser's "Join on the
        // Teams app" or another launch (TASK-0369): opened once signed in.
        onTeamsLinkRequested: if (signedIn) window.openTeamsLink(takeTeamsLink())
        onSignedInChanged: if (signedIn) deliverTeamsLink()
    }

    // ── Teams links (TASK-0369; teams_link.rs reads them) ──────────────
    /// Open a Teams link read by backend.takeTeamsLink / teamsLinkJson
    /// (`{kind, …}` JSON) where Teams desktop opens it: a meeting's
    /// pre-join, a chat, a channel, a message, a file in the viewer. A
    /// link OST can't open says so, with the link one click from the
    /// browser. Returns whether it was handled.
    function openTeamsLink(json) {
        if (!json) return false
        let l
        try { l = JSON.parse(json) } catch (e) { return false }
        const nameOf = window.linkChatName
        // As picking it in the chat list: Drafts, Copilot and the like
        // close, and the chat shows its messages (not a tab left open or a
        // post's details). Its name comes from OST's own lists, never from
        // the link: one the lists don't have yet shows a plain "Chat" or
        // "Channel" until they name it (linkNameFor).
        const toChat = id => {
            rail.current = "chat"
            const known = nameOf(id)
            window.linkNameFor = known ? "" : id
            chatList.chatSelected(id, known || (id.endsWith("@thread.tacv2") || id.endsWith("@thread.skype") ? qsTr("Channel") : id.indexOf("19:meeting_") === 0 ? qsTr("Meeting chat") : qsTr("Chat")))
            conversation.tab = ""
            conversation.postViewRoot = ""
        }
        // The personal account signed in beside this one ({ found, profile };
        // the first account's profile is ""). (A try statement directly in
        // a switch case crashes qmllint 6.10 and 6.11.)
        const personalProfile = () => { try { return JSON.parse(backend.personalAccountProfile()) } catch (e) { return { found: false, profile: "" } } }
        const cant = (text, url) => window.showToast({ text: text, intent: "error", duration: 10000, action: url ? qsTr("Open in browser") : "", onAction: url ? () => backend.openExternal(url) : null })
        switch (l.kind) {
        case "open": return true
        case "meeting": {
            // The meeting's own title and times when the calendar has it;
            // else the pre-join learns them from the meeting (preheat).
            // The event with this meeting's thread and message id (a
            // channel's meetings share its thread).
            const key = u => { try { const m = /\/meetup-join\/([^/?#]+)\/([^/?#]+)/.exec(u); return m ? decodeURIComponent(m[1]) + "/" + m[2] : "" } catch (e) { return "" } }
            const want = key(l.url)
            const thread = want.split("/")[0]
            const ev = (backend.calendarJson ? JSON.parse(backend.calendarJson) : []).find(e => e.join_url && want && key(e.join_url) === want)
            needPreJoin().openFor(l.url, ev ? ev.subject : (nameOf(thread) || qsTr("Microsoft Teams meeting")), ev ? ev.start_utc : "", ev ? ev.end_utc : "")
            needPreJoin().titleFromDetails = !ev
            return true
        }
        case "meetingId":
            // Join with an ID, as Teams resolves a short link.
            window.linkJoinById = true
            needCalendar().joinWithId(l.id, l.passcode)
            return true
        case "personalMeeting": {
            // A Teams (free) meeting (TASK-0298): a personal account joins
            // it as Teams for personal use does, a /meet/ link by its ID
            // and passcode; a work account hands it to the personal
            // account signed in next to it.
            if (backend.personalAccount) {
                const m = /\/meet\/(\d+)(?:\?(?:.*&)?p=([^&#]*))?/.exec(l.url)
                if (m) {
                    window.linkJoinById = true
                    needCalendar().joinWithId(m[1], m[2] ? decodeURIComponent(m[2]) : "")
                } else {
                    needPreJoin().openFor(l.url, qsTr("Microsoft Teams meeting"), "", "")
                    needPreJoin().titleFromDetails = true
                    needPreJoin().fromLink = true
                }
                return true
            }
            const personal = personalProfile()
            if (personal.found) { backend.openLinkInAccount(personal.profile, l.url); return true }
            cant(qsTr("Add a personal account to join this Teams (free) meeting."), l.url)
            return true
        }
        case "chat": toChat(l.thread); return true
        case "channel": toChat(l.thread); return true
        case "message":
            // Shown once the chat's messages are in (they load afresh).
            window.linkJump = { thread: l.thread, message: l.message, parent: l.parent || "" }
            toChat(l.thread)
            return true
        case "newChat":
            rail.current = "chat"
            chatList.copilotOpen = false; chatList.draftsOpen = false; chatList.mentionsOpen = false; chatList.yourTeamsOpen = false
            window.composing = true
            newChatLink.begin(l)
            return true
        case "file":
            rail.current = "chat"
            fileViewer.show({ name: l.name, file_type: l.fileType, object_url: l.objectUrl, location: "", site_url: "" })
            return true
        case "inApp": rail.current = "chat"; conversation.openLink(l.url); return true
        case "unsupported": cant(qsTr("OST can't open this kind of Teams link yet."), l.url); return true
        }
        return false
    }
    /// A chat's or channel's name from OST's own lists ("" when they don't
    /// have it).
    function linkChatName(id) {
        const c = (chatList.chats || []).find(c => c.id === id)
        if (c) return c.name
        for (const t of (backend.teamsJson ? JSON.parse(backend.teamsJson) : [])) {
            const ch = (t.channels || []).find(c => c.id === id)
            if (ch) return ch.name
        }
        return ""
    }
    /// A chat a link opened before the lists named it: named once they do.
    property string linkNameFor: ""
    function fixLinkName() {
        if (!window.linkNameFor) return
        if (backend.currentChatId !== window.linkNameFor) { window.linkNameFor = ""; return }
        const n = window.linkChatName(window.linkNameFor)
        if (n) { window.linkNameFor = ""; backend.currentChatName = n }
    }
    Connections {
        target: backend
        function onTeamsJsonChanged() { window.fixLinkName() }
        function onChatsJsonChanged() { window.fixLinkName() }
    }
    /// A message link's message, shown once its chat's messages load.
    property var linkJump: null
    Connections {
        target: backend
        function onMessagesJsonChanged() {
            const j = window.linkJump
            if (!j || backend.currentChatId !== j.thread || !backend.messagesJson || backend.messagesJson === "[]") return
            window.linkJump = null
            // After the chat's view has taken the new messages. A channel
            // reply opens its post's whole thread (the threads pane in a
            // threads channel, the post view in a posts channel), where the
            // replies a post folds away are shown.
            Qt.callLater(() => {
                conversation.showFound(j.message, [], j.parent)
                if (!j.parent || !conversation.isChannel) return
                if (conversation.threadsLayout) { threadsPane.channelId = backend.currentChatId; threadsPane.openThread(j.parent) }
                else conversation.openPostView(j.parent)
            })
        }
    }
    /// A Join with an ID started by a short link: its failure is told (the
    /// Join with an ID dialog isn't open to tell it).
    property bool linkJoinById: false
    Connections {
        target: backend
        function onCalendarActionDone(op, result, error) {
            if (op !== "joinById" || !window.linkJoinById || backend.calendarActionFrom) return
            window.linkJoinById = false
            if (error) window.showToast({ text: error, intent: "error", duration: 8000 })
            // Its pre-join (opened by the calendar's handler) takes the
            // meeting's title and times from the meeting, as for a link.
            // Teams free's pre-join for a link says "Microsoft Teams
            // meeting" whatever the meeting is called (testpc2, 2026-11-29).
            else Qt.callLater(() => {
                if (!preJoin || !preJoin.visible) return
                if (backend.personalAccount) { needPreJoin().subject = qsTr("Microsoft Teams meeting"); needPreJoin().fromLink = true }
                else needPreJoin().titleFromDetails = true
            })
        }
    }
    // The form went away (cancelled, another chat opened): the link's
    // lookup stops with it.
    Connections { target: window.newChat; function onVisibleChanged() { if (!window.newChat.visible) newChatLink.stop() } }
    /// A new-chat link's people (e-mail addresses / UPNs), found one by one
    /// in the To: line's search, then its name and message.
    Timer {
        id: newChatLink
        interval: 400; repeat: true
        property var want: []
        property var link: null
        property int waited: 0
        /// The link's people no one was found for.
        property var missed: []
        function begin(l) {
            // A form already open starts over: only the link's people.
            needNewChat().reset()
            link = l; want = l.users.slice(); waited = 0; missed = []
            if (l.message) needNewChat().setMessage(l.message)
            if (l.topic && l.users.length > 1) { needNewChat().naming = true; needNewChat().nameText = l.topic }
            if (want.length) { needNewChat().search(want[0]); restart() }
        }
        onTriggered: {
            const u = want[0]
            const s = needNewChat().suggested || {}
            const hit = s.query === u ? (s.items || []).find(p => [p.upn, p.sub, p.mail].some(m => m && String(m).toLowerCase() === u.toLowerCase())) : null
            if (!hit && ++waited < 25) return
            if (hit) needNewChat().pick(hit)
            else missed = missed.concat([u])
            want = want.slice(1); waited = 0
            if (want.length) { needNewChat().search(want[0]); return }
            stop()
            // Someone the link names wasn't found: the chat isn't the one
            // the link meant, so its message isn't put anywhere, and the
            // form says who is missing.
            if (missed.length) {
                needNewChat().setMessage("")
                window.showToast({ text: qsTr("Couldn't find %1. Add them in To: before you send.").arg(missed.join(", ")), intent: "error", duration: 10000 })
                return
            }
            // One person you already chat with: Teams shows that chat, and
            // the message waits in its own compose box.
            if (link.message && needNewChat().visible && needNewChat().history) {
                const chat = needNewChat().existingChat
                Qt.callLater(() => { if (needNewChat().visible && backend.currentChatId === chat) conversation.setComposeText(link.message) })
            }
        }
    }

    // OST_SCREENSHOT=<file.png>: render, optionally open a chat, save, quit.
    // Used for pixel comparison against the reference client.
    property bool sentTest: false
    property bool jumped: false
    property bool signInShot: false
    // Positional arguments (never flags): <shot.png> [send text] [awaited text].
    // (A Teams link, the desktop entry's %u, is not one: TASK-0369.)
    readonly property var positional: Qt.application.arguments.slice(1).filter(a => !a.startsWith("--") && !/^(web\+)?msteams:|^https?:\/\//i.test(a))
    readonly property string shotPath: positional.length > 0 ? positional[0] : ""

    // OST's update check (About OST's line), as Teams checks: soon after
    // start, then daily.
    Timer {
        interval: 20000; running: true; repeat: true
        onTriggered: { backend.checkForUpdates(); interval = 24 * 3600 * 1000 }
    }
    // Teams' notification banners: messages, meetings that started, the
    // test banner, and the incoming call, in the corner Settings picks.
    NotificationBanners {
        id: banners
        onOpenChat: (chatId, chatName) => backend.openFromNotification(chatId, chatName)
        onOpenView: view => {
            if (view !== "reminders") return
            window.show(); window.raise(); window.requestActivate()
            rail.current = "chat"; chatList.openQuick("reminders")
        }
        onJoinMeeting: (chatId, chatName) => backend.joinFromNotification(chatId, chatName)
        // A scheduled meeting's start notification: its pre-join.
        onJoinMeetingUrl: (url, title) => needPreJoin().openFor(url, title, "", "")
        onOpenSettings: window.launchSettings("notifications")
        onAcceptCall: video => backend.acceptCall(video)
        onDeclineCall: backend.declineCall()
        onAcceptWaitingCall: video => window.acceptWaitingCall(video)
        onDeclineWaitingCall: backend.declineWaitingCall()
        // Ignore: stop ringing here; the call isn't declined.
        onIgnoreCall: backend.setRinger(false)
    }
    Connections { target: backend; function onBannerRequested(json) { banners.add(json) } }
    // Teams' ringtone while a call rings (Settings ▸ Calls ▸ Choose a
    // ringtone for you; Ring by default), on the speaker and on the
    // secondary ringer when one is chosen, again and again.
    readonly property string ringtoneName: {
        let s = {}
        try { s = JSON.parse(backend.settingsJson || "{}") } catch (e) {}
        const list = (((s.mt || {}).voice || {}).ringtoneSettings || {}).assignments
        const own = list && list.ringToneAssignments ? list.ringToneAssignments.find(a => a.type === "Regular") : null
        return own && own.value ? own.value : "Ring"
    }
    MediaDevices { id: ringDevices }
    function outputNamed(name) {
        return ringDevices.audioOutputs.find(d => d.description === name || d.id == name) || null
    }
    // The ringers, made the first time a call rings (TASK-0505: a media
    // player opens its file and the media backend when it's made).
    Loader {
        id: ringers
        active: false
        sourceComponent: Component {
            QtObject {
                readonly property MediaPlayer ringer: MediaPlayer {
                    id: ringer
                    source: "../assets/sounds/" + window.ringtoneName.toLowerCase() + ".mp3"
                    loops: MediaPlayer.Infinite
                    audioOutput: AudioOutput { device: window.outputNamed(backend.setting("speakerDevice")) || ringDevices.defaultAudioOutput }
                    onErrorOccurred: (e, msg) => console.warn("RINGER error", source, msg)
                    onPlayingChanged: console.info("RINGER", playing ? "playing" : "stopped", source)
                }
                readonly property MediaPlayer secondRinger: MediaPlayer {
                    id: secondRinger
                    source: ringer.source
                    loops: MediaPlayer.Infinite
                    readonly property var device: window.outputNamed(backend.setting("secondaryRinger"))
                    audioOutput: AudioOutput { device: secondRinger.device || ringDevices.defaultAudioOutput }
                }
            }
        }
    }
    Connections {
        target: backend
        function onRingerOnChanged() {
            if (backend.ringerOn) {
                ringers.active = true
                const r = ringers.item
                r.ringer.play()
                if (r.secondRinger.device) r.secondRinger.play()
            } else if (ringers.item) { ringers.item.ringer.stop(); ringers.item.secondRinger.stop() }
        }
    }
    // The incoming call is a banner while it rings.
    readonly property bool ringing: backend.callState === "ringing"
    onRingingChanged: {
        // (A Teams Rooms device rings on its home screen instead.)
        if (ringing && !backend.roomMode) banners.add({ id: "call", kind: "call", title: backend.callPeer, senderMri: backend.callPeerId, video: backend.callVideoOffered, silent: true })
        else banners.dismiss("call")
    }
    // Call waiting (TASK-0502): a second call rings over the call with the
    // same toast; Accept holds the call, Decline ends only the second.
    readonly property var waitingCall: backend.callWaitingJson ? JSON.parse(backend.callWaitingJson) : null
    // The window turns to the second call: the first call's chat pane and
    // private chats close (their composer would write to the first chat).
    function acceptWaitingCall(video) {
        callWindow.side = ""
        callWindow.closeAllPrivateTabs()
        backend.acceptWaitingCall(video)
    }
    onWaitingCallChanged: {
        if (waitingCall) banners.add({ id: "waiting", kind: "call", waiting: true, title: waitingCall.name, senderMri: waitingCall.id, video: waitingCall.video, silent: true })
        else banners.dismiss("waiting")
        // It rings as Teams' second call does (the ringtone), until it's
        // answered, declined, ignored or gone.
        backend.setRinger(!!waitingCall || backend.callState === "ringing")
    }
    // A video call is often known only after it starts ringing.
    Connections {
        target: backend
        function onCallVideoOfferedChanged() {
            if (window.ringing && !backend.roomMode) banners.add({ id: "call", kind: "call", title: backend.callPeer, senderMri: backend.callPeerId, video: backend.callVideoOffered, silent: true })
        }
    }
    // Teams' Rejoin: back into the meeting last joined.
    function rejoinMeeting() { backend.rejoinMeeting() }
    // The service ended the call for a reason Teams shows a screen for:
    // in the lobby the pre-join window turns into it, in the meeting the
    // meeting window does.
    Connections {
        target: backend
        function onCallEndReasonChanged() {
            const r = backend.callEndReason
            if (!r) return
            console.info("call ended:", r)
            // Our other device took the meeting over: Teams' handoff
            // screen in the meeting window, which then closes.
            if (r === "transferred") { needCallWindow().retryReason = ""; needCallWindow().handoff = true; return }
            if (preJoin && (preJoin.lobby || (preJoin.visible && r !== "removed"))) preJoin.retryReason = r
            else needCallWindow().retryReason = r
        }
    }
    // In the lobby, the meeting's own times fill the pre-join date line.
    Connections {
        target: backend
        function onCallMeetingInfoJsonChanged() {
            if (!preJoin || !preJoin.lobby || preJoin.timesKnown || !backend.callMeetingInfoJson) return
            const i = JSON.parse(backend.callMeetingInfoJson)
            needPreJoin().setTimes(i.start, i.end)
        }
    }
    /// A channel reply's Meet Now (Teams' reply compose + menu, TASK-0420):
    /// the pre-join for a meeting in that post's thread.
    function replyMeetNow(channelId, channelName, rootId) {
        needPreJoin().openMeetNow(channelId, qsTr("Meeting in \"%1\"").arg(channelName), rootId)
    }
    LazyView {
        id: preJoinHolder
        // (A window: shown by its callers, made by needPreJoin(), and made
        // when a call waits in the lobby, which it shows even for a join
        // that didn't go through it: a room's or a cast's.)
        shown: backend.callState === "lobby"
        sourceComponent: Component {
            PreJoin {
                id: preJoinSelf
                onGreenScreenSettings: window.showGreenScreenSettings()
                // A device flyout's More audio settings: Settings ▸ Devices.
                // (The pre-join stays open.)
                onMoreAudioSettings: { rail.current = "settings"; needSettings().pageForTest("devices"); window.raise(); window.requestActivate() }
                // Held in the lobby: Teams shows this screen again until we're let in.
                lobby: backend.callState === "lobby"
                presenterConnected: backend.callLobbyPresenter
                userName: backend.userName
                onLobbyChanged: if (lobby) { show(); raise(); if (!timesKnown) backend.loadMeetingInfo() } else if (visible && !retryReason) close()
                // (Made while already held in the lobby: shown as on entering it.)
                Component.onCompleted: if (lobby) { show(); raise(); if (!timesKnown) backend.loadMeetingInfo() }
                // Rejoin (nobody let us in): straight back into the lobby, as Teams.
                onRejoin: window.rejoinMeeting()
                onJoin: (micOn, withAudio, cameraOn) => {
                    window.muteOnJoin = !micOn
                    window.noAudioOnJoin = !withAudio
                    window.cameraOnJoin = !!cameraOn
                    window.roomOnJoin = audio === "room" && !!room && !!room.speaker
                    // A tenant room (Teams' roomParticipantToAdd): added once in.
                    window.tenantRoomOnJoin = audio === "room" && !!room && !!room.mri ? room : null
                    window.phoneOnJoin = audio === "phone"
                    window.transferOnJoin = transfer
                    // (A channel reply's Meet Now: in its post's thread.)
                    if (meetNow && !joinUrl && meetRoot) backend.channelMeetNowInThread(meetChannel, meetRoot, subject.trim() || "Meeting")
                    else if (meetNow && !joinUrl) backend.channelMeetNow(meetChannel, subject.trim() || "Meeting")
                    // Teams' Join now on the call its pre-join preheated.
                    else {
                        // A Meet now renamed in its pre-join: named once joined.
                        window.meetNowTopic = meetNow && subject.trim() && subject.trim() !== createdSubject ? subject.trim() : ""
                        backend.joinMeetingFromPrejoin(joinUrl, subject, micOn, withAudio)
                    }
                }
                // Preview as Attendee: the town hall as its attendees see it.
                onJoinAsAttendee: { window.muteOnJoin = true; window.noAudioOnJoin = false; window.cameraOnJoin = false; backend.joinPrejoinAsAttendee(joinUrl, subject) }
                // Cancel, Escape or closing the window without joining: Teams
                // leaves the call its pre-join preheated.
                onCancelled: backend.cancelPrejoin()
                // (Also while in another call: that pre-join preheated too.)
                onVisibleChanged: if (!visible) Qt.callLater(() => { if (!preJoinSelf.visible) backend.cancelPrejoin() })
                // The switches still count in the lobby: they apply once admitted.
                onMicOnChanged: if (lobby) window.muteOnJoin = !micOn
                onCameraOnChanged: if (lobby) window.cameraOnJoin = cameraOn
                onLeaveLobby: backend.hangUp()
            }
        }
    }
    readonly property var preJoin: preJoinHolder.item
    function needPreJoin() { return preJoinHolder.get() }
    // Joining with a connected room device (Teams' BYOD Room audio):
    // once connected, Teams opens the shared display on the room's screen
    // (a second display; with one display it opens nothing) and says
    // "Connected to a room device".
    property bool roomOnJoin: false
    // Room audio with one of the tenant's rooms (Teams' join with a room):
    // once in the meeting, Teams adds the room (its audio system joins).
    property var tenantRoomOnJoin: null
    // Joining with the mic off (pre-join switch): mute once connected.
    property bool muteOnJoin: false
    // A Meet now's title edited in its pre-join: the meeting's chat is
    // named with it once we're in (Teams: "<you> named the meeting …").
    property string meetNowTopic: ""
    Connections {
        target: backend
        enabled: window.meetNowTopic !== ""
        function onCallStateChanged() {
            if (backend.callState === "connected" && backend.callThreadId) { backend.setMeetingTopic(backend.callThreadId, window.meetNowTopic); window.meetNowTopic = "" }
            else if (backend.callState === "" || backend.callState === "ended") window.meetNowTopic = ""
        }
    }
    // "Don't use audio": no sound either way once connected.
    property bool noAudioOnJoin: false
    // The pre-join after "Transfer to this device" (TASK-0408): once
    // connected, our other devices leave the meeting (Teams removes them
    // when the call reaches Connected).
    property bool transferOnJoin: false
    // "Phone audio": once connected Teams offers Call me or the dial-in
    // numbers (its useTriggerCallMeDialogOnMount).
    property bool phoneOnJoin: false
    // Joining with the camera on (pre-join switch): turn it on once
    // connected.
    property bool cameraOnJoin: false
    Connections {
        target: backend
        function onCallStateChanged() {
            if (backend.callState === "connected" && window.muteOnJoin) {
                window.muteOnJoin = false
                if (!backend.callMuted) backend.toggleMute()
            }
            if (backend.callState === "connected" && window.cameraOnJoin) {
                window.cameraOnJoin = false
                if (!backend.callCameraOn) backend.toggleCamera()
            }
            if (backend.callState === "connected" && window.roomOnJoin) {
                window.roomOnJoin = false
                needCallWindow().roomDeviceJoined = true
                needCallWindow().showRoomNotice()
                if (Qt.application.screens.length > 1) needCallWindow().roomMode = true
            }
            if (backend.callState === "connected" && window.tenantRoomOnJoin) {
                const r = window.tenantRoomOnJoin
                window.tenantRoomOnJoin = null
                console.warn("ROOM adding", r.mri, r.label, "code", r.code)
                needCallWindow().addedRoomName = r.label || ""
                backend.addRoomToMeeting(r.mri, r.label, r.code === undefined ? -1 : r.code)
            }
            if (backend.callState === "ended" || backend.callState === "") {
                window.tenantRoomOnJoin = null
                needCallWindow().roomDeviceJoined = false
                needCallWindow().roomNoticeCounted = false
            }
            if (backend.callState === "connected" && window.noAudioOnJoin) {
                window.noAudioOnJoin = false
                backend.useNoAudio()
            }
            if (backend.callState === "connected" && window.transferOnJoin) {
                window.transferOnJoin = false
                backend.removeMyOtherDevices()
            }
            if (backend.callState === "ended" || backend.callState === "") window.transferOnJoin = false
            if (backend.callState === "connected" && window.phoneOnJoin) {
                window.phoneOnJoin = false
                needCallWindow().openPhoneAudio()
            }
            if (backend.callState === "ended" || backend.callState === "") window.phoneOnJoin = false
        }
    }
    Connections {
        target: backend
        function onMeetingActionFailed(action) { needCallWindow().meetingActionFailed(action) }
        function onChatBubble(mri, name, text) {
            needCallWindow().showChatBubble(mri, name, text)
            if (Qt.application.arguments.indexOf("--join-chat-bubble") >= 0) {
                console.warn("JOIN chat bubble", name, text)
                bubbleShot.restart()
            }
        }
        function onMeetingReaction(mri, name) {
            needCallWindow().showReaction(mri, name)
            // --join-watch-reaction: capture the first reaction from someone else.
            if (Qt.application.arguments.indexOf("--join-watch-reaction") >= 0 && mri.toLowerCase() !== backend.userMri.toLowerCase())
                reactionShot.restart()
        }
    }
    // --join-ai: the bar with the AI indicator, then its menu, captured
    // whenever the meeting's AI state changes (named by state).
    property string aiLogged: ""
    Timer { id: bubbleShot; interval: 600; onTriggered: needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-bubble.png"))) }
    Timer { id: reactionShot; interval: 400; onTriggered: needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-their-reaction.png"))) }
    // Settings ▸ Calls ▸ Viewing incoming calls (Teams 26304's callViewMode,
    // its calling service's shouldEnableMinimizedViewForCalls): a 1:1 or
    // group call you accept opens in the small window (Teams' minimized
    // view, the compact call window) when you chose Small window.
    property string callPrevState: ""
    Connections {
        target: backend
        function onCallStateChanged() {
            const accepted = window.callPrevState === "ringing" && (backend.callState === "connecting" || backend.callState === "connected")
            window.callPrevState = backend.callState
            if (!accepted || backend.callMeeting) return
            let mode = "immersive"
            try { mode = ((JSON.parse(backend.settingsJson || "{}").props || {}).callViewMode) || "immersive" } catch (e) {}
            if (mode === "minimized") { needCallWindow().smallView = true; needCallWindow().showMinimized() }
        }
    }
    LazyView {
        id: callWindowHolder
        shown: ["calling", "connecting", "connected", "ended", "parked"].indexOf(backend.callState) >= 0
        deferShow: true
        sourceComponent: Component {
            CallWindow {
                id: callWindowSelf
                onOpenPlans: { window.openPlans(true); window.raise(); window.requestActivate() }
                // --call-window=<w>x<h>: the call window's size (compared with
                // Teams' at 1280x680).
                Component.onCompleted: {
                    const a = Qt.application.arguments.find(x => x.startsWith("--call-window="))
                    if (a) { const p = a.slice(14).split("x"); width = parseInt(p[0]); height = parseInt(p[1]) }
                }
                onGreenScreenSettings: window.showGreenScreenSettings()
                // The call quality survey's Had issues: Report a problem for the
                // feedback repo; and its end closes the call window.
                onQualityFeedback: (text, details) => window.openFeedback("problem", "Call quality", details, text)
                onQualitySurveyDone: if (backend.callState === "ended") backend.callState = ""
                // Teams' handoff screen closes the window once it's shown.
                onHandoffDone: if (backend.callState === "ended") backend.callState = ""
                visible: ["calling", "connecting", "connected", "ended", "parked"].indexOf(backend.callState) >= 0 || retryReason !== "" || handoff
                onRejoin: window.rejoinMeeting()
                controlsOptions: { const o = {}; (backend.callControlsJson ? JSON.parse(backend.callControlsJson).options : []).forEach(x => o[x.name] = x); return o }
                controlsPeople: backend.callControlsJson ? JSON.parse(backend.callControlsJson) : ({})
                onLoadControls: backend.loadMeetingControls()
                onSetMeetingOption: (name, value) => backend.setMeetingOption(name, JSON.stringify(value))
                onApplyMeetingOptions: changes => backend.setMeetingOptions(JSON.stringify(changes))
                peer: backend.callPeer
                testCall: backend.callTest
                copilotAllowed: { const c = backend.composeCopilotJson ? JSON.parse(backend.composeCopilotJson) : {}; return !!c.meeting }
                testReport: backend.callTestReport ? JSON.parse(backend.callTestReport) : []
                onTestCallClosed: { backend.callTest = false; backend.callState = "" }
                selfName: backend.userName
                state: backend.callState
                muted: backend.callMuted
                hasAudio: backend.callHasAudio
                onLeave: { window.breakoutLeaving = true; window.breakoutMain = null; backend.hangUp() }
                onToggleMute: backend.toggleMute()
                onTurnAudioOn: backend.turnAudioOn()
                canVideo: backend.callCanVideo
                cameraOn: backend.callCameraOn
                onToggleCamera: backend.toggleCamera()
                canShare: backend.callCanShare
                sharing: backend.callSharing
                onToggleShare: backend.toggleShare()
                onStartShare: kind => backend.startShare(kind)
                presentingState: backend.callPresentingJson ? JSON.parse(backend.callPresentingJson) : ({ mode: "ContentOnly", control: {} })
                onSetPresenterMode: mode => backend.setPresenterMode(mode)
                onSetPresenterBackground: json => backend.setPresenterBackground(json)
                onSetShareOptimize: on => backend.setShareOptimize(on)
                onScreenControl: (action, arg) => backend.screenControl(action, arg)
                onShareIncludeSoundChanged: if (backend.callSharing) backend.setShareSound(shareIncludeSound)
                held: backend.callHeld
                heldByPeer: backend.callHeldByPeer
                onToggleHold: backend.toggleHold()
                handRaised: backend.callHandRaised
                onToggleHand: backend.toggleHand()
                optionsUrl: backend.callOptionsUrl
                chatUrl: backend.callChatUrl
                onOpenApp: key => { rail.openApp(key); window.raise(); window.requestActivate() }
                canDtmf: backend.callCanDtmf
                e2ee: backend.callE2Ee
                e2eeNumbers: backend.callE2EeNumbers ? backend.callE2EeNumbers.split(" ") : []
                canPark: backend.callCanPark
                callContinues: backend.callContinues
                voicemail: backend.callVoicemail
                attendantTest: backend.callAttendantTest
                parkCode: backend.callState === "parked" ? backend.callParkCode : ""
                onParkCall: backend.parkCall()
                onDtmf: key => backend.sendDtmf(key)
                directory: backend.peopleJson ? JSON.parse(backend.peopleJson) : []
                onSearchPeople: q => backend.searchPeople(q)
                onTransfer: (oid, name) => backend.transferCall(oid)
                consultCall: backend.callConsultJson ? JSON.parse(backend.callConsultJson) : null
                onConsultByCall: (oid, name) => backend.consultCall(oid, name)
                onConsultTransfer: backend.consultTransfer()
                onConsultMerge: backend.consultMerge()
                onConsultEnd: backend.consultEnd()
                // Consult, as Teams' chat consult: hold the caller and open a chat
                // with the person in the call's Chat pane; Transfer finishes it.
                onConsult: (oid, name) => {
                    if (!backend.callHeld) backend.toggleHold()
                    backend.openChatWith(oid, name)
                    callWindowSelf.side = "chat"
                }
                onClosing: if (backend.callState !== "ended") backend.hangUp()
                meeting: backend.callMeeting
                roster: backend.callRosterJson ? JSON.parse(backend.callRosterJson) : []
                videoKeys: backend.callVideoJson ? JSON.parse(backend.callVideoJson) : ({})
                onIncomingVideoOffChanged: backend.setIncomingVideo(!incomingVideoOff)
                shareId: backend.callShareMri
                onVideoWidthsChanged: backend.setVideoWidths(JSON.stringify(videoWidths))
                onVideoFocusChanged: backend.setVideoFocus(JSON.stringify(videoFocus))
                chatMembers: backend.callChatMembersJson ? JSON.parse(backend.callChatMembersJson) : []
                speakerId: backend.callSpeakerMri
                speakingIds: JSON.parse(backend.callSpeakingJson || "[]")
                signingIds: JSON.parse(backend.callSigningJson || "[]")
                mutedRemotely: backend.callMutedRemotely
                lobby: backend.callLobbyJson ? JSON.parse(backend.callLobbyJson) : []
                onAdmitLobby: (id, name, notBot) => backend.admitFromLobby(id, name, notBot)
                onDenyLobby: (id, name) => backend.denyFromLobby(id, name)
                onAdmitAllLobby: backend.admitAllFromLobby()
                onEndMeeting: backend.endMeeting()
                onParticipantAction: (action, id, name, stateId) => backend.participantAction(action, id, name, stateId)
                onLeaveOnAllDevices: backend.leaveOnAllDevices()
                locked: backend.callMeetingLocked
                networkStrength: backend.callNetworkStrength || "Good"
                scheduled: backend.callScheduled
                adhocMeeting: backend.callAdhocMeeting
                meetNow: backend.callMeetNow
                threadId: backend.callThreadId
                // The meeting chat pane's Open in new window (Teams' popoutContent
                // for chats from the calling window).
                onPopoutChat: (id, name) => window.openChatWindow(id, name, "", "")
                groupCall: backend.callGroup
                invites: backend.callInvitesJson ? JSON.parse(backend.callInvitesJson) : []
                onInvitePerson: (mri, name) => backend.inviteToCall(mri, name)
                attendeeRestrictions: backend.callAttendeeRestrictions
                aiIndicator: backend.callAiIndicator
                aiAvailable: backend.callAiAvailable
                copilotOnly: backend.callCopilotOnly
                copilotRunning: backend.callCopilotRunning
                aiFacilitator: backend.callAiFacilitator
                aiOn: backend.callAiOn
                recordingState: backend.callRecordingState
                recordingTip: backend.callRecordingTip
                meetingInfo: backend.callMeetingInfoJson ? JSON.parse(backend.callMeetingInfoJson) : null
                onLoadMeetingInfo: backend.loadMeetingInfo()
                transcript: backend.callTranscriptJson ? JSON.parse(backend.callTranscriptJson) : []
                onLoadTranscript: backend.loadTranscript()
                captionsOn: backend.callCaptionsOn
                captions: backend.callCaptionsJson ? JSON.parse(backend.callCaptionsJson) : []
                captionsLanguage: backend.callCaptionsLanguage || backend.setting("spokenLanguage") || "en-us"
                accessibility: backend.callAccessibilityJson ? JSON.parse(backend.callAccessibilityJson) : ({})
                captionStyles: { const s = backend.setting("captionStyles"); try { return s ? JSON.parse(s) : {} } catch (e) { return {} } }
                onSetCaptions: on => backend.setCaptions(on)
                onSetCaptionsLanguage: code => backend.setCaptionsLanguage(code)
                timerData: backend.callTimerJson ? JSON.parse(backend.callTimerJson) : null
                callHealth: backend.callHealthJson ? JSON.parse(backend.callHealthJson) : ({})
                onRefreshCallHealth: backend.callHealthRefresh()
                everyonePresents: backend.callEveryonePresents
                onTimerAction: (name, arg) => backend.meetingTimer(name, arg)
                onTimerChime: backend.timerChime()
                rttOn: backend.callRttOn
                rttInitiator: backend.callRttInitiator
                privacyUrl: backend.callPrivacyUrl
                onStartRtt: backend.startRtt()
                onUpdateAccessibility: patch => backend.updateCallAccessibility(patch)
                onSaveCaptionStyles: styles => { backend.setSetting("captionStyles", JSON.stringify(styles)); captionStyles = styles }
                showMutedNotice: backend.setting("showMutedNotice") !== "false"
                speakingWhileMuted: backend.callSpeakingWhileMuted
                notificationsMuted: backend.callNotificationsMuted
                chatBubblesSuppressed: backend.callChatBubblesSuppressed
                onSetChatBubblesSuppressed: on => backend.callChatBubblesSuppressed = on
                onSetNotificationsMuted: on => backend.callNotificationsMuted = on
                onSetShowMutedNotice: on => { backend.setSetting("showMutedNotice", on ? "true" : "false"); showMutedNotice = on }
                onCopyMeetingJoinInfo: backend.copyMeetingJoinInfo()
                onRecorderCommand: (command, language, audioOnly) => backend.recorderCommand(command, language, audioOnly)
                lockNotices: backend.callLockNotices
                onMeetingAction: action => backend.meetingAction(action)
                onSetAttendeeRestrictions: bits => backend.setAttendeeRestrictions(bits)
                onDownloadAttendance: backend.downloadAttendanceList()
                onMuteAll: backend.muteAll()
                // Your own reaction plays as your avatar's emote (Teams passes your
                // reactions to the Avatars app: meeting.meetingReactionReceived).
                onSendReaction: name => { backend.sendReaction(name); if (videoEffects.avatarCamera && callWindowSelf.cameraOn) avatarHost.reaction(name) }
                inviteUrl: backend.callInviteUrl
                selfId: backend.userMri
                // Chat: the 1:1 chat with the person in the call, or the meeting chat.
                onOpenChat: {
                    if (backend.callMeeting) { backend.selectChat(backend.callThreadId, backend.callPeer); return }
                    const oid = backend.callPeerId.replace(/^8:orgid:/, "")
                    if (oid) backend.openChatWith(oid, backend.callPeer)
                }
                // Its chat pane: the open chat (made once the pane first shows).
                chatPaneMessages: conversation.messages
                chatPaneIsGroup: window.chatIsGroup(backend.currentChatId)
            }
        }
    }
    readonly property var callWindow: callWindowHolder.item
    function needCallWindow() { return callWindowHolder.get() }
    // Ring while a call is incoming.
    Connections {
        target: backend
        function onCallStateChanged() { backend.setRinger(backend.callState === "ringing") }
    }

    // "Call ended" shows briefly, then the call window closes.
    Timer {
        // The test call's results stay until Close (Teams' Post EchoBot
        // Calling Screen).
        running: backend.callState === "ended" && !backend.callTest && !(callWindow && callWindow.qualitySurvey)
        interval: 2000
        onTriggered: backend.callState = ""
    }

    // --call-test: capture the toast, answer, capture the call, hang up.
    readonly property bool callOut: Qt.application.arguments.indexOf("--call-out") >= 0 || callPersonOid !== ""
    // --call-person=<oid>: call that person (as the Calls app does: open the
    // 1:1 chat with them and call), then behave as --call-out.
    readonly property string callPersonOid: (Qt.application.arguments.find(a => a.startsWith("--call-person=")) || "").slice(14)
    readonly property bool callTest: callOut || Qt.application.arguments.indexOf("--call-test") >= 0 || Qt.application.arguments.indexOf("--hold-test") >= 0 || Qt.application.arguments.some(a => a.indexOf("--transfer-test=") === 0) || Qt.application.arguments.indexOf("--call-panes") >= 0
    property string favName: ""
    readonly property bool callPanes: Qt.application.arguments.indexOf("--call-panes") >= 0
    // --remote-hangup: stay in the call until the caller ends it.
    readonly property bool remoteHangup: Qt.application.arguments.indexOf("--remote-hangup") >= 0 || Qt.application.arguments.indexOf("--hold-test") >= 0 || Qt.application.arguments.some(a => a.indexOf("--transfer-test=") === 0) || window.inviteQuery.length > 0
    Connections {
        target: backend
        enabled: window.callTest
        function onCallStateChanged() {
            console.warn("CALL-STATE", backend.callState)
            if (backend.callState === "ringing") {
                callTestTimer.step = "ring"; callTestTimer.restart()
            } else if (backend.callState === "connected") {
                // --camera-on: turn the camera on once connected.
                if (Qt.application.arguments.indexOf("--camera-on") >= 0 && backend.callCanVideo && !backend.callCameraOn) backend.toggleCamera()
                callTestTimer.step = "talk"; callTestTimer.interval = Qt.application.arguments.indexOf("--camera-on") >= 0 ? 15000 : 8000; callTestTimer.restart()
            } else if (backend.callState === "ended" && (window.remoteHangup || window.callOut)) {
                quitTimer.start()
            }
        }
    }
    Timer {
        id: callTestTimer
        property string step
        interval: 4000
        onTriggered: {
            if (step === "ring") {
                // --accept-video: answer with video when it's offered.
                const answer = () => backend.acceptCall(Qt.application.arguments.indexOf("--accept-video") >= 0 && backend.callVideoOffered)
                // (A Teams Rooms console rings on its home screen: no toast
                // to capture, so it answers at once.)
                if (!(banners.callCardItem() || banners.contentItem).grabToImage(r => {
                    r.saveToFile(window.shotPath.replace(".png", "-toast.png"))
                    answer()
                })) answer()
            } else if (step === "talk" && window.callPanes) {
                // --call-panes: open Chat, then People, capturing each.
                needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-call.png")))
                needCallWindow().side = "chat"; needCallWindow().openChat()
                step = "chat"; interval = 5000; restart()
            } else if (step === "chat") {
                needCallWindow().contentItem.grabToImage(r => {
                    r.saveToFile(window.shotPath.replace(".png", "-chatpane.png"))
                    needCallWindow().side = "people"
                    callTestTimer.step = "people"; callTestTimer.interval = 1500; callTestTimer.restart()
                })
            } else if (step === "people") {
                needCallWindow().contentItem.grabToImage(r => {
                    r.saveToFile(window.shotPath.replace(".png", "-people.png"))
                    backend.hangUp()
                    quitTimer.start()
                })
            } else if (step === "talk") {
                console.warn("CALL video frame shown", needCallWindow().remoteVideoShown, "can video", backend.callCanVideo, "camera", backend.callCameraOn)
                needCallWindow().contentItem.grabToImage(r => {
                    r.saveToFile(window.shotPath.replace(".png", "-call.png"))
                    if (!window.remoteHangup) {
                        backend.hangUp()
                        quitTimer.start()
                    }
                })
            }
        }
    }
    Timer { id: quitTimer; interval: 3000; onTriggered: Qt.quit() }
    // A parked call's pickup code (the backend's toast says Teams'
    // "Share this code … to retrieve the call").
    Connections {
        target: backend
        function onCallParkCodeChanged() {
            if (!backend.callParkCode) return
            console.warn("PARK code", backend.callParkCode)
            if (Qt.application.arguments.indexOf("--park-test") >= 0) parkedShot.start()
        }
    }
    // --park-test: the parked view captured (`-parked.png`), then closed.
    Timer {
        id: parkedShot
        interval: 3000
        onTriggered: needCallWindow().contentItem.grabToImage(r => { r.saveToFile(window.shotPath.replace(".png", "-parked.png")); backend.hangUp() })
    }
    Connections {
        target: backend
        enabled: Qt.application.arguments.some(a => a.startsWith("--unpark="))
        function onCallStateChanged() {
            console.warn("UNPARK state", backend.callState, backend.callPeer, backend.statusText)
            if (backend.callState === "connected") unparkHang.start()
            if (backend.callState === "ended") quitTimer.start()
        }
    }
    // --unpark: 25 s in the retrieved call, capture it and hang up.
    Timer {
        id: unparkHang
        interval: 25000
        onTriggered: needCallWindow().contentItem.grabToImage(r => { r.saveToFile(window.shotPath.replace(".png", "-unparked.png")); backend.hangUp() })
    }
    // In a test call, capture the stage once someone's shared screen shows.
    Connections {
        target: window.callWindow
        enabled: window.callTest
        function onShareShownChanged() {
            console.warn("CALL share shown", needCallWindow().shareShown)
            if (needCallWindow().shareShown) shareShot.start()
        }
    }
    // --loop-test --loop-steps=<file>: a Page view (Loop, page only), run
    // through the steps in the file, to test the Page tab's insert row on
    // a scratch page of the test account's own.
    Loader {
        id: loopTest
        active: Qt.application.arguments.indexOf("--loop-test") >= 0 && backend.signedIn
        z: 100
        anchors.fill: parent
        sourceComponent: WebApp { pageOnly: true; showHeader: false; home: "https://loop.cloud.microsoft/" }
    }
    function loopJs(code) { if (harnessScript.item) harnessScript.item.runInPage(loopTest.item.view, code, r => console.warn("LOOP", JSON.stringify(r))) }
    // Steps from the file OST_LOOP_STEPS names: one JS snippet a line, or
    // "SHOT name", or "INSERT command"; one every 5 s.
    Timer {
        running: loopTest.status === Loader.Ready
        interval: 5000; repeat: true
        property var steps: null
        property int i: 0
        onTriggered: {
            if (!steps) {
                const x = new XMLHttpRequest(); x.open("GET", "file://" + Qt.application.arguments.find(a => a.startsWith("--loop-steps=")).slice(13), false); x.send()
                steps = x.responseText.split("\n").filter(l => l.trim())
            }
            if (i >= steps.length) { Qt.quit(); return }
            const st = steps[i++]
            console.warn("LOOP step", st.slice(0, 80))
            if (st.startsWith("SHOT ")) window.loopShot(st.slice(5))
            else if (st.startsWith("INSERT ")) loopTest.item.insertOnPage(st.slice(7))
            else if (st.startsWith("TYPE ")) { loopTest.item.view.forceActiveFocus(); loopTest.item.typeForTest(st.slice(5).replace("<END>", "\u0001").replace("<RET>", "\n")) }
            else window.loopJs(st)
        }
    }
    function loopShot(name) { window.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-" + name + ".png"))) }
    // Breakout rooms, as a participant (Teams desktop, measured on winpc
    // 2026-11-11). When the room you're assigned opens, Teams shows "Join
    // room" first on the bar and "We'll move you to your assigned room in
    // 10 seconds.", then moves you: it joins the room and leaves the main
    // meeting once the room answers. When the organizer closes the room
    // (the room's chat is restricted), "We'll move you back to the main
    // meeting in 10 seconds." and back; if the room's call ends first,
    // back at once after the room's jitter. "Return" goes back early when
    // the organizer allows it, and the organizer's Join on a room's menu
    // goes there too.
    property var breakoutMain: null
    property bool breakoutLeaving: false
    readonly property var breakoutRooms: backend.callBreakoutJson ? JSON.parse(backend.callBreakoutJson) : []
    readonly property var breakoutRoomState: backend.callBreakoutRoomJson ? JSON.parse(backend.callBreakoutRoomJson) : null
    // Teams' "Join room" (canJoinAssignedRoom): the assigned room, open.
    readonly property var assignedOpenRoom: assignedRoomNow && assignedRoomNow.open ? assignedRoomNow : null
    readonly property int breakoutMoveSeconds: 10
    // What breakoutMain was before the move under way, for a move that
    // fails (we stay where we were).
    property var breakoutUndo: null
    // The room last moved to (the harness joins it again once closed).
    property var lastBreakoutRoom: null
    function goToBreakoutRoom(room) {
        breakoutMove.stop()
        needCallWindow().breakoutInvite = null
        if (!room || window.breakoutMain) return
        window.lastBreakoutRoom = room
        // Where the main meeting's time stands, should it be held under a
        // room that refuses us.
        needCallWindow().heldElapsedBase = needCallWindow().seconds
        window.breakoutUndo = { main: null }
        window.breakoutMain = JSON.parse(backend.currentMeeting())
        console.warn("BREAKOUT moving to", room.name)
        // Teams carries your mic state into the room (and back).
        window.muteOnJoin = backend.callMuted
        backend.moveMeeting(room.join_url, room.name)
    }
    // Back to the main meeting held for a room: its time carries on.
    function resumeHeldMeeting() {
        needCallWindow().nextConnectedAt = Date.now() - (needCallWindow().heldElapsedBase + needCallWindow().mainHeldSeconds) * 1000
        backend.leaveRoom(true)
    }
    // Going back while the main meeting's lobby holds us (we stay in the
    // room until let in, as Teams).
    property bool breakoutReturnWaiting: false
    function goBackToMainMeeting() {
        breakoutReturn.stop()
        if (window.breakoutReturnWaiting) return
        // A room joined over the held main meeting: resume it.
        if (callWindow && callWindow.heldMeeting) { window.resumeHeldMeeting(); return }
        const main = window.breakoutMain
        if (!main) return
        window.breakoutUndo = { main: main }
        window.breakoutMain = null
        const url = window.breakoutRoomState && window.breakoutRoomState.main_join_url || main.url
        console.warn("BREAKOUT back to", main.title)
        window.muteOnJoin = backend.callMuted
        backend.moveMeeting(url, main.title)
    }
    // Teams' rule for a change of your room (breakoutRoomParticipant-
    // CallChangeHandler, watched in Teams desktop on winpc 2026-11-17):
    // the room assigned when the main meeting's call connects is where it
    // starts from, and only a change from it moves you. A late joiner whose
    // room is open already is offered it ("Join room" on the bar) but not
    // moved; a room that opens (or is assigned) while you're in the
    // meeting moves you, another open room moves you between rooms, and
    // yours closing or going away cancels a move under way.
    property var breakoutPrevAssigned: null
    readonly property var assignedRoomNow: breakoutRooms.length ? breakoutRooms[0] : null
    function breakoutChange(prev, next) {
        const same = !!prev && !!next && prev.join_url === next.join_url
        if (prev && !prev.open && next && next.open) return "room"
        if (prev && prev.open && (!next || !next.open)) return "main"
        if (!prev && next && next.open) return "room"
        if (!same && prev && prev.open && next && next.open) return "between"
        return ""
    }
    Connections {
        target: backend
        // Where Teams starts from: the room assigned when the call connects
        // (its breakout details come with the join).
        function onCallStateChanged() {
            if (backend.callState === "connected" && !window.breakoutMain && !(callWindow && callWindow.heldMeeting)) {
                window.breakoutPrevAssigned = window.assignedRoomNow
                console.warn("BREAKOUT assigned when connected:", window.assignedRoomNow ? window.assignedRoomNow.name + (window.assignedRoomNow.open ? " (open)" : "") : "none")
            }
        }
    }
    onAssignedRoomNowChanged: {
        if (window.breakoutMain || backend.callState !== "connected") return
        const change = breakoutChange(window.breakoutPrevAssigned, assignedRoomNow)
        window.breakoutPrevAssigned = assignedRoomNow
        if (change === "main") { breakoutMove.stop(); needCallWindow().breakoutInvite = null; return }
        if (change !== "room" && change !== "between") return
        const room = assignedRoomNow
        if (breakoutMove.running && breakoutMove.room && breakoutMove.room.join_url === room.join_url) return
        breakoutMove.room = room
        if (room.auto_move) {
            needCallWindow().showBreakoutAlert(qsTr("We'll move you to your assigned room in %1 seconds.").arg(breakoutMoveSeconds))
            breakoutMove.interval = breakoutMoveSeconds * 1000 + room.move_jitter_ms
            breakoutMove.restart()
        } else {
            // Teams' invite: Later or Join room (no automatic move).
            needCallWindow().breakoutInvite = room
        }
    }
    onBreakoutRoomStateChanged: {
        // Only the room we're in: a room still being joined (one that
        // refuses us says it's closed) moves nobody back.
        if (backend.callState !== "connected") return
        if (!(window.breakoutMain || (callWindow && callWindow.heldMeeting)) || !breakoutRoomState || !breakoutRoomState.closed || breakoutReturn.running) return
        needCallWindow().showBreakoutAlert(qsTr("We'll move you back to the main meeting in %1 seconds.").arg(breakoutMoveSeconds))
        breakoutReturn.interval = breakoutMoveSeconds * 1000 + breakoutRoomState.move_jitter_ms
        breakoutReturn.restart()
    }
    Binding { target: window.callWindow; property: "roomToJoin"; value: !!window.assignedOpenRoom && !window.breakoutMain }
    Binding {
        target: window.callWindow; property: "canReturnToMain"
        value: !!window.breakoutMain && !!window.breakoutRoomState && window.breakoutRoomState.allow_return && !window.breakoutRoomState.closed
    }
    Timer { id: breakoutMove; property var room: null; onTriggered: window.goToBreakoutRoom(room) }
    Timer { id: breakoutReturn; onTriggered: window.goBackToMainMeeting() }
    Connections {
        target: window.callWindow
        function onJoinBreakoutRoom() { window.goToBreakoutRoom(window.assignedOpenRoom) }
        function onReturnToMainMeeting() { window.goBackToMainMeeting() }
        // Teams holds the organizer's main meeting while they're in a room.
        function onJoinRoomAsOrganizer(room) {
            needCallWindow().heldElapsedBase = needCallWindow().seconds
            window.muteOnJoin = backend.callMuted
            backend.joinRoomHoldingMain(room.join_url, room.name)
        }
        function onLeaveRoom(resume) { breakoutReturn.stop(); if (resume) window.resumeHeldMeeting(); else backend.leaveRoom(false) }
    }
    Connections {
        target: backend
        function onCallStateChanged() {
            // The room ended under the held main meeting: back to it.
            if (backend.callState === "ended" && callWindow && callWindow.heldMeeting) { window.resumeHeldMeeting(); return }
            if (!window.breakoutMain) return
            if (backend.callState === "ended" && !window.breakoutLeaving) {
                // The room ended (closed rooms end for everyone): back
                // after the room's jitter.
                breakoutReturn.interval = Math.max(1, window.breakoutRoomState ? window.breakoutRoomState.move_jitter_ms : 0)
                breakoutReturn.restart()
            } else if (backend.callState === "") {
                window.breakoutLeaving = false
            }
        }
        function onBreakoutActionDone(action, error) { needCallWindow().breakoutDone(action, error) }
        // A room (or the main meeting) couldn't be joined: we're still in
        // the meeting we came from (an organizer's held main meeting comes
        // back), and the window says why.
        // A room refused us (Teams' NotAllowedToJoinBreakoutRoom): the
        // room's window turns into Teams' retry screen (Dismiss only); the
        // meeting we came from stays on hold in its own window, Resume
        // takes us back (Teams doesn't by itself).
        function onRoomJoinRefused() {
            console.warn("BREAKOUT room refused us; retry screen, main meeting on hold")
            // The refusing room said it is closed: nothing moves us back.
            breakoutReturn.stop()
            window.breakoutMain = window.breakoutUndo ? window.breakoutUndo.main : null
            window.breakoutUndo = null
            needCallWindow().retryReason = "notAllowedToJoinBreakoutRoom"
        }
        function onBreakoutReturnWaiting() {
            console.warn("BREAKOUT back to the main meeting: in its lobby; staying in the room until let in")
            window.breakoutReturnWaiting = true
            window.breakoutMain = window.breakoutUndo ? window.breakoutUndo.main : window.breakoutMain
        }
        function onBreakoutReturned() {
            console.warn("BREAKOUT let in: back in the main meeting")
            window.breakoutReturnWaiting = false
            window.breakoutMain = null
            window.breakoutUndo = null
            breakoutReturn.stop()
        }
        function onMeetingMoveFailed(title, text) {
            window.breakoutReturnWaiting = false
            console.warn("BREAKOUT move failed:", title, text)
            breakoutReturn.stop()
            // A participant's failed move shows nothing (Teams).
            if (text || title) needCallWindow().showBreakoutAlert(text || title)
            if (callWindow && callWindow.heldMeeting) { window.resumeHeldMeeting(); return }
            window.breakoutMain = window.breakoutUndo ? window.breakoutUndo.main : null
            window.breakoutUndo = null
        }
    }
    Connections {
        target: backend
        enabled: Qt.application.arguments.indexOf("--breakout-test") >= 0
        function onBreakoutActionDone(action, error) { console.warn("BREAKOUTTEST action", action, error || "ok") }
    }
    // --share-test: once connected, share a screen (the desktop's picker
    // asks what), keep it up for 30 s, then stop.
    readonly property bool shareTest: Qt.application.arguments.indexOf("--share-test") >= 0
    Connections {
        target: backend
        enabled: window.shareTest
        function onCallStateChanged() { if (backend.callState === "connected") shareStart.start() }
        function onCallSharingChanged() {
            console.warn("CALL sharing", backend.callSharing)
            if (backend.callSharing) shareStop.start()
        }
        function onCallCanShareChanged() { console.warn("CALL can share", backend.callCanShare) }
    }
    Timer { id: shareStart; interval: 5000; onTriggered: { console.warn("SHARE start, can share", backend.callCanShare); backend.toggleShare() } }
    Timer {
        id: shareStop; interval: 30000
        onTriggered: {
            needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-sharing.png")))
            console.warn("SHARE stop"); backend.toggleShare()
        }
    }
    Timer { id: shareShot; interval: 3000; onTriggered: needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-share.png"))) }
    property bool outStarted: false
    // --rc-commands=<file> (live checks of calls and remote control, run
    // with QML_XHR_ALLOW_FILE_READ=1): every second, run each new line
    // "<n> <command> [arg]" of the file, n counting up: call <oid> | accept |
    // acceptwaiting [video] | declinewaiting |
    // hangup | hold | share screen|window | stopshare | request | release |
    // acceptcontrol | deny | give <source> | takeback | shot <name>. Logs
    // "RC" lines, and the call's give / take control state as it changes.
    readonly property string rcCommands: (Qt.application.arguments.find(a => a.startsWith("--rc-commands=")) || "").slice(14)
    property int rcDone: 0
    property string rcLastState: ""
    function rcRun(cmd, arg) {
        if (cmd === "call") { rail.current = "chat"; window.callAfterOpen = true; backend.openChatWith(arg, "") }
        else if (cmd === "accept") backend.acceptCall(false)
        else if (cmd === "acceptwaiting") window.acceptWaitingCall(arg === "video")
        else if (cmd === "declinewaiting") backend.declineWaitingCall()
        else if (cmd === "hangup") backend.hangUp()
        else if (cmd === "hold") backend.toggleHold()
        else if (cmd === "share") { callWindow.runControl("ShareButton"); callWindow.shareTrayForTest().share(arg || "screen") }
        else if (cmd === "stopshare") { if (backend.callSharing) backend.toggleShare() }
        else if (cmd === "request") callWindow.screenControl("request", "")
        else if (cmd === "release") callWindow.screenControl("release", "")
        else if (cmd === "acceptcontrol") callWindow.screenControl("accept", callWindow.controlAlert && callWindow.controlAlert.mri || "")
        else if (cmd === "deny") callWindow.screenControl("deny", callWindow.controlAlert && callWindow.controlAlert.mri || "")
        else if (cmd === "give") callWindow.screenControl("give", arg)
        else if (cmd === "takeback") callWindow.screenControl("takeBack", "")
        else if (cmd === "shot") callWindow.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-" + arg + ".png")))
        else console.warn("RC unknown", cmd)
    }
    Timer {
        running: window.rcCommands !== ""
        interval: 1000; repeat: true
        onTriggered: {
            const state = backend.callState + " peer=" + backend.callPeer + " sharing=" + backend.callSharing + " held=" + backend.callHeld + " waiting=" + backend.callWaitingJson + " presenting=" + backend.callPresentingJson
            if (state !== window.rcLastState) { window.rcLastState = state; console.warn("RC state", state) }
            const x = new XMLHttpRequest()
            x.open("GET", "file://" + window.rcCommands, false)
            try { x.send() } catch (e) { return }
            for (const line of String(x.responseText).split("\n")) {
                const f = line.trim().split(/\s+/)
                const n = parseInt(f[0])
                if (!(n > window.rcDone)) continue
                window.rcDone = n
                console.warn("RC run", n, f[1], f.slice(2).join(" "))
                window.rcRun(f[1], f.slice(2).join(" "))
            }
        }
    }
    // --cancel-ring: with --call-out, hang up while the callee is still ringing.
    readonly property bool cancelRing: Qt.application.arguments.indexOf("--cancel-ring") >= 0

    // --edit-test: send two messages, edit the first and delete the second,
    // capture when both show.
    readonly property bool editTest: Qt.application.arguments.indexOf("--edit-test") >= 0
    property int editStep: 0

    // --new-chat-test: search "Randy", capture the picker, open the chat.
    readonly property bool newChatTest: Qt.application.arguments.indexOf("--new-chat-test") >= 0
    property int newChatStep: 0

    property string nmcWas: ""
    readonly property bool joinRaise: Qt.application.arguments.indexOf("--join-raise") >= 0
    property bool speechShot: false
    property bool deniedOne: false
    property var admitted: null
    property int retryShotAt: 0
    property bool rejoined: false
    property int admittedAt: 0
    property int shareTrayShared: 0
    // --join-content-camera (TASK-0214).
    property int ccamDetected: 0
    property int ccamShared: 0
    // --join-present / --join-take-control (TASK-0210).
    property int presentStarted: 0
    /// --join-preview-attendee: steps spent waiting for the event's facts.
    property int previewWait: 0
    property int presentAccepted: 0
    property int presentGiven: 0
    property int controlAsked: 0
    property int controlGot: 0
    // --join-lobby-camera[=<ms>] (with --join-lobby-wait, TASK-0349): turn
    // the camera on the moment the lobby lets us in, or <ms> later (the
    // call is moved to the meeting's leg within a second or two of the
    // admission), then log the camera and the status line each second for
    // ten seconds (JOIN lobby-camera lines).
    property bool lobbyHeld: false
    property int lobbyCameraLogs: 0
    readonly property string lobbyCameraArg: Qt.application.arguments.find(a => a === "--join-lobby-camera" || a.startsWith("--join-lobby-camera=")) || ""
    Connections {
        target: window.lobbyCameraArg ? backend : null
        function onCallStateChanged() {
            if (backend.callState === "lobby") window.lobbyHeld = true
            else if (backend.callState === "connected" && window.lobbyHeld && window.lobbyCameraLogs === 0) {
                window.lobbyCameraLogs = 1
                lobbyCameraDelay.interval = Math.max(1, parseInt(window.lobbyCameraArg.split("=")[1] || "1"))
                console.warn("JOIN lobby-camera admitted; camera on in", lobbyCameraDelay.interval, "ms")
                lobbyCameraDelay.start()
            }
        }
    }
    Timer {
        id: lobbyCameraDelay
        onTriggered: { console.warn("JOIN lobby-camera toggling"); backend.toggleCamera() }
    }
    Timer {
        running: window.lobbyCameraLogs > 0 && window.lobbyCameraLogs <= 10
        interval: 1000; repeat: true
        onTriggered: {
            console.warn("JOIN lobby-camera", window.lobbyCameraLogs, "camera", backend.callCameraOn, "status", JSON.stringify(backend.statusText))
            window.lobbyCameraLogs++
        }
    }
    property var controlKeys: []
    property int controlTypedAt: 0
    property var muteTest: ({ phase: 0, at: 0 })
    readonly property int controlWait: parseInt((Qt.application.arguments.find(a => a.startsWith("--join-control-wait=")) || "--join-control-wait=0").slice(20)) || 0
    readonly property int joinStay: Math.round(parseInt((Qt.application.arguments.find(a => a.startsWith("--join-stay=")) || "--join-stay=0").slice(12)) / 2)
    // --join-url=<link>: the test meeting's link when it isn't in the
    // calendar's loaded week.
    readonly property string joinUrl: (Qt.application.arguments.find(a => a.startsWith("--join-url=")) || "").slice(11)
    // --join-subject=<title start> ("~" for spaces): the calendar's meeting
    // to join instead of "OST calendar test".
    readonly property string joinSubject: (Qt.application.arguments.find(a => a.startsWith("--join-subject=")) || "").slice(15).replace(/~/g, " ") || "OST calendar test"

    // --podcast-cleanup: your audio recaps of "OST TEST …" meetings deleted
    // (PODCASTCLEANUP line), then quit.
    Connections {
        enabled: Qt.application.arguments.indexOf("--podcast-cleanup") >= 0
        target: backend
        function onSignedInChanged() { if (backend.signedIn) backend.eventsRequest("podcastCleanup", "podcastcleanup", "{}") }
        function onEventsReply(id, json) { if (id === "podcastcleanup") { console.warn("PODCASTCLEANUP", json); Qt.quit() } }
    }
    // --web-window=<https url>: that page in a window of its own, in the
    // web profile every embedded page shares (signed in as the account's
    // apps are), for setting up test services by hand or over
    // QTWEBENGINE_REMOTE_DEBUGGING; WEBWINDOW lines with its address and
    // title as they change.
    Loader {
        readonly property string url: (Qt.application.arguments.find(a => a.startsWith("--web-window=")) || "").slice(13)
        active: url.indexOf("https://") === 0 && backend.signedIn
        sourceComponent: Window {
            width: 1200; height: 900; visible: true
            title: webWindowView.title
            WebEngineView {
                id: webWindowView
                anchors.fill: parent
                Component.onCompleted: { profile = webAppsProfile.shared(); url = Qt.application.arguments.find(a => a.startsWith("--web-window=")).slice(13) }
                onUrlChanged: console.warn("WEBWINDOW url", String(url).split("?")[0])
                onTitleChanged: console.warn("WEBWINDOW title", title)
                onNewWindowRequested: req => { url = req.requestedUrl }
            }
        }
    }

    // --personal-rsvp-test=<subject> --personal-rsvp-steps=<a,b,...> <shot.png>
    // (TASK-0397, a personal account's invitation, live): the meeting's
    // event page (this week), then each step in turn: Accept, Tentative or
    // Decline as the page's RSVP menu sends it ("card:Accept" … from the
    // event's card), or "remove" (Remove from calendar, a cancelled
    // meeting's); after each the calendar is read
    // again and the event's answer (or that it is gone) logged and
    // pictured. Logs PRSVP lines.
    Timer {
        readonly property var args: Qt.application.arguments
        readonly property string subject: (args.find(a => a.startsWith("--personal-rsvp-test=")) || "").slice(21)
        readonly property var steps: (args.find(a => a.startsWith("--personal-rsvp-steps=")) || "--personal-rsvp-steps=").slice(22).split(",").filter(x => x)
        running: subject.length > 0 && backend.signedIn
        interval: 2000; repeat: true
        property int tick: 0
        property int done: 0
        onTriggered: {
            const shot = tag => window.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-" + tag + ".png")))
            const log = (...a) => console.warn("PRSVP", ...a.map(x => typeof x === "string" ? x : JSON.stringify(x)))
            const page = () => needCalendar().personalPageForTest()
            const reload = () => backend.loadCalendar(needCalendar().iso(needCalendar().start), needCalendar().iso(new Date(needCalendar().start.getTime() + 7 * 86400000)))
            const ev = () => needCalendar().eventBySubject(subject) || needCalendar().events.find(e => (e.subject || "").endsWith(subject))
            tick++
            if (tick === 2) { rail.current = "calendar"; needCalendar().view = "week"; needCalendar().start = needCalendar().startFor(new Date()); reload(); return }
            if (tick < 4) return
            // Each step: open the page (t 0), log it (t 2), answer (t 3),
            // log the page (t 6), read the calendar (t 7), log the event (t 9).
            const t = (tick - 4) % 10
            if (done >= steps.length) { if (t === 0) Qt.quit(); return }
            const step = steps[done], e = ev()
            // ("card:<answer>": the same from the event's card.)
            const card = step.startsWith("card:"), answer = card ? step.slice(5) : step, peek = needCalendar().personalPeekForTest()
            const view = () => card ? peek.stateForTest() : (page() ? page().stateForTest() : "closed")
            if (t === 0) { log("event", step, e ? { subject: e.subject, response: e.response, cancelled: e.is_cancelled, organizer: e.is_organizer } : null); if (!e) done = steps.length; else if (card) peek.show(e, null); else needCalendar().openPage(e) }
            else if (t === 2) { log(card ? "card before" : "page before", step, view()); shot((done + 1) + "-" + step.replace(":", "-") + "-before") }
            else if (t === 3) { if (card && answer === "remove") peek.removeForTest(); else if (card) peek.pickForTest(["Accept", "Tentative", "Decline"].indexOf(answer)); else if (!page()) return; else if (answer === "remove") page().removeFromCalendar(); else page().respond(answer) }
            else if (t === 6) { log(card ? "card after" : "page after", step, view()); shot((done + 1) + "-" + step.replace(":", "-") + "-after") }
            else if (t === 7) { if (card) peek.close(); else if (page()) page().back(); reload() }
            else if (t === 9) { const x = ev(); log("calendar after", step, x ? { subject: x.subject, response: x.response, cancelled: x.is_cancelled } : "gone"); shot((done + 1) + "-" + step.replace(":", "-") + "-calendar"); done++ }
        }
    }

    // --personal-reshare-test=<chat name> --personal-reshare=<path> (TASK-0394,
    // a personal account): the file (whose name is already in your chat
    // files) attached in the compose box: Teams free's "Uploading a copy
    // because a file with the same name is shared in a Teams chat." banner
    // with the copy's name on the chip, the older file's hover card, then
    // Reshare older file instead (the older file's name on the chip and
    // its "reshare:" line); --reshare-send sends it, else the chip is
    // removed. Logs RESHARE lines.
    Timer {
        readonly property var args: Qt.application.arguments
        readonly property string who: (args.find(a => a.startsWith("--personal-reshare-test=")) || "").slice(24)
        readonly property string path: (args.find(a => a.startsWith("--personal-reshare=")) || "").slice(19)
        running: who.length > 0 && path.length > 0 && backend.signedIn && chatList.chats.some(c => c.name === who)
        interval: 2500; repeat: true
        property int step: 0
        property int waited: 0
        onTriggered: {
            const v = conversation
            const c = v.composeForTest()
            const cap = tag => (window.contentItem.parent || window.contentItem).grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-" + tag + ".png")))
            const log = (...a) => console.warn("RESHARE", ...a.map(x => typeof x === "string" ? x : JSON.stringify(x)))
            switch (step) {
            case 0: { const ch = chatList.chats.find(x => x.name === who); backend.selectChat(ch.id, ch.name); break }
            case 2: v.attachForTest([path]); break
            case 3: { const st = v.fileConflictForTest(); if (!st.path && waited++ < 12) return; waited = 0; log("conflict", st); log("banner", c.conflictBannerForTest()); log("chips", v.fileLabels); cap("banner"); break }
            case 4: c.showOlderCardForTest(true); break
            case 5: log("card", c.conflictBannerForTest().card); cap("older-card"); break
            case 6: c.showOlderCardForTest(false); v.reshareForTest(); break
            case 7: log("reshared", v.fileConflictForTest()); log("banner after", c.conflictBannerForTest().shown); log("chips", v.fileLabels); cap("reshared"); break
            case 8: if (args.indexOf("--reshare-send") < 0) { v.clearFiles(); step = 12; return } v.sendForTest(); break
            case 9: if (backend.busy && waited++ < 30) return; waited = 0; log("sent; status", backend.statusText); break
            case 11: log("last files", (v.messages[v.messages.length - 1] || {}).files); cap("sent"); break
            case 13: Qt.quit(); return
            }
            step++
        }
    }

    // --loop-access-test=<Loop file link> with --shots=<dir>: See who has
    // access's popover for that Loop page or component (LOOPACCESS lines,
    // loop-access.png); --theme= for the dark or high-contrast picture.
    Loader {
        active: Qt.application.arguments.some(a => a.startsWith("--loop-access-test=")) && backend.signedIn
        sourceComponent: Item {
            LoopAccessPopover { id: testAccess }
            // Where a page's header button would be (top right).
            Item { id: testAccessAnchor; parent: window.contentItem; x: window.contentItem.width - 60; y: 120; width: 32; height: 32 }
            Timer {
                running: true; interval: 3000; repeat: true
                property int step: 0
                onTriggered: {
                    const arg = k => (Qt.application.arguments.find(a => a.startsWith(k + "=")) || "").slice(k.length + 1)
                    const dir = (arg("--shots") || "/tmp/act") + "/"
                    const st = step++
                    if (st === 1) testAccess.openFor(testAccessAnchor, decodeURIComponent(arg("--loop-access-test")))
                    else if (st === 4) { console.warn("LOOPACCESS", JSON.stringify(testAccess.access)); window.contentItem.grabToImage(r => r.saveToFile(dir + "loop-access.png")) }
                    else if (st === 6) Qt.quit()
                }
            }
        }
    }

    // --about-test: About OST after a real update check, then with an
    // update shown (set locally): ABOUT lines and pictures.
    // --link-preview-test[=<text>]: in "OST group test", type a link into
    // compose as keys (Teams' AutoLink on Space), log the preview (LINKPREVIEW)
    // and the card's place, capture it; with --link-preview-send, send it and
    // log the sent message's preview, then remove it from the sent message
    // with --link-preview-remove. Pictures in /tmp/act.
    KeyTyper { id: linkTyper }
    // --reorder-test=<section name> --reorder-drag=<from>:<to> with
    // --shots=<dir>: a drag with the mouse, as a hand does it (a press on
    // row <from> of that section, moves, a release over row <to>, sent to
    // the window as mouse events, so the row's own drag handler runs);
    // REORDER lines with the order shown, then the one the server keeps.
    // Then it drags the row back the same way, unless --reorder-leave
    // (to look at Teams; the same run with <to>:<from> moves it back).
    KeyTyper { id: reorderTyper; x: 0; y: 0; width: 1; height: 1 }
    // --sections-setup=<section>:<item>|<item>… [--sections-fav=<item>|…]
    // (~ for spaces; items are chat names or "Channel (Team)"): a section
    // of yours made with those items (Teams' New section, then Move to
    // section), and the --sections-fav items moved into Favorites;
    // --sections-teardown=<section> [--sections-unfav=<item>|…] deletes
    // that section (its items go back) and takes those out of Favorites.
    // SECTIONS lines with every section's items after.
    Timer {
        running: Qt.application.arguments.some(a => /^--sections-(setup|teardown)=/.test(a)) && backend.signedIn && chatList.folders.length > 0 && chatList.folders[0].id !== "" && chatList.chats.length > 0
        interval: 3000; repeat: true
        property int step: 0
        property var queue: []
        onTriggered: {
            const st = step++
            const arg = k => { const a = Qt.application.arguments.find(a => a.startsWith(k + "=")); return a ? a.slice(k.length + 1).replace(/~/g, " ") : "" }
            const log = (...a) => console.warn("SECTIONS", ...a.map(x => typeof x === "string" ? x : JSON.stringify(x)))
            const idOf = n => {
                const c = chatList.chats.find(c => c.name === n)
                if (c) return c.id
                for (const t of chatList.teams) for (const ch of (t.channels || [])) if (ch.name + " (" + t.name + ")" === n) return ch.id
                return ""
            }
            const nameOf = id => { const c = chatList.chats.find(c => c.id === id); if (c) return c.name; for (const t of chatList.teams) { const ch = (t.channels || []).find(ch => ch.id === id); if (ch) return ch.name + " (" + t.name + ")" } return id }
            const dump = () => log("now", chatList.folders.filter(f => f.kind === "Favorites" || chatList.isUsers(f)).map(f => ({ title: f.title, kind: f.kind, sort: f.sort, items: f.items.map(nameOf) })))
            const fav = chatList.folders.find(f => f.kind === "Favorites")
            const setup = arg("--sections-setup"), teardown = arg("--sections-teardown")
            if (st === 0) {
                rail.current = "chat"; dump()
                if (setup) {
                    const [name, list] = setup.split(":")
                    const ids = list.split("|").map(idOf)
                    log("items", list.split("|"), ids)
                    if (ids.some(i => !i)) { log("not found"); Qt.quit(); return }
                    backend.folderAction("create", JSON.stringify({ name: name, item: ids[0] }))
                    queue = ids.slice(1).map(i => ({ item: i, section: name }))
                    for (const n of arg("--sections-fav").split("|").filter(n => n)) queue.push({ item: idOf(n), fav: true })
                } else {
                    const f = chatList.folders.find(f => f.title === teardown && chatList.isUsers(f))
                    if (f) backend.folderAction("delete", JSON.stringify({ id: f.id }))
                    else log("no section", teardown)
                    for (const n of arg("--sections-unfav").split("|").filter(n => n)) queue.push({ item: idOf(n), unfav: true })
                }
            } else if (st >= 2 && queue.length) {
                const q = queue.shift()
                if (q.unfav) backend.folderAction("remove", JSON.stringify({ item: q.item, from: fav.id }))
                else {
                    const to = q.fav ? fav : chatList.folders.find(f => f.title === q.section && chatList.isUsers(f))
                    if (!to) { log("section not there yet"); queue.unshift(q); return }
                    backend.folderAction("move", JSON.stringify({ item: q.item, to: to.id }))
                }
                log("moved", nameOf(q.item), q.fav ? "Favorites" : q.unfav ? "out of Favorites" : q.section)
            } else if (st >= 2 && !queue.length) { step = 100 }
            else if (st === 102) dump()
            else if (st === 103) Qt.quit()
        }
    }
    // --everyone-test[=<chat>]: in a big group chat ("OST large chat test",
    // 54 people), type "@Everyone" as keys, log the picker, pick it with
    // Return and log and capture Teams' "# people will be notified" banner,
    // then clear compose. Pictures in /tmp/act.
    KeyTyper { id: everyoneTyper }
    // --rooms-test: Teams' tenant rooms in Room audio (TASK-0161). Opens a
    // pre-join screen (Meet now, not joined, `--rooms-join=<channel id>`
    // to join one in that channel), picks Room audio and logs ROOMS lines
    // (Other Suggestions, Nearby and the Bluetooth hint) with the picker
    // open (/tmp/act/rooms-picker.png), searches "--rooms-query=<text>"
    // (default "OST") (/tmp/act/rooms-search.png), picks the first result
    // (/tmp/act/rooms-picked.png); with --rooms-join it joins, logs the
    // room being added (ROOM lines), stays --rooms-stay=<s> (default 40)
    // and leaves (--rooms-end: ends the meeting for everyone). --rooms-nearby
    // picks the Nearby room instead. --rooms-meeting=<minutes> (TASK-0226)
    // joins a scheduled meeting of yours instead of a Meet now: the
    // calendar event "OST TEST 226 room <hh:mm>" from now for that long,
    // with nobody invited; after leaving it waits --rooms-after=<s>
    // (default 30) and deletes the event.
    Timer {
        id: roomsTest
        readonly property bool on: Qt.application.arguments.indexOf("--rooms-test") >= 0
        readonly property string joinChannel: (Qt.application.arguments.find(a => a.startsWith("--rooms-join=")) || "").slice(13)
        readonly property string query: (Qt.application.arguments.find(a => a.startsWith("--rooms-query=")) || "--rooms-query=OST").slice(14)
        readonly property int stay: parseInt((Qt.application.arguments.find(a => a.startsWith("--rooms-stay=")) || "=40").split("=")[1])
        running: on && backend.signedIn
        interval: 2500; repeat: true
        property int step: 0
        property int joinedAt: -1
        readonly property int meetingMin: parseInt((Qt.application.arguments.find(a => a.startsWith("--rooms-meeting=")) || "=0").split("=")[1])
        readonly property int after: parseInt((Qt.application.arguments.find(a => a.startsWith("--rooms-after=")) || "=30").split("=")[1])
        property string subject: ""
        property var ev: null
        property int leftAt: -1
        function shot(n) { needPreJoin().contentItem.grabToImage(r => r.saveToFile("/tmp/act/rooms-" + n + ".png")) }
        onTriggered: {
            if (meetingMin > 0 && !ev) {
                const evs = backend.calendarJson ? JSON.parse(backend.calendarJson) : []
                if (!subject) {
                    subject = "OST TEST 226 room " + Qt.formatTime(new Date(), "hh:mm")
                    const s = new Date(); const e = new Date(s.getTime() + meetingMin * 60000)
                    backend.createEvent(subject, s.toISOString(), e.toISOString(), "", true)
                    console.warn("ROOM meeting", subject, "until", e.toISOString())
                    return
                }
                ev = evs.find(x => x.subject === subject && x.join_url) || null
                if (!ev) { if (step++ > 20) { console.warn("ROOM no meeting"); Qt.quit() } return }
                needPreJoin().openFor(ev.join_url, subject, ev.start_utc, ev.end_utc)
                step = 1
                return
            }
            const st = step++
            const log = () => console.warn("ROOMS", st, "suggested", JSON.stringify(needPreJoin().suggestedRooms), "nearby", JSON.stringify(needPreJoin().nearby), "query", JSON.stringify(needPreJoin().roomQuery), "searched", JSON.stringify(needPreJoin().searchedRooms), "room", JSON.stringify(needPreJoin().room), "canJoin", needPreJoin().canJoin)
            if (st === 0) needPreJoin().openMeetNow(joinChannel, "OST rooms test")
            else if (st === 1) needPreJoin().audio = "room"
            else if (st === 4) { log(); needPreJoin().roomPickerForTest() }
            else if (st === 5) shot("picker")
            else if (st === 6) needPreJoin().searchRooms(query)
            else if (st === 8) { log(); needPreJoin().roomPickerForTest() }
            else if (st === 9) shot("search")
            // --rooms-nearby: pick the room heard over Bluetooth (its
            // proximity code goes with the invitation).
            else if (st === 10) {
                const near = Qt.application.arguments.indexOf("--rooms-nearby") >= 0 ? (needPreJoin().nearby.rooms || [])[0] : null
                const r = near || needPreJoin().searchedRooms[0] || needPreJoin().suggestedRooms[0]
                if (r) needPreJoin().pickTenantRoom(r, !!near)
                log()
            }
            else if (st === 11) shot("picked")
            else if (st === 12 && !joinChannel && !ev) Qt.quit()
            else if (st === 12) { needPreJoin().close(); needPreJoin().join(false, false, false); interval = 4000 }
            else if (st > 12) {
                console.warn("ROOM call", backend.callState, "muted", backend.callMuted)
                if (backend.callState === "connected" && joinedAt < 0) joinedAt = st
                // --rooms-end: End meeting (for everyone, the room too).
                if (joinedAt >= 0 && (st - joinedAt) * 4 >= stay && backend.callState === "connected") {
                    const end = Qt.application.arguments.indexOf("--rooms-end") >= 0
                    console.warn("ROOM leaving", end ? "(end meeting)" : "")
                    if (end) backend.endMeeting(); else backend.hangUp()
                }
                if (joinedAt >= 0 && backend.callState !== "connected" && leftAt < 0) {
                    console.warn("ROOM left", backend.callState)
                    if (!ev) Qt.quit()
                    leftAt = st
                }
                if (ev && leftAt >= 0 && (st - leftAt) * 4 >= after) {
                    console.warn("ROOM deleting the meeting", subject)
                    backend.deleteEvent(ev.id)
                    ev = null; joinedAt = -1; leftAt = -1; step = 1000
                }
                if (st >= 1002) Qt.quit()
                if (st > 200 && st < 1000) Qt.quit()
            }
        }
    }
    Connections {
        target: backend
        enabled: roomsTest.on
        function onRoomAddResult(ok, text) { console.warn("ROOM added", ok, text) }
    }
    // --headset-test: Teams' headset call controls (TASK-0156). Opens
    // Settings ▸ Devices (picture /tmp/act/headset-devices.png), then keeps
    // logging HEADSET lines (the headset service's status, the call's
    // state and mute, the pre-join mic) every 2 s, so a script can press
    // the emulated headset's buttons and watch; it never answers, mutes or
    // hangs up by itself. `--headset-test=prejoin` opens a pre-join screen
    // (Meet now, not joined) for its mic. Quits 10 s after a call ends, or
    // after `--headset-stay=<s>` (default 600).
    Timer {
        id: headsetTest
        readonly property string mode: (Qt.application.arguments.find(a => a.startsWith("--headset-test")) || "").replace("--headset-test", "").replace("=", "")
        readonly property bool on: Qt.application.arguments.some(a => a.startsWith("--headset-test"))
        readonly property int stay: parseInt((Qt.application.arguments.find(a => a.startsWith("--headset-stay=")) || "=600").split("=")[1])
        running: on && backend.signedIn
        interval: 2000; repeat: true
        property int step: 0
        property int ended: -1
        property bool hadCall: false
        onTriggered: {
            const st = step++
            if (st === 0) { rail.current = "settings"; needSettings().pageForTest("devices") }
            else if (st === 2) window.contentItem.grabToImage(r => r.saveToFile("/tmp/act/headset-devices.png"))
            else if (st === 3 && mode === "prejoin") needPreJoin().openMeetNow("", "OST headset test")
            if (st === 0) console.warn("HEADSET me", backend.userMri)
            // --headset-transfer-at=<step>: Teams' transfer prompt, if it's
            // up then, captured and answered "Transfer controls";
            // --headset-take-at=<step>: Devices' "Transfer controls to this
            // app". Pictures go to <--headset-shots prefix>-….png.
            const shots = (Qt.application.arguments.find(a => a.startsWith("--headset-shots=")) || "=/tmp/act/headset").split("=")[1]
            const at = name => parseInt((Qt.application.arguments.find(a => a.startsWith(name + "=")) || "=-1").split("=")[1])
            if (st === at("--headset-transfer-at")) {
                console.warn("HEADSET-PROMPT", hidTransferDialog.visible ? "shown" : "not shown", JSON.stringify(hidTransferDialog.title), JSON.stringify(hidTransferDialog.body), JSON.stringify(hidTransferDialog.confirmText))
                if (hidTransferDialog.visible) window.contentItem.grabToImage(r => {
                    r.saveToFile(shots + "-prompt.png")
                    hidTransferDialog.close(); hidTransferDialog.confirmed()
                    console.warn("HEADSET-PROMPT answered Transfer controls")
                })
            }
            if (st === at("--headset-take-at")) {
                window.contentItem.grabToImage(r => {
                    r.saveToFile(shots + "-before-take.png")
                    console.warn("HEADSET-TAKE", needSettings().transferControlsForTest() ? "transferred" : "button disabled")
                })
            }
            if (st > 0 && st % 5 === 0) console.warn("HEADSET-BUTTON usable", needSettings().transferButtonUsableForTest())
            // --headset-mute-steps=<n>,<n>…: OST's own mute toggled at
            // those steps of a connected call (the headset follows it).
            const muteSteps = (Qt.application.arguments.find(a => a.startsWith("--headset-mute-steps=")) || "=").split("=")[1].split(",").filter(s => s !== "").map(Number)
            if (muteSteps.indexOf(st) >= 0 && backend.callState === "connected") { backend.toggleMute(); console.warn("HEADSET-APP-MUTE toggled") }
            if (st === at("--headset-transfer-at") + 3 || st === at("--headset-take-at") + 3) window.contentItem.grabToImage(r => r.saveToFile(shots + "-after-" + st + ".png"))
            console.warn("HEADSET", st, backend.headsetStatus(), "call", JSON.stringify(backend.callState), "muted", backend.callMuted, "held", backend.callHeld, "prejoin", (!!preJoin && preJoin.visible), "prejoinMic", needPreJoin().micOn)
            if (backend.callState !== "" && backend.callState !== "ended") hadCall = true
            if (hadCall && ended < 0 && (backend.callState === "ended" || backend.callState === "")) ended = st
            if ((ended >= 0 && st > ended + 5) || st * 2 > stay) { console.warn("HEADSET done"); Qt.quit() }
        }
    }
    Connections {
        target: backend
        enabled: headsetTest.on
        function onCallStateChanged() { console.warn("HEADSET-CALL", backend.callState, "muted", backend.callMuted) }
        function onCallMutedChanged() { console.warn("HEADSET-MUTE", backend.callMuted) }
        function onHeadsetTeamsButton(what) { console.warn("HEADSET-TEAMS-BUTTON", what, "rail", rail.current) }
    }

    // --notif-banner-live-test: the first real chat banner is answered from the
    // banner: BANNER-LIVE logs it, 4 s later it reacts with a heart and
    // sends a quick reply naming --notif-banner-live-test=<text>.
    Connections {
        target: backend
        enabled: Qt.application.arguments.some(a => a.startsWith("--notif-banner-live-test"))
        property bool done: false
        function onBannerRequested(json) {
            const t = JSON.parse(json)
            console.warn("BANNER-LIVE", json)
            if (done || t.kind !== "standard" || !t.quickReply) return
            done = true
            liveBannerTimer.chat = t.chatId
            liveBannerTimer.message = t.messageId
            liveBannerTimer.banner = t.id
            liveBannerTimer.start()
        }
    }
    Timer {
        id: liveBannerTimer
        property string chat
        property string message
        property string banner
        interval: 4000
        onTriggered: {
            const text = (Qt.application.arguments.find(a => a.startsWith("--notif-banner-live-test=")) || "").slice(25) || "OST quick reply"
            backend.bannerReact(chat, message, "heart")
            backend.bannerReply(chat, text)
            banners.dismiss(banner)
            console.warn("BANNER-LIVE answered", chat, message)
        }
    }

    // --content-camera-test[=whiteboard|document|video] (TASK-0214):
    // Teams' Content from camera setup dialog over the main window, no
    // call: its info (Don't show again left alone), Got it, the preview
    // while it looks for the board ("Looking for a whiteboard"), once the
    // edges are found (the processed frame saved), Overlay presenter off
    // and on, Rotate (and three more back), Scan Again, Detect edges off,
    // then closed. Run with OST_CAMERA_DEVICE=<test camera>. CCAM lines;
    // pictures -ccam-*.png. --content-camera-fail: wait for the 11 s
    // "Couldn't detect edges" path instead (a camera without a board).
    Loader {
        id: ccamTest
        active: Qt.application.arguments.some(a => a.startsWith("--content-camera-test"))
        sourceComponent: Component { ContentCameraDialog { } }
    }
    Timer {
        running: ccamTest.status === Loader.Ready
        interval: 1000; repeat: true
        property int step: 0
        property int found: 0
        onTriggered: {
            const a = Qt.application.arguments.find(x => x.startsWith("--content-camera-test"))
            const type = a.indexOf("=") > 0 ? a.slice(a.indexOf("=") + 1) : "whiteboard"
            const fail = Qt.application.arguments.indexOf("--content-camera-fail") >= 0
            const dlg = ccamTest.item
            const shot = n => window.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-ccam-" + n + ".png")))
            const log = t => console.warn("CCAM", t, JSON.stringify({ info: dlg.infoView, detecting: dlg.detecting, preview: dlg.previewRunning, share: dlg.shareEnabled,
                                                                       toast: dlg.toast ? dlg.toastText : "", quadOn: dlg.quadOn, cleanupOn: dlg.cleanupOn, size: [dlg.width, dlg.height] }), backend.contentCameraState())
            const f = found
            if (step === 0) { dlg.openFor(type) }
            else if (step === 2) { log("opened"); shot(dlg.infoView ? "info" : "opened") }
            else if (step === 3) { if (dlg.infoView) dlg.gotIt() }
            else if (step === 5) { log("preview"); shot("looking") }
            else if (fail) {
                if (step === 13) { log("before timeout"); shot("still-looking") }
                else if (step === 17) { log("timed out"); shot("no-edges") }
                else if (step === 25) { log("toast gone"); shot("no-edges-after") }
                else if (step === 26) { dlg.close(); log("closed") }
                else if (step === 28) { log("done"); Qt.quit() }
            }
            else if (step > 5 && !f && (!dlg.detecting || step === 20) && dlg.previewRunning) {
                found = step; log("detected"); shot("detected"); backend.saveVideoFrame("content-camera", window.shotPath.replace(".png", "-ccam-preview.png"))
            }
            else if (f && step === f + 1) dlg.toggleCleanup()
            else if (f && step === f + 3) { log("overlay off"); shot("overlay-off") }
            else if (f && step === f + 4) dlg.toggleCleanup()
            else if (f && step === f + 8) { log("overlay on"); shot("overlay-on"); backend.saveVideoFrame("content-camera", window.shotPath.replace(".png", "-ccam-overlay-frame.png")) }
            else if (f && step === f + 9) dlg.rotate()
            else if (f && step === f + 11) { log("rotated"); shot("rotated") }
            else if (f && step === f + 12) { dlg.rotate(); dlg.rotate(); dlg.rotate() }
            else if (f && step === f + 14) { log("rotated back"); dlg.scanAgain() }
            else if (f && step === f + 15) { log("scan again"); shot("scan-again") }
            else if (f && step === f + 23) { log("after scan again"); dlg.toggleEdges() }
            else if (f && step === f + 25) { log("edges off"); shot("edges-off") }
            else if (f && step === f + 26) { dlg.close(); log("closed") }
            else if (f && step === f + 28) { log("done"); Qt.quit() }
            else if (step === 60) { log("gave up"); Qt.quit() }
            step++
        }
    }

    Connections {
        target: backend
        enabled: Qt.application.arguments.indexOf("--files-links-test") >= 0
        function onSaveAsRequested(id, name, folder) {
            console.warn("FILESLINKS", "asked", JSON.stringify([id, name, folder]))
            saveAsDialog.close()
            backend.saveAsAnswer(id, "/tmp/ostdl/chosen.txt")
        }
    }

    // --drive-perf-test (TASK-0470): OneDrive and SharePoint timings, DPERF
    // lines.
    Loader {
        active: backend.testHarness() && Qt.application.arguments.indexOf("--drive-perf-test") >= 0
        source: "DrivePerfTest.qml"
        onLoaded: { item.oneDrive = window.needOneDrive(); item.rail = rail; item.conversation = conversation; item.win = window }
    }

    // --hold-test: in a call, hold and resume, send dial-pad tones, and
    // capture when the other side holds; stays until they hang up.
    Connections {
        target: backend
        enabled: Qt.application.arguments.indexOf("--hold-test") >= 0
        function onCallStateChanged() { if (backend.callState === "connected") holdTest.start() }
        function onCallHeldByPeerChanged() {
            console.warn("HOLD held by peer", backend.callHeldByPeer)
            needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", backend.callHeldByPeer ? "-peerheld.png" : "-peerresumed.png")))
        }
    }
    Timer {
        id: holdTest
        interval: 3000; repeat: true
        property int step: 0
        onTriggered: {
            const cap = tag => needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-" + tag + ".png")))
            if (step === 1) { console.warn("HOLD can dtmf", backend.callCanDtmf); backend.toggleHold() }
            else if (step === 2) { console.warn("HOLD held", backend.callHeld, backend.statusText); cap("held") }
            else if (step === 7) { backend.toggleHold() }
            else if (step === 8) { console.warn("HOLD resumed", !backend.callHeld, backend.statusText) }
            else if (step === 9) { needCallWindow().dialPadForTest(); needCallWindow().pressForTest("123#") }
            else if (step === 10) { cap("dialpad"); needCallWindow().closeDialPadForTest(); console.warn("HOLD tones sent") }
            step++
        }
    }

    // --invite-test=<name> (TASK-0345, with --call-person or --call-test):
    // once the call connects, open People, type <name> in Teams' "Invite
    // someone or dial a number", pick the suggestion named exactly <name>,
    // and capture the pane and the stage while they're rung and after;
    // stays until the call ends.
    readonly property string inviteQuery: decodeURIComponent((Qt.application.arguments.find(a => a.startsWith("--invite-test=")) || "").slice(14))
    Connections {
        target: backend
        enabled: window.inviteQuery.length > 0
        function onCallStateChanged() {
            console.warn("INVITE state", backend.callState)
            if (backend.callState === "connected" && inviteTimer.step === 0) inviteTimer.start()
            if (backend.callState === "ended") quitTimer.start()
        }
        function onCallInvitesJsonChanged() { console.warn("INVITE invites", backend.callInvitesJson) }
        function onCallGroupChanged() { console.warn("INVITE group", backend.callGroup, "meeting", backend.callMeeting, "thread", backend.callThreadId, "peer", backend.callPeer) }
        function onCallRosterJsonChanged() {
            try { console.warn("INVITE roster", JSON.stringify(JSON.parse(backend.callRosterJson).map(p => p.name + (p.active === false ? "(gone)" : "")))) } catch (e) {}
        }
    }
    Timer {
        id: inviteTimer
        interval: 4000
        repeat: true
        property int step: 0
        onTriggered: {
            const cap = tag => needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-" + tag + ".png")))
            step++
            if (step === 1) { needCallWindow().side = "people"; cap("people") }
            else if (step === 2) { needCallWindow().inviteTypeForTest(window.inviteQuery) }
            else if (step === 3) {
                console.warn("INVITE options", JSON.stringify(needCallWindow().inviteOptionsForTest()))
                console.warn("INVITE rows", JSON.stringify(needCallWindow().inviteRowsForTest()), "placeholder", needCallWindow().invitePlaceholderForTest(), "peer", backend.callPeerId, "thread", backend.callThreadId)
                cap("picker")
                // --invite-probe=<a>|<b>|…: the number row each text gives
                // (TASK-0347), logged and not picked; then <name> again.
                const probe = Qt.application.arguments.find(a => a.startsWith("--invite-probe="))
                if (probe) {
                    for (const t of decodeURIComponent(probe.slice(15)).split("|")) {
                        needCallWindow().inviteTypeForTest(t)
                        console.warn("INVITE probe", JSON.stringify(t), JSON.stringify(needCallWindow().inviteRowsForTest()[0] || ""))
                    }
                    needCallWindow().inviteTypeForTest(window.inviteQuery)
                }
            }
            else if (step === 4) {
                // --invite-all: everyone suggested, picked at once;
                // --invite-first: the first suggestion (a number's row).
                const i = Qt.application.arguments.indexOf("--invite-first") >= 0 ? 0 : needCallWindow().inviteOptionsForTest().indexOf(window.inviteQuery)
                if (Qt.application.arguments.indexOf("--invite-all") >= 0) needCallWindow().invitePickAllForTest()
                else if (i >= 0) needCallWindow().invitePickForTest(i)
                else console.warn("INVITE no exact match")
            }
            // Captures while they're rung and after; then hang up
            // (--invite-stay: stay until the call ends).
            else if (step <= 16) cap("ring" + (step - 4))
            else { stop(); if (Qt.application.arguments.indexOf("--invite-stay") < 0) backend.hangUp() }
        }
    }

    // --call-number=<text>: once signed in, dial <text> as the Calls app's
    // dial pad does (backend.callPhoneNumber), log the call's states
    // (DIALNUM lines), hang up 20 s after it connects or 60 s after it was
    // placed, and quit.
    readonly property string callNumber: decodeURIComponent((Qt.application.arguments.find(a => a.startsWith("--call-number=")) || "").slice(14))
    Timer {
        id: callNumberTimer
        running: window.callNumber.length > 0 && backend.signedIn
        interval: 4000
        repeat: true
        property int step: 0
        property int connectedAt: 0
        onTriggered: {
            step++
            if (step === 1) { console.warn("DIALNUM dialing"); backend.callPhoneNumber(window.callNumber); return }
            console.warn("DIALNUM state", backend.callState, backend.callPeer, backend.callPeerId, backend.statusText, backend.callEndReason)
            if (backend.callState === "connected" && !connectedAt) connectedAt = step
            if ((connectedAt && step - connectedAt >= 5) || step >= 16) { stop(); console.warn("DIALNUM hang up"); backend.hangUp(); quitTimer.start() }
            else if (step > 2 && (backend.callState === "ended" || !backend.callState)) { stop(); console.warn("DIALNUM ended", backend.callEndReason); quitTimer.start() }
        }
    }

    // --transfer-test=<oid>: once a call connects, transfer it to that
    // person and log what happens; stays until the call ends.
    readonly property string transferTarget: {
        const a = Qt.application.arguments.find(x => x.indexOf("--transfer-test=") === 0)
        return a ? a.split("=")[1] : ""
    }
    Connections {
        target: backend
        enabled: window.transferTarget.length > 0
        function onCallStateChanged() {
            console.warn("XFER state", backend.callState)
            if (backend.callState === "connected") xferTimer.start()
            if (backend.callState === "ended") quitTimer.start()
        }
        function onStatusTextChanged() { console.warn("XFER status", backend.statusText) }
    }
    // --consult: consult first (hold, chat with them), then Transfer from
    // the consult banner.
    readonly property bool consultFirst: Qt.application.arguments.indexOf("--consult") >= 0
    Timer {
        id: xferTimer
        interval: 5000
        property int step: 0
        onTriggered: {
            const cap = tag => needCallWindow().contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-" + tag + ".png")))
            if (!window.consultFirst) { cap("before"); backend.transferCall(window.transferTarget); return }
            if (step === 0) { needCallWindow().consultForTest(window.transferTarget, "OST Test 1"); step = 1; restart() }
            else if (step === 1) { console.warn("XFER consulting", !!needCallWindow().consulting, "held", backend.callHeld, "chat", backend.currentChatName); cap("consult"); step = 2; restart() }
            else if (step === 2) { needCallWindow().transferFromConsultForTest() }
        }
    }

    property string tflTarget: ""
    property var tflSync: null

    Connections {
        target: backend
        enabled: Qt.application.arguments.some(a => a.startsWith("--channel-share-test="))
        function onChannelActionResultChanged() { console.warn("CHSHARE result", backend.channelActionResult.slice(0, 6000)) }
    }
    // --onedrive-fold-test (TASK-0414): OneDrive's window (Open in new
    // window) narrowed width by width in Home, Shared and My files (FOLD
    // lines: the columns, the Name cell's line and glyph, the first rows;
    // pictures fold-<view>-<width>.png), Home's More menu and the narrow
    // All menu (Agent's colour Copilot mark); then Calendar's app bar menu,
    // its Open in new window and the window (946 x 593): its toolbar, the
    // week before there while the main window's calendar keeps its range, a New
    // event form there, an event's card there. Quits at the end.
    // --calendar-window-test: only the Calendar part.
    // --fold-hold-test=<recent|shared|myfiles>:<width>: OneDrive's window at that
    // view and width, held (side by side checks); calendar instead
    // holds the Calendar window.
    Timer {
        id: foldTest
        readonly property var args: Qt.application.arguments
        readonly property string hold: (args.find(a => a.startsWith("--fold-hold-test=")) || "").slice(17)
        readonly property bool full: args.indexOf("--onedrive-fold-test") >= 0
        readonly property bool calendarOnly: args.indexOf("--calendar-window-test") >= 0
        running: (full || calendarOnly || hold.length > 0) && backend.signedIn && rail.barApps.length > 0
        interval: 3000; repeat: true
        property int step: 0
        property int waits: 0
        property var w: null
        property var cw: null
        property var plan: null
        property string snapshot: ""
        function log(tag, x) { console.warn("FOLD", tag, JSON.stringify(x)) }
        function cap(tag, win) { const c = (win || window).contentItem; (c.parent || c).grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-fold-" + tag + ".png"))) }
        function wv() { return w ? w.oneDriveForTest() : null }
        function cv() { return cw ? cw.calendarForTest() : null }
        function ready(v) { return !!v && !backend.driveBusy && !!v.driveData && v.driveData.view === (v.asked ? v.asked.view : "") && (v.shown || []).length > 0 }
        function openOneDrive() {
            const e = rail.barEntries.find(x => x.key === "onedrive")
            if (e) rail.runMenu(e, "popOut")
            w = window.appWindows["onedrive"] || null
            log("onedrive window", w ? { title: w.title, size: [w.width, w.height] } : "no OneDrive on the bar")
        }
        function openCalendar() {
            const e = rail.barEntries.find(x => x.key === "calendar")
            log("calendar menu", e ? rail.flatMenu(rail.menuFor(e, true)).map(x => x.separator ? "|" : x.label) : "no Calendar on the bar")
            if (e) rail.runMenu(e, "popOut")
            cw = window.appWindows["calendar"] || null
            log("calendar window", cw ? { title: cw.title, size: [cw.width, cw.height], token: cw.calendarToken } : null)
        }
        // A step is [what it does, what it waits for first].
        function sweep(view, widths) {
            const p = [[() => { w.width = 946; wv().open(view) }, null]]
            for (const width of widths) {
                p.push([() => { w.width = width }, () => ready(wv())])
                p.push([() => { log(view + " " + width, wv().foldForTest(6)); cap(view + "-" + width, w) }, null])
            }
            return p
        }
        function calendarSteps() {
            return [
                [() => { rail.current = "calendar"; openCalendar() }, null],
                [() => { log("calendar window toolbar", JSON.parse(cv().narrowStateForTest())); cap("calendar-window", cw) }, () => !!cv() && cw.calendarEvents.length > 0],
                [() => { log("main before", { start: needCalendar().rangeStartIso, events: JSON.parse(backend.calendarJson || "[]").length }); snapshot = JSON.stringify(cw.calendarEvents); cv().shift(-1) }, null],
                [() => {
                    const keys = Object.keys(JSON.parse(backend.calendarWindowsJson || "{}"))
                    log("apart", { main: needCalendar().rangeStartIso, window: cv().rangeStartIso, mainEvents: needCalendar().events.length, windowEvents: cv().events.length, windows: keys,
                                   mainShown: JSON.parse(backend.calendarJson || "[]").map(e => e.start_utc.slice(0, 10)).filter((x, i, a) => a.indexOf(x) === i).sort(),
                                   windowShown: cw.calendarEvents.map(e => e.start_utc.slice(0, 10)).filter((x, i, a) => a.indexOf(x) === i).sort() })
                    cap("calendar-window-prev", cw)
                }, () => JSON.stringify(cw.calendarEvents) !== snapshot && cv().rangeStartIso !== needCalendar().rangeStartIso],
                [() => { cv().shift(1); cv().openForm(null, [], null) }, null],
                [() => { log("form", { window: cv().formLayerForTest.visible, main: needCalendar().formLayerForTest.visible }); cap("calendar-window-new", cw) }, null],
                [() => { cv().formLayerForTest.visible = false; const e = cw.calendarEvents.find(x => !x.is_all_day && x.join_url); log("card", e ? { subject: e.subject, shown: cv().cardForTest(e.subject) } : "no meeting this week") }, null],
                [() => { cap("calendar-window-card", cw); cv().detailsForTest.close() }, null],
                [() => { log("prefs", { window: cv().prefsLoaded, timeScale: cv().timeScale }); cw.close() }, null],
                [() => log("closed", { windows: Object.keys(JSON.parse(backend.calendarWindowsJson || "{}")), main: needCalendar().rangeStartIso }), null]
            ]
        }
        function buildPlan() {
            if (hold === "calendar") return [[() => openCalendar(), null]]
            // (more: Home's More menu open, captured as fold-more-<theme>.png.)
            if (hold === "more") return [[() => openOneDrive(), null], [() => wv().open("recent"), null],
                                         [() => { wv().openPillMenuForTest(); log("more", wv().pillMenuForTest()) }, () => ready(wv())],
                                         [() => cap("more-" + (theme.forced || "default"), w), () => wv().pillMenuForTest().agentPicture !== ""]]
            if (hold) {
                const v = hold.split(":")[0], width = parseInt(hold.split(":")[1] || "946")
                return [[() => openOneDrive(), null], [() => { w.width = width; wv().open(v) }, null], [() => log("held", wv().foldForTest(6)), () => ready(wv())]]
            }
            let p = []
            if (full) {
                p.push([() => { window.width = 1280; window.height = 680; rail.current = "onedrive"; openOneDrive() }, null])
                p = p.concat(sweep("recent", [946, 800, 782, 780, 700, 670, 660, 540, 520]))
                p.push([() => { w.width = 946; wv().pills = [] }, () => ready(wv())])
                p.push([() => { wv().openPillMenuForTest(); log("more menu 946", wv().pillMenuForTest()) }, () => ready(wv())])
                p.push([() => cap("recent-more", w), () => wv().pillMenuForTest().agentPicture !== ""])
                p.push([() => { wv().closePillMenusForTest(); w.width = 700 }, null])
                p.push([() => { wv().openPillMenuForTest(); log("all menu 700", wv().pillMenuForTest()) }, null])
                p.push([() => cap("recent-all", w), null])
                p.push([() => wv().closePillMenusForTest(), null])
                p = p.concat(sweep("shared", [946, 800, 700, 600, 520]))
                p = p.concat(sweep("myfiles", [946, 916, 908, 800, 700, 600]))
                p.push([() => { w.close(); w = null }, null])
            }
            return p.concat(calendarSteps()).concat([[() => Qt.quit(), null]])
        }
        onTriggered: {
            if (!plan) plan = buildPlan()
            if (step >= plan.length) { stop(); return }
            const s = plan[step]
            if (s[1] && !s[1]()) { if (++waits < 20) return; log("gave up waiting", step) }
            waits = 0
            try { s[0]() } catch (e) { log("error", step + " " + e) }
            step++
        }
    }

    Connections {
        target: backend
        enabled: Qt.application.arguments.indexOf("--events-test=full") >= 0
        function onEventsReply(id, json) { if (id === "railcheck" || id.indexOf("cleanup") === 0) console.warn("EVENTS reply", id, json.slice(0, 300)) }
    }
    // --events-test=invite (TASK-0212, as the organizer): a published event
    // "OST TEST 212 invite <hh:mm>" (Create from scratch, Specific people,
    // the form's default time) inviting --events-invitee=<name> (default "OST Test 3") as
    // its attendee; it's kept for --events-test=myevents (as the invitee:
    // Discover ▸ Filters ▸ My events, EVENTS lines, events-mine-*.png).
    // --events-test=uninvite (as the organizer) cancels every "OST TEST 212
    // invite" event; --events-test=calclean removes "Canceled: OST TEST 212"
    // entries from your calendar (the last 3 days to 14 ahead).
    Timer {
        readonly property string mode: (Qt.application.arguments.find(a => /^--events-test=(invite|myevents|uninvite|calclean)$/.test(a)) || "").slice(14)
        running: mode !== "" && backend.signedIn
        interval: 3000; repeat: true
        property int step: 0
        property int waited: 0
        readonly property string invitee: (Qt.application.arguments.find(a => a.startsWith("--events-invitee=")) || "--events-invitee=OST Test 3").slice(17)
        property var queue: []
        onTriggered: {
            const cap = tag => window.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-events-" + mode + "-" + tag + ".png")))
            const ev = eventsView.item
            const log = (tag, extra) => console.warn("EVENTS", mode, tag, ev ? ev.stateForTest() : "no view", extra !== undefined ? JSON.stringify(extra) : "")
            const range = () => backend.loadCalendar(new Date(Date.now() - 3 * 86400000).toISOString().slice(0, 19) + "Z", new Date(Date.now() + 14 * 86400000).toISOString().slice(0, 19) + "Z")
            if (mode === "calclean") {
                if (step === 0) range()
                else if (step === 3) {
                    const old = (backend.calendarJson ? JSON.parse(backend.calendarJson) : []).filter(c => /^(Canceled: (Recording of )?OST TEST 212|OST TEST 212 notes)/.test(c.subject))
                    console.warn("EVENTS calclean", old.length, JSON.stringify(old.map(c => c.subject)))
                    queue = old.map(c => c.id)
                } else if (step === 4 && queue.length) {
                    // One at a time: the calendar service drops some of a burst.
                    backend.deleteEvent(queue.shift()); return
                } else if (step === 6) range()
                else if (step === 9) {
                    console.warn("EVENTS calclean left", JSON.stringify((backend.calendarJson ? JSON.parse(backend.calendarJson) : []).filter(c => /OST TEST 212/.test(c.subject)).map(c => c.subject)))
                    Qt.quit()
                }
                step++; return
            }
            switch (step) {
            case 0: rail.openApp("events"); break
            case 3:
                if (mode === "myevents") { log("discover"); cap("discover"); ev.filtersForTest(true, "", null, null) }
                else if (mode === "uninvite") ev.openTab("manage")
                else { ev.startCreate() }
                break
            case 5:
                if (mode === "uninvite") {
                    // How the service keeps a room set to Attendee viewing
                    // (the draft Teams made on winpc).
                    const m = ev.manageData || {}
                    for (const e of [].concat((m.drafts || {}).items || [], (m.published || {}).items || []).filter(e => /^OST TEST 212 room options/.test(e.title)))
                        ev.call("event", { id: e.id }, v => console.warn("EVENTS room options form", JSON.stringify({ rooms: v.rooms, attendees: v.attendees, presenters: v.presenters }).slice(0, 1500)))
                }
                if (mode === "invite") {
                    ev.startForm(ev.templates[0]); ev.accessForTest("Private")
                    ev.openSectionsForTest([true, false, true, false])
                }
                break
            case 6:
                if (mode === "myevents") { log("my events"); cap("list") }
                else if (mode === "uninvite") {
                    const m = ev.manageData || {}
                    const all = [].concat((m.drafts || {}).items || [], (m.published || {}).items || [], (m.past || {}).items || [])
                    const ids = all.filter(e => /^OST TEST 212 (invite|room options|recording|recap long)/.test(e.title)).map(e => e.id)
                    ids.forEach((id, i) => backend.eventsRequest("cancel", "uninvite" + i, JSON.stringify({ id: id })))
                    log("cancelling", ids)
                } else ev.pickerForTest("attendees").typeForTest(invitee)
                break
            case 7: if (mode === "myevents") { ev.clearFilters(); Qt.quit() } break
            case 8: if (mode === "invite") { ev.pickerForTest("attendees").pickFirstForTest(); log("form") } break
            case 9:
                if (mode === "invite") {
                    cap("form")
                    // --events-new-title=<title> (~ for spaces): that title instead.
                    const nt = (Qt.application.arguments.find(a => a.startsWith("--events-new-title=")) || "").slice(19).replace(/~/g, " ")
                    ev.saveForTest(nt || "OST TEST 212 invite " + Qt.formatTime(new Date(), "hh:mm"))
                } else if (mode === "uninvite") range()
                break
            case 10: if (mode === "invite") ev.confirmSaveForTest(); break
            case 12:
                if (mode === "invite") { if (!ev.current && waited++ < 20) return; waited = 0; log("saved"); ev.publishCurrentForTest() }
                else if (mode === "uninvite") {
                    for (const c of (backend.calendarJson ? JSON.parse(backend.calendarJson) : []).filter(c => /^Canceled: (Recording of )?OST TEST 212/.test(c.subject))) { console.warn("EVENTS removing", c.subject); backend.deleteEvent(c.id) }
                    // --events-unpin: Events off the app bar again (the save
                    // dialog's "Pin the Events app" pinned it).
                    if (Qt.application.arguments.indexOf("--events-unpin") >= 0 && ev.pinned) { ev.setPinned(false); console.warn("EVENTS unpinned") }
                }
                break
            case 15: log("published", ev.current ? { id: ev.current.id, title: ev.current.title, start: ev.current.start, join: ev.current.join_url } : null); cap("published"); ev.eventTab = "people"; ev.loadPeopleTab(); break
            case 17: log("people"); cap("people"); break
            case 18: Qt.quit(); break
            }
            step++
        }
    }
    Connections {
        target: backend
        enabled: Qt.application.arguments.some(a => /^--events-test=(invite|uninvite)$/.test(a))
        function onEventsReply(id, json) { if (id.indexOf("uninvite") === 0) console.warn("EVENTS reply", id, json.slice(0, 300)) }
    }
    // --events-test=emails|branding|collections (TASK-0212, as the
    // organizer of "--events-title=<start>", default "OST TEST 212 invite"):
    // emails: People & emails' rows, Edit on the first row (its fields), a
    // word added to the body and Save (PATCH), Preview; branding: Edit event
    // banner, Teal and the cover image --events-banner=<png> (cropped as
    // Teams does), Save; collections: Manage immersive collections, Create
    // collection "OST TEST 212 collection <hh:mm>", its page until it's
    // ready, Add people (--events-invitee), Settings, Delete. EVENTS lines,
    // events-<mode>-*.png.
    Timer {
        readonly property string mode: (Qt.application.arguments.find(a => /^--events-test=(emails|branding|collections)$/.test(a)) || "").slice(14)
        running: mode !== "" && backend.signedIn
        interval: 3000; repeat: true
        property int step: 0
        property int waited: 0
        readonly property string title: (Qt.application.arguments.find(a => a.startsWith("--events-title=")) || "--events-title=OST TEST 212 invite").slice(15)
        readonly property string banner: (Qt.application.arguments.find(a => a.startsWith("--events-banner=")) || "--events-banner=/tmp/ost-test-banner.png").slice(16)
        readonly property string invitee: (Qt.application.arguments.find(a => a.startsWith("--events-invitee=")) || "--events-invitee=OST Test 3").slice(17)
        onTriggered: {
            const cap = tag => window.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-events-" + mode + "-" + tag + ".png")))
            const ev = eventsView.item
            const log = (tag, extra) => console.warn("EVENTS", mode, tag, extra !== undefined ? (typeof extra === "string" ? extra : JSON.stringify(extra)) : "")
            if (step === 0) { rail.openApp("events"); step++; return }
            if (step === 3) { ev.openTab("manage"); step++; return }
            if (mode === "collections") {
                switch (step) {
                case 5: log("policy", ev.eventsPolicy); cap("manage"); ev.openCollections(); break
                case 7: log("list", ev.collectionsStateForTest()); cap("list"); ev.createCollectionForTest("OST TEST 212 collection " + Qt.formatTime(new Date(), "hh:mm"), "OST TEST 212 description"); break
                case 9: log("created", ev.collectionsStateForTest()); cap("created"); break
                case 10: { const c = ev.collection || {}; if ((!c.status || c.status === "Provisioning") && waited++ < 100) { if (waited % 10 === 1) log("waiting", c.status || ""); return } waited = 0; log("ready", ev.collectionsStateForTest()); cap("ready"); break }
                case 11: ev.collectionTab = "members"; ev.addCollectionPeopleForTest(invitee); break
                case 13: ev.pickCollectionPersonForTest(); break
                case 14: cap("add"); ev.confirmAddCollectionPeopleForTest(); break
                case 16: log("members (local)", ev.collectionsStateForTest()); cap("members"); break
                // The group's members as Graph has them by now.
                case 22: ev.loadCollectionPeople(ev.collection.collection.id); break
                case 24: log("members (server)", JSON.stringify(ev.collectionPeople)); ev.collectionTab = "settings"; break
                case 25: cap("settings"); ev.deleteCollectionForTest(); break
                case 28: log("deleted", ev.collectionsStateForTest()); cap("after"); break
                case 29: Qt.quit(); break
                }
                step++; return
            }
            switch (step) {
            case 5: {
                const m = ev.manageData || {}
                const all = [].concat((m.drafts || {}).items || [], (m.published || {}).items || [], (m.past || {}).items || [])
                const e = all.find(x => (x.title || "").indexOf(title) === 0)
                log("event", e ? e.title : "none")
                if (!e) { Qt.quit(); return }
                ev.openEvent(e)
                break
            }
            case 7:
                if (mode === "emails") { ev.eventTab = "people"; ev.loadPeopleTab() }
                else { ev.brandingForTest() }
                break
            case 9:
                if (mode === "emails") { log("rows", ev.emailEditorStateForTest()); cap("rows"); ev.emailEditorForTest(0, false) }
                else { log("branding", ev.brandingStateForTest()); cap("branding"); ev.brandingColorForTest("#9EE5DE"); ev.brandingCoverForTest("file://" + banner) }
                break
            case 11:
                if (mode === "emails") { log("editor", ev.emailEditorStateForTest()); cap("editor"); ev.emailEditorTypeForTest(" OST TEST 212 edited") }
                else { log("crop", ev.brandingStateForTest()); cap("crop"); ev.brandingCropSaveForTest() }
                break
            case 12:
                if (mode === "emails") { ev.emailEditorSaveForTest() }
                else { log("cropped", ev.brandingStateForTest()); cap("cropped"); ev.brandingSaveForTest() }
                break
            case 15:
                if (mode === "emails") { log("saved", ev.emailEditorStateForTest()); ev.emailEditorForTest(0, true) }
                else { log("saved", ev.brandingStateForTest()); cap("saved") }
                break
            case 17: if (mode === "emails") { cap("preview"); log("preview", ev.emailEditorStateForTest()); ev.emailEditorCloseForTest() } break
            case 18: Qt.quit(); break
            }
            step++
        }
    }
    Connections {
        target: backend
        enabled: Qt.application.arguments.some(a => a.startsWith("--recaps-delete"))
        function onEventsReply(id, json) { if (id === "recapsclean") console.warn("RECAPS cleanup", json) }
    }

    Connections {
        target: backend
        enabled: Qt.application.arguments.indexOf("--meetnow-parity-test") >= 0
        function onCalendarActionDone(op, result, error) {
            if (op !== "meetNow") return
            let r = {}
            try { r = JSON.parse(result) } catch (e) {}
            console.warn("MEETNOWPARITY made", !!r.joinUrl, error)
            if (r.joinUrl && !(!!preJoin && preJoin.visible)) needPreJoin().openMeetNowLink(r.joinUrl, r.subject || "Meeting")
        }
    }

    Connections {
        target: backend
        enabled: Qt.application.arguments.indexOf("--meeting-chat-parity-test") >= 0
        function onCalendarActionDone(op, result, error) {
            if (op !== "meetNow") return
            let r = {}
            try { r = JSON.parse(result) } catch (e) {}
            console.warn("MEETCHATPARITY made", !!r.joinUrl, error)
            if (r.joinUrl && !(!!preJoin && preJoin.visible)) needPreJoin().openMeetNowLink(r.joinUrl, r.subject || "Meeting")
        }
    }
    Connections {
        target: backend
        enabled: Qt.application.arguments.indexOf("--meeting-window-test") >= 0
        function onCalendarActionDone(op, result, error) {
            if (op !== "meetNow") return
            let r = {}
            try { r = JSON.parse(result) } catch (e) {}
            console.warn("MEETINGWINDOW made", !!r.joinUrl, error)
            if (r.joinUrl && !(!!preJoin && preJoin.visible)) needPreJoin().openMeetNowLink(r.joinUrl, r.subject || "Meeting")
        }
    }

    Connections {
        target: backend
        enabled: Qt.application.arguments.indexOf("--call-notes-test") >= 0 || Qt.application.arguments.indexOf("--join-notes") >= 0
        function onCallNotesReply(id, json) { if (id === "notescleanup") console.warn("MEETINGNOTES cleanup", json) }
    }

    property bool preheatOpened: false
    property int preheatOpenedAt: 0
    property bool preheatEventAsked: false
    property int preheatEventAt: 0

    // --react-test: open the first chat, add a heart to the newest message
    // from someone else, capture once it shows.
    readonly property bool reactTest: Qt.application.arguments.indexOf("--react-test") >= 0
    property bool reacted: false

    // --typing-test: open the first chat, send typing for 12 s, then
    // capture the first incoming typing indicator.
    readonly property bool typingTest: Qt.application.arguments.indexOf("--typing-test") >= 0
    property int typingTicks: 0
    Connections {
        target: backend
        enabled: window.typingTest
        function onTypingTextChanged() {
            if (!backend.typingText) return
            console.warn("TYPING-SHOWN", backend.typingText)
            window.contentItem.grabToImage(r => { r.saveToFile(window.shotPath); Qt.quit() })
        }
    }

    // --send-test=<text> with --open-chat=<id>: send <text> once the chat
    // is open, then log (and capture as send-<n>.png in --shots=<dir>) each
    // send-state change of that message; with --delete-failed,
    // delete it once it has failed. Quits 45 s after sending.
    readonly property string sendTestText: (Qt.application.arguments.find(a => a.startsWith("--send-test=")) || "").slice(12)
    property string sendTestCmid: ""
    property string sendTestLast: "-"
    property int sendTestShots: 0
    Connections {
        target: backend
        enabled: window.sendTestText.length > 0
        function onMessagesJsonChanged() {
            const all = JSON.parse(backend.messagesJson || "[]")
            const m = window.sendTestCmid ? all.find(x => x.client_message_id === window.sendTestCmid)
                : all.find(x => x.mine && x.text === window.sendTestText && x.send_state === "sending")
            if (!m) return
            window.sendTestCmid = m.client_message_id
            const st = (m.send_state || "delivered") + " | " + (m.send_note || "") + " | id " + m.id + " | retry " + m.can_retry
            if (st === window.sendTestLast) return
            window.sendTestLast = st
            const n = window.sendTestShots++
            console.warn("SEND-TEST", n, new Date().toISOString(), st)
            const dir = (Qt.application.arguments.find(a => a.startsWith("--shots=")) || "--shots=.").slice(8) + "/"
            Qt.callLater(() => window.contentItem.grabToImage(r => r.saveToFile(dir + "send-" + n + ".png")))
            if (m.send_state === "failed" && Qt.application.arguments.indexOf("--delete-failed") >= 0)
                deleteFailedLater.start()
        }
    }
    Timer {
        id: deleteFailedLater; interval: 4000
        onTriggered: { console.warn("SEND-TEST deleting", window.sendTestCmid); backend.deleteFailedMessage(window.sendTestCmid) }
    }
    // A settled capture of the failed message, once its icons have loaded.
    Timer {
        running: window.sendTestLast.indexOf("failed") === 0; interval: 2500
        onTriggered: {
            const dir = (Qt.application.arguments.find(a => a.startsWith("--shots=")) || "--shots=.").slice(8) + "/"
            window.contentItem.grabToImage(r => r.saveToFile(dir + "send-failed-settled.png"))
        }
    }

    // Going elsewhere in the app collapses an expanded tab, as Teams'
    // routing does.
    Connections {
        target: rail
        function onCurrentChanged() { conversation.tabExpanded = false; conversation.channelAttendance = null }
    }

    property int meetingTabWait: 0
    /// --add-meeting-app's tab: the tabs before it, then its id.
    QtObject { id: appTab; property var before: []; property string id: "" }
    TextInput { id: clipProbe; visible: false }

    Connections {
        target: Qt.application.arguments.some(a => a.startsWith("--realtime-test=")) ? backend : null
        function onBannerRequested(json) { console.warn("REALTIME banner", new Date().toISOString().slice(11, 19), json) }
    }

    // --agenda-strip-test=<row width>[,<row width>…] (TASK-0247): no call;
    // the agenda timer's topics as a Facilitator agenda of
    // --agenda-strip-minutes=<m>,<m>… (default 2,2,1,23) 78 s in, at each
    // row width (Teams' rows measured on winpc: 871.4, 615.7, 1272.1):
    // AGENDASTRIP lines with each topic's label as drawn and its place,
    // pictures -agenda-strip-<width>.png.
    Loader {
        active: Qt.application.arguments.some(a => a.startsWith("--agenda-strip-test="))
        sourceComponent: Window {
            id: stripWin
            readonly property var rowWidths: Qt.application.arguments.find(a => a.startsWith("--agenda-strip-test=")).slice(20).split(",").map(Number)
            readonly property var minutes: ((Qt.application.arguments.find(a => a.startsWith("--agenda-strip-minutes=")) || "--agenda-strip-minutes=2,2,1,23").slice(23)).split(",").map(Number)
            readonly property var titles: ["Budget review", "Permit timeline", "Volunteer plan", "Open discussion", "Topic 5", "Topic 6"]
            property int at: 0
            visible: true
            width: rowWidths[at] + 40; height: 60
            color: theme.surface
            AgendaTimerRow {
                id: stripRow
                x: 20; y: 12; width: stripWin.rowWidths[stripWin.at]
                viewOnly: false
                lastEdit: Date.now()
                agenda: ({ state: "InProgress", remainingDuration: stripWin.minutes.reduce((a, m) => a + m, 0) * 60000 - 78000,
                           sections: stripWin.minutes.map((m, i) => ({ title: stripWin.titles[i] || ("Topic " + (i + 1)), originalDuration: m * 60000 })) })
            }
            Timer {
                interval: 1500; repeat: true; running: true
                property int step: 0
                onTriggered: {
                    if (step % 2 === 0) {
                        const places = stripRow.sections.map((s, i) => stripRow.xOf(i).toFixed(1) + "+" + stripRow.widthOf(i).toFixed(1))
                        console.warn("AGENDASTRIP", stripWin.rowWidths[stripWin.at], JSON.stringify(places), stripRow.labelsForTest())
                        const w = stripWin.rowWidths[stripWin.at]
                        stripWin.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-agenda-strip-" + w + ".png")))
                    } else if (stripWin.at + 1 < stripWin.rowWidths.length) stripWin.at++
                    else Qt.quit()
                    step++
                }
            }
        }
    }

    // --typing-watch[=<dir>]: log each change of the typing line (and
    // capture it there as typing-<n>.png) while someone types live.
    readonly property string typingWatch: {
        const a = Qt.application.arguments.find(a => a.startsWith("--typing-watch"))
        return a === undefined ? "" : (a.indexOf("=") > 0 ? a.slice(a.indexOf("=") + 1) : ".")
    }
    property int typingShots: 0
    Connections {
        target: backend
        enabled: window.typingWatch.length > 0
        function onTypingTextChanged() {
            const n = window.typingShots++
            console.warn("TYPING-WATCH", n, new Date().toISOString(), JSON.stringify(backend.typingText))
            window.contentItem.grabToImage(r => r.saveToFile(window.typingWatch + "/typing-" + n + ".png"))
        }
    }

    // Teams' in-app toast (measured): a 288 wide card, radius 8, 83 from the
    // window's left and 16 from its bottom. A 16 px intent icon at (12.67,
    // 14.67), the title (14/20 semibold, wrapping in 202.67) at (36.67,
    // 12.67), dismiss (24 x 20) at (251.33, 12.67); 46 tall for one line
    // (65.33 for two). An action ("Undo", 14 px #4F52B2) sits 11 under the
    // title, the card then 12.67 deeper. Success stays 5 s, errors 2 s.
    // `toastData`: {text, intent, action?, onAction?, duration?} (onAction a
    // function, duration in ms).
    Item {
        id: toast
        property var toastData: null
        visible: toastData !== null
        z: 200
        x: 83; y: window.height - 16 - height
        width: 288
        readonly property bool inline: !!(toastData && toastData.inline)
        height: Math.max(46, 12.67 + toastTitle.height + (toastBody.visible ? toastBody.height + 2 : 0) + (toastAction.visible && !inline ? 11 + 20 : 0) + 12.67)
        FluentSurface { anchors.fill: parent; depth: 16; radius: 8; color: theme.surface }
        FluentIcon {
            x: 12.67; y: 14.67; size: 16
            name: toast.toastData && toast.toastData.intent === "error" ? "error-circle-20-filled" : "checkmark-circle-20-filled"
            color: toast.toastData && toast.toastData.intent === "error" ? theme.redForeground1 : theme.successFg
        }
        Text {
            id: toastTitle
            x: 36.67; y: 12.67; width: toast.inline ? toast.width - 36.67 - 12.67 - toastAction.implicitWidth - 8 : 202.67
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: toast.toastData ? toast.toastData.text : ""
            font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold
            lineHeight: 20; lineHeightMode: Text.FixedHeight
            color: theme.text
        }
        // A second line (Teams' toast body: "Try again later.").
        Text {
            id: toastBody
            visible: !!(toast.toastData && toast.toastData.body)
            x: 36.67; y: toastTitle.y + toastTitle.height + 2; width: 202.67
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: visible ? toast.toastData.body : ""
            font.family: theme.font; font.pixelSize: theme.base
            lineHeight: 20; lineHeightMode: Text.FixedHeight
            color: theme.text
        }
        Text {
            id: toastAction
            visible: !!(toast.toastData && toast.toastData.action)
            x: toast.inline ? toast.width - 12.67 - implicitWidth : 36.67
            y: toast.inline ? toastTitle.y : toastTitle.y + toastTitle.height + 11; height: 20
            verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
            text: visible ? toast.toastData.action : ""
            font.family: theme.font; font.pixelSize: theme.base
            font.underline: toastActionHover.hovered
            color: theme.brandLink
            HoverHandler { id: toastActionHover; cursorShape: Qt.PointingHandCursor }
            TapHandler {
                onTapped: {
                    const d = toast.toastData
                    toast.toastData = null
                    if (d && typeof d.onAction === "function") d.onAction()
                }
            }
            Accessible.role: Accessible.Button
            Accessible.name: text
        }
        Rectangle {
            id: hcFill1
            visible: !toast.inline
            x: 251.33; y: 12.67; width: 24; height: 20; radius: 4
            color: toastClose.hovered ? theme.menuHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: theme.onFill(hcFill1, theme.textStrong) }
            HoverHandler { id: toastClose; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: toast.toastData = null }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Dismiss")
        }
        Timer { id: toastTimer; onTriggered: toast.toastData = null }
        Accessible.role: Accessible.AlertMessage
        Accessible.name: toastData ? toastData.text : ""
        Connections {
            target: backend
            function onToastJsonChanged() {
                if (!backend.toastJson) return
                const d = JSON.parse(backend.toastJson)
                // "A reminder has been set." with View (Teams: the action at
                // the title's end, no close button) opens Chat ▸ Reminders.
                if (d.view === "reminders") {
                    d.action = qsTr("View"); d.inline = true
                    d.onAction = () => { rail.current = "chat"; chatList.openQuick("reminders") }
                }
                window.showToast(d)
            }
        }
    }
    // The Meeting Recaps app on Audio recaps (the audio recap mini player's
    // View generated audio recaps).
    function openAudioRecaps() { rail.openApp("recaps"); recapsView.openTab("audio"); window.raise(); window.requestActivate() }
    function showToast(d) {
        toast.toastData = d
        toastTimer.interval = d.duration || (d.intent === "error" ? 2000 : 5000)
        toastTimer.restart()
    }

    // Your status message as the presence service reports it.
    Connections {
        target: backend
        function onMyNoteJsonChanged() {
            const n = backend.myNoteJson ? JSON.parse(backend.myNoteJson) : {}
            titleBar.statusNote = n.text || ""; titleBar.statusNoteHtml = n.html || ""; titleBar.statusNotePinned = !!n.pinned
        }
    }
    TitleBar {
        id: titleBar
        width: parent.width
        z: 10
        userName: backend.userName
        presence: {
            const me = chatList.chats.find(c => c.isSelf)
            return me && me.presence ? me.presence : "Available"
        }
        onSignOut: backend.signOut()
        chats: chatList.chats
        people: backend.peopleJson ? JSON.parse(backend.peopleJson) : []
        onSearchPeople: q => backend.searchPeople(q)
        onOpenChat: (id, name) => { rail.current = "chat"; window.composing = false; backend.selectChat(id, name) }
        onOpenPerson: (oid, name) => { rail.current = "chat"; window.composing = false; backend.openChatWith(oid, name) }
        onOpenMeeting: (url, uid, start) => { rail.current = "calendar"; if (url || uid) needCalendar().showMeeting(url, uid, start, true) }
        onOpenMessage: (thread, messageId, parentId, channel, terms) => {
            rail.current = "chat"; window.composing = false
            const c = chatList.chats.find(c => c.id === thread)
            backend.selectChat(thread, c ? c.name : "")
            if (messageId) conversation.showFound(messageId, terms, channel && parentId && parentId !== messageId ? parentId : "")
        }
        onSearchPerson: p => { rail.current = "search"; needSearch().searchPerson(p) }
        onSearchFeedback: (kind, q) => backend.requestFeedback(kind, "Search", "Search suggestions: “" + q + "”")
        onSearchSubmitted: (text, filters) => window.openSearch(text, filters)
        teams: { try { return JSON.parse(backend.teamsJson || "[]") } catch (e) { return [] } }
        // (`thread`: their 1:1 chat, listed or by Teams' id for it.)
        onPopOutPerson: (mri, name, thread) => {
            const c = chatList.chats.find(c => c.id === thread)
            if (thread) window.openChatWindow(thread, c ? c.name : name, mri, c ? c.presence || "" : "")
            else { rail.current = "chat"; window.composing = false; backend.openChatWith(String(mri).split(":").pop(), name) }
        }
        onPopOutChat: (id, name) => {
            if (String(id).endsWith("@thread.tacv2")) window.openChannelWindow(id)
            else window.openChatWindow(id, name, "", "")
        }
        onShowContactCard: mri => needProfileCard().show(mri)
        onJoinMeeting: (url, subject) => {
            const ev = (backend.calendarJson ? JSON.parse(backend.calendarJson) : []).find(e => e.join_url === url)
            needPreJoin().openFor(url, subject, ev ? ev.start_utc : "", ev ? ev.end_utc : "")
        }
        onOpenMeetingRecap: (thread, subject, uid, start, end) => conversation.openRecapRef({ thread_id: thread, subject: subject, ical_uid: uid, start_ms: new Date(start).getTime() || 0, end_ms: new Date(end).getTime() || 0 }, "")
        copilotSearch: !!window.copilotState.search
        onAskCopilot: text => { window.openSearch(text); needSearch().askCopilot(text) }
        canGoBack: window.navIndex > 0 || !!conversation.channelAttendance
        canGoForward: window.navIndex < window.navStack.length - 1
        onGoBack: window.goBack()
        onGoForward: window.goForward()
        onToggleRail: rail.collapsed = !rail.collapsed
        onOpenSettings: window.launchSettingsGeneral()
        onOpenShortcuts: needShortcutsDialog().open()
        onOpenHelp: window.openHelp()
        onOpenFeedback: kind => window.openFeedback(kind, "Settings and more", "")
        onSuggestFeature: backend.openExternal(backend.feedbackLink("ideas"))
        userMail: backend.userMail
        orgName: backend.orgName
        personal: backend.personalAccount
        onSetStatus: st => backend.setMyStatus(st)
        onSetStatusUntil: (st, dur) => backend.setMyStatusUntil(st, dur, "")
        onSetStatusNote: (msg, pinned, clearAfter) => backend.setStatusNote(msg, pinned, clearAfter, "")
        statusUntil: backend.myStatusEnds
        workLocation: backend.myWorkLocation
        workLocationDetail: backend.myWorkLocationDetail
        onSetWorkLocation: loc => backend.setWorkLocationToday(loc)
        onPauseUntil: iso => backend.setMyStatusUntil("DoNotDisturb", "Custom", iso)
        // Pause notifications ▸ Notifications settings: Teams' openSettingPage
        // (Notifications, "web-activity-settings"); that card isn't shown, so
        // the page opens at its top (measured on winpc).
        onOpenNotificationSettings: window.launchSettings("notifications", { settingCategory: "notifications", settingId: "web-activity-settings", settingSectionId: "web-activity-settings" })
        onOpenOutOfOffice: window.launchSettings("general_settings_oof_settings_page_title")
        pinned: window.pinned
        onTogglePin: window.pinned = !window.pinned
        windowButtons: !backend.systemFrame
        zoomPercent: window.zoomPercent
        onZoomIn: window.zoomIn()
        onZoomOut: window.zoomOut()
        onZoomReset: window.zoomReset()
        readonly property var premium: backend.premiumJson ? JSON.parse(backend.premiumJson) : ({})
        premiumPill: premium.pill || ""
        premiumMenu: premium.menu || (premium.starting ? "unlock" : "")
        premiumBenefitsRow: !!premium.benefitsRow
        premiumDaysLeft: premium.daysLeft || 0
        onOpenPremium: kind => needPremiumDialog().openFor(kind)
        onPremiumPillShowed: backend.premiumPillShown()
        // A newer reading while the pill shows (a trial started or
        // cancelled) keeps its marks too.
        Connections {
            target: backend
            function onPremiumJsonChanged() { Qt.callLater(() => { if (titleBar.premiumPillShown) backend.premiumPillShown() }) }
        }
        onOpenCast: castWindow.start()
        onOpenDownloads: downloadsFlyout.open()
        onOpenMobileApp: needMobileAppDialog().open()
        // A personal account's Upgrade, Teams Insider and What's new.
        onOpenUpgrade: window.openPlans(true)
        onOpenInsider: { rail.current = "settings"; needSettings().launchSection("teams_insider") }
        onOpenWhatsNew: backend.openExternal("https://support.microsoft.com/en-us/teams/personal/get-started/what-s-new-in-microsoft-teams-personal")
    }
    // Settings and more's dialogs and windows.
    // Closed dialogs, made when first opened (TASK-0492).
    LazyObject {
        id: premiumDialogHolder
        parentItem: window.contentItem
        component: Component {
            PremiumDialog { id: premiumDialogSelf; onFeedbackRequested: window.openFeedback("problem", "Teams Premium", ""); onHelpRequested: window.openHelp() }
        }
    }
    readonly property var premiumDialog: premiumDialogHolder.item
    function needPremiumDialog() { return premiumDialogHolder.get() }
    LazyObject {
        id: mobileAppDialogHolder
        parentItem: window.contentItem
        component: Component {
            MobileAppDialog { id: mobileAppDialogSelf }
        }
    }
    readonly property var mobileAppDialog: mobileAppDialogHolder.item
    function needMobileAppDialog() { return mobileAppDialogHolder.get() }
    DownloadsFlyout { id: downloadsFlyout; x: window.contentItem.width - 13.33 - width; y: 60 }
    CastWindow { id: castWindow; visible: false; onCast: spec => window.startCast(spec) }
    // Cast (Teams' cast wizard ▸ Cast, read in Teams' calling code
    // 2026-11-19): no cast protocol of its own. Teams joins a meeting —
    // a Meet now titled with the room's name for "Just cast", else the
    // picked one — with the mic, speakers and camera off and no pre-join
    // (its content-only join), shares the content once connected (the
    // screen or a window, with or without the computer's sound, or
    // PowerPoint Live), and adds the room with its proximity data and the
    // code its beacon sends now (Teams reads the code again from its scan
    // when it adds the room), as Room audio's Nearby does; the room accepts
    // it by itself.
    property var castPending: null
    function startCast(spec) {
        castPending = spec
        needCallWindow().castJoin = true
        window.muteOnJoin = true; window.noAudioOnJoin = true; window.cameraOnJoin = false
        if (spec.meeting && spec.meeting.joinUrl) backend.joinMeeting(spec.meeting.joinUrl, spec.room.name)
        else backend.calendarAction("castMeetNow", JSON.stringify({ subject: spec.room.name }))
    }
    Connections {
        target: backend
        function onCalendarActionDone(op, result, error) {
            if (op !== "castMeetNow" || !window.castPending) return
            let r = {}
            try { r = JSON.parse(result) } catch (e) {}
            if (error || !r.joinUrl) { console.warn("CAST meet now failed", error); window.castPending = null; return }
            console.warn("CAST meet now made")
            backend.joinMeeting(r.joinUrl, window.castPending.room.name)
        }
        function onCallStateChanged() {
            const c = window.castPending
            if (!c) return
            if (backend.callState === "ended" || backend.callState === "") { window.castPending = null; return }
            if (backend.callState !== "connected") return
            window.castPending = null
            castShareTimer.cast = c
            castShareTimer.restart()
        }
    }
    // Once in (a second for the call's media to settle): the content, then
    // the room.
    Timer {
        id: castShareTimer
        property var cast: null
        interval: 1000
        onTriggered: {
            const c = cast
            cast = null
            if (!c || backend.callState !== "connected") return
            const k = c.content ? c.content.kind : ""
            console.warn("CAST connected: sharing", k, "and adding", c.room.name)
            if (k === "ppt") {
                const f = c.content.file || {}
                backend.contentShareStart("ppt", JSON.stringify({ url: f.url || "", driveId: f.driveId || f.drive_id || "", itemId: f.itemId || f.id || "", people: [] }))
            } else if (k === "screen" || k === "window") {
                needCallWindow().shareIncludeSound = !!c.includeSound
                backend.startShare(k)
            }
            needCallWindow().addedRoomName = c.room.name || ""
            backend.addRoomToMeeting(c.room.mri, c.room.name, -1)
        }
    }
    // --cast-test (TASK-0228): Settings and more ▸ Cast once signed in;
    // the wizard's steps logged every 2 s (CAST lines, -cast-<step>.png):
    // the first room heard is picked (or waits for one), Next, "Just cast"
    // (or --cast-meeting=<n>, the nth meeting listed), then the content:
    // --cast-ppt=<n> PowerPoint Live's nth recent file, else --cast-content=
    // screen|window (the desktop's picker asks which); Cast. In the call:
    // CAST call lines (state, sharing, content, who is in) until
    // --cast-stay=<s> (default 60) after it connects, then it leaves.
    // --tile-menu-test (TASK-0278), in any call harness (--join-test,
    // --room-remote-test): once connected and someone else (not a room)
    // is in, the video tile ··· menus every 2 s (TILE lines with the items,
    // -tile-<name>.png): the other person's (hovered ···, then the menu),
    // the room's, yours; Fit / Fill on theirs; Spotlight for everyone (the
    // ask, confirmed) and Stop spotlighting; Pin for me / Unpin on theirs
    // and yours; Hide me; the right-click menu; as an attendee
    // (--tile-attendee) only the menus. --tile-lower-hand: Lower hand on
    // the first raised hand. Then tileTestDone (the room remote checks
    // go on from there).
    property bool tileTestDone: Qt.application.arguments.indexOf("--tile-menu-test") < 0

    // Teams' app banner under the title bar (measured on winpc 2026-11-09):
    // full width, 36 tall, #F5F5F5; info (20, filled, #616161) at 12; the
    // text 14/20 at 40; then its action as a small secondary button (12/16,
    // padding 3 x 8, 23.3 tall) and Dismiss (24 x 23.3, a 20 px glyph) 12
    // from the right. Teams' presence job shows "Your status is set to do
    // not disturb…" whenever your status becomes Do not disturb and takes it
    // away when it changes again; Change settings opens Privacy's priority
    // access.
    property string bannerAvailability: ""
    /// Whether the open chat is your 1:1 with this person.
    function isOpenChatWith(mri) {
        const m = String(mri || "").toLowerCase()
        const c = chatList.chats.find(c => String(c.peerMri || "").toLowerCase() === m)
        return !!c && !!backend.currentChatId && c.id === backend.currentChatId
    }
    // A person's profile card, from their picture anywhere it opens one.
    // A person's profile card, from their picture anywhere it opens one;
    // made when first opened (TASK-0492).
    LazyObject {
        id: profileCardHolder
        parentItem: window.contentItem
        component: Component {
            ProfileCard {
                id: profileCardSelf
                onStartChat: (mri, name) => {
                    rail.current = "chat"
                    // Someone on Teams free, or anyone from a personal account:
                    // their chat (a thread), or a new chat to them.
                    if (Mri.isConsumer(mri) || backend.personalAccount) {
                        const existing = needNewChat().chatWith(mri)
                        if (existing) { window.composing = false; backend.selectChat(existing, name); return }
                        window.composing = true
                        Qt.callLater(() => { needNewChat().picked = [{ id: mri, name: name }] })
                        return
                    }
                    window.composing = false; backend.openChatWith(mri.replace("8:orgid:", ""), name)
                }
                // (the person's 1:1 chat may already be the open one: its id then
                // doesn't change, so act on it at once)
                onStartCall: (mri, name, video) => {
                    rail.current = "chat"; window.composing = false
                    if (window.isOpenChatWith(mri)) { if (video) backend.startVideoCall(); else backend.startCall(); return }
                    window.pendingCall = video ? "video" : "audio"
                    // Someone on Teams free, or anyone from a personal account: the
                    // call goes in their chat thread (made first when there's none),
                    // not a 1:1 id built from the two MRIs.
                    if (Mri.isConsumer(mri) || backend.personalAccount) {
                        const existing = needNewChat().chatWith(mri)
                        if (existing) backend.selectChat(existing, name); else { window.newChatAsked = null; backend.startExternalChat(mri, name) }
                        return
                    }
                    backend.openChatWith(mri.replace("8:orgid:", ""), name)
                }
                onQuickMessage: (mri, name, text) => {
                    if (window.isOpenChatWith(mri)) { backend.sendQuickMessage(mri, text); return }
                    window.pendingQuickMessage = text; backend.openChatWith(mri.replace("8:orgid:", ""), name)
                }
            }
        }
    }
    readonly property var profileCard: profileCardHolder.item
    function needProfileCard() { return profileCardHolder.get() }
    Connections { target: backend; function onProfileRequested(mri) { needProfileCard().show(mri) } }
    // The compact card hovering a picture or name opens.
    HoverCard {
        id: hoverCard
        fullCard: profileCard
        // (Its lines come from the full card's helpers: made as it shows.)
        onAboutToShow: window.needProfileCard()
        onStartChat: (mri, name) => needProfileCard().startChat(mri, name)
        onStartCall: (mri, name, video) => needProfileCard().startCall(mri, name, video)
        onQuickMessage: (mri, name, text) => needProfileCard().quickMessage(mri, name, text)
        Component.onCompleted: theme.hoverCard = hoverCard
    }
    // Started from a profile card: call or send once the 1:1 chat is open.
    property string pendingCall: ""
    property string pendingQuickMessage: ""
    Connections {
        target: backend
        function onCurrentChatIdChanged() {
            if (!backend.currentChatId) return
            if (window.pendingCall) { const v = window.pendingCall === "video"; window.pendingCall = ""; Qt.callLater(() => v ? backend.startVideoCall() : backend.startCall()) }
            if (window.pendingQuickMessage) { const t = window.pendingQuickMessage; window.pendingQuickMessage = ""; Qt.callLater(() => backend.sendMessage(t)) }
        }
    }
    // Settings ▸ Notifications ▸ Flash taskbar when notifications are received.
    Connections { target: backend; function onFlashRequested() { if (!window.active) window.alert(0) } }
    property bool dndBanner: false
    // Which of the two banners came last.
    property string bannerOrder: ""
    onDndBannerChanged: if (dndBanner) bannerOrder = "dnd"
    onNoteBannerChanged: if (noteBanner) bannerOrder = "note"
    readonly property string myAvailability: titleBar.presence
    onMyAvailabilityChanged: {
        const dnd = myAvailability.toLowerCase() === "donotdisturb"
        if (dnd !== (bannerAvailability.toLowerCase() === "donotdisturb")) dndBanner = dnd
        bannerAvailability = myAvailability
    }
    // Teams' other presence banner ("presence-statusmessage-banner"): when
    // your status message changes and it is pinned ("Show when people
    // message me"), "Your status message is showing in chat and channels
    // when people message or @mention you[ until {time}]."; no action;
    // dismissed when the message stops being pinned.
    property bool noteBanner: false
    property string noteBannerText: ""
    property string lastNoteKey: ""
    readonly property var myNote: backend.myNoteJson ? JSON.parse(backend.myNoteJson) : null
    onMyNoteChanged: {
        const n = myNote || {}
        const key = (n.html || n.text || "") + "|" + (n.expiry || "")
        if (key === lastNoteKey) return
        lastNoteKey = key
        if ((n.text || n.html) && n.pinned) {
            const end = n.expiry ? new Date(n.expiry) : null
            noteBannerText = !end || end.getFullYear() >= 9999
                ? qsTr("Your status message is showing in chat and channels when people message or @mention you.")
                : qsTr("Your status message is showing in chat and channels when people message or @mention you until %1.").arg(theme.dateTime(end))
            noteBanner = true
        } else noteBanner = false
    }
    // Teams' threads-layout channel banner (its ThreadedChannelInfoBanner):
    // in a threads channel's main view, "A channel owner set this channel
    // to a threads layout." and "Learn how threads work", 4rem tall, until
    // dismissed on this device or until you've sent there (the service's
    // ThreadedChannelInteraction).
    readonly property var espActions: backend.espActionsJson ? JSON.parse(backend.espActionsJson) : null
    property bool threadsBannerDismissed: backend.setting("threadedChannelLearnMoreBannerDismissed") !== ""
    readonly property bool threadsBanner: rail.current === "chat" && conversation.visible && conversation.threadsLayout
        && !threadsBannerDismissed && !!espActions && espActions.indexOf("ThreadedChannelInteraction") < 0
    // Teams' live meeting join bar (LiveMeetingStatusBar, Settings ▸
    // Notifications ▸ Show meeting join bar): scheduled meetings that
    // started, while you aren't in them, until 5 minutes after their end.
    // As measured in Teams desktop on winpc (2026-11-17): the brand-tinted
    // bar (colorBrandBackground2, a colorBrandStroke2 bottom edge), Video
    // filled and the text in colorBrandForeground1, and one action: Join for
    // one meeting, "View meetings" (the "Live meetings" dialog) for several.
    property var liveMeetingsDismissed: []
    property date liveNow: new Date()
    Timer { interval: 30000; running: backend.liveMeetingsJson.length > 2; repeat: true; onTriggered: window.liveNow = new Date() }
    readonly property var liveMeetings: (backend.liveMeetingsJson ? JSON.parse(backend.liveMeetingsJson) : []).filter(m =>
        window.liveMeetingsDismissed.indexOf(m.callId) < 0
        && !(backend.callState !== "" && backend.callThreadId === m.threadId)
        && (!m.end || window.liveNow < new Date(new Date(m.end).getTime() + 5 * 60000)))
    Connections {
        target: backend
        function onPrejoinRequested(url, title) { needPreJoin().openFor(url, title, "", "") }
    }
    // Teams' work location banners (TASK-0249; its PlacesAutoDetectLocation
    // BannersJob, shown only with ECS places.enableAutoDetectLocationBanners,
    // off in Teams' bundled config): intent "Location" (the info bar's
    // colours, LocationLive filled), ranked under live meetings and above
    // the DND and status message banners.
    // - "deviceHome" (places-device-home-banner): a wired check-out on a
    //   device with no stationary building. "Your work location was cleared
    //   because your device is no longer connected to Wi-Fi." / "If this is
    //   a stationary device, set a permanent location to prevent this.",
    //   the link "Open settings" (Stationary device location, the checked-in
    //   building suggested) and the button "Don't show again"; both end it
    //   for good. At most adlDeviceHomeBannerMaxShows (3) times, once a day,
    //   adlDeviceHomeBannerCooldownDays (0) apart; gone after
    //   adlDeviceHomeBannerAutoDismissSec (600 s). Teams keeps that state
    //   with the device's client preferences (deviceHomeBannerState).
    // - "firstRun" (places-auto-location-first-run-banner): an office network
    //   while your automatic work location was never set. "Looks like you
    //   recently connected to the office network." / "Skip the guesswork —
    //   set your work location automatically so coworkers know you're in."
    //   (enableADLBannerAltStr: "Make it easier to know who's in — …"), the
    //   link "Tell me more" (the "Why set my work location automatically?"
    //   dialog) and the button "Set my location automatically"; shown once
    //   (placesSettings.autoLocationFirstRunBannerLastIncrementDate), gone
    //   after autoDetectLocationFREBannerTimeoutInSeconds (43200 s). Closing
    //   it, the button and the dialog's answers set
    //   autoLocationFirstEngagement FIRST_RUN; the button and the dialog's
    //   "Set my location automatically" also turn the switch on, which
    //   checks you in on this network, and toast "Automatically setting your
    //   location has been enabled." with Settings (Teams' enableWifiInfo).
    property var wlBanner: null
    function ecsNumber(ns, key, dflt) { const v = backend.ecsSetting(ns, key); const n = parseFloat(v); return v === "" || isNaN(n) ? dflt : n }
    function wlDeviceHomeState() { try { return JSON.parse(backend.setting("placesDeviceHomeBannerState") || "{}") } catch (e) { return {} } }
    function setWlDeviceHomeState(patch) { backend.setSetting("placesDeviceHomeBannerState", JSON.stringify(Object.assign(wlDeviceHomeState(), patch))) }
    function showWlBanner(b, seconds) {
        window.wlBanner = b
        wlBannerTimer.interval = seconds * 1000
        wlBannerTimer.restart()
    }
    // Ended by time: no answer is kept (Teams' autoDismissAction).
    Timer { id: wlBannerTimer; onTriggered: window.wlBanner = null }
    Connections {
        target: backend
        function onWorkLocationBanner(kind, json) {
            let d = {}
            try { d = JSON.parse(json) } catch (e) {}
            const on = backend.ecsSetting("places", "enableAutoDetectLocationBanners") === "true"
            console.warn("WORKLOC banner event", kind, json, "banners", on)
            if (!on) return
            if (kind === "deviceHome") {
                // Teams' Hh: eligibility from the banner's state.
                const st = window.wlDeviceHomeState()
                const max = window.ecsNumber("places", "adlDeviceHomeBannerMaxShows", 3)
                const cooldown = window.ecsNumber("places", "adlDeviceHomeBannerCooldownDays", 0)
                if (max === 0 || st.dismissalAction || (st.showCount || 0) >= max) { console.warn("WORKLOC device home banner not eligible", JSON.stringify(st)); return }
                if (st.lastShownAt) {
                    const s = new Date(st.lastShownAt), n = new Date()
                    if (s.getFullYear() === n.getFullYear() && s.getMonth() === n.getMonth() && s.getDate() === n.getDate()) { console.warn("WORKLOC device home banner already shown today"); return }
                    if (cooldown > 0 && Math.floor((n.getTime() - s.getTime()) / 86400000) < cooldown) return
                }
                window.setWlDeviceHomeState({ showCount: (st.showCount || 0) + 1, lastShownAt: Date.now() })
                window.showWlBanner({ kind: "deviceHome", placeId: d.placeId || "" }, window.ecsNumber("places", "adlDeviceHomeBannerAutoDismissSec", 600))
            } else if (kind === "firstRun") {
                // Teams' wh: the banner counts as seen once it shows.
                backend.changeSetting("prop", "placesSettings", JSON.stringify({ autoLocationFirstRunBannerLastIncrementDate: Date.now() }))
                window.showWlBanner({ kind: "firstRun" }, window.ecsNumber("places", "autoDetectLocationFREBannerTimeoutInSeconds", 43200))
            }
        }
    }
    function wlFirstEngagement() {
        backend.changeSetting("prop", "placesSettings", JSON.stringify({ autoLocationFirstEngagement: "FIRST_RUN" }))
    }
    // Teams' attemptAutoDetectLocationOptIn from the first-run banner or its
    // dialog: FIRST_RUN, the switch on, then the toast.
    function wlOptIn() {
        window.wlBanner = null
        backend.changeSetting("prop", "placesSettings", JSON.stringify({ autoLocationFirstEngagement: "FIRST_RUN", autoUpdateLocationPreference: "Enabled" }))
        window.showToast({ text: qsTr("Automatically setting your location has been enabled."), intent: "success", action: qsTr("Settings"), duration: 7000,
                           onAction: () => window.launchSettings("privacy") })
    }
    function wlBannerLink() {
        const b = window.wlBanner
        window.wlBanner = null
        if (!b) return
        if (b.kind === "deviceHome") {
            window.setWlDeviceHomeState({ dismissalAction: "OPEN_SETTINGS" })
            window.launchSettings("privacy_device_home_building_settings", b.placeId ? { suggestedBuildingId: b.placeId } : {})
        } else {
            wlLearnMore.answered = false
            wlLearnMore.open()
        }
    }
    function wlBannerAction() {
        const b = window.wlBanner
        if (!b) return
        if (b.kind === "deviceHome") { window.wlBanner = null; window.setWlDeviceHomeState({ dismissalAction: "DONT_SHOW_AGAIN" }) }
        else window.wlOptIn()
    }
    function wlBannerClose() {
        const b = window.wlBanner
        window.wlBanner = null
        if (b && b.kind === "firstRun") window.wlFirstEngagement()
    }
    // "Tell me more": Teams' dialog as from the banner (the switch is off).
    AutoLocationDialog {
        id: wlLearnMore
        property bool answered: false
        settingOn: false
        onTurnOn: { answered = true; window.wlOptIn() }
        onClosed: Qt.callLater(() => { if (!wlLearnMore.answered) { wlLearnMore.answered = true; window.wlFirstEngagement() } })
    }
    Rectangle {
        id: appBanner
        anchors { top: titleBar.bottom; left: parent.left; right: parent.right }
        // The newest banner shows (Teams' shell keeps one at a time); a
        // meeting that started shows first.
        // Your call on another device first (OtherDeviceBanner).
        readonly property string kind: otherDeviceBar.shown ? "device" : window.liveMeetings.length ? "live" : window.wlBanner ? "wl" : window.dndBanner && (!window.noteBanner || window.bannerOrder === "dnd") ? "dnd" : window.noteBanner ? "note" : window.threadsBanner ? "threads" : ""
        readonly property bool shown: kind !== "" && backend.hasCredentials
        // A work location banner's text wraps (Teams' banner keeps
        // white-space normal over a 36 px minimum).
        height: shown ? (kind === "threads" ? 64 : kind === "wl" ? Math.max(36, bannerText.height + 16) : 36) : 0
        OtherDeviceBanner { id: otherDeviceBar; z: 2; width: parent.width }
        visible: shown
        color: kind === "live" ? theme.pick("#E8EBFA", "#2F2F4A", "#000000") : theme.pick("#F5F5F5", "#292929", "#000000")
        z: 9
        Rectangle { visible: appBanner.kind === "live"; anchors.bottom: parent.bottom; width: parent.width; height: 0.67; color: theme.pick("#C5CBFA", "#3D3E78", "#FFFFFF") }
        FluentIcon { visible: appBanner.kind !== "device"; x: 12; anchors.verticalCenter: parent.verticalCenter; name: appBanner.kind === "live" ? "video-20-filled" : appBanner.kind === "wl" ? "location-live-20-filled" : "info-20-filled"; size: 20; color: appBanner.kind === "live" ? theme.brandForeground1 : theme.textSecondary }
        Text {
            id: bannerText
            visible: appBanner.kind !== "device"
            x: 40; anchors.verticalCenter: parent.verticalCenter
            width: bannerAction.x - 12 - x; elide: appBanner.kind === "wl" ? Text.ElideNone : Text.ElideRight
            wrapMode: appBanner.kind === "wl" ? Text.Wrap : Text.NoWrap
            textFormat: appBanner.kind === "threads" || appBanner.kind === "wl" ? Text.RichText : Text.PlainText
            text: appBanner.kind === "live" ? (window.liveMeetings.length > 1 ? qsTr("Meetings Started: %1 +%2").arg(window.liveMeetings[0].subject).arg(window.liveMeetings.length - 1) : qsTr("Meeting Started: %1").arg(window.liveMeetings[0].subject))
                : appBanner.kind === "note" ? window.noteBannerText
                : appBanner.kind === "wl" ? appBanner.wlRich
                : appBanner.kind === "threads" ? qsTr("A channel owner set this channel to a threads layout.") + " <a href=\"https://go.microsoft.com/fwlink/?linkid=2311967\" style=\"text-decoration:none; color:" + theme.brandForeground1 + "\">" + qsTr("Learn how threads work") + "</a>"
                : qsTr("Your status is set to do not disturb. You'll only get notifications for urgent messages and from your priority contacts.")
            font.family: theme.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: appBanner.kind === "live" ? theme.brandForeground1 : theme.text
            onLinkActivated: url => { if (url === "wl:link") window.wlBannerLink(); else backend.openExternal(url) }
            HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
        }
        // The work location banner's body as Teams' message bar lays it
        // out: the title (semibold, a space after it), the text, then the
        // link 4 px on.
        readonly property bool wlFirstRun: !!window.wlBanner && window.wlBanner.kind === "firstRun"
        readonly property string wlRich: {
            if (!window.wlBanner) return ""
            const esc = t => theme.esc(t)
            const title = wlFirstRun ? qsTr("Looks like you recently connected to the office network.")
                : qsTr("Your work location was cleared because your device is no longer connected to Wi-Fi.")
            const body = !wlFirstRun ? qsTr("If this is a stationary device, set a permanent location to prevent this.")
                : backend.ecsSetting("places", "enableADLBannerAltStr") === "true"
                    ? qsTr("Make it easier to know who's in — set your location automatically when you're at work.")
                    : qsTr("Skip the guesswork — set your work location automatically so coworkers know you're in.")
            const link = wlFirstRun ? qsTr("Tell me more") : qsTr("Open settings")
            return "<span style=\"font-weight:600\">" + esc(title) + "</span> " + esc(body)
                + "&nbsp;<a href=\"wl:link\" style=\"text-decoration:none; color:" + theme.brandLink + "\">" + esc(link) + "</a>"
        }
        Rectangle {
            id: bannerAction
            visible: appBanner.kind === "dnd" || appBanner.kind === "live" || appBanner.kind === "wl"
            anchors.right: bannerDismiss.left; anchors.rightMargin: visible ? 12 : 0; anchors.verticalCenter: parent.verticalCenter
            readonly property bool primary: appBanner.kind === "live" && window.liveMeetings.length === 1
            readonly property string label: appBanner.kind === "wl" ? (appBanner.wlFirstRun ? qsTr("Set my location automatically") : qsTr("Don't show again"))
                : appBanner.kind !== "live" ? qsTr("Change settings") : primary ? qsTr("Join") : qsTr("View meetings")
            width: visible ? (primary ? 64 : bannerActionText.implicitWidth + 16) : 0; height: 23.3; radius: 4
            color: primary ? (bannerActionHover.hovered ? theme.brandHover : theme.brandFill) : bannerActionHover.hovered ? theme.menuHover : theme.surface
            border.color: primary ? "transparent" : theme.stroke; border.width: 0.67
            Text { id: bannerActionText; anchors.centerIn: parent; textFormat: Text.PlainText; text: bannerAction.label; font.family: theme.font; font.pixelSize: 12; color: theme.onFill(bannerAction, bannerAction.primary ? "white" : theme.text) }
            HoverHandler { id: bannerActionHover; cursorShape: Qt.PointingHandCursor }
            TapHandler {
                onTapped: {
                    if (bannerAction.primary) { const m = window.liveMeetings[0]; needPreJoin().openFor(m.joinUrl, m.subject, m.start || "", m.end || ""); return }
                    if (appBanner.kind === "live") { liveMeetingsDialog.open(); return }
                    if (appBanner.kind === "wl") { window.wlBannerAction(); return }
                    // Teams' DND banner: Privacy › Manage priority access.
                    window.launchSettings("privacy_manage_priority_access")
                }
            }
            Accessible.role: Accessible.Button
            Accessible.name: bannerAction.label
        }
        Rectangle {
            id: bannerDismiss
            visible: appBanner.kind !== "device"
            anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
            width: 24; height: 23.3; radius: 4
            color: bannerDismissHover.hovered ? theme.menuHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: theme.onFill(bannerDismiss, theme.textStrong) }
            HoverHandler { id: bannerDismissHover; cursorShape: Qt.PointingHandCursor }
            TapHandler {
                onTapped: {
                    if (appBanner.kind === "note") window.noteBanner = false
                    else if (appBanner.kind === "threads") { backend.setSetting("threadedChannelLearnMoreBannerDismissed", new Date().toISOString()); window.threadsBannerDismissed = true }
                    else if (appBanner.kind === "live") window.liveMeetingsDismissed = window.liveMeetingsDismissed.concat(window.liveMeetings.map(m => m.callId))
                    else if (appBanner.kind === "wl") window.wlBannerClose()
                    else window.dndBanner = false
                }
            }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Dismiss")
        }
    }

    LiveMeetingsDialog {
        id: liveMeetingsDialog
        meetings: window.liveMeetings
        onJoinMeeting: m => needPreJoin().openFor(m.joinUrl, m.subject, m.start || "", m.end || "")
        onOpenChat: m => { rail.current = "chat"; backend.openFromNotification(m.threadId, m.subject) }
        onMeetingsChanged: if (visible && meetings.length < 2) close()
    }

    // The browser sign-in's silent renewal (Teams on the web's MSAL does the
    // same in a hidden frame): at start, then every 12 hours, well inside
    // its refresh token's 24 hours.
    // (The view is made for each renewal and closed 5 s after it ends: an
    // idle app keeps no web page and no renderer process; TASK-0492.)
    Loader {
        id: renewView
        visible: false
        width: 1; height: 1
        // (Set, not bound: making it inside its own binding was a binding
        // loop.)
        active: false
        Component.onCompleted: if (backend.renewPage) active = true
        Connections {
            target: backend
            function onRenewPageChanged() { if (backend.renewPage) { renewDone.stop(); renewView.active = true } else if (renewView.active) renewDone.restart() }
        }
        Timer { id: renewDone; interval: 5000; onTriggered: if (!backend.renewPage) renewView.active = false }
        sourceComponent: WebEngineView {
            // The shared profile exists once everything is complete (WebApp).
            property bool ready: false
            Component.onCompleted: { profile = webAppsProfile.shared(); ready = true }
            url: ready && backend.renewPage ? backend.renewPage : "about:blank"
            // As SignIn.qml: only the page itself answers the renewal; a
            // frame going to the return address is refused (sign_in_nav.mjs).
            onNavigationRequested: req => {
                if (SignInNav.navigation(req.url.toString(), req.isMainFrame,
                                         u => backend.signInReturnAddress(u),
                                         u => backend.signInNavigated(u, true)) === "reject")
                    req.reject()
            }
            onPermissionRequested: p => p.deny()
        }
    }
    // The browser sign-in's web view renewal, once its refresh token is
    // within an hour of its end (until then the HTTPS refresh renews the
    // tokens without a web view; TASK-0492). Checked against the clock, so
    // a suspend doesn't skip it.
    Timer {
        interval: 10 * 60 * 1000; repeat: true
        running: backend.hasCredentials
        onTriggered: backend.renewSignInIfDue()
    }
    // Sign-in (its web view is only made when nobody is signed in;
    // TASK-0505). (Not before the backend's start has read the stored
    // credentials: until then nobody seems signed in, and the view, with
    // its web page and renderer, was made at every start; TASK-0492.)
    LazyView {
        property bool started: false
        Component.onCompleted: Qt.callLater(() => started = true)
        shown: started && !backend.hasCredentials
        // (Shown once made: what it does on showing runs as before.)
        visible: status === Loader.Ready && shown
        anchors { top: appBanner.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
        z: 5
        sourceComponent: Component {
            SignIn {
                page: backend.signInPage
                webProfile: webAppsProfile
                busy: backend.busy
                error: backend.statusText
                onSignIn: backend.beginSignIn()
            }
        }
    }
    // A second personal account signed in: Teams' "Multiple personal
    // accounts aren't supported in Teams yet." (the sign-in is dropped).
    PersonalRefusedDialog {
        id: personalRefused
        readonly property string info: backend.personalRefused
        onInfoChanged: if (info) { try { account = JSON.parse(info) } catch (e) { account = {} } open() }
        onAnswered: openWeb => backend.dismissPersonalRefused(openWeb)
    }

    AppRail {
        id: rail
        anchors { top: appBanner.bottom; bottom: parent.bottom; left: parent.left }
        // Teams for personal use's own bar (Chat, Copilot, Communities,
        // Activity …) and its Upgrade button over the other-accounts hub.
        personal: backend.personalAccount
        upgradeShown: backend.ecsSetting("core", "isPremiumButtonInAppBarEnabled") !== "false"
        bottomReserve: mtmaHub.visible ? mtmaHub.height : 0
        hubPinned: mtmaHub.pinned.length
        onUpgradeRequested: window.openPlans(true)
        // View more apps' Search in Store: the Store's search for the text.
        onStoreSearchRequested: query => { window.needStore().showSearch(query); rail.pick("add") }
        showNames: window.appBarNames
        autoCollapse: window.appBarAutoCollapse
        split: window.splitView && !backend.personalAccount
        collabPane: window.collabPane
        onCollabPicked: pane => window.openCollab(pane)
        leaveGuard: go => window.leaving(go)
        // The app bar menu (TileContextMenu).
        onPopOutRequested: key => window.popOutApp(key)
        onAboutRequested: key => needAppDetails().show(rail.idOf(key))
        onShareRequested: key => needAppShare().start(rail.idOf(key))
        onBarChangeRequested: (appId, op, target) => backend.storeRequest("appBarChange", "appbar:change", JSON.stringify({ app: appId, op: op, target: target }))
        onUninstallRequested: (appId, name) => appUninstall.start(appId, name)
        onBlockBotRequested: (chatId, block) => backend.storeRequest("blockBotChat", "appbar:block", JSON.stringify({ chat: chatId, block: block }))
        onNewMessageRequested: inWindow => { chatList.draftsOpen = false; chatList.mentionsOpen = false; window.startNewChat(inWindow) }
        // Customize app bar: Settings ▸ Appearance at the App bar card
        // (Teams' openSettingPage settingId "app-bar-settings").
        onCustomizeRequested: { rail.current = "settings"; needSettings().showSetting("appearance", "app-bar-settings") }
        // Events' Pin / Unpin, kept in Teams' pinned apps.
        onPinRequested: (key, on) => {
            if (eventsView.item) { eventsView.item.setPinned(on); return }
            backend.eventsRequest("pin", "railpin", JSON.stringify({ on: on }))
            backend.setSetting("eventsAppPinned", on ? "true" : "false")
            rail.pinned = on ? ["events"] : []
        }
        // Teams' Chat badge (shared worker 26304 mvt/getSliceCount, read
        // 2026-11-29): the unread chats it lists (unmuted, not hidden or left
        // out, as breakout rooms' chats are), plus the quick views' unread
        // counts: in the combined list mentions and followed threads, in the
        // separate view's Chat the mentions in chats.
        noneChosen: !!window.teamPage && rail.current === "chat"
        // (By the layout, not the pane shown: browsing the separate Teams
        // app keeps the Chat badge as it is.)
        unreadChats: chatList.badgeChats + (window.splitView
            ? mentionsView.mentions.filter(m => m.unread && !(m.thread_id || "").endsWith("@thread.tacv2")).length
            : chatList.mentionsUnread + chatList.followedUnread)
        unreadActivity: backend.activityUnread
        // --view=<app> opens that rail app (for captures).
        Component.onCompleted: {
            const v = Qt.application.arguments.find(a => a.startsWith("--view="))
            if (v) current = v.substring(7)
            window.navRecord()
        }
        onCurrentChanged: {
            window.navRecord()
            if (current === "calls") backend.loadCalls()
            if (current === "activity") backend.markActivityRead()
            Qt.callLater(window.focusApp)
        }
    }
    // Switching apps moves the keyboard into the new app (Teams on the web,
    // 2026-11-29: Chat puts it on the chat list's open row, Calendar in its
    // grid, Activity on its first item, Calls in the dial box), so it's
    // never left in the app that's now hidden (or on the app bar). Where
    // the switch itself put it in the app (a meeting form's field, a
    // chat's message box) it stays.
    function appView(key) {
        const views = { chat: chatList, calendar: calendarHolder, calls: callsHolder, meet: meetHolder, activity: activityView,
                        settings: settingsHolder, search: searchHolder, add: storeHolder, onedrive: oneDriveHolder, office: officeView,
                        help: helpApp, events: eventsView, recaps: recapsView, "tfl-copilot": tflCopilot, "tfl-communities": tflCommunities,
                        people: backend.personalAccount ? personalPeople : peopleApp }
        let v = views[key] || null
        for (let i = 0; !v && i < hostedApps.count; i++) {
            const h = hostedApps.itemAt(i)
            if (h && h.modelData && h.modelData.key === key) v = h
        }
        // (A Loader's page, once loaded.)
        return v && v.item !== undefined ? (v.item || v) : v
    }
    function within(item, outer) { for (let p = item; p; p = p.parent) if (p === outer) return true; return false }
    function focusApp() {
        const v = window.appView(rail.current)
        const a = window.activeFocusItem
        const inContent = !!a && a.visible && a !== window.contentItem && !window.within(a, rail) && !window.within(a, titleBar)
        if (v && v.visible) { if (!inContent) v.forceActiveFocus(Qt.OtherFocusReason) }
        else if (a && !a.visible) window.contentItem.forceActiveFocus(Qt.OtherFocusReason)
    }

    /// Microsoft's Microsoft 365 plans page ("See all Microsoft 365
    /// plans" in Teams free's purchase dialog, fwlink 2360700 → the
    /// compare-all page View all benefits opens): where OST sends a
    /// personal account to buy, since it never buys in the app.
    readonly property string plansUrl: "https://go.microsoft.com/fwlink/?LinkId=2360700"
    /// Teams free's Upgrade: Settings ▸ Plans and upgrades, and (`buy`)
    /// the purchase offer Teams opens with it, in the browser.
    function openPlans(buy) {
        rail.current = "settings"
        needSettings().launchSection("plans")
        if (buy) backend.openExternal(window.plansUrl)
    }
    // Teams free's Copilot without a Microsoft 365 plan: its upsell page.
    Loader {
        id: tflCopilot
        property bool opened: false
        visible: rail.current === "tfl-copilot"
        onVisibleChanged: if (visible) opened = true
        active: opened
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: rail.right; right: parent.right }
        sourceComponent: CopilotUpsellView {
            onExplorePlans: backend.openExternal(window.plansUrl)
            onViewBenefits: backend.openExternal("https://www.microsoft.com/en-us/microsoft-365/buy/compare-all-microsoft-365-products")
            onRefreshRequested: backend.changeSetting("personal", "verify", "{}")
        }
    }
    // Teams free's Communities while it's retiring: its retirement page.
    Loader {
        id: tflCommunities
        property bool opened: false
        visible: rail.current === "tfl-communities"
        onVisibleChanged: if (visible) opened = true
        active: opened
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: rail.right; right: parent.right }
        sourceComponent: CommunitiesView {
            onLearnMore: backend.openExternal("https://go.microsoft.com/fwlink/?LinkId=2375512")
            onStartGroupChat: { rail.current = "chat"; window.startNewChat(false) }
        }
    }

    // Teams' "Activity in other accounts and orgs" at the bottom of the app
    // bar, once another account is signed in on this device.
    property var otherAccounts: []
    Timer {
        interval: 10000; running: backend.signedIn; repeat: true; triggeredOnStart: true
        // (Read again only when the device's accounts changed; TASK-0492.)
        property string stamp: ""
        onTriggered: {
            const st = backend.hubStamp()
            if (st === stamp) return
            stamp = st
            try { window.otherAccounts = JSON.parse(backend.otherAccountsJson()) } catch (e) { window.otherAccounts = [] }
        }
    }
    MtmaHub {
        id: mtmaHub
        visible: backend.signedIn && !rail.collapsed && window.otherAccounts.length > 0
        x: rail.x; z: 2
        anchors.bottom: rail.bottom
    }
    // This account's summary for the other accounts' hubs (Teams' hub
    // data, per account): the missed count as the app bar counts it, and
    // its unread activity and recent chats, newest first.
    Timer {
        id: hubPublisher
        property string last: ""
        interval: 3000; running: backend.signedIn
        onTriggered: {
            const acts = (backend.activityJson ? JSON.parse(backend.activityJson) : []).filter(a => a.unread).map(a => ({
                kind: "activity", activity: a.kind, id: a.id, time: a.time, title: a.title, unread: true,
                subtitle: theme.activityPlace(a.context) + (a.channel ? " > " + a.channel : ""),
                thread: a.thread_id || "", actorName: a.actor_name || "", actorOid: (a.actor_mri || "").startsWith("8:orgid:") ? a.actor_mri.slice(8) : "",
                avatarName: a.actor_name || a.title, photoId: (a.actor_mri || "").startsWith("8:orgid:") ? a.actor_mri.slice(8) : "", emoji: a.emoji || "",
                channel: (a.thread_id || "").endsWith("@thread.tacv2") }))
            const me = backend.userName
            const chats = chatList.chats.filter(c => !c.hidden && !c.unlisted && !c.empty && c.time).map(c => ({
                kind: "chat", id: c.id, time: c.time, title: c.name, unread: !!c.unread && !c.muted,
                subtitle: c.preview ? (c.sender && c.sender === me ? qsTr("You: %1").arg(c.preview) : c.preview) : "",
                meeting: !!c.meeting, group: !!c.isGroup, avatarName: c.name,
                photoId: (c.peerMri || "").startsWith("8:orgid:") && !c.isGroup ? c.peerMri.slice(8) : "" }))
            const items = acts.concat(chats).sort((a, b) => new Date(b.time) - new Date(a.time)).slice(0, 40)
            const missed = chatList.chats.filter(c => c.unread && !c.muted).length + backend.activityUnread
            // (written only when it changed; "updated" is when it last did)
            const body = JSON.stringify({ missed: missed, items: items })
            if (body !== hubPublisher.last) { hubPublisher.last = body; backend.publishHub(JSON.stringify({ missed: missed, items: items, updated: new Date().toISOString() })) }
        }
    }
    Connections { target: backend; function onActivityJsonChanged() { hubPublisher.restart() } function onChatsJsonChanged() { hubPublisher.restart() } function onSignedInChanged() { hubPublisher.restart() } }
    // Another account's hub picked one of this account's chats (or a
    // missed caller's Call / Chat).
    Connections {
        target: backend
        function onOpenChatRequested(thread, name) {
            rail.current = "chat"
            if (thread.startsWith("chatwith:")) backend.openChatWith(thread.slice(9), name)
            else if (thread.startsWith("callback:")) { window.callAfterOpen = true; backend.openChatWith(thread.slice(9), name) }
            else {
                const c = chatList.chats.find(c => c.id === thread)
                backend.selectChat(thread, c ? c.name : name)
            }
        }
    }

    /// Whether a chat is a group chat: a thread's (or a meeting's), unless
    /// the chat list knows it as a one-on-one (a 19:uni01_…@thread.v2 chat
    /// a Teams free user started: productThreadType OneToOneChat).
    function chatIsGroup(id) {
        if (!(id.endsWith("@thread.v2") || id.indexOf("meeting_") >= 0)) return false
        const c = chatList.chats.find(c => c.id === id)
        return !c || c.isGroup !== false
    }
    property bool composing: Qt.application.arguments.indexOf("--new-chat") >= 0
    LazyView {
        id: newChatHolder
        shown: window.composing
        // (Shown once made: what it does on showing runs as before.)
        visible: status === Loader.Ready && (window.composing && rail.current === "chat")
        z: 3
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: chatList.right; right: parent.right }
        sourceComponent: Component {
            NewChat {
                id: newChatSelf
                people: backend.peopleJson ? JSON.parse(backend.peopleJson) : []
                suggested: backend.newChatPeopleJson ? JSON.parse(backend.newChatPeopleJson) : ({ query: "", items: [] })
                chats: chatList.chats
                myMri: backend.userMri
                myName: backend.userName
                onSearch: q => backend.newChatPeople(q)
                // One person you have a chat with: Teams shows that chat under the
                // To row; its own compose box sends there.
                onPreviewChat: (id, name) => { if (id && backend.currentChatId !== id) backend.selectChat(id, name) }
                onEmojiRequested: box => conversation.openEmojiFor(box)
                // The message goes from the chat's own compose box once it is open
                // (a new group chat: once it is made).
                onChosen: (oid, name, message) => {
                    window.composing = false
                    // Someone on Teams free you have no chat with yet: the chat is
                    // made with the first message (a thread, not a 1:1 id).
                    // (A personal account's chats are all made this way.)
                    if ((Mri.isConsumer(oid) || backend.personalAccount) && !newChatSelf.chatWith(oid)) {
                        if (!message) return
                        window.newGroupMessage = message
                        window.newChatAsked = { people: newChatSelf.picked.slice(), topic: "" }
                        backend.startExternalChat(oid, name)
                        return
                    }
                    const existing = Mri.isConsumer(oid) || backend.personalAccount ? newChatSelf.chatWith(oid) : ""
                    if (existing) backend.selectChat(existing, name)
                    else backend.openChatWith(oid, name)
                    if (message) window.sendFirstMessages(message)
                }
                onGroup: (oids, topic, message) => { window.composing = false; window.newGroupMessage = message; window.newChatAsked = { people: newChatSelf.picked.slice(), topic: topic }; backend.createGroupChat(oids, topic, "") }
                onScheduleMeetingWith: attendees => { window.composing = false; rail.current = "calendar"; needCalendar().newMeetingWith(attendees, "", "") }
                // A chat picked from the typed suggestions: Teams opens it.
                onOpenChat: (id, name) => { window.composing = false; backend.selectChat(id, name) }
                onCancelled: window.composing = false
            }
        }
    }
    readonly property var newChat: newChatHolder.item
    function needNewChat() { return newChatHolder.get() }
    /// A new group chat's first message, sent once the chat is made.
    property string newGroupMessage: ""
    /// Who the new chat form last asked a chat with: {people, topic}.
    property var newChatAsked: null
    /// Send a new chat's first message (NewChat.message()), or a JSON list
    /// of them (the messages a refused try kept), in order, from the open
    /// chat's compose box.
    function sendFirstMessages(json) {
        const m = JSON.parse(json)
        const list = Array.isArray(m) ? m : [m]
        if (!list.length) return
        const id = conversation.chatId
        // The first goes at once, as the form's message always has (the
        // chat's box takes it); any more wait their turn, behind any still
        // waiting for that chat.
        if (!(firstMessages.queues[id] || []).length) conversation.adoptAndSend(list.shift())
        if (!list.length) return
        const queues = Object.assign({}, firstMessages.queues)
        queues[id] = (queues[id] || []).concat(list)
        firstMessages.queues = queues
        firstMessages.restart()
    }
    // Each chat's kept first messages, sent one at a time: the next goes
    // once the one before is on its way (a recorded clip uploads first)
    // and the box holds nothing of yours (Conversation.sendKept), and only
    // into the chat they were written for (they wait while another chat is
    // open).
    Timer {
        id: firstMessages
        interval: 200; repeat: true
        triggeredOnStart: true
        property var queues: Object.create(null)
        onTriggered: {
            const id = conversation.chatId
            const q = (queues[id] || []).slice()
            if (q.length && conversation.sendKept(q[0])) {
                q.shift()
                const all = Object.assign({}, queues)
                if (q.length) all[id] = q; else delete all[id]
                queues = all
            }
            if (Object.keys(queues).length === 0) stop()
        }
    }
    Connections {
        target: backend
        // Teams free refused the chat: the form again, with the message
        // "Failed to send." (NewChat.refused), as teams.live.com shows it.
        function onNewChatRefused() {
            const asked = window.newChatAsked, message = window.newGroupMessage
            window.newGroupMessage = ""; window.newChatAsked = null
            // (Asked for elsewhere, a call from a profile card: said in a
            // toast.)
            if (!asked) { window.pendingCall = ""; window.showToast({ text: qsTr("Couldn't start a chat with this person."), intent: "error", duration: 8000 }); return }
            rail.current = "chat"
            window.composing = true
            Qt.callLater(() => needNewChat().showRefused(asked.people, asked.topic, message))
        }
        function onGroupChatCreated(id) {
            window.newChatAsked = null
            if (!window.newGroupMessage) return
            const m = JSON.parse(window.newGroupMessage)
            window.newGroupMessage = ""
            if (conversation.chatId !== id) { console.warn("NEWCHAT group message not sent: chat", id, "isn't open"); return }
            window.sendFirstMessages(JSON.stringify(m))
        }
    }

    /// Activity's open item is a missed call or voicemail: Calls beside it.
    readonly property bool activityCalls: rail.current === "activity" && activityView.selectedId.length > 0
        && (activityView.selectedKind === "missedCall" || activityView.selectedKind === "voicemail")
    // The Calls app, made when first opened (TASK-0492).
    LazyView {
        id: callsHolder
        shown: rail.current === "calls" || window.activityCalls
        // (Shown once made: what it does on showing runs as before.)
        visible: status === Loader.Ready && (rail.current === "calls" || window.activityCalls)
        anchors { top: appBanner.bottom; bottom: parent.bottom; left: window.activityCalls ? activityView.right : rail.right; right: parent.right }
        sourceComponent: Component {
            CallsView {
                id: callsViewSelf
                inActivity: window.activityCalls
                calls: backend.callsJson ? JSON.parse(backend.callsJson) : []
                people: backend.peopleJson ? JSON.parse(backend.peopleJson) : []
                myMri: backend.userMri
                presenceFor: mri => { const c = chatList.chats.find(c => c.peerMri === mri); return c ? (c.presence || "") : "" }
                isContact: mri => (peopleApp.all || []).some(c => (c.mri || "").toLowerCase() === String(mri).toLowerCase())
                onSearchPeople: q => backend.searchPeople(q)
                onToast: text => window.showToast({ text: text, intent: "success" })
                onToastError: text => window.showToast({ text: text, intent: "error" })
                onShowOrg: mri => { needProfileCard().show(mri); needProfileCard().tab = "organization" }
                onAddContact: p => peopleApp.addContactFor(p)
                // A group call's chat by its thread; a person's 1:1 chat.
                onOpenChat: (mri, name, thread, people) => {
                    if (thread) { rail.current = "chat"; window.composing = false; backend.selectChat(thread, name) }
                    else if (mri) callsView.openChatWith(mri, name)
                    else if (people && people.length) {
                        // A group call outside a chat: a new chat with its people.
                        rail.current = "chat"; window.composing = true
                        const picked = people.map(p => ({ id: p.mri.replace(/^8:orgid:/, ""), name: p.name }))
                        Qt.callLater(() => { needNewChat().picked = picked })
                    }
                }
                onStartCall: (mri, name, thread, video) => {
                    if (!thread) { needProfileCard().startCall(mri, name, video); return }
                    rail.current = "chat"; window.composing = false
                    if (backend.currentChatId === thread) { if (video) backend.startVideoCall(); else backend.startCall(); return }
                    window.pendingCall = video ? "video" : "audio"
                    backend.selectChat(thread, name)
                }
                // Teams sends it from Details and stays in Calls; the chat's compose
                // box and draft are left alone.
                onQuickMessage: (mri, name, thread, text) => backend.sendQuickMessage(thread || mri, text)
                onOpenSettings: id => window.launchSettings(id)
                onOpenChatWith: (mri, name) => {
                    const c = chatList.chats.find(c => c.peerMri === mri)
                    rail.current = "chat"
                    if (c) backend.selectChat(c.id, c.name)
                    else if ((mri || "").startsWith("8:orgid:")) backend.openChatWith(mri.slice(8), name)
                }
                // Call someone: open your 1:1 chat with them and place the call.
                onCallPerson: (oid, name) => {
                    if (!oid) return
                    rail.current = "chat"
                    window.callAfterOpen = true
                    backend.openChatWith(oid, name)
                }
            }
        }
    }
    readonly property var callsView: callsHolder.item
    function needCalls() { return callsHolder.get() }

    Connections {
        target: backend
        function onCalendarActionDone(op, result, error) {
            // An agent's meeting: the agent hears it was scheduled (Teams'
            // executeBotStatement {eventId, meetingStatus}).
            // (Which calendar asked: a Calendar window names itself.)
            const from = backend.calendarActionFrom
            if (op === "schedule" && window.agentMeetingPending && !from) {
                const p = window.agentMeetingPending
                window.agentMeetingPending = null
                if (!error) {
                    let r = {}
                    try { r = JSON.parse(result || "{}") } catch (e) {}
                    conversation.suggestedAction(p.m, { kind: "odsl", statement: p.e.st.raw, statementIndex: p.e.si, suggestedActionIndex: p.e.ai, result: { eventId: r.id || r.eventId || "", meetingStatus: "SCHEDULED" } })
                }
                return
            }
            if (op === "meetingLinks" || op === "meetLink") { if (meetView) meetView.actionDone(op, result, error); return }
            // The Calendar window's own actions are answered there (one from
            // a window closed since, nowhere); any other answer is the main
            // window's calendar's (calendar_place.mjs, TASK-0414).
            const cw = window.appWindows["calendar"]
            const to = CalPlace.route(from, cw ? cw.calendarKey : "")
            if (to === "window") { cw.calendarActionDone(op, result, error); return }
            if (to === "none") return
            // (Not made yet: nothing of it waits for an answer.)
            if (window.calendarView) window.calendarView.actionDone(op, result, error)
        }
    }
    // Teams for personal use's failed call (teams.live.com, 2026-11-29): the
    // content area turns #F5F5F5 with "Sorry, we couldn't connect you."
    // (24/32 semibold), "Something went wrong, you may need to call again
    // in order to reconnect." (14) and Try again (brand) / Dismiss, 96 x 32,
    // 8 apart, centred. A two-person group chat's Audio calls after its
    // first end this way (409/5704, research §16.4).
    Rectangle {
        id: callFailedPane
        property string chatId: ""
        property string kind: "ring"
        visible: false
        z: 50
        anchors { top: appBanner.bottom; bottom: parent.bottom; left: rail.right; right: parent.right }
        color: theme.pick("#F5F5F5", "#1F1F1F", "#000000")
        MouseArea { anchors.fill: parent; acceptedButtons: Qt.AllButtons; onWheel: w => w.accepted = true }
        Column {
            anchors.centerIn: parent
            spacing: 12
            Text { anchors.horizontalCenter: parent.horizontalCenter; text: qsTr("Sorry, we couldn't connect you."); font.family: theme.font; font.pixelSize: 24; font.weight: Font.DemiBold; color: theme.text }
            Text { anchors.horizontalCenter: parent.horizontalCenter; text: qsTr("Something went wrong, you may need to call again in order to reconnect."); font.family: theme.font; font.pixelSize: 14; color: theme.text }
            Item { width: 1; height: 16 }
            Row {
                anchors.horizontalCenter: parent.horizontalCenter
                spacing: 8
                Rectangle {
                    id: cfTry
                    width: Math.max(96, cfTryText.implicitWidth + 32); height: 32; radius: 4
                    color: cfTryHover.hovered ? theme.brandHover : theme.brandFill
                    Text { id: cfTryText; anchors.centerIn: parent; text: qsTr("Try again"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.onFill(cfTry, theme.textOnBrand) }
                    HoverHandler { id: cfTryHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: callFailedPane.retry() }
                    Accessible.role: Accessible.Button; Accessible.name: qsTr("Try again")
                }
                Rectangle {
                    width: Math.max(96, cfDisText.implicitWidth + 32); height: 32; radius: 4
                    color: cfDisHover.hovered ? theme.menuHover : theme.surface
                    border.color: theme.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 1
                    Text { id: cfDisText; anchors.centerIn: parent; text: qsTr("Dismiss"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.text }
                    HoverHandler { id: cfDisHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: callFailedPane.visible = false }
                    Accessible.role: Accessible.Button; Accessible.name: qsTr("Dismiss")
                }
            }
        }
        function retry() {
            visible = false
            const c = chatList.chats.find(c => c.id === chatId)
            if (c && backend.currentChatId !== c.id) backend.selectChat(c.id, c.name)
            if (kind === "join") backend.joinGroupCall(); else if (kind === "huddle") backend.meetNow(); else backend.startCall()
        }
        Connections {
            target: backend
            function onGroupCallFailed(chatId, kind, reason) {
                console.warn("CALLFAILED", chatId, kind, reason)
                callFailedPane.chatId = chatId; callFailedPane.kind = kind; callFailedPane.visible = true
            }
        }
    }
    // Teams for personal use's Meet app (TASK-0298).
    // Teams free's Meet app, made when first opened (TASK-0492).
    LazyView {
        id: meetHolder
        shown: rail.current === "meet"
        // (Shown once made: what it does on showing runs as before.)
        visible: status === Loader.Ready && (rail.current === "meet")
        anchors { top: appBanner.bottom; bottom: parent.bottom; left: rail.right; right: parent.right }
        sourceComponent: Component {
            MeetView {
                id: meetViewSelf
                myName: backend.userName
                meetingChats: chatList.chats.filter(c => c.meeting && c.isCreator).map(c => c.id)
                onCalendarAction: (op, args) => backend.calendarAction(op, args)
                onJoinLink: (url, title) => {
                    const m = /\/meet\/(\d+)(?:\?(?:.*&)?p=([^&#]*))?/.exec(url)
                    if (m) { window.linkJoinById = true; needCalendar().joinWithId(m[1], m[2] ? decodeURIComponent(m[2]) : "") }
                    else needCalendar().joinMeeting(url, title)
                }
                // (its failure is told, as a link's Join with an ID's is)
                onJoinWithId: (id, pass) => { window.linkJoinById = true; needCalendar().joinWithId(id, pass) }
                onScheduleMeeting: { rail.current = "calendar"; needCalendar().newMeeting() }
                // Calls: Teams free's recent 1:1 calls (the Calls app's history).
                calls: backend.callsJson ? JSON.parse(backend.callsJson) : []
                onLoadCalls: backend.loadCalls()
                onRemoveCall: id => backend.removeCall(id)
                onBlockPerson: mri => backend.contactsOp("tflBlock", JSON.stringify({ mri: mri, on: true }))
                // Call and Chat: the person's 1:1 chat (a personal account's is a
                // thread), then the call from it.
                onChatWith: (mri, name) => {
                    const c = chatList.chats.find(c => c.peerMri === mri)
                    rail.current = "chat"; window.composing = false
                    if (c) backend.selectChat(c.id, c.name)
                    // (a personal account's new chat with them, as the profile
                    // card's Chat starts it)
                    else needProfileCard().startChat(mri, name)
                }
                onCallPerson: (mri, name) => {
                    const c = chatList.chats.find(c => c.peerMri === mri)
                    if (!c) { needProfileCard().startCall(mri, name, false); return }
                    rail.current = "chat"; window.composing = false
                    if (backend.currentChatId === c.id) { backend.startCall(); return }
                    window.pendingCall = "audio"
                    backend.selectChat(c.id, c.name)
                }
                onToast: text => window.showToast({ text: text, intent: "success" })
            }
        }
    }
    readonly property var meetView: meetHolder.item
    function needMeet() { return meetHolder.get() }
    /// An agent's meeting being scheduled ({m, e}).
    property var agentMeetingPending: null
    // The Calendar app, made when it's first opened or asked for
    // (needCalendar()), or ahead of use once the app is idle (TASK-0505).
    LazyView {
        id: calendarHolder
        shown: rail.current === "calendar"
        // (Shown once made: what it does on showing runs as before.)
        visible: status === Loader.Ready && (shown)
        anchors { top: appBanner.bottom; bottom: parent.bottom; left: rail.right; right: parent.right }
        sourceComponent: Component {
            CalendarView {
                id: calendarSelf
                onUpgradeRequested: window.openPlans(true)
                onNewEventTemplate: key => eventsView.newFromTemplate(key)
                // A channel meeting's "+": Teams' Add a tab picker for the meeting
                // (ChannelMeetingSchedulingForm: its channel's apps and its team's,
                // the meeting apps first); the tab goes on the meeting's post.
                onAddMeetingTab: (home, teamId) => window.openMeetingTabPicker(home, calendarSelf)
                onUpdateMeetingTab: (t, home, team) => { tabConfig.meetingCalendar = calendarSelf; tabConfig.meetingTeamThread = team; tabConfig.startUpdate(t, home, "", false) }
                events: backend.calendarJson ? JSON.parse(backend.calendarJson) : []
                teams: backend.teamsJson ? JSON.parse(backend.teamsJson) : []
                people: backend.peopleJson ? JSON.parse(backend.peopleJson) : []
                me: ({ name: backend.userName, mail: backend.userMail, mri: backend.userMri })
                onCalendarAction: (op, args) => backend.calendarAction(op, args)
                onSearchPeople: q => backend.searchPeople(q)
                // Join with an ID: Teams' meeting link for the ID and passcode.
                onJoinWithId: (id, pass) => backend.calendarAction("joinById", JSON.stringify({ meetingId: id, passcode: pass }))
                onRangeChanged: (s, e) => backend.loadCalendar(s, e)
                onCreateEvent: (subject, s, e, who, teams) => backend.createEvent(subject, s, e, who, teams)
                onDeleteEvent: id => backend.deleteEvent(id)
                onUpdateEvent: (id, subject, s, e) => backend.updateEvent(id, subject, s, e)
                // Chat: the meeting's chat thread (from its join link).
                onOpenMeetingChat: (url, subject) => window.calendarMeetingChat(url, subject, backend.calendarJson ? JSON.parse(backend.calendarJson) : [])
                // Join: Teams' pre-join window first, then the meeting.
                onJoinMeeting: (url, subject) => window.calendarJoin(url, subject, backend.calendarJson ? JSON.parse(backend.calendarJson) : [])
                onStartMeetNow: (url, subject) => needPreJoin().openMeetNowLink(url, subject)
            }
        }
    }
    readonly property var calendarView: calendarHolder.item
    function needCalendar() { return calendarHolder.get() }
    // Views made on first use (TASK-0505; LazyView): the window opens
    // without them. The calendar (whose week Teams loads at start, and
    // which room mode and meeting links read) is made ahead of use in the
    // background once the chat list is in and the app has had a moment,
    // so Calendar opens as fast as before. The call and pre-join windows
    // are made when a call or a join starts (TASK-0492): kept ready at
    // idle they held 37 MB, and a call window made as the call starts is
    // made while the call connects.
    readonly property var lazyViews: ({ calendar: calendarHolder, settings: settingsHolder, callWindow: callWindowHolder,
                                        preJoin: preJoinHolder, newChat: newChatHolder, followedPost: followedPostHolder,
                                        activityPost: activityPostHolder, manageTeam: manageTeamHolder,
                                        store: storeHolder, manageChannel: manageChannelHolder })
    /// The lazy views made so far (the perf harness logs them).
    function lazyViewsMade() { return Object.keys(lazyViews).filter(k => lazyViews[k].active) }
    // Calendar, made ahead of use once the chat list is in: 3 s after it,
    // as one short pause, and only while the pointer has rested over the
    // window for 1.5 s, so the pause doesn't land on a click or a scroll
    // (TASK-0505, TASK-0518). --preload-log logs how long it took.
    property double pointerMovedAt: 0
    Component {
        id: pointerWatch
        HoverHandler { onPointChanged: window.pointerMovedAt = Date.now() }
    }
    Timer {
        id: lazyPreload
        interval: 3000
        repeat: true
        readonly property var views: [calendarHolder]
        property int next: 0
        // (--no-lazy-preload, test-harness builds: only first use makes them.)
        running: next < views.length && backend.signedIn && (chatList.chats.length > 0 || backend.roomMode) && Qt.application.arguments.indexOf("--no-lazy-preload") < 0
        // (On the window's content: a parent's hover handler sees the
        // pointer over every item in it.)
        Component.onCompleted: pointerWatch.createObject(window.contentItem)
        onTriggered: {
            interval = 400
            if (Date.now() - window.pointerMovedAt < 1500) return
            const ms = views[next].preload()
            if (Qt.application.arguments.indexOf("--preload-log") >= 0) console.warn("PRELOAD made", next, ms, "ms")
            next++
        }
    }
    /// A calendar's (the main window's or the Calendar window's) meeting
    /// chat: the chat thread from its join link, or its event's (`evs`, the
    /// calendar's events) for a personal meeting's teams.live.com/meet link,
    /// which doesn't name its chat.
    function calendarMeetingChat(url, subject, evs) {
        const m = /meetup-join\/([^/?]+)/.exec(url)
        const ev = m ? null : (evs || []).find(e => e.join_url === url && e.chat_id)
        const chat = m ? decodeURIComponent(m[1]) : ev ? ev.chat_id : ""
        if (!chat) return
        rail.current = "chat"
        backend.selectChat(chat, subject)
    }
    /// A calendar's Join: a meeting link, or a short link (/meet/<ID>?p=…;
    /// a personal meeting's is teams.live.com/meet/<ID>?p=…), opens Teams'
    /// pre-join window with the event's times (`evs`, the calendar's
    /// events); Join with an ID while the lobby holds you joins by the
    /// meeting's ID. Anything else opens outside.
    function calendarJoin(url, subject, evs) {
        if (url.indexOf("/l/meetup-join/") < 0 && !/^https:\/\/teams\.(microsoft|live)\.com\/meet\/\d+/.test(url)) { backend.openExternal(url); return }
        const ev = (evs || []).find(e => e.join_url === url)
        needPreJoin().openFor(url, subject, ev ? ev.start_utc : "", ev ? ev.end_utc : "")
    }

    // Apps not built yet: an honest placeholder instead of the chat.
    Rectangle {
        visible: ["chat", "calls", "calendar", "meet", "activity", "settings", "onedrive", "planner", "people", "onenote", "add", "whiteboard", "clipchamp", "shifts", "avatars", "office", "help", "communities", "search", "events", "tfl-copilot", "tfl-communities"].indexOf(rail.current) < 0
        anchors { top: appBanner.bottom; bottom: parent.bottom; left: rail.right; right: parent.right }
        color: theme.surface
        Text {
            anchors.centerIn: parent
            text: qsTr("This app isn't available in OST yet.")
            font.family: theme.font; font.pixelSize: theme.base
            color: theme.textSecondary
        }
    }
    // Teams' embedded web apps, created when first opened and kept (so
    // a whiteboard stays where you left it).
    // Whiteboard, Shifts and Clipchamp are the apps' personal pages in
    // Teams' app host (TeamsJS), as Teams opens them from the app bar
    // (docs/spec/app-host.md "Personal apps"): Whiteboard under Teams' app
    // header, Shifts and Clipchamp full screen.
    // A personal app in a window of its own (the app bar's Open in new
    // window), one per app.
    // Your personal apps for the app bar and View more apps (api::app_bar),
    // loaded once signed in and after each change.
    function loadAppBar() { backend.storeRequest("appBar", "appbar:load", "{}") }
    Timer { running: backend.hasCredentials; interval: 1500; onTriggered: window.loadAppBar() }
    Connections {
        target: backend
        function onStoreReply(id, json) {
            if (id.indexOf("appbar:") !== 0) return
            const r = JSON.parse(json || "{}")
            if (r.error) {
                if (id !== "appbar:load") window.showToast({ text: r.error, intent: "error" })
                return
            }
            if (id === "appbar:uninstall") { window.loadAppBar(); return }
            if (id === "appbar:block") { const b = Object.assign({}, rail.botBlocks); b[r.chat] = r.blocked; rail.botBlocks = b; return }
            if (r.apps) rail.barApps = r.apps
        }
    }
    // Uninstall: Teams' "Remove {app}" question (420 wide), then your
    // personal app goes (`DELETE {mt}/beta/users/apps/entitlements/{app}`).
    ConfirmDialog {
        id: appUninstall
        property string appId: ""
        dialogWidth: 420
        function start(id, name) {
            appId = id
            title = qsTr("Remove %1").arg(name)
            body = qsTr("Are you sure you want to remove %1?").arg(name)
            open()
        }
        confirmText: qsTr("Remove")
        onConfirmed: {
            const key = rail.keyOf(appUninstall.appId)
            if (rail.current === key) rail.current = "chat"
            backend.storeRequest("uninstall", "appbar:uninstall", JSON.stringify({ app: appUninstall.appId, thread: "" }))
        }
    }
    property var appWindows: ({})
    /// Teams' own app (Chat, Teams, Activity, Calls, Events) in a window of
    /// its own (CoreAppWindow); what it opens elsewhere comes back here.
    function popOutCore(key) {
        const open = window.appWindows[key]
        if (open) { open.show(); open.raise(); open.requestActivate(); return open }
        const c = Qt.createComponent("CoreAppWindow.qml")
        if (c.status !== Component.Ready) { console.warn("CoreAppWindow", c.errorString()); return null }
        const w = c.createObject(null, { app: key, appName: rail.coreLabels[key] || key, splitView: window.splitView })
        // The list's quick views as the main window's (Mentions when there
        // are any, Drafts when there are any).
        w.hasMentions = Qt.binding(() => mentionsView.mentions.length > 0)
        w.mentionsUnread = Qt.binding(() => mentionsView.mentions.filter(m => m.unread).length)
        w.showCopilot = Qt.binding(() => window.copilotInChatList)
        w.newChatInWindow = Qt.binding(() => window.newChatInWindow)
        w.copilotOn = Qt.binding(() => window.copilotInstalled)
        // Teams' Chat window opens on the chat you were in (OST: the main
        // window's chat, when it is one the window lists).
        const cur = backend.currentChatId || "", isCh = cur.endsWith("@thread.tacv2")
        if (cur && (key === "teams" ? isCh : key === "chat" && (!window.splitView || !isCh))) w.showChat(cur, backend.currentChatName)
        const all = Object.assign({}, window.appWindows); all[key] = w; window.appWindows = all
        w.openInMain.connect((kind, d) => {
            window.raise(); window.requestActivate()
            if (kind === "toast") { window.showToast(d); return }
            if (kind === "calendar") { rail.current = "calendar"; return }
            // The Calendar window's: a meeting's pre-join, Meet now's, the
            // meeting's chat, Upgrade, an event template, a channel
            // meeting's tabs (TASK-0414).
            if (kind === "joinMeeting") { window.calendarJoin(d.url, d.subject, d.events); return }
            if (kind === "meetNowLink") { needPreJoin().openMeetNowLink(d.url, d.subject); return }
            if (kind === "meetingChat") { window.calendarMeetingChat(d.url, d.subject, d.events); return }
            if (kind === "plans") { window.openPlans(true); return }
            if (kind === "eventTemplate") { eventsView.newFromTemplate(d.key); return }
            if (kind === "meetingTabPicker") { window.openMeetingTabPicker(d.home, w.calendar); return }
            if (kind === "meetingTabUpdate") { tabConfig.meetingCalendar = w.calendar; tabConfig.meetingTeamThread = d.team; tabConfig.startUpdate(d.tab, d.home, "", false); return }
            if (kind === "notificationSettings") { window.launchSettings("notifications"); return }
            // Settings at a section (Teams' launchSection id), e.g. the
            // Calls window's More Settings or Device settings.
            if (kind === "settings") { window.launchSettings(d.id); return }
            // A missed call or voicemail from the Activity window: Calls,
            // its History on Missed / Voicemail.
            if (kind === "callsHistory") { rail.current = "calls"; needCalls().showFilter(d.filter); return }
            if (kind === "joinEvent") { needPreJoin().openFor(d.url, d.title, d.start, d.end); return }
            if (kind === "chatWindow") { window.openChatWindow(d.id, d.name, d.photo, d.presence); return }
            if (kind === "tabPicker") { tabPicker.showTabs(d.id, d.kind, d.team); return }
            if (kind === "appDetails") { needAppDetails().show(d.id, d.conversation ? { id: d.conversation, channel: !!d.channel } : null); return }
            if (kind === "store") { rail.current = "add"; return }
            if (kind === "manageApps") { window.manageConversationApps(!!d.channel); return }
            if (kind === "copilot") { rail.current = "chat"; chatList.openCopilot(); return }
            if (kind === "mentions") { rail.current = "chat"; chatList.openMentions(); return }
            if (kind === "drafts") { rail.current = "chat"; chatList.openDrafts(); return }
            if (kind === "quick") { rail.current = "chat"; chatList.openQuick(d.kind); return }
            if (kind === "newChatWindow") { window.startNewChat(true); return }
            if (kind === "storyline") { rail.current = "chat"; chatList.newStorylinePost(); return }
            if (kind === "joinTeam") { window.openTeamPage("join"); return }
            if (kind === "newTeam") { needCreateTeamDialog().startScratch(); return }
            if (kind === "communities") { rail.openApp("communities"); return }
            if (kind === "community") { rail.current = "chat"; window.raise(); window.requestActivate(); chatList.openCommunity(d); return }
            rail.current = "chat"; window.composing = false
            if (kind === "newChat") window.startNewChat()
            else if (kind === "chat") backend.selectChat(d.id, d.name)
            else if (kind === "call" || kind === "videoCall") { backend.selectChat(d.id, d.name); if (kind === "call") backend.startCall(); else backend.startVideoCall() }
            else if (kind === "chatWith" || kind === "callBack") { if (kind === "callBack") window.callAfterOpen = true; backend.openChatWith(d.oid, d.name) }
            else if (kind === "chatWithMri") {
                const ch = chatList.chats.find(c => c.peerMri === d.mri)
                if (ch) backend.selectChat(ch.id, ch.name); else if ((d.mri || "").startsWith("8:orgid:")) backend.openChatWith(d.mri.slice(8), d.name)
            }
        })
        w.closing.connect(() => { const rest = Object.assign({}, window.appWindows); delete rest[key]; window.appWindows = rest; Qt.callLater(() => w.destroy()) })
        w.show()
        return w
    }
    function popOutApp(key) {
        if (rail.coreWindowKeys.indexOf(key) >= 0) return window.popOutCore(key)
        let m = null
        for (let i = 0; i < hostedModel.count && !m; i++) { const x = JSON.parse(hostedModel.get(i).json); if (x.key === key) m = x }
        if (!m || !m.appId) return null
        const open = window.appWindows[key]
        if (open) { open.show(); open.raise(); open.requestActivate(); return open }
        const c = Qt.createComponent("AppWindow.qml")
        if (c.status !== Component.Ready) { console.warn("AppWindow", c.errorString()); return null }
        const w = c.createObject(null, { app: { key: key, name: m.name, appId: m.appId } })
        const all = Object.assign({}, window.appWindows); all[key] = w; window.appWindows = all
        w.closing.connect(() => { const rest = Object.assign({}, window.appWindows); delete rest[key]; window.appWindows = rest; Qt.callLater(() => w.destroy()) })
        w.show()
        return w
    }
    /// A hosted personal app's view (its WebApp), once opened.
    function hostedAppView(key) {
        for (let i = 0; i < hostedApps.count; i++) { const l = hostedApps.itemAt(i); if (l && l.modelData.key === key) return l.item }
        return null
    }
    /// The apps hosted beside the app bar: OST's known ones, then any
    /// other app of yours as it shows up (rows only added, so an open app's
    /// page stays put when the bar changes).
    readonly property var hostedKnown: [
            { key: "whiteboard", name: "Whiteboard", icon: "board-20", color: "#0F6CBD", appId: "95de633a-083e-42f5-b444-a4295d8e9314" },
            // Planner and OneNote are their personal pages too, full screen
            // (measured on winpc 2026-11-20: Planner's PlannerFrame "My
            // tasks" and OneNote's officeunihost "My Notebook" fill the
            // area right of the app bar, each in its cacheable-iframe).
            { key: "planner", name: "Planner", icon: "clipboard-task-list-ltr-24", color: "#5B5FC7", appId: "com.microsoft.teamspace.tab.planner" },
            { key: "onenote", name: "OneNote", icon: "notebook-20", color: "#7719AA", appId: "0d820ecd-def2-4297-adad-78056cde7c78" },
            { key: "clipchamp", name: "Clipchamp", icon: "video", color: "#8764B8", appId: "com.microsoftstream.embed.skypeteamstab" },
            { key: "shifts", name: "Shifts", icon: "calendar-clock-20", color: "#5B5FC7", appId: "42f6c1da-a241-483a-a3cc-4f5be9185951" },
            // Avatars (Microsoft Mesh): its personal tab, Teams' "Avatar builder".
            { key: "avatars", name: "Avatars", icon: "person-20", color: "#1D1F4E", appId: "96a116ab-6847-4d22-90f3-f4dd6af74938" },
            // Communities (Viva Engage), as Teams embeds it.
            { key: "communities", name: "Communities", icon: "people-community-20", color: "#0F6CBD", url: "https://engage.cloud.microsoft/main/discover" },
            // Copilot from the app bar: the Microsoft 365 Copilot app's
            // personal page, full screen and server-rendered.
            { key: "copilot", name: "Copilot", icon: "copilot-16", appId: "b5abf2ae-c16b-4310-8f8a-d3bcdb52f162", ssr: true }
        ]
    ListModel { id: hostedModel }
    function syncHosted() {
        const have = {}
        for (let i = 0; i < hostedModel.count; i++) have[JSON.parse(hostedModel.get(i).json).key] = true
        const add = window.hostedKnown.concat(rail.barApps.filter(a => rail.keyOf(a.id).indexOf("app:") === 0)
            // Any other app on the bar or in View more apps: its personal
            // page in Teams' host.
            .map(a => ({ key: rail.keyOf(a.id), name: a.name, icon: "apps-20", appId: a.id })))
        for (const m of add) if (!have[m.key]) { have[m.key] = true; hostedModel.append({ json: JSON.stringify(m) }) }
    }
    Connections { target: rail; function onBarAppsChanged() { window.syncHosted() } }
    Timer { running: true; interval: 0; onTriggered: window.syncHosted() }
    // Hosted web apps (the app bar's, a community's page, Copilot) as Teams
    // desktop keeps them (its app caching, TASK-0557): a hidden TeamsJS app
    // keeps its page (and renderer, ~50-150 MB) only when it opted in (its
    // page registered load and beforeUnload handlers) and answered
    // beforeUnload with readyToUnload in time; it then comes back at once,
    // with Teams' load event. Any other app (Shifts, Whiteboard, Clipchamp,
    // Avatars) is unloaded when hidden and starts afresh, as in Teams.
    // Teams keeps at most appCachingMaxSize hidden apps (2; the least
    // recently used goes first), none hidden longer than
    // appCachingExpireMinutesMainContent (30 min; 60 with a Copilot
    // licence), from its ECS settings (api::app_caching). OST's own web
    // pages (not TeamsJS apps) are kept within the same limits. The one
    // shown is never unloaded.
    function webAppLimits() {
        try { return JSON.parse(backend.appCachingLimits()) } catch (e) { return { enabled: true, maxSize: 2, expireMs: 30 * 60 * 1000, unloadTimeoutMs: 15000, excluded: [] } }
    }
    function webAppLoaders() {
        const all = [communityPage, copilotView]
        for (let i = 0; i < hostedApps.count; i++) { const l = hostedApps.itemAt(i); if (l) all.push(l) }
        return all
    }
    function webAppVisibility(l) {
        l.usedAt = Date.now()
        if (l.visible) {
            // A kept app shown again: Teams' load event.
            if (l.opened && l.item && l.item.hostCacheState) l.item.resumeHost()
            l.opened = true
        } else if (l.opened && l.item && l.item.teamsHost) {
            const limits = webAppLimits()
            if (!limits.enabled || (limits.excluded || []).indexOf(l.item.appId) >= 0) l.opened = false
            else { l.item.cachingLimits = limits; l.item.suspendHost() }
        }
        trimWebApps(false)
    }
    // A hidden app that can't be kept (no opt-in, no readyToUnload in
    // time, too many calls while hidden) is unloaded (after the page's
    // signal returns: unloading destroys it).
    function webAppDropped(l) { Qt.callLater(() => { if (!l.visible) l.opened = false }) }
    function trimWebApps(idle) {
        const limits = webAppLimits()
        const now = Date.now()
        // (Not a hidden app already turned away, whose unloading is on its
        // way: it isn't kept, so it doesn't take a kept app's place.)
        const turnedAway = l => !!l.item && l.item.teamsHost && !l.item.hostCacheState
        const hidden = webAppLoaders().filter(l => l.opened && !l.visible && !turnedAway(l)).sort((a, b) => b.usedAt - a.usedAt)
        hidden.forEach((l, i) => { if (i >= limits.maxSize || (idle && now - l.usedAt > limits.expireMs)) l.opened = false })
    }
    Timer { interval: 60000; repeat: true; running: true; onTriggered: window.trimWebApps(true) }
    Repeater {
        id: hostedApps
        model: hostedModel
        Loader {
            required property string json
            readonly property var modelData: JSON.parse(json)
            property bool opened: false
            property double usedAt: 0
            visible: rail.current === modelData.key
            onVisibleChanged: window.webAppVisibility(this)
            onLoaded: if (item.cacheDropped) item.cacheDropped.connect(() => window.webAppDropped(this))
            active: opened
            anchors { top: appBanner.bottom; bottom: statusBar.top; left: rail.right; right: parent.right }
            sourceComponent: modelData.appId ? personalAppComp : webAppComp
            Component { id: webAppComp; WebApp { appName: modelData.name; appIcon: modelData.icon; appColor: modelData.color; home: modelData.url } }
            Component {
                id: personalAppComp
                WebApp {
                    appName: modelData.name; appId: modelData.appId; teamsHost: true; personalApp: true
                    personalSubEntity: modelData.key === "avatars" ? window.avatarBuilderSubEntity : ""
                    // Copilot as the chat list's row opens it (server-rendered).
                    ssr: !!modelData.ssr
                    runtimeSupports: modelData.key === "copilot" ? ({ appPerformanceMetrics: {}, copilot: { eligibility: {} } }) : null
                    frameAllow: modelData.key === "copilot" ? "clipboard-write *; media-playback-while-not-visible 'none'; local-network-access *; display-capture *;" : ""
                    // The Avatars app's colour icon (its definition's
                    // largeImageUrl), as Teams' header shows it.
                    tileUrl: modelData.key === "avatars" ? (avatarHost.app.icon || "") : ""
                    onPresentRequested: window.presentApp(appName)
                }
            }
        }
    }
    // A Word, Excel or PowerPoint file in Office for the web, as Teams'
    // "Teams" choice opens it: the Office app's page in Teams' host, full
    // screen beside the app bar, the file in its context's subEntityId
    // (api::office_open). Each file opens afresh.
    property var officeFile: null
    property string officeFrom: ""
    function openInTeams(url, name, itemJson) {
        let item = {}
        try { item = JSON.parse(itemJson || "{}") } catch (e) {}
        backend.appHostRequest("", "", "", "", "officeOpen", "office:" + Date.now(), JSON.stringify({ url: url, driveId: item.drive_id || "", itemId: item.id || "" }))
    }
    Connections {
        target: backend
        function onOpenInTeamsRequested(url, name, itemJson) { window.openInTeams(url, name, itemJson) }
        function onAppHostReply(id, json) {
            if (id.indexOf("office:") !== 0) return
            const r = JSON.parse(json)
            if (r.error) { window.showToast({ text: r.error, intent: "error" }); return }
            if (rail.current !== "office") window.officeFrom = rail.current
            window.officeFile = r
            rail.officeLabel = r.appName
            rail.openApp("office")
        }
    }
    Loader {
        id: officeView
        visible: rail.current === "office"
        active: false
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: rail.right; right: parent.right }
        sourceComponent: officeComp
        Component {
            id: officeComp
            WebApp {
                // The page's Close (navigateBack): back where the file was
                // opened, and the app leaves the app bar (Teams).
                onHostEvent: (name, json) => {
                    if (name !== "navigateBack") return
                    rail.current = window.officeFrom || "chat"
                    Qt.callLater(() => { window.officeFile = null })
                }
                appName: window.officeFile.appName; appId: window.officeFile.appId
                teamsHost: true; personalApp: true; personalFullScreen: true
                hostContext: ({ entityId: window.officeFile.entityId, subEntityId: window.officeFile.subEntityId, isFullScreen: true })
                officeSource: window.officeFile.serviceName + "." + window.officeFile.ctx
            }
        }
        // A new file: a new host.
        Connections {
            target: window
            function onOfficeFileChanged() { officeView.active = false; officeView.active = !!window.officeFile }
        }
    }
    // Teams' search results page (Enter in the title bar's search).
    readonly property var searchTabWords: ({ messages: "Messages", files: "Files", people: "People", channels: "Channels", groupchats: "Group chats", meetings: "Meetings", images: "Images" })
    function openSearch(text, filters) {
        // "is:Messages" picks the tab, as in Teams; the box's KQL filters
        // (from:, in:, filetype:, has:) set the tab's filters.
        let tab = "all", q = String(text)
        const m = q.match(/\bis:(messages|files|people|channels|groupchats|group chats|meetings|images)\b/i)
        if (m) { tab = m[1].toLowerCase().replace(" ", ""); q = q.replace(m[0], "") }
        q = q.trim()
        if (!q && !filters) return
        // (The search is asked first: the views' work for the switch then
        // overlaps the request, TASK-0496.)
        needSearch().search(q, tab, filters)
        rail.current = "search"
    }
    function chatsJsonList() { return chatStore.list }
    // The search results page, made on the first search (TASK-0492).
    LazyView {
        id: searchHolder
        shown: rail.current === "search"
        // (Shown once made: what it does on showing runs as before.)
        visible: status === Loader.Ready && (rail.current === "search")
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: rail.right; right: parent.right }
        sourceComponent: Component {
            SearchView {
                id: searchViewSelf
                chats: chatList.chats
                teams: { try { return JSON.parse(backend.teamsJson || "[]") } catch (e) { return [] } }
                members: { try { return JSON.parse(backend.chatMembersJson || "[]") } catch (e) { return [] } }
                // Teams writes "is:<tab>" for each tab but Communities (measured on
                // winpc 2026-11-13: the box keeps just the words).
                onTabChanged2: t => titleBar.setSearchText(query + (t === "all" || !window.searchTabWords[t] ? "" : " is:" + window.searchTabWords[t]))
                onOpenChat: (id, name, messageId, terms) => {
                    rail.current = "chat"; window.composing = false
                    backend.selectChat(id, name)
                    if (messageId) conversation.showFound(messageId, terms, "")
                }
                onOpenChannel: (id, name, messageId, postId, terms) => {
                    rail.current = "chat"; window.composing = false
                    backend.selectChat(id, name)
                    if (messageId) conversation.showFound(messageId, terms, postId && postId !== messageId ? postId : "")
                }
                onOpenPerson: (mri, name) => { rail.current = "chat"; window.composing = false; backend.openChatWith(String(mri).split(":").pop(), name) }
                onOpenChatWindow: (id, name) => {
                    if (String(id).endsWith("@thread.tacv2")) window.openChannelWindow(id)
                    else window.openChatWindow(id, name, "", "")
                }
                onOpenMeeting: e => {
                    // Chat: the meeting's chat (its thread is in the join link);
                    // Edit: the calendar.
                    const t = decodeURIComponent(String(e.join_url || "")).match(/19:meeting_[^/@]+@thread\.v2/)
                    if (t && (!e.is_organizer || new Date(e.end) < new Date())) { rail.current = "chat"; backend.selectChat(t[0], e.subject) }
                    else rail.current = "calendar"
                }
            }
        }
    }
    readonly property var searchView: searchHolder.item
    function needSearch() { return searchHolder.get() }
    // The Help app: OST's help, in place (as Teams shows its Help app).
    Loader {
        id: helpApp
        property bool opened: false
        visible: rail.current === "help"
        onVisibleChanged: if (visible) opened = true
        active: opened
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: rail.right; right: parent.right }
        sourceComponent: HelpView {}
    }
    LazyView {
        id: storeHolder
        shown: rail.current === "add"
        // (Shown once made: what it does on showing runs as before.)
        visible: status === Loader.Ready && (rail.current === "add")
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: rail.right; right: parent.right }
        sourceComponent: Component {
            StoreView {
                id: storeSelf
                reply: backend.storeJson ? JSON.parse(backend.storeJson) : ({})
                busy: backend.storeBusy
                onLoad: backend.storeLoad()
                onOpenApp: key => rail.openApp(key)
                onToast: d => window.showToast(d)
                onUseAppIn: (app, place) => window.useAppIn(app, place)
            }
        }
    }
    readonly property var store: storeHolder.item
    function needStore() { return storeHolder.get() }
    PeopleView {
        id: peopleApp
        visible: rail.current === "people" && !backend.personalAccount
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: rail.right; right: parent.right }
        data_: backend.contactsJson ? JSON.parse(backend.contactsJson) : ({})
        busy: backend.contactsBusy
        onLoad: backend.contactsLoad()
        onChange: (op, json) => backend.contactsOp(op, json)
        onRemove: id => backend.contactsDelete(id)
        onChatWith: (mri, name) => needProfileCard().startChat(mri, name)
        onCallPerson: (mri, name) => needProfileCard().startCall(mri, name, false)
    }
    // A personal account's People app (Teams for personal use's).
    Loader {
        id: personalPeople
        property bool opened: false
        visible: rail.current === "people" && backend.personalAccount
        onVisibleChanged: if (visible) opened = true
        active: opened && backend.personalAccount
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: rail.right; right: parent.right }
        sourceComponent: PersonalPeopleView {
            data_: backend.contactsJson ? JSON.parse(backend.contactsJson) : ({})
            busy: backend.contactsBusy
            onLoad: backend.contactsLoad()
            onChange: (op, json) => backend.contactsOp(op, json)
            onOpenProfile: mri => needProfileCard().show(mri)
            // Chat: their chat, or a new one to them (Teams' chatWithUser).
            onChatWith: (mri, name) => {
                rail.current = "chat"
                const existing = needNewChat().chatWith(mri)
                if (existing) { window.composing = false; backend.selectChat(existing, name); return }
                window.composing = true
                Qt.callLater(() => { needNewChat().picked = [{ id: mri, name: name }] })
            }
            onCallPerson: (mri, name) => needProfileCard().startCall(mri, name, false)
        }
    }
    // Teams' Events app, drawn natively from the virtual events service
    // (docs/spec/events.md); made when first opened and kept.
    Loader {
        id: eventsView
        property bool opened: false
        visible: rail.current === "events"
        onVisibleChanged: if (visible) opened = true
        active: opened
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: rail.right; right: parent.right }
        /// Calendar ▸ New ▸ Webinar / Town hall: open Events on its form.
        property string pendingTemplate: ""
        onLoaded: {
            if (pendingTemplate) { item.startFormKey(pendingTemplate); pendingTemplate = "" }
            if (pendingEvent) { item.openEventByTitle(pendingEvent.title, pendingEvent.start); pendingEvent = null }
        }
        function newFromTemplate(key) {
            rail.current = "events"
            if (item) item.startFormKey(key); else pendingTemplate = key
        }
        /// A recap card's Highlights: Events on the event.
        property var pendingEvent: null
        function openEventHighlights(title, startMs) {
            rail.current = "events"
            if (item) item.openEventByTitle(title, startMs); else pendingEvent = { title: title, start: startMs }
        }
        sourceComponent: EventsView {
            onPinToggled: on => { backend.setSetting("eventsAppPinned", on ? "true" : "false"); rail.pinned = on ? ["events"] : []; window.loadAppBar() }
            onViewMeetings: rail.current = "calendar"
            onToast: d => window.showToast(d)
            onJoinEvent: (url, title, start, end) => needPreJoin().openFor(url, title, start, end)
            onOpenEventChat: (id, title) => { rail.current = "chat"; window.composing = false; backend.selectChat(id, title) }
            onViewAudioRecaps: { rail.openApp("recaps"); recapsView.openTab("audio") }
            onOpenRecapFor: r => conversation.openRecapRef(r)
            // Manage apps: the event meeting, where its apps are added.
            onOpenMeetingDetails: (url, start) => { if (url) { rail.current = "calendar"; needCalendar().showMeeting(url, "", start) } }
            // A town hall's Manage apps ▸ Add: the app goes into the event
            // meeting's chat, then its tab configuration (Teams' order).
            onAddTownhallApp: (app, thread) => call("townhallAppInstall", { thread: thread, app: app.id }, v => {
                if (v.error) { window.showToast({ text: v.error, intent: "error" }); return }
                tabConfig.start(app, thread, "", false); tabConfig.eventApp = true; tabConfig.setPost(false)
                townhallAppAdded()
            })
        }
    }
    // Teams' Meeting Recaps app (Events' View audio recaps).
    Loader {
        id: recapsView
        property bool opened: false
        property string startTab: "home"
        function openTab(t) { startTab = t; if (item) item.openTab(t) }
        visible: rail.current === "recaps"
        onVisibleChanged: if (visible) opened = true
        active: opened
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: rail.right; right: parent.right }
        sourceComponent: MeetingRecapsView {
            tab: recapsView.startTab
            onToast: d => window.showToast(d)
            onOpenRecap: (id, title) => { if (id) { rail.current = "chat"; window.composing = false; backend.selectChat(id, title) } }
            // Home's rows: the meeting's chat (Go to chat) and its recap window.
            onOpenChat: (id, title) => { if (id) { rail.current = "chat"; window.composing = false; backend.selectChat(id, title) } }
            onOpenRecapWindow: (ref, tab) => conversation.openRecapRef(ref, tab)
        }
    }
    // A message's file, as Teams opens it: over the chat list and the
    // conversation, right of the app bar.
    FileViewer {
        id: fileViewer
        z: 50
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: rail.right; right: parent.right }
        onMenuRequested: (f, anchor) => conversation.openFileCardMenu(f, anchor, 4)
    }
    Connections { target: rail; function onCurrentChanged() { fileViewer.close() } }
    Connections { target: backend; function onCurrentChatIdChanged() { fileViewer.close() } }

    // OneDrive, made when first opened (TASK-0492): ~4,700 objects and 14 MB
    // of heap while hidden.
    LazyView {
        id: oneDriveHolder
        shown: rail.current === "onedrive"
        // (Shown once made: what it does on showing runs as before.)
        visible: status === Loader.Ready && (rail.current === "onedrive")
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: rail.right; right: parent.right }
        sourceComponent: Component {
            OneDriveView {
                id: oneDriveSelf
                feed: backend.driveJson ? JSON.parse(backend.driveJson) : ({})
                busy: backend.driveBusy
                userName: backend.userName
                // For you's Summarize / Recap this meeting (Copilot on for you):
                // OneDrive's Copilot pane beside the files, as Teams.
                copilotOn: window.copilotInstalled
                onLoad: (v, d, i) => backend.driveLoad(v, d, i)
                onDownload: json => backend.driveDownload(json)
                onUpload: (d, f, paths) => backend.driveUpload(d, f, paths)
                onNewFolder: (d, p, name) => backend.driveNewFolder(d, p, name)
                onRemove: (d, i) => backend.driveDelete(d, i)
                onFavorite: (d, i, on) => backend.driveFavorite(d, i, on)
                onRestore: ids => backend.driveRestore(ids)
                onPurge: ids => backend.drivePurge(ids)
            }
        }
    }
    readonly property var oneDrive: oneDriveHolder.item
    function needOneDrive() { return oneDriveHolder.get() }
    // A channel in a window of its own (its menu's Open in new window), one
    // per channel: opening it again brings it forward.
    /// A meeting from a channel's Meetings pane: its page in Calendar, from
    /// your calendar when it is there, else from the team's (`group`).
    function openChannelMeeting(m, group) {
        rail.current = "calendar"
        needCalendar().showChannelMeeting(group, m)
    }
    Component { id: channelWindowComponent; ChannelWindow {} }
    property var channelWindows: ({})
    function openChannelWindow(channelId) {
        const open = window.channelWindows[channelId]
        if (open) { open.raise(); open.requestActivate(); return open }
        const teams = backend.teamsJson ? JSON.parse(backend.teamsJson) : []
        const team = teams.find(t => (t.channels || []).some(c => c.id === channelId))
        if (!team) return null
        const ch = team.channels.find(c => c.id === channelId)
        const w = channelWindowComponent.createObject(null, { channelId: channelId, teamId: team.id, teamName: team.name, channelName: ch.name })
        const all = Object.assign({}, window.channelWindows); all[channelId] = w; window.channelWindows = all
        w.meetNow.connect((id, name) => needPreJoin().openMeetNow(id, qsTr("Meeting in \"%1\"").arg(name)))
        w.replyMeetNow.connect((id, name, rootId) => needPreJoin().openMeetNow(id, qsTr("Meeting in \"%1\"").arg(name), rootId))
        // Schedule a meeting: Teams' form with this channel filled in.
        w.scheduleMeeting.connect(() => { rail.current = "calendar"; needCalendar().newChannelMeeting(w.teamId, w.teamName, w.channelId, w.channelName) })
        w.manageChannel.connect(id => window.openManageChannel(id))
        w.manageTeamMembers.connect(id => window.openManageTeam(id, "members"))
        w.openAgentStore.connect(id => agentStore.show(id, true))
        w.openAppDetails.connect(id => needAppDetails().show(id))
        w.getMoreApps.connect(() => { window.raise(); window.requestActivate(); window.manageTeamId = ""; rail.current = "add" })
        w.openMeeting.connect(m => { window.raise(); window.requestActivate(); window.openChannelMeeting(m, w.teamId) })
        // Chat with participants: the meeting's conversation (a channel
        // meeting's is its post, which the window shows).
        w.openMeetingChat.connect(m => {
            const j = /meetup-join\/([^/?]+)(?:\/([0-9]+))?/.exec(m.join_url || "")
            if (!j) return
            // (A post older than the window's loaded page: its own window,
            // which loads it.)
            if (decodeURIComponent(j[1]) === w.channelId && j[2]) { w.meetingsOpen = false; if (!w.showPost(j[2])) w.openThread({ id: j[2], root_id: j[2] }); return }
            window.raise(); window.requestActivate()
            rail.current = "chat"
            backend.selectChat(decodeURIComponent(j[1]), m.subject || "")
        })
        w.closing.connect(() => { const rest = Object.assign({}, window.channelWindows); delete rest[channelId]; window.channelWindows = rest; w.destroy() })
        w.show()
        return w
    }
    // A chat in a window of its own (its menu's Open in new window), one per
    // chat: opening it again brings it forward.
    Component { id: chatWindowComponent; ChatWindow {} }
    property var chatWindows: ({})
    // A chat's Share screen (Ctrl+Shift+E): call the chat, and share once
    // the call connects (Teams' share picker).
    property bool shareWhenConnected: false
    function callAndShare() { shareWhenConnected = true; backend.startCall() }
    Connections {
        target: backend
        function onCallStateChanged() {
            if (backend.callState === "connected" && window.shareWhenConnected) {
                window.shareWhenConnected = false
                if (backend.callCanShare && !backend.callSharing) backend.toggleShare()
            } else if (backend.callState === "ended" || backend.callState === "") window.shareWhenConnected = false
        }
    }
    // (`attendance`: on the meeting chat's Attendance report, a recap
    // window's Attendance.)
    function openChatWindow(chatId, name, photoId, presence, attendance) {
        const open = window.chatWindows[chatId]
        if (open) { if (attendance) open.showAttendance(); open.raise(); open.requestActivate(); return open }
        const w = chatWindowComponent.createObject(null, { chatId: chatId, chatName: name, photoId: photoId || "", presence: presence || "", attendance: !!attendance })
        const all = Object.assign({}, window.chatWindows); all[chatId] = w; window.chatWindows = all
        w.startCall.connect(id => { backend.selectChat(id, name); backend.startCall() })
        w.startVideoCall.connect(id => { backend.selectChat(id, name); backend.startVideoCall() })
        w.shareScreen.connect(id => { backend.selectChat(id, name); window.callAndShare() })
        w.reportConcern.connect(id => chatList.reportMeetingChat(id))
        w.closing.connect(() => { const rest = Object.assign({}, window.chatWindows); delete rest[chatId]; window.chatWindows = rest; w.destroy() })
        w.show()
        return w
    }
    // Manage channel: Teams' page in the conversation's place, for the
    // channel (selected in the list) until another chat is picked.
    property var manage: null
    function openManageChannel(channelId) {
        const teams = backend.teamsJson ? JSON.parse(backend.teamsJson) : []
        const team = teams.find(t => (t.channels || []).some(c => c.id === channelId))
        if (!team) return
        const ch = team.channels.find(c => c.id === channelId)
        rail.current = "chat"
        window.composing = false; chatList.draftsOpen = false; chatList.mentionsOpen = false
        if (backend.currentChatId !== channelId) backend.selectChat(channelId, ch.name)
        window.manageTeamId = ""; chatList.yourTeamsOpen = false; chatList.quickOpen = ""
        window.manage = { teamId: team.id, teamName: team.name, channelId: channelId }
        window.raise(); window.requestActivate()
    }
    Connections {
        target: backend
        function onCurrentChatIdChanged() { if (window.manage && backend.currentChatId !== window.manage.channelId) window.manage = null }
    }
    // Manage team: Teams' page in the conversation's place.
    property string manageTeamId: ""
    function openManageTeam(teamId, tab) {
        rail.current = "chat"
        window.composing = false; chatList.draftsOpen = false; chatList.mentionsOpen = false
        window.manage = null
        chatList.yourTeamsOpen = false; chatList.quickOpen = ""
        window.manageTeamId = teamId
        needManageTeam().tab = tab || "channels"
        window.raise(); window.requestActivate()
    }
    Connections {
        target: backend
        function onCurrentChatIdChanged() { window.manageTeamId = ""; chatList.yourTeamsOpen = false }
    }
    // Your teams and channels (See all your teams).
    function openYourTeams(tab) {
        rail.current = "chat"
        window.composing = false; chatList.draftsOpen = false; chatList.mentionsOpen = false
        window.manage = null; window.manageTeamId = ""
        chatList.yourTeamsOpen = true; chatList.quickOpen = ""
        needYourTeams().tab = tab || "teams"
        window.raise(); window.requestActivate()
    }
    // Made when first opened (TASK-0492).
    LazyView {
        id: yourTeamsHolder
        shown: chatList.yourTeamsOpen && !window.manageTeamId && !window.manage && rail.current === "chat" && !chatList.draftsOpen && !chatList.mentionsOpen && !window.teamPage
        // (Shown once made: what it does on showing runs as before.)
        visible: status === Loader.Ready && (chatList.yourTeamsOpen && !window.manageTeamId && !window.manage && rail.current === "chat" && !chatList.draftsOpen && !chatList.mentionsOpen && !window.teamPage)
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: chatList.right; right: parent.right }
        sourceComponent: Component {
            YourTeams {
                id: yourTeamsSelf
                onManageTeam: id => window.openManageTeam(id, "channels")
                onManageTags: id => window.openManageTeam(id, "tags")
                onOpenChannel: (id, name) => { chatList.yourTeamsOpen = false; backend.selectChat(id, name) }
                onCreateTeam: needCreateTeamDialog().startScratch()
                onJoinTeam: window.openTeamPage("join")
            }
        }
    }
    readonly property var yourTeams: yourTeamsHolder.item
    function needYourTeams() { return yourTeamsHolder.get() }
    // Create team / Join a team: Teams' pages in the list's and the
    // conversation's place, and its Create a team dialog.
    property string teamPage: ""
    function openTeamPage(which) {
        rail.current = "chat"
        window.teamPage = which
        if (which === "create") needCreateTeamPage().load()
        else needJoinTeamPage().load()
    }
    // A new or joined team: back to the chat with its first channel open
    // once the team list has it (found by thread, else group id, else
    // name: the create answer may carry neither id).
    property var pendingTeam: null
    function teamReady(groupId, threadId, created, name) {
        window.teamPage = ""
        chatList.yourTeamsOpen = false
        window.pendingTeam = { thread: threadId || "", group: groupId || "", name: name || "", created: !!created, tries: 0 }
        backend.reloadTeams()
    }
    // Teams, once a team is made (winpc 2026-11-16): "Add members to
    // {team}" with Skip / Add, then its first channel opens.
    Connections {
        target: backend
        function onTeamsJsonChanged() {
            const p = window.pendingTeam
            if (!p) return
            const t = JSON.parse(backend.teamsJson || "[]").find(t => (p.thread && t.thread_id === p.thread) || (p.group && t.id === p.group) || (!p.thread && !p.group && p.name && t.name === p.name))
            if (!t) { if (++p.tries < 6) pendingTeamRetry.restart(); return }
            window.pendingTeam = null
            const first = (t.channels || []).find(c => c.id === t.thread_id) || (t.channels || [])[0]
            backend.selectChat(t.thread_id, first ? first.name : "General")
            if (p.created) { newTeamMembers.afterCreate = true; newTeamMembers.start(t.id, t.thread_id, t.name) }
        }
    }
    Timer { id: pendingTeamRetry; interval: 3000; onTriggered: if (window.pendingTeam) backend.reloadTeams() }
    AddMembersDialog { id: newTeamMembers; onClosed: afterCreate = false }
    function newTeamMembersForTest() { return newTeamMembers }
    // Create team's Channel Agent toasts: bottom left, 15 right of the app
    // bar, 16 above the bottom.
    ChannelAgentToast {
        id: channelAgentToast
        z: 20
        x: 83; y: window.contentItem.height - height - 16
        onGoToChannel: (thread, name) => { rail.current = "chat"; backend.selectChat(thread, name) }
    }
    LazyObject {
        id: createTeamDialogHolder
        parentItem: window.contentItem
        component: Component {
            CreateTeamDialog {
                id: createTeamDialogSelf
                onMoreOptions: window.openTeamPage("create")
                onCreated: (g, t) => window.teamReady(g, t, true, createTeamDialog.lastName)
                onAddChannelAgent: (channel, thread, group, team) => channelAgentToast.start(channel, thread, group, team)
            }
        }
    }
    readonly property var createTeamDialog: createTeamDialogHolder.item
    function needCreateTeamDialog() { return createTeamDialogHolder.get() }
    // Made when first opened (TASK-0492).
    LazyView {
        id: createTeamPageHolder
        shown: window.teamPage === "create" && rail.current === "chat"
        // (Shown once made: what it does on showing runs as before.)
        visible: status === Loader.Ready && (window.teamPage === "create" && rail.current === "chat")
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: rail.right; right: parent.right }
        sourceComponent: Component {
            CreateTeamPage {
                id: createTeamPageSelf
                onBack: window.teamPage = ""
                onTeamCreated: (g, t) => window.teamReady(g, t, true)
            }
        }
    }
    readonly property var createTeamPage: createTeamPageHolder.item
    function needCreateTeamPage() { return createTeamPageHolder.get() }
    // Made when first opened (TASK-0492).
    LazyView {
        id: joinTeamPageHolder
        shown: window.teamPage === "join" && rail.current === "chat"
        // (Shown once made: what it does on showing runs as before.)
        visible: status === Loader.Ready && (window.teamPage === "join" && rail.current === "chat")
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: rail.right; right: parent.right }
        sourceComponent: Component {
            JoinTeamPage {
                id: joinTeamPageSelf
                onBack: window.teamPage = ""
                onCreateTeam: needCreateTeamDialog().startScratch()
                onJoined: (g, t) => window.teamReady(g, t)
            }
        }
    }
    readonly property var joinTeamPage: joinTeamPageHolder.item
    function needJoinTeamPage() { return joinTeamPageHolder.get() }
    LazyView {
        id: manageTeamHolder
        shown: !!window.manageTeamId
        // (Shown once made: what it does on showing runs as before.)
        visible: status === Loader.Ready && (!!window.manageTeamId && rail.current === "chat" && !chatList.draftsOpen && !chatList.mentionsOpen)
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: chatList.right; right: parent.right }
        sourceComponent: Component {
            ManageTeam {
                id: manageTeamSelf
                teamId: window.manageTeamId
                onOpenChannel: (id, name) => { window.manageTeamId = ""; backend.selectChat(id, name) }
                onManageChannel: id => { window.manageTeamId = ""; window.openManageChannel(id) }
                onManageChannelAnalytics: id => { window.manageTeamId = ""; window.openManageChannel(id); needManageChannel().tab = "analytics" }
                onOpenChannelWindow: id => window.openChannelWindow(id)
                onChannelWorkflows: id => window.openWorkflows(id)
                onGetMoreApps: { window.manageTeamId = ""; rail.current = "add" }
                // Analytics ▸ Analytics across teams: Your teams and channels' Analytics.
                onAcrossTeams: window.openYourTeams("analytics")
                myPresence: window.myPresence
                // Tags ▸ Chat with group: a new chat with the tag's people.
                onChatWithPeople: people => {
                    window.manageTeamId = ""
                    window.composing = true
                    Qt.callLater(() => { needNewChat().picked = people })
                }
            }
        }
    }
    readonly property var manageTeam: manageTeamHolder.item
    function needManageTeam() { return manageTeamHolder.get() }
    LazyView {
        id: manageChannelHolder
        shown: !!window.manage
        // (Shown once made: what it does on showing runs as before.)
        visible: status === Loader.Ready && (!!window.manage && rail.current === "chat" && !chatList.draftsOpen && !chatList.mentionsOpen)
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: chatList.right; right: parent.right }
        sourceComponent: Component {
            ManageChannel {
                id: manageChannelSelf
                teamId: window.manage ? window.manage.teamId : ""
                teamName: window.manage ? window.manage.teamName : ""
                channelId: window.manage ? window.manage.channelId : ""
                myPresence: window.myPresence
                onGoToChannel: window.manage = null
                onOpenInNewWindow: id => window.openChannelWindow(id)
                onManageChannel: id => window.openManageChannel(id)
                // All Channels / Analytics across channels: the team's analytics.
                onTeamAnalytics: id => window.openManageTeam(id, "analytics")
            }
        }
    }
    readonly property var manageChannel: manageChannelHolder.item
    function needManageChannel() { return manageChannelHolder.get() }
    // A channel's Workflows (Teams' dialog with the Workflows app).
    WorkflowsDialog { id: workflowsDialog }
    function openWorkflows(channelId) {
        const teams = backend.teamsJson ? JSON.parse(backend.teamsJson) : []
        const team = teams.find(t => (t.channels || []).some(c => c.id === channelId))
        if (!team) return
        const ch = team.channels.find(c => c.id === channelId)
        workflowsDialog.start(channelId, ch.name, team.id, team.name)
    }
    ChatList {
        id: chatList
        pane: window.splitView ? window.collabPane : "combined"
        enterToOpen: window.enterToShow
        showCopilot: window.copilotInChatList
        singlePointReordering: window.singlePointReordering
        onOpenChannelWindow: id => window.openChannelWindow(id)
        onChannelWorkflows: id => window.openWorkflows(id)
        onManageChannel: (id, name) => window.openManageChannel(id)
        onManageTeam: id => window.openManageTeam(id, "channels")
        onManageTags: id => window.openManageTeam(id, "tags")
        // An expanded tab takes the list's place (Teams' Expand tab), as
        // does a channel meeting's Attendance view.
        visible: rail.current === "chat" && !conversation.tabExpanded && !conversation.channelAttendance && !window.teamPage && !window.requestsInPlace
        anchors { top: appBanner.bottom; bottom: parent.bottom; left: rail.right }
        chats: chatStore.list
        teams: backend.teamsJson ? JSON.parse(backend.teamsJson) : []
        // The new chat form selects nothing but its own row.
        currentId: window.composing ? "" : backend.currentChatId
        onChatSelected: (id, name) => { if (window.perfOn) backend.perfClick(); window.leaving(() => { window.composing = false; copilotOpen = false; draftsOpen = false; mentionsOpen = false; quickOpen = ""; requestsOpen = false; window.manage = null; window.manageTeamId = ""; yourTeamsOpen = false; backend.selectChat(id, name) }) }
        onNewChat: window.leaving(() => { copilotOpen = false; draftsOpen = false; mentionsOpen = false; requestsOpen = false; yourTeamsOpen = false; window.startNewChat() })
        // Teams free's Requests: the requests beside the list, none open.
        onOpenRequests: window.leaving(() => { window.composing = false; copilotOpen = false; draftsOpen = false; mentionsOpen = false; quickOpen = ""; window.manage = null; window.manageTeamId = ""; yourTeamsOpen = false; requestsOpen = true; requestsView.selectedId = "" })
        onRequestsChanged: if (requestsOpen && requests.length === 0) requestsOpen = false
        // New items ▸ (Teams' Nb): the pop-out compose, a storyline post
        // (your own chat on its Storyline tab, Teams' clickStorylineCreation),
        // Join team and New team.
        newChatInWindow: window.newChatInWindow
        onNewChatWindow: { draftsOpen = false; mentionsOpen = false; window.startNewChat(true) }
        onNewStorylinePost: {
            const me = chats.find(c => c.isSelf)
            chatSelected(me ? me.id : "48:notes", me ? me.name : backend.userName)
            Qt.callLater(() => conversation.tab = "Storyline")
        }
        onJoinTeam: window.openTeamPage("join")
        onNewTeam: needCreateTeamDialog().startScratch()
        mentionsUnread: mentionsView.mentions.filter(m => m.unread).length
        onOpenCopilot: window.leaving(() => { window.composing = false; draftsOpen = false; mentionsOpen = false; requestsOpen = false; yourTeamsOpen = false; quickOpen = ""; window.manage = null; window.manageTeamId = ""; copilotOpen = true })
        onOpenYourTeams: window.leaving(() => window.openYourTeams("teams"))
        onOpenChatWindow: (id, name, photo, presence) => window.openChatWindow(id, name, photo, presence)
        onManageChatApps: (id, name) => { window.composing = false; draftsOpen = false; mentionsOpen = false; window.manage = null; window.manageTeamId = ""; yourTeamsOpen = false; communityOpen = ""; if (backend.currentChatId !== id) backend.selectChat(id, name); conversation.manageApps = true }
        onChatWorkflows: (id, name) => workflowsDialog.startChat(id, name)
        onMarkAllRead: appType => backend.markAllRead(appType)
        onCustomizeView: { window.composing = false; window.launchSettings("chats_and_channels") }
        windowWidth: window.width
        composing: window.composing
        onOpenComposing: window.composing = true
        draftIds: (backend.draftsJson ? JSON.parse(backend.draftsJson) : []).map(d => d.id)
        onOpenDrafts: window.leaving(() => { window.composing = false; copilotOpen = false; mentionsOpen = false; yourTeamsOpen = false; quickOpen = ""; requestsOpen = false; draftsOpen = true })
        hasMentions: mentionsView.mentions.length > 0
        onOpenMentions: window.leaving(() => { window.composing = false; copilotOpen = false; draftsOpen = false; yourTeamsOpen = false; quickOpen = ""; requestsOpen = false; mentionsOpen = true; mentionsView.selectedId = "" })
        onOpenQuick: kind => window.leaving(() => { window.composing = false; copilotOpen = false; draftsOpen = false; mentionsOpen = false; requestsOpen = false; yourTeamsOpen = false; window.manage = null; window.manageTeamId = ""; quickOpen = kind; quickView.selectedKey = "" })
        onOpenCommunities: rail.openApp("communities")
        // A community's page beside the list, as Teams opens it.
        onOpenCommunity: c => window.leaving(() => { window.composing = false; copilotOpen = false; draftsOpen = false; mentionsOpen = false; quickOpen = ""; requestsOpen = false; window.manage = null; window.manageTeamId = ""; yourTeamsOpen = false; communityPage.community = c; communityOpen = c.id; if (c.unread) backend.communityMarkRead(c.id) })
    }
    // A community's page (C-06), as Teams shows it beside the list (winpc,
    // 2026-11-29): Viva Engage's Teams-branded community page
    // (engage.cloud.microsoft/teams-branded-exp/groups/{community}/all),
    // hosted for the Communities app (683f3525-d193-4a67-8d91-22093beab1ca,
    // Teams' ENGAGE_COMMUNITY_EXTENSIBILITY_APP_ID) with the community as
    // its entity. The page draws its own header card, Conversations /
    // About / Analytics / Events, post box and side panel, as in Teams.
    Loader {
        id: communityPage
        property var community: null
        readonly property string url: community && community.community_id ? "https://engage.cloud.microsoft/teams-branded-exp/groups/" + community.community_id + "/all" : ""
        property bool opened: false
        property double usedAt: 0
        visible: rail.current === "chat" && !!chatList.communityOpen && !!community
        onVisibleChanged: window.webAppVisibility(this)
        onLoaded: item.cacheDropped.connect(() => window.webAppDropped(communityPage))
        active: opened && url.length > 0
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: chatList.right; right: parent.right }
        // (Another community: the same host, pointed at its page as `home`
        // changes.)
        sourceComponent: WebApp {
            appName: communityPage.community ? communityPage.community.name : ""
            appId: "683f3525-d193-4a67-8d91-22093beab1ca"
            teamsHost: true
            showHeader: false
            home: communityPage.url
            hostContext: ({ entityId: communityPage.community ? communityPage.community.community_id : "" })
        }
    }
    // Another chat opened from anywhere closes the community's page, as do
    // Manage team / channel and the Create or Join team pages, which take
    // the same place.
    // (chatOpened comes with every selectChat, the open chat again too: a
    // search result or link in it.)
    Connections {
        target: backend
        function onCurrentChatIdChanged() { chatList.communityOpen = "" }
        function onChatOpened() { chatList.communityOpen = "" }
    }
    onManageTeamIdChanged: if (manageTeamId) chatList.communityOpen = ""
    onManageChanged: if (manage) chatList.communityOpen = ""
    onTeamPageChanged: if (teamPage) chatList.communityOpen = ""
    // Copilot from the chat list's top row, as Teams hosts it (docs/spec/
    // app-host.md "Copilot"): the Microsoft 365 Copilot app (b5abf2ae…)'s
    // personal page in Teams' app host beside the list, full screen and
    // server-rendered (Teams posts its first page the app's token), with
    // Teams' launch payload for the list's entry point.
    Loader {
        id: copilotView
        property bool opened: false
        property double usedAt: 0
        visible: rail.current === "chat" && chatList.copilotOpen
        onVisibleChanged: window.webAppVisibility(this)
        onLoaded: item.cacheDropped.connect(() => window.webAppDropped(copilotView))
        active: opened
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: chatList.right; right: parent.right }
        sourceComponent: WebApp {
            appName: "Copilot"; appId: "b5abf2ae-c16b-4310-8f8a-d3bcdb52f162"
            teamsHost: true; personalApp: true; ssr: true
            runtimeSupports: ({ appPerformanceMetrics: {}, copilot: { eligibility: {} } })
            frameAllow: "clipboard-write *; media-playback-while-not-visible 'none'; local-network-access *; display-capture *;"
            hostContext: ({ subEntityId: JSON.stringify({ hostSettings: { enableDeeplinks: "true", focusOnLoad: "Compose" },
                launchOptionPayload: Qt.btoa(JSON.stringify({ id: "", scenario: "Default", chatType: "", properties: {}, version: 1, referral: { cmmid: "cmmnxawun8n" },
                    callerInfo: { scope: "None", entryPoint: "SimpleCollabList" }, serverVariants: [] })) }) })
        }
    }
    // Another chat opened from anywhere closes Copilot's page.
    Connections { target: backend; function onCurrentChatIdChanged() { chatList.copilotOpen = false } }
    MentionsView {
        id: mentionsView
        visible: rail.current === "chat" && chatList.mentionsOpen
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: chatList.right; right: parent.right }
        items: backend.activityJson ? JSON.parse(backend.activityJson) : []
        chats: chatList.chats
        teams: quickView.teams
        myName: backend.userName
        enterToOpen: window.enterToShow
        // A mention opens its chat beside the list (the view marks it read).
        onOpenMention: item => {
            if (item.thread_id) {
                const c = chatList.chats.find(c => c.id === item.thread_id)
                backend.selectChat(item.thread_id, c ? c.name : (mentionsView.placeOf(item) || "Chat"))
            }
        }
    }
    // Quick views ▸ Followed threads / Saved: the list, and the picked
    // item's chat or channel beside it.
    // A chat opened from anywhere else (search, activity, a link) closes
    // the Requests pane unless it is one of the requests.
    Connections {
        target: backend
        function onCurrentChatIdChanged() {
            if (!chatList.requestsOpen) return
            const id = backend.currentChatId
            if (chatList.requests.some(r => r.id === id)) requestsView.selectedId = id
            else chatList.requestsOpen = false
        }
    }
    /// Teams free's Requests pane takes the chat list's place in a narrow
    /// window, with a back arrow to the list, and opens beside the list in
    /// a wider one (Teams 26304 resized on testpc2, 2026-11-29: in place at
    /// 960, 980 and 1000 px, beside at 1024 and wider).
    readonly property real requestsInPlaceBelow: 1024
    readonly property bool requestsInPlace: rail.current === "chat" && chatList.requestsOpen && window.width < requestsInPlaceBelow
    RequestsView {
        id: requestsView
        visible: rail.current === "chat" && chatList.requestsOpen
        inPlace: window.requestsInPlace
        listWidth: chatList.width
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: inPlace ? rail.right : chatList.right; right: parent.right }
        requests: chatList.requests
        onOpenRequest: (id, name) => { requestsView.selectedId = id; backend.selectChat(id, name) }
        onBack: chatList.requestsOpen = false
    }
    QuickListView {
        id: quickView
        // (Discover has a view of its own; TASK-0365's change left Reminders
        // showing Followed threads.)
        kind: chatList.quickOpen === "saved" || chatList.quickOpen === "reminders" ? chatList.quickOpen : "followed"
        chats: chatList.chats
        visible: rail.current === "chat" && !!chatList.quickOpen && chatList.quickOpen !== "discover"
        enterToOpen: window.enterToShow
        // (With the thread view's Copilot open the list takes the chat
        // list's place.)
        compact: !!followedPost && followedPost.visible && followedPost.copilotOpen
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: compact ? rail.right : chatList.right; right: parent.right }
        /// The followed post shown beside the list (Teams' single-thread
        /// view), or null.
        property var threadPick: null
        onVisibleChanged: if (!visible) threadPick = null
        onKindChanged: threadPick = null
        onBackRequested: if (followedPost) followedPost.copilotOpen = false
        onOpenItem: item => window.leaving(() => quickView.openPicked(item))
        // A reminder's Open in new window: a channel post's conversation in
        // a thread window, a chat in a chat window.
        onOpenInWindow: item => {
            const c = item.channel ? quickView.channelOf(item.thread_id) : null
            if (c) {
                const w = followedWindowComponent.createObject(null, { channelId: item.thread_id, rootId: item.reply_chain || item.message_id, teamId: c.team.id, teamName: c.team.name, channelName: c.name, myName: backend.userName })
                w.closing.connect(() => w.destroy())
                w.joinMeeting.connect((url, title) => needPreJoin().openFor(url, title, "", ""))
                w.openMeetingDetails.connect((url, start) => { rail.current = "calendar"; needCalendar().showMeeting(url, "", start, true) })
                w.show()
                return
            }
            const chat = chatList.chats.find(x => x.id === item.thread_id)
            window.openChatWindow(item.thread_id, chat ? chat.name : quickView.titleOf(item), chat ? chat.peerMri || "" : "", chat ? chat.presence || "" : "")
        }
        function openPicked(item) {
            // A channel's thread: Teams' post view in the list's right
            // (TASK-0265, measured on winpc 2026-11-24); a Threads
            // channel's thread shows under the same header as a chat.
            const t = item.channel ? quickView.teams.find(t => (t.channels || []).some(c => c.id === item.thread_id)) : null
            const ch = t ? t.channels.find(c => c.id === item.thread_id) : null
            if (quickView.followed && ch && item.reply_chain) {
                quickView.threadPick = item
                return
            }
            quickView.threadPick = null
            const c = chatList.chats.find(c => c.id === item.thread_id)
            backend.selectChat(item.thread_id, c ? c.name : quickView.titleOf(item))
        }
    }
    // Followed threads' single-thread view (Teams' channel L2 from a
    // slice): 512 wide at 1280 beside the list; with Copilot open the list
    // moves to the chat list's place and the post narrows beside the pane.
    LazyView {
        id: followedPostHolder
        shown: quickView.visible && !!quickView.threadPick
        // (Shown once made: what it does on showing runs as before.)
        visible: status === Loader.Ready && shown
        anchors { top: appBanner.bottom; bottom: statusBar.top }
        x: quickView.x + quickView.paneWidth
        width: visible ? parent.width - x : 0
        sourceComponent: Component {
            PostThread {
                id: followedPostSelf
                canOpenFiles: true
                onOpenFileRequested: f => fileViewer.show(f)
                readonly property var pick: quickView.threadPick
                readonly property var team: pick ? quickView.teams.find(t => (t.channels || []).some(c => c.id === pick.thread_id)) || null : null
                readonly property var channel: team ? team.channels.find(c => c.id === pick.thread_id) : null
                inPane: true
                slice: true
                channelId: pick ? pick.thread_id : ""
                rootId: pick ? pick.reply_chain : ""
                teamId: team ? team.id : ""
                teamName: team ? team.name : ""
                channelName: channel ? (channel.general ? qsTr("General") : channel.name) : ""
                chatThread: !!channel && channel.layout === "Conversational"
                myName: backend.userName
                onJoinMeeting: (url, title) => needPreJoin().openFor(url, title, "", "")
                onOpenMeetingDetails: (url, start) => { if (url) { rail.current = "calendar"; needCalendar().showMeeting(url, "", start, true) } }
                onGoToChannel: {
                    const id = channelId, name = channelName
                    quickView.threadPick = null
                    chatList.quickOpen = ""
                    backend.selectChat(id, name)
                }
                onPopOut: {
                    const w = followedWindowComponent.createObject(null, { channelId: channelId, rootId: rootId, teamId: teamId, teamName: teamName, channelName: channelName, myName: myName })
                    w.closing.connect(() => w.destroy())
                    w.joinMeeting.connect((url, title) => needPreJoin().openFor(url, title, "", ""))
                    w.openMeetingDetails.connect((url, start) => { rail.current = "calendar"; needCalendar().showMeeting(url, "", start, true) })
                    w.show()
                }
                onAgentStoreRequested: id => agentStore.open()
            }
        }
    }
    readonly property var followedPost: followedPostHolder.item
    function needFollowedPost() { return followedPostHolder.get() }
    // A Threads channel's followed thread (measured on winpc 2026-11-24,
    // TASK-0265): under the post view's header, the thread as a chat
    // (Teams' message pane: 32 in, no "{N} replies" line) with the "Send
    // to: thread only" compose 32 in; Copilot's pane stays at the right.
    // (Made the first time it shows: a Conversation is thousands of
    // objects, too many to make at start-up for a view seldom used;
    // TASK-0484.)
    readonly property var followedChat: followedChatLoader.item
    Loader {
        id: followedChatLoader
        readonly property bool wanted: !!followedPost && followedPost.visible && followedPost.chatThread
        property bool made: false
        onWantedChanged: if (wanted) made = true
        visible: wanted
        active: made || wanted
        x: followedPostHolder.x; y: followedPostHolder.y + 61
        width: visible ? followedPost.viewW : 0; height: followedPostHolder.height - 61
        sourceComponent: Component {
            Conversation {
                id: followedChat
                readonly property string threadKey: followedPost.chatThread && followedPost.rootId ? followedPost.channelId + ";messageid=" + followedPost.rootId : ""
                anchors.fill: parent
                pane: true
                threadPane: true
                hideHeader: true
                paneComposeGut: 32
                threadRepliesDivider: false
                composeSendToInline: true
                paneTitle: ""
                chatName: followedPost.headerTitle
                chatId: threadKey
                threadRoot: followedPost.rootId
                threadChannel: followedPost.channelId
                isGroup: true
                teamId: followedPost.teamId; teamName: followedPost.teamName
                myName: backend.userName
                messages: visible ? followedPost.thread : []
                onSuggestedAction: (m, a) => conversation.suggestedAction(m, a)
                onAgentMeeting: (op, m, e, c) => conversation.agentMeeting(op, m, e, c)
                onOpenImageViewer: (l, i, m) => conversation.openImageViewer(l, i, m)
                onReact: (id, key, on) => backend.toggleReaction(id, key, on)
                onDeleteMessage: id => backend.deleteMessage(id)
                onEditMessage: (id, text) => backend.editMessage(id, text)
                onJoinMeetingRequested: (url, title) => needPreJoin().openFor(url, title, "", "")
                // Ask Copilot: the post view's Copilot pane beside it.
                askCopilotHere: followedPost.copilotAvailable && visible
                onAskCopilotElsewhere: m => followedPost.askCopilot(m)
            }
        }
    }
    Component { id: followedWindowComponent; ThreadWindow {} }
    // Activity's channel item (a reply, mention or reaction in a channel):
    // Teams' post view beside the feed (its channel L2, measured on winpc
    // 2026-11-30, TASK-0409): the team's picture, the channel's name over
    // the post's subject, Go to channel and Open in new window, Copilot,
    // Find in post and More; the post and its replies with the item's
    // message deep-linked (scrolled to the middle, or Teams' banner when
    // it is gone); "Reply in thread". A Threads channel's thread shows as
    // a chat under the header (activityChat), as Followed threads' does.
    // Go to channel opens the channel in Chat at the post.
    property var activityPost: null
    /// A Channel Agent's Schedule meeting / Edit, for the conversation it
    /// came from (the main conversation's, or Activity's thread's channel).
    function agentMeetingIn(chatId, op, m, e, c) {
        const teams = backend.teamsJson ? JSON.parse(backend.teamsJson) : []
        const t = teams.find(t => (t.channels || []).some(ch => ch.id === chatId))
        const ch = t ? t.channels.find(ch => ch.id === chatId) : null
        const channel = ch ? { teamId: t.id, teamName: t.name, channelId: ch.id, channelName: ch.name } : null
        // The agent's body is text: into the form's rich editor escaped, as
        // the Schedule path below sends it.
        if (op === "edit") { rail.current = "calendar"; needCalendar().newAgentMeeting(channel, c.subject, c.start, c.duration, c.body ? "<p>" + theme.esc(c.body) + "</p>" : ""); return }
        const s = new Date(c.start), end = new Date(s.getTime() + (c.duration || 30) * 60000)
        const iso = d => { const z = -d.getTimezoneOffset(), p = n => (n < 10 ? "0" : "") + n; return d.getFullYear() + "-" + p(d.getMonth() + 1) + "-" + p(d.getDate()) + "T" + p(d.getHours()) + ":" + p(d.getMinutes()) + ":00" + (z >= 0 ? "+" : "-") + p(Math.floor(Math.abs(z) / 60)) + ":" + p(Math.abs(z) % 60) }
        window.agentMeetingPending = { m: m, e: e }
        backend.calendarAction("schedule", JSON.stringify({ form: { subject: c.subject || "", start: iso(s), end: iso(end), allDay: false, attendees: [], location: c.location || "", bodyHtml: c.body ? "<p>" + theme.esc(c.body) + "</p>" : "", online: true, channel: channel, showAs: "Busy", editingId: "", sendPersonalInvites: false, timeZone: "", templateId: "", guests: [] } }))
    }
    /// The post an Activity item opens, or null (a chat's item, or a
    /// channel OST doesn't list: the conversation opens instead).
    function activityPostOf(item) {
        if (!item || !item.reply_chain || !/^[0-9]+$/.test(item.reply_chain)) return null
        const teams = backend.teamsJson ? JSON.parse(backend.teamsJson) : []
        const team = teams.find(t => (t.channels || []).some(c => c.id === item.thread_id))
        if (!team) return null
        const ch = team.channels.find(c => c.id === item.thread_id)
        return { channelId: item.thread_id, rootId: item.reply_chain, messageId: item.message_id || "",
                 teamId: team.id, teamName: team.name, channelName: ch.general ? qsTr("General") : ch.name,
                 threaded: ch.layout === "Conversational" || !!item.threaded }
    }
    LazyView {
        id: activityPostHolder
        shown: rail.current === "activity" && !!window.activityPost && activityView.selectedId.length > 0
        // (Shown once made: what it does on showing runs as before.)
        visible: status === Loader.Ready && shown
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: activityView.right; right: parent.right }
        sourceComponent: Component {
            PostThread {
                id: activityPostViewSelf
                canOpenFiles: true
                onOpenFileRequested: f => fileViewer.show(f)
                readonly property var pick: window.activityPost
                inPane: true
                channelId: pick ? pick.channelId : ""
                rootId: pick ? pick.rootId : ""
                deeplinkId: pick && !pick.threaded ? pick.messageId : ""
                teamId: pick ? pick.teamId : ""
                teamName: pick ? pick.teamName : ""
                channelName: pick ? pick.channelName : ""
                chatThread: !!pick && pick.threaded
                readsChatThread: true
                myName: backend.userName
                onJoinMeeting: (url, title) => needPreJoin().openFor(url, title, "", "")
                onOpenMeetingDetails: (url, start) => { if (url) { rail.current = "calendar"; needCalendar().showMeeting(url, "", start, true) } }
                function openChannel() {
                    const id = channelId, name = channelName
                    window.activityPost = null
                    rail.current = "chat"
                    // As picking it in the chat list: the channel shows, not a
                    // Chat subview.
                    window.composing = false
                    chatList.copilotOpen = false; chatList.draftsOpen = false; chatList.mentionsOpen = false; chatList.quickOpen = ""
                    chatList.requestsOpen = false; chatList.yourTeamsOpen = false; chatList.communityOpen = ""; window.manage = null; window.manageTeamId = ""
                    backend.selectChat(id, name)
                }
                onGoToChannel: {
                    const post = rootId
                    openChannel()
                    conversation.showChannelPost(post)
                }
                // A channel meeting's Attendance card (to its organizer): the
                // channel's Attendance view, as from the channel.
                onOpenAttendance: (organizer, message, call) => {
                    openChannel()
                    conversation.channelAttendance = { organizer: organizer, message: message, call: call }
                }
                onPopOut: {
                    const w = followedWindowComponent.createObject(null, { channelId: channelId, rootId: rootId, teamId: teamId, teamName: teamName, channelName: channelName, myName: myName })
                    w.closing.connect(() => w.destroy())
                    w.joinMeeting.connect((url, title) => needPreJoin().openFor(url, title, "", ""))
                    w.openMeetingDetails.connect((url, start) => { rail.current = "calendar"; needCalendar().showMeeting(url, "", start, true) })
                    w.show()
                }
                onAgentStoreRequested: id => agentStore.show(id, true)
                onShowInChat: (id, terms) => { if (!activityChat) return; activityChat.findMark = { id: id, terms: terms }; activityChat.jumpToMessage(id) }
            }
        }
    }
    readonly property var activityPostView: activityPostHolder.item
    function needActivityPost() { return activityPostHolder.get() }
    // (Made the first time a Threads channel's thread shows here; see
    // followedChat.)
    readonly property var activityChat: activityChatLoader.item
    Loader {
        id: activityChatLoader
        readonly property bool wanted: !!activityPostView && activityPostView.visible && activityPostView.chatThread
        property bool made: false
        onWantedChanged: if (wanted) made = true
        visible: wanted && !(activityPostView.finding && !activityPostView.viewingFound) && !activityPostView.copilotCovers
        active: made || wanted
        x: activityPostHolder.x; y: activityPostHolder.y + 61
        width: visible ? activityPostView.viewW : 0; height: activityPostHolder.height - 61
        sourceComponent: Component {
            Conversation {
                id: activityChat
                readonly property string threadKey: activityPostView.chatThread && activityPostView.rootId ? activityPostView.channelId + ";messageid=" + activityPostView.rootId : ""
                // (Under the post view's Find in post results and a full-width
                // Copilot, which belong to the post view: hidden while they show.)
                ownRoster: true
                anchors.fill: parent
                pane: true
                threadPane: true
                hideHeader: true
                paneComposeGut: 32
                threadRepliesDivider: false
                composeSendToInline: true
                paneTitle: ""
                chatName: activityPostView.headerTitle
                chatId: threadKey
                threadRoot: activityPostView.rootId
                threadChannel: activityPostView.channelId
                isGroup: true
                teamId: activityPostView.teamId; teamName: activityPostView.teamName
                myName: backend.userName
                messages: visible ? activityPostView.thread : []
                // ("Last read" where the thread was read to when it opened.)
                threadLastReadAfter: activityPostView.lastReadBefore !== "" ? activityPostView.readAtOpen : 0
                // A bot's suggested action acts on this thread, not on whatever
                // chat the main conversation has open.
                onSuggestedAction: (m, action0) => {
                    const channel = activityPostView.channelId, root = activityPostView.rootId
                    const action = Object.assign({}, action0, { mentions: (action0.mentions || []).map(x => Object.assign({}, x, { appId: x.appId || (x.mri === m.sender_mri ? (m.sender_app || "") : "") })) })
                    const ctx = app => JSON.stringify({ thread_id: channel, server_message_id: m.id, client_message_id: m.client_message_id || "", bot_mri: m.sender_mri, app_id: app, message_type: "Text" })
                    if (action.kind === "openUrl") { backend.openExternal(action.url); return }
                    if (action.kind === "invoke") { backend.suggestedInvoke(m.id, ctx(""), action.name, action.value); return }
                    if (action.kind === "odsl") {
                        backend.suggestedInvoke(m.id, ctx(m.sender_app || ""), "odsl/statementExecuted",
                            JSON.stringify({ statement: action.statement, statementIndex: action.statementIndex, suggestedActionIndex: action.suggestedActionIndex, result: action.result }))
                        return
                    }
                    if (action.kind === "imBack") {
                        const esc = s => theme.esc(s || "")
                        const target = m.sender_app ? "mention-bot:" + m.sender_mri + "|" + m.sender_app : "mention:" + m.sender_mri
                        backend.sendThreadReply(channel, root, '<p><a href="' + esc(target) + '">' + esc(m.sender) + '</a>&nbsp;' + esc(action.text) + '</p>', "[]", "", false)
                        return
                    }
                    if (action.kind === "botMention") Object.assign(action, { mentions: [{ mri: m.sender_mri, name: m.sender, appId: m.sender_app || "" }], quote: m })
                    activityChat.applySuggestion(action)
                }
                onAgentMeeting: (op, m, e, c) => window.agentMeetingIn(activityPostView.channelId, op, m, e, c)
                onOpenImageViewer: (l, i, m) => window.showImages(activityChat, l, i, m)
                onOpenFileRequested: f => fileViewer.show(f)
                // A card's imBack (Hero / List / Adaptive): a reply in this thread.
                onSend: text => backend.sendThreadReply(activityPostView.channelId, activityPostView.rootId, "<p>" + theme.esc(text) + "</p>", "[]", "", false)
                // Add agent: the store for the thread's channel.
                onOpenAgentStore: (id, isChannel) => agentStore.show(activityPostView.channelId, true)
                // Another item's thread: nothing attached for one thread goes to
                // another (the draft text is kept per thread already).
                onChatIdChanged: clearAttachments()
                onReact: (id, key, on) => backend.toggleReaction(id, key, on)
                onDeleteMessage: id => backend.deleteMessage(id)
                onEditMessage: (id, text) => backend.editMessage(id, text)
                onJoinMeetingRequested: (url, title) => needPreJoin().openFor(url, title, "", "")
                askCopilotHere: activityPostView.copilotAvailable && visible
                onAskCopilotElsewhere: m => activityPostView.askCopilot(m)
                // The item's message (a reply in the thread) brought into view once
                // the thread's messages are there.
                readonly property string seekTarget: activityPostView.pick && activityPostView.pick.threaded && activityPostView.pick.messageId !== activityPostView.rootId ? activityPostView.pick.messageId : ""
                property string seekDone: ""
                onSeekTargetChanged: { seekDone = ""; Qt.callLater(seekPick) }
                onMessagesChanged: Qt.callLater(seekPick)
                function seekPick() {
                    if (!seekTarget || seekDone === seekTarget || !visible) return
                    if (!messages.some(m => m.id === seekTarget)) return
                    seekDone = seekTarget
                    jumpToMessage(seekTarget)
                    console.info("POSTVIEW thread deeplink", seekTarget)
                }
            }
        }
    }
    // Quick views ▸ Discover: Teams' suggested channel posts.
    // Made when first opened (TASK-0492).
    LazyView {
        id: discoverHolder
        shown: rail.current === "chat" && chatList.quickOpen === "discover"
        // (Shown once made: what it does on showing runs as before.)
        visible: status === Loader.Ready && (rail.current === "chat" && chatList.quickOpen === "discover")
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: chatList.right; right: parent.right }
        sourceComponent: Component {
            DiscoverView {
                id: discoverViewSelf
                myName: backend.userName
                onOpenChannel: (id, name) => { chatList.quickOpen = ""; backend.selectChat(id, name) }
                onTellUsWhy: window.openFeedback("problem", "Discover", "")
                onOpenImage: (l, i, m) => conversation.openImageViewer(l, i, m)
            }
        }
    }
    readonly property var discoverView: discoverHolder.item
    function needDiscover() { return discoverHolder.get() }
    DraftsView {
        id: draftsView
        visible: rail.current === "chat" && chatList.draftsOpen
        anchors { top: appBanner.bottom; bottom: statusBar.top; left: chatList.right; right: parent.right }
        drafts: backend.draftsJson ? JSON.parse(backend.draftsJson) : []
        onOpenDraft: (id, name) => { chatList.draftsOpen = false; backend.selectChat(id, name) }
    }
    // While your newest message in the open chat is still unread, re-check
    // the other person's read horizon now and then (push covers most cases).
    Timer {
        interval: 20000; repeat: true
        running: backend.windowActive && backend.currentChatId.length > 0 && rail.current === "chat" && (() => {
            const msgs = backend.messagesJson ? JSON.parse(backend.messagesJson) : []
            const mine = msgs.filter(m => m.mine && m.kind === "message")
            return mine.length > 0 && !mine[mine.length - 1].seen
        })()
        onTriggered: backend.refreshReceipts()
    }
    LazyView {
        id: settingsHolder
        shown: rail.current === "settings"
        // (Shown once made: what it does on showing runs as before.)
        visible: status === Loader.Ready && (rail.current === "settings")
        anchors { top: appBanner.bottom; bottom: parent.bottom; left: rail.right; right: parent.right }
        sourceComponent: Component {
            SettingsView {
                id: settingsViewSelf
                onShowShortcuts: needShortcutsDialog().open()
                onFeedbackRequested: (kind, area, context) => window.openFeedback(kind, area, context)
                myPresence: titleBar.presence
            }
        }
    }
    readonly property var settingsView: settingsHolder.item
    function needSettings() { return settingsHolder.get() }
    ActivityView {
        id: activityView
        visible: rail.current === "activity"
        anchors { top: appBanner.bottom; bottom: parent.bottom; left: rail.right }
        items: backend.activityJson ? JSON.parse(backend.activityJson) : []
        enterToOpen: window.enterToShow
        onMarkAllRead: {
            for (const it of items) if (it.unread) backend.markActivityItemRead(it.id)
            backend.markActivityRead()
        }
        onNotificationSettings: window.launchSettings("notifications")
        // An item opens its chat or channel beside the feed; a missed call
        // or voicemail opens Calls there, its History on Missed or Voicemail
        // (Teams' activity navigation target "calls", defaultFilter
        // MissedCalls / Voicemail).
        onOpenItem: item => {
            // (Picking messages to forward in the post view: Teams asks
            // Discard and leave first.)
            if (activityPostView && activityPostView.visible && activityPostView.selecting) { activityPostView.guardLeave(() => activityView.openItem(item)); return }
            selectedId = item.id
            selectedKind = item.kind || ""
            backend.markActivityItemRead(item.id)
            window.activityPost = null
            if (item.kind === "missedCall" || item.kind === "voicemail") {
                needCalls().showFilter(item.kind === "voicemail" ? "voicemail" : "missed")
                backend.loadCalls()
                return
            }
            // A channel's item: its post view (Teams' channel L2).
            const post = window.activityPostOf(item)
            if (post) { window.activityPost = post; return }
            if (item.thread_id) {
                const c = chatList.chats.find(c => c.id === item.thread_id)
                backend.selectChat(item.thread_id, c ? c.name : (item.actor_name || "Chat"))
            } else if ((item.actor_mri || "").startsWith("8:orgid:")) {
                backend.openChatWith(item.actor_mri.slice(8), item.actor_name)
            }
        }
        onChatWith: item => {
            if (!(item.actor_mri || "").startsWith("8:orgid:")) return
            rail.current = "chat"
            backend.openChatWith(item.actor_mri.slice(8), item.actor_name)
        }
        onCallBack: item => {
            if (!(item.actor_mri || "").startsWith("8:orgid:")) return
            rail.current = "chat"
            backend.openChatWith(item.actor_mri.slice(8), item.actor_name)
            window.callAfterOpen = true
        }
    }
    // "Call" from a missed call: place the call once the chat is open.
    property bool callAfterOpen: false
    Connections {
        target: backend
        function onCurrentChatIdChanged() {
            if (window.callAfterOpen && backend.currentChatId) { window.callAfterOpen = false; backend.startCall() }
        }
    }
    // Teams' app details and Share form for apps shared in chats.
    LazyObject {
        id: appDetailsHolder
        parentItem: window.contentItem
        component: Component {
            AppDetailsDialog {
                id: appDetailsSelf
                offerOpen: true
                onShareApp: id => needAppShare().start(id)
                onOpenApp: (id, name) => window.openAppById(id, name)
                onBackToStore: agentStore.open()
                onAddedTo: r => {
                    if (r.notificationOnly) aboutBot.open()
                    else if (r.bot && backend.currentChatId === r.conversation) conversation.mentionBot(r.name, "28:" + r.bot)
                }
            }
        }
    }
    readonly property var appDetails: appDetailsHolder.item
    function needAppDetails() { return appDetailsHolder.get() }
    LazyObject {
        id: appShareHolder
        parentItem: window.contentItem
        component: Component {
            ShareForm { id: appShareSelf }
        }
    }
    readonly property var appShare: appShareHolder.item
    function needAppShare() { return appShareHolder.get() }
    OneDriveShare { id: oneDriveShare }
    // Teams' in-context Store behind the @ picker's "Add agent". An app's
    // details open in its place; their Back returns to it, and Add puts
    // the app in the conversation.
    AgentStore {
        id: agentStore
        onOpenApp: id => { agentStore.close(); needAppDetails().show(id, { id: agentStore.conversationId, channel: agentStore.channel }) }
        onGetMoreApps: rail.current = "add"
        onManageApps: window.manageConversationApps(agentStore.channel)
    }
    // Manage your apps from an in-context Store: the chat's apps, or the
    // channel's team's.
    function manageConversationApps(channel) {
        if (channel && conversation.teamId) window.openManageTeam(conversation.teamId, "apps")
        else conversation.manageApps = true
    }
    // Teams' Add a tab (the header's "+"): the picker, then the app's tab
    // configuration (Back returns to the picker).
    /// A channel meeting's Add a tab: `home` is its post
    /// ("<channel>;messageid=<post>"), where the tab goes.
    function openMeetingTabPicker(home, calendar) {
        tabConfig.meetingCalendar = calendar || needCalendar()
        const channel = home.split(";")[0]
        const teams = backend.teamsJson ? JSON.parse(backend.teamsJson) : []
        const t = teams.find(t => (t.channels || []).some(c => c.id === channel))
        tabPicker.showTabs(home, "channelMeeting", t ? (t.thread_id || "") : "")
    }
    AgentStore {
        id: tabPicker
        // (A channel meeting's app goes to its channel.)
        readonly property bool meetingPost: kind === "channelMeeting"
        onOpenApp: id => { tabPicker.close(); needAppDetails().show(id, { id: tabPicker.meetingPost ? tabPicker.conversationId.split(";")[0] : tabPicker.conversationId, channel: tabPicker.channel || tabPicker.meetingPost }) }
        onGetMoreApps: rail.current = "add"
        onManageApps: window.manageConversationApps(tabPicker.channel)
        onPickTabApp: app => {
            tabPicker.close()
            tabConfig.meetingTeamThread = tabPicker.meetingPost ? tabPicker.teamThread : ""
            tabConfig.start(app, tabPicker.conversationId, tabPicker.channel ? conversation.teamId : "", tabPicker.channel)
        }
    }
    TabConfigDialog {
        id: tabConfig
        property string meetingTeamThread: ""
        /// The calendar whose channel meeting's tabs are being set (the main
        /// window's or the Calendar window's): its form reloads them.
        property var meetingCalendar: null
        teamThread: meetingPost ? meetingTeamThread : conversation.isChannel ? conversation.teamThread : ""
        onBack: {
            if (backTo) { const a = backTo; rail.current = "add"; needStore().quickStartShow(a) }
            else tabPicker.reopen()
        }
        // A tab's Settings saved: the tabs read again and the tab's page
        // framed afresh at its new address.
        onUpdated: tabId => { if (meetingPost) { (meetingCalendar || needCalendar()).reloadMeetingTabs(); return } conversation.tabRevision++; conversation.reloadTabs() }
        onAbout: app => tabConfigAbout.start({ app_id: app.id, name: app.name })
        onSaved: tabId => {
            if (eventApp && eventsView.item) eventsView.item.townhallAppAdded()
            if (meetingPost) (meetingCalendar || needCalendar()).reloadMeetingTabs()
        }
    }
    TabAboutDialog { id: tabConfigAbout }
    /// The Store's quick-start dialog's Go (Teams' contextless install):
    /// open the place, then set the app's tab up there, or add the app
    /// (its bot or connector) and, for a bot, start an @mention.
    property var pendingUse: null
    function useAppIn(app, place) {
        // A channel meeting (pickable only for apps with meeting support in
        // teams) takes the app in its channel.
        const channel = place.kind === "channel" || !!place.channelMeeting
        rail.current = "chat"
        // As picking it in the chat list: the place shows, not a subview.
        window.composing = false
        chatList.copilotOpen = false; chatList.draftsOpen = false; chatList.mentionsOpen = false; chatList.quickOpen = ""
        chatList.yourTeamsOpen = false; window.manage = null; window.manageTeamId = ""
        backend.selectChat(place.id, place.name)
        if (place.channelMeeting ? app.team_tab || app.channel_meeting_tab : channel ? app.team_tab : place.kind === "meeting" ? app.meeting_tab : app.chat_tab) {
            pendingUse = null
            tabConfig.start({ id: app.id, name: app.name, icon: app.icon || "", config_url: app.config_url || "" }, place.id, channel ? place.teamId : "", channel)
            // Back returns to the quick-start dialog it came from.
            tabConfig.backTo = app
        } else {
            pendingUse = { app: app.id, conversation: place.id, name: app.name }
            backend.addApp(app.id, place.id, channel)
        }
    }
    Connections {
        target: backend
        function onAppAddedJsonChanged() {
            const u = window.pendingUse
            if (!u) return
            let a = null
            try { a = JSON.parse(backend.appAddedJson || "null") } catch (e) { a = null }
            if (!a || a.app !== u.app || a.conversation !== u.conversation || a.busy) return
            window.pendingUse = null
            if (!a.ok) { window.showToast({ text: qsTr("Something went wrong and we couldn't add %1.").arg(u.name), intent: "error" }); return }
            if (a.notificationOnly) aboutBot.open()
            else if (a.bot && backend.currentChatId === a.conversation) conversation.mentionBot(a.name, "28:" + a.bot)
        }
    }
    // Teams' "About this bot" after adding a bot that only notifies; other
    // bots start an @mention in the compose box, as Teams does.
    AboutBotDialog { id: aboutBot }
    /// Open an app OST has (by Teams app id or name); the rest in Teams on
    /// the web.
    function openAppById(id, name) {
        const byId = { "5a0e35f9-d3c8-45b6-9dd9-983ab47f1b83": "help" }
        const byName = { "Planner": "planner", "OneNote": "onenote", "People": "people", "Whiteboard": "whiteboard", "Clipchamp": "clipchamp", "Help": "help" }
        const links = backend.appLinksJson ? JSON.parse(backend.appLinksJson) : ({})
        const key = byId[id] || byName[name || (links[id] ? links[id].name : "")] || ""
        if (key) rail.openApp(key)
        else backend.openExternal("https://teams.microsoft.com/l/app/" + encodeURIComponent(id))
    }
    Conversation {
        id: conversation
        // (Squeezed to nothing while a thread with Copilot takes its place.)
        clip: threadsPane.shown && threadsPane.copilotOpen
        // Sent from a chat shown in the new chat form: the form is done.
        onComposeSent: if (window.composing) window.composing = false
        onToastRequested: d => window.showToast(d)
        onOpenFileRequested: f => fileViewer.show(f)
        onOpenAppDetails: id => needAppDetails().show(id)
        onOpenEventHighlights: (title, startMs) => eventsView.openEventHighlights(title, startMs)
        // (Teams opens it in a window of its own, titled with the chat.)
        onOpenChatForAttendance: (id, title) => {
            const c = chatStore.byId[id]
            window.openChatWindow(id, c && c.name ? c.name : title, "", "", true)
        }
        onShareApp: id => needAppShare().start(id)
        // Meeting details: the meeting in the calendar.
        onOpenMeetingDetails: (url, ical, start) => { rail.current = "calendar"; needCalendar().showMeeting(url, ical, start) }
        onOpenMeetingPage: (url, start) => { rail.current = "calendar"; needCalendar().showMeeting(url, "", start, true) }
        onOpenAppById: id => window.openAppById(id, "")
        onOpenAgentStore: (id, isChannel) => agentStore.show(id, isChannel)
        onOpenTabPicker: (id, kind, team) => tabPicker.showTabs(id, kind, team)
        onUpdateTabRequested: t => tabConfig.startUpdate(t, conversation.chatId, conversation.teamId, conversation.isChannel)
        teamThread: {
            const teams = backend.teamsJson ? JSON.parse(backend.teamsJson) : []
            const t = teams.find(t => t.channels.some(c => c.id === backend.currentChatId))
            return t ? (t.thread_id || "") : ""
        }
        // A channel's Meet now: Teams' pre-join, titled for the channel.
        onChannelMeetNow: needPreJoin().openMeetNow(conversation.chatId, qsTr("Meeting in \"%1\"").arg(conversation.chatName))
        onReplyMeetNow: rootId => needPreJoin().openMeetNow(conversation.chatId, qsTr("Meeting in \"%1\"").arg(conversation.chatName), rootId)
        onOpenChannelWindow: id => window.openChannelWindow(id)
        onChannelWorkflows: id => window.openWorkflows(id)
        onManageChannel: id => window.openManageChannel(id)
        onManageTeamMembers: id => window.openManageTeam(id, "members")
        myName: backend.userName
        visible: (rail.current === "chat" && !chatList.draftsOpen && !chatList.copilotOpen && !chatList.communityOpen && (!chatList.mentionsOpen || mentionsView.selectedId.length > 0) && (!chatList.quickOpen || (quickView.selectedKey.length > 0 && !quickView.threadPick)) && (!chatList.requestsOpen || requestsView.selectedId.length > 0) && !manageChannelHolder.visible && !manageTeamHolder.visible && !yourTeamsHolder.visible && !window.teamPage)
            || (rail.current === "activity" && activityView.selectedId.length > 0 && !window.activityCalls && !window.activityPost)
        chatId: backend.currentChatId
        anchors { top: appBanner.bottom; bottom: statusBar.top; right: chatCopilot.left
            left: conversation.tabExpanded || conversation.channelAttendance ? rail.right : rail.current === "activity" ? activityView.right : chatList.right
            leftMargin: rail.current === "chat" && (chatList.mentionsOpen || !!chatList.quickOpen) ? mentionsView.paneWidth : rail.current === "chat" && chatList.requestsOpen ? (requestsView.inPlace ? 1 : requestsView.paneWidth + 1) : 0 }
        chatName: backend.currentChatName
        // A group chat you left (Teams keeps it listed): its roster without
        // you, the box disabled with Teams' words.
        readonly property bool notMember: { const m = backend.chatMembersJson ? JSON.parse(backend.chatMembersJson) : []; return m.length > 0 && !m.some(x => x.me) && backend.currentChatId.endsWith("@thread.v2") }
        composeDisabled: notMember
        composeDisabledText: notMember ? qsTr("You can't send messages because you are not a member of the chat.") : ""
        isChannel: backend.currentChatId.endsWith("@thread.tacv2")
        isSelf: backend.currentChatId === "48:notes"
        isGroup: window.chatIsGroup(backend.currentChatId)
        teamName: {
            const teams = backend.teamsJson ? JSON.parse(backend.teamsJson) : []
            const t = teams.find(t => t.channels.some(c => c.id === backend.currentChatId))
            return t ? t.name : ""
        }
        teamId: {
            const teams = backend.teamsJson ? JSON.parse(backend.teamsJson) : []
            const t = teams.find(t => t.channels.some(c => c.id === backend.currentChatId))
            return t ? t.id : ""
        }
        scheduled: { try { return JSON.parse(backend.scheduledJson || "[]") } catch (e) { return [] } }
        channelLayout: {
            const teams = backend.teamsJson ? JSON.parse(backend.teamsJson) : []
            for (const t of teams) { const c = (t.channels || []).find(c => c.id === backend.currentChatId); if (c) return c.layout || "" }
            return ""
        }
        onJoinMeetingRequested: (url, title) => needPreJoin().openFor(url, title, "", "")
        onOpenThread: rootId => {
            threadsPane.channelId = backend.currentChatId
            threadsPane.openThread(rootId)
        }
        // A bot's suggested action (Action.Compose): in a threads channel
        // Teams opens the message's thread with the text in its reply box
        // ("Send to: thread only"); elsewhere it goes to the compose box.
        // Teams' other kinds (763654 `eo`): imBack sends "@bot {text}"
        // (to the message's thread in a channel), Action.Submit sends the
        // bot an invoke, openUrl opens the address.
        // A Channel Agent's meeting (Teams 212672): Schedule Meeting makes it
        // in the channel (createTeamEvent) and tells the agent
        // ({eventId, meetingStatus: SCHEDULED}); Edit opens the scheduling
        // form with it.
        onAgentMeeting: (op, m, e, c) => window.agentMeetingIn(backend.currentChatId, op, m, e, c)
        onSuggestedAction: (m, action0) => {
            // Teams resolves a bot mention's app from the bot's installed
            // app when the action doesn't carry it (SuggestedActionsParser):
            // here the message's own app.
            const action = Object.assign({}, action0, { mentions: (action0.mentions || []).map(x => Object.assign({}, x, { appId: x.appId || (x.mri === m.sender_mri ? (m.sender_app || "") : "") })) })
            if (action.kind === "openUrl") { backend.openExternal(action.url); return }
            if (action.kind === "invoke") {
                backend.suggestedInvoke(m.id, JSON.stringify({ thread_id: backend.currentChatId, server_message_id: m.id, client_message_id: m.client_message_id || "", bot_mri: m.sender_mri, app_id: "", message_type: "Text" }), action.name, action.value)
                return
            }
            // An agent's ODSL command acted on (Teams' suggested-action-odsl
            // `d`): an "odsl/statementExecuted" invoke with the statement,
            // its places and the result.
            if (action.kind === "odsl") {
                backend.suggestedInvoke(m.id, JSON.stringify({ thread_id: backend.currentChatId, server_message_id: m.id, client_message_id: m.client_message_id || "", bot_mri: m.sender_mri, app_id: m.sender_app || "", message_type: "Text" }), "odsl/statementExecuted",
                    JSON.stringify({ statement: action.statement, statementIndex: action.statementIndex, suggestedActionIndex: action.suggestedActionIndex, result: action.result }))
                return
            }
            if (action.kind === "imBack") {
                const esc = s => theme.esc(s || "")
                const target = m.sender_app ? "mention-bot:" + m.sender_mri + "|" + m.sender_app : "mention:" + m.sender_mri
                const html = '<p><a href="' + esc(target) + '">' + esc(m.sender) + '</a>&nbsp;' + esc(action.text) + '</p>'
                if (conversation.isChannel) backend.sendThreadReply(backend.currentChatId, m.root_id || m.id, html, "[]", "", false)
                else backend.sendRich(html)
                return
            }
            // A bot-mention button (genericBotMention; "Ask for changes"):
            // Teams quotes the message and mentions the bot with the text
            // (useAtMentionBotWithQuotedReply).
            if (action.kind === "botMention") Object.assign(action, { mentions: [{ mri: m.sender_mri, name: m.sender, appId: m.sender_app || "" }], quote: m })
            if (conversation.threadsLayout) {
                threadsPane.channelId = backend.currentChatId
                threadsPane.openThread(m.root_id || m.id)
                threadsPane.applySuggestion(action)
            } else if (conversation.postsLayout) conversation.applyPostSuggestion(m, action)
            else conversation.applySuggestion(action)
        }
        threadsOpen: threadsPane.shown
        openThreadRoot: threadsPane.shown ? threadsPane.rootId : ""
        onToggleThreads: {
            if (threadsPane.shown) { threadsPane.listOpen = false; threadsPane.rootId = ""; return }
            threadsPane.channelId = backend.currentChatId
            threadsPane.rootId = ""
            threadsPane.listOpen = true
        }
        chatPhotoId: {
            const c = chatList.chats.find(c => c.id === backend.currentChatId)
            return c && c.peerMri ? c.peerMri : ""
        }
        myPresence: window.myPresence
        chatPresence: {
            const c = chatList.chats.find(c => c.id === backend.currentChatId)
            return c && c.presence ? c.presence : ""
        }
        peerNote: {
            const c = chatList.chats.find(c => c.id === backend.currentChatId)
            return c && c.peerNote ? c.peerNote : null
        }
        messages: window.parseMessages(backend.messagesJson)
        perfTimed: true
        messagesStale: backend.messagesCached
        busy: backend.busy
        onSend: text => backend.sendMessage(text)
        onCall: backend.startCall()
        onVideoCall: backend.startVideoCall()
        onTyping: backend.userTyping()
        onReact: (id, key, on) => backend.toggleReaction(id, key, on)
        onEditMessage: (id, text) => backend.editMessage(id, text)
        // The compose box's Enter / Shift+Enter hint: Teams' launchSection
        // (ChatsAndChannels, {settingId: configure-enter-to-send-setting})
        // has no category, so the page opens at its top with its first
        // control focused (measured on winpc).
        onOpenChatSettings: window.launchSettings("chats_and_channels", { settingId: "configure-enter-to-send-setting" })
        onOpenPrivacySettings: window.launchSettings("privacy")
        // A suggested reply's meeting: Teams' scheduling form for the chat.
        onScheduleMeetingWith: (attendees, startIso, endIso) => { rail.current = "calendar"; needCalendar().newMeetingWith(attendees, startIso, endIso) }
        // From a channel's header: the form with the channel filled in.
        onScheduleMeeting: {
            rail.current = "calendar"
            if (conversation.isChannel) {
                const ch = (backend.teamsJson ? JSON.parse(backend.teamsJson) : []).reduce((a, t) => a.concat(t.channels || []), []).find(c => c.id === conversation.chatId)
                needCalendar().newChannelMeeting(conversation.teamId, conversation.teamName, conversation.chatId, ch ? ch.name : backend.currentChatName)
            } else needCalendar().newMeeting()
        }
        onOpenInNewWindow: {
            const c = chatList.chats.find(c => c.id === backend.currentChatId) || {}
            window.openChatWindow(backend.currentChatId, backend.currentChatName, c.peerMri || "", c.presence || "")
        }
        onShareScreen: window.callAndShare()
        onReportConcern: chatList.reportMeetingChat(backend.currentChatId)
        onDeleteMessage: id => backend.deleteMessage(id)
        onSendReply: (id, text) => backend.sendReply(id, text)
        onGetMoreApps: rail.current = "add"
        typingText: backend.typingText
        typingAvatar: backend.typingAvatar
        typingAvatarId: backend.typingAvatarId
    }

    // A channel tab's conversation, beside the channel (Teams' end slot).
    // A Threads-layout channel's open thread, beside it.
    // Teams' picture viewer, over the app under the title bar.
    ImageLightbox {
        id: imageLightbox
        z: 50
        y: titleBar.height; width: parent.width; height: parent.height - titleBar.height
        // (From a personal chat's Photos tab: back to the chat first.)
        // (Older pages load until the message is there.)
        // (Show message goes back to the conversation the pictures came
        // from: the main one, or Activity's thread.)
        property var from: null
        onShowMessage: id => {
            if (from && from !== conversation) { from.jumpToMessage(id); return }
            if (conversation.tab === "Photos") conversation.tab = ""
            conversation.showFound(id, [])
        }
    }
    function showImages(from, list, i, m) {
        // Teams' viewer says "Today 4:27 PM" for today, else the
        // conversation's own stamp.
        const d = new Date(m.time)
        const at = from.daysAgo(d) === 0 ? qsTr("Today %1").arg(theme.time(d)) : from.stamp(m.time)
        imageLightbox.from = from
        imageLightbox.show(list, i, m.sender || "", at, m.id)
    }
    Connections {
        target: conversation
        function onOpenImageViewer(list, i, m) { window.showImages(conversation, list, i, m) }
    }
    ThreadsPane {
        id: threadsPane
        onSuggestedAction: (m, a) => conversation.suggestedAction(m, a)
        onAgentMeeting: (op, m, e, c) => conversation.agentMeeting(op, m, e, c)
        onOpenImageViewer: (l, i, m) => conversation.openImageViewer(l, i, m)
        // Open on its list (Open threads) or a thread.
        property bool listOpen: false
        readonly property bool shown: conversation.visible && conversation.threadsLayout && (!!rootId || listOpen) && channelId === backend.currentChatId
        visible: shown
        anchors { top: appBanner.bottom; bottom: statusBar.top; right: parent.right }
        // (With Copilot open the thread takes the channel's place, Copilot
        // at its right.)
        width: shown ? (copilotOpen ? parent.width - conversation.x : 360) : 0
        onOpenLink: url => window.openCopilotLink(url)
        host: conversation
        teamId: conversation.teamId; teamName: conversation.teamName
        myName: backend.userName
        onClosed: { rootId = ""; listOpen = false }
        onJumpTo: id => conversation.jumpToMessage(id)
        onPopOut: id => conversation.openThreadWindow({ id: id, root_id: id })
    }
    // Open Copilot in a chat's header (TASK-0260): the Microsoft 365 Copilot
    // app beside the chat, where Find would be (Teams' end pane).
    CopilotPane {
        id: chatCopilot
        readonly property bool shown: conversation.visible && conversation.copilotOpen
        open: shown
        request: conversation.copilotRequest
        ask: conversation.copilotAsk
        anchors { top: appBanner.bottom; bottom: statusBar.top; right: chatCopilotHistory.left }
        width: shown ? 360 : 0
        onClosed: conversation.copilotOpen = false
        onOpenLink: url => window.openCopilotLink(url)
    }
    // More chat options ▸ View Copilot history: the history-only Copilot in
    // the same place.
    CopilotHistoryPane {
        id: chatCopilotHistory
        readonly property bool shown: conversation.visible && conversation.copilotHistoryOpen
        visible: shown
        anchors { top: appBanner.bottom; bottom: statusBar.top; right: findPane.left }
        width: shown ? 360 : 0
        onClosed: conversation.copilotHistoryOpen = false
    }
    /// A link Copilot's pane opened: a Source (a message link) jumps to its
    /// message, in this conversation or another (Teams keeps the pane
    /// open); anything else opens as the conversation's links do.
    function openCopilotLink(url) {
        const m = /^https:\/\/teams\.microsoft\.com\/l\/message\/([^/?#]+)\/([0-9]+)(?:\?(.*))?/.exec(url)
        if (!m) { conversation.openLink(url); return }
        const thread = decodeURIComponent(m[1]), id = m[2]
        const parent = /(?:^|&)parentMessageId=([0-9]+)/.exec(m[3] || "")
        const post = parent && parent[1] !== id ? parent[1] : ""
        console.info("COPILOT source", thread === backend.currentChatId ? "here" : "elsewhere", id)
        if (thread !== backend.currentChatId) {
            const c = chatList.chats.find(c => c.id === thread)
            rail.current = "chat"; window.composing = false
            backend.selectChat(thread, c ? c.name : "")
        }
        conversation.showFound(id, [], post)
    }
    // Find in chat / channel (Teams' pane on the right).
    FindPane {
        id: findPane
        readonly property bool shown: conversation.visible && conversation.finding && conversation.tab === ""
        visible: shown
        anchors { top: appBanner.bottom; bottom: statusBar.top; right: channelMeetings.left }
        width: shown ? 360 : 0
        chatId: backend.currentChatId
        isChannel: conversation.isChannel
        channelGroup: conversation.isChannel ? conversation.teamId : ""
        members: { try { return JSON.parse(backend.chatMembersJson || "[]") } catch (e) { return [] } }
        onShownChanged: if (shown) focusField()
        onClosed: conversation.finding = false
        onJumpTo: (hit, terms) => conversation.showFound(hit.id, terms, conversation.isChannel && hit.parent_id ? hit.parent_id : "")
    }
    // A channel's Meetings (Teams' View meetings), where Find would be.
    ChannelMeetingsPane {
        id: channelMeetings
        readonly property bool shown: conversation.visible && conversation.isChannel && conversation.meetingsOpen
        visible: shown
        anchors { top: appBanner.bottom; bottom: statusBar.top; right: tabConversation.left }
        width: shown ? theme.endSlotWidth(window.width, chatList.x + chatList.width) : 0
        teamId: conversation.isChannel ? conversation.teamId : ""
        channelId: conversation.isChannel ? conversation.chatId : ""
        onClosed: conversation.meetingsOpen = false
        // A meeting's details: in Calendar when it is in yours, otherwise
        // the team calendar's event (Teams' channel event details).
        onOpenMeeting: m => window.openChannelMeeting(m, conversation.teamId)
        onEditMeeting: m => window.openChannelMeeting(m, conversation.teamId)
        // Chat with participants: the meeting's conversation (a channel
        // meeting's is its post in the channel).
        onOpenChat: m => {
            const j = /meetup-join\/([^/?]+)(?:\/([0-9]+))?/.exec(m.join_url || "")
            if (!j) return
            const thread = decodeURIComponent(j[1])
            if (thread === conversation.chatId && j[2]) { conversation.tab = ""; conversation.showFound(j[2], [], j[2]); return }
            rail.current = "chat"
            backend.selectChat(thread, m.subject || "")
        }
    }
    TabConversationPane {
        id: tabConversation
        readonly property bool shown: conversation.visible && !!conversation.tabConversationTab
        visible: shown
        anchors { top: appBanner.bottom; bottom: statusBar.top; right: threadsPane.left }
        width: shown ? 360 : 0
        // The tab as now listed (its conversation appears once started).
        tab: conversation.tabConversationTab ? (conversation.channelTabs.find(t => t.id === conversation.tabConversationTab.id) || conversation.tabConversationTab) : null
        teamId: conversation.teamId; teamName: conversation.teamName
        channelId: conversation.chatId
        myName: backend.userName
        channelTabs: conversation.channelTabs
        onClosed: conversation.tabConversationTab = null
        onOpenTab: id => { const t = conversation.channelTabs.find(x => x.id === id); if (t) conversation.tab = t.name }
    }

    Rectangle {
        id: statusBar
        anchors { left: chatList.right; right: parent.right; bottom: parent.bottom }
        height: backend.statusText ? 24 : 0
        visible: height > 0
        color: theme.unreadTint
        Text {
            x: 12; anchors.verticalCenter: parent.verticalCenter
            textFormat: Text.PlainText
            text: backend.statusText
            font.family: theme.font; font.pixelSize: theme.small
            color: theme.danger
        }
    }
    // Room mode: OST runs as a Teams Rooms device; its front-of-room home
    // covers the app (meetings show in the call window).
    RoomHome {
        id: roomHome
        anchors.fill: parent
        z: 1000
        visible: backend.roomMode && backend.signedIn
        roomName: backend.roomName
        qr: backend.roomQr
        events: { try { return JSON.parse(backend.calendarJson || "[]") } catch (e) { return [] } }
        ringing: backend.callState === "ringing"
        caller: backend.callPeer
        meeting: backend.callMeeting
        onAccept: backend.acceptCall(backend.callVideoOffered)
        onDecline: backend.declineCall()
        // Teams Rooms joins a meeting from its calendar at once (no pre-join).
        onJoin: (url, title) => backend.joinMeeting(url, title)
        onRefreshCalendar: (s, e) => { if (backend.roomMode) backend.loadCalendar(s, e) }
    }
}
