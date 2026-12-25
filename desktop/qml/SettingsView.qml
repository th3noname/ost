pragma ComponentBehavior: Bound
// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Shapes
import QtQuick.Dialogs
import QtMultimedia
import com.ost.desktop
import "settings_rows.mjs" as SettingsRows
import "settings_tabs.mjs" as SettingsTabs
import "window_cards.mjs" as WindowCards

// Settings (Ctrl+,), laid out as Teams desktop's (measured on winpc
// 2026-11-10; the pane's width on testpc1 2026-12-11, TASK-0669):
// - the left pane: Teams' AppLayout sub-nav slot, 280 to 500 wide by the
//   window's width (below), "Settings" (18/25.7 bold) at 32, 20; "Find in
//   Settings (Ctrl+F)" (the pane less 48, 32 tall) at 32, 73; the pages
//   from 17, 120, each the pane less 34 by 32, every 33 (icon 20 at 16.7, label 14 at 49.7; the open one on white
//   with a 0.67 rgba(0,0,0,0.05) border, its icon filled in brand); About
//   at the bottom, 17 up;
// - the header: 61 tall, the page's title (18/25.7 bold) at 20, 17.6; a
//   sub-page shows "Page › Sub-page";
// - the page: cards filling it less 42 (594 in a 984-wide window, 790 at
//   1280), from 20, 12 down, 12 apart (SettingsParts).
// Settings Teams keeps for you across devices are read and saved as Teams
// does (user properties and the middle tier; Backend.loadSettings /
// changeSetting); this device's own settings stay local.
Rectangle {
    id: root
    property string page: "general"
    /// A page's sub-page ("oof": General ▸ Out of office).
    property string subPage: ""
    /// The building Privacy ▸ Stationary device location suggests (the
    /// check-out banner's Open settings: Teams' suggestedBuildingId view
    /// option).
    property string stationarySuggestedId: ""
    /// This device's other accounts (Accounts and orgs).
    property var otherAccounts: []
    readonly property bool attendantSub: subPage === "attendantGreeting" || subPage === "attendantInstructions" || subPage === "attendantHours"
    /// Notifications and activity's dropdowns go under their labels (Teams'
    /// rows wrap in a page area narrower than 768, settings_rows.mjs,
    /// TASK-0670).
    readonly property bool notifStacked: SettingsRows.rowsStacked(content.width)
    onSubPageChanged: if (subPage === "attendantHours") Backends.settings.changeSetting("mt", "bookings", JSON.stringify({ op: "load" }))
    color: root.th.surface

    /// A personal account (Teams for personal use): its own pages
    /// (Teams desktop 26304 with OST Personal 2, 2026-11-28): General,
    /// Appearance, Chats, Notifications and activity, Accounts and orgs,
    /// Privacy, Accessibility, Devices, People, Files and links, Plans and
    /// upgrades, Teams Insider (About Teams at the bottom); no Calls, App
    /// permissions or Recognition, and its own Privacy options.
    readonly property bool personal: Backends.core.personalAccount
    /// Settings ▸ Notifications and activity ▸ Meetings' meeting-chat
    /// controls (MeetingChatCard, TASK-0931), for the harness; and scrolled
    /// into view.
    function meetingChatCardItemForTest() { return mcCardItem }
    function meetingChatScrollForTest() {
        root.scrollToForTest(mcCardItem.firstRowForTest().mapToItem(content.contentItem, 0, 0).y - 160)
    }
    /// Settings ▸ General's window cards as Teams 26334's General page
    /// picks them by ECS (window_cards.mjs, TASK-0675): {values, unset,
    /// chatPolicy} read when a page opens and again when ECS loads (it may
    /// land after Settings, with the General page open, on a first
    /// sign-in), each unset flag Teams' prod default; windowFlagsForTest
    /// overrides the ECS answers (the harness: {"core.enableWindowModeLayout":
    /// true, ...}).
    property var windowFlagsForTest: null
    readonly property var windowFlags: {
        void root.page
        void Backends.settings.ecsLoads
        const o = root.windowFlagsForTest
        return WindowCards.readFlags(o ? (a, k) => (o[a + "." + k] === undefined ? "" : JSON.stringify(o[a + "." + k])) : (a, k) => Backends.core.ecsSetting(a, k))
    }
    /// {consolidated, rows: ["content" | "pages" | "chats"]}.
    readonly property var windowCards: WindowCards.windowCards(root.windowFlags)
    onWindowFlagsChanged: if (root.page === "general") console.info("Settings: window cards " + JSON.stringify(root.windowCards) + ", flags " + JSON.stringify(root.windowFlags.values) + ", unset (Teams' defaults) " + JSON.stringify(root.windowFlags.unset) + ", chat " + root.windowFlags.chatPolicy)
    /// Each window choice and where Teams keeps it: content, Teams' client
    /// preference windowing.shouldOpenContentInNewWindow (kept on this
    /// device); pages, messagingSettings.shouldOpenFCMInNewWindow; new
    /// chats, messagingSettings.alwaysPopOutNewChat (window_cards.mjs'
    /// STORES, which the separate cards, WindowCard.qml, use too).
    function windowPopout(key) { return WindowCards.windowPopout(key, n => Backends.settings.setting(n), root.props) }
    property int windowContentVersion: 0
    function chooseWindow(key, popout) {
        const c = WindowCards.windowSave(key, popout)
        if (c[0] === "setSetting") Backends.settings.setSetting(c[1], c[2])
        else Backends.settings.changeSetting(c[1], c[2], c[3])
        root.windowContentVersion++
    }
    /// The harness's view of the window cards.
    function windowCardsForTest() { return { cards: root.windowCards, flags: root.windowFlags } }
    /// Its pages' data (api::personal_settings via Backend.loadSettings).
    readonly property var pers: synced.personal || ({})
    /// Synced contacts' Sync or Remove (an account from contactSyncs).
    function contactSync(a, on) { Backends.settings.changeSetting("personal", "contactSync", JSON.stringify({ id: a.id, source: a.source, owner: a.account, on: on })) }
    function syncedContactsForTest() { return JSON.stringify(root.pers.contactSyncs || []) }
    function openContactSyncQrForTest() { syncQr.open() }
    function closeContactSyncQrForTest() { syncQr.close() }
    function contactSyncQrForTest() { return syncQr.stateForTest() }
    readonly property var personalPages: [
        { key: "general", label: qsTr("General"), icon: "settings-20" },
        { key: "appearance", label: qsTr("Appearance"), icon: "wand-20" },
        { key: "chats", label: qsTr("Chats"), icon: "chat-20" },
        { key: "notifications", label: qsTr("Notifications and activity"), icon: "alert-20" },
        { key: "accounts", label: qsTr("Accounts and orgs"), icon: "contact-card-20" },
        { key: "privacy", label: qsTr("Privacy"), icon: "lock-closed-20" },
        { key: "accessibility", label: qsTr("Accessibility"), icon: "accessibility-20" },
        { key: "devices", label: qsTr("Devices"), icon: "headset-20" },
        { key: "people", label: qsTr("People"), icon: "contact-card-20" },
        { key: "files", label: qsTr("Files and links"), icon: "document-20" },
        { key: "plans", label: qsTr("Plans and upgrades"), icon: "premium-24" },
        { key: "insider", label: qsTr("Teams Insider"), icon: "person-heart-20" }
    ]
    readonly property var pages: personal ? personalPages : workPages
    readonly property var workPages: [
        { key: "general", label: qsTr("General"), icon: "settings-20" },
        { key: "appearance", label: qsTr("Appearance"), icon: "wand-20" },
        { key: "chats", label: qsTr("Chats and channels"), icon: "chat-20" },
        { key: "notifications", label: qsTr("Notifications and activity"), icon: "alert-20" },
        { key: "accounts", label: qsTr("Accounts and orgs"), icon: "contact-card-20" },
        { key: "privacy", label: qsTr("Privacy"), icon: "lock-closed-20" },
        { key: "accessibility", label: qsTr("Accessibility"), icon: "accessibility-20" },
        { key: "devices", label: qsTr("Devices"), icon: "headset-20" },
        { key: "calls", label: qsTr("Calls"), icon: "call-20" },
        { key: "files", label: qsTr("Files and links"), icon: "document-20" },
        { key: "apppermissions", label: qsTr("App permissions"), icon: "shield-20" },
        { key: "recognition", label: qsTr("Recognition"), icon: "slide-text-20" },
    ]
    // ---- Find in Settings (Teams' Juno search; settings_search.rs) ----
    /// The box's text, and what was last searched (300 ms later).
    property string query: ""
    property string searched: ""
    property var searchResults: []
    function runSearch() {
        searched = query
        searchResults = query.trim() ? JSON.parse(Backends.settings.settingsSearch(query, JSON.stringify(searchContext()))) : []
    }
    /// What the index depends on: the account, and the conditional
    /// settings these pages show right now.
    function searchContext() {
        const work = !personal
        const u = Backends.settings.updateJson ? JSON.parse(Backends.settings.updateJson) : ({})
        const shownFlags = {
            copilot: !!window.copilotState.settingsToggle && window.copilotInstalled && work,
            copilotHistory: !!window.copilotState.deleteHistory && work,
            earlyAccess: !!u.previewAllowed && work,
            attendant: pa.offered && work,
            callGroup: fwd.ev && fwd.pol.allowCallGroups === true && work,
            delegates: fwd.ev && fwd.pol.allowDelegation === true && work,
            forwardAll: fwd.controls && work,
            alsoRing: fwd.controls && !fwd.immediate && work,
            unanswered: ((fwd.controls && (!fwd.immediate || fwd.cf.targetType === "MyDelegates")) || (!fwd.ev && !calls.forwardAll)) && work,
            ringDelay: ((fwd.controls && fwd.unType !== "DoNothing" && (!fwd.immediate || fwd.cf.targetType === "MyDelegates")) || (!fwd.ev && !calls.forwardAll && calls.toVoicemail)) && work,
            moreRingtones: fwd.ev && work,
            // Display ▸ Position on the screen and Size: where OST draws its
            // own banners.
            ownBanners: notif.ownBanners
        }
        return {
            personal: personal,
            // (General's window cards as ECS picks them: window_cards.mjs.)
            flags: Object.keys(shownFlags).filter(k => shownFlags[k]).concat(WindowCards.windowSearchFlags(root.windowCards)),
            downloadDir: Backends.files.downloadLocation(),
            apps: (mt.appNotifications || []).map(a => ({ id: a.id, name: a.name }))
        }
    }
    /// A result's page icon (the pages' own; About's info).
    function categoryIcon(category) {
        const key = teamsPages[category] || category
        const p = pages.find(x => x.key === key)
        return p ? p.icon : key === "about" ? "info-20" : "settings-20"
    }
    /// A result picked: its page at the setting (Teams' launchSection with
    /// the setting, its section and focus ids; OST finds them by their
    /// titles).
    function openSearchResult(hit) {
        launchSection(hit.category + "-" + hit.id, { settingCategory: hit.category, settingId: hit.id, settingSectionId: hit.section, focusId: hit.focus, searchTitle: hit.title, searchSection: hit.sectionTitle, navigationSource: "SearchResult" })
    }
    /// The visible item on the page showing `text`: a card titled so
    /// first, else a row, heading or label, depth first under `scope`.
    function itemTitled(scope, text, cardsOnly) {
        if (!scope || !text) return null
        const walk = it => {
            for (var i = 0; i < it.children.length; i++) {
                var c = it.children[i]
                if (!c.visible) continue
                var hit = cardsOnly ? (c.radius === 8 && c.title === text)
                    : (c.title === text || c.label === text || (typeof c.text === "string" && c.text === text))
                if (hit) return c
                var deeper = walk(c)
                if (deeper) return deeper
            }
            return null
        }
        return walk(scope)
    }
    function searchSectionItem(title) { return itemTitled(pageCol, title, true) || itemTitled(pageCol, title, false) }
    function searchTargetItem(sectionTitle, title) {
        const section = searchSectionItem(sectionTitle)
        if (section && (!title || title === sectionTitle)) return section
        return withControl(itemTitled(section, title, false) || itemTitled(pageCol, title, true) || itemTitled(pageCol, title, false)) || section
    }
    /// A heading names the control that follows it (Speaker, App language,
    /// When you receive a call…): that control, so it takes the focus.
    function withControl(it) {
        if (!it || firstFocusable(it) || !it.parent) return it
        const sibs = it.parent.children
        let i = 0
        while (i < sibs.length && sibs[i] !== it) i++
        for (i++; i < sibs.length; i++) {
            if (!sibs[i].visible) continue
            if (firstFocusable(sibs[i])) return sibs[i]
            // (the next heading: this one names no control)
            if (sibs[i].text !== undefined && sibs[i].activeFocusOnTab === false && sibs[i].children.length === 0) break
        }
        return it
    }
    function searchForTest(q) { find.text = q; searchDebounce.stop(); runSearch(); return searchResults }
    function searchUiForTest() {
        const rows = []
        for (let i = 0; i < results.count; i++) {
            const r = results.itemAtIndex(i) as SearchHit
            if (r) rows.push([Math.round(r.mapToItem(root, 0, 0).y * 10) / 10, Math.round(r.height), r.modelData.label])
        }
        return { query: find.text, clear: clearFind.visible, pages: !nav.searching, results: rows, none: nav.searching && results.count === 0, focus: find.activeFocus ? "box" : results.activeFocus ? "results:" + results.currentIndex : "" }
    }
    function pickResultForTest(i) { const r = results.itemAtIndex(i) as SearchHit; if (r) r.pick() }
    /// Opens a result and says what it found: the setting's element and
    /// its section's, by the text they show.
    function resolveHitForTest(hit) {
        openSearchResult(hit)
        const t = settingItem(hit.focus || hit.id) || searchTargetItem(hit.sectionTitle, hit.title)
        const s = settingItem(hit.section) || (hit.sectionTitle ? searchSectionItem(hit.sectionTitle) : null)
        const words = it => !it ? null : String(it.title ? it.title : it.label ? it.label : it.text !== undefined ? it.text : it)
        return { id: hit.id, page: page + (subPage ? "/" + subPage : ""), target: words(t), section: words(s), exact: !!t && (words(t) === hit.title || !!settingItem(hit.focus || hit.id) || (!!firstFocusable(t) && t !== s)), focusable: !!firstFocusable(t) }
    }
    function findBoxForTest() { return find }
    function appPermsForTest() { return { n: (appPerms.data_.apps || []).length, names: (appPerms.data_.apps || []).map(a => a.name), loading: !!appPerms.data_.loading } }
    function openAppPermForTest(name) { const a = (appPerms.data_.apps || []).find(x => x.name === name); appPerms.open = a ? a.id : "" }
    onPageChanged: {
        subPage = ""
        if (page === "accounts") otherAccounts = JSON.parse(Backends.core.otherAccountsJson())
        if (page === "apppermissions") Backends.appHost.loadPermissionApps(JSON.stringify((Backends.chat.teamsJson ? JSON.parse(Backends.chat.teamsJson) : []).map(t => t.thread_id).filter(t => !!t)))
    }
    // (Teams unmounts Settings when you leave it: Find in Settings starts
    // empty next time.)
    onVisibleChanged: {
        if (visible) Backends.settings.loadSettings()
        else if (find.text) { find.text = ""; searchDebounce.stop(); runSearch() }
    }

    /// The theme, read once (an unqualified `theme` is a qmllint finding
    /// each time).
    readonly property Theme th: theme
    // Synced settings (user properties parsed; the middle tier's).
    readonly property var synced: Backends.settings.settingsJson ? JSON.parse(Backends.settings.settingsJson) : ({ props: {}, mt: {} })
    readonly property var props: synced.props || {}
    readonly property var mt: synced.mt || {}
    function prop(name, path, dflt) {
        let v = props[name]
        for (const k of path) { if (v === undefined || v === null) break; v = v[k] }
        return v === undefined || v === null ? dflt : v
    }
    // A nested patch for an object property: patch("a.b", v) -> {a: {b: v}}.
    function patch(path, value) { const o = {}; let c = o; const ks = path.split("."); ks.slice(0, -1).forEach(k => { c[k] = {}; c = c[k] }); c[ks[ks.length - 1]] = value; return o }
    function setProp(name, path, value) { Backends.settings.changeSetting("prop", name, JSON.stringify(path ? patch(path, value) : value)) }
    function setMt(name, value) { Backends.settings.changeSetting("mt", name, JSON.stringify(value)) }
    function local(name, dflt) { const v = Backends.settings.setting(name); return v === "" ? dflt : v }
    // What the organization's policy manages (TASK-0501, teams_cli::policy):
    // a locked setting reads as the policy sets it, its control is
    // disabled, and "Managed by your organization" shows under it.
    readonly property var orgPolicy: { try { return JSON.parse(Backends.settings.managedPolicyJson()) } catch (e) { return ({}) } }
    function locked(name) { return !!orgPolicy.locked && orgPolicy.locked[name] !== undefined }
    function accountLocked(name) { return (orgPolicy.account || []).some(a => a.name === name) }
    signal settingsChanged()
    /// Teams' feedback form (a Teams Labs feature turned off asks for a
    /// thumbs-down): kind, area, context.
    signal feedbackRequested(string kind, string area, string context)

    /// Starts Teams' voice or face capture (Recognition).
    signal recognitionRequested(string kind)
    function startRecognition(kind) {
        recognitionRequested(kind)
        const st = Backends.call.recognitionJson ? JSON.parse(Backends.call.recognitionJson) : ({})
        if (kind === "face") { faceDialog.voiceEnrolled = !!st.voice; faceDialog.show() }
        else { voiceDialog.faceEnrolled = !!st.face; voiceDialog.show() }
    }
    FaceCaptureDialog { id: faceDialog; onStartVoice: root.startRecognition("voice") }
    VoiceCaptureDialog { id: voiceDialog; onStartFace: root.startRecognition("face") }
    /// Test hooks: the Recognition dialogs.
    function faceDialogForTest() { return faceDialog }
    function voiceDialogForTest() { return voiceDialog }
    // Teams' sounds, previewed here (assets/sounds, Teams' own files). The
    // player is made at the first preview: a media player loads Qt
    // Multimedia's backend when it's made, which Settings' first open
    // shouldn't wait for (TASK-0492).
    Component {
        id: previewPlayer
        MediaPlayer {
            audioOutput: AudioOutput {}
        }
    }
    property var preview: null
    /// The sound being previewed.
    property string previewFile: ""
    function previewSound(file) {
        if (!preview) {
            preview = previewPlayer.createObject(root)
            preview.playbackStateChanged.connect(() => { if (preview.playbackState === MediaPlayer.StoppedState) root.previewFile = "" })
        }
        preview.stop()
        if (root.previewFile === file) { root.previewFile = ""; return }
        preview.source = "../assets/sounds/" + file + ".mp3"
        root.previewFile = file
        preview.play()
    }
    /// Teams' sound names (settings-app `T`, files in assets/sounds).
    readonly property var soundFiles: ({
        Default: "00_teams_basic_notification_r4_default", DefaultUrgent: "00_teams_basic_notification_r4_default",
        Vibe: "a2_teams_basic_notification_r4_vibe", Nudge: "a3_teams_basic_notification_r4_nudge",
        Tap: "a4_teams_basic_notification_r4_tap", Flick: "a5_teams_basic_notification_r4_flick",
        Pluck: "a6_teams_basic_notification_r4_pluck", Summon: "a7_teams_basic_notification_r4_summon",
        Ping: "a8_teams_basic_notification_r4_ping", Prioritize: "b2_teams_urgent_notification_r4_prioritize",
        Escalate: "b3_teams_urgent_notification_r4_escalate", Alarm: "b4_teams_urgent_notification_r4_alarm"
    })
    /// Their names as Teams shows them.
    readonly property var soundLabels: ({
        Default: qsTr("Default"), DefaultUrgent: qsTr("Default"), Vibe: qsTr("Vibe"), Nudge: qsTr("Nudge"), Tap: qsTr("Tap"),
        Flick: qsTr("Flick"), Pluck: qsTr("Pluck"), Summon: qsTr("Summon"), Ping: qsTr("Ping"),
        Prioritize: qsTr("Prioritize"), Escalate: qsTr("Escalate"), Alarm: qsTr("Alarm")
    })
    // Teams' Preview button: play (stop while it plays), 32 x 31.3.
    component PreviewButton: Rectangle {
        id: pb
        property string file
        property string label: qsTr("Preview sound")
        width: 32; height: 31.3; radius: 4
        color: pbHover.hovered ? root.th.menuHover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: root.previewFile === pb.file ? "stop-20-filled" : "play-20"; size: 20; color: root.th.onFill(pb, root.th.text) }
        HoverHandler { id: pbHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.previewSound(pb.file) }
        Accessible.role: Accessible.Button
        Accessible.name: label
    }
    // A sound dropdown (Teams' 248.7 x 30 at 443.3 in the row) and Preview.
    component SoundPicker: Item {
        id: sp
        property string setting
        property string dflt
        property var keys: []
        property string accessibleName
        /// The Sound card's columns (SettingsRows.soundColumns): the
        /// dropdown's x and width in the card.
        property var cols: ({ dropX: 500.3, dropWidth: 248.7 })
        readonly property string value: root.prop("userPersonalSettings", ["toastSettings", setting], dflt)
        // (In the card's body, 57 in.)
        x: cols.dropX - 57; width: cols.dropWidth + 32.6; height: 31.3
        OutlineDropdown {
            width: sp.cols.dropWidth; height: 30
            options: sp.keys.map(k => ({ label: root.soundLabels[k] || k }))
            current: Math.max(0, sp.keys.indexOf(sp.value))
            accessibleName: sp.accessibleName
            onPicked: i => root.setProp("userPersonalSettings", "toastSettings." + sp.setting, sp.keys[i])
        }
        PreviewButton { x: sp.cols.dropWidth + 0.6; y: -0.6; file: root.soundFiles[sp.value] || root.soundFiles.Default }
    }

    // Recognition's consent line: the text with its <a>Learn More</a>, and
    // Privacy Policy.
    component RecognitionConsent: Text {
        property string lead
        property string privacyName
        textFormat: Text.StyledText
        text: lead.replace("<a>", "<a href=\"learn\">") + " <a href=\"privacy\">" + qsTr("Privacy Policy") + "</a>"
        linkColor: root.th.brandForeground1
        wrapMode: Text.Wrap
        font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
        color: root.th.textSecondary
        onLinkActivated: link => Backends.core.openExternal(link === "learn"
            ? "https://learn.microsoft.com/en-us/microsoftteams/rooms/voice-and-face-recognition?branch=main#data-retention"
            : "https://myaccount.microsoft.com/settingsandprivacy/privacy")
        HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
        Accessible.role: Accessible.StaticText
        Accessible.name: root.th.plain(lead) + " " + privacyName
    }
    // Recognition's 12/16 secondary text.
    component RecognitionSmall: Text {
        wrapMode: Text.Wrap
        font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
        color: root.th.textSecondary
    }

    component RecognitionCard: Rectangle {
        id: rc
        property string icon
        property string title
        property string about
        /// The consent (or retention) line ending in <a>Learn More</a>., or "".
        property string consent
        property string privacyName
        property real textWidth
        /// The status badge ("Face profile complete"), or "".
        property string badge
        /// The badge's sound-wave picture (a profile being generated).
        property bool badgeWave: false
        /// The buttons beside the text: [{label, x, act}], centred on it.
        property var topButtons: []
        /// The info tip after them (an i button at the right), or "".
        property string infoTip
        /// Teams' passive opt-in section (a voice profile made by hand).
        property bool optIn: false
        property string optInTitle
        property string optInAbout
        property string optInConsent
        /// The "Create/Update my … profile now" row and its buttons.
        property string rowLabel
        property var rowButtons: []
        signal act(string what)
        width: parent ? parent.width : 790
        /// How much wider or narrower than the 790 Teams' card was measured
        /// at (Teams' cards fill the page: 594 in a 984-wide window): the
        /// text wraps that much later or sooner and the buttons keep their
        /// distance from the card's end (TASK-0669).
        readonly property real shift: width - 790
        /// Where the row's first button starts; when the row's label
        /// doesn't fit before it (a narrow window with a profile: Export
        /// and Update), the buttons go on a line of their own under the
        /// label, which then wraps across the card.
        readonly property real rowButtonsX: rc.rowButtons.length ? Math.min.apply(null, rc.rowButtons.map(b => b.x)) + rc.shift : rc.width
        readonly property bool rowStacked: !!rc.rowLabel && rc.rowButtons.length > 0 && rowLabelText.implicitWidth + 24 > rc.rowButtonsX - 44.7
        readonly property real rowTop: rowCol.y
        readonly property real rowBottom: rowCol.y + rowCol.height
        height: (rowLabel ? rowCol.y + rowCol.height + (rc.rowStacked ? 12 + 31.3 : 0) : optIn ? optInCol.y + optInCol.height : textCol.y + textCol.height) + 16.6
        radius: 8
        color: "transparent"
        border.color: root.th.pick("#D1D1D1", "#3D3D3D", "#FFFFFF"); border.width: 0.67
        FluentIcon { x: 12.7; y: 16.7; name: rc.icon; size: 20; color: root.th.text }

        Column {
            id: textCol
            x: 44.7; y: 16.7; width: rc.textWidth + rc.shift
            Text {
                textFormat: Text.PlainText
                text: rc.title
                font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Bold; lineHeight: 20; lineHeightMode: Text.FixedHeight
                color: root.th.text
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            RecognitionSmall { width: parent.width; textFormat: Text.PlainText; text: rc.about }
            Item { visible: !!rc.consent; width: 1; height: 15 }
            RecognitionConsent { visible: !!rc.consent; width: parent.width; lead: rc.consent; privacyName: rc.privacyName }
            Item { visible: !!rc.badge; width: 1; height: 8 }
            // Teams' badge: #F5F5F5, radius 8, 4 x 8 padding, 4 gap.
            Rectangle {
                visible: !!rc.badge
                width: badgeRow.implicitWidth + 16; height: 24; radius: 8
                color: root.th.pick("#F5F5F5", "#2E2E2E", "#000000")
                Row {
                    id: badgeRow
                    x: 8; anchors.verticalCenter: parent.verticalCenter; spacing: 4
                    FluentIcon { visible: !rc.badgeWave; anchors.verticalCenter: parent.verticalCenter; name: "checkmark-circle-20"; size: 16; color: root.th.brandFill }
                    // Teams' sound-wave picture: four bars.
                    Item {
                        visible: rc.badgeWave
                        width: 12; height: 12; anchors.verticalCenter: parent.verticalCenter
                        Repeater {
                            model: [[0, 1.71, 8.57], [2.86, 4.29, 3.43], [5.71, 0, 12], [8.57, 3.43, 5.14]]
                            delegate: Rectangle { required property var modelData; x: modelData[0]; y: modelData[1]; width: 0.95; height: modelData[2]; radius: 0.48; color: root.th.brandFill }  // hairline: a bar of the sound-wave glyph, not a line
                        }
                    }
                    Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: rc.badge; font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.textSecondary }
                }
            }
        }
        Repeater {
            model: rc.topButtons
            delegate: SettingsParts.Button {
                required property var modelData
                enabled: rc.enabled
                x: modelData.x + (parent ? parent.width - 790 : 0); y: textCol.y + (textCol.height - height) / 2
                label: modelData.label
                onClicked: rc.act(modelData.act)
            }
        }
        Item {
            visible: !!rc.infoTip
            x: 745.7 + rc.shift; y: textCol.y + (textCol.height - 31.3) / 2
            width: 31.3; height: 31.3
            FluentIcon { anchors.centerIn: parent; name: "info-20"; size: 20; color: root.th.text }
            HoverHandler { id: infoHover }
            ToolTip.visible: infoHover.hovered
            ToolTip.text: rc.infoTip
            Accessible.role: Accessible.Button
            Accessible.name: rc.infoTip
        }

        // Teams' passive opt-in section.
        Column {
            id: optInCol
            visible: rc.optIn
            x: 44.7; y: textCol.y + textCol.height + 30; width: 484.3 + rc.shift
            Text {
                width: parent.width
                textFormat: Text.PlainText
                text: rc.optInTitle
                wrapMode: Text.Wrap
                font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                color: root.th.text
            }
            RecognitionSmall { width: parent.width; textFormat: Text.PlainText; text: rc.optInAbout }
            Item { width: 1; height: 15 }
            RecognitionConsent { width: parent.width; lead: rc.optInConsent; privacyName: rc.privacyName }
        }
        SettingsParts.Button {
            visible: rc.optIn
            enabled: rc.enabled
            x: 591 + rc.shift; y: optInCol.y + (optInCol.height - height) / 2
            label: qsTr("Start voice capture")
            onClicked: rc.act("optin")
        }

        Column {
            id: rowCol
            visible: !!rc.rowLabel
            x: 44.7; y: textCol.y + textCol.height + 30
            Text {
                id: rowLabelText
                width: rc.rowStacked ? rc.width - 44.7 - 16 : implicitWidth
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                text: rc.rowLabel
                font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                color: root.th.text
            }
            RecognitionSmall { text: qsTr("Takes about 30 seconds.") }
        }
        Repeater {
            model: rc.rowLabel ? rc.rowButtons : []
            delegate: SettingsParts.Button {
                required property var modelData
                enabled: rc.enabled
                // (The card, through the parent: qualified.)
                readonly property var card: parent
                x: !card ? 0 : card.rowStacked ? 44.7 + modelData.x + card.shift - card.rowButtonsX : modelData.x + card.shift
                y: !card ? 0 : card.rowStacked ? card.rowBottom + 12 : card.rowTop + (36 - height) / 2
                label: modelData.label
                onClicked: rc.act(modelData.act)
            }
        }
    }

    component AboutCard: Rectangle {
        id: ac
        property string icon
        property string title
        default property alias rows: acCol.data
        visible: root.page === "about"
        width: parent ? parent.width : 0
        height: 20.7 + 20 + acCol.height + 20.6
        radius: 8; color: "transparent"
        border.color: root.th.pick("#D1D1D1", "#3D3D3D", "#FFFFFF"); border.width: 0.67
        FluentIcon { visible: !!ac.icon; x: 18.7; y: (ac.height - 20) / 2; name: ac.icon; size: 20; color: root.th.text }
        Image { asynchronous: true; visible: !ac.icon; x: 18.7; y: (ac.height - 20) / 2; width: 20; height: 20; source: "../assets/logo.png"; sourceSize: Qt.size(40, 40); smooth: true }
        Text { x: 56.7; y: 20.7; textFormat: Text.PlainText; text: ac.title; font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text }
        Column { id: acCol; x: 56.7; y: 40.7; width: ac.width - 113.4 }
        Accessible.role: Accessible.Grouping
        Accessible.name: title
    }
    component AboutLink: Row {
        id: al
        property string label
        property string url
        property bool external: true
        signal activated()
        height: 16.1; spacing: 8
        Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: al.label; font.family: root.th.font; font.pixelSize: 14; color: alHover.hovered ? root.th.brandHover : root.th.brandForeground1; font.underline: alHover.hovered }
        FluentIcon { visible: al.external; anchors.verticalCenter: parent.verticalCenter; name: "open-16"; size: 16; color: root.th.brandForeground1 }
        HoverHandler { id: alHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: { if (al.url) Backends.core.openExternal(al.url); else al.activated() } }
        Accessible.role: Accessible.Link
        Accessible.name: external ? qsTr("%1 (opens in new window)").arg(label) : label
        Accessible.onPressAction: { if (al.url) Backends.core.openExternal(al.url); else al.activated() }
    }

    // Left: title, find box, pages.
    Rectangle {
        id: nav
        // Teams' Settings sub-nav slot (Teams 26304, testpc1 2026-12-12,
        // CDP with the window's width emulated): --slot-width 28rem (280 px)
        // below a 1024-wide window, 32rem from 1024, 38rem from 1280, 42rem
        // from 1500 and 50rem from 1680, clamped to 280..min(560, the
        // window less 388).
        readonly property real windowWidth: root.Window.window ? root.Window.window.width : 984
        width: Math.max(280, Math.min(windowWidth >= 1680 ? 500 : windowWidth >= 1500 ? 420 : windowWidth >= 1280 ? 380 : windowWidth >= 1024 ? 320 : 280,
                                      560, windowWidth - 388))
        height: parent.height
        color: root.th.pane
        Text {
            x: 32; y: 20
            text: qsTr("Settings")
            font.family: root.th.font; font.pixelSize: 18; font.weight: Font.Bold
            lineHeight: 25.7; lineHeightMode: Text.FixedHeight
            color: root.th.text
        }
        // Find in Settings (Teams' juno-search-settings-input, measured on
        // winpc 2026-11-29): the pane's width less 48 (232) x 32 at 32, 73, the input's Fluent shadow 2
        // and radius 4, a 2 px brand line along its bottom while focused;
        // the text 12.7 in (14/20); with text, Clear filter text (24 x 23.3,
        // a 20 px dismiss) 10.7 from its end. Esc clears it, Down goes to
        // the results.
        Item {
            id: findBox
            x: 32; y: 73; width: nav.width - 48; height: 32
            FluentSurface { anchors.fill: parent; depth: 2; radius: 4; color: root.th.input }
            Rectangle {
                visible: find.activeFocus
                anchors.bottom: parent.bottom; width: parent.width; height: 2; radius: 1
                color: root.th.brand
            }
            TextInput {
                id: find
                x: 12.7; width: parent.width - x - (clearFind.visible ? 36.7 : 12)
                anchors.verticalCenter: parent.verticalCenter
                font.family: root.th.font; font.pixelSize: 14
                color: root.th.text
                selectionColor: root.th.brand; selectedTextColor: "white"
                clip: true
                onTextChanged: { root.query = text; searchDebounce.restart() }
                Keys.onEscapePressed: e => { if (text.length > 0) { text = ""; e.accepted = true } else e.accepted = false }
                Keys.onDownPressed: if (results.count > 0) { results.currentIndex = 0; results.forceActiveFocus() }
                Text { visible: !find.text; width: find.width; elide: Text.ElideRight; text: qsTr("Find in Settings") + " (Ctrl+F)"; color: root.th.textSecondary; font: find.font }
                Accessible.role: Accessible.EditableText
                Accessible.name: qsTr("Find in settings", "framework:k69llrdua")
            }
            Rectangle {
                id: clearFind
                visible: find.text.length > 0
                x: parent.width - 10.7 - width; anchors.verticalCenter: parent.verticalCenter
                width: 24; height: 23.3; radius: 4
                color: clfh.hovered ? root.th.hover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: clfh.hovered ? "dismiss-20-filled" : "dismiss-20"; size: 20; color: root.th.onFill(clearFind, root.th.textStrong) }
                HoverHandler { id: clfh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { find.text = ""; find.forceActiveFocus() } }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Clear filter text", "framework:k1ivynsw2")
                Accessible.onPressAction: { find.text = ""; find.forceActiveFocus() }
            }
        }
        Shortcut { sequence: "Ctrl+F"; enabled: root.visible; onActivated: find.forceActiveFocus() }
        // Teams runs the search 300 ms after the last keystroke
        // (junoSearchInputDebounceInterval).
        Timer { id: searchDebounce; interval: 300; onTriggered: root.runSearch() }
        // A page (Teams' Fluent Tab in its vertical TabList, Teams desktop
        // 26334.1703.5459.7547 on testpc2, 2026-12-19, TASK-0681): open or
        // under the pointer it's the same white (#242424 Dark, #1AEBFF High
        // contrast) with a 1 px rgba(0,0,0,0.05) border (rgba(255,255,255,
        // 0.1) Dark, none High contrast), its label NeutralForeground1 and
        // never bold; otherwise transparent with a NeutralForeground2 label.
        // Keyboard: Tab reaches the open page, Up / Down move the focus
        // between pages and wrap, Home / End go to the first and last
        // (settings_tabs.mjs), Enter or Space opens the focused page and
        // takes the focus to its first control (Teams 26334: Enter on Chats
        // and channels focused its first setting), and Tab from any page
        // goes to the open page's first control; the focus ring is 2 px
        // just outside the page (black, white in Dark and High contrast).
        component NavItem: Rectangle {
            id: ni
            property var def
            readonly property bool sel: root.page === def.key
            readonly property bool lit: sel || nh.hovered
            /// The view's theme (one lookup).
            readonly property Theme th: root.th
            // (The pane less 34.)
            width: parent ? parent.width : 246; height: 32; radius: 4
            color: lit ? ni.th.pick("#FFFFFF", "#242424", ni.th.hcHighlight) : "transparent"
            border.color: lit ? ni.th.pick(Qt.rgba(0, 0, 0, 0.05), Qt.rgba(1, 1, 1, 0.1), "transparent") : "transparent"; border.width: 0.67
            FluentIcon { x: 16.7; anchors.verticalCenter: parent.verticalCenter; size: 20; name: ni.sel ? ni.def.icon + "-filled" : ni.def.icon; color: ni.th.onFill(ni, ni.sel ? ni.th.brand : ni.lit ? ni.th.text : ni.th.textStrong) }
            Text {
                x: 49.7; anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.PlainText
                text: ni.def.label
                font.family: ni.th.font; font.pixelSize: 14
                color: ni.th.onFill(ni, ni.lit ? ni.th.text : ni.th.textStrong)
            }
            readonly property bool ringShown: ring.visible
            Rectangle {
                id: ring
                visible: ni.activeFocus
                x: -2; y: -2; width: parent.width + 4; height: parent.height + 4; radius: 6
                color: "transparent"
                border.width: 2; border.color: ni.th.dark || ni.th.highContrast ? "#FFFFFF" : "#000000"
            }
            HoverHandler { id: nh; cursorShape: Qt.PointingHandCursor }
            // (A click and an assistive technology's press: TASK-0662.)
            function select() { root.page = ni.def.key; root.subPage = "" }
            TapHandler { onTapped: ni.select() }
            activeFocusOnTab: sel
            Keys.onPressed: e => {
                const k = e.key === Qt.Key_Down ? "down" : e.key === Qt.Key_Up ? "up" : e.key === Qt.Key_Home ? "home" : e.key === Qt.Key_End ? "end" : ""
                if (k) { nav.moveFocus(ni, k); e.accepted = true }
                // Tab leaves the list for the open page whichever page has
                // the focus (Qt's own order would stop at the open page's tab,
                // the list's one tab stop, again: Codex on #794); Shift+Tab
                // goes back to Find in Settings.
                else if (e.key === Qt.Key_Tab && !(e.modifiers & Qt.ShiftModifier)) e.accepted = nav.focusPageNow()
                else if (e.key === Qt.Key_Backtab || (e.key === Qt.Key_Tab && (e.modifiers & Qt.ShiftModifier))) { find.forceActiveFocus(Qt.BacktabFocusReason); e.accepted = true }
                else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) { if (!e.isAutoRepeat) { ni.select(); nav.focusPage() } e.accepted = true }
            }
            Accessible.role: Accessible.PageTab
            Accessible.name: def.label
            Accessible.selected: sel
            Accessible.onPressAction: ni.select()
        }
        /// The shown pages in order (About last) and the keyboard's move
        /// between them.
        function navItems() {
            const out = []
            for (let i = 0; i < navPages.count; i++) { const it = navPages.itemAt(i); if (it && it.visible) out.push(it) }
            if (aboutNav.visible) out.push(aboutNav)
            return out
        }
        /// The opened page's first control takes the focus (once the page
        /// has been laid out).
        function focusPage() { Qt.callLater(nav.focusPageNow) }
        function focusPageNow() {
            const f = root.firstFocusable(pageCol)
            if (f) f.forceActiveFocus(Qt.TabFocusReason)
            return !!f
        }
        function moveFocus(from, key) {
            const items = navItems()
            const i = SettingsTabs.tabKeyTarget(key, items.indexOf(from), items.length)
            if (i >= 0) items[i].forceActiveFocus(Qt.TabFocusReason)
        }
        // While the box has a query its results take the pages' place
        // (About too).
        readonly property bool searching: root.searched.trim().length > 0
        Column {
            visible: !nav.searching
            x: 17; y: 120; width: nav.width - 34
            spacing: 1
            Repeater {
                id: navPages
                model: root.pages
                NavItem { required property var modelData; def: modelData }
            }
            Accessible.role: Accessible.PageTabList
            Accessible.name: qsTr("Settings")
        }
        NavItem { id: aboutNav; visible: !nav.searching; x: 17; y: parent.height - 49; width: nav.width - 34; def: ({ key: "about", label: qsTr("About OST"), icon: "info-20" }) }
        // The results (Teams' search-results list, measured on winpc
        // 2026-11-29): from 117 down, rows 246 x 40 (the pane less 34,
        // radius 4) at 17, 46
        // apart; each the page's icon (20, 14 in) and "Page > Setting" (14/20,
        // NeutralForeground1, one line, elided) 42 in; white under the
        // pointer.
        ListView {
            id: results
            visible: nav.searching && count > 0
            x: 0; y: 117; width: parent.width; height: parent.height - y
            topMargin: 9; bottomMargin: 8
            clip: true
            spacing: 6
            model: root.searchResults
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            keyNavigationEnabled: true
            Keys.onUpPressed: e => { if (currentIndex <= 0) { find.forceActiveFocus(); e.accepted = true } else decrementCurrentIndex() }
            Keys.onReturnPressed: if (currentItem) (currentItem as SearchHit).pick()
            Keys.onEnterPressed: if (currentItem) (currentItem as SearchHit).pick()
            Keys.onSpacePressed: if (currentItem) (currentItem as SearchHit).pick()
            delegate: SearchHit {}
            // (A type of its own, so pick() is typed where it's called.)
            component SearchHit: Item {
                id: hitItem
                required property var modelData
                required property int index
                width: results.width; height: 40
                function pick() { root.openSearchResult(modelData) }
                Rectangle {
                    id: hitRow
                    readonly property var modelData: hitItem.modelData
                    readonly property int index: hitItem.index
                    x: 17; width: parent.width - 34; height: 40; radius: 4
                    color: hith.hovered ? root.th.hc(root.th.surface, root.th.hcHighlight) : "transparent"
                    function pick() { hitItem.pick() }
                    // The keyboard's focus ring (2 px NeutralForeground1).
                    Rectangle {
                        visible: results.activeFocus && results.currentIndex === hitRow.index
                        anchors.fill: parent; radius: 4
                        color: "transparent"; border.width: 2; border.color: root.th.text
                    }
                    FluentIcon {
                        x: 14; anchors.verticalCenter: parent.verticalCenter; size: 20
                        name: root.categoryIcon(hitRow.modelData.category)
                        color: root.th.onFill(hitRow, root.th.text)
                    }
                    Text {
                        x: 42; width: parent.width - 58; anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.PlainText
                        text: hitRow.modelData.label
                        elide: Text.ElideRight; maximumLineCount: 1
                        font.family: root.th.font; font.pixelSize: 14
                        lineHeight: 20; lineHeightMode: Text.FixedHeight
                        color: root.th.onFill(hitRow, root.th.text)
                    }
                    HoverHandler { id: hith; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { results.currentIndex = hitRow.index; hitRow.pick() } }
                    Accessible.role: Accessible.ListItem
                    Accessible.name: modelData.accessible
                    Accessible.onPressAction: hitRow.pick()
                }
            }
            Accessible.role: Accessible.List
        }
        // Nothing found: Teams' picture (200 x 181) and "We didn't find any
        // matches." under it, centred under the box.
        Column {
            visible: nav.searching && results.count === 0
            anchors.horizontalCenter: parent.horizontalCenter
            y: findBox.y + findBox.height + (parent.height - findBox.y - findBox.height - height) / 2
            Image {
                asynchronous: true
                anchors.horizontalCenter: parent.horizontalCenter
                width: 200; height: 181
                sourceSize: Qt.size(400, 362)
                source: "../assets/illustrations/settings-search-no-results.svg"
            }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                text: qsTr("We didn't find any matches.", "framework:kkp4kzog")
                font.family: root.th.font; font.pixelSize: 14
                lineHeight: 20; lineHeightMode: Text.FixedHeight
                color: root.th.text
            }
        }
    }


    // Header.
    Rectangle {
        id: header
        anchors { left: nav.right; right: parent.right; top: parent.top }
        height: 61
        color: root.th.surface
        // Teams' page title (entity-header) ends in a 1 px border, the
        // header's last pixel row, at rest and scrolled alike, with no
        // shadow: #E0E0E0 in Light, #0A0A0A in Dark, white in High contrast
        // (Teams 26334.1703.5459.7547 on testpc2, 2026-12-19, TASK-0865).
        // The page starts under it, so its cards scroll up to the line and
        // are cut there.
        Rectangle {
            id: titleDivider
            anchors.bottom: parent.bottom
            width: parent.width; height: 1
            color: root.th.pick("#E0E0E0", "#0A0A0A", "#FFFFFF")
        }
        Row {
            x: 20; y: 17.6; spacing: 8
            Text {
                visible: !!root.subPage
                textFormat: Text.PlainText
                text: (root.pages.find(p => p.key === root.page) || {}).label || ""
                font.family: root.th.font; font.pixelSize: 18; lineHeight: 25.7; lineHeightMode: Text.FixedHeight
                color: crumbHover.hovered ? root.th.text : root.th.textStrong
                HoverHandler { id: crumbHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.subPage = "" }
                Accessible.role: Accessible.Link
                Accessible.name: text
            }
            FluentIcon { visible: !!root.subPage; anchors.verticalCenter: parent.verticalCenter; name: "chevron-right-16"; size: 16; color: root.th.textStrong }
            // Intelligent call delegation's own sub-pages: "Calls ›
            // Intelligent call delegation › Voice and greeting".
            Text {
                visible: root.attendantSub
                text: qsTr("Intelligent call delegation")
                font.family: root.th.font; font.pixelSize: 18; lineHeight: 25.7; lineHeightMode: Text.FixedHeight
                color: crumb2Hover.hovered ? root.th.text : root.th.textStrong
                HoverHandler { id: crumb2Hover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.subPage = "attendant" }
                Accessible.role: Accessible.Link
                Accessible.name: text
            }
            FluentIcon { visible: root.attendantSub; anchors.verticalCenter: parent.verticalCenter; name: "chevron-right-16"; size: 16; color: root.th.textStrong }
            Text {
                textFormat: Text.PlainText
                text: root.subPage === "attendantGreeting" ? qsTr("Voice and greeting") : root.subPage === "attendantInstructions" ? qsTr("Custom instructions") : root.subPage === "attendantHours" ? qsTr("Follow-ups") : root.subPage === "channelNotifs" ? qsTr("Manage") : root.subPage === "attendant" ? qsTr("Intelligent call delegation") : root.subPage === "callGroup" ? qsTr("Call group") : root.subPage === "delegates" ? qsTr("Manage delegates") : root.subPage === "oof" ? qsTr("Out of office") : root.subPage === "priority" ? qsTr("Manage priority access") : root.subPage === "blocked" ? qsTr("Manage blocked people") : root.subPage === "spellcheck" ? qsTr("Manage spellcheck languages") : root.subPage === "status" ? qsTr("Manage status notifications") : root.subPage === "connected" ? qsTr("Manage devices") : root.subPage === "stationary" ? qsTr("Stationary device location") : root.subPage === "ddv" ? qsTr("Diagnostic data viewer") : root.subPage === "interpreters" ? qsTr("Manage interpreters") : root.subPage === "findMe" ? qsTr("Manage how people can find you") : root.subPage === "profile" ? qsTr("Your profile") : root.subPage === "tflBlocked" ? qsTr("Blocked users") : root.subPage === "tflSync" ? qsTr("Synced contacts") : root.page === "about" ? qsTr("About OST") : (root.pages.find(p => p.key === root.page) || {}).label || ""
                font.family: root.th.font; font.pixelSize: 18; font.weight: Font.Bold; lineHeight: 25.7; lineHeightMode: Text.FixedHeight
                color: root.th.text
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
        }
        // Teams' About header button when an update is available: Update
        // now (OST: the release's page, to get it).
        SettingsParts.Button {
            readonly property var u: Backends.settings.updateJson ? JSON.parse(Backends.settings.updateJson) : ({})
            visible: root.page === "about" && u.state === "available"
            primary: true
            anchors.right: parent.right; anchors.rightMargin: Math.max(22, content.width - pageCol.x - pageCol.width)
            y: 14.8
            label: qsTr("Update now")
            onClicked: if (u.url) Backends.core.openExternal(u.url)
        }
    }

    // The page.
    Flickable {
        id: content
        anchors { left: nav.right; right: parent.right; top: header.bottom; bottom: parent.bottom }
        contentHeight: pageCol.y + pageCol.implicitHeight + 32
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        // Teams' arrival highlight on the setting a link opened (settings-app
        // module 266576, measured on winpc with Customize app bar): an inset
        // 1 px colorPaletteDarkOrangeBorderActive edge inside the card's
        // border that fades out over 4 s (ease-out) after 50 ms.
        Rectangle {
            id: highlight
            z: 10
            visible: false
            color: "transparent"
            border.width: 1
            border.color: root.th.dark ? "#E9835E" : "#DA3B01"
            property Item card: null
            function show(c) {
                card = c
                const p = c.mapToItem(content.contentItem, 0, 0)
                const bw = c.border ? c.border.width : 0
                x = p.x + bw; y = p.y + bw; width = c.width - 2 * bw; height = c.height - 2 * bw
                radius = Math.max(0, (c.radius || 0) - bw)
                opacity = 1; visible = true
                fade.restart()
            }
            function stop() { fade.stop(); visible = false; card = null }
            SequentialAnimation {
                id: fade
                PauseAnimation { duration: 50 }
                NumberAnimation { target: highlight; property: "opacity"; from: 1; to: 0; duration: 4000; easing.type: Easing.OutQuad }
                ScriptAction { script: highlight.visible = false }
            }
            Connections { target: root; function onPageChanged() { highlight.stop() } function onSubPageChanged() { highlight.stop() } }
        }
        Column {
            id: pageCol
            x: 20; y: 12
            // (Teams' cards fill the page less its 20 and 22 edges: 594 in
            // a 984-wide window, 790 at 1280, 1070 at 1600.)
            width: content.width - 42
            spacing: 12

            // ---- General ----
            SettingsParts.Card {
                visible: root.page === "general" && !root.subPage
                icon: "settings-20"; title: qsTr("System")
                SettingsParts.CheckRow {
                    label: qsTr("Auto-start OST")
                    usable: !root.locked("autoStart")
                    checked: root.local("autoStart", "false") === "true"
                    onToggled: on => { Backends.settings.setSetting("autoStart", on ? "true" : "false"); checked = on }
                }
                SettingsParts.Managed { indent: 28; visible: root.locked("autoStart") }
                SettingsParts.CheckRow {
                    label: qsTr("Open application in background")
                    checked: root.local("openInBackground", "false") === "true"
                    onToggled: on => { Backends.settings.setSetting("openInBackground", on ? "true" : "false"); checked = on }
                }
                SettingsParts.CheckRow {
                    label: qsTr("On close, keep the application running")
                    checked: root.local("keepRunning", "true") !== "false"
                    onToggled: on => { Backends.settings.setSetting("keepRunning", on ? "true" : "false"); checked = on }
                }
            }
            // Teams' "Opening content in Teams windows" (measured on winpc
            // 2026-11-20, Teams 26304): the two pictures (148 x 88, 24.6
            // under the header, labels 4 under them), then a table (24.7
            // under the labels): "Content" (14/700) with Main window and New
            // window columns 108 wide from 346.5 in, a 29 tall header and
            // 32 tall rows, each row a radio pair centred in its columns.
            // Rows: notifications and links (Teams' client preference
            // windowing.shouldOpenContentInNewWindow, kept on this device)
            // and new chats (the synced alwaysPopOutNewChat).
            SettingsParts.Card {
                id: windowModeCard
                visible: root.page === "general" && !root.subPage && root.windowCards.consolidated
                icon: "chat-multiple-20"; title: qsTr("Opening content in OST windows")
                bodyGap: 24.6
                subtitle: qsTr("Choose to open the following content in either the main window or a new window. This will only apply to this account.")
                readonly property string variant: root.th.classic ? "classic" : root.th.pick("default", "dark", "contrast")
                Row {
                    x: 8.3; spacing: 28
                    Repeater {
                        model: [{ key: "mainwindow", label: qsTr("Main window") }, { key: "popout", label: qsTr("New window") }]
                        Column {
                            id: newChatChoice
                            required property var modelData
                            spacing: 4
                            Image { asynchronous: true; width: 148; height: 88; source: "../assets/settings/new-chat-" + newChatChoice.modelData.key + "-" + windowModeCard.variant + ".svg"; sourceSize: Qt.size(296, 176); fillMode: Image.PreserveAspectFit }
                            Text { width: 146.7; textFormat: Text.PlainText; text: newChatChoice.modelData.label; font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text }
                        }
                    }
                }
                SettingsParts.Gap { size: 24.7 }
                Item {
                    width: parent.width; height: 29
                    Text { width: 346.5; height: 29; verticalAlignment: Text.AlignVCenter; text: qsTr("Content"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Bold; color: root.th.text }
                    Text { x: 346.5; width: 108; height: 29; verticalAlignment: Text.AlignVCenter; horizontalAlignment: Text.AlignHCenter; text: qsTr("Main window"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Bold; color: root.th.text }
                    Text { x: 454.5; width: 108; height: 29; verticalAlignment: Text.AlignVCenter; horizontalAlignment: Text.AlignHCenter; text: qsTr("New window"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Bold; color: root.th.text }
                }
                Repeater {
                    model: [{ key: "content", label: qsTr("Notifications and links to chats, channels, and messages") },
                            { key: "pages", label: qsTr("Pages", "framework:k26v8yvi3") },
                            { key: "chats", label: qsTr("New chats") }].filter(r => root.windowCards.rows.indexOf(r.key) >= 0)
                    Item {
                        id: wmRow
                        required property var modelData
                        width: parent.width; height: 32
                        readonly property bool popout: { void root.windowContentVersion; void root.synced; return root.windowPopout(modelData.key) }
                        function choose(p) { root.chooseWindow(modelData.key, p) }
                        Text { width: 346.5; height: 32; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight; textFormat: Text.PlainText; text: wmRow.modelData.label; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                        Repeater {
                            model: [false, true]
                            Item {
                                required property bool modelData
                                x: 346.5 + (modelData ? 108 : 0) + 38; width: 32; height: 32
                                SettingsParts.Dot { anchors.centerIn: parent; checked: wmRow.popout === parent.modelData; hovered: wmHover.hovered }
                                HoverHandler { id: wmHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: wmRow.choose(parent.modelData) }
                                Accessible.role: Accessible.RadioButton
                                Accessible.name: wmRow.modelData.label + ", " + (modelData ? qsTr("New window") : qsTr("Main window"))
                                Accessible.checked: wmRow.popout === modelData
                            }
                        }
                    }
                }
            }
            // Teams 26334's separate window cards (settings-app's wp, wb and
            // wv), without the consolidated flag: a card each for the
            // content, pages and new chats with its flag (WindowCard.qml).
            Repeater {
                model: root.page === "general" && !root.subPage && !root.windowCards.consolidated ? root.windowCards.rows : []
                WindowCard {
                    required property string modelData
                    key: modelData; th: root.th; settings: Backends.settings
                }
            }
            // Teams' Meeting card (measured on winpc 2026-11-16). "New
            // meeting controls" is a Teams Labs feature (OptIn): Teams keeps
            // it on this device only (its cache storage), so OST keeps it in
            // its local settings; on, the meeting window uses Teams' new
            // controls (InlineCentered). Turning it off opens Teams'
            // thumbs-down feedback form (OST's, sent to its GitHub).
            SettingsParts.Card {
                visible: root.page === "general" && !root.subPage
                icon: "video-20"; title: qsTr("Meeting")
                SettingsParts.SwitchRow {
                    id: newControlsRow
                    label: qsTr("New meeting controls")
                    sublabel: qsTr("Meetings are easier than ever with a simplified, organized, and intuitive experience.")
                    on: root.local("newMeetingControls", "false") === "true"
                    onToggled: v => {
                        Backends.settings.setSetting("newMeetingControls", v ? "true" : "false")
                        newControlsRow.on = v
                        if (!v) root.feedbackRequested("problem", "New meeting controls", "Turned off New meeting controls")
                    }
                }
                SettingsParts.SwitchRow {
                    id: leaveRow
                    label: qsTr("Ask me to confirm when I leave a meeting")
                    on: root.local("leaveConfirmation", "false") === "true"
                    onToggled: v => { Backends.settings.setSetting("leaveConfirmation", v ? "true" : "false"); leaveRow.on = v }
                }
            }
            // Teams' Language and regional formats card (measured on winpc
            // 2026-11-14): Follow OS settings (on: the choices show the OS's,
            // greyed), else App language (OST's text is English, so its
            // English locales), one of Teams' eight date formats and four
            // time formats, and Save and restart: they apply after a
            // restart, as in Teams. (Its "Manage Windows settings" link is
            // Windows' own.)
            SettingsParts.Card {
                id: regionalCard
                visible: root.page === "general" && !root.subPage
                icon: "local-language-20"; title: qsTr("Language and regional formats")
                // (Teams 26304's note, testpc1 2026-12-11, TASK-0680.)
                subtitle: qsTr("Restart OST to apply language and regional format settings")
                property var opts: JSON.parse(Backends.core.regionalOptionsJson())
                property bool followOs: opts.followOs
                property string appLanguage: opts.appLanguage
                property string dateFormat: opts.dateFormat || opts.os.dateFormat
                property string timeFormat: opts.timeFormat || opts.os.timeFormat
                onVisibleChanged: if (visible) reset()
                function reset() {
                    opts = JSON.parse(Backends.core.regionalOptionsJson())
                    followOs = opts.followOs; appLanguage = opts.appLanguage
                    dateFormat = opts.dateFormat || opts.os.dateFormat; timeFormat = opts.timeFormat || opts.os.timeFormat
                }
                readonly property bool changed: followOs !== opts.followOs || (!followOs && (appLanguage !== opts.appLanguage || dateFormat !== (opts.dateFormat || opts.os.dateFormat) || timeFormat !== (opts.timeFormat || opts.os.timeFormat)))
                // Teams' samples: January 31 of this year, 1:01 to 23:59.
                function dateSample(p) { return root.th.fmtDate(new Date(new Date().getFullYear(), 0, 31), p) }
                function timeSample(p) {
                    const q = p.replace(/tt/g, "AP"), y = new Date().getFullYear()
                    return root.th.fmtTime(new Date(y, 0, 31, 1, 1), q) + " - " + root.th.fmtTime(new Date(y, 0, 31, 23, 59), q)
                }
                // The current choice first, then the others in Teams' order.
                function ordered(list, cur) { return [cur].concat(list.filter(x => x !== cur)) }
                readonly property var dates: ordered(opts.dateFormats, followOs ? opts.os.dateFormat : dateFormat)
                readonly property var times: ordered(opts.timeFormats.map(t => t.short), followOs ? opts.os.timeFormat : timeFormat)
                SettingsParts.SwitchRow {
                    label: qsTr("Follow OS settings")
                    on: regionalCard.followOs
                    onToggled: v => regionalCard.followOs = v
                }
                // Teams' "Manage Windows settings": the desktop's own region
                // settings (KDE or GNOME), 15 under the switch.
                SettingsParts.Link {
                    visible: Backends.settings.hasOsSettings("region")
                    text: qsTr("Manage OS settings", "framework:k2ui0wj94"); font.pixelSize: 14
                    height: 16.1; verticalAlignment: Text.AlignVCenter
                    onClicked: Backends.settings.openOsSettings("region")
                    Accessible.role: Accessible.Link
                    Accessible.name: text
                }
                SettingsParts.Gap { size: Backends.settings.hasOsSettings("region") ? 15 : 4 }
                SettingsParts.SubHeading { text: qsTr("App language") }
                SettingsParts.Gap { size: 10.6 }
                SearchCombobox {
                    width: 258.7; height: 30.7
                    enabled: !regionalCard.followOs
                    options: regionalCard.opts.languages.map(l => ({ key: l.code, label: l.nativeName, sublabel: l.name }))
                    // Following the OS: the OS's language, greyed (Teams
                    // 26304 shows "English (United States)", TASK-0680).
                    current: regionalCard.followOs ? regionalCard.opts.os.appLanguage : regionalCard.appLanguage
                    accessibleName: qsTr("App language")
                    onPicked: code => regionalCard.appLanguage = code
                }
                SettingsParts.Gap { size: 15.7 }
                SettingsParts.SubHeading { text: qsTr("Date format") }
                SettingsParts.Gap { size: 10.6 }
                OutlineDropdown {
                    width: 292.7; height: 30
                    enabled: !regionalCard.followOs
                    options: regionalCard.dates.map(p => ({ label: regionalCard.dateSample(p) }))
                    current: 0
                    accessibleName: qsTr("Date format")
                    onPicked: i => regionalCard.dateFormat = regionalCard.dates[i]
                }
                SettingsParts.Gap { size: 15.7 }
                SettingsParts.SubHeading { text: qsTr("Time format") }
                SettingsParts.Gap { size: 10.6 }
                OutlineDropdown {
                    width: 292.7; height: 30
                    enabled: !regionalCard.followOs
                    options: regionalCard.times.map(p => ({ label: regionalCard.timeSample(p) }))
                    current: 0
                    accessibleName: qsTr("Time format")
                    onPicked: i => regionalCard.timeFormat = regionalCard.times[i]
                }
                SettingsParts.Gap { size: 15.7 }
                SettingsParts.Button {
                    visible: regionalCard.changed
                    x: -8
                    primary: true
                    label: regionalCard.followOs ? qsTr("Restart") : qsTr("Save and restart")
                    onClicked: Backends.core.saveRegionalAndRestart(regionalCard.followOs, regionalCard.appLanguage, regionalCard.dateFormat, regionalCard.timeFormat)
                }
                SettingsParts.Gap { size: regionalCard.changed ? 10 : 0 }
            }
            // Teams' Time zone card (its "Manage Windows settings" link is
            // Windows' own).
            SettingsParts.Card {
                visible: root.page === "general" && !root.subPage
                icon: "globe-20"; title: qsTr("Time zone")
                subtitle: qsTr("You can adjust the time zone from your OS settings.")
                SettingsParts.SubHeading { textFormat: Text.PlainText; text: qsTr("Current time zone: %1").arg(Backends.core.timeZoneName()) }
                // Teams' "Manage Windows settings": the desktop's own date
                // and time settings (KDE or GNOME).
                SettingsParts.Link {
                    visible: Backends.settings.hasOsSettings("timezone")
                    text: qsTr("Manage OS settings", "framework:k7ikk1urg"); font.pixelSize: 14
                    height: 16.1; verticalAlignment: Text.AlignVCenter
                    onClicked: Backends.settings.openOsSettings("timezone")
                    Accessible.role: Accessible.Link
                    Accessible.name: qsTr("Link to Manage your OS time zone settings")
                }
                SettingsParts.Gap { size: Backends.settings.hasOsSettings("timezone") ? 15 : 8 }
            }
            // Teams' Translation card (measured on winpc 2026-11-14): the
            // language to translate into (a searchable combobox of Teams'
            // translation languages), how to handle other languages, and
            // the languages never to translate as chips (yours first, with
            // no remove). Kept on this device, as Teams does.
            SettingsParts.Card {
                id: translationCard
                visible: root.page === "general" && !root.subPage
                icon: "translate-20-filled"; title: qsTr("Translation")
                property var settings: JSON.parse(Backends.settings.translationSettingsJson())
                property var languages: JSON.parse(Backends.settings.translationLanguagesJson())
                Connections {
                    target: Backends.settings
                    function onTranslationLanguagesReady() { translationCard.languages = JSON.parse(Backends.settings.translationLanguagesJson()) }
                }
                onVisibleChanged: if (visible) {
                    settings = JSON.parse(Backends.settings.translationSettingsJson())
                    if (languages.length === 0) languages = JSON.parse(Backends.settings.translationLanguagesJson())
                }
                function nameOf(code) { const l = languages.find(x => x.code === code); return l ? l.name : code }
                function save(key, value) {
                    Backends.settings.setSetting(key, value)
                    settings = JSON.parse(Backends.settings.translationSettingsJson())
                }
                readonly property var modes: ["SUGGEST_TRANSLATION", "ALWAYS_TRANSLATE", "NEVER_TRANSLATE"]
                // The other known languages (yours is its own chip).
                readonly property var others: settings.known.filter(k => k !== settings.target)
                SettingsParts.SubHeading { text: qsTr("Translate messages into this language") }
                SettingsParts.Gap { size: 10 }
                SearchCombobox {
                    id: translationTargetBox
                    width: 294; height: 32
                    options: translationCard.languages.map(l => ({ key: l.code, label: l.native, sublabel: l.english }))
                    current: translationCard.settings.target
                    accessibleName: qsTr("Translate messages into this language")
                    onPicked: code => {
                        // Your new language is one you never translate.
                        const known = translationCard.settings.known.filter(k => k !== code).concat([code])
                        translationCard.save("translationTarget", code)
                        translationCard.save("translationKnown", JSON.stringify(known))
                    }
                }
                SettingsParts.Gap { size: 15 }
                SettingsParts.SubHeading { text: qsTr("How to handle messages in other languages") }
                SettingsParts.Gap { size: 10 }
                OutlineDropdown {
                    width: 294; height: 31.3
                    options: [{ label: qsTr("Ask me before translating") }, { label: qsTr("Auto-translate all messages") }, { label: qsTr("Never Translate") }]
                    current: Math.max(0, translationCard.modes.indexOf(translationCard.settings.mode))
                    accessibleName: qsTr("How to handle messages in other languages")
                    onPicked: i => translationCard.save("translationMode", translationCard.modes[i])
                }
                SettingsParts.Gap { size: 15 }
                SettingsParts.SubHeading { text: qsTr("Never translate messages in these languages") }
                SettingsParts.Gap { size: 10 }
                OutlineDropdown {
                    id: addLanguage
                    width: 294; height: 31.3
                    maxListHeight: 332
                    placeholder: qsTr("Add another language")
                    current: -1
                    readonly property var choices: translationCard.languages.filter(l => translationCard.settings.known.indexOf(l.code) < 0 && l.code !== translationCard.settings.target)
                    options: choices.map(l => ({ label: l.name }))
                    accessibleName: qsTr("Never translate messages in these languages")
                    onPicked: i => translationCard.save("translationKnown", JSON.stringify(translationCard.settings.known.concat([choices[i].code])))
                }
                SettingsParts.Gap { size: 15 }
                Flow {
                    x: -8; width: parent.width + 8
                    spacing: 12
                    bottomPadding: 12
                    Repeater {
                        model: [translationCard.settings.target].concat(translationCard.others)
                        // Teams' chip: a pill with a 0.67 NeutralStroke1 border,
                        // 14 px semibold 12 in, 31.3 tall; the others carry a
                        // dismiss (20) and remove themselves when clicked.
                        Rectangle {
                            id: chip
                            required property string modelData
                            required property int index
                            readonly property bool removable: index > 0
                            width: chipRow.width + 24; height: 31.3
                            radius: height / 2
                            color: chipHover.hovered && removable ? root.th.pick("#F5F5F5", "#3D3D3D", "#1AEBFF") : root.th.surface
                            border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
                            Row {
                                id: chipRow
                                x: 12; anchors.verticalCenter: parent.verticalCenter
                                spacing: 4
                                Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: translationCard.nameOf(chip.modelData); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(chip, root.th.text) }
                                FluentIcon { visible: chip.removable; anchors.verticalCenter: parent.verticalCenter; name: "dismiss-20"; size: 20; color: root.th.onFill(chip, root.th.text) }
                            }
                            HoverHandler { id: chipHover; enabled: chip.removable; cursorShape: Qt.PointingHandCursor }
                            TapHandler { enabled: chip.removable; onTapped: translationCard.save("translationKnown", JSON.stringify(translationCard.settings.known.filter(k => k !== chip.modelData))) }
                            Accessible.role: chip.removable ? Accessible.Button : Accessible.StaticText
                            Accessible.name: chip.removable ? qsTr("Remove %1 from known languages").arg(translationCard.nameOf(chip.modelData)) : translationCard.nameOf(chip.modelData)
                            Accessible.onPressAction: if (chip.removable) translationCard.save("translationKnown", JSON.stringify(translationCard.settings.known.filter(k => k !== chip.modelData)))
                        }
                    }
                }
            }
            // Teams' Editor spellcheck card (measured on winpc 2026-11-14): Manage
            // opens Manage spellcheck languages; with languages chosen they
            // are listed as radios (the language whose options show). Your
            // languages and dictionary are kept by Microsoft Editor (AugLoop,
            // src/api/editor.rs).
            SettingsParts.Card {
                id: editorSpellCard
                visible: root.page === "general" && !root.subPage
                icon: "local-language-20"; title: qsTr("Editor spellcheck")
                subtitle: qsTr("Customize Editor to check for spelling and grammar improvements in up to three languages. If you'd like to include a different language or remove an old one, select Manage spellcheck languages.")
                trailing: Component { SettingsParts.Button { label: qsTr("Manage"); onClicked: root.subPage = "spellcheck" } }
                property var st: JSON.parse(Backends.settings.editorSettingsJson())
                /// The languages you saved (Teams 26304 lists only those:
                /// with none, the card is its text and Manage, TASK-0680).
                readonly property var saved: st.saved || []
                property string selected: ""
                Connections {
                    target: Backends.settings
                    function onEditorSettingsChanged() { editorSpellCard.st = JSON.parse(Backends.settings.editorSettingsJson()) }
                }
                onVisibleChanged: if (visible) Backends.settings.editorReadSettings()
                function nameOf(code) { const l = st.supported.find(x => x.code === code); return l ? l.native : code }
                Column {
                    width: parent.width
                    topPadding: editorSpellCard.saved.length ? 10 : 0
                    Repeater {
                        model: editorSpellCard.saved
                        SettingsParts.RadioRow {
                            required property string modelData
                            required property int index
                            label: editorSpellCard.nameOf(modelData)
                            checked: (editorSpellCard.selected || editorSpellCard.saved[0]) === modelData
                            onPicked: editorSpellCard.selected = modelData
                        }
                    }
                }
                // The chosen language's options (Teams' measured layout): Correct
                // words while typing, then each category's switch over its
                // checkboxes (greyed while the category is off).
                readonly property string optLang: selected || saved[0] || ""
                property var cats: []
                function loadCats() { cats = optLang ? JSON.parse(Backends.settings.editorCategoriesJson(optLang)).filter(c => c.priority <= 0) : [] }
                onOptLangChanged: loadCats()
                onStChanged: loadCats()
                function value(id, def) { const m = st.critiques[optLang]; return m && m[id] !== undefined ? Number(m[id]) : def }
                function setValue(id, v) {
                    const all = JSON.parse(JSON.stringify(st.critiques || {}))
                    all[optLang] = all[optLang] || {}
                    all[optLang][id] = String(v)
                    Backends.settings.setSetting("editorCritiques", JSON.stringify(all))
                }
                SettingsParts.Gap { size: editorSpellCard.optLang ? 15 : 0 }
                SettingsParts.SwitchRow {
                    visible: editorSpellCard.optLang !== ""
                    label: qsTr("Correct words while typing")
                    on: editorSpellCard.st.autocorrect.indexOf(editorSpellCard.optLang) >= 0
                    onToggled: v => {
                        const l = editorSpellCard.st.autocorrect.filter(x => x !== editorSpellCard.optLang)
                        Backends.settings.setSetting("editorAutoCorrect", JSON.stringify(v ? l.concat([editorSpellCard.optLang]) : l))
                    }
                }
                Repeater {
                    model: editorSpellCard.cats
                    Column {
                        id: catCol
                        required property var modelData
                        readonly property bool catOn: editorSpellCard.value(modelData.id, 1) === 1
                        // Its last row's 8 px gap, dropped when it ends the card.
                        readonly property real trailingGap: 8
                        width: parent.width
                        SettingsParts.SwitchRow {
                            label: catCol.modelData.name
                            on: catCol.catOn
                            height: 44
                            onToggled: v => editorSpellCard.setValue(catCol.modelData.id, v ? 1 : 0)
                        }
                        Repeater {
                            model: catCol.modelData.critiques.filter(t => t.priority <= 0 && t.binary)
                            SettingsParts.CheckRow {
                                required property var modelData
                                rowHeight: 40
                                label: modelData.name
                                usable: catCol.catOn
                                checked: editorSpellCard.value(modelData.id, modelData.default) === 1
                                onToggled: v => editorSpellCard.setValue(modelData.id, v ? 1 : 0)
                            }
                        }
                    }
                }
            }
            SettingsParts.Card {
                visible: root.page === "general" && !root.subPage && !root.personal
                icon: "calendar-arrow-right-20"; title: qsTr("Out of office")
                subtitle: qsTr("Schedule out of office and set automatic replies")
                trailing: Component { SettingsParts.Button { label: qsTr("Schedule"); onClicked: root.subPage = "oof" } }
            }
            // Teams' Keyboard shortcuts card: its profile dropdown (248.7 x
            // 30) — Teams only, + Slack, + Zoom, + combined — saved to the
            // synced keyboardShortcutsSettings.shortcutProfile.
            SettingsParts.Card {
                visible: root.page === "general" && !root.subPage
                icon: "keyboard-20"; title: qsTr("Keyboard shortcuts")
                bodyGap: 10.6
                subtitle: qsTr("Use OST shortcuts, or combine them with those of other apps.") + " <a href=\"shortcuts\">" + qsTr("See available keyboard shortcuts") + "</a>"
                onLinkActivated: root.showShortcuts()
                OutlineDropdown {
                    width: 248.7; height: 30
                    readonly property var keys: ["default", "chats_alt", "meetings_alt", "chats_meetings_alt"]
                    readonly property string current_: {
                        let v = root.props.keyboardShortcutsSettings
                        if (typeof v === "string") { try { v = JSON.parse(v) } catch (e) { v = null } }
                        return (v && v.shortcutProfile) || "default"
                    }
                    options: [{ label: qsTr("OST only (default)") }, { label: qsTr("OST + Slack shortcuts") }, { label: qsTr("OST + Zoom shortcuts") }, { label: qsTr("OST + combined shortcuts") }]
                    current: Math.max(0, keys.indexOf(current_))
                    accessibleName: qsTr("Keyboard shortcuts")
                    onPicked: i => root.setProp("keyboardShortcutsSettings", "shortcutProfile", keys[i])
                }
                SettingsParts.Gap { size: 0.8 }
            }

            // Teams' "Use Enter or Spacebar to show content" (the synced
            // messagingSettings.disableAutomaticConvSwitchOnKeyboardNav):
            // the chat list's Up / Down then only move, Enter or Space opens.
            SettingsParts.Card {
                visible: root.page === "general" && !root.subPage
                icon: "keyboard-20"; title: qsTr("Use Enter or Spacebar to show content")
                subtitle: qsTr("Press Enter or Spacebar to open an item in a list (like @mentions, chats, or channels) and view its content.")
                trailing: Component {
                    SettingsParts.Toggle {
                        on: root.prop("userPersonalSettings", ["messagingSettings", "disableAutomaticConvSwitchOnKeyboardNav"], false) === true
                        accessibleName: qsTr("Use Enter or Spacebar to show content")
                        onToggled: v => root.setProp("userPersonalSettings", "messagingSettings.disableAutomaticConvSwitchOnKeyboardNav", v)
                    }
                }
            }
            // Teams free's General ▸ Microsoft cloud storage: your OneDrive
            // used of its total ("<0.1 GB of 5 GB (2%)"), Learn more and
            // Manage (OneDrive's storage page).
            SettingsParts.Card {
                id: storageCard
                visible: root.page === "general" && !root.subPage && root.personal
                readonly property var st: root.pers.storage || ({})
                readonly property real gb: 1024 * 1024 * 1024
                readonly property string used: !st.total ? "" : st.used < 0.1 * gb ? "<0.1 GB" : (st.used / gb).toFixed(1) + " GB"
                icon: "cloud-20"; title: qsTr("Microsoft cloud storage")
                Row {
                    visible: !!storageCard.st.total
                    spacing: 4; height: 33
                    Text { anchors.baseline: ofText.baseline; textFormat: Text.PlainText; text: storageCard.used; font.family: root.th.font; font.pixelSize: 24; font.weight: Font.DemiBold; color: root.th.text }
                    Text { id: ofText; anchors.bottom: parent.bottom; anchors.bottomMargin: 4; textFormat: Text.PlainText; text: qsTr("of %1 GB (%2%)").arg(Math.round(storageCard.st.total / storageCard.gb)).arg(Math.max(storageCard.st.used > 0 ? 1 : 0, Math.round(100 * storageCard.st.used / storageCard.st.total))); font.family: root.th.font; font.pixelSize: 16; color: root.th.text }
                }
                Rectangle {
                    visible: !!storageCard.st.total
                    width: parent.width - 28; height: 4; radius: 2
                    color: root.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF")
                    Rectangle { height: parent.height; radius: 2; color: root.th.brand; width: storageCard.st.total ? Math.max(4, parent.width * storageCard.st.used / storageCard.st.total) : 0 }
                }
                SettingsParts.Gap { size: 12 }
                SettingsParts.Link { text: qsTr("Learn more about cloud storage"); onClicked: Backends.core.openExternal("https://go.microsoft.com/fwlink/?linkid=2236870") }
                SettingsParts.Gap { size: 12 }
                SettingsParts.Button { label: qsTr("Manage"); onClicked: Backends.core.openExternal("https://account.microsoft.com/") }
            }
            // Teams' Efficiency mode card (measured on winpc 2026-11-14):
            // three radios with second lines; "auto" is Teams' default.
            SettingsParts.Card {
                id: efficiencyCard
                visible: root.page === "general" && !root.subPage && !root.personal
                icon: "top-speed-20"; title: qsTr("Efficiency mode")
                bodyGap: 26
                subtitle: qsTr("This mode reduces processor, memory and network usage and is ideal for lower performance devices or those under heavy load. Turning this on may affect some functionality such as camera resolution.")
                property string mode: root.local("efficiencyMode", "auto")
                function pick(m) { mode = m; Backends.settings.setSetting("efficiencyMode", m) }
                SettingsParts.RadioRow { label: qsTr("Use only when resources are low (Default)"); sublabel: qsTr("Reduce processor and memory usage when reduced resources are detected."); checked: efficiencyCard.mode === "auto"; onPicked: efficiencyCard.pick("auto") }
                SettingsParts.RadioRow { label: qsTr("Never use efficiency mode"); sublabel: qsTr("Prioritize a richer experience, using more system resources."); checked: efficiencyCard.mode === "off"; onPicked: efficiencyCard.pick("off") }
                SettingsParts.RadioRow { label: qsTr("Always use efficiency mode"); sublabel: qsTr("Reduce processor and memory use at all times."); checked: efficiencyCard.mode === "on"; onPicked: efficiencyCard.pick("on") }
                            }

            // ---- General ▸ Out of office ----
            OofPage {
                id: oofPage
                visible: root.page === "general" && root.subPage === "oof"
                width: parent.width
                setting: root.mt.oof || null
                onSave: v => { root.setMt("oof", v); root.subPage = "" }
                onCancel: root.subPage = ""
            }

            // ---- General ▸ Manage spellcheck languages (Teams', measured) ----
            // Your languages as 40 px rows over a divider (360 wide, with ···
            // Move up / Move down / Remove when there are several), then a
            // language picker (250 x 32) and Add (96 x 32) while fewer than three.
            SettingsParts.Card {
                id: spellManage
                visible: root.page === "general" && root.subPage === "spellcheck"
                icon: "local-language-20"; title: qsTr("Spellcheck languages")
                subtitle: qsTr("Select up to three languages you'd like Editor to work in. Make sure you select your preferred language at the top of the list.")
                property var st: JSON.parse(Backends.settings.editorSettingsJson())
                property string pick: ""
                Connections {
                    target: Backends.settings
                    function onEditorSettingsChanged() { spellManage.st = JSON.parse(Backends.settings.editorSettingsJson()) }
                }
                onVisibleChanged: if (visible) { pick = ""; Backends.settings.editorReadSettings() }
                function nameOf(code) { const l = st.supported.find(x => x.code === code); return l ? l.native : code }
                function setLanguages(l) { Backends.settings.editorSetLanguages(JSON.stringify(l)) }
                SettingsParts.Gap { size: spellManage.st.languages.length ? 15 : 0 }
                Repeater {
                    model: spellManage.st.languages
                    Item {
                        id: langRow
                        required property string modelData
                        required property int index
                        width: 360; height: 40
                        Text { y: 9.6; textFormat: Text.PlainText; text: spellManage.nameOf(langRow.modelData); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                        Rectangle {
                            id: hcFill1
                            visible: spellManage.st.languages.length > 1
                            anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                            width: 32; height: 32; radius: 4
                            color: moreHover.hovered || langMenu.opened ? root.th.menuHover : "transparent"
                            FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: root.th.onFill(hcFill1, root.th.text) }
                            HoverHandler { id: moreHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: langMenu.open() }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("More options")
                            Menu {
                                id: langMenu
                                y: parent.height
                                MenuItem { visible: langRow.index > 0; height: visible ? implicitHeight : 0; text: qsTr("Move up"); onTriggered: { const l = spellManage.st.languages.slice(); l.splice(langRow.index - 1, 0, l.splice(langRow.index, 1)[0]); spellManage.setLanguages(l) } }
                                MenuItem { visible: langRow.index < spellManage.st.languages.length - 1; height: visible ? implicitHeight : 0; text: qsTr("Move down"); onTriggered: { const l = spellManage.st.languages.slice(); l.splice(langRow.index + 1, 0, l.splice(langRow.index, 1)[0]); spellManage.setLanguages(l) } }
                                MenuItem { text: qsTr("Remove"); onTriggered: spellManage.setLanguages(spellManage.st.languages.filter(x => x !== langRow.modelData)) }
                            }
                        }
                        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.th.tableBorder; color: root.th.pick("#E0E0E0", "#3D3D3D", "#000000") }
                    }
                }
                SettingsParts.Gap { size: spellManage.st.languages.length ? 23.7 : 15 }
                Row {
                    visible: spellManage.st.languages.length < spellManage.st.max
                    spacing: 14
                    SearchCombobox {
                        width: 250; height: 32
                        options: spellManage.st.supported.filter(l => spellManage.st.languages.indexOf(l.code) < 0).map(l => ({ key: l.code, label: l.native, sublabel: l.english }))
                        current: spellManage.pick
                        accessibleName: qsTr("Select a spell check language")
                        placeholder: qsTr("Select a spell check language")
                        onPicked: code => spellManage.pick = code
                    }
                    SettingsParts.Button {
                        label: qsTr("Add")
                        height: 32
                        onClicked: if (spellManage.pick) { spellManage.setLanguages(spellManage.st.languages.concat([spellManage.pick])); spellManage.pick = "" }
                    }
                }
                SettingsParts.Gap { size: 10 }
            }

            // ---- Appearance ----
            SettingsParts.Card {
                visible: root.page === "appearance"
                icon: "dark-theme-20"; title: qsTr("Theme"); subtitle: qsTr("This will apply to all your OST apps.")
                bodyGap: 10.6
                OutlineDropdown {
                    width: 249.3; height: 30
                    readonly property var keys: ["system", "light", "dark", "classic", "highContrast"]
                    options: [{ label: qsTr("Follow operating system theme") }, { label: qsTr("Light") }, { label: qsTr("Dark") }, { label: qsTr("Classic") }, { label: qsTr("High contrast") }]
                    current: Math.max(0, keys.indexOf(Backends.settings.themeMode))
                    accessibleName: qsTr("Theme")
                    onPicked: i => Backends.settings.setSetting("theme", keys[i])
                }
                // Teams: only in the Light root.th.
                SettingsParts.Gap { size: 16.7 }
                SettingsParts.CheckRow {
                    rowHeight: 32
                    label: qsTr("Always use dark theme for calls and meetings")
                    usable: !root.th.dark && !root.th.classic
                    checked: window.darkCallSetting
                    onToggled: v => { Backends.settings.setSetting("darkCallTheme", v ? "true" : "false"); window.darkCallSetting = v }
                }
            }
            SettingsParts.Card {
                visible: root.page === "appearance"
                icon: "emoji-hand-20"; title: qsTr("Skin tone preference"); subtitle: qsTr("Reactions and emoji will appear with this skin tone.")
                // Teams' skin tone radios (measured on winpc 2026-11-14): 42 x
                // 50 each from 8 left of the text, a 30 px swatch 6 in and the
                // chosen one's 30 x 4 brand bar at 40.
                Row {
                    x: -8; spacing: 0
                    Repeater {
                        // Teams' radio names: its emoji skin tone words with
                        // the first letter capitalised.
                        model: [qsTr("none", "messaging:k1e57n758"), qsTr("light", "messaging:kdditzq3h"), qsTr("medium light", "messaging:k1ay2emet"),
                            qsTr("medium", "messaging:kcv8hdqb2"), qsTr("medium dark", "messaging:kbkrx29m7"), qsTr("dark", "messaging:k2kcmet5z")]
                            .map(t => t.length ? t[0].toUpperCase() + t.slice(1) : t)
                        Item {
                            id: toneDot
                            required property string modelData
                            required property int index
                            readonly property bool on: Backends.core.skinTone === toneDot.index
                            width: 42; height: 50
                            Rectangle { x: 6; y: 6; width: 30; height: 30; radius: 15; color: ["#FFC83D", "#F7D7C4", "#D8B094", "#BB9167", "#8E562E", "#613D30"][toneDot.index] }
                            Rectangle { visible: parent.on; x: 6; y: 40; width: 30; height: 4; radius: 2; color: root.th.brand }
                            TapHandler { onTapped: { Backends.settings.changeSetting("prop", "preferredSkinToneIndex", JSON.stringify(String(toneDot.index))); Backends.core.skinTone = toneDot.index } }
                            HoverHandler { cursorShape: Qt.PointingHandCursor }
                            Accessible.role: Accessible.RadioButton
                            Accessible.name: modelData
                            Accessible.checked: on
                        }
                    }
                }
            }

            // Teams' App bar card (measured on winpc 2026-11-14).
            SettingsParts.Card {
                id: appBarCard
                visible: root.page === "appearance"
                icon: "panel-left-text-20"; title: qsTr("App bar")
                subtitle: qsTr("Customize your app bar layout and properties")
                SettingsParts.SwitchRow {
                    id: appBarNamesRow
                    label: qsTr("Show app names")
                    on: window.appBarNames
                    onToggled: v => { Backends.settings.setSetting("appBarShowNames", v ? "true" : "false"); window.appBarNames = v }
                }
                SettingsParts.SwitchRow {
                    label: qsTr("Auto collapse app bar")
                    sublabel: qsTr("The app bar will automatically collapse after you select an app.")
                    on: window.appBarAutoCollapse
                    onToggled: v => { Backends.settings.setSetting("appBarAutoCollapse", v ? "true" : "false"); window.appBarAutoCollapse = v }
                }
            }

            // ---- Chats and channels ----
            // Teams' "Viewing chats, teams, and channels" (measured): Combined
            // or Separate (Teams in its own app), the synced
            // simpleCollabUserSettings.
            SettingsParts.Card {
                visible: root.page === "chats" && !root.personal
                icon: "window-layout-20"; title: qsTr("Viewing chats, teams, and channels")
                bodyGap: 28
                subtitle: qsTr("See all conversations in a combined view, or keep chats separate from teams and channels.")
                Row {
                    spacing: 12.7
                    readonly property bool separate: window.splitView
                    SettingsParts.ImageRadio { imageHeight: 80; label: qsTr("Combined"); image: "../assets/settings/simple-collab-picker-combined-" + root.th.pick("light", "dark", "contrast") + ".svg"; checked: !parent.separate
                        onPicked: Backends.settings.changeSetting("prop", "simpleCollabUserSettings", JSON.stringify({ hasUserEnabledAdaptiveRailForDesktop: true, hasUserEnabledUnifiedAppForDesktop: true })) }
                    SettingsParts.ImageRadio { imageHeight: 80; label: qsTr("Separate"); image: "../assets/settings/simple-collab-picker-separate-" + root.th.pick("light", "dark", "contrast") + ".svg"; checked: parent.separate
                        onPicked: Backends.settings.changeSetting("prop", "simpleCollabUserSettings", JSON.stringify({ hasUserEnabledAdaptiveRailForDesktop: true, hasUserEnabledUnifiedAppForDesktop: false })) }
                }
            }
            SettingsParts.Card {
                visible: root.page === "chats"
                icon: "apps-list-20"; title: root.personal ? qsTr("Chats list") : qsTr("Chats and channels list")
                SettingsParts.SwitchRow {
                    label: root.personal ? qsTr("Show message previews for chats") : qsTr("Show message previews for chats and team names for channels")
                    // Separate view has its own (on unless turned off).
                    on: window.splitView ? root.prop("simpleCollabUserSettings", ["hasUserEnabledMessagePreviewsForSplitApp"], true) !== false : root.prop("simpleCollabUserSettings", ["hasUserEnabledMessagePreviews"], false) === true
                    onToggled: v => root.setProp("simpleCollabUserSettings", window.splitView ? "hasUserEnabledMessagePreviewsForSplitApp" : "hasUserEnabledMessagePreviews", v)
                }
                SettingsParts.SwitchRow {
                    label: qsTr("Show time stamps")
                    // Always on in the Separate view (Teams greys it).
                    usable: !window.splitView
                    on: window.splitView || root.prop("simpleCollabUserSettings", ["hasUserEnabledShowTimeStamps"], false) === true
                    onToggled: v => root.setProp("simpleCollabUserSettings", "hasUserEnabledShowTimeStamps", v)
                }
                // Teams' "Show private chats in meetings" (the synced
                // simpleCollabUserSettings.hasUserEnabledNewPrivateChatInMeetingChat,
                // on unless turned off): a meeting's chat keeps its private
                // chat tabs beside Everyone.
                SettingsParts.SwitchRow {
                    visible: !root.personal
                    label: qsTr("Show private chats in meetings")
                    on: root.prop("simpleCollabUserSettings", ["hasUserEnabledNewPrivateChatInMeetingChat"], true) !== false
                    onToggled: v => root.setProp("simpleCollabUserSettings", "hasUserEnabledNewPrivateChatInMeetingChat", v)
                }
                SettingsParts.SwitchRow {
                    label: qsTr("Filters")
                    on: root.prop("simpleCollabUserSettings", ["hasUserDisabledShowingFilterAtTop"], false) !== true
                    onToggled: v => root.setProp("simpleCollabUserSettings", "hasUserDisabledShowingFilterAtTop", !v)
                }
                // Teams offers Copilot's switch to licensed users with the
                // Copilot app installed (ECS enableMetaOSCopilotToggleInSettings).
                SettingsParts.SwitchRow {
                    visible: !!window.copilotState.settingsToggle && window.copilotInstalled && !root.personal
                    label: qsTr("Copilot")
                    on: root.prop("userPersonalSettings", ["messagingSettings", "shouldShowMetaOSCopilotApp"], true) !== false
                    onToggled: v => root.setProp("userPersonalSettings", "messagingSettings.shouldShowMetaOSCopilotApp", v)
                }
            }
            SettingsParts.Card {
                id: autoFollowCard
                visible: root.page === "chats" && !root.personal
                icon: "chat-bubbles-question-20"; title: qsTr("Automatically follow threads in channels")
                subtitle: qsTr("To choose how you get notified, go to <0>Replies to followed threads and posts</0>").replace("<0>", "<a href=\"followed\">").replace("</0>", "</a>")
                // Teams' link: Notifications, at Replies to followed threads
                // and posts (launchSection with that setting id).
                onLinkActivated: root.launchSection("notifications", { settingId: "replies-to-threads-and-posts-settings" })
                Repeater {
                    model: [{ key: "Authored", label: qsTr("Threads started from my messages or posts") }, { key: "Participated", label: qsTr("Threads I reply to") }, { key: "AtMentioned", label: qsTr("Threads where I'm @mentioned") }]
                    SettingsParts.CheckRow {
                        required property var modelData
                        label: modelData.label
                        checked: root.prop("userPersonalSettings", ["teamsAndChannelsSettings", "autoFollow" + modelData.key + "Threads"], true) !== false
                        onToggled: on => {
                            const p = {}
                            p["autoFollow" + modelData.key + "Threads"] = on
                            p["autoFollow" + modelData.key + "Posts"] = on
                            Backends.settings.changeSetting("prop", "userPersonalSettings", JSON.stringify({ teamsAndChannelsSettings: p }))
                        }
                    }
                }
            }
            // Teams' Compose card (measured on winpc 2026-11-20, Teams 26304:
            // Enter to send moved out of its own card): the question (14/20)
            // with its note (12/16) under the header, the radios 10 under.
            SettingsParts.Card {
                id: enterCard
                visible: root.page === "chats" && !root.personal
                icon: "keyboard-20"; title: qsTr("Compose")
                // Roamed as Teams' composeUserSettings.enterKeyBehavior
                // ("Default" / "CreateNewLine"), kept here too for the
                // compose box (TASK-0617).
                property string enterKey: { const v = root.prop("composeUserSettings", ["enterKeyBehavior"], ""); return v === "CreateNewLine" ? "newline" : v === "Default" ? "send" : root.local("enterKey", "send") }
                function pick(k) {
                    Backends.settings.setSetting("enterKey", k)
                    root.setProp("composeUserSettings", "enterKeyBehavior", k === "newline" ? "CreateNewLine" : "Default")
                    root.settingsChanged()
                }
                SettingsParts.SubHeading { text: qsTr("When writing a message, press Enter to") }
                Text { width: parent.width; text: qsTr("This setting doesn't apply when message formatting is active."); wrapMode: Text.Wrap; font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.textSecondary }
                SettingsParts.Gap { size: 10 }
                SettingsParts.RadioRow { label: qsTr("Send the message"); checked: enterCard.enterKey === "send"; onPicked: enterCard.pick("send") }
                SettingsParts.RadioRow { label: qsTr("Start a new line (to send, select Send or use %1).").arg("Ctrl+Enter"); checked: enterCard.enterKey === "newline"; onPicked: enterCard.pick("newline") }
            }
            SettingsParts.Card {
                visible: root.page === "chats"
                icon: "chat-20"; title: qsTr("Chat")
                SettingsParts.SubHeading { text: qsTr("Message density") }
                SettingsParts.Gap { size: 12 }
                Row {
                    spacing: 12.7
                    readonly property string mode: root.prop("messageDensity", [], "COMFY")
                    SettingsParts.ImageRadio { label: qsTr("Comfy"); image: "../assets/settings/chat-density-comfy-" + root.th.pick("default", "dark", "contrast") + ".svg"; checked: parent.mode !== "COMPACT"; onPicked: root.setProp("messageDensity", "", "COMFY") }
                    SettingsParts.ImageRadio { label: qsTr("Compact"); image: "../assets/settings/chat-density-compact-" + root.th.pick("default", "dark", "contrast") + ".svg"; checked: parent.mode === "COMPACT"; onPicked: root.setProp("messageDensity", "", "COMPACT") }
                }
                // (Teams free's Chat card has Message density only.)
                SettingsParts.SubHeading { visible: !root.personal; text: qsTr("When I open a chat, take me to"); gapAbove: 15 }
                SettingsParts.Gap { visible: !root.personal; size: 12 }
                Row {
                    visible: !root.personal
                    spacing: 12.7
                    readonly property bool lastRead: root.prop("userPersonalSettings", ["messagingSettings", "navigateToLastReadMessage"], true) !== false
                    SettingsParts.ImageRadio { label: qsTr("Last read message"); image: "../assets/settings/chat-landing-unread-" + root.th.pick("light", "dark", "contrast") + ".svg"; checked: parent.lastRead; onPicked: root.setProp("userPersonalSettings", "messagingSettings.navigateToLastReadMessage", true) }
                    SettingsParts.ImageRadio { label: qsTr("Newest message"); image: "../assets/settings/chat-landing-latest-" + root.th.pick("light", "dark", "contrast") + ".svg"; checked: !parent.lastRead; onPicked: root.setProp("userPersonalSettings", "messagingSettings.navigateToLastReadMessage", false) }
                }
            }
            SettingsParts.Card {
                visible: root.page === "chats"
                icon: "eye-20"; title: qsTr("Read receipts")
                subtitle: qsTr("Let people know when you’ve seen their messages and know when they’ve seen yours. Close and reopen any chat windows for the setting to take effect in those chats.")
                trailing: Component { SettingsParts.Toggle { on: Backends.settings.readReceipts; accessibleName: qsTr("Read receipts"); onToggled: v => Backends.settings.changeReadReceipts(v) } }
            }
            SettingsParts.Card {
                visible: root.page === "chats" && !root.personal
                icon: "arrow-sort-20"; title: qsTr("In post channels, show recent activity")
                bodyGap: 26
                SettingsParts.RadioRow { label: qsTr("At the top"); checked: Backends.chat.channelPostsAtTop; onPicked: Backends.chat.channelAction("posts-at-top", "", "", "") }
                SettingsParts.RadioRow { label: qsTr("At the bottom"); checked: !Backends.chat.channelPostsAtTop; onPicked: Backends.chat.channelAction("posts-at-bottom", "", "", "") }
            }
            SettingsParts.Card {
                visible: root.page === "chats" && !root.personal
                icon: "chat-sparkle-20"; title: qsTr("Suggested replies"); subtitle: qsTr("Show suggested replies in chat")
                trailing: Component { SettingsParts.Toggle { on: root.prop("suggestedRepliesSettings", ["suggestionsEnabled"], true) !== false; accessibleName: qsTr("Suggested replies"); onToggled: v => root.setProp("suggestedRepliesSettings", "suggestionsEnabled", v) } }
            }

            // ---- Notifications and activity ----
            // Teams' page (measured and captured on winpc 2026-11-10):
            // synced settings in userPersonalSettings' toastSettings,
            // soundsSettings, emailSettings and activityGenerationSettings;
            // the dismiss time and taskbar flash stay on this device.
            Item {
                id: notif
                visible: false
                /// OST draws Teams' banners here (else the desktop's own
                /// notifications show, and place themselves).
                // (The backend through one lookup, for its banner queries.)
                readonly property bool ownBanners: Backends.core.bannerSupport() > 0
                /// The desktop names no primary output (Hyprland, sway):
                /// Screen pins the banner to one (TASK-0833).
                readonly property bool noPrimary: !Backends.core.bannerHasPrimary()
                function ts(k, d) { return root.prop("userPersonalSettings", ["toastSettings", k], d) }
                function setTs(k, v) { root.setProp("userPersonalSettings", "toastSettings." + k, v) }
                function setMany(o) { Backends.settings.changeSetting("prop", "userPersonalSettings", JSON.stringify(o)) }
                // A notification kind's dropdown: 0 Activity and banner, 1 Activity only, 2 Off.
                function level(keys, dflt) {
                    const t = ts(keys[0], undefined), a = root.prop("userPersonalSettings", ["activityGenerationSettings", keys[0]], undefined)
                    if (t === undefined && a === undefined) return dflt
                    return t === true ? 0 : a === false ? 2 : 1
                }
                function setLevel(keys, i) {
                    const toast = {}, act = {}, mail = {}
                    for (const k of keys) { toast[k] = i === 0; act[k] = i !== 2; mail[k] = i === 0 }
                    setMany({ toastSettings: toast, activityGenerationSettings: act, emailSettings: mail })
                }
                readonly property var levels: [{ label: qsTr("Show in Activity and banner") }, { label: qsTr("Show in Activity") }, { label: qsTr("Off") }]
            }
            SectionTitle { visible: root.page === "notifications" && !root.subPage; text: qsTr("General"); first: true }
            SettingsParts.Card {
                id: muteAllCard
                visible: root.page === "notifications" && !root.subPage
                icon: "alert-off-20"; title: qsTr("Mute all notifications (except for calls and meetings)")
                readonly property bool muted: notif.ts("muteGenericNotifications", "Off") === "On"
                trailing: Component { SettingsParts.Toggle { on: notif.ts("muteGenericNotifications", "Off") === "On"; accessibleName: qsTr("Mute all notifications (except for calls and meetings)"); onToggled: v => notif.setTs("muteGenericNotifications", v ? "On" : "Off") } }
                SettingsParts.CheckRow {
                    visible: !root.personal
                    label: qsTr("Always allow urgent and priority contact notifications")
                    usable: muteAllCard.muted
                    checked: root.local("allowUrgentWhenMuted", "false") === "true"
                    onToggled: v => { Backends.settings.setSetting("allowUrgentWhenMuted", v ? "true" : "false"); checked = v }
                }
            }
            // Teams' "When Windows Do not disturb is on, don't show Teams
            // notifications" (off by default; measured on testpc2
            // 2026-12-09): the desktop's Do not disturb holds OST's banners
            // but urgent ones and priority contacts'; the link opens the
            // desktop's notification settings (KDE or GNOME).
            SettingsParts.Card {
                visible: root.page === "notifications" && !root.subPage && !root.personal
                icon: "alert-snooze-20"; title: qsTr("When Do not disturb is on, don't show OST notifications")
                trailing: Component { SettingsParts.Toggle { on: root.local("osDndBlock", "false") === "true"; accessibleName: qsTr("When Do not disturb is on, don't show OST notifications"); onToggled: v => { Backends.settings.setSetting("osDndBlock", v ? "true" : "false"); on = v } } }
                SettingsParts.Link {
                    visible: Backends.settings.hasOsSettings("notifications")
                    text: qsTr("Open Do not disturb settings"); font.pixelSize: 14
                    height: 20; verticalAlignment: Text.AlignVCenter
                    onClicked: Backends.settings.openOsSettings("notifications")
                    Accessible.role: Accessible.Link
                    Accessible.name: text
                }
            }
            SettingsParts.Card {
                id: soundCard
                visible: root.page === "notifications" && !root.subPage
                icon: "speaker-2-20"; title: qsTr("Sound")
                // Teams' last row keeps its 36 px label box.
                bottomPad: 23.6
                // Teams' rows (measured on winpc 2026-11-15, the columns on
                // testpc2 2026-12-19 at 594 and 1070 wide cards): labels wrap
                // in a column half the row less the checkbox and Preview
                // (332.3 in a 790 card), 44 apart (64 for two lines); the
                // notification and urgent sounds' dropdowns (up to 248.7 x
                // 30, as wide as that column when it's narrower) and Preview
                // sound beside them, 45 in from the card's edge
                // (settings_rows.mjs soundColumns, TASK-0670).
                readonly property var soundCols: SettingsRows.soundColumns(width, 248.7)
                // (A CheckRow's label is 28 into the body, 57 in: it wraps
                // where Teams' label column ends.)
                readonly property real soundLabelWidth: soundCols.labelEnd - 57 - 28
                Item {
                    width: parent.width; height: soundRow.height
                    SettingsParts.CheckRow { id: soundRow; rowHeight: 44; labelWidth: soundCard.soundLabelWidth; label: qsTr("Play sounds with notifications"); checked: root.prop("userPersonalSettings", ["soundsSettings", "alertSound"], "All") !== "Off"; onToggled: v => root.setProp("userPersonalSettings", "soundsSettings.alertSound", v ? "All" : "Off") }
                    SoundPicker { y: 2.6; cols: soundCard.soundCols; setting: "alertSoundType"; dflt: "Default"; keys: ["Default", "Vibe", "Nudge", "Tap", "Flick", "Pluck", "Summon", "Ping"]; accessibleName: soundRow.label }
                }
                Item {
                    visible: !root.personal
                    width: parent.width; height: urgentRow.height
                    SettingsParts.CheckRow { id: urgentRow; rowHeight: 44; labelWidth: soundCard.soundLabelWidth; label: qsTr("Play sounds with urgent and priority contact notifications"); checked: notif.ts("PlayNotificationSoundsForUrgentAndPriority", "On") !== "Off"; onToggled: v => notif.setTs("PlayNotificationSoundsForUrgentAndPriority", v ? "On" : "Off") }
                    SoundPicker { y: 2.6; cols: soundCard.soundCols; setting: "alertUrgentSoundType"; dflt: "DefaultUrgent"; keys: ["DefaultUrgent", "Prioritize", "Escalate", "Alarm"]; accessibleName: urgentRow.label }
                }
                SettingsParts.CheckRow { rowHeight: 44; labelWidth: soundCard.soundLabelWidth; label: qsTr("Play sounds with incoming calls, requests to join, and meeting start notifications"); checked: root.prop("userPersonalSettings", ["soundsSettings", "incomingCallsAndMeetingStartSound"], "On") !== "Off"; onToggled: v => root.setProp("userPersonalSettings", "soundsSettings.incomingCallsAndMeetingStartSound", v ? "On" : "Off") }
                SettingsParts.CheckRow { rowHeight: 44; labelWidth: soundCard.soundLabelWidth; label: qsTr("Play sounds when I'm busy or in a meeting"); checked: notif.ts("PlayNotificationSoundsWhenBusyOrInMeetings", "On") !== "Off"; onToggled: v => notif.setTs("PlayNotificationSoundsWhenBusyOrInMeetings", v ? "On" : "Off") }
            }
            SettingsParts.Card {
                visible: root.page === "notifications" && !root.subPage
                icon: "eye-20"; title: qsTr("Display")
                trailing: Component { SettingsParts.Button { label: qsTr("Test notification"); onClicked: Backends.settings.testNotification() } }
                SettingsParts.CheckRow { rowHeight: 44; label: qsTr("Show message and content previews in notifications"); checked: notif.ts("ShowPreviewInToasts", "On") !== "Off"; onToggled: v => notif.setTs("ShowPreviewInToasts", v ? "On" : "Off") }
                SettingsParts.CheckRow { rowHeight: 44; label: qsTr("Show notifications during calls and meetings"); checked: notif.ts("MuteNotificationsDuringMeetings", "Off") !== "On"; onToggled: v => notif.setTs("MuteNotificationsDuringMeetings", v ? "Off" : "On") }
                SettingsParts.CheckRow { rowHeight: 44; label: qsTr("Flash taskbar when notifications are received"); checked: root.local("flashTaskbar", "true") !== "false"; onToggled: v => { Backends.settings.setSetting("flashTaskbar", v ? "true" : "false"); checked = v } }
                // Dismiss notifications after: Teams puts its 293.3 dropdown
                // at the row's end (67 in from the card's edge) in a page
                // area 834 wide or more, and 10.6 under the label in a
                // narrower one (TASK-0670).
                Item {
                    id: dismissRow
                    readonly property bool stacked: !SettingsRows.timeBeside(content.width)
                    width: parent.width; height: 4 + (stacked ? 20 + 10.6 + 30 : 30)
                    SettingsParts.SubHeading {
                        gapAbove: 4 + (dismissRow.stacked ? 0 : 5)
                        width: dismissRow.stacked ? parent.width : parent.width - 38 - 293.3 - 24
                        textFormat: Text.PlainText
                        text: qsTr("Dismiss notifications after this amount of time")
                    }
                    OutlineDropdown {
                        x: dismissRow.stacked ? 0 : parent.width - 38 - width; y: dismissRow.stacked ? 4 + 20 + 10.6 : 4
                        width: 293.3; height: 30
                        readonly property var secs: [5, 7, 15, 30, 60, 300]
                        // Teams' one plural message per unit (its "=5" form is "5 seconds (Default)").
                        options: [{ label: qsTr("%n seconds", "settings:k1z6j877l_mf", 5) }, { label: qsTr("%n seconds", "settings:k1z6j877l_mf", 7) }, { label: qsTr("%n seconds", "settings:k1z6j877l_mf", 15) }, { label: qsTr("%n seconds", "settings:k1z6j877l_mf", 30) }, { label: qsTr("%n minutes", "settings:kdf2mzr5x_mf", 1) },{ label: qsTr("%n minutes", "settings:kdf2mzr5x_mf", 5) }]
                        current: Math.max(0, secs.indexOf(parseInt(root.local("toastSeconds", "5"))))
                        accessibleName: qsTr("Dismiss notifications after this amount of time")
                        onPicked: i => Backends.settings.setSetting("toastSeconds", String(secs[i]))
                    }
                }
                // Where OST's banners go and how big they are (Teams' own
                // pictures; only where OST draws its banners itself, see
                // NotificationBanners.qml).
                SettingsParts.SubHeading { visible: notif.ownBanners; text: qsTr("Position on the screen"); gapAbove: 12.7 }
                SettingsParts.Gap { visible: notif.ownBanners; size: 12 }
                Grid {
                    id: cornerTiles
                    visible: notif.ownBanners
                    columns: 3; columnSpacing: 12; rowSpacing: 12
                    property string corner: root.local("notificationCorner", "BR")
                    Repeater {
                        model: [{ key: "BR", label: qsTr("Bottom right") }, { key: "TR", label: qsTr("Top right") }, { key: "BL", label: qsTr("Bottom left") }, { key: "TL", label: qsTr("Top left") }]
                        delegate: SettingsParts.ImageRadio {
                            required property var modelData
                            imageHeight: 80
                            label: modelData.label
                            checked: cornerTiles.corner === modelData.key
                            image: "../assets/settings/notification-position-" + modelData.key.toLowerCase() + "-" + root.th.pick("default", "dark", "contrast") + "-" + (checked ? "active" : "inactive") + ".svg"
                            onPicked: { Backends.settings.setSetting("notificationCorner", modelData.key); cornerTiles.corner = modelData.key }
                        }
                    }
                }
                // Which screen: Teams' toasts use Windows' primary monitor, and
                // OST the desktop's primary output (X11, KDE Plasma). Where the
                // desktop names none (Hyprland, sway) the compositor places
                // the banner as it places the desktop's own notifications,
                // unless it's pinned to an output here (issue #401;
                // desktop.json `bannerOutput`).
                SettingsParts.SubHeading { id: screenHeading; visible: notif.ownBanners && notif.noPrimary && (Application.screens.length > 1 || root.local("bannerOutput", "") !== ""); text: qsTr("Screen"); gapAbove: 12 }
                SettingsParts.Gap { visible: screenHeading.visible; size: 10.6 }
                OutlineDropdown {
                    visible: screenHeading.visible
                    width: 293.3; height: 30
                    property string pinned: root.local("bannerOutput", "")
                    // "" first (the compositor's choice), then each output by
                    // name; a pinned one that isn't connected stays listed.
                    readonly property var names: {
                        var n = [""].concat(Array.from(Application.screens, sc => sc.name))
                        return pinned !== "" && n.indexOf(pinned) < 0 ? n.concat([pinned]) : n
                    }
                    options: names.map(n => {
                        if (n === "") return { label: qsTr("Automatic (where your desktop shows notifications)") }
                        var sc = Array.from(Application.screens).find(x => x.name === n)
                        return { label: sc ? qsTr("%1 (%2 × %3)").arg(n).arg(sc.width).arg(sc.height) : qsTr("%1 (not connected)").arg(n) }
                    })
                    current: Math.max(0, names.indexOf(pinned))
                    accessibleName: qsTr("Screen")
                    onPicked: i => { Backends.settings.setSetting("bannerOutput", names[i]); pinned = names[i] }
                }
                SettingsParts.SubHeading { visible: notif.ownBanners; text: qsTr("Size"); gapAbove: 12 }
                SettingsParts.Gap { visible: notif.ownBanners; size: 12 }
                Row {
                    id: sizeTiles
                    visible: notif.ownBanners
                    spacing: 12
                    property string size: root.local("notificationSize", "COMFY")
                    Repeater {
                        model: [{ key: "COMFY", label: qsTr("Comfy") }, { key: "COMPACT", label: qsTr("Compact") }]
                        delegate: SettingsParts.ImageRadio {
                            required property var modelData
                            imageHeight: 80
                            label: modelData.label
                            checked: sizeTiles.size === modelData.key
                            image: "../assets/settings/notification-style-" + modelData.key.toLowerCase() + "-" + root.th.pick("default", "dark", "contrast") + "-" + (checked ? "active" : "inactive") + ".svg"
                            onPicked: { Backends.settings.setSetting("notificationSize", modelData.key); sizeTiles.size = modelData.key }
                        }
                    }
                }
                SettingsParts.Gap { size: notif.ownBanners ? 1.1 : 20 }
            }
            SettingsParts.Card {
                visible: root.page === "notifications" && !root.subPage
                icon: "mail-20"; title: qsTr("Missed activity emails")
                pad: 16.3; bottomPad: 16.4; minHeader: 0; iconX: 16.7; titleX: 61.7
                stackTrailing: root.notifStacked
                trailing: Component {
                    OutlineDropdown {
                        width: 249.3; height: 30
                        readonly property var keys: ["Immediately", "Every10Mins", "Hourly", "EveryEightHours", "Daily", "Never"]
                        options: [{ label: qsTr("As soon as possible") }, { label: qsTr("Once every 10 mins") }, { label: qsTr("Once every hour") }, { label: qsTr("Once every 8 hours") }, { label: qsTr("Daily") }, { label: qsTr("Off") }]
                        current: Math.max(0, keys.indexOf(root.prop("userPersonalSettings", ["emailSettings", "EmailNotificationDelay"], "Hourly")))
                        accessibleName: qsTr("Missed activity emails")
                        onPicked: i => root.setProp("userPersonalSettings", "emailSettings.EmailNotificationDelay", keys[i])
                    }
                }
            }
            SectionTitle { visible: root.page === "notifications" && !root.subPage; text: root.personal ? qsTr("Chat") : qsTr("Chats and channels") }
            SettingsParts.Card {
                visible: root.page === "notifications" && !root.subPage
                icon: "chat-20"; title: qsTr("Chat message notifications")
                pad: 16.3; bottomPad: 16.4; minHeader: 0; iconX: 16.7; titleX: 61.7
                stackTrailing: root.notifStacked
                trailing: Component {
                    OutlineDropdown {
                        width: 249.3; height: 30
                        options: [{ label: qsTr("Off") }, { label: qsTr("Show in banner") }]
                        current: notif.ts("Chat", true) === false ? 0 : 1
                        accessibleName: qsTr("Chat message notifications")
                        onPicked: i => notif.setMany({ toastSettings: { Chat: i === 1 }, activityGenerationSettings: { Chat: i === 1 } })
                    }
                }
            }
            // Teams free's @Mentions: one choice (Teams desktop 26304 with
            // OST Personal 2: Show in Activity and banner).
            SettingsParts.Card {
                visible: root.page === "notifications" && !root.subPage && root.personal
                icon: "mention-20"; title: qsTr("@Mentions")
                pad: 16.3; bottomPad: 16.4; minHeader: 0; iconX: 16.7; titleX: 61.7
                stackTrailing: root.notifStacked
                trailing: Component {
                    OutlineDropdown {
                        width: 249.3; height: 30
                        options: notif.levels.slice(0, 2)
                        current: notif.level(["Mention_Person", "MentionInChat_Person_v2"], 0)
                        accessibleName: qsTr("@Mentions")
                        onPicked: i => notif.setLevel(["Mention_Person", "MentionInChat_Person_v2"], i)
                    }
                }
            }
            SettingsParts.Card {
                visible: root.page === "notifications" && !root.subPage && !root.personal
                icon: "mention-20"; title: qsTr("@Mentions")
                id: mentionsCard
                pad: 14.7; bodyGap: 33.3; bottomPad: 34.9
                // Teams' @Mentions switch (Global_Mention): on while any row
                // is above its off value (Off; Personal: Show in Activity) or
                // Global_Mention is on. Turning it on sets Personal to
                // Activity and banner and the rest to Activity; off, the
                // reverse floor. The rows are disabled while it's off.
                readonly property var rows: [
                    { label: qsTr("Channel and team @mentions"), keys: ["Mention_Team", "Visible_ChannelMention_v2"], dflt: 0, off: true },
                    { label: qsTr("Tag @mentions"), keys: ["Mention_Tag"], dflt: 0, off: true },
                    { label: qsTr("Everyone in chat @mentions"), keys: ["MentionInChat_Everyone"], dflt: 0, off: true },
                    { label: qsTr("Personal @mentions"), keys: ["Mention_Person", "MentionInChat_Person_v2"], dflt: 0, off: false }
                ]
                readonly property bool on: rows.some(r => notif.level(r.keys, r.dflt) !== (r.off ? 2 : 1)) || notif.level(["Global_Mention"], 0) !== 2
                function setAll(v) {
                    notif.setLevel(["Global_Mention"], v ? 0 : 2)
                    for (const r of rows) notif.setLevel(r.keys, r.off ? (v ? 1 : 2) : (v ? 0 : 1))
                }
                trailing: Component { SettingsParts.Toggle { on: mentionsCard.on; accessibleName: mentionsCard.title + " " + (mentionsCard.on ? qsTr("On", "settings:k9vpf66yr") : qsTr("Off", "settings:k3jiar193")); onToggled: v => mentionsCard.setAll(v) } }
                Repeater {
                    model: mentionsCard.rows
                    Item {
                        id: mentionRow
                        required property var modelData
                        // Teams: rows 68.7 apart, the label 5 under the
                        // dropdown's top and 6.6 in; stacked, the label on
                        // the dropdown's line and the dropdown 6 under it,
                        // from 6.6 to 10 in from the card's edge.
                        readonly property real trailingGap: 38.7
                        readonly property bool stacked: root.notifStacked
                        // (The body is the card less 86.)
                        readonly property real stackedWidth: SettingsRows.bodyRowDropWidth(parent.width + 86, 57, 6.6)
                        // (Stacked, the dropdown goes 6 under the label however
                        // many lines it takes.)
                        readonly property real labelBlock: mentionLabel.height + SettingsRows.DROP_GAP
                        width: parent.width; height: 68.7 + (stacked ? labelBlock : 0)
                        Text { id: mentionLabel; x: 6.6; y: mentionRow.stacked ? 0 : 5; width: mentionRow.stacked ? mentionRow.stackedWidth : parent.width - 6.6 - 249.3 - 28 - 24; wrapMode: Text.Wrap; textFormat: Text.PlainText; text: mentionRow.modelData.label; font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: mentionsCard.on ? root.th.text : root.th.disabled }
                        OutlineDropdown {
                            x: mentionRow.stacked ? 6.6 : parent.width - 28 - width; y: mentionRow.stacked ? mentionRow.labelBlock : 0
                            width: mentionRow.stacked ? mentionRow.stackedWidth : 249.3; height: 30
                            enabled: mentionsCard.on
                            options: mentionRow.modelData.off ? notif.levels : notif.levels.slice(0, 2)
                            current: notif.level(mentionRow.modelData.keys, mentionRow.modelData.dflt)
                            accessibleName: mentionRow.modelData.label
                            onPicked: i => notif.setLevel(mentionRow.modelData.keys, i)
                        }
                    }
                }
            }
            Repeater {
                id: notifTypeCards
                model: [
                    { icon: "arrow-reply-20", title: qsTr("Replies to followed threads and posts"), keys: ["Reply", "ReplyToReply"] },
                    { icon: "heart-20", title: qsTr("Likes and reactions"), keys: ["Like", "LikeInChat_v2"] },
                    // Teams' Reminders (its "Remind me" reminders: Reminder,
                    // Show in Activity and banner unless changed).
                    { icon: "clock-alarm-20", title: qsTr("Reminders"), keys: ["Reminder"] }
                ]
                SettingsParts.Card {
                    id: notifTypeCard
                    required property var modelData
                    // (Teams free: Likes and reactions only.)
                    visible: root.page === "notifications" && !root.subPage && (!root.personal || notifTypeCard.modelData.keys[0] === "Like")
                    icon: notifTypeCard.modelData.icon; title: notifTypeCard.modelData.title
                    pad: 16.3; bottomPad: 16.4; minHeader: 0; iconX: 16.7; titleX: 61.7
                    stackTrailing: root.notifStacked
                    trailing: Component {
                        OutlineDropdown {
                            width: 249.3; height: 30
                            options: notif.levels
                            current: notif.level(notifTypeCard.modelData.keys, 0)
                            accessibleName: notifTypeCard.modelData.title
                            onPicked: i => notif.setLevel(notifTypeCard.modelData.keys, i)
                        }
                    }
                }
            }
            // Teams' Channel Notifications card (Teams 26304, measured on
            // winpc 2026-11-20; it replaced "Posts in all shown channels"):
            // Manage opens Notifications and activity › Manage, every
            // channel's notification choice.
            SettingsParts.Card {
                visible: root.page === "notifications" && !root.subPage && !root.personal
                icon: "people-team-20"; title: qsTr("Channel Notifications")
                subtitle: qsTr("Choose where to see notifications for each channel, or turn them off. By default, all new channel notifications are set to '@Mentions & replies' unless changed individually.")
                trailing: Component { SettingsParts.Button { label: qsTr("Manage"); onClicked: root.subPage = "channelNotifs" } }
            }
            SectionTitle { visible: root.page === "notifications" && !root.subPage; text: qsTr("Meetings") }
            SettingsParts.Card {
                visible: root.page === "notifications" && !root.subPage
                icon: "calendar-20"; title: qsTr("Meetings")
                pad: 22.7; minHeader: 20; bodyGap: 48; bottomPad: 18.7; iconX: 17.7; titleX: 55.7
                SettingsParts.SwitchRow { rowHeight: 61; label: qsTr("Meeting start notifications"); on: notif.ts("MeetingWentLiveNotification", true) !== false
                    onToggled: v => notif.setMany(v ? { toastSettings: { MeetingWentLiveNotification: true }, activityGenerationSettings: { MeetingWentLiveNotification: true }, emailSettings: { MeetingWentLiveNotification: true } } : { toastSettings: { MeetingWentLiveNotification: false } }) }
                SettingsParts.SwitchRow { rowHeight: 59.3; label: qsTr("Show meeting join bar"); on: notif.ts("liveMeetingStatusBanner", true) !== false; onToggled: v => notif.setTs("liveMeetingStatusBanner", v) }
                // Teams' meeting chat notifications, as Teams 26334's Settings
                // shows them for your RSVP flags (TASK-0931).
                MeetingChatCard {
                    id: mcCardItem
                    width: parent.width
                    th: root.th
                    settings: Backends.settings
                    stacked: root.notifStacked
                    pageShown: root.page === "notifications" && !root.subPage
                    onSave: cs => root.setProp("userPersonalSettings", "", { chatSettings: cs })
                }
                SettingsParts.SwitchRow { label: qsTr("Meet now start notifications"); on: notif.ts("HuddleStartedNotification", false) === true; onToggled: v => notif.setTs("HuddleStartedNotification", v) }
            }

            // Teams' Presence: Manage notifications opens Manage status
            // notifications (Notify when available, contacts v3 "Tagged").
            SectionTitle { visible: root.page === "notifications" && !root.subPage && !root.personal; text: qsTr("Presence") }
            SettingsParts.Card {
                visible: root.page === "notifications" && !root.subPage && !root.personal
                icon: "person-available-20"; title: qsTr("Presence")
                subtitle: qsTr("Keep track of someone's status and get notified when they appear available or offline.")
                pad: 15.7; bottomPad: 15.6; minHeader: 0; iconX: 16.7; titleX: 58.7; textWidth: 494.2; subtitleSize: 14
                trailing: Component { SettingsParts.Button { label: qsTr("Manage notifications"); onClicked: root.subPage = "status" } }
            }
            // Notifications and activity › Manage (Teams' channel
            // notification manager, measured on winpc 2026-11-20): the
            // Channel Notifications card (padding 15.7, the icon at 24.7),
            // then one card listing "Team" (14/600 #424242, 28 tall) and
            // every team (a 44 tall expander: chevron, its 20 px picture,
            // the name 14/600) with its channels (47.3 apart: the name, the
            // choice in a 294 x 31.3 dropdown at 367.3 and Customize).
            // A choice is saved as the channel menu's Manage notifications
            // does; Customize opens the channel's notification dialog.
            SettingsParts.Card {
                visible: root.page === "notifications" && root.subPage === "channelNotifs" && !root.personal
                icon: "people-team-20"; title: qsTr("Channel Notifications")
                subtitle: qsTr("Choose where to see notifications for each channel, or turn them off. By default, all new channel notifications are set to '@Mentions & replies' unless changed individually.")
                pad: 15.7; bottomPad: 16.3; minHeader: 0; iconX: 24.7; titleX: 59.7
            }
            Rectangle {
                id: chanNotifs
                visible: root.page === "notifications" && root.subPage === "channelNotifs"
                width: parent.width; height: visible ? chanCol.height + 24 + 20.7 : 0
                radius: 8; color: "transparent"
                border.color: root.th.pick("#D1D1D1", "#3D3D3D", "#FFFFFF"); border.width: 0.67
                readonly property var teams: visible && Backends.chat.teamsJson ? JSON.parse(Backends.chat.teamsJson) : []
                property var collapsed: ({})
                readonly property var modes: [
                    { mode: "all", label: qsTr("All new messages"), hint: qsTr("New messages, all @mentions, and replies to followed threads") },
                    { mode: "mentions", label: qsTr("@mentions and replies"), hint: qsTr("All @mentions and replies to followed threads") },
                    { mode: "mute", label: qsTr("Mute"), hint: qsTr("You'll still be notified for personal mentions and replies to followed threads") }]
                ChannelNotifyDialog { id: chanNotifyDialog; parent: Overlay.overlay }
                Column {
                    id: chanCol
                    x: 16.7; y: 24; width: parent.width - 16.7 - 20.7
                    Text { width: parent.width; height: 28; verticalAlignment: Text.AlignVCenter; text: qsTr("Team"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.textStrong; Accessible.role: Accessible.Heading; Accessible.name: text }
                    Repeater {
                        model: chanNotifs.teams
                        Column {
                            id: tnTeam
                            required property var modelData
                            required property int index
                            readonly property bool open: !chanNotifs.collapsed[modelData.id]
                            width: chanCol.width
                            topPadding: index > 0 ? 12 : 0
                            Item {
                                width: parent.width; height: 44
                                FluentIcon { y: 12; size: 20; name: tnTeam.open ? "chevron-down-20" : "chevron-right-20"; color: root.th.text }
                                Avatar { x: 28; y: 12; size: 20; square: true; name: tnTeam.modelData.name; initialsText: tnTeam.modelData.name.split(/\s+/).filter(w => w).slice(0, 2).map(w => w[0]).join("").toUpperCase(); photoId: "team:" + tnTeam.modelData.id }
                                Text { x: 52; y: 12; width: parent.width - 52; height: 20; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight; textFormat: Text.PlainText; text: tnTeam.modelData.name; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text }
                                HoverHandler { cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: { const c = Object.assign({}, chanNotifs.collapsed); c[tnTeam.modelData.id] = tnTeam.open; chanNotifs.collapsed = c } }
                                Accessible.role: Accessible.Button
                                Accessible.name: tnTeam.modelData.name
                            }
                            Repeater {
                                model: tnTeam.open ? (tnTeam.modelData.channels || []) : []
                                Item {
                                    id: tnRow
                                    required property var modelData
                                    property string mode: modelData.notify || "mentions"
                                    width: tnTeam.width; height: 47.33
                                    // Customize at the row's end, the dropdown 12 before it
                                    // (294 wide, narrower down to 120 when the row is short),
                                    // the channel's name up to 24 before the dropdown.
                                    readonly property real dropWidth: Math.max(120, Math.min(294, width - 268))
                                    readonly property real dropX: width - 108 - dropWidth
                                    Text { y: 13.7; width: Math.max(0, Math.min(326.7, tnRow.dropX - 24)); height: 20; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight; textFormat: Text.PlainText; text: tnRow.modelData.name; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                                    OutlineDropdown {
                                        x: tnRow.dropX; y: 8; width: tnRow.dropWidth; height: 31.3
                                        options: chanNotifs.modes.map(m => ({ label: m.label, sublabel: m.hint }))
                                        current: Math.max(0, chanNotifs.modes.findIndex(m => m.mode === tnRow.mode))
                                        accessibleName: tnRow.modelData.name
                                        onPicked: i => { const m = chanNotifs.modes[i].mode; if (m !== tnRow.mode) { tnRow.mode = m; Backends.chat.channelAction("notify", tnTeam.modelData.id, tnRow.modelData.id, m) } }
                                    }
                                    SettingsParts.Button {
                                        x: tnRow.width - 96; y: 8; label: qsTr("Customize")
                                        onClicked: { chanNotifyDialog.teamId = tnTeam.modelData.id; chanNotifyDialog.teamName = tnTeam.modelData.name; chanNotifyDialog.start(tnRow.modelData) }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            SettingsParts.Card {
                id: statusNotif
                visible: root.page === "notifications" && root.subPage === "status"
                icon: "contact-card-20"; title: qsTr("Manage status notifications")
                subtitle: qsTr("Keep track of someone's status and get notified when they appear available or offline.")
                property var tagged: []
                readonly property var names: Backends.core.peopleNamesJson ? JSON.parse(Backends.core.peopleNamesJson) : ({})
                onVisibleChanged: if (visible) Backends.chat.channelAction("notify-tagged", "", "", "")
                // Teams' Add people box beside the title (371 x 41, filled, brand
                // underline while typing, measured), its matches under it.
                trailingY: 21; trailingRight: 12
                trailing: Component {
                    Rectangle {
                        width: 371; height: 41
                        color: root.th.inputFilled; border.color: root.th.transparentStroke; radius: 4
                        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: addPeople.activeFocus ? 2 : root.th.tableBorder; color: addPeople.activeFocus ? root.th.brand : root.th.textSecondary }
                        TextInput {
                            id: addPeople
                            x: 12; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter
                            font.family: root.th.font; font.pixelSize: 14; color: root.th.text; clip: true
                            onTextEdited: { peopleDelay.restart(); if (text.trim().length >= 2) matches.open(); else matches.close() }
                            Text { visible: !addPeople.text; text: qsTr("Add people"); font: addPeople.font; color: root.th.textSecondary }
                            Keys.onEscapePressed: { text = ""; matches.close() }
                            Accessible.name: qsTr("Add people")
                        }
                        Timer { id: peopleDelay; interval: 300; onTriggered: if (addPeople.text.trim().length >= 2) Backends.chat.searchPeople(addPeople.text.trim()) }
                        Popup {
                            id: matches
                            y: parent.height + 2; width: parent.width; padding: 4
                            closePolicy: Popup.CloseOnPressOutside | Popup.CloseOnEscape
                            background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
                            contentItem: Column {
                                Repeater {
                                    model: Backends.chat.peopleJson ? JSON.parse(Backends.chat.peopleJson).slice(0, 6) : []
                                    Rectangle {
                                        id: hcFill2
                                        required property var modelData
                                        width: matches.width - 8; height: 44; radius: 4
                                        color: pHover.hovered ? root.th.menuHover : "transparent"
                                        Avatar { x: 8; anchors.verticalCenter: parent.verticalCenter; size: 28; name: parent.modelData.name || ""; photoId: parent.modelData.id || "" }
                                        Text { x: 44; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 52; elide: Text.ElideRight; textFormat: Text.PlainText; text: parent.modelData.name || ""; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFill2, root.th.text) }
                                        HoverHandler { id: pHover; cursorShape: Qt.PointingHandCursor }
                                        TapHandler { onTapped: { Backends.chat.channelAction("notify-on", "", "", JSON.stringify({ mri: Mri.work(parent.modelData.id) })); addPeople.text = ""; matches.close() } }
                                        Accessible.role: Accessible.Button
                                        Accessible.name: modelData.name || ""
                                    }
                                }
                            }
                        }
                    }
                }
                Connections {
                    target: Backends.chat
                    function onChannelActionResultChanged() {
                        const r = JSON.parse(Backends.chat.channelActionResult || "{}")
                        if (r.op === "notify-tagged" && r.ok) {
                            statusNotif.tagged = r.data || []
                            const want = statusNotif.tagged.map(t => t.mri).filter(m => !statusNotif.names[m])
                            if (want.length) Backends.core.resolveNames(JSON.stringify(want))
                        } else if ((r.op === "notify-on" || r.op === "notify-off") && r.ok) Backends.chat.channelAction("notify-tagged", "", "", "")
                    }
                }
                SettingsParts.Gap { size: statusNotif.tagged.length ? 12 : 0 }
                Repeater {
                    model: statusNotif.tagged
                    Item {
                        id: tagRow
                        required property var modelData
                        width: Math.min(parent.width, 372); height: 48
                        readonly property string name: statusNotif.names[modelData.mri] || modelData.email || modelData.mri
                        Avatar { anchors.verticalCenter: parent.verticalCenter; size: 32; name: tagRow.name; photoId: tagRow.modelData.mri.replace(/^8:orgid:/, "") }
                        Text { x: 44; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 88; elide: Text.ElideRight; textFormat: Text.PlainText; text: tagRow.name; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                        Rectangle {
                            id: hcFill3
                            anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                            width: 32; height: 32; radius: 4
                            color: rmHover.hovered ? root.th.menuHover : "transparent"
                            FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(hcFill3, root.th.text) }
                            HoverHandler { id: rmHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: Backends.chat.channelAction("notify-off", "", "", JSON.stringify({ id: tagRow.modelData.id, mri: tagRow.modelData.mri, email: tagRow.modelData.email })) }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Remove %1").arg(tagRow.name)
                        }
                    }
                }
                SettingsParts.Gap { size: 8 }
            }

            // Teams' Calendar notifications: the Calendar app's Graph
            // notification settings (userGraphSettings), each choice setting its
            // group of meeting notification kinds.
            SectionTitle { visible: root.page === "notifications" && !root.subPage && !root.personal; text: qsTr("Calendar") }
            SettingsParts.Card {
                id: calNotif
                visible: root.page === "notifications" && !root.subPage && !root.personal
                icon: "calendar-20"; title: qsTr("Calendar")
                pad: 22.7; minHeader: 20; bodyGap: 19.3; bottomPad: 46; iconX: 17.7; titleX: 55.7
                readonly property string app: "ef56c0de-36fc-4ef8-b417-3d82ba9d073c"
                readonly property var groups: ({
                    privateMeetingCreated: ["privateMeetingCreated", "privateMeetingUpdated", "privateMeetingCanceled", "channelMeetingCreated", "channelMeetingUpdated", "channelMeetingCanceled", "delegateMeetingCreated", "delegateMeetingUpdated", "delegateMeetingCanceled", "privateMeetingForwarded", "channelMeetingForwarded", "channelMeetingForwardedWithoutOrganizer"],
                    privateMeetingForwardedNotification: ["privateMeetingForwardedNotification", "privateMeetingForwardedNotificationWithAttendee", "privateMeetingForwardedNotificationWithTwoAttendee", "privateMeetingForwardedNotificationWithAttendeeAndTotal"]
                })
                // (Activity's ··· Turn off Calendar is appNotificationEnabled
                // false: Off here, and a choice here turns the app back on.)
                function lvl(key) {
                    if (root.prop("userGraphSettings", [app, "appNotificationEnabled"], true) === false) return 2
                    const a = root.prop("userGraphSettings", [app, "activityGenerationSettings", key], true), t = root.prop("userGraphSettings", [app, "toastSettings", key], false)
                    return t === true ? 0 : a === false ? 2 : 1
                }
                function setLvl(key, i) {
                    const act = {}, toast = {}
                    for (const k of groups[key]) { act[k] = i !== 2; toast[k] = i === 0 }
                    const wasOff = root.prop("userGraphSettings", [app, "appNotificationEnabled"], true) === false
                    // (Turning the app back on from one row keeps the other
                    // row Off, as it showed.)
                    if (wasOff && i !== 2)
                        for (const other of Object.keys(groups)) if (other !== key) for (const k of groups[other]) { act[k] = false; toast[k] = false }
                    const on = !wasOff || i !== 2
                    Backends.settings.changeSetting("prop", "userGraphSettings", JSON.stringify({ [app]: { activityGenerationSettings: act, toastSettings: toast, appNotificationEnabled: on } }))
                }
                Repeater {
                    model: [{ key: "privateMeetingCreated", label: qsTr("New invites, updates and cancellations sent to me") }, { key: "privateMeetingForwardedNotification", label: qsTr("When people forward meetings I’ve organized") }]
                    Item {
                        id: calRow
                        required property var modelData
                        readonly property real trailingGap: 38.7
                        // (As the meeting chat rows: stacked, the dropdown
                        // under the label, 10 in from the card's edge.)
                        readonly property bool stacked: root.notifStacked
                        readonly property real stackedWidth: SettingsRows.bodyRowDropWidth(parent.width + 86, 57, 0)
                        readonly property real labelBlock: calLabel.height + SettingsRows.DROP_GAP
                        width: parent.width; height: 68.7 + (stacked ? labelBlock : 0)
                        Text { id: calLabel; y: calRow.stacked ? 0 : 5; width: calRow.stacked ? calRow.stackedWidth : parent.width - 249.3 - 40; wrapMode: Text.Wrap; textFormat: Text.PlainText; text: calRow.modelData.label; font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text }
                        OutlineDropdown {
                            x: calRow.stacked ? 0 : parent.width - 28 - width; y: calRow.stacked ? calRow.labelBlock : 0
                            width: calRow.stacked ? calRow.stackedWidth : 249.3; height: 30
                            options: notif.levels
                            current: calNotif.lvl(calRow.modelData.key)
                            accessibleName: calRow.modelData.label
                            onPicked: i => calNotif.setLvl(calRow.modelData.key, i)
                        }
                    }
                }
            }

            // Notifications ▸ Apps (Teams 26304, measured on winpc
            // 2026-11-21): one card; per app (api::app_notifications) a
            // 65.3 tall row with its 18 px icon at 19.3, the name at 55.3,
            // its switch and the "Notification panel" chevron (24 px, 13.3
            // from the end); open, its activity types as 68.7 tall rows
            // with Teams' three choices. Kept in userGraphSettings.
            SectionTitle { visible: root.page === "notifications" && !root.subPage && appNotif.apps.length > 0 && !root.personal; text: qsTr("Apps") }
            Rectangle {
                id: appNotif
                readonly property var apps: root.mt.appNotifications || []
                property var open: ({})
                visible: root.page === "notifications" && !root.subPage && apps.length > 0 && !root.personal
                width: parent.width; height: appCol.height + 1.4
                radius: 8; color: "transparent"
                border.color: root.th.pick("#D1D1D1", "#3D3D3D", "#FFFFFF"); border.width: 0.67
                Column {
                    id: appCol
                    x: 0.7; y: 0.7; width: parent.width - 1.4
                    Repeater {
                        model: appNotif.apps
                        Column {
                            id: appItem
                            required property var modelData
                            required property int index
                            readonly property var saved: root.prop("userGraphSettings", [modelData.id], {})
                            readonly property bool on: saved.appNotificationEnabled !== false
                            readonly property bool expanded: !!appNotif.open[modelData.id]
                            width: parent.width
                            Item {
                                width: parent.width; height: 65.3
                                Image { x: 18.6; anchors.verticalCenter: parent.verticalCenter; width: 18; height: 18; source: { Backends.core.emoticonsVersion; return Backends.core.appPicture(appItem.modelData.icon || "") }
                                    asynchronous: true; sourceSize: Qt.size(36, 36) }
                                Text { x: 54.6; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: appItem.modelData.name; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                                SettingsParts.Toggle {
                                    anchors.right: parent.right; anchors.rightMargin: 48.6; anchors.verticalCenter: parent.verticalCenter
                                    on: appItem.on
                                    accessibleName: appItem.modelData.name
                                    onToggled: v => Backends.settings.changeSetting("prop", "userGraphSettings", JSON.stringify(appItem.switchPatch(v)))
                                }
                                Rectangle {
                                    anchors.right: parent.right; anchors.rightMargin: 12.6; anchors.verticalCenter: parent.verticalCenter
                                    width: 24; height: 24; radius: 4
                                    color: chevH.hovered ? root.th.pick("#F5F5F5", "#3D3D3D", "#1AEBFF") : "transparent"
                                    FluentIcon { anchors.centerIn: parent; name: appItem.expanded ? "chevron-up-20" : "chevron-down-20"; size: 20; color: root.th.text }
                                    HoverHandler { id: chevH; cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: { const o = Object.assign({}, appNotif.open); o[appItem.modelData.id] = !appItem.expanded; appNotif.open = o } }
                                    Accessible.role: Accessible.Button
                                    Accessible.name: qsTr("Notification panel")
                                }
                            }
                            Repeater {
                                model: appItem.expanded ? appItem.modelData.rows : []
                                Item {
                                    id: appRow
                                    required property var modelData
                                    width: appItem.width; height: 68.7
                                    Text { x: 56.3; y: 24.3; width: parent.width - 56.3 - 249 - 70; elide: Text.ElideRight; textFormat: Text.PlainText; text: appRow.modelData.label; font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: appItem.on ? root.th.text : root.th.disabled }
                                    OutlineDropdown {
                                        anchors.right: parent.right; anchors.rightMargin: 57.9; y: 19.3
                                        width: 248.7; height: 30
                                        enabled: appItem.on
                                        options: notif.levels
                                        current: appItem.level(appRow.modelData.subTypes)
                                        accessibleName: appRow.modelData.label
                                        onPicked: i => Backends.settings.changeSetting("prop", "userGraphSettings", JSON.stringify(appItem.levelPatch(appRow.modelData.subTypes, i)))
                                    }
                                }
                            }
                            SettingsParts.Gap { visible: appItem.expanded; size: 28 }
                            Item {
                                visible: appItem.index < appNotif.apps.length - 1
                                width: parent.width; height: 9.7
                                Rectangle { x: 16; width: parent.width - 32; height: root.th.tableBorder; anchors.verticalCenter: parent.verticalCenter; color: root.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF") }
                            }
                            // api::app_notifications' level / level_patch /
                            // switch_patch, as Teams' worker does them.
                            function level(types) {
                                const g = t => ((saved.activityGenerationSettings || {})[t]) !== false
                                const b = t => { var v = (saved.toastSettings || {})[t]; return v === undefined ? modelData.toastDefault : v === true }
                                return !types.some(g) ? 2 : types.some(b) ? 0 : 1
                            }
                            function levelPatch(types, lv) {
                                const gen = {}, toast = {}
                                for (const t of types) { gen[t] = lv !== 2; toast[t] = lv === 0 }
                                const p = {}; p[modelData.id] = { activityGenerationSettings: gen, toastSettings: toast }; return p
                            }
                            function switchPatch(v) {
                                const all = [].concat(...modelData.rows.map(r => r.subTypes))
                                const p = levelPatch(all, v ? 1 : 2); p[modelData.id].appNotificationEnabled = v; return p
                            }
                        }
                    }
                }
            }

            // ---- Privacy ▸ Manage priority access / Manage blocked people ----
            // Teams' user-settings lists (breakthroughlist, blocklist): the
            // people, each removable; priority access adds people through
            // Teams' "Search for a name or number" picker (347 x 32).
            Item {
                id: peopleLists
                visible: root.page === "privacy" && (root.subPage === "priority" || root.subPage === "blocked")
                width: parent.width; height: listCol.height
                readonly property string list: root.subPage === "blocked" ? "blocked" : "priority"
                property var mris: []
                readonly property var names: Backends.core.peopleNamesJson ? JSON.parse(Backends.core.peopleNamesJson) : ({})
                function load() { mris = []; Backends.chat.channelAction("people-list", "", "", JSON.stringify({ list: list })) }
                onVisibleChanged: if (visible) load()
                onListChanged: if (visible) load()
                Connections {
                    target: Backends.chat
                    function onChannelActionResultChanged() {
                        const r = JSON.parse(Backends.chat.channelActionResult || "{}")
                        if (r.op === "people-list" && r.ok && r.data && r.data.list === peopleLists.list) {
                            peopleLists.mris = r.data.mris || []
                            const want = peopleLists.mris.filter(m => !peopleLists.names[m])
                            if (want.length) Backends.core.resolveNames(JSON.stringify(want))
                        // (only its own page reloads: a change made from the Calls
                        // history would be read back before the service has it)
                        } else if ((r.op === "people-list-add" || r.op === "people-list-remove") && r.ok && peopleLists.visible) peopleLists.load()
                        // (the Calls history's Block fails silently, as Teams')
                        else if ((r.op === "people-list-add" || r.op === "people-list-remove") && !r.ok && peopleLists.visible) Backends.core.showToast(qsTr("Something went wrong on our end. Please try again."), "error")
                    }
                }
                Column {
                    id: listCol
                    width: parent.width
                    spacing: 0
                    // Blocked: Teams' page is two lines of text, then the people.
                    Column {
                        visible: peopleLists.list === "blocked"
                        width: parent.width
                        topPadding: 20
                        spacing: 30
                        Text { width: parent.width; wrapMode: Text.Wrap; text: qsTr("When you block someone, they can't call you, message you, or see your presence."); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                        Text { visible: peopleLists.mris.length === 0; width: parent.width; wrapMode: Text.Wrap; text: qsTr("When you block people, you'll see them listed below."); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                    }
                    SettingsParts.Card {
                        id: priorityCard
                        visible: peopleLists.list === "priority"
                        icon: "presence-dnd-20"; title: qsTr("Manage priority access")
                        subtitle: qsTr("When your status is set to Do not disturb, you can still receive notifications for chats, calls, and @mentions from the people below.")
                        trailingY: 21; trailingRight: 24.7
                        trailing: Component {
                            Rectangle {
                                width: 347; height: 32; radius: 4
                                color: root.th.surface
                                border.color: prioField.activeFocus ? root.th.brand : root.th.stroke; border.width: 0.67
                                FluentIcon { x: 8; anchors.verticalCenter: parent.verticalCenter; name: "search-16"; size: 16; color: root.th.textSecondary }
                                TextInput {
                                    id: prioField
                                    x: 30; width: parent.width - 40; anchors.verticalCenter: parent.verticalCenter
                                    font.family: root.th.font; font.pixelSize: 14; color: root.th.text; clip: true
                                    onTextEdited: { prioDelay.restart(); if (text.trim().length >= 2) prioMatches.open(); else prioMatches.close() }
                                    Text { visible: !prioField.text; text: qsTr("Search for a name or number"); font: prioField.font; color: root.th.textSecondary }
                                    Keys.onEscapePressed: { text = ""; prioMatches.close() }
                                    Accessible.name: qsTr("Search for a name or number")
                                }
                                Timer { id: prioDelay; interval: 300; onTriggered: if (prioField.text.trim().length >= 2) Backends.chat.searchPeople(prioField.text.trim()) }
                                Popup {
                                    id: prioMatches
                                    y: parent.height + 2; width: parent.width; padding: 4
                                    closePolicy: Popup.CloseOnPressOutside | Popup.CloseOnEscape
                                    background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
                                    contentItem: Column {
                                        Repeater {
                                            model: Backends.chat.peopleJson ? JSON.parse(Backends.chat.peopleJson).slice(0, 6) : []
                                            Rectangle {
                                                id: hcFill4
                                                required property var modelData
                                                width: prioMatches.width - 8; height: 44; radius: 4
                                                color: ppHover.hovered ? root.th.menuHover : "transparent"
                                                Avatar { x: 8; anchors.verticalCenter: parent.verticalCenter; size: 28; name: parent.modelData.name || ""; photoId: parent.modelData.id || "" }
                                                Text { x: 44; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 52; elide: Text.ElideRight; textFormat: Text.PlainText; text: parent.modelData.name || ""; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFill4, root.th.text) }
                                                HoverHandler { id: ppHover; cursorShape: Qt.PointingHandCursor }
                                                TapHandler { onTapped: { Backends.chat.channelAction("people-list-add", "", "", JSON.stringify({ list: "priority", mri: Mri.work(parent.modelData.id) })); prioField.text = ""; prioMatches.close() } }
                                                Accessible.role: Accessible.Button
                                                Accessible.name: modelData.name || ""
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    SettingsParts.Gap { size: peopleLists.mris.length ? 12 : 0 }
                    Repeater {
                        model: peopleLists.mris
                        Item {
                            id: plRow
                            required property string modelData
                            width: Math.min(listCol.width, 560); height: 48
                            readonly property string name: peopleLists.names[modelData] || ""
                            Avatar { x: 12; anchors.verticalCenter: parent.verticalCenter; size: 32; name: plRow.name || "?"; photoId: plRow.modelData.replace(/^8:orgid:/, "") }
                            Text { x: 56; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 170; elide: Text.ElideRight; textFormat: Text.PlainText; text: plRow.name || plRow.modelData; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                            SettingsParts.Button {
                                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                                label: peopleLists.list === "blocked" ? qsTr("Unblock") : qsTr("Remove")
                                onClicked: Backends.chat.channelAction("people-list-remove", "", "", JSON.stringify({ list: peopleLists.list, mri: plRow.modelData }))
                            }
                        }
                    }
                }
            }

            // ---- Accounts and orgs (Teams', measured on winpc 2026-11-14) ----
            // Your account (64 avatar, name, e-mail) with Refresh license and
            // restart and Manage (your Microsoft account page), then your
            // organisation, the active one marked with the brand bar.
            // Teams lists every account on the device, in the order they were
            // added (measured on winpc 2026-11-22 with two): cards 788 x 121,
            // 28 apart; another account's card has Manage only and its
            // organisation in regular weight.
            Repeater {
                model: root.page === "accounts" ? root.otherAccounts.filter(a => a.before) : []
                Item { required property var modelData; width: pageCol.width; height: 136.7; OtherAccountCard { modelData: parent.modelData } }
            }
            Rectangle {
                id: accountCard
                visible: root.page === "accounts"
                width: parent.width; height: 120.7
                radius: 8; color: root.th.surface
                border.color: root.th.pick("#D1D1D1", "#3D3D3D", "#FFFFFF"); border.width: 0.67
                clip: true
                Avatar { x: 10.7; y: 10.7; size: 56; name: Backends.core.userName || "?"; photoId: "me"; presence: titleBar.presence }
                Column {
                    x: 76.7; y: 20.7
                    Text { textFormat: Text.PlainText; text: Backends.core.userName; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Bold; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text }
                    Text { textFormat: Text.PlainText; text: Backends.core.userMail; font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.textSecondary }
                }
                Rectangle {
                    id: refreshBtn
                    // A personal account's card has Manage only (testpc2).
                    visible: !Backends.core.personalAccount
                    x: parent.width - 158.7; y: 21.2
                    width: 32; height: 32; radius: 4
                    color: refreshHover.hovered ? root.th.pick("#F5F5F5", "#3D3D3D", "#1AEBFF") : root.th.surface
                    border.color: root.th.pick("#D1D1D1", "#5C5C5C", "#FFFFFF"); border.width: 0.67
                    FluentIcon { anchors.centerIn: parent; name: "arrow-clockwise-20"; size: 20; color: root.th.onFill(refreshBtn, root.th.text) }
                    HoverHandler { id: refreshHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: Backends.core.restartApp() }
                    ToolTip {
                        visible: refreshHover.hovered; delay: 500
                        y: -height - 4; padding: 8
                        background: FluentSurface { depth: 16; radius: 4 }
                        contentItem: Text { text: qsTr("Refresh license and restart"); font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text }
                    }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Refresh license and restart")
                }
                Rectangle {
                    id: hcFill5
                    x: parent.width - 118.7; y: 21.2
                    width: 96; height: 32; radius: 4
                    color: manageHover.hovered ? root.th.pick("#F5F5F5", "#3D3D3D", "#1AEBFF") : root.th.surface
                    border.color: root.th.pick("#D1D1D1", "#5C5C5C", "#FFFFFF"); border.width: 0.67
                    Row {
                        anchors.centerIn: parent; spacing: 6
                        Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Manage"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill5, root.th.text) }
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "open-16"; size: 14; color: root.th.onFill(hcFill5, root.th.text) }
                    }
                    HoverHandler { id: manageHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: Backends.core.openExternal(Backends.core.personalAccount ? "https://account.microsoft.com/" : "https://myaccount.microsoft.com/?login_hint=" + encodeURIComponent(Backends.core.userMail)) }
                    Accessible.role: Accessible.Link
                    Accessible.name: qsTr("Manage Account for %1 (opens in new tab)").arg(Backends.core.userName)
                }
                Rectangle { y: 72; width: parent.width; height: root.th.tableBorder; color: root.th.pick("#D1D1D1", "#3D3D3D", "#000000") }
                Rectangle {
                    x: 0.67; y: 72.67; width: parent.width - 1.33; height: 47.3
                    color: root.th.pick("#FAFAFA", "#242424", "#000000")
                    Rectangle { x: 2; y: 4; width: 3; height: parent.height - 8; radius: 1.5; color: root.th.brand }
                    // A personal account is listed under "Personal" (Teams).
                    Text { x: 10; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: Backends.core.personalAccount ? qsTr("Personal") : Backends.core.orgName; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Bold; color: root.th.text }
                    Accessible.role: Accessible.ListItem
                    Accessible.name: Backends.core.personalAccount ? qsTr("Personal") : Backends.core.orgName
                }
            }

            Repeater {
                model: root.page === "accounts" ? root.otherAccounts.filter(a => !a.before) : []
                Item { required property var modelData; width: pageCol.width; height: 136.7; OtherAccountCard { y: 16; modelData: parent.modelData } }
            }
            // Where your sign-in is kept (OST's own card: Teams always has
            // the OS's credential store). Shown only when it isn't the
            // system keyring: without one OST keeps the sign-in until it
            // quits, or in a file readable only by you if you opt in.
            Item {
                id: tokenStore
                visible: root.page === "accounts" && st.storage !== undefined && st.storage !== "keyring"
                width: pageCol.width; height: visible ? tokenCard.height + 16 : 0
                property var st: ({})
                function refresh() { try { st = JSON.parse(Backends.core.tokenStorageJson()) } catch (e) { st = ({}) } }
                Connections { target: root; function onPageChanged() { if (root.page === "accounts") tokenStore.refresh() } }
                Component.onCompleted: refresh()
                Component {
                    id: toggleComp
                    SettingsParts.Toggle {
                        on: tokenStore.st.optIn === true
                        accessibleName: qsTr("Stay signed in without a keyring")
                        onToggled: v => { Backends.core.setAllowTokenFile(v); on = v; tokenStore.refresh() }
                    }
                }
                SettingsParts.Card {
                    id: tokenCard
                    y: 16; width: parent.width
                    icon: "lock-closed-20"
                    title: tokenStore.st.storage === "memory" ? qsTr("Your sign-in isn't saved") : qsTr("Your sign-in is saved in a file")
                    subtitle: tokenStore.st.forced
                        ? qsTr("OST_NO_KEYRING is set, so OST keeps your sign-in in a file readable only by you instead of the system keyring. A keyring protects it better.")
                        : tokenStore.st.storage === "memory"
                          ? qsTr("OST couldn't use a system keyring (Secret Service), so you'll sign in again the next time OST starts. To stay signed in, start and unlock a keyring such as GNOME Keyring or KWallet, then restart OST. Or turn this on to keep your sign-in in a file readable only by you, which is less secure than a keyring.")
                          : qsTr("You chose to keep your sign-in in a file readable only by you because there's no system keyring. A keyring such as GNOME Keyring or KWallet protects it better; OST moves your sign-in there once one is available.")
                    trailing: tokenStore.st.forced ? null : toggleComp
                }
            }

            // ---- Privacy ----
            // Manage my work location (Teams' presence-location card). With
            // the tenant's work-location detection policy off, Teams says
            // so; with it on (teamsWorkLocationDetectionPolicy, and the
            // places flights enableAutoDetectPlaceWifi and
            // enableAutoDetectLocationToggle), the automatic work location
            // switch, "Learn about automatically setting a work location"
            // (its dialog) and, with adlWiredCheckout, "Manage stationary
            // location" (measured on winpc 2026-11-15: the header 54.3, the
            // button 12 under it, the Outlook note 12 under that, the switch
            // centred on the whole card). The switch is the user property
            // placesSettings.autoUpdateLocationPreference ("Enabled" /
            // "Disabled"), written with autoLocationFirstEngagement
            // "SETTING_TOGGLE" as Teams does. Where your work hours and
            // location are set: Outlook.
            SettingsParts.Card {
                id: workLocationCard
                // (ECS answers aren't notified: read again each time Privacy opens.)
                readonly property bool shown: root.page === "privacy" && !root.subPage
                readonly property var policy: Backends.core.workLocationPolicyJson ? JSON.parse(Backends.core.workLocationPolicyJson) : ({})
                function flag(ns, key, dflt) { const v = Backends.core.ecsSetting(ns, key); return v === "" ? dflt : v === "true" }
                readonly property bool detection: shown && policy.detection === true && flag("places", "enableAutoDetectPlaceWifi", false) && flag("places", "enableAutoDetectLocationToggle", false)
                readonly property bool stationary: detection && flag("places", "adlWiredCheckout", true)
                readonly property string outlookUrl: { if (!shown) return ""; const v = Backends.core.ecsSetting("presence", "outlookLocationSettingUrl"); return v ? JSON.parse(v) : "" }
                readonly property bool outlookLink: shown && Backends.core.ecsSetting("presence", "enableWorkLocationSettingsLink") === "true" && outlookUrl.length > 0
                function link(href, label) { return "<a href=\"" + root.th.esc(href) + "\" style=\"color:" + root.th.brandLink + ";text-decoration:none\">" + label + "</a>" }
                readonly property string outlookNote: qsTr("Your work location will be shared with Places and Outlook. Manage more preferences in Outlook.") + " " + link(outlookUrl, qsTr("Open Outlook work hours and location settings"))
                // Teams' convertAutoUpdateLocationPreferenceToBool: set, or
                // for an unset preference the policy's default (with the
                // adlEnableDefaultOptIn flight) unless this is the first run.
                readonly property bool autoOn: {
                    const pref = root.prop("placesSettings", ["autoUpdateLocationPreference"], "")
                    if (pref === "Enabled") return true
                    if (pref === "Disabled") return false
                    if (policy.userDefault === "Enabled" && flag("places", "adlEnableDefaultOptIn", false))
                        return root.prop("placesSettings", ["autoLocationFirstEngagement"], "") !== "FIRST_RUN"
                    return flag("places", "adlSettingDefaultEnabled", false) || flag("places", "tpp", false)
                }
                function setAuto(on) { root.setProp("placesSettings", "", { autoUpdateLocationPreference: on ? "Enabled" : "Disabled", autoLocationFirstEngagement: "SETTING_TOGGLE" }) }
                visible: shown && !root.personal
                icon: "building-home-20"; title: qsTr("Manage my work location")
                subtitleLineHeight: 17.14
                subtitleFormat: Text.RichText
                subtitle: detection
                    ? qsTr("Automatically set my location across all devices when connecting to my organization's networks and devices.") + " " + link("learn", qsTr("Learn about automatically setting a work location"))
                    : qsTr("Automatically setting your work location has been turned off by your IT department.") + " " + link("https://support.microsoft.com/en-us/office/first-things-to-know-about-bookable-desks-in-microsoft-teams-5d10c217-1205-48a1-a883-ff4533f4ae71?preview=true", qsTr("Learn more"))
                        + (outlookLink ? "<br>" + outlookNote : "")
                onLinkActivated: l => { if (l === "learn") autoLocationDialog.open(); else Backends.core.openExternal(l) }
                trailingGapX: 0
                bodyGap: 11.9
                trailingY: detection ? (pad + headerHeight + bodyGap + bodyHeight + bottomPad - 36) / 2 : NaN
                trailing: detection ? workLocationToggle : null
                Component {
                    id: workLocationToggle
                    SettingsParts.Toggle { on: workLocationCard.autoOn; // Teams' switch is labelled by its card's title and subtitle.
                        accessibleName: workLocationCard.title + " " + qsTr("Automatically set my location across all devices when connecting to my organization's networks and devices.") + " " + qsTr("Learn about automatically setting a work location"); onToggled: v => workLocationCard.setAuto(v) }
                }
                SettingsParts.Button {
                    visible: workLocationCard.stationary
                    label: qsTr("Manage stationary location")
                    onClicked: { root.stationarySuggestedId = ""; root.subPage = "stationary" }
                }
                SettingsParts.Gap { visible: workLocationCard.stationary && workLocationCard.detection && workLocationCard.outlookLink; size: 12.1 }
                Text {
                    visible: workLocationCard.detection && workLocationCard.outlookLink
                    width: parent.width - 116
                    text: workLocationCard.outlookNote
                    wrapMode: Text.Wrap
                    textFormat: Text.RichText
                    linkColor: root.th.brandForeground1
                    font.family: root.th.font; font.pixelSize: 12; lineHeight: 17.14; lineHeightMode: Text.FixedHeight
                    color: root.th.textSecondary
                    onLinkActivated: l => Backends.core.openExternal(l)
                    HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
                }
            }
            AutoLocationDialog {
                id: autoLocationDialog
                settingOn: workLocationCard.autoOn
                onTurnOn: workLocationCard.setAuto(true)
            }

            // Privacy ▸ Stationary device location (Teams 26304 settings-app
            // DeviceHomeBuildingSettings; measured on winpc 2026-11-15): the
            // paragraph (14/20 #424242) 8 down, "Permanent device building"
            // (14 semibold) 16 under it, then a 300 x 32 "Find a building"
            // combobox 15 under that, and once a building is set a
            // "Delete" button 8 to its right (Fluent subtle, with a 1 px
            // NeutralStroke1 border and Background1: 5/12 padding, radius 4)
            // that clears it. The list opens beside the box (2 to the
            // right, 4 up), 300 wide, padding 4: a "Suggested" group (the
            // check-out banner's building, Places' buildingById answer for
            // suggestedBuildingId, then your current office building when
            // it's another) with history icons, and "All buildings" with
            // building icons, each group a 12/16 semibold Foreground3
            // label (8/6 padding) over 32 tall options (check 6, icon
            // 14 at 28, name at 54), the groups 2 apart and split by a
            // NeutralStroke2 line (4 under the group, 4 above the next);
            // suggestions show only when the tenant's list (and the
            // search) has them. With none, a disabled "No buildings
            // found". Typing searches names, cities, states and countries
            // (accents and case aside); opening the list clears the
            // search; closed it shows the set building. A set building
            // the list no longer has (with buildings listed) shows Teams'
            // yellow "could not be found" note. While loading, Fluent's
            // medium spinner and "Loading...". The building is this
            // device's (Teams' client preferences places.deviceHomeBuildingId,
            // null when deleted); the list is the tenant's buildings from
            // Places (findPlaces, or getBuildings with the
            // enableNewGetBuildingsAPIInMeControl flight).
            Column {
                id: stationaryPage
                visible: root.page === "privacy" && root.subPage === "stationary"
                width: parent.width
                topPadding: 8
                spacing: 0
                readonly property real pageWidth: Math.min(width, 790)
                readonly property var data_: Backends.core.buildingsJson ? JSON.parse(Backends.core.buildingsJson) : ({ buildings: [] })
                readonly property var buildings: data_.buildings || []
                readonly property bool loading: data_.loading === true
                property string chosen: ""
                readonly property var chosenBuilding: chosen ? (buildings.find(b => b.id === chosen) || null) : null
                // Teams' "saved building not found": the list loaded with
                // buildings and the set one isn't among them.
                readonly property bool notFound: !loading && buildings.length > 0 && !!chosen && !chosenBuilding
                // The search typed into the box (Teams' searchQuery).
                property string query: ""
                readonly property var office: {
                    let d = {}
                    try { d = JSON.parse(Backends.core.myWorkLocationDetail || "{}") } catch (e) {}
                    return Backends.core.myWorkLocation === "Office" ? { id: d.buildingId || "", name: d.building || "" } : { id: "", name: "" }
                }
                readonly property var options: {
                    data_ // (again when the list loads)
                    return JSON.parse(Backends.core.buildingOptions(query, office.id, office.name))
                }
                function reload() {
                    chosen = Backends.settings.setting("deviceHomeBuildingId")
                    query = ""
                    Backends.core.loadBuildings(root.stationarySuggestedId)
                }
                function showText() {
                    buildingField.text = query || (buildingList.opened ? "" : chosenBuilding ? chosenBuilding.name : "")
                }
                function choose(b) {
                    buildingList.close()
                    if (b.id === chosen) return
                    query = b.name
                    Backends.settings.setSetting("deviceHomeBuildingId", b.id)
                    chosen = b.id
                    showText()
                }
                function remove() {
                    query = ""
                    Backends.settings.setSetting("deviceHomeBuildingId", "")
                    chosen = ""
                    showText()
                }
                onVisibleChanged: if (visible) Qt.callLater(reload); else buildingList.close()
                onChosenBuildingChanged: showText()
                Item {
                    visible: stationaryPage.loading
                    width: stationaryPage.pageWidth; height: 32
                    Row {
                        anchors.centerIn: parent
                        spacing: 8
                        Item {
                            width: 32; height: 32
                            Shape {
                                anchors.fill: parent
                                preferredRendererType: Shape.CurveRenderer
                                ShapePath { strokeWidth: 3; strokeColor: root.th.pick("#E0E0E0", "#525252", "#FFFFFF"); fillColor: "transparent"
                                    PathAngleArc { centerX: 16; centerY: 16; radiusX: 14.5; radiusY: 14.5; startAngle: 0; sweepAngle: 360 } }
                            }
                            Shape {
                                anchors.fill: parent
                                preferredRendererType: Shape.CurveRenderer
                                ShapePath { strokeWidth: 3; strokeColor: root.th.brand; fillColor: "transparent"; capStyle: ShapePath.RoundCap
                                    PathAngleArc { centerX: 16; centerY: 16; radiusX: 14.5; radiusY: 14.5; startAngle: -90; sweepAngle: 100 } }
                                RotationAnimator on rotation { from: 0; to: 360; duration: 1500; loops: Animation.Infinite; running: stationaryPage.loading && stationaryPage.visible }
                            }
                        }
                        Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Loading...", "settings:k9v27ofdv"); font.family: root.th.font; font.pixelSize: 16; font.weight: Font.DemiBold; lineHeight: 22; lineHeightMode: Text.FixedHeight; color: root.th.text }
                    }
                    Accessible.role: Accessible.ProgressBar
                    Accessible.name: qsTr("Loading...", "settings:k9v27ofdv")
                }
                Text {
                    visible: !stationaryPage.loading
                    width: stationaryPage.pageWidth
                    text: qsTr("Set a permanent location for stationary devices that stay in one building. When Wi-Fi isn't detected, this device will remain checked in at the selected building instead of being automatically checked out.")
                    wrapMode: Text.Wrap
                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                    color: root.th.textStrong
                }
                SettingsParts.Gap { visible: stationaryPage.notFound; size: 12 }
                Rectangle {
                    id: notFoundNote
                    visible: stationaryPage.notFound
                    width: stationaryPage.pageWidth; height: notFoundText.height + 12
                    radius: 4
                    color: root.th.pick("#FFFEF5", "#4C4400", "#000000")
                    FluentIcon { x: 12; y: 8; name: "warning-20"; size: 12; color: root.th.pick("#817400", "#FEF7B2", "#FFFFFF") }
                    Text {
                        id: notFoundText
                        x: 32; y: 6; width: parent.width - 44
                        text: qsTr("The previously saved building could not be found. It may have been removed or is no longer accessible. Please select a new building.")
                        wrapMode: Text.Wrap
                        font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
                        color: root.th.text
                    }
                    Accessible.role: Accessible.StaticText
                    Accessible.name: notFoundText.text
                }
                SettingsParts.Gap { visible: !stationaryPage.loading; size: 16 }
                Text {
                    visible: !stationaryPage.loading
                    text: qsTr("Permanent device building")
                    font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; lineHeight: 20; lineHeightMode: Text.FixedHeight
                    color: root.th.text
                }
                SettingsParts.Gap { visible: !stationaryPage.loading; size: 15 }
                Row {
                    visible: !stationaryPage.loading
                    spacing: 8
                    Rectangle {
                        id: buildingBox
                        width: 300; height: 32; radius: 4
                        color: root.th.surface
                        border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
                        Rectangle { anchors.bottom: parent.bottom; x: 0.67; width: parent.width - 1.33; height: buildingField.activeFocus ? 2 : root.th.tableBorder; radius: 1; color: buildingField.activeFocus ? root.th.brand : root.th.pick("#575757", "#ADADAD", "#000000") }
                        TextInput {
                            id: buildingField
                            x: 8.67; width: 264.7 - 8; anchors.verticalCenter: parent.verticalCenter
                            font.family: root.th.font; font.pixelSize: 14; color: root.th.text; clip: true
                            onTextEdited: { stationaryPage.query = text; if (!buildingList.opened) buildingList.open() }
                            Text { visible: !buildingField.text; text: qsTr("Find a building"); font: buildingField.font; color: root.th.pick("#707070", "#ADADAD", "#FFFFFF") }
                            Keys.onEscapePressed: buildingList.close()
                            Keys.onDownPressed: if (!buildingList.opened) buildingList.open()
                            Accessible.role: Accessible.ComboBox
                            Accessible.name: qsTr("Permanent device building")
                        }
                        FluentIcon { x: 269.3; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-20"; size: 20; color: root.th.textSecondary }
                        TapHandler { onTapped: { buildingField.forceActiveFocus(); if (buildingList.opened) buildingList.close(); else buildingList.open() } }
                        Popup {
                            id: buildingList
                            x: buildingBox.width + 2; y: -4; width: 300; padding: 4
                            height: Math.min(implicitHeight, root.height * 0.8)
                            closePolicy: Popup.CloseOnPressOutsideParent | Popup.CloseOnEscape
                            background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
                            // Opening clears the search (Teams' onOpenChange).
                            onAboutToShow: { stationaryPage.query = ""; stationaryPage.showText() }
                            onClosed: stationaryPage.showText()
                            readonly property var suggested: stationaryPage.options.suggested || []
                            readonly property var all: stationaryPage.options.all || []
                            contentItem: Flickable {
                                implicitHeight: buildingListCol.height
                                contentHeight: buildingListCol.height
                                clip: true
                                boundsBehavior: Flickable.StopAtBounds
                                Column {
                                    id: buildingListCol
                                    width: 292
                                    spacing: 2
                                    Item {
                                        visible: buildingList.suggested.length === 0 && buildingList.all.length === 0
                                        width: 292; height: 32
                                        Text { x: 28; anchors.verticalCenter: parent.verticalCenter; text: qsTr("No buildings found"); font.family: root.th.font; font.pixelSize: 14; color: root.th.pick("#BDBDBD", "#5C5C5C", "#3FF23F") }
                                        Accessible.role: Accessible.ListItem
                                        Accessible.name: qsTr("No buildings found")
                                    }
                                    BuildingGroup {
                                        visible: buildingList.suggested.length > 0
                                        label: qsTr("Suggested", "settings:k9vvhc24v")
                                        icon: "history-20"
                                        model: buildingList.suggested
                                        divider: buildingList.all.length > 0
                                        chosen: stationaryPage.chosen
                                        onPicked: b => stationaryPage.choose(b)
                                    }
                                    BuildingGroup {
                                        visible: buildingList.all.length > 0
                                        label: qsTr("All buildings")
                                        icon: "building-20"
                                        model: buildingList.all
                                        chosen: stationaryPage.chosen
                                        onPicked: b => stationaryPage.choose(b)
                                    }
                                }
                            }
                        }
                    }
                    // Teams' Delete (device_home_building_remove_button).
                    Rectangle {
                        id: deleteButton
                        visible: !!stationaryPage.chosen
                        width: deleteText.implicitWidth + 26; height: 32; radius: 4
                        color: dTap.pressed ? root.th.pick("#E0E0E0", "#2E2E2E", "#1AEBFF") : dHover.hovered ? root.th.pick("#F5F5F5", "#383838", "#1AEBFF") : root.th.pick("#FFFFFF", "#292929", "#000000")
                        border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 1
                        Text { id: deleteText; anchors.centerIn: parent; text: qsTr("Delete", "settings:k77lelyx4"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(deleteButton, dHover.hovered ? root.th.pick("#242424", "#FFFFFF", "#000000") : root.th.pick("#424242", "#D6D6D6", "#FFFFFF")) }
                        HoverHandler { id: dHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { id: dTap; onTapped: stationaryPage.remove() }
                        activeFocusOnTab: visible
                        Keys.onSpacePressed: stationaryPage.remove()
                        Keys.onReturnPressed: stationaryPage.remove()
                        Accessible.role: Accessible.Button
                        Accessible.name: deleteText.text
                    }
                }
            }
            // ---- Privacy for a personal account (Teams desktop 26304 and
            // teams.live.com, 2026-11-28): how people can find you, who can
            // add you to groups (user property disableNonContactAddToGroup)
            // and who can call you (disableNonContactCall), each synced
            // with the account as Teams free saves them.
            SettingsParts.Card {
                visible: root.page === "privacy" && !root.subPage && root.personal
                icon: "person-search-20"; title: qsTr("Manage how people can find you")
                subtitle: qsTr("Manage how people can find your profile on Teams by choosing which email addresses and phone numbers show up in search.")
                trailing: Component { SettingsParts.Button { label: qsTr("Manage contact information"); onClicked: root.subPage = "findMe" } }
            }
            Repeater {
                model: [{ prop: "disableNonContactAddToGroup", icon: "people-add-20", title: qsTr("Manage who can add you to groups"),
                          subtitle: qsTr("Choose whether anyone on Teams or only your contacts can add you to group chats. People may notice this if they try adding you to a group chat."),
                          dflt: "false" },
                        { prop: "disableNonContactCall", icon: "person-call-20", title: qsTr("Manage who can call you"),
                          subtitle: qsTr("When \"Your contacts on Teams\" is selected, non contacts will not be able to call you on Teams."),
                          dflt: "true" }]
                SettingsParts.Card {
                    id: whoCard
                    required property var modelData
                    visible: root.page === "privacy" && !root.subPage && root.personal
                    icon: modelData.icon; title: modelData.title
                    subtitle: modelData.subtitle + " <a href=\"https://aka.ms/AAw0cm7\">" + qsTr("Learn more") + "</a>"
                    onLinkActivated: l => Backends.core.openExternal(l)
                    bodyGap: 10.6
                    OutlineDropdown {
                        readonly property real trailingGap: 0
                        width: 248; height: 30
                        options: [{ label: qsTr("Anyone") }, { label: qsTr("Your contacts") }]
                        // "true": only your contacts.
                        current: String(root.prop(whoCard.modelData.prop, [], whoCard.modelData.dflt)) === "true" ? 1 : 0
                        accessibleName: whoCard.modelData.title
                        onPicked: i => root.setProp(whoCard.modelData.prop, "", i === 1 ? "true" : "false")
                    }
                }
            }
            SettingsParts.Card {
                visible: root.page === "privacy" && !root.subPage && !root.personal
                icon: "presence-dnd-20"; title: qsTr("Do not disturb")
                subtitle: qsTr("You can still receive notifications from people who have priority access when your status is set to Do not disturb.")
                trailing: Component { SettingsParts.Button { label: qsTr("Manage priority contacts"); onClicked: root.subPage = "priority" } }
                SettingsParts.CheckRow {
                    label: qsTr("Set my status to do not disturb when I'm sharing my screen")
                    sublabel: qsTr("Turning this setting off will change your status to busy and let you receive calls and notifications.")
                    checked: root.mt.allowAutoDnd !== false
                    onToggled: on => root.setMt("allowAutoDnd", on)
                }
            }
            SettingsParts.Card {
                visible: root.page === "privacy" && !root.subPage && !root.personal
                icon: "person-prohibited-20"; title: qsTr("Blocked contacts")
                subtitle: qsTr("Blocked contacts will be unable to call you, message you, or see your presence.")
                trailing: Component { SettingsParts.Button { label: qsTr("Manage blocked contacts"); onClicked: root.subPage = "blocked" } }
                SettingsParts.CheckRow {
                    label: qsTr("Block calls with no caller ID")
                    checked: root.mt.blockAnonymousCaller === true
                    onToggled: on => root.setMt("blockAnonymousCaller", on)
                }
            }
            // Teams' "Delete Copilot activity history" (Teams 26304, measured
            // on winpc 2026-11-20; licensed users, ECS messaging.
            // enableCopilotDeleteHistorySetting): the note with "Learn how
            // to delete Copilot activity history" (12/16, the link inline,
            // wrapping at 433.4) and "Open Copilot activity history" (an
            // open glyph before it), both from ECS (your Microsoft account's
            // privacy page and Microsoft's article).
            SettingsParts.Card {
                id: copilotHistory
                visible: root.page === "privacy" && !root.subPage && !!window.copilotState.deleteHistory && !root.personal
                icon: "mo-copilot"; title: qsTr("Delete Copilot activity history")
                textWidth: 433.4
                subtitleFormat: Text.RichText
                subtitle: qsTr("You can delete your history in your Microsoft account.") + " <a href=\"learn\" style=\"color:" + root.th.brandForeground1 + ";text-decoration:none\">" + qsTr("Learn how to delete Copilot activity history") + "</a>"
                onLinkActivated: Backends.core.openExternal(window.copilotState.deleteHistoryLearnUrl)
                trailing: Component {
                    SettingsParts.Button {
                        icon: "open-20"
                        label: qsTr("Open Copilot activity history")
                        onClicked: Backends.core.openExternal(window.copilotState.deleteHistoryUrl)
                    }
                }
            }
            SettingsParts.Card {
                visible: root.page === "privacy" && !root.subPage && !root.personal
                icon: "clipboard-task-list-20"; title: qsTr("Surveys"); subtitle: qsTr("Participate in surveys from OST.")
                trailing: Component { SettingsParts.Toggle { on: root.prop("userEnableSurveysNotification", [], "true") !== "false"; accessibleName: qsTr("Surveys"); onToggled: v => root.setProp("userEnableSurveysNotification", "", v ? "true" : "false") } }
                // OST's opt-in for Teams' post-call "How was the call
                // quality?" and its network indicator's "Was this accurate?"
                // (off by default; kept on this device). Teams asks only
                // while Surveys is on, so this does too.
                SettingsParts.CheckRow {
                    id: cqfRow
                    readonly property bool surveysOn: root.prop("userEnableSurveysNotification", [], "true") !== "false"
                    property bool optedIn: Backends.settings.setting("callQualitySurvey") === "true"
                    label: qsTr("Ask me about call quality after calls")
                    sublabel: qsTr("OST asks after some calls, and the network indicator asks whether it was accurate. If a call had issues, or the indicator was wrong, Report a problem opens with the technical details (no one's name) for you to post as a public issue on GitHub.")
                    usable: surveysOn && !root.locked("callQualitySurvey")
                    checked: optedIn && surveysOn
                    onToggled: on => { Backends.settings.setSetting("callQualitySurvey", on ? "true" : "false"); optedIn = on }
                }
                SettingsParts.Managed { indent: 28; visible: root.locked("callQualitySurvey") }
            }
            SettingsParts.Card {
                visible: root.page === "privacy" && !root.subPage
                icon: "video-person-off-20"; title: qsTr("Turn off my camera and mic when my screen locks")
                subtitle: qsTr("If your screen locks due to inactivity while you're in a meeting, your camera, mic, and screensharing will automatically turn off. Restart OST to apply this setting.")
                trailing: Component { SettingsParts.Toggle { on: Backends.settings.setting("turnOffMediaOnDeviceLock") === "true"; accessibleName: qsTr("Turn off my camera and mic when my screen locks"); onToggled: v => { Backends.settings.setSetting("turnOffMediaOnDeviceLock", v ? "true" : "false"); on = v } } }
            }
            // Teams' "View Diagnostic Data" (settings-app FF/RF, measured on
            // winpc 2026-11-19): Manage opens Privacy › Diagnostic data
            // viewer.
            SettingsParts.Card {
                visible: root.page === "privacy" && !root.subPage && !root.personal
                icon: "data-area-20"; title: qsTr("View Diagnostic Data")
                trailing: Component { SettingsParts.Button { label: qsTr("Manage"); onClicked: root.subPage = "ddv" } }
            }
            // Teams' diagnostic data viewer (its trusted-UI page, measured
            // on winpc 2026-11-19): at 20, 21 in the pane, 790 wide. With
            // "Enable data viewing" on, OST streams the diagnostic data it
            // sends to the Diagnostic Data Viewer of the Windows device at
            // the connection string, as Teams does (api::ddv).
            Column {
                id: ddvPage
                visible: root.page === "privacy" && root.subPage === "ddv"
                x: 0; topPadding: 0
                width: 790
                spacing: 0
                readonly property var st: Backends.call.ddvJson ? JSON.parse(Backends.call.ddvJson) : ({})
                onVisibleChanged: if (visible) Backends.core.loadDdv()
                Text { width: parent.width; text: qsTr("View Diagnostic Data"); font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold; lineHeight: 22; lineHeightMode: Text.FixedHeight; color: root.th.text; Accessible.role: Accessible.Heading; Accessible.name: text }
                Item { width: 1; height: 15 }
                Text { width: parent.width; wrapMode: Text.Wrap; text: qsTr("To view diagnostic data associated with this app, connect to a Windows device running Diagnostic Data Viewer and enter the connection string below. The app will disconnect after 24 hours."); font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text }
                Item { width: 1; height: 8 }
                Text { width: parent.width; wrapMode: Text.Wrap; text: qsTr("Note: OST sends data to Diagnostic Data Viewer over HTTP only on this device (a connection string such as 127.0.0.1:7070). For a viewer on another device, enter an https:// address, or forward a port to it over SSH and connect to that port on 127.0.0.1."); font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text }
                Item { width: 1; height: 8 }
                Text {
                    text: qsTr("Learn More")
                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                    font.underline: ddvLink.hovered
                    color: root.th.brandForeground1
                    HoverHandler { id: ddvLink; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: Backends.core.openExternal("https://support.microsoft.com/office/using-the-diagnostic-data-viewer-with-office-cf761ce9-d805-4c60-a339-4e07f3182855") }
                    Accessible.role: Accessible.Link
                    Accessible.name: text
                }
                Item { width: 1; height: 15 }
                // The switch (Fluent's, in its 56 x 36 hit area) with its label.
                Item {
                    width: parent.width; height: 36
                    SettingsParts.Toggle {
                        x: 8; anchors.verticalCenter: parent.verticalCenter
                            on: ddvPage.st.enabled === true
                        usable: root.orgPolicy.feedback !== false
                        accessibleName: qsTr("Enable data viewing")
                        onToggled: v => Backends.core.setDdvEnabled(v)
                    }
                    Text { x: 56; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Enable data viewing"); font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold; lineHeight: 22; lineHeightMode: Text.FixedHeight; color: root.th.text }
                }
                SettingsParts.Managed { visible: root.orgPolicy.feedback === false }
                Item { visible: ddvPage.st.enabled === true; width: 1; height: 15 }
                Text {
                    visible: ddvPage.st.enabled === true
                    text: qsTr("Diagnostic data viewer connection string")
                    font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
                }
                Item { visible: ddvPage.st.enabled === true; width: 1; height: 8 }
                Row {
                    visible: ddvPage.st.enabled === true
                    spacing: 10
                    Rectangle {
                        width: 325; height: 31.33; radius: 4
                        color: root.th.pick("#F0F0F0", "#0A0A0A", "#000000")
                        border.color: root.th.highContrast ? "#FFFFFF" : "transparent"; border.width: 0.67
                        Rectangle { visible: ddvField.activeFocus; anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: 2; color: root.th.brand }
                        TextInput {
                            id: ddvField
                            x: 12; width: parent.width - 44; anchors.verticalCenter: parent.verticalCenter
                            text: ddvPage.st.connectionString || ""
                            font.family: root.th.font; font.pixelSize: 14; color: root.th.text; clip: true
                            selectByMouse: true
                            onAccepted: Backends.core.connectDdv(text.trim())
                            Accessible.role: Accessible.EditableText
                            Accessible.name: qsTr("Diagnostic data viewer connection string")
                        }
                        // After a try: Teams' CheckmarkCircleRegular (green)
                        // or ErrorCircleRegular (red) at the end.
                        FluentIcon {
                            visible: ddvPage.st.state === "connected" || ddvPage.st.state === "failed"
                            anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter
                            name: ddvPage.st.state === "connected" ? "checkmark-circle-20" : "error-circle-20"; size: 20
                            color: ddvPage.st.state === "connected" ? root.th.pick("#107C10", "#54B054", "#3FF23F") : root.th.pick("#BC2F32", "#E37D80", "#FFFF00")
                        }
                    }
                    SettingsParts.Button { primary: true; label: qsTr("Connect"); height: 32; onClicked: Backends.core.connectDdv(ddvField.text.trim()) }
                }
                Item { visible: ddvPage.st.enabled === true && !!ddvPage.st.state && ddvPage.st.state !== "idle"; width: 1; height: 8 }
                Text {
                    visible: ddvPage.st.enabled === true && !!ddvPage.st.state && ddvPage.st.state !== "idle"
                    width: 325; wrapMode: Text.Wrap
                    text: ddvPage.st.state === "connecting" ? qsTr("Attempting to establish connection...")
                        : ddvPage.st.state === "connected" ? qsTr("Connection established")
                        : qsTr("Couldn't connect. Double check the connection string is correct (this device's address, or an https:// address) and that Diagnostic Data Viewer is running on the device you're connecting to, then try again.")
                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                    color: ddvPage.st.state === "failed" ? root.th.pick("#BC2F32", "#E37D80", "#FFFF00") : root.th.text
                    Accessible.role: ddvPage.st.state === "failed" ? Accessible.AlertMessage : Accessible.StaticText
                    Accessible.name: text
                }
            }
            SettingsParts.Card {
                visible: root.page === "privacy" && !root.subPage
                icon: "data-area-20"; title: qsTr("Extended diagnostics data")
                subtitle: qsTr("Enable the application to store a larger duration of diagnostics data for debugging purposes.")
                trailing: Component { SettingsParts.Toggle { on: Backends.settings.setting("shouldPersistLogsIntoIDB") === "true"; usable: !root.locked("shouldPersistLogsIntoIDB"); accessibleName: qsTr("Extended diagnostics data"); onToggled: v => { Backends.settings.setSetting("shouldPersistLogsIntoIDB", v ? "true" : "false"); on = v } } }
                SettingsParts.Managed { visible: root.locked("shouldPersistLogsIntoIDB") }
            }
            SettingsParts.Card {
                visible: root.page === "privacy" && !root.subPage && !root.personal
                icon: "people-list-20"; title: qsTr("Identify me in attendance reports"); subtitle: qsTr("Let meeting or event organizer know your attendance information.")
                trailing: Component { SettingsParts.Toggle { on: root.prop("showInMeetingReport", [], "true") !== "false"; accessibleName: qsTr("Identify me in attendance reports"); onToggled: v => root.setProp("showInMeetingReport", "", v ? "true" : "false") } }
            }
            // Teams' E2EE card (settings-app m4, measured on winpc): its
            // switch is greyed when the tenant's encryption policy doesn't let
            // users choose (callingEndtoEndEncryptionEnabledType Disabled);
            // the choice is kept in the middle tier (useEndToEndEncryption).
            SettingsParts.Card {
                visible: root.page === "privacy" && !root.subPage && !root.personal
                icon: "call-20"; title: qsTr("End-to-end encrypted calls")
                subtitle: qsTr("One-on-one OST calls are end-to-end encrypted if both participants turn on this setting. Some features won't be available, including recording and transcription. %1").arg("<a href=\"https://go.microsoft.com/fwlink/?linkid=2174740\">" + qsTr("Learn more") + "</a>")
                onLinkActivated: l => Backends.core.openExternal(l)
                trailing: Component { SettingsParts.Toggle { on: root.mt.useEndToEndEncryption === true; usable: root.mt.e2eeAllowedByAdmin === true; accessibleName: qsTr("End-to-end encrypted calls"); onToggled: v => root.setMt("useEndToEndEncryption", v) } }
            }
            // Teams free's "Your profile": which of your addresses your
            // profile card shows (Manage profile).
            SettingsParts.Card {
                visible: root.page === "privacy" && !root.subPage && root.personal
                icon: "contact-card-20"; title: qsTr("Your profile")
                subtitle: qsTr("Manage what contact information people can see when they view your profile card.")
                trailing: Component { SettingsParts.Button { label: qsTr("Manage profile"); onClicked: root.subPage = "profile" } }
            }
            SettingsParts.Card {
                visible: root.page === "privacy" && !root.subPage
                icon: "image-sparkle-20"; title: qsTr("Optional connected experiences")
                subtitle: qsTr("Enhance your OST experience with cloud-backed services, including Giphy, URL Preview, and more.") + " <a href=\"https://go.microsoft.com/fwlink/?linkid=2295907\">" + qsTr("Learn More") + "</a><br><a href=\"https://privacy.microsoft.com/privacystatement\">" + qsTr("Microsoft Privacy Statement") + "</a>"
                onLinkActivated: l => Backends.core.openExternal(l)
                trailing: Component { SettingsParts.Toggle { on: root.prop("controllerConnectedServicesEnabled", [], "true") !== "false"; usable: !root.accountLocked("controllerConnectedServicesEnabled"); accessibleName: qsTr("Optional connected experiences"); onToggled: v => root.setProp("controllerConnectedServicesEnabled", "", v ? "true" : "false") } }
                SettingsParts.Managed { visible: root.accountLocked("controllerConnectedServicesEnabled") }
            }
            SettingsParts.Card {
                visible: root.page === "privacy" && !root.subPage && !root.personal
                icon: "mic-20"; title: qsTr("Keyboard shortcut to unmute"); subtitle: qsTr("Press and hold Ctrl + Spacebar to temporarily unmute your mic during a meeting.")
                trailing: Component { SettingsParts.Toggle { on: root.prop("enablePushToTalk", [], "true") !== "false"; accessibleName: qsTr("Keyboard shortcut to unmute"); onToggled: v => root.setProp("enablePushToTalk", "", v ? "true" : "false") } }
            }
            // Teams free's "Experiences that analyze your content" (the
            // middle tier's analyzecontentsettings; on unless turned off).
            SettingsParts.Card {
                visible: root.page === "privacy" && !root.subPage && root.personal
                icon: "document-search-20"; title: qsTr("Experiences that analyze your content")
                subtitle: qsTr("Allow Teams to analyze your content to help you create, communicate, and collaborate more effectively.") + " <a href=\"https://go.microsoft.com/fwlink/?LinkId=2379710\">" + qsTr("Learn More") + "</a>"
                onLinkActivated: l => Backends.core.openExternal(l)
                trailing: Component { SettingsParts.Toggle { on: root.pers.analyzeContent !== false; accessibleName: qsTr("Experiences that analyze your content"); onToggled: v => Backends.settings.changeSetting("personal", "analyzeContent", JSON.stringify({ on: v })) } }
            }
            // Privacy › Manage how people can find you: your name and each
            // address, searchable or not (turning one off asks first, as
            // Teams does: "Hide from search").
            Text {
                visible: root.page === "privacy" && root.subPage === "findMe"
                width: parent.width; wrapMode: Text.Wrap
                text: qsTr("Adjust your discoverability settings to control who can find you in Teams, and which contact details can be used.")
                font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
            }
            SettingsParts.Card {
                id: findMeCard
                visible: root.page === "privacy" && root.subPage === "findMe"
                readonly property var me: root.pers.me || ({})
                icon: "person-search-20"; title: qsTr("Your contact details")
                SettingsParts.SwitchRow {
                    label: findMeCard.me.displayName || Backends.core.userName
                    on: findMeCard.me.searchableByProfile !== false
                    onToggled: v => { if (v) Backends.settings.changeSetting("personal", "nameSearchable", JSON.stringify({ on: true })); else hideAsk.ask(qsTr("Are you sure you want to hide your name and contact details from search? This means people you haven't chatted with won't be able to find or message you in Teams."), "nameSearchable", {}) }
                }
                Repeater {
                    model: findMeCard.me.emails || []
                    SettingsParts.SwitchRow {
                        required property var modelData
                        label: modelData.address
                            on: !!modelData.searchable
                        onToggled: v => { if (v) Backends.settings.changeSetting("personal", "emailSearchable", JSON.stringify({ address: modelData.address, on: true })); else hideAsk.ask(qsTr("People will not be able to find you on Teams using %1").arg(modelData.address), "emailSearchable", { address: modelData.address }) }
                    }
                }
            }
            Text {
                visible: root.page === "privacy" && root.subPage === "findMe"
                text: qsTr("Discover more ways for people to find you and get in touch.") + " <a href=\"https://aka.ms/AAw0cm7\">" + qsTr("Learn more") + "</a>"
                textFormat: Text.StyledText; linkColor: root.th.brandForeground1
                onLinkActivated: l => Backends.core.openExternal(l)
                font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
                HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
            }
            ConfirmDialog {
                id: hideAsk
                property string what: ""
                property var extra: ({})
                function ask(text, kind, more) { body = text; what = kind; extra = more; open() }
                title: qsTr("Hide from search"); confirmText: qsTr("Confirm")
                onConfirmed: Backends.settings.changeSetting("personal", what, JSON.stringify(Object.assign({ on: false }, extra)))
                // (the switch shows the saved state again on Cancel)
                onCancelled: root.settingsChanged()
            }
            // Privacy › Your profile: each address Shown or Hidden on your
            // profile card (hiding asks first: "Hiding your email").
            Text {
                visible: root.page === "privacy" && root.subPage === "profile"
                width: parent.width; wrapMode: Text.Wrap
                text: qsTr("Your profile card shows other ways people can get in contact with you. To receive calendar invites, your email must be shown on your profile card.")
                font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
            }
            Repeater {
                model: root.page === "privacy" && root.subPage === "profile" ? ((root.pers.me || {}).emails || []) : []
                Item {
                    id: emailRow
                    required property var modelData
                    width: parent.width; height: 40
                    FluentIcon { x: 20; anchors.verticalCenter: parent.verticalCenter; name: "mail-20"; size: 20; color: root.th.text }
                    Text { x: 54; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: emailRow.modelData.address; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                    OutlineDropdown {
                        x: Math.max(300, Math.min(502, parent.width - width - 8)); anchors.verticalCenter: parent.verticalCenter
                        width: 172; height: 32; filled: true
                        options: [{ label: qsTr("Show") }, { label: qsTr("Hide") }]
                        current: emailRow.modelData.visible ? 0 : 1
                        accessibleName: emailRow.modelData.address
                        onPicked: i => {
                            if (i === 0) Backends.settings.changeSetting("personal", "emailVisible", JSON.stringify({ address: emailRow.modelData.address, on: true }))
                            else if (emailRow.modelData.visible) hideEmailAsk.ask(emailRow.modelData.address)
                        }
                    }
                }
            }
            Text {
                visible: root.page === "privacy" && root.subPage === "profile"
                width: parent.width; wrapMode: Text.Wrap
                text: qsTr("You may receive emails from Teams regardless of visibility settings.") + " <a href=\"https://aka.ms/AAw0cm7\">" + qsTr("Learn more") + "</a>"
                    + "<br><br>" + qsTr("Need to add, edit, or delete your contact details?") + " <a href=\"https://account.microsoft.com/profile\">" + qsTr("Visit your Microsoft account") + "</a>"
                textFormat: Text.StyledText; linkColor: root.th.brandForeground1
                onLinkActivated: l => Backends.core.openExternal(l)
                font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
                HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
            }
            ConfirmDialog {
                id: hideEmailAsk
                property string address: ""
                function ask(a) { address = a; open() }
                title: qsTr("Hiding your email"); confirmText: qsTr("Hide my email")
                body: qsTr("Are you sure you want to hide your email? You won't be able to receive calendar invites without an email address on your profile card.")
                onConfirmed: Backends.settings.changeSetting("personal", "emailVisible", JSON.stringify({ address: address, on: false }))
                onCancelled: root.settingsChanged()
            }

            // ---- People (a personal account; Teams desktop 26304):
            // Sync contacts and Blocked users, each with Manage ----
            SettingsParts.Card {
                visible: root.page === "people" && !root.subPage
                icon: "people-sync-20"; title: qsTr("Sync contacts"); subtitle: qsTr("Manage contact sync settings.")
                trailing: Component { SettingsParts.Button { label: qsTr("Manage"); onClicked: root.subPage = "tflSync" } }
            }
            SettingsParts.Card {
                visible: root.page === "people" && !root.subPage
                icon: "prohibited-20"; title: qsTr("Blocked users"); subtitle: qsTr("Blocked users won't be able to call you, message you, or see your presence in Teams.")
                trailing: Component { SettingsParts.Button { label: qsTr("Manage"); onClicked: root.subPage = "tflBlocked" } }
            }
            // People › Blocked users: the people you blocked, each with
            // Unblock (blocklist/manage remove).
            Text {
                visible: root.page === "people" && root.subPage === "tflBlocked"
                width: Math.min(parent.width, 700); wrapMode: Text.Wrap
                text: qsTr("Blocking a user prevents you from seeing their messages. They will still be able to see any content you send in a group with them, including messages, files.")
                    + "<br><br>" + ((root.pers.blocked || []).length ? "" : qsTr("When you block people, you'll see them listed below."))
                textFormat: Text.StyledText
                font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
            }
            Repeater {
                model: root.page === "people" && root.subPage === "tflBlocked" ? (root.pers.blocked || []) : []
                Item {
                    id: blockedRow
                    required property var modelData
                    width: parent.width; height: 48
                    Avatar { x: 0; anchors.verticalCenter: parent.verticalCenter; size: 32; name: blockedRow.modelData.name || blockedRow.modelData.mri }
                    Text { x: 44; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: blockedRow.modelData.name || blockedRow.modelData.mri; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                    SettingsParts.Button {
                        x: Math.min(parent.width, 700) - width; anchors.verticalCenter: parent.verticalCenter
                        label: qsTr("Unblock")
                        onClicked: Backends.settings.changeSetting("personal", "unblock", JSON.stringify({ mri: blockedRow.modelData.mri }))
                    }
                }
            }
            // People › Synced contacts (Teams for personal use, measured on
            // teams.live.com 2026-11-29, TASK-0386): "Choose where you'd
            // like to sync your contacts from." with Learn more; From your
            // mobile device (a 700 x 70 card with its chevron: the mobile
            // app's QR code) and each account you can sync from (Sync);
            // "Already synced" with each synced account (Remove); then how
            // turning sync off works and the end of Google and Skype sync.
            // Remove and Sync act at once, as in Teams.
            Item {
                id: syncPage
                visible: root.page === "people" && root.subPage === "tflSync"
                width: parent.width; height: visible ? syncCol.height + 10 : 0
                readonly property var syncs: root.pers.contactSyncs || []
                readonly property var unsynced: syncs.filter(a => !a.synced)
                readonly property var syncedList: syncs.filter(a => a.synced)
                Column {
                    id: syncCol
                    y: 10; width: Math.min(parent.width, 700)
                    spacing: 0
                    Text {
                        text: "<b>" + qsTr("Choose where you'd like to sync your contacts from.") + "</b> <a href=\"https://go.microsoft.com/fwlink/?linkid=2171816\"><b>" + qsTr("Learn more") + "</b></a>"
                        textFormat: Text.StyledText; linkColor: root.th.brandForeground1
                        onLinkActivated: l => Backends.core.openExternal(l)
                        font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
                        HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
                    }
                    Item { width: 1; height: 16 }
                    SyncSource {
                        mobile: true
                        title: qsTr("From your mobile device")
                        onAct: syncQr.open()
                    }
                    Repeater {
                        model: syncPage.unsynced
                        Column {
                            required property var modelData
                            width: syncCol.width
                            Item { width: 1; height: 17 }
                            SyncSource { title: qsTr("From Outlook"); account: parent.modelData.account || ""; action: qsTr("Sync"); onAct: root.contactSync(parent.modelData, true) }
                        }
                    }
                    Item { width: 1; height: 16; visible: syncPage.syncedList.length > 0 }
                    Text {
                        visible: syncPage.syncedList.length > 0
                        text: qsTr("Already synced"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
                    }
                    Repeater {
                        model: syncPage.syncedList
                        Column {
                            required property var modelData
                            width: syncCol.width
                            Item { width: 1; height: 16 }
                            SyncSource { title: qsTr("From Outlook"); account: parent.modelData.account || ""; action: qsTr("Remove"); onAct: root.contactSync(parent.modelData, false) }
                        }
                    }
                    Item { width: 1; height: 16 }
                    Text {
                        width: parent.width; wrapMode: Text.Wrap
                        text: qsTr("If you change your mind at any time, you can turn off contact syncing. All synced contacts will be removed except some synced phone contacts that are present on Teams.") + " <a href=\"https://go.microsoft.com/fwlink/?linkid=2115456\">" + qsTr("How can I export contacts?") + "</a>"
                        textFormat: Text.StyledText; linkColor: root.th.brandForeground1
                        onLinkActivated: l => Backends.core.openExternal(l)
                        font.family: root.th.font; font.pixelSize: 12; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
                        HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
                    }
                    Item { width: 1; height: 15 }
                    Text {
                        width: parent.width; wrapMode: Text.Wrap
                        text: qsTr("Contact sync from Google Contacts and Skype is no longer supported.") + " <a href=\"https://aka.ms/ContactSyncTeamsForLife\">" + qsTr("Learn more.") + "</a>"
                        textFormat: Text.StyledText; linkColor: root.th.brandForeground1
                        onLinkActivated: l => Backends.core.openExternal(l)
                        font.family: root.th.font; font.pixelSize: 12; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
                        HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
                    }
                }
                ContactSyncQrDialog { id: syncQr }
            }

            // ---- Plans and upgrades (a personal account; Teams desktop
            // 26304 and teams.live.com, 2026-11-28) ----
            PlansPage {
                visible: root.page === "plans"
                width: parent.width
                license: root.pers.license || ({})
                onUpgrade: Backends.core.openExternal(window.plansUrl)
                onVerify: Backends.settings.changeSetting("personal", "verify", "{}")
            }

            // ---- Teams Insider (a personal account): Join or Leave ----
            Item {
                id: insiderPage
                visible: root.page === "insider"
                width: parent.width; height: insiderCol.height + 40
                readonly property bool joined: root.pers.insider === true
                Column {
                    id: insiderCol
                    width: parent.width; y: 20
                    spacing: 0
                    Image { anchors.horizontalCenter: parent.horizontalCenter; width: 256; height: 256; sourceSize: Qt.size(256, 256); asynchronous: true
                        source: { Backends.core.emoticonsVersion; return Backends.core.picture("https://tflteams.public.onecdn.static.microsoft/evergreen-assets/illustrations/webp/256/eye-dev-l-standard-256x256.webp") } }
                    Item { width: 1; height: 14 }
                    Text { anchors.horizontalCenter: parent.horizontalCenter; text: insiderPage.joined ? qsTr("You're a Teams Insider") : qsTr("Get access to updates before everyone else"); font.family: root.th.font; font.pixelSize: 18; font.bold: true; lineHeight: 24; lineHeightMode: Text.FixedHeight; color: root.th.text }
                    Item { width: 1; height: 13 }
                    Text {
                        width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
                        text: qsTr("Join the Teams Insider program to get exclusive access to new features and updates before they reach the general public. You'll have the opportunity to give feedback and help shape the future of Teams.") + " <a href=\"https://go.microsoft.com/fwlink/?linkid=2249448\">" + qsTr("Learn more about Teams Insider") + "</a>"
                        textFormat: Text.StyledText; linkColor: root.th.brandForeground1
                        onLinkActivated: l => Backends.core.openExternal(l)
                        font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
                    }
                    Item { width: 1; height: 13 }
                    SettingsParts.Button {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: 136; primary: !insiderPage.joined
                        label: insiderPage.joined ? qsTr("Leave") : qsTr("Join")
                        onClicked: Backends.settings.changeSetting("personal", "insider", JSON.stringify({ on: !insiderPage.joined }))
                    }
                    Item { width: 1; height: 54 }
                    Text {
                        width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
                        text: qsTr("You can leave the Insider program at any time. Previews are provided \"as is\" , \"with all faults\" and \"as available\". Your use of this preview version is subject to the Microsoft Teams Insider Program") + " <a href=\"https://go.microsoft.com/fwlink/?linkid=2187514\">" + qsTr("Terms and Conditions.") + "</a>"
                        textFormat: Text.StyledText; linkColor: root.th.brandForeground1
                        onLinkActivated: l => Backends.core.openExternal(l)
                        font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.text
                    }
                }
            }

            // ---- Accessibility ----
            // Teams' Sign language mode (settings-app, measured on winpc
            // 2026-11-19): with it on, "I am a Signer" (with "Show my signer
            // status…" and Manage interpreters) or "I am a Sign Language
            // Interpreter", kept in the callAccessibilitySettings property
            // (signLanguageModeSelection, showSignerIdentificationToOthers,
            // selectedDHHInterpreters) and acted on in meetings.
            SettingsParts.Card {
                id: signCard
                visible: root.page === "accessibility" && !root.subPage
                readonly property bool on: root.prop("callAccessibilitySettings", ["accessibilityModeEnabledV2"], false) === true
                readonly property bool signer: root.prop("callAccessibilitySettings", ["signLanguageModeSelection"], "SIGNER") !== "INTERPRETER"
                icon: "hand-wave-20"; title: qsTr("Sign language mode"); subtitle: qsTr("Enable features that provide an enhanced experience for sign language users.")
                bodyGap: 30.3
                trailing: Component { SettingsParts.Toggle { on: signCard.on; accessibleName: qsTr("Sign language mode"); onToggled: v => root.setProp("callAccessibilitySettings", "accessibilityModeEnabledV2", v) } }
                SettingsParts.RadioRow {
                    visible: signCard.on
                    height: 46
                    label: qsTr("I am a Signer")
                    sublabel: qsTr("I am a Deaf/Hard-of-hearing meeting participant who uses sign language to communicate.")
                    checked: signCard.signer
                    onPicked: root.setProp("callAccessibilitySettings", "signLanguageModeSelection", "SIGNER")
                }
                Item {
                    visible: signCard.on
                    width: parent.width; height: 42
                    SettingsParts.CheckRow {
                        x: 49; width: parent.width - 49; rowHeight: 32
                        label: qsTr("Show my signer status to others using Sign language mode")
                        usable: signCard.signer
                        checked: root.prop("callAccessibilitySettings", ["showSignerIdentificationToOthers"], true) !== false
                        onToggled: v => root.setProp("callAccessibilitySettings", "showSignerIdentificationToOthers", v)
                    }
                }
                Item {
                    visible: signCard.on
                    width: parent.width; height: 37
                    SettingsParts.Button { x: 28; label: qsTr("Manage interpreters"); enabled: signCard.signer; opacity: enabled ? 1 : 0.4; onClicked: root.subPage = "interpreters" }
                }
                SettingsParts.RadioRow {
                    visible: signCard.on
                    label: qsTr("I am a Sign Language Interpreter")
                    sublabel: qsTr("I provide sign language interpretation for Deaf/Hard-of-hearing meeting participants.")
                    checked: !signCard.signer
                    onPicked: root.setProp("callAccessibilitySettings", "signLanguageModeSelection", "INTERPRETER")
                }
            }
            // Teams' Manage interpreters page: the people you sign with, in
            // selectedDHHInterpreters (MRIs), each with Remove as signer.
            Column {
                id: interpretersPage
                visible: root.page === "accessibility" && root.subPage === "interpreters"
                width: 600
                readonly property var mris: { const v = root.prop("callAccessibilitySettings", ["selectedDHHInterpreters"], []); return Array.isArray(v) ? v : [] }
                readonly property var names: Backends.core.peopleNamesJson ? JSON.parse(Backends.core.peopleNamesJson) : ({})
                onVisibleChanged: if (visible && mris.length) Backends.core.resolveNames(JSON.stringify(mris))
                function save(list) { root.setProp("callAccessibilitySettings", "selectedDHHInterpreters", list) }
                Text { height: 26; text: qsTr("Add someone as an interpreter"); font.family: root.th.font; font.pixelSize: 18; font.weight: Font.Bold; lineHeight: 26; lineHeightMode: Text.FixedHeight; color: root.th.text; Accessible.role: Accessible.Heading; Accessible.name: text }
                Item { width: 1; height: 10 }
                Text { height: 17; text: qsTr("Please choose the interpreters for your meetings."); font.family: root.th.font; font.pointSize: 8.75 /* Teams: 11.67 px */; color: root.th.text }
                Item { width: 1; height: 9.3 }
                VoicemailTransferPicker {
                    width: 600
                    placeholder: qsTr("Add someone as an interpreter")
                    accessibleName: qsTr("Type a name or email address to add someone as an interpreter")
                    phoneSuggestions: false
                    exclude: interpretersPage.mris
                    people: { const v = Backends.chat.newChatPeopleJson ? JSON.parse(Backends.chat.newChatPeopleJson) : ({}); return v.items || [] }
                    peopleQuery: { const v = Backends.chat.newChatPeopleJson ? JSON.parse(Backends.chat.newChatPeopleJson) : ({}); return v.query || "" }
                    onSearch: q => Backends.chat.newChatPeople(q)
                    onPicked: (mri, oid, name) => { if (interpretersPage.mris.indexOf(mri) < 0) interpretersPage.save(interpretersPage.mris.concat([mri])) }
                }
                Repeater {
                    model: interpretersPage.mris
                    Item {
                        id: irow
                        required property string modelData
                        width: 600; height: 48
                        readonly property string name: interpretersPage.names[modelData] || ""
                        Avatar { x: 12; anchors.verticalCenter: parent.verticalCenter; size: 32; name: irow.name || "?"; photoId: irow.modelData.replace(/^8:orgid:/, "") }
                        Text { x: 52; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 100; elide: Text.ElideRight; textFormat: Text.PlainText; text: irow.name || irow.modelData; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                        Rectangle {
                            id: irm
                            anchors.right: parent.right; anchors.rightMargin: 7; anchors.verticalCenter: parent.verticalCenter
                            width: 32; height: 32; radius: 4
                            color: irmHover.hovered ? root.th.menuHover : "transparent"
                            FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(irm, root.th.textStrong) }
                            HoverHandler { id: irmHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: interpretersPage.save(interpretersPage.mris.filter(m => m !== irow.modelData)) }
                            ToolTip {
                                visible: irmHover.hovered; delay: 500
                                y: -height - 4; padding: 8
                                background: FluentSurface { depth: 16; radius: 4 }
                                contentItem: Text { text: qsTr("Remove as signer"); font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text }
                            }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Remove %1 from signers list").arg(irow.name || irow.modelData)
                        }
                    }
                }
            }
            SettingsParts.Card {
                visible: root.page === "accessibility" && !root.subPage && !root.personal
                icon: "closed-caption-20"; title: qsTr("Captions and transcripts")
                SettingsParts.SwitchRow {
                    label: qsTr("Always show captions in my calls and meetings")
                    on: root.prop("callAccessibilitySettings", ["startCaptionsAutomatically"], false) === true
                    onToggled: v => root.setProp("callAccessibilitySettings", "startCaptionsAutomatically", v)
                }
                SettingsParts.SwitchRow {
                    label: qsTr("Automatically identify me in live captions and live transcripts")
                    on: root.mt.enableSpeakerAttribution !== false
                    onToggled: v => root.setMt("enableSpeakerAttribution", v)
                }
                SettingsParts.SwitchRow {
                    label: qsTr("Filter out profane words in live captions")
                    on: root.prop("callAccessibilitySettings", ["profanityFilterEnabled"], false) === true
                    onToggled: v => root.setProp("callAccessibilitySettings", "profanityFilterEnabled", v)
                }
            }
            // Teams' Muted notification (clientPreferences meeting.mutedDialogs,
            // on this device): the same setting as the call's Accessibility
            // pane, so a call in progress follows it at once.
            SettingsParts.Card {
                visible: root.page === "accessibility" && !root.subPage
                icon: "mic-off-20"; title: qsTr("Muted notification")
                subtitle: qsTr("Show the 'You're muted' notification when audio is detected while your microphone is off.")
                trailing: Component { SettingsParts.Toggle { on: Backends.settings.setting("showMutedNotice") !== "false"; accessibleName: qsTr("Muted notification"); onToggled: v => { Backends.settings.setSetting("showMutedNotice", v ? "true" : "false"); on = v; if (callWindow) callWindow.showMutedNotice = v } } }
            }
            // Teams' "Turn on single pointer controls" (measured on winpc
            // 2026-11-16, after Muted notification; clientPreferences
            // SimpleCollabPreferences.enableSinglePointReordering, on this
            // device): the chat list's item and section menus then offer
            // Start reordering (ChatList.reorderMode).
            SettingsParts.Card {
                visible: root.page === "accessibility" && !root.subPage
                icon: "hand-point-20"; title: qsTr("Turn on single pointer controls")
                subtitle: qsTr("Available: Start reordering, an alternate to drag and drop in the chats and channels list.")
                trailing: Component { SettingsParts.Toggle { on: Backends.settings.setting("singlePointReordering") === "true"; accessibleName: qsTr("Turn on single pointer controls"); onToggled: v => { Backends.settings.setSetting("singlePointReordering", v ? "true" : "false"); on = v; window.singlePointReordering = v } } }
            }
            // Teams' Teletypewriter (TTY) mode (measured on winpc 2026-11-16:
            // the last card, 93.3 tall, Teams' accessibility glyph, the
            // subtitle on two 16 px lines). Kept on this device (Teams'
            // TTY local storage); the call's audio takes it as the next
            // call starts (apm::set_tty_mode), and after a change Teams
            // shows "Changes will be applied for your next call" with its
            // info glyph under the header (and announces it).
            SettingsParts.Card {
                id: ttyCard
                visible: root.page === "accessibility" && !root.subPage && !root.personal
                property bool changed: false
                icon: "accessibility-20"; title: qsTr("Teletypewriter (TTY) mode")
                subtitle: qsTr("Use the TTY mode to communicate using text over the phone. For this to work, you’ll need to connect a TTY device.")
                trailing: Component { SettingsParts.Toggle { on: Backends.settings.setting("ttyMode") === "true"; accessibleName: qsTr("Teletypewriter (TTY) mode"); onToggled: v => { Backends.settings.setSetting("ttyMode", v ? "true" : "false"); on = v; ttyCard.changed = true } } }
                // Measured on winpc 2026-11-17: the glyph 8 left of the
                // text column, 16 under the subtitle; the text 10 after it;
                // the card 129.3 tall then.
                Row {
                    visible: ttyCard.changed
                    x: -8
                    spacing: 10
                    FluentIcon { name: "info-20"; size: 20; color: root.th.text }
                    Text {
                        height: 20; verticalAlignment: Text.AlignVCenter
                        text: qsTr("Changes will be applied for your next call")
                        font.family: root.th.font; font.pixelSize: 14
                        color: root.th.text
                        Accessible.role: Accessible.AlertMessage
                        Accessible.name: text
                    }
                }
            }

            // ---- Devices: Audio (Teams' Settings ▸ Devices, measured on
            // winpc 2026-11-14) ----
            // "Audio" (14/700) over the "Audio settings" card: Speaker and
            // Microphone (292.7 px dropdowns), Automatically adjust mic
            // sensitivity, a divider, Noise suppression with its two
            // choices (Voice isolation needs Microsoft's voice profile, so
            // Teams shows it disabled), a divider and Secondary Ringer.
            // "Make a test call" places Teams' test call
            // (call-and-meeting-window.md §12a), and Spatial audio follows
            // (calling::spatial). Teams' headset button rows (calling::
            // hid_telephony) sit between the test call and Noise suppression.
            Text {
                visible: root.page === "devices" && !root.subPage
                width: parent.width; height: 44
                verticalAlignment: Text.AlignVCenter
                text: qsTr("Audio")
                font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Bold
                color: root.th.text
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            SettingsParts.Card {
                id: devices
                visible: root.page === "devices" && !root.subPage
                icon: "speaker-settings-20"; title: qsTr("Audio settings")
                readonly property var list: root.page === "devices" ? JSON.parse(Backends.call.audioDevices()) : { inputs: [], outputs: [] }
                property bool noise: root.local("noiseSuppression", "on") !== "off"
                SettingsParts.SubHeading { text: qsTr("Speaker", "calling:kp3u3qpn") }
                SettingsParts.Gap { size: 10.7 }
                OutlineDropdown {
                    width: 292.7; height: 30
                    readonly property var values: ["default"].concat(devices.list.outputs)
                    options: values.map(v => ({ label: v === "default" ? qsTr("Default") : v }))
                    current: Math.max(0, values.indexOf(root.local("speakerDevice", "default")))
                    accessibleName: qsTr("Speaker", "calling:kp3u3qpn")
                    onPicked: i => Backends.settings.setSetting("speakerDevice", values[i])
                }
                SettingsParts.Gap { size: 30.7 }
                SettingsParts.SubHeading { text: qsTr("Microphone") }
                SettingsParts.Gap { size: 10.7 }
                OutlineDropdown {
                    width: 292.7; height: 30
                    readonly property var values: ["default"].concat(devices.list.inputs)
                    options: values.map(v => ({ label: v === "default" ? qsTr("Default") : v }))
                    current: Math.max(0, values.indexOf(root.local("micDevice", "default")))
                    accessibleName: qsTr("Microphone")
                    onPicked: i => Backends.settings.setSetting("micDevice", values[i])
                }
                SettingsParts.Gap { size: 22 }
                SettingsParts.SwitchRow {
                    id: agcRow
                    label: qsTr("Automatically adjust mic sensitivity")
                    on: root.local("autoGainControl", "on") !== "off"
                    onToggled: v => { Backends.settings.setSetting("autoGainControl", v ? "on" : "off"); agcRow.on = v }
                }
                // Teams' "Make a test call" (start-echo-bot-call, measured
                // on winpc 2026-11-16): an outlined button with its glyph,
                // 30 under the row above and 30 over the divider, 12 left
                // of the card's text. It places Teams' test call.
                SettingsParts.Gap { size: 30 }
                SettingsParts.Button {
                    x: -12
                    icon: "test-call-20"
                    label: qsTr("Make a test call")
                    enabled: Backends.call.callState === "" || Backends.call.callState === "ended"
                    onClicked: Backends.call.makeTestCall()
                }
                SettingsParts.Gap { size: 30 }
                Rectangle { x: -44.3; width: devices.width - 25.4; height: root.th.tableBorder; color: root.th.pick("#F0F0F0", "#3D3D3D", "#000000") }
                // Teams' headset call controls (HID telephony; measured on
                // winpc 2026-11-17): "Audio device button controls" with
                // its headset glyph, 30.6 under the divider, and "Transfer
                // controls to this app" (disabled, with Teams' tooltip,
                // while this OST already answers the buttons; another OST
                // may hold them), then "Sync audio device buttons when in
                // use on this app" 30 under it, its switch centred on its
                // two lines, 30 over the next divider. The switch is Teams'
                // audioDeviceSyncEnabled, kept on this device (on unless
                // turned off): off, the headset's call buttons do nothing
                // and its lights stay as they are; the Teams button still
                // works.
                SettingsParts.Gap { size: 30.6 }
                Item {
                    id: hidRow
                    property var status: ({})
                    function refresh() { try { status = JSON.parse(Backends.call.headsetStatus()) } catch (e) { status = {} } }
                    Component.onCompleted: refresh()
                    Timer { running: devices.visible; interval: 1000; repeat: true; onTriggered: hidRow.refresh() }
                    readonly property bool hasControl: !!status.has_control
                    // (As tall as its text when it wraps, so the next row
                    // never draws over it, TASK-0669.)
                    width: parent.width; height: Math.max(36, hidText.implicitHeight)
                    FluentIcon { x: -38; y: 8; name: "headset-20"; size: 20; color: root.th.text }
                    Column {
                        id: hidText
                        width: parent.width - transferBtn.width - 28 - 24
                        Text { width: parent.width; text: qsTr("Audio device button controls"); wrapMode: Text.Wrap; font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text }
                        Text { width: parent.width; text: qsTr("Choose whether this OST app responds to buttons on connected audio devices."); wrapMode: Text.Wrap; font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.textSecondary }
                        // A headset OST can't read (TASK-0851): why, and the
                        // fix (the log says it too).
                        Text {
                            visible: !!hidRow.status.unreadable
                            width: parent.width; topPadding: visible ? 6 : 0
                            textFormat: Text.PlainText; wrapMode: Text.Wrap
                            text: !hidRow.status.unreadable ? ""
                                : hidRow.status.unreadable_why === "flatpak"
                                ? qsTr("OST can't reach the buttons of %1: the Flatpak needs the device permission (flatpak override --user --device=all io.github.RandyNorthrup.ost) and OST's headset rule on this computer (packaging/install-hid-uaccess.sh in the release download). Then plug the headset in again.").arg(hidRow.status.unreadable)
                                : qsTr("OST can't read the buttons of %1: it needs access to the headset's device. The .deb, .rpm and AUR packages give it; with the AppImage, run packaging/install-hid-uaccess.sh from the release download. Then plug the headset in again.").arg(hidRow.status.unreadable)
                            font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
                            color: root.th.text
                            Accessible.role: Accessible.StaticText
                            Accessible.name: text
                        }
                    }
                    Rectangle {
                        id: transferBtn
                        readonly property bool usable: !hidRow.hasControl
                        anchors.right: parent.right; anchors.rightMargin: 28
                        y: 2.4; width: transferText.implicitWidth + 25.4; height: 31.3; radius: 4
                        color: !usable ? root.th.bgDisabled : tbh.pressed ? root.th.menuHover : tbHover.hovered ? root.th.pick("#F5F5F5", "#3D3D3D", "#1AEBFF") : root.th.surface
                        border.color: !usable ? root.th.pick("#E0E0E0", "#424242", "#3FF23F") : root.th.pick("#D1D1D1", "#5C5C5C", "#FFFFFF"); border.width: 0.67
                        Text { id: transferText; anchors.centerIn: parent; text: qsTr("Transfer controls to this app"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: transferBtn.usable ? root.th.onFill(transferBtn, root.th.text) : root.th.disabled }
                        HoverHandler { id: tbHover; cursorShape: transferBtn.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
                        TapHandler { id: tbh; enabled: transferBtn.usable; onTapped: { Backends.call.headsetTakeControl(); hidRow.refresh() } }
                        ArrowTip { visible: tbHover.hovered && !transferBtn.usable; tipText: qsTr("This app already responds to buttons on your audio device.") }
                        Accessible.role: Accessible.Button
                        Accessible.name: transferBtn.usable ? qsTr("Transfer controls to this app") : qsTr("This app already responds to buttons on your audio device.")
                    }
                }
                SettingsParts.Gap { size: 22 }
                SettingsParts.SwitchRow {
                    id: syncRow
                    label: qsTr("Sync audio device buttons when in use on this app")
                    sublabel: qsTr("The Teams buttons will always work when this app is in use. (Recommended)")
                    centred: true
                    on: root.local("audioDeviceSyncEnabled", "true") !== "false"
                    onToggled: v => { Backends.settings.setSetting("audioDeviceSyncEnabled", v ? "true" : "false"); syncRow.on = v }
                }
                SettingsParts.Gap { size: 23 }
                Rectangle { x: -44.3; width: devices.width - 25.4; height: root.th.tableBorder; color: root.th.pick("#F0F0F0", "#3D3D3D", "#000000") }
                // Noise suppression: its title 38.7 under the divider (winpc 2026-11-17).
                SettingsParts.Gap { size: 30 }
                SettingsParts.SwitchRow {
                    label: qsTr("Noise suppression")
                    on: devices.noise
                    onToggled: v => { devices.noise = v; Backends.call.setNoiseSuppression(v) }
                }
                // Teams' choice (358966 re): Voice isolation needs a voice
                // profile (Recognition); the choice is kept on the device
                // (noiseSuppressionMode Pns / Auto) and acted on by OST's
                // own isolator (calling::voice_isolation, TASK-0181).
                readonly property var vi: Backends.call.voiceIsolationJson ? JSON.parse(Backends.call.voiceIsolationJson) : ({})
                readonly property bool isolation: vi.profile === true && vi.mode === "Pns"
                SettingsParts.RadioRow {
                    label: qsTr("Background noise only")
                    sublabel: "Enable this to enhance your microphone audio quality by removing background noise."
                    checked: !devices.isolation
                    usable: devices.noise
                    onPicked: { Backends.settings.setSetting("noiseSuppressionMode", "Auto"); Backends.core.applyVoiceIsolation() }
                }
                SettingsParts.Gap { size: 4 }
                SettingsParts.RadioRow {
                    label: qsTr("Voice isolation")
                    sublabel: qsTr("Isolate your voice from background noise and other voices while speaking. Only your voice will be audible.")
                    checked: devices.isolation
                    usable: devices.noise && devices.vi.profile === true
                    onPicked: { Backends.settings.setSetting("noiseSuppressionMode", "Pns"); Backends.core.applyVoiceIsolation() }
                }
                SettingsParts.Gap { size: 24 }
                Rectangle { x: -44.3; width: devices.width - 25.4; height: root.th.tableBorder; color: root.th.pick("#F0F0F0", "#3D3D3D", "#000000") }
                // Teams' Spatial audio (measured on winpc 2026-11-14: 30.7
                // under the divider, the switch centred on the title and its
                // two lines, 30 over the next divider). Off unless turned on
                // (enableSpatialAudioDefaultOn is off); shown Off and
                // disabled when the speaker can't play it (not stereo, or
                // Bluetooth) or in a 1:1 call, as Teams' SpatialAudioContainer.
                // Kept on this device (Teams' spatialAudioEnabled).
                SettingsParts.Gap { size: 22.7 }
                // Its glyph (Fluent's person-sound-spatial, Teams'
                // SpatialAudioIcon) sits in the card's icon column, centred
                // on the text (winpc 2026-11-17).
                Item {
                    width: parent.width; height: spatialRow.height
                    FluentIcon {
                        x: -38; y: 8 + (spatialRow.height - 15 - 20) / 2
                        name: "person-sound-spatial-20"; size: 20
                        color: root.th.text
                    }
                    SettingsParts.SwitchRow {
                        id: spatialRow
                        readonly property bool capable: root.page === "devices" && Backends.call.spatialAudioCapable()
                        readonly property bool inOneToOne: Backends.call.callState === "connected" && !(callWindow && callWindow.meeting)
                        label: qsTr("Spatial audio")
                        sublabel: qsTr("Voices will sound like they're coming from where each person is positioned on your screen. Not yet available with wireless headphones. ") + qsTr("Available with Together mode, Gallery and Speaker view.")
                        link: qsTr("Learn more")
                        centred: true
                        rowHeight: 36
                        usable: capable && !inOneToOne
                        on: usable && root.local("spatialAudio", "false") === "true"
                        onToggled: v => { Backends.settings.setSetting("spatialAudio", v ? "true" : "false"); on = v }
                        onLinkActivated: Backends.core.openExternal("https://support.microsoft.com/en-us/office/spatial-audio-in-teams-meetings-547b5f81-1825-4ee1-a1cf-f02e12db4fdb")
                    }
                }
                SettingsParts.Gap { size: 22.6 }
                Rectangle { x: -44.3; width: devices.width - 25.4; height: root.th.tableBorder; color: root.th.pick("#F0F0F0", "#3D3D3D", "#000000") }
                SettingsParts.Gap { size: 30 }
                SettingsParts.SubHeading { text: qsTr("Secondary Ringer") }
                SettingsParts.Gap { size: 16.7 }
                OutlineDropdown {
                    width: 292.7; height: 30
                    readonly property var values: ["none"].concat(devices.list.outputs)
                    options: values.map(v => ({ label: v === "none" ? qsTr("None") : v }))
                    current: Math.max(0, values.indexOf(root.local("secondaryRinger", "none")))
                    accessibleName: qsTr("Secondary Ringer")
                    onPicked: i => Backends.settings.setSetting("secondaryRinger", values[i])
                }
                SettingsParts.Gap { size: 8 }
            }

            // Teams' Video section (Settings ▸ Devices, measured on winpc
            // 2026-11-14): "Video" (14/700, 44 high) over the "Video
            // settings" card: your preview (640 x 360 from 44.7 in) with a
            // 24 px rgba(0,0,0,0.5) bar ("Preview", 12/600 white; with
            // Green Screen on, "What is your background color?" and a 14 px
            // swatch in a 22 px white frame at its right — pressing it
            // turns the preview into an eyedropper: click your backdrop),
            // Camera, Green Screen, Mirror my video, Adjust brightness, Soft
            // focus and Denoising (a temporal filter on the camera,
            // ost_vfx::Denoiser; on by default, kept on this device), with
            // "Automatically adjust camera controls" and "Open camera
            // settings" under Camera (the camera's V4L2
            // controls, calling::camera_controls). Super resolution is
            // TASK-0139's.
            Text {
                visible: root.page === "devices" && !root.subPage
                width: parent.width; height: 44
                verticalAlignment: Text.AlignVCenter
                text: qsTr("Video")
                font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Bold
                color: root.th.text
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            SettingsParts.Card {
                id: videoCard
                visible: root.page === "devices" && !root.subPage
                icon: "video-20"; title: qsTr("Video settings")
                readonly property bool showing: visible && root.visible
                /// Green Screen is on and the policy offers it (TASK-0721).
                readonly property bool greenScreen: videoEffects.greenScreen && videoEffects.greenScreenShown
                property bool previewing: false
                property bool picking: false
                property var cameras: []
                /// The camera that opens (its preview and controls): "" while
                /// the chosen one is missing, so no other camera is touched.
                property string currentCamera: ""
                /// Why there's no camera when the desktop's privacy
                /// settings block it (and where to allow it), else "".
                property string blocked: ""
                /// Teams' switch: your choice, else the camera's own state.
                function autoCamera() {
                    const chosen = root.local("autoCameraControls", "")
                    if (chosen !== "") return chosen === "true"
                    return currentCamera !== "" && Backends.call.cameraAutoControls(currentCamera) === "true"
                }
                onShowingChanged: {
                    if (showing) {
                        const d = JSON.parse(Backends.call.videoDevices())
                        cameras = d.devices || []
                        currentCamera = d.opens || ""
                        videoCard.blocked = videoCard.cameras.length ? "" : d.blocked || ""
                        previewing = Backends.call.callState !== "connected" && cameras.length > 0 && Backends.call.setCameraPreview(true)
                    } else {
                        if (picking) { picking = false; Backends.core.setGreenScreenPicking(false) }
                        if (previewing) { previewing = false; Backends.call.setCameraPreview(false) }
                    }
                }
                // A call takes the camera (Make a test call starts one from
                // this page, camera on): the preview lets go of it, and
                // comes back once the call is over.
                Connections {
                    target: Backends.call
                    function onCallStateChanged() {
                        const inCall = Backends.call.callState !== "" && Backends.call.callState !== "ended"
                        if (inCall && videoCard.previewing) { videoCard.previewing = false; Backends.call.setCameraPreview(false) }
                        else if (Backends.call.callState === "" && videoCard.showing && !videoCard.previewing && videoCard.cameras.length > 0)
                            videoCard.previewing = Backends.call.setCameraPreview(true)
                    }
                }
                // No camera yet (the camera portal still asking, or none
                // plugged in, or the desktop's privacy settings blocking
                // it, which a look asks about again every few seconds):
                // look again each second while shown.
                Timer {
                    interval: 1000; repeat: true
                    running: videoCard.showing && videoCard.cameras.length === 0
                    onTriggered: {
                        const d = JSON.parse(Backends.call.videoDevices())
                        videoCard.blocked = (d.devices || []).length ? "" : d.blocked || ""
                        if (!(d.devices || []).length) return
                        videoCard.cameras = d.devices
                        videoCard.currentCamera = d.opens || ""
                        videoCard.previewing = Backends.call.callState !== "connected" && Backends.call.setCameraPreview(true)
                    }
                }
                // A camera plugged in or removed while the page shows: the
                // list follows (Teams' device settings follow the browser's
                // devicechange). The preview stays on the chosen camera:
                // when it stopped (unplugged) it is opened again once that
                // camera is back, never another one in its place.
                Timer {
                    interval: 2000; repeat: true
                    running: videoCard.showing && videoCard.cameras.length > 0
                    onTriggered: {
                        const d = JSON.parse(Backends.call.videoDevices())
                        const list = d.devices || []
                        if (JSON.stringify(list) !== JSON.stringify(videoCard.cameras) || (d.opens || "") !== videoCard.currentCamera) {
                            videoCard.cameras = list
                            videoCard.currentCamera = d.opens || ""
                        }
                        // (A call being set up or under way has the camera.)
                        if ((Backends.call.callState !== "" && Backends.call.callState !== "ended") || !list.length) return
                        if (videoCard.previewing && !Backends.call.cameraPreviewRunning()) {
                            videoCard.previewing = false
                            Backends.call.setCameraPreview(false)
                        }
                        if (!videoCard.previewing && (d.opens || "") !== "" && !Backends.call.cameraPreviewRunning())
                            videoCard.previewing = Backends.call.setCameraPreview(true)
                    }
                }
                // Green Screen's detected backdrop until you pick one.
                Timer {
                    interval: 500; repeat: true
                    running: videoCard.showing && videoCard.greenScreen && videoEffects.greenScreenColor === ""
                    onTriggered: { const c = Backends.core.greenScreenDetected(); if (c) videoEffects.detectedColor = c }
                }
                Item {
                    x: -12.3; width: 640; height: 360 + 30
                    Rectangle {
                        id: devicePreview
                        width: 640; height: 360
                        color: root.th.stage
                        clip: true
                        VideoFrame {
                            id: deviceFrame
                            anchors.fill: parent
                            visible: hasFrame
                            source: videoCard.showing && (videoCard.previewing || Backends.call.callState === "connected") ? "self" : ""
                            transform: Scale { origin.x: deviceFrame.width / 2; xScale: videoEffects.mirror ? -1 : 1 }
                        }
                        // The eyedropper (Teams' picker cursor, hotspot 2,19)
                        // while picking.
                        Image {
                            visible: videoCard.picking && pickHover.hovered
                            x: pickHover.point.position.x - 2; y: pickHover.point.position.y - 19
                            width: 24; height: 24; sourceSize: Qt.size(48, 48)
                            source: "../assets/icons/eyedropper-cursor.svg"
                            z: 2
                        }
                        HoverHandler { id: pickHover; enabled: videoCard.picking; cursorShape: videoCard.picking ? Qt.BlankCursor : Qt.ArrowCursor }
                        TapHandler {
                            enabled: videoCard.picking
                            onTapped: ev => {
                                // The point in the picture's own coordinates: the
                                // frame's transforms (Mirror my video, and the
                                // right-to-left layout's counter-mirror) included; the frame fills the preview.
                                const p = devicePreview.mapToItem(deviceFrame, ev.position.x, ev.position.y)
                                const c = Backends.core.previewColorAt(p.x / devicePreview.width, p.y / devicePreview.height)
                                if (c) videoEffects.setGreenScreenColor(c)
                                videoCard.picking = false
                                Backends.core.setGreenScreenPicking(false)
                            }
                        }
                        Rectangle {
                            id: hcFill7
                            anchors.bottom: parent.bottom
                            width: parent.width; height: 24
                            color: Qt.rgba(0, 0, 0, 0.5)
                            Text {
                                anchors.centerIn: parent
                                text: videoCard.greenScreen ? qsTr("What is your background color?") : qsTr("Preview")
                                font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold
                                color: root.th.onFill(hcFill7, "white")
                            }
                            Rectangle {
                                visible: videoCard.greenScreen
                                x: parent.width - 23; y: 1; width: 22; height: 22; radius: 5
                                color: "transparent"; border.color: "white"; border.width: 2
                                Rectangle {
                                    anchors.centerIn: parent
                                    width: 14; height: 14; radius: 3
                                    color: videoCard.picking ? root.th.pick("#F5F5F5", "#3D3D3D", "#000000") : (videoEffects.greenScreenColor || videoEffects.detectedColor || root.th.hc("#FFFFFF", "#000000"))
                                    border.color: root.th.stroke; border.width: 0.67
                                }
                                HoverHandler { id: swatchHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler {
                                    onTapped: {
                                        videoCard.picking = !videoCard.picking
                                        Backends.core.setGreenScreenPicking(videoCard.picking)
                                    }
                                }
                                ToolTip.visible: swatchHover.hovered
                                ToolTip.text: qsTr("Select a color")
                                Accessible.role: Accessible.Button
                                Accessible.name: qsTr("Select a color")
                            }
                        }
                    }
                }
                SettingsParts.SubHeading { text: qsTr("Camera") }
                SettingsParts.Gap { size: 10.7 }
                // Blocked by the desktop's privacy settings: said as such
                // (not as no camera), with where to allow it and Teams'
                // "Open privacy settings" where the desktop has that page.
                // The cameras come back on their own once it's allowed.
                // (SettingsParts' plain 14 px text, which wraps.)
                SettingsParts.SubHeading {
                    visible: videoCard.blocked !== ""
                    width: 600
                    text: videoCard.blocked
                    textFormat: Text.PlainText
                    Accessible.role: Accessible.StaticText
                    Accessible.name: text
                }
                SettingsParts.Gap { visible: videoCard.blocked !== "" && Backends.settings.hasOsSettings("camera"); size: 8 }
                SettingsParts.Link {
                    visible: videoCard.blocked !== "" && Backends.settings.hasOsSettings("camera")
                    text: qsTr("Open privacy settings"); font.pixelSize: 14
                    height: 16.1; verticalAlignment: Text.AlignVCenter
                    onClicked: Backends.settings.openOsSettings("camera")
                    Accessible.role: Accessible.Link
                    Accessible.name: text
                }
                SettingsParts.Gap { visible: videoCard.blocked !== ""; size: 10.7 }
                OutlineDropdown {
                    id: cameraDropdown
                    width: 292.7; height: 30
                    options: videoCard.cameras.map(c => ({ label: c.name }))
                    current: Math.max(0, videoCard.cameras.findIndex(c => c.path === videoCard.currentCamera))
                    accessibleName: qsTr("Camera")
                    onPicked: i => {
                        const c = videoCard.cameras[i]
                        if (!c || c.path === videoCard.currentCamera) return
                        videoCard.currentCamera = c.path
                        Backends.call.setCameraDevice(c.path)
                        if (videoCard.previewing) { Backends.call.setCameraPreview(false); Backends.call.setCameraPreview(true) }
                        autoCamRow.on = videoCard.autoCamera()
                    }
                }
                SettingsParts.Gap { size: 30 }
                // Teams' "Automatically adjust camera controls" (measured on
                // winpc 2026-11-14: a 36 px switch row 30.6 under the
                // camera; with it off, "Open camera settings" (14, brand)
                // right under it and Teams' note (12, on a 17.1 line), 30
                // over Green Screen). The switch puts the camera's own
                // automatic controls on or off (V4L2); it shows your choice,
                // else what the camera is set to. Kept on this device
                // (Teams' automaticCameraSettingsSelected).
                SettingsParts.SwitchRow {
                    id: autoCamRow
                    label: qsTr("Automatically adjust camera controls")
                    rowHeight: on ? 66 : 36
                    on: videoCard.showing && videoCard.autoCamera()
                    onToggled: v => { Backends.call.setCameraAutoControls(videoCard.currentCamera, v); on = v }
                }
                SettingsParts.Link {
                    visible: !autoCamRow.on
                    height: 16.1
                    verticalAlignment: Text.AlignVCenter
                    text: qsTr("Open camera settings")
                    onClicked: cameraSettings.show(videoCard.currentCamera, (videoCard.cameras.find(c => c.path === videoCard.currentCamera) || {}).name || "")
                }
                Text {
                    visible: !autoCamRow.on
                    text: qsTr("Some settings might not be available for all camera types.")
                    font.family: root.th.font; font.pixelSize: 12; lineHeight: 17.1; lineHeightMode: Text.FixedHeight
                    color: root.th.textSecondary
                }
                SettingsParts.Gap { visible: !autoCamRow.on; size: 30.1 }
                // Only where the policy allows virtual backgrounds (neither
                // No filters nor Blur only, Teams' useShouldShowGreenScreen-
                // Setting; TASK-0721).
                SettingsParts.SwitchRow {
                    id: greenScreenRow
                    visible: videoEffects.greenScreenShown
                    label: qsTr("Green Screen")
                    sublabel: qsTr("Turn on Green screen for a better look when you're using a virtual background.")
                    on: videoEffects.greenScreen
                    onToggled: v => {
                        if (!v && videoCard.picking) { videoCard.picking = false; Backends.core.setGreenScreenPicking(false) }
                        videoEffects.setGreenScreen(v)
                    }
                }
                SettingsParts.SwitchRow {
                    label: qsTr("Mirror my video")
                    sublabel: qsTr("Changing this setting will only change the view for you. This setting doesn’t currently work in Together mode.")
                    on: videoEffects.mirror
                    onToggled: v => videoEffects.setMirror(v)
                }
                SettingsParts.SwitchRow {
                    label: qsTr("Adjust brightness")
                    sublabel: qsTr("Enhance the quality of your video in low light conditions.")
                    on: videoEffects.brightness
                    onToggled: v => videoEffects.setBrightness(v)
                }
                SettingsParts.SwitchRow {
                    label: qsTr("Soft focus")
                    sublabel: qsTr("Smoothen your appearance for a polished look.")
                    on: videoEffects.softFocus
                    onToggled: v => videoEffects.setSoftFocus(v)
                }
                // Teams' Denoising (after Super resolution, which OST
                // doesn't offer): its text as Teams has it, "availlable"
                // and all.
                SettingsParts.SwitchRow {
                    label: qsTr("Denoising")
                    sublabel: qsTr("Enhance the quality of your video by reducing visual noise. This setting only works when your device has resources availlable.")
                    on: videoEffects.denoising
                    onToggled: v => videoEffects.setDenoising(v)
                }
            }
            CameraSettingsDialog { id: cameraSettings }
            // Teams' Connected devices (measured on winpc 2026-11-15, 204.9
            // tall): "Manage your connected devices" with Manage devices
            // (Teams' paired phones, its Better Together list), and
            // "Automatically activate meeting room mode when in a meeting"
            // with its explanation and Learn More (Teams' clientPreferences
            // byod.pushToRoomAudio, on unless turned off, kept on the device).
            SettingsParts.Card {
                visible: root.page === "devices" && !root.subPage && !root.personal
                icon: "laptop-20"; title: qsTr("Connected devices")
                bottomPad: 16.3
                SettingsParts.ButtonRow {
                    label: qsTr("Manage your connected devices"); buttonText: qsTr("Manage devices")
                    // (Better Together off by the organization's policy:
                    // no phones pair.)
                    enabled: root.orgPolicy.betterTogether !== false
                    opacity: enabled ? 1 : 0.5
                    onClicked: root.subPage = "connected"
                }
                SettingsParts.Managed { visible: root.orgPolicy.betterTogether === false }
                SettingsParts.Gap { size: 21.6 }
                SettingsParts.SwitchRow {
                    rowHeight: 36
                    label: qsTr("Automatically activate meeting room mode when in a meeting")
                    // Teams' one sentence with its Learn More link (<0>).
                    readonly property string msg: qsTr("Optimizes meeting setup for connected audio/video devices and room displays. Attendees see only meeting content on the room display. <0>Learn More</0>")
                    sublabel: msg.replace(/\s*<0>[\s\S]*<\/0>\s*/, " ").trim()
                    on: root.local("pushToRoomAudio", "true") !== "false"
                    usable: !root.locked("pushToRoomAudio")
                    onToggled: v => Backends.settings.setSetting("pushToRoomAudio", v ? "true" : "false")
                    link: (msg.match(/<0>([\s\S]*)<\/0>/) || ["", qsTr("Learn More")])[1]; centred: true
                    onLinkActivated: Backends.core.openExternal("https://aka.ms/meetingroommode")
                }
                SettingsParts.Managed { visible: root.locked("pushToRoomAudio") }
            }
            // Devices ▸ Manage devices (Teams' BttDeviceSettings): "Select a
            // device to connect", then each Teams phone paired with this PC
            // (Better Together): Teams' screen-and-phone glyph, the phone's
            // name, "Connected" while it is, and Disconnect (Teams'
            // betterTogetherUnpairDevice).
            Column {
                id: btDevices
                visible: root.page === "devices" && root.subPage === "connected"
                width: parent.width
                spacing: 15
                property var devices: []
                function reload() { try { btDevices.devices = JSON.parse(Backends.call.betterTogetherDevices()) } catch (e) { btDevices.devices = [] } }
                onVisibleChanged: if (visible) reload()
                Connections { target: Backends.call; function onBetterTogetherChanged() { btDevices.reload() } }
                Text {
                    width: parent.width; height: 20
                    text: qsTr("Select a device to connect")
                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                    color: root.th.text
                    Accessible.role: Accessible.Heading
                    Accessible.name: text
                }
                // Teams' BttDeviceSettings styles (its Griffel classes): the
                // list 15 under the text (Flex gap.medium) and 15 apart;
                // each phone a 10-padded, hoverable column (gap.small 10):
                // the glyph, its name (16 semibold, 55rem wide), "Connected"
                // (14) while it is, then Disconnect.
                Repeater {
                    model: btDevices.devices
                    delegate: Rectangle {
                        id: btRow
                        required property var modelData
                        width: btDevices.width
                        height: btCol.height + 20
                        radius: 4
                        color: btHover.hovered ? root.th.pick("#F0F0F0", "#343434", "transparent") : "transparent"
                        HoverHandler { id: btHover; cursorShape: Qt.PointingHandCursor }
                        Column {
                            id: btCol
                            x: 10; y: 10
                            width: parent.width - 20
                            spacing: 10
                            FluentIcon { name: "video-person-call-20"; size: 20; color: root.th.onFill(btRow, root.th.text) }
                            Column {
                                width: parent.width
                                Text {
                                    width: Math.min(parent.width, 550); textFormat: Text.PlainText; text: btRow.modelData.deviceName; elide: Text.ElideRight
                                    font.family: root.th.font; font.pixelSize: 16; font.weight: Font.DemiBold; lineHeight: 22; lineHeightMode: Text.FixedHeight
                                    color: root.th.onFill(btRow, root.th.text)
                                }
                                Text {
                                    visible: btRow.modelData.connectionStatus === 0
                                    width: parent.width; text: qsTr("Connected")
                                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                                    color: root.th.onFill(btRow, root.th.text)
                                }
                            }
                            SettingsParts.Button {
                                label: qsTr("Disconnect")
                                onClicked: Backends.call.betterTogetherUnpair(btRow.modelData.endPointId)
                            }
                        }
                        Accessible.role: Accessible.Grouping
                        Accessible.name: btRow.modelData.deviceName
                    }
                }
            }

            // ---- Calls ----
            // Teams' call handling (voicesettings' callRedirectionSettings)
            // and voicemail settings (measured and captured on winpc
            // 2026-11-10).
            Item {
                id: calls
                visible: false
                readonly property var redir: (root.mt.voice || {}).callRedirectionSettings || {}
                readonly property var pending: root.mt.redirection || null
                readonly property bool forwardAll: pending ? pending.forwardAll : (redir.callForwardingSettings || {}).isEnabled === true
                readonly property bool toVoicemail: pending ? pending.unansweredToVoicemail : (redir.unansweredCallSettings || {}).isEnabled !== false
                readonly property int delay: pending ? pending.delay : ((redir.unansweredCallSettings || {}).delaySeconds || 20)
                function save(fa, vm, d) { root.setMt("redirection", { forwardAll: fa, unansweredToVoicemail: vm, delay: d }) }
                // Teams' voicemail settings (the voice admin settings'
                // electedSettings), with each change shown at once.
                readonly property var vm: Object.assign({ vmUseOof: false, vmUseAutoRepliesForOof: false, vmCallAnswerRule: "", vmAudioLang: "", vmDefaultGreetingPromptOverwrite: "", vmDefaultOofGreetingPromptOverwrite: "", vmTransferTarget: null }, root.mt.vm || {})
                // Teams' five answer rules (settings-app bA), in its order.
                readonly property var rules: ["RegularVoicemail", "VoicemailWithTransferOption", "PromptOnly", "PromptOnlyWithTransfer", "DeclineCall"]
                // A transfer rule picked with no target yet: shown, with the
                // people picker, but saved only once someone is picked.
                property string pendingRule: ""
                // Delete clears the shown target only (Teams saves nothing
                // until someone else is picked).
                property bool targetCleared: false
                readonly property string rule: pendingRule || vm.vmCallAnswerRule || ""
                readonly property bool transferRule: rule === "VoicemailWithTransferOption" || rule === "PromptOnlyWithTransfer"
                readonly property string targetMri: {
                    const t = vm.vmTransferTarget
                    if (!t || !t.type) return ""
                    if (t.type === "Pstn" || t.type === "Unspecified") return "4:" + (t.telUri || "")
                    if (t.type === "ApplicationEndpoint") return Mri.appEndpoint(t.objectId || "")
                    if (t.type === "User") return Mri.work(t.objectId || "")
                    return t.objectId || ""
                }
                onTargetMriChanged: if (targetMri && !targetMri.startsWith("4:")) { Backends.core.resolveNames(JSON.stringify([targetMri])); Backends.chat.loadPresences(JSON.stringify([targetMri])) }
                function pickRule(r) {
                    if ((r === "VoicemailWithTransferOption" || r === "PromptOnlyWithTransfer") && !vm.vmTransferTarget) { pendingRule = r; return }
                    pendingRule = ""
                    root.setMt("voicemail", { vmCallAnswerRule: r, vmEnabled: true })
                }
                // Teams' rg: the picked person or number becomes the target,
                // saved with the transfer rule.
                function pickTarget(mri, oid) {
                    root.setMt("voicemail", { vmTransferTarget: {
                        objectId: oid || null, tenantId: oid ? Backends.core.tenantId() : null,
                        type: oid ? (mri.startsWith("8:") ? "User" : "ApplicationEndpoint") : "Pstn",
                        sipUri: null, telUri: mri.replace("4:", "") }, vmCallAnswerRule: rule })
                    pendingRule = ""
                    targetCleared = false
                }
                // Teams' voicemail greeting languages (measured on winpc
                // 2026-11-14, in its order): [native, English, code].
                readonly property var greetingLanguages: [
                    ["Arabic (Egypt)", qsTr("Arabic (Egypt)"), "ar-eg"], ["Bahasa Indonesia (Indonesia)", qsTr("Indonesian (Indonesia)"), "id-id"],
                    ["Català (Català)", qsTr("Catalan (Catalan)"), "ca-es"], ["Čeština (Česká republika)", qsTr("Czech (Czechia)"), "cs-cz"],
                    ["Dansk (Danmark)", qsTr("Danish (Denmark)"), "da-dk"], ["Deutsch (Deutschland)", qsTr("German (Germany)"), "de-de"],
                    ["English (Australia)", qsTr("English (Australia)"), "en-au"], ["English (Canada)", qsTr("English (Canada)"), "en-ca"],
                    ["English (India)", qsTr("English (India)"), "en-in"], ["English (United Kingdom)", qsTr("English (United Kingdom)"), "en-gb"],
                    ["English (United States)", qsTr("English (United States)"), "en-us"], ["Español (España, alfabetización internacional)", qsTr("Spanish (Spain)"), "es-es"],
                    ["Español (México)", qsTr("Spanish (Mexico)"), "es-mx"], ["Français (Canada)", qsTr("French (Canada)"), "fr-ca"],
                    ["Français (France)", qsTr("French (France)"), "fr-fr"], ["Hrvatski (Hrvatska)", qsTr("Croatian (Croatia)"), "hr-hr"],
                    ["Italiano (Italia)", qsTr("Italian (Italy)"), "it-it"], ["Magyar (Magyarország)", qsTr("Hungarian (Hungary)"), "hu-hu"],
                    ["Nederlands (Nederland)", qsTr("Dutch (Netherlands)"), "nl-nl"], ["Norsk, Bokmål (Norge)", qsTr("Norwegian, Bokmål (Norway)"), "nb-no"],
                    ["Polski (Polska)", qsTr("Polish (Poland)"), "pl-pl"], ["Português (Brasil)", qsTr("Portuguese (Brazil)"), "pt-br"],
                    ["Português (Portugal)", qsTr("Portuguese (Portugal)"), "pt-pt"], ["Română (România)", qsTr("Romanian (Romania)"), "ro-ro"],
                    ["Slovenčina (Slovenská republika)", qsTr("Slovak (Slovakia)"), "sk-sk"], ["Slovenščina (Slovenija)", qsTr("Slovenian (Slovenia)"), "sl-si"],
                    ["Suomi (Suomi)", qsTr("Finnish (Finland)"), "fi-fi"], ["Svenska (Sverige)", qsTr("Swedish (Sweden)"), "sv-se"],
                    ["Türkçe (Türkiye)", qsTr("Turkish (Türkiye)"), "tr-tr"], ["Ελληνικά (Ελλάδας)", qsTr("Greek (Greece)"), "el-gr"],
                    ["Русский (Россия)", qsTr("Russian (Russia)"), "ru-ru"], ["ไทย (ไทย)", qsTr("Thai (Thailand)"), "th-th"],
                    ["한국어 (대한민국)", qsTr("Korean (Korea)"), "ko-kr"], ["中文(中国)", qsTr("Chinese (China)"), "zh-cn"],
                    ["中文(台灣)", qsTr("Chinese (Taiwan)"), "zh-tw"], ["中文(香港特別行政區)", qsTr("Chinese (Traditional, Hong Kong SAR)"), "zh-hk"],
                    ["日本語 (日本)", qsTr("Japanese (Japan)"), "ja-jp"]
                ]
                function setVm(k, v) { const b = {}; b[k] = v; root.setMt("voicemail", b) }
            }
            // Teams 26304's Intelligent call delegation card (first on
            // Calls, where ECS calling.enablePersonalAttendant and the
            // teamsPersonalAttendantPolicy offer it): Set up, or Manage
            // once it's on.
            QtObject {
                id: pa
                readonly property var pol: root.mt.attendantPolicy || {}
                readonly property var s: root.mt.attendant || {}
                readonly property bool offered: pol.personalAttendant === "EnabledUserOverride" || pol.personalAttendant === "Enabled"
                readonly property bool userChoice: pol.personalAttendant === "EnabledUserOverride"
                readonly property bool on: pol.personalAttendant === "Enabled" || (userChoice && s.isEnabled === true)
                // Teams shows the rest once the settings exist and it's on.
                readonly property bool shown: on && !!root.mt.attendant
                readonly property bool extUser: pol.inboundFederatedCalls === "EnabledUserOverride" && pol.inboundPSTNCalls === "EnabledUserOverride"
                readonly property bool intUser: pol.inboundInternalCalls === "EnabledUserOverride"
                readonly property bool externalManual: s.enableManualExternalCalls === true || !(s.enableInboundFederatedCalls === true || s.enableInboundPSTNCalls === true)
                readonly property bool internalManual: s.enableManualInternalCalls === true || s.enableInboundInternalCalls !== true
                readonly property bool bookings: pol.calendarBookings === "EnabledUserOverride"
                readonly property bool spam: pol.callScreening === "EnabledUserOverride"
                readonly property bool recording: pol.automaticTranscription === "EnabledUserOverride" && pol.automaticRecording === "EnabledUserOverride"
                function set(patch) { Backends.settings.changeSetting("mt", "attendant", JSON.stringify(patch)) }
                // Teams' enableTestCallToPA (on unless ECS turns it off).
                readonly property bool testCall: Backends.core.ecsSetting("calling", "enableTestCallToPA") !== "false"
                // Teams keeps the greeting and the custom instructions in
                // calleeName: Base64 of the UTF-8 JSON {customGreeting,
                // customInstructions, useCustomInstructions, …}, empty
                // values left out (personal-attendant-settings 286654).
                readonly property var custom: {
                    const v = s.calleeName
                    if (!v || !String(v).trim()) return ({})
                    try { const o = JSON.parse(decodeURIComponent(escape(Qt.atob(v)))); return o && typeof o === "object" && !Array.isArray(o) ? o : ({}) } catch (e) { return ({}) }
                }
                function setCustom(patch) {
                    const o = Object.assign({}, custom, patch)
                    const kept = {}
                    Object.keys(o).forEach(k => { if (o[k] !== null && o[k] !== undefined && o[k] !== "") kept[k] = o[k] })
                    set({ calleeName: Object.keys(kept).length ? Qt.btoa(unescape(encodeURIComponent(JSON.stringify(kept)))) : "" })
                }
                // Teams' languages (ECS personalAttendantSupportedLanguages,
                // shown by name); "en" and "fr" read as en-US and fr-FR.
                readonly property var languageNames: ({
                    "ar-SA": qsTr("Arabic (Saudi Arabia)"), "zh-CN": qsTr("Chinese (China)"), "zh-TW": qsTr("Chinese (Taiwan)"), "cs-CZ": qsTr("Czech (Czechia)"),
                    "da-DK": qsTr("Danish (Denmark)"), "nl-NL": qsTr("Dutch (Netherlands)"), "en-AU": qsTr("English (Australia)"), "en-GB": qsTr("English (United Kingdom)"),
                    "en-US": qsTr("English (United States)"), "fi-FI": qsTr("Finnish (Finland)"), "fr-CA": qsTr("French (Canada)"), "fr-FR": qsTr("French (France)"),
                    "de-DE": qsTr("German (Germany)"), "el-GR": qsTr("Greek (Greece)"), "hi-IN": qsTr("Hindi (India)"), "id-ID": qsTr("Indonesian (Indonesia)"),
                    "it-IT": qsTr("Italian (Italy)"), "ja-JP": qsTr("Japanese (Japan)"), "ko-KR": qsTr("Korean (South Korea)"), "nb-NO": qsTr("Norwegian, Bokmål (Norway)"),
                    "pl-PL": qsTr("Polish (Poland)"), "pt-BR": qsTr("Portuguese (Brazil)"), "ru-RU": qsTr("Russian (Russia)"), "es-ES": qsTr("Spanish (Spain)"),
                    "es-US": qsTr("Spanish (United States)"), "sv-SE": qsTr("Swedish (Sweden)"), "th-TH": qsTr("Thai (Thailand)"), "tr-TR": qsTr("Turkish (Türkiye)"),
                    "en": qsTr("English (United States)"), "fr": qsTr("French (France)")
                })
                readonly property var languages: {
                    let codes = []
                    try { codes = JSON.parse(Backends.core.ecsSetting("calling", "personalAttendantSupportedLanguages") || "[]") } catch (e) {}
                    if (!Array.isArray(codes) || !codes.length) codes = ["ar-SA", "zh-CN", "zh-TW", "cs-CZ", "da-DK", "nl-NL", "en-AU", "en-GB", "en-US", "fi-FI", "fr-CA", "fr-FR", "de-DE", "el-GR", "hi-IN", "id-ID", "it-IT", "ja-JP", "ko-KR", "nb-NO", "pl-PL", "pt-BR", "ru-RU", "es-ES", "es-US", "sv-SE", "th-TH", "tr-TR"]
                    return codes.filter(c => !!languageNames[c]).map(c => ({ code: c, name: languageNames[c] }))
                }
                readonly property string languageCode: s.defaultLanguage === "en" ? "en-US" : s.defaultLanguage === "fr" ? "fr-FR" : (s.defaultLanguage || "en-US")
                // Custom instructions' categories (Call handling with ECS
                // enablePACallRoutingInstructions) and Teams' suggestions.
                readonly property var instructionTabs: (Backends.core.ecsSetting("calling", "enablePACallRoutingInstructions") === "true" ? [{ key: "routing", label: qsTr("Call handling") }] : [])
                    .concat([{ key: "conversation", label: qsTr("Conversation") }, { key: "scheduling", label: qsTr("Scheduling") }, { key: "protection", label: qsTr("Protection") }])
                readonly property var suggestions: [
                    { category: "routing", text: qsTr("If a caller mentions [topic], immediately connect them to me.") },
                    { category: "routing", text: qsTr("If I am unavailable and the caller is asking about [topic], transfer the call to [person].") },
                    { category: "conversation", text: qsTr("If a caller mentions [topic], immediately connect them to me.") },
                    { category: "conversation", text: qsTr("If the caller mentions [topic], collect [information] first. Then proceed with booking an appointment or take a message for me so I can follow up.") },
                    { category: "conversation", text: qsTr("Before proceeding with any request, always ask the caller for their name and company name. Do not continue until you have it.") },
                    { category: "conversation", text: qsTr("Use the following information to answer questions about [topic]: [copy/paste knowledge].") },
                    { category: "scheduling", text: qsTr("If the caller wants to discuss [topic], avoid scheduling meetings during [time].") },
                    { category: "scheduling", text: qsTr("Before scheduling a meeting mention to user [info].") },
                    { category: "protection", text: qsTr("If the caller mentions [topic], politely decline the request and end the conversation.") },
                    { category: "protection", text: qsTr("If the caller asks for [sensitive information], do not provide it. Instead, respond with: [message].") }
                ]
            }
            Text {
                visible: root.page === "calls" && !root.subPage && pa.offered
                text: qsTr("Intelligent call delegation")
                font.family: root.th.font; font.pixelSize: 16; font.weight: Font.DemiBold; lineHeight: 22; lineHeightMode: Text.FixedHeight
                color: root.th.text
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            SettingsParts.Card {
                visible: root.page === "calls" && !root.subPage && pa.offered
                image: "../assets/illustrations/personal-attendant-avatar.svg"; title: qsTr("Intelligent call delegation")
                subtitle: qsTr("An AI-powered tool that answers, routes, and filters calls on your behalf.")
                trailing: Component { SettingsParts.Button { label: pa.on ? qsTr("Manage") : qsTr("Set up"); onClicked: root.subPage = "attendant" } }
            }
            Text {
                visible: root.page === "calls" && !root.subPage
                text: qsTr("Call handling and forwarding")
                font.family: root.th.font; font.pixelSize: 16; font.weight: Font.DemiBold; lineHeight: 22; lineHeightMode: Text.FixedHeight
                color: root.th.text
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            SettingsParts.Card {
                visible: root.page === "calls" && !root.subPage
                icon: "call-forward-20"; title: qsTr("Call handling and forwarding")
                bottomPad: 21.4
                // Teams Phone (Enterprise Voice) users get Teams 26304's call
                // handling (settings-app Fg / Po / also-ring; api::
                // call_forwarding): Forward all my calls with where to, else
                // who else rings and the delay, then unanswered calls; each
                // target type only where the calling policy allows it.
                // Intelligent call delegation on: Teams' notice (its avatar
                // 28.8 and 14/20 text) in place of the forwarding choices.
                Row {
                    visible: fwd.ev && pa.on
                    spacing: 12
                    width: parent.width
                    Image { anchors.verticalCenter: parent.verticalCenter; width: 28.8; height: 28.8; source: "../assets/illustrations/personal-attendant-avatar.svg"; sourceSize: Qt.size(58, 58) }
                    Text {
                        width: parent.width - 40.8 - 28
                        text: pa.s.enableInboundInternalCalls === true ? qsTr("Intelligent call delegation answers incoming calls on your behalf. Settings below apply only when calls are routed to you.") : qsTr("Intelligent call delegation answers incoming external calls on your behalf. Settings below apply only when calls are routed to you.")
                        wrapMode: Text.Wrap
                        font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
                    }
                }
                SettingsParts.SwitchRow {
                    visible: fwd.controls
                    label: qsTr("Forward all my calls")
                    on: fwd.immediate
                    onToggled: v => fwd.change(v ? { op: "forwardAll", targetType: fwd.vmAllowed ? "Voicemail" : "SingleTarget" } : { op: "forwardAllOff" })
                }
                QtObject {
                    id: fwd
                    readonly property var pol: root.mt.callingPolicy || {}
                    readonly property bool ev: pol.ev === true
                    // With Intelligent call delegation on, Teams shows its
                    // notice in place of the forwarding choices.
                    readonly property bool controls: ev && !pa.on
                    readonly property var r: (root.mt.voice || {}).callRedirectionSettings || {}
                    readonly property var cf: r.callForwardingSettings || {}
                    readonly property var un: r.unansweredCallSettings || {}
                    readonly property bool immediate: cf.isEnabled === true && (cf.forwardingType || "").toLowerCase() === "immediate"
                    readonly property bool vmAllowed: pol.allowVoicemail !== "AlwaysDisabled"
                    readonly property bool toUser: pol.allowCallForwardingToUser === true
                    readonly property bool toPhone: pol.allowCallForwardingToPhone === true
                    readonly property bool groups: pol.allowCallGroups === true && (((r.callGroupDetails || {}).targets || []).length > 0)
                    readonly property bool delegates: pol.allowDelegation === true && !!r.hasDelegates
                    readonly property string newTarget: toPhone ? (toUser ? "contact_or_number" : "number") : "contact"
                    function change(v) { root.setMt("forwarding", v) }
                    function items(kind) {
                        const out = []
                        const single = { contact_or_number: [qsTr("Forward to a new number or contact"), qsTr("Also ring a new number or contact"), qsTr("Redirect to a new number or contact")],
                                         number: [qsTr("Forward to a new number"), qsTr("Also ring a new number"), qsTr("Redirect to a new number")],
                                         contact: [qsTr("Forward to a contact"), qsTr("Also ring a contact"), qsTr("Redirect to a contact")] }[newTarget]
                        const k = kind === "forward" ? 0 : kind === "also" ? 1 : 2
                        if (kind === "also") out.push({ value: "DoNothing", label: qsTr("Do not ring anyone else") })
                        if (kind === "unanswered") out.push({ value: "DoNothing", label: qsTr("Do not redirect calls") })
                        if (vmAllowed && kind !== "also") out.push({ value: "Voicemail", label: kind === "forward" ? qsTr("Forward to voicemail") : qsTr("Redirect to voicemail") })
                        if (toUser || toPhone) out.push({ value: "SingleTarget", label: single[k] })
                        if (groups && !(kind === "unanswered" && (cf.targetType || "") === "Group")) out.push({ value: "Group", label: [qsTr("Forward to call group"), qsTr("Also ring a call group"), qsTr("Redirect to a call group")][k] })
                        if (delegates && !(kind === "unanswered" && (cf.targetType || "") === "MyDelegates")) out.push({ value: "MyDelegates", label: [qsTr("Forward to delegates"), qsTr("Also ring delegates"), qsTr("Redirect to delegates")][k] })
                        return out
                    }
                    readonly property string alsoType: !cf.isEnabled ? "DoNothing" : (cf.targetType || "DoNothing")
                    readonly property string unType: un.isEnabled === false ? "DoNothing" : (un.targetType || "Voicemail")
                    readonly property var delays: [0, 5, 10, 15, 20, 30, 40, 50, 60]
                }
                SettingsParts.Divider { visible: fwd.controls }
                SettingsParts.SubHeading { visible: fwd.controls && fwd.immediate; text: qsTr("Choose how all your calls will be forwarded"); gapAbove: 15.6 }
                SettingsParts.SubHeading { visible: fwd.controls && !fwd.immediate; text: qsTr("When you receive a call"); gapAbove: 15.6 }
                SettingsParts.Gap { visible: fwd.controls; size: 10 }
                OutlineDropdown {
                    visible: fwd.controls
                    width: 293.3; height: 30
                    readonly property var list: fwd.items(fwd.immediate ? "forward" : "also")
                    readonly property string cur: fwd.immediate ? (fwd.cf.targetType || "Voicemail") : fwd.alsoType
                    options: list.map(o => ({ label: o.label }))
                    current: Math.max(0, list.findIndex(o => o.value.toLowerCase() === cur.toLowerCase()))
                    accessibleName: fwd.immediate ? qsTr("Choose how all your calls will be forwarded") : qsTr("When you receive a call")
                    onPicked: i => {
                        const t = list[i].value
                        if (t === "SingleTarget") { fwdPicker.mode = fwd.immediate ? "forward" : "also"; fwdPicker.open = true; return }
                        fwdPicker.open = false
                        fwd.change(fwd.immediate ? { op: "forwardAll", targetType: t } : { op: "alsoRing", targetType: t })
                    }
                }
                // The person or number (Teams' target box under the dropdown,
                // as the voicemail transfer target's).
                SettingsParts.Gap { visible: fwdPickerRow.visible; size: 15.6 }
                Item {
                    id: fwdPickerRow
                    readonly property string shown: (fwd.immediate || fwd.alsoType === "SingleTarget") ? (fwd.cf.target || "") : ""
                    visible: fwd.controls && (fwdPicker.open && fwdPicker.mode !== "unanswered" || (fwd.cf.targetType === "SingleTarget" && fwd.cf.isEnabled === true))
                    width: parent.width; height: visible ? fwdPicker.height : 0
                    VoicemailTransferPicker {
                        id: fwdPicker
                        property bool open: false
                        property string mode: "also"
                        anchors.right: parent.right
                        phoneSuggestions: fwd.toPhone
                        targetMri: fwd.cf.targetType === "SingleTarget" ? (fwd.cf.target || "") : ""
                        targetName: { const n = Backends.core.peopleNamesJson ? JSON.parse(Backends.core.peopleNamesJson) : ({}); return n[targetMri] || "" }
                        people: { const v = Backends.chat.newChatPeopleJson ? JSON.parse(Backends.chat.newChatPeopleJson) : ({}); return v.items || [] }
                        peopleQuery: { const v = Backends.chat.newChatPeopleJson ? JSON.parse(Backends.chat.newChatPeopleJson) : ({}); return v.query || "" }
                        onSearch: q => Backends.chat.newChatPeople(q)
                        onPicked: (mri, oid, name) => { open = false; fwd.change(fwd.immediate ? { op: "forwardAll", targetType: "SingleTarget", target: mri } : { op: "alsoRing", targetType: "SingleTarget", target: mri }) }
                        onRemoved: open = true
                        onTargetMriChanged: if (targetMri && !targetMri.startsWith("4:")) Backends.core.resolveNames(JSON.stringify([targetMri]))
                    }
                }
                // Teams' "Delay for this many seconds before ringing" while
                // someone else also rings.
                SettingsParts.SubHeading { visible: fwd.controls && !fwd.immediate && fwd.alsoType !== "DoNothing"; text: qsTr("Delay for this many seconds before ringing"); gapAbove: 15.7 }
                SettingsParts.Gap { visible: fwd.controls && !fwd.immediate && fwd.alsoType !== "DoNothing"; size: 10 }
                OutlineDropdown {
                    visible: fwd.controls && !fwd.immediate && fwd.alsoType !== "DoNothing"
                    width: 293.3; height: 30
                    readonly property var list: fwd.delays.filter(d => !(fwd.un.isEnabled && fwd.un.delaySeconds) || d < fwd.un.delaySeconds)
                    options: list.map(d => ({ label: d === 0 ? qsTr("No delay (default)") : qsTr("%1 seconds").arg(d) }))
                    current: Math.max(0, list.indexOf(fwd.cf.delaySeconds || 0))
                    accessibleName: qsTr("Delay for this many seconds before ringing")
                    onPicked: i => fwd.change({ op: "alsoRingDelay", seconds: list[i] })
                }
                SettingsParts.SubHeading { visible: fwd.controls && (!fwd.immediate || fwd.cf.targetType === "MyDelegates"); text: qsTr("When you can't answer a call"); gapAbove: 15.6 }
                SettingsParts.Gap { visible: fwd.controls && (!fwd.immediate || fwd.cf.targetType === "MyDelegates"); size: 10 }
                OutlineDropdown {
                    visible: fwd.controls && (!fwd.immediate || fwd.cf.targetType === "MyDelegates")
                    width: 293.3; height: 30
                    readonly property var list: fwd.items("unanswered")
                    options: list.map(o => ({ label: o.label }))
                    current: Math.max(0, list.findIndex(o => o.value.toLowerCase() === fwd.unType.toLowerCase()))
                    accessibleName: qsTr("When you can't answer a call")
                    onPicked: i => {
                        const t = list[i].value
                        if (t === "SingleTarget") { unPicker.open = true; return }
                        unPicker.open = false
                        fwd.change({ op: "unanswered", targetType: t })
                    }
                }
                SettingsParts.Gap { visible: unPickerRow.visible; size: 15.6 }
                Item {
                    id: unPickerRow
                    visible: fwd.controls && (unPicker.open || fwd.unType === "SingleTarget")
                    width: parent.width; height: visible ? unPicker.height : 0
                    VoicemailTransferPicker {
                        id: unPicker
                        property bool open: false
                        anchors.right: parent.right
                        phoneSuggestions: fwd.toPhone
                        targetMri: fwd.unType === "SingleTarget" ? (fwd.un.target || "") : ""
                        targetName: { const n = Backends.core.peopleNamesJson ? JSON.parse(Backends.core.peopleNamesJson) : ({}); return n[targetMri] || "" }
                        people: { const v = Backends.chat.newChatPeopleJson ? JSON.parse(Backends.chat.newChatPeopleJson) : ({}); return v.items || [] }
                        peopleQuery: { const v = Backends.chat.newChatPeopleJson ? JSON.parse(Backends.chat.newChatPeopleJson) : ({}); return v.query || "" }
                        onSearch: q => Backends.chat.newChatPeople(q)
                        onPicked: (mri, oid, name) => { open = false; fwd.change({ op: "unanswered", targetType: "SingleTarget", target: mri }) }
                        onRemoved: open = true
                        onTargetMriChanged: if (targetMri && !targetMri.startsWith("4:")) Backends.core.resolveNames(JSON.stringify([targetMri]))
                    }
                }
                SettingsParts.SubHeading { visible: fwd.controls && fwd.unType !== "DoNothing" && (!fwd.immediate || fwd.cf.targetType === "MyDelegates"); text: qsTr("Ring for this many seconds before redirecting"); gapAbove: 15.7 }
                SettingsParts.Gap { visible: fwd.controls && fwd.unType !== "DoNothing" && (!fwd.immediate || fwd.cf.targetType === "MyDelegates"); size: 10 }
                OutlineDropdown {
                    visible: fwd.controls && fwd.unType !== "DoNothing" && (!fwd.immediate || fwd.cf.targetType === "MyDelegates")
                    width: 293.3; height: 30
                    readonly property var secs: [5, 10, 15, 20, 30, 40, 50, 60]
                    options: secs.map(n => ({ label: n === 20 ? qsTr("20 seconds (default)") : qsTr("%1 seconds").arg(n) }))
                    current: Math.max(0, secs.indexOf(fwd.un.delaySeconds || 20))
                    accessibleName: qsTr("Ring for this many seconds before redirecting")
                    onPicked: i => fwd.change({ op: "unansweredDelay", seconds: secs[i] })
                }
                SettingsParts.SwitchRow {
                    visible: !fwd.ev
                    label: qsTr("Forward all calls to voicemail")
                    on: calls.forwardAll
                    onToggled: v => calls.save(v, calls.toVoicemail, calls.delay)
                }
                SettingsParts.Divider { visible: !fwd.ev && !calls.forwardAll }
                SettingsParts.SubHeading { visible: !fwd.ev && !calls.forwardAll; text: qsTr("When you can't answer a call"); gapAbove: 15.6 }
                SettingsParts.Gap { visible: !fwd.ev && !calls.forwardAll; size: 10 }
                OutlineDropdown {
                    visible: !fwd.ev && !calls.forwardAll
                    width: 293.3; height: 30
                    options: [{ label: qsTr("Do not redirect calls") }, { label: qsTr("Redirect to voicemail") }]
                    current: calls.toVoicemail ? 1 : 0
                    accessibleName: qsTr("When you can't answer a call")
                    onPicked: i => calls.save(false, i === 1, calls.delay)
                }
                SettingsParts.SubHeading { visible: !fwd.ev && !calls.forwardAll && calls.toVoicemail; text: qsTr("Ring for this many seconds before redirecting"); gapAbove: 15.7 }
                SettingsParts.Gap { visible: !fwd.ev && !calls.forwardAll && calls.toVoicemail; size: 10 }
                OutlineDropdown {
                    visible: !fwd.ev && !calls.forwardAll && calls.toVoicemail
                    width: 293.3; height: 30
                    readonly property var secs: [5, 10, 15, 20, 30, 40, 50, 60]
                    options: secs.map(n => ({ label: n === 20 ? qsTr("20 seconds (default)") : qsTr("%1 seconds").arg(n) }))
                    current: Math.max(0, secs.indexOf(calls.delay))
                    accessibleName: qsTr("Ring for this many seconds before redirecting")
                    onPicked: i => calls.save(false, true, secs[i])
                }
                // Teams' "Choose a ringtone for you" (measured on winpc
                // 2026-11-15): 31.4 under the row above, the dropdown
                // (Teams' 18 ringtones, Ring as "Default") with Preview
                // ringtone 10.7 after it; saved with Teams' ringtone
                // settings and rung by Main.qml's ringer.
                // Teams Phone users also choose ringtones for forwarded (call
                // group) and delegated calls (settings-app n1: Regular,
                // CallGroup, Delegate), each 15.6 under the one before.
                Repeater {
                    model: fwd.ev ? [{ kind: "Regular", label: qsTr("Choose a ringtone for you") }, { kind: "CallGroup", label: qsTr("Choose a ringtone for forwarded calls") }, { kind: "Delegate", label: qsTr("Choose a ringtone for delegated calls") }]
                                  : [{ kind: "Regular", label: qsTr("Choose a ringtone for you") }]
                    Column {
                        id: toneRow
                        required property var modelData
                        required property int index
                        width: parent.width
                        SettingsParts.SubHeading { textFormat: Text.PlainText; text: toneRow.modelData.label; gapAbove: toneRow.index === 0 ? 32 : 15.7 }
                        SettingsParts.Gap { size: 10.6 }
                        Row {
                            spacing: 10.7
                            readonly property var names: ["Ring", "Beep", "Bop", "Bounce", "Bubbles", "BubblesLoud", "DripDrop", "Eureka", "Flutter", "HighScore", "NextLevel", "Plink", "Remix", "RingRing", "Ripple", "Spacetime", "WishGranted", "Wobble"]
                            readonly property var labels: [qsTr("Default"), qsTr("Beep"), qsTr("Bop"), qsTr("Bounce"), qsTr("Bubbles"), qsTr("Bubbles (Loud)"), qsTr("Drip Drop"), qsTr("Eureka"), qsTr("Flutter"), qsTr("High Score"), qsTr("Next Level"), qsTr("Plink"), qsTr("Remix"), qsTr("Ring Ring"), qsTr("Ripple"), qsTr("Spacetime"), qsTr("Wish Granted"), qsTr("Wobble")]
                            readonly property string chosen: {
                                const voice = root.mt.voice || {}
                                const list = ((voice.ringtoneSettings || {}).assignments || {}).ringToneAssignments || []
                                const own = list.find(a => a.type === toneRow.modelData.kind)
                                return own && own.value ? own.value : "Ring"
                            }
                            OutlineDropdown {
                                width: 293.3; height: 30
                                options: parent.labels.map(l => ({ label: l }))
                                current: Math.max(0, parent.names.indexOf(parent.chosen))
                                accessibleName: toneRow.modelData.label
                                onPicked: i => Backends.settings.changeSetting("mt", "ringtone", JSON.stringify(toneRow.modelData.kind === "Regular" ? parent.names[i] : { type: toneRow.modelData.kind, name: parent.names[i] }))
                            }
                            PreviewButton { height: 30; label: qsTr("Preview ringtone"); file: parent.chosen.toLowerCase() }
                        }
                    }
                }
                // Teams 26304's "Viewing incoming calls" (Teams Phone
                // users, measured on winpc 2026-11-21): 31.7 under the last
                // ringtone, Teams' subtitle, then Large window / Small window
                // 12 below (the user property callViewMode: immersive, the
                // default, or minimized; answered calls open that way).
                SettingsParts.SubHeading { visible: fwd.ev; text: qsTr("Viewing incoming calls"); gapAbove: 31.7 }
                Text {
                    visible: fwd.ev
                    width: parent.width - 27.3
                    text: qsTr("See calls in a large window or a small one. Both are resizable during the call. Keep in mind that only the large window will show when you or someone else enables RTT or captions.")
                    wrapMode: Text.Wrap
                    font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.textSecondary
                }
                SettingsParts.Gap { visible: fwd.ev; size: 12 }
                Row {
                    visible: fwd.ev
                    spacing: 12.1
                    readonly property bool small: root.prop("callViewMode", [], "immersive") === "minimized"
                    SettingsParts.ImageRadio { imageHeight: 80; label: qsTr("Large window"); image: "../assets/settings/immersive-view-" + root.th.pick("default", "dark", "contrast") + ".svg"; checked: !parent.small; onPicked: root.setProp("callViewMode", "", "immersive") }
                    SettingsParts.ImageRadio { imageHeight: 80; label: qsTr("Small window"); image: "../assets/settings/minimized-view-" + root.th.pick("default", "dark", "contrast") + ".svg"; checked: parent.small; onPicked: root.setProp("callViewMode", "", "minimized") }
                }
            }
            Text {
                visible: root.page === "calls" && !root.subPage
                text: qsTr("Voicemail")
                font.family: root.th.font; font.pixelSize: 16; font.weight: Font.DemiBold; lineHeight: 22; lineHeightMode: Text.FixedHeight
                color: root.th.text
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            SettingsParts.Card {
                visible: root.page === "calls" && !root.subPage
                icon: "voicemail-20"; title: qsTr("Voicemail")
                // Teams' "Record a custom greeting" (measured on winpc
                // 2026-11-10: its button at the body's top, a divider 15 under
                // it) calls your own voicemail, where the greeting is
                // recorded (Backend record_voicemail_greeting). Voicemail
                // settings can't be read back (Teams shows them unset too);
                // what you set here shows.
                SettingsParts.ButtonRow {
                    label: qsTr("Record a custom greeting")
                    buttonText: qsTr("Record a greeting")
                    onClicked: Backends.call.recordVoicemailGreeting()
                }
                SettingsParts.Gap { size: 15.1 }
                SettingsParts.Divider {}
                SettingsParts.SubHeading { text: qsTr("Choose a language for your default greeting"); gapAbove: 15.6 }
                SettingsParts.Gap { size: 10.7 }
                SearchCombobox {
                    width: 258.7; height: 30.7
                    options: calls.greetingLanguages.map(l => ({ key: l[2], label: l[0], sublabel: l[1] }))
                    current: calls.vm.vmAudioLang || ""
                    accessibleName: qsTr("Choose a language for your default greeting")
                    onPicked: code => calls.setVm("vmAudioLang", code)
                }
                SettingsParts.Gap { size: 15.6 }
                SettingsParts.Divider {}
                SettingsParts.SubHeading { text: qsTr("Choose what happens when the call is redirected to voicemail"); gapAbove: 15.7 }
                SettingsParts.Gap { size: 10.7 }
                OutlineDropdown {
                    width: 293.3; height: 30
                    options: [{ label: qsTr("Let the caller record a message") }, { label: qsTr("Let the caller record a message or be transferred to someone else") }, { label: qsTr("Play your greeting and end the call") }, { label: qsTr("Play greeting then transfer the call to someone else") }, { label: qsTr("End the call without playing your greeting") }]
                    current: calls.rules.indexOf(calls.rule)
                    placeholder: qsTr("Choose what happens when the call is redirected to voicemail")
                    accessibleName: qsTr("Choose what happens when the call is redirected to voicemail")
                    onPicked: i => calls.pickRule(calls.rules[i])
                }
                // The transfer rules' target (Teams' rg, measured on winpc
                // 2026-11-19): 15.6 under the dropdown, at the body's right.
                SettingsParts.Gap { visible: calls.transferRule; size: 15.6 }
                Item {
                    visible: calls.transferRule
                    width: parent.width; height: transferPicker.height
                    VoicemailTransferPicker {
                        id: transferPicker
                        anchors.right: parent.right
                        targetMri: calls.targetCleared ? "" : calls.targetMri
                        targetName: { const n = Backends.core.peopleNamesJson ? JSON.parse(Backends.core.peopleNamesJson) : ({}); return n[calls.targetMri] || "" }
                        targetPresence: { const n = Backends.chat.peoplePresenceJson ? JSON.parse(Backends.chat.peoplePresenceJson) : ({}); return n[calls.targetMri] || "" }
                        people: { const v = Backends.chat.newChatPeopleJson ? JSON.parse(Backends.chat.newChatPeopleJson) : ({}); return v.items || [] }
                        peopleQuery: { const v = Backends.chat.newChatPeopleJson ? JSON.parse(Backends.chat.newChatPeopleJson) : ({}); return v.query || "" }
                        onSearch: q => Backends.chat.newChatPeople(q)
                        onPicked: (mri, oid, name) => calls.pickTarget(mri, oid)
                        // Teams' Delete only clears the box (nothing is saved
                        // until someone else is picked).
                        onRemoved: calls.targetCleared = true
                    }
                }
                SettingsParts.Gap { size: 15.6 }
                SettingsParts.Divider {}
                SettingsParts.Gap { size: 15.7 }
                SettingsParts.ButtonRow {
                    label: qsTr("Set up text-to-speech customized greeting option")
                    sublabel: qsTr("If you\u2019ve recorded a greeting, it\u2019ll override this option.")
                    buttonText: calls.vm.vmDefaultGreetingPromptOverwrite ? qsTr("Edit custom greeting") : qsTr("Write a custom greeting")
                    onClicked: { greetingDialog.oof = false; greetingDialog.show(calls.vm.vmDefaultGreetingPromptOverwrite || "") }
                }
                
            }
            Text {
                visible: root.page === "calls" && !root.subPage
                text: qsTr("Out-of-office voicemail")
                font.family: root.th.font; font.pixelSize: 16; font.weight: Font.DemiBold; lineHeight: 22; lineHeightMode: Text.FixedHeight
                color: root.th.text
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            SettingsParts.Card {
                visible: root.page === "calls" && !root.subPage
                icon: "voicemail-arrow-back-20"; title: qsTr("Out-of-office voicemail")
                SettingsParts.SubHeading { text: qsTr("When should your greeting play") }
                SettingsParts.Gap { size: 15 }
                SettingsParts.CheckRow { label: qsTr("All the time"); checked: calls.vm.vmUseOof === true; onToggled: v => calls.setVm("vmUseOof", v) }
                SettingsParts.CheckRow { label: qsTr("When Outlook automatic replies are on"); checked: calls.vm.vmUseAutoRepliesForOof === true; onToggled: v => calls.setVm("vmUseAutoRepliesForOof", v) }
                SettingsParts.ButtonRow {
                    label: qsTr("Your custom greeting")
                    buttonText: calls.vm.vmDefaultOofGreetingPromptOverwrite ? qsTr("Edit custom greeting") : qsTr("Write a custom greeting")
                    onClicked: { greetingDialog.oof = true; greetingDialog.show(calls.vm.vmDefaultOofGreetingPromptOverwrite || "") }
                }
                
            }
            // Teams 26304's Call group and Delegates cards (Teams Phone
            // users where the calling policy allows them; measured on
            // winpc 2026-11-21): "Add a call group" / "Add a delegate", or
            // Manage with the members' pictures (the call group's under
            // "Ring everyone at once:" / "Ring in the order below:").
            Text {
                visible: root.page === "calls" && !root.subPage && fwd.ev && fwd.pol.allowCallGroups === true
                text: qsTr("Call group")
                font.family: root.th.font; font.pixelSize: 16; font.weight: Font.DemiBold; lineHeight: 22; lineHeightMode: Text.FixedHeight
                color: root.th.text
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            SettingsParts.Card {
                id: cgCard
                visible: root.page === "calls" && !root.subPage && fwd.ev && fwd.pol.allowCallGroups === true
                readonly property var members: (fwd.r.callGroupDetails || {}).targets || []
                icon: "people-team-20"; title: qsTr("Call group")
                subtitle: qsTr("Call group members can receive calls on your behalf.")
                trailing: Component { SettingsParts.Button { label: cgCard.members.length ? qsTr("Manage") : qsTr("Add a call group"); onClicked: root.subPage = "callGroup" } }
                Column {
                    visible: cgCard.members.length > 0
                    width: parent.width
                    Text {
                        width: parent.width; height: 26
                        text: ((fwd.r.callGroupDetails || {}).callOrder || "").toLowerCase() === "inorder" ? qsTr("Ring in the order below:") : qsTr("Ring everyone at once:")
                        font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text
                    }
                    MemberPictures { mris: cgCard.members }
                }
            }
            Text {
                visible: root.page === "calls" && !root.subPage && fwd.ev && fwd.pol.allowDelegation === true
                text: qsTr("Delegates")
                font.family: root.th.font; font.pixelSize: 16; font.weight: Font.DemiBold; lineHeight: 22; lineHeightMode: Text.FixedHeight
                color: root.th.text
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            SettingsParts.Card {
                id: dgCard
                visible: root.page === "calls" && !root.subPage && fwd.ev && fwd.pol.allowDelegation === true
                readonly property var list: ((root.mt.delegation || {}).userDelegates || {}).delegates || []
                icon: "people-team-20"; title: qsTr("Delegates")
                subtitle: qsTr("Delegates can make and receive calls on your behalf. They'll be notified when you change call settings to send your calls to them.")
                trailing: Component { SettingsParts.Button { label: dgCard.list.length ? qsTr("Manage") : qsTr("Add a delegate"); onClicked: root.subPage = "delegates" } }
                MemberPictures { visible: dgCard.list.length > 0; mris: dgCard.list.map(d => d.userMri) }
            }

            // ---- Calls › Call group (settings-app kP, measured on winpc
            // 2026-11-21): the card's header with Teams' longer text, "Add
            // a call group member" with the picker (294 x 33.3) at the
            // right, then "Group members" with "Ring:" Everyone at once /
            // In the order below (only for 2–5 members; at most 25) and a
            // row per member: 668 x 48, #F0F0F0, radius 4, the picture 32
            // with presence at 12, the name at 52, Delete at the end. In
            // order, members are dragged into place.
            SettingsParts.Card {
                id: cgPage
                visible: root.page === "calls" && root.subPage === "callGroup"
                readonly property var members: (fwd.r.callGroupDetails || {}).targets || []
                readonly property bool inOrder: ((fwd.r.callGroupDetails || {}).callOrder || "").toLowerCase() === "inorder"
                readonly property bool orderLocked: members.length < 2 || members.length > 5
                property bool full: false
                icon: "people-team-20"; title: qsTr("Call group")
                subtitle: qsTr("Call group members can receive calls on your behalf. Select members to be in your call group and then forward to them whenever you need to.")
                onMembersChanged: Backends.core.resolveNames(JSON.stringify(members.filter(m => !m.startsWith("4:"))))
                Item {
                    width: parent.width; height: cgPicker.height
                    Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Add a call group member"); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                    VoicemailTransferPicker {
                        id: cgPicker
                        anchors.right: parent.right; anchors.rightMargin: 27.3
                        phoneSuggestions: fwd.toPhone
                        exclude: cgPage.members
                        people: { const v = Backends.chat.newChatPeopleJson ? JSON.parse(Backends.chat.newChatPeopleJson) : ({}); return v.items || [] }
                        peopleQuery: { const v = Backends.chat.newChatPeopleJson ? JSON.parse(Backends.chat.newChatPeopleJson) : ({}); return v.query || "" }
                        onSearch: q => Backends.chat.newChatPeople(q)
                        onPicked: (mri, oid, name) => {
                            cgPage.full = cgPage.members.length >= 25
                            if (!cgPage.full) Backends.settings.changeSetting("mt", "callGroup", JSON.stringify({ op: "add", member: mri }))
                            targetMri = ""
                        }
                    }
                }
                Text {
                    visible: cgPage.full
                    text: qsTr("Maximum number of call group members reached")
                    font.family: root.th.font; font.pixelSize: 12; color: root.th.danger
                }
                SettingsParts.Gap { visible: cgPage.members.length > 0; size: 24 }
                Item {
                    visible: cgPage.members.length > 0
                    width: parent.width - 27.3; height: 30
                    Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Group members"); font.family: root.th.font; font.pixelSize: 14; color: root.th.text; Accessible.role: Accessible.Heading; Accessible.name: text }
                    Row {
                        anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                        spacing: 8
                        Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Ring:"); font.family: root.th.font; font.pixelSize: 12; color: cgPage.orderLocked ? root.th.disabled : root.th.textSecondary }
                        // Teams' subtle dropdown (12/600) with its tooltip.
                        Item {
                            id: ringOrder
                            width: ringText.implicitWidth + 30; height: 30
                            enabled: !cgPage.orderLocked
                            Text { id: ringText; anchors.verticalCenter: parent.verticalCenter; text: cgPage.inOrder ? qsTr("In the order below") : qsTr("Everyone at once"); font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: ringOrder.enabled ? root.th.text : root.th.disabled }
                            FluentIcon { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-20"; size: 20; color: ringOrder.enabled ? root.th.text : root.th.disabled }
                            HoverHandler { id: ringHover; cursorShape: ringOrder.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor }
                            TapHandler { onTapped: ringMenu.open() }
                            ToolTip.visible: ringHover.hovered
                            ToolTip.text: qsTr("Pick the ring order for your call group members to receive your calls")
                            Menu {
                                id: ringMenu
                                y: parent.height
                                MenuItem { text: qsTr("Everyone at once"); onTriggered: Backends.settings.changeSetting("mt", "callGroup", JSON.stringify({ op: "order", order: "simultaneous" })) }
                                MenuItem { text: qsTr("In the order below"); onTriggered: Backends.settings.changeSetting("mt", "callGroup", JSON.stringify({ op: "order", order: "inOrder" })) }
                            }
                            Accessible.role: Accessible.ComboBox
                            Accessible.name: qsTr("Ring order")
                        }
                    }
                }
                SettingsParts.Gap { visible: cgPage.members.length > 0; size: 12 }
                Repeater {
                    model: cgPage.members
                    MemberRow {
                        required property string modelData
                        required property int index
                        mri: modelData
                        draggable: cgPage.inOrder
                        bottomGap: index < cgPage.members.length - 1 ? 8 : 0
                        onRemove: Backends.settings.changeSetting("mt", "callGroup", JSON.stringify({ op: "remove", member: modelData }))
                        onMoveTo: to => Backends.settings.changeSetting("mt", "callGroup", JSON.stringify({ op: "move", member: modelData, to: Math.max(0, Math.min(cgPage.members.length - 1, index + to)) }))
                    }
                }
            }

            // ---- Calls › Manage delegates (settings-app delegation page,
            // measured on winpc 2026-11-21): "Add a delegate" with the
            // picker; "Your delegates": each an expander (#F0F0F0 header,
            // 48 tall, chevron, picture 32, name, Delete; the open panel
            // #FAFAFA with Make calls / Receive calls / Change call and
            // delegate settings / Pick up held calls / Join active calls),
            // then "Announce when delegates join the call".
            SettingsParts.Card {
                id: dgPage
                visible: root.page === "calls" && root.subPage === "delegates"
                readonly property var list: ((root.mt.delegation || {}).userDelegates || {}).delegates || []
                readonly property var delegators: ((root.mt.delegation || {}).userDelegators || {}).delegators || []
                property string open: ""
                icon: "people-team-20"; title: qsTr("Add a delegate")
                subtitle: qsTr("Delegates can receive and make calls on your behalf. Once you add a delegate, select them to choose what they can do.")
                onListChanged: Backends.core.resolveNames(JSON.stringify(list.map(d => d.userMri)))
                Item {
                    width: parent.width; height: dgPicker.height
                    Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Add a delegate"); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                    VoicemailTransferPicker {
                        id: dgPicker
                        anchors.right: parent.right; anchors.rightMargin: 27.3
                        phoneSuggestions: false
                        exclude: dgPage.list.map(d => d.userMri)
                        people: { const v = Backends.chat.newChatPeopleJson ? JSON.parse(Backends.chat.newChatPeopleJson) : ({}); return v.items || [] }
                        peopleQuery: { const v = Backends.chat.newChatPeopleJson ? JSON.parse(Backends.chat.newChatPeopleJson) : ({}); return v.query || "" }
                        onSearch: q => Backends.chat.newChatPeople(q)
                        onPicked: (mri, oid, name) => {
                            dgPage.circular = dgPage.delegators.some(d => d.userMri === mri)
                            if (!dgPage.circular) { Backends.settings.changeSetting("mt", "delegate", JSON.stringify({ op: "add", mri: mri })); dgPage.open = mri }
                            targetMri = ""
                        }
                    }
                }
                property bool circular: false
                Text {
                    visible: dgPage.circular
                    text: qsTr("You're a delegate for this person. They can't be your delegate.")
                    font.family: root.th.font; font.pixelSize: 12; color: root.th.danger
                }
                SettingsParts.Gap { visible: dgPage.list.length > 0; size: 24 }
                Text { visible: dgPage.list.length > 0; height: 18.7; text: qsTr("Your delegates"); font.family: root.th.font; font.pixelSize: 14; color: root.th.text; Accessible.role: Accessible.Heading; Accessible.name: text }
                SettingsParts.Gap { visible: dgPage.list.length > 0; size: 16.7 }
                Repeater {
                    model: dgPage.list
                    Column {
                        id: dgRow
                        required property var modelData
                        required property int index
                        readonly property bool expanded: dgPage.open === modelData.userMri
                        width: parent.width - 27.3
                        MemberRow {
                            width: parent.width
                            mri: dgRow.modelData.userMri
                            expander: true
                            expanded: dgRow.expanded
                            onToggle: dgPage.open = dgRow.expanded ? "" : dgRow.modelData.userMri
                            onRemove: Backends.settings.changeSetting("mt", "delegate", JSON.stringify({ op: "remove", mri: dgRow.modelData.userMri }))
                        }
                        Rectangle {
                            visible: dgRow.expanded
                            width: parent.width; height: visible ? 190 : 0
                            color: root.th.pick("#FAFAFA", "#1F1F1F", "#000000")
                            Column {
                                x: 22; y: 8
                                Repeater {
                                    model: [["makeCalls", qsTr("Make calls")], ["receiveCalls", qsTr("Receive calls")], ["manageSettings", qsTr("Change call and delegate settings")], ["pickUpHeldCalls", qsTr("Pick up held calls")], ["joinActiveCalls", qsTr("Join active calls")]]
                                    SettingsParts.CheckRow {
                                        required property var modelData
                                        width: 500; rowHeight: 33
                                        label: modelData[1]
                                        checked: ((dgRow.modelData.allowedActions || {})[modelData[0]]) === true
                                        onToggled: on => Backends.settings.changeSetting("mt", "delegate", JSON.stringify({ op: "action", mri: dgRow.modelData.userMri, action: modelData[0], on: on }))
                                    }
                                }
                            }
                        }
                        SettingsParts.Gap { size: dgRow.index < dgPage.list.length - 1 ? 8 : 0 }
                    }
                }
                SettingsParts.Gap { visible: dgPage.list.length > 0; size: 15 }
                SettingsParts.SwitchRow {
                    visible: dgPage.list.length > 0
                    label: qsTr("Announce when delegates join the call")
                    sublabel: qsTr("You will only be notified when delegates join an active call.")
                    on: (root.mt.delegation || {}).playWarningTone === true
                    onToggled: v => Backends.settings.changeSetting("mt", "delegate", JSON.stringify({ op: "tone", on: v }))
                }
            }

            // ---- Calls › Intelligent call delegation (Teams'
            // personal-attendant-settings, measured on winpc 2026-11-21):
            // the switch card (Active / Inactive with its dot) where the
            // policy lets you choose; when on, Call handling, Personalization,
            // Skills and Notifications, each collapsible. Saved as Teams'
            // whole personalAttendantSettings.
            SettingsParts.Card {
                visible: root.page === "calls" && root.subPage === "attendant"
                image: "../assets/illustrations/personal-attendant-avatar.svg"; title: qsTr("Intelligent call delegation")
                subtitle: qsTr("An AI-powered tool that answers, routes, and filters calls on your behalf.")
                Item {
                    visible: pa.userChoice
                    width: parent.width - 27.3; height: 36
                    Rectangle { x: 0; anchors.verticalCenter: parent.verticalCenter; width: 10; height: 10; radius: 5; color: pa.on ? "#0E700E" : "transparent"; border.width: pa.on ? 0 : 0.67; border.color: root.th.pick("#707070", "#ADADAD", "#FFFFFF") }
                    Text { x: 22; anchors.verticalCenter: parent.verticalCenter; text: pa.on ? qsTr("Active") : qsTr("Inactive"); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                    SettingsParts.Toggle { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; on: pa.on; accessibleName: qsTr("Intelligent call delegation"); onToggled: v => pa.set({ isEnabled: v }) }
                }
            }
            SettingsParts.Card {
                id: paHandling
                visible: root.page === "calls" && root.subPage === "attendant" && pa.shown
                property bool collapsed: false
                icon: "call-inbound-20"; title: qsTr("Call handling")
                subtitle: qsTr("Control how your calls are managed. Any call you don’t answer will be handled on your behalf.")
                trailing: Component { CollapseButton { collapsed: paHandling.collapsed; onClicked: paHandling.collapsed = !paHandling.collapsed } }
                Column {
                    visible: !paHandling.collapsed
                    width: parent.width
                    SettingsParts.SubHeading { visible: pa.extUser; text: qsTr("Choose how external calls are handled") }
                    SettingsParts.Gap { visible: pa.extUser; size: 10.7 }
                    OutlineDropdown {
                        visible: pa.extUser
                        width: 293.3; height: 30
                        options: [{ label: qsTr("Automatically answer calls") }, { label: qsTr("Let calls ring me first") }]
                        current: pa.externalManual ? 1 : 0
                        accessibleName: qsTr("Choose how external calls are handled")
                        onPicked: i => pa.set(i === 0 ? { enableInboundFederatedCalls: true, enableInboundPSTNCalls: true, enableManualExternalCalls: false } : { enableInboundFederatedCalls: false, enableInboundPSTNCalls: false, enableManualExternalCalls: true })
                    }
                    SettingsParts.SubHeading { visible: pa.intUser; text: qsTr("Choose how internal calls are handled"); gapAbove: pa.extUser ? 16.6 : 0 }
                    SettingsParts.Gap { visible: pa.intUser; size: 10.7 }
                    OutlineDropdown {
                        visible: pa.intUser
                        width: 293.3; height: 30
                        options: [{ label: qsTr("Automatically answer calls") }, { label: qsTr("Let calls ring me first") }]
                        current: pa.internalManual ? 1 : 0
                        accessibleName: qsTr("Choose how internal calls are handled")
                        onPicked: i => pa.set(i === 0 ? { enableInboundInternalCalls: true, enableManualInternalCalls: false } : { enableInboundInternalCalls: false, enableManualInternalCalls: true })
                    }
                    SettingsParts.Gap { size: 16.7 }
                    // VIPs: your priority contacts (Privacy ▸ Manage priority
                    // access), their pictures and Edit.
                    SettingsParts.ButtonRow {
                        label: qsTr("VIPs")
                        sublabel: qsTr("Calls from these people go straight to you. Any call you don't answer will be handled on your behalf.")
                        buttonText: qsTr("Edit")
                        onClicked: root.launchSection("privacy_manage_priority_access")
                    }
                }
            }
            // Personalization (Teams 26304, measured on winpc 2026-11-21:
            // the Wand card between Call handling and Skills): Voice and
            // greeting and Custom instructions open their sub-pages; the
            // test call (Teams' enableTestCallToPA) calls your intelligent
            // call delegation. Rows 15 above and below a divider.
            SettingsParts.Card {
                id: paPersonal
                visible: root.page === "calls" && root.subPage === "attendant" && pa.shown
                property bool collapsed: false
                icon: "wand-20"; title: qsTr("Personalization")
                trailing: Component { CollapseButton { collapsed: paPersonal.collapsed; onClicked: paPersonal.collapsed = !paPersonal.collapsed } }
                Column {
                    visible: !paPersonal.collapsed
                    width: parent.width
                    spacing: 15
                    SettingsParts.ButtonRow {
                        label: qsTr("Voice and greeting")
                        sublabel: qsTr("Choose the voice, tone, and greeting style that represents you during your calls.")
                        buttonText: qsTr("Manage")
                        onClicked: root.launchSection("personal_attendant_custom_greeting_title")
                    }
                    SettingsParts.Divider {}
                    SettingsParts.ButtonRow {
                        label: qsTr("Custom instructions")
                        sublabel: qsTr("Provide instructions for handling calls, conversations, follow-ups, and spam. Avoid confidential information. Not all instructions may be applied.")
                        buttonText: qsTr("Manage")
                        onClicked: root.launchSection("personal_attendant_custom_instructions_title")
                    }
                    SettingsParts.Divider { visible: pa.testCall }
                    PaTestCallRow { visible: pa.testCall }
                }
            }
            SettingsParts.Card {
                id: paSkills
                visible: root.page === "calls" && root.subPage === "attendant" && pa.shown && (pa.spam || pa.recording || pa.bookings)
                property bool collapsed: false
                icon: "task-list-ltr-20"; title: qsTr("Skills")
                trailing: Component { CollapseButton { collapsed: paSkills.collapsed; onClicked: paSkills.collapsed = !paSkills.collapsed } }
                Column {
                    visible: !paSkills.collapsed
                    width: parent.width
                    spacing: 15
                    // Follow-ups (where the policy allows calendar bookings):
                    // Teams' manage-hours sub-page.
                    SettingsParts.ButtonRow {
                        visible: pa.bookings
                        label: qsTr("Follow-ups", "calling:k8op0q77j")
                        sublabel: qsTr("Allow anyone to check your availability and book appointments on your calendar. Follow-ups can be joined through OST.")
                        buttonText: qsTr("Manage", "calling:kfwqy6pi")
                        onClicked: root.launchSection("personal_attendant_booking_manage_hours")
                    }
                    SettingsParts.Divider { visible: pa.bookings && (pa.spam || pa.recording) }
                    SettingsParts.SwitchRow { visible: pa.spam; label: qsTr("Prevent suspected spam calls from disturbing you"); on: pa.s.enableCallScreening !== false; onToggled: v => pa.set({ enableCallScreening: v }) }
                    SettingsParts.Divider { visible: pa.spam && pa.recording }
                    SettingsParts.SwitchRow { visible: pa.recording; label: qsTr("Save transcriptions and recordings for all screened calls"); on: pa.s.enableAutomaticRecording === true && pa.s.enableAutomaticTranscription === true; onToggled: v => pa.set({ enableAutomaticRecording: v, enableAutomaticTranscription: v }) }
                }
            }
            SettingsParts.Card {
                id: paNotif
                visible: root.page === "calls" && root.subPage === "attendant" && pa.shown
                property bool collapsed: false
                icon: "alert-badge-20"; title: qsTr("Notifications")
                trailing: Component { CollapseButton { collapsed: paNotif.collapsed; onClicked: paNotif.collapsed = !paNotif.collapsed } }
                SettingsParts.SwitchRow { visible: !paNotif.collapsed; label: qsTr("Display banner for answered calls"); on: pa.s.enableScreeningNotification === true; onToggled: v => pa.set({ enableScreeningNotification: v }) }
            }
            // ---- Calls › Intelligent call delegation › Voice and greeting
            // (Teams' personal-attendant-customize, measured on winpc
            // 2026-11-21): one card, the default language (Teams' ECS
            // personalAttendantSupportedLanguages; saved as defaultLanguage),
            // the greeting message (kept with the custom instructions in
            // calleeName, Base64 of UTF-8 JSON) and the test call. ----
            SettingsParts.Card {
                visible: root.page === "calls" && root.subPage === "attendantGreeting" && pa.shown
                icon: "person-voice-20"; title: qsTr("Voice and greeting", "calling:k1az4nf6p")
                subtitle: qsTr("Choose the voice, tone, and greeting style that represents you during your calls.")
                Column {
                    width: parent.width
                    spacing: 15.7
                    Column {
                        width: parent.width
                        spacing: 10.7
                        SettingsParts.SubHeading { text: qsTr("Choose the default language") }
                        OutlineDropdown {
                            width: 293.3; height: 30
                            options: pa.languages.map(l => ({ label: l.name }))
                            current: Math.max(0, pa.languages.findIndex(l => l.code === pa.languageCode))
                            accessibleName: qsTr("Choose the default language")
                            onPicked: i => pa.set({ defaultLanguage: pa.languages[i].code })
                        }
                    }
                    SettingsParts.ButtonRow {
                        label: qsTr("Customize greeting message")
                        sublabel: qsTr("Write the exact message you want intelligent call delegation to use when answering calls.")
                        buttonText: (pa.custom.customGreeting || "").trim().length > 0 ? qsTr("Edit greeting message") : qsTr("Write a greeting message")
                        onClicked: paGreetingDialog.show(pa.custom.customGreeting || "")
                    }
                    PaTestCallRow { visible: pa.testCall }
                }
            }
            GreetingDialog {
                id: paGreetingDialog
                title: qsTr("Customize greeting message")
                // Teams' placeholder names your first name, else its generic
                // example.
                placeholder: {
                    const first = (Backends.core.userName || "").trim().split(/\s+/)[0] || ""
                    return first ? qsTr("Type your greeting message here:\n• E.g.: \"Hi, you've reached %1. I'm not available right now — please leave your name and reason for calling and I'll get back to you as soon as I can.\"").arg(first)
                                 : qsTr("Hi you've reached [owner's name]'s line. I'm their AI delegate. Who am I speaking with?")
                }
                maxLength: 200
                lengthError: qsTr("Greeting cannot exceed 200 characters")
                boxWidth: 650.67; boxHeight: 120; boxX: 24.67; boxY: 70.67
                onSaved: text => pa.setCustom({ customGreeting: text })
            }

            // ---- … › Custom instructions (measured on winpc 2026-11-21):
            // the question, the instructions box (676.7 x 220), the prompt
            // box with Teams' categories and their suggestions, the AI notice
            // and feedback, the count, the test call and Save. Saved as
            // customInstructions (with useCustomInstructions) in calleeName;
            // people are kept as Teams' <route|contact name mri tenantId>
            // tags and shown as Teams' pills (measured on winpc 2026-11-22:
            // an uneditable inline box, 23.33 tall, margin 0 2, padding 1 8
            // 1 4, a 0.67 NeutralStroke2 border, radius 4, NeutralBackground3,
            // a 16 px Call (brand) or ContactCard (PalettePurpleForeground2)
            // icon, 2, then the name 12 px; vertical-align middle). ----
            SettingsParts.Card {
                id: ciCard
                visible: root.page === "calls" && root.subPage === "attendantInstructions" && pa.shown
                icon: "task-list-ltr-20"; title: qsTr("Custom instructions")
                subtitle: qsTr("Provide instructions for handling calls, conversations, follow-ups, and spam. Avoid confidential information. Not all instructions may be applied.")
                bodyGap: 16
                // Teams' personalAttendantConfiguration.customInstructions.maxLength, else 10000.
                readonly property int maxLen: { let c = null; try { c = JSON.parse(Backends.core.ecsSetting("calling", "personalAttendantConfiguration") || "null") } catch (e) {} return c && c.customInstructions && c.customInstructions.maxLength > 0 ? c.customInstructions.maxLength : 10000 }
                readonly property string saved: pa.custom.customInstructions || ""
                property string tab: ""
                property bool saving: false
                property bool failed: false
                // The text as Teams stores it (each pill as its tag), and
                // where the pills sit in the box.
                property string rawText: ""
                property var boxes: []
                // A pill's room: the pill (0.67 + 4 + icon 16 + 2 + name + 8
                // + 0.67) and its 2 px margins.
                function chip(kind, name, mri, tenantId) {
                    chipName.text = name
                    return { kind: kind, name: name, mri: mri, tenantId: tenantId, w: 31.33 + chipName.advanceWidth + 4, h: 23.33 }
                }
                function load(raw) {
                    const parts = []
                    const re = /<(route|contact)\s+name="([^"]*)"\s+mri="([^"]*)"\s+tenantId="([^"]*)">/g
                    let last = 0, m
                    while ((m = re.exec(raw)) !== null) {
                        if (m.index > last) parts.push({ text: raw.slice(last, m.index) })
                        parts.push(chip(m[1], m[2], m[3], m[4]))
                        last = m.index + m[0].length
                    }
                    if (last < raw.length) parts.push({ text: raw.slice(last) })
                    ciRich.chipsLoad(JSON.stringify(parts))
                    refresh()
                }
                function refresh() {
                    rawText = ciRich.chipsRaw()
                    try { boxes = JSON.parse(ciRich.chipBoxes()) } catch (e) { boxes = [] }
                }
                onSavedChanged: load(saved)
                onVisibleChanged: if (visible) { load(saved); tab = ""; failed = false }
                readonly property int length: rawText.length
                readonly property bool tooLong: rawText.trim().length > maxLen
                readonly property bool unchanged: rawText.trim() === saved
                TextMetrics { id: chipName; font.family: root.th.font; font.pixelSize: 12 }
                FontMetrics { id: ciFont; font: ciArea.font }
                Column {
                    width: parent.width - 27.3
                    topPadding: 8; bottomPadding: 16
                    spacing: 12
                    Text { width: parent.width; text: qsTr("Write your custom instructions or select a prompt"); font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text }
                    Rectangle {
                        width: parent.width; height: 220; radius: 4
                        color: root.th.surface
                        border.color: ciArea.activeFocus ? root.th.brand : root.th.stroke; border.width: 0.67
                        Flickable {
                            id: ciFlick
                            x: 12; y: 8; width: parent.width - 24; height: parent.height - 16
                            contentHeight: ciArea.contentHeight; clip: true
                            boundsBehavior: Flickable.StopAtBounds
                            TextEdit {
                                id: ciArea
                                width: ciFlick.width
                                wrapMode: TextEdit.Wrap
                                textFormat: TextEdit.PlainText
                                font.family: root.th.font; font.pixelSize: 14; color: root.th.text
                                selectByMouse: true
                                onCursorRectangleChanged: {
                                    if (cursorRectangle.y < ciFlick.contentY) ciFlick.contentY = cursorRectangle.y
                                    else if (cursorRectangle.y + cursorRectangle.height > ciFlick.contentY + ciFlick.height) ciFlick.contentY = cursorRectangle.y + cursorRectangle.height - ciFlick.height
                                }
                                onTextChanged: ciCard.refresh()
                                onWidthChanged: ciCard.refresh()
                                // An "@" typed at a word's start offers
                                // Teams' two mentions (a call transfer target
                                // or a contact to share); it stays as typed
                                // until a person replaces it.
                                Keys.onPressed: e => {
                                    if (e.text !== "@") return
                                    const before = ciArea.cursorPosition > 0 ? ciArea.getText(ciArea.cursorPosition - 1, ciArea.cursorPosition) : ""
                                    if (before && !/\s|\uFFFC/.test(before)) return
                                    Qt.callLater(() => { ciMention.at = ciArea.cursorPosition - 1; ciMention.open() })
                                }
                                Accessible.role: Accessible.EditableText
                                Accessible.name: qsTr("Write your custom instructions or select a prompt")
                                RichText { id: ciRich }
                                // The pills, over the room their characters
                                // take in the text.
                                Repeater {
                                    model: ciCard.boxes
                                    Rectangle {
                                        id: pill
                                        required property var modelData
                                        readonly property bool route: modelData.kind === "route"
                                        readonly property bool picked: ciArea.selectionStart <= modelData.pos && modelData.pos < ciArea.selectionEnd
                                        x: modelData.x + 2
                                        y: modelData.base - ciFont.xHeight / 2 - height / 2
                                        width: modelData.w - 4; height: modelData.h
                                        radius: 4
                                        color: root.th.pick("#F5F5F5", "#141414", "#000000")
                                        border.width: 0.67; border.color: root.th.divider
                                        Row {
                                            x: 4.67; anchors.verticalCenter: parent.verticalCenter
                                            spacing: 2
                                            FluentIcon {
                                                anchors.verticalCenter: parent.verticalCenter
                                                name: pill.route ? "call-20" : "contact-card-20"; size: 16
                                                color: root.th.onFill(pill, pill.route ? root.th.brand : root.th.pick("#341A51", "#C6B1DE", "#FFFFFF"))
                                            }
                                            Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: pill.modelData.name; font.family: root.th.font; font.pixelSize: 12; lineHeight: 20; lineHeightMode: Text.FixedHeight; verticalAlignment: Text.AlignVCenter; color: root.th.onFill(pill, root.th.text) }
                                        }
                                        // Selected with the text around it.
                                        Rectangle { anchors.fill: parent; radius: 4; visible: pill.picked; color: ciArea.selectionColor; opacity: 0.4 }
                                    }
                                }
                            }
                        }
                        MenuPopup {
                            id: ciMention
                            property int at: 0
                            property string kind: "route"
                            // Under the "@" (Teams: at its left, its bottom).
                            readonly property rect anchorRect: ciArea.positionToRectangle(at)
                            x: 12 + anchorRect.x; y: Math.min(parent.height - 8, 8 + anchorRect.y + anchorRect.height - ciFlick.contentY)
                            items: [{ label: qsTr("Add call transfer target"), icon: "call-20" }, { label: qsTr("Share contact"), icon: "contact-card-20" }]
                            onPicked: i => { kind = i === 0 ? "route" : "contact"; ciPicker.open() }
                        }
                        Popup {
                            id: ciPicker
                            // (No meeting's people: a setting; what is typed in it stays when a
                            // meeting's masking tightens. TASK-0642.)
                            property bool keepOnMasking: true
                            x: 12; y: ciMention.y
                            width: 320; padding: 8
                            background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
                            VoicemailTransferPicker {
                                id: ciPeople
                                width: 300
                                placeholder: qsTr("Search for a person")
                                people: { const v = Backends.chat.newChatPeopleJson ? JSON.parse(Backends.chat.newChatPeopleJson) : ({}); return v.items || [] }
                                peopleQuery: { const v = Backends.chat.newChatPeopleJson ? JSON.parse(Backends.chat.newChatPeopleJson) : ({}); return v.query || "" }
                                onSearch: q => Backends.chat.newChatPeople(q)
                                onPicked: (mri, oid, name) => {
                                    // The person's pill takes the "@"'s place,
                                    // a space after it (Teams' Z).
                                    const clean = (name || "").replace(/"/g, "")
                                    const atSign = ciArea.getText(ciMention.at, ciMention.at + 1) === "@"
                                    const pos = ciRich.chipInsert(ciMention.at, ciMention.at + (atSign ? 1 : 0), JSON.stringify(ciCard.chip(ciMention.kind, clean, mri, Backends.core.tenantId())))
                                    ciPicker.close(); targetMri = ""
                                    ciArea.forceActiveFocus()
                                    if (pos >= 0) ciArea.cursorPosition = pos
                                    ciCard.refresh()
                                }
                            }
                            onOpened: ciPeople.forceActiveFocus()
                        }
                    }
                    // The prompt box: Teams' categories (Call handling only
                    // with ECS enablePACallRoutingInstructions); a picked one
                    // lists its suggestions, a suggestion adds its line.
                    Rectangle {
                        id: promptBox
                        width: parent.width; height: promptCol.height + 16; radius: 4
                        color: root.th.surface
                        border.color: ciCard.tab ? root.th.stroke : "transparent"; border.width: 0.67
                        Column {
                            id: promptCol
                            x: 12.67; y: 8.67; width: parent.width - 25.33
                            spacing: 8
                            Row {
                                spacing: 8
                                Repeater {
                                    model: pa.instructionTabs
                                    Rectangle {
                                        id: ciPill
                                        required property var modelData
                                        readonly property bool on: ciCard.tab === modelData.key
                                        width: Math.max(96, pillText.implicitWidth + 24); height: 31.33; radius: height / 2
                                        color: on ? (pillHover.hovered ? root.th.brandHover : root.th.brandFill) : pillHover.hovered ? root.th.menuHover : "transparent"
                                        border.color: on ? "transparent" : root.th.stroke; border.width: 0.67
                                        Text { id: pillText; anchors.centerIn: parent; textFormat: Text.PlainText; text: ciPill.modelData.label; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(ciPill, ciPill.on ? "#FFFFFF" : root.th.text) }
                                        HoverHandler { id: pillHover; cursorShape: Qt.PointingHandCursor }
                                        TapHandler { onTapped: ciCard.tab = ciPill.modelData.key }
                                        Accessible.role: Accessible.Button
                                        Accessible.name: ciPill.modelData.label
                                        Accessible.checked: ciPill.on
                                    }
                                }
                            }
                            Repeater {
                                model: pa.suggestions.filter(c => c.category === ciCard.tab)
                                Rectangle {
                                    id: sug
                                    required property var modelData
                                    width: Math.min(promptCol.width, sugText.implicitWidth + 26); height: Math.max(46, sugText.height + 9.33); radius: 8
                                    color: sugHover.hovered ? root.th.rowHover : root.th.surface
                                    Text {
                                        id: sugText
                                        x: 12.67; anchors.verticalCenter: parent.verticalCenter
                                        width: Math.min(implicitWidth, promptCol.width - 26)
                                        wrapMode: Text.Wrap
                                        textFormat: Text.StyledText
                                        // Teams shows its [placeholders] bold in brand colour.
                                        text: root.th.esc(sug.modelData.text).replace(/\[([^\]]*)\]/g, "<b><font color=\"" + root.th.brandForeground1 + "\">[$1]</font></b>")
                                        font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                                        color: root.th.text
                                    }
                                    HoverHandler { id: sugHover; cursorShape: Qt.PointingHandCursor }
                                    TapHandler {
                                        onTapped: {
                                            const cur = ciCard.rawText.replace(/\n+$/, "")
                                            ciCard.load(cur.trim().length === 0 ? sug.modelData.text : cur + "\n" + sug.modelData.text)
                                            ciCard.failed = false
                                        }
                                    }
                                    Accessible.role: Accessible.Button
                                    Accessible.name: sug.modelData.text
                                }
                            }
                        }
                        TapHandler { enabled: !!ciCard.tab; onTapped: {} }
                    }
                    // The AI notice and Teams' feedback thumbs.
                    Row {
                        spacing: 8
                        Rectangle {
                            height: 20; width: aiRow.implicitWidth + 16; radius: 4
                            anchors.verticalCenter: parent.verticalCenter
                            color: root.th.pick("#E8EBFA", "#2F2F4A", "#000000")
                            Row {
                                id: aiRow
                                x: 6; anchors.verticalCenter: parent.verticalCenter
                                spacing: 4
                                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "sparkle-12"; size: 12; color: root.th.brandForeground1 }
                                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Instructions are AI-generated and may not always behave exactly as described"); font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.th.brandForeground1 }
                            }
                        }
                        Row {
                            spacing: 4
                            PaIconButton { icon: "thumb-like-20"; label: qsTr("This was helpful"); onClicked: root.feedbackRequested("like", "PERSONAL_ATTENDANT_CALLEE_FEEDBACK", "PACustomInstructions") }
                            PaIconButton { icon: "thumb-dislike-20"; label: qsTr("This was not helpful"); onClicked: root.feedbackRequested("dislike", "PERSONAL_ATTENDANT_CALLEE_FEEDBACK", "PACustomInstructions") }
                        }
                    }
                    Item {
                        width: parent.width; height: 31.33
                        Row {
                            anchors.right: parent.right
                            spacing: 12
                            Text {
                                anchors.verticalCenter: parent.verticalCenter
                                textFormat: Text.PlainText
                                text: ciCard.tooLong ? qsTr("Length limit exceeded. %1/%2 characters.").arg(ciCard.length).arg(ciCard.maxLen) : qsTr("%1/%2 characters").arg(ciCard.length).arg(ciCard.maxLen)
                                font.family: root.th.font; font.pixelSize: 12; color: ciCard.tooLong ? root.th.danger : root.th.textSecondary
                            }
                            SettingsParts.Button { visible: pa.testCall; icon: "video-person-call-20"; label: qsTr("Make a test call"); onClicked: Backends.call.callPersonalAttendant() }
                            SettingsParts.Button {
                                primary: true
                                enabled: !ciCard.unchanged && !ciCard.tooLong && !ciCard.saving
                                label: qsTr("Save", "calling:k7u4ogu40")
                                onClicked: { pa.setCustom({ customInstructions: ciCard.rawText.trim(), useCustomInstructions: true }) }
                            }
                        }
                    }
                    Text {
                        visible: ciCard.failed
                        width: parent.width; wrapMode: Text.Wrap
                        text: qsTr("Failed to update custom instructions. Please try again.")
                        font.family: root.th.font; font.pixelSize: 12; color: root.th.danger
                    }
                }
            }

            // ---- … › Follow-ups (Teams' personal-attendant-manage-hours,
            // measured on winpc 2026-11-21): scheduling on/off
            // (enableBookingCalendar), then the booking page's length, lead
            // time, how far ahead and the hours (your work hours, or custom
            // hours per day: up to five 15-minute-step slots, 9–5 on
            // weekdays to start), each saved at once with Teams'
            // updateBookingService; rows 110 apart between dividers. ----
            SettingsParts.Card {
                id: fuCard
                visible: root.page === "calls" && root.subPage === "attendantHours" && pa.shown
                icon: "calendar-edit-20"; title: qsTr("Follow-ups", "calling:k8op0q77j")
                subtitle: qsTr("Allow anyone to check your availability and book appointments on your calendar. Follow-ups can be joined through OST.")
                readonly property var b: root.mt.bookings || ({})
                readonly property bool on: pa.s.enableBookingCalendar === true
                readonly property var durations: [["PT15M", qsTr("15 mins")], ["PT30M", qsTr("30 mins")], ["PT45M", qsTr("45 mins")], ["PT1H", qsTr("1 hr", "calling:k1k7srxwz")]]
                readonly property var leads: [["PT1H", qsTr("1 hr", "calling:k7msymmhf")], ["PT8H", qsTr("8 hrs")], ["PT12H", qsTr("12 hrs")], ["PT24H", qsTr("1 day")], ["PT48H", qsTr("2 days")]]
                readonly property var advances: [["P7D", qsTr("7 days")], ["P14D", qsTr("14 days")], ["P30D", qsTr("30 days")], ["P60D", qsTr("60 days")], ["P90D", qsTr("90 days")]]
                // ISO durations as Teams reads them (minutes / hours / days).
                function minutes(iso) { const m = /P(?:(\d+)D)?(?:T(?:(\d+)H)?(?:(\d+)M)?)?/.exec(iso || ""); return m ? (+(m[1] || 0)) * 1440 + (+(m[2] || 0)) * 60 + (+(m[3] || 0)) : 0 }
                function pick(list, iso, dflt) { const v = minutes(iso); const i = list.findIndex(o => minutes(o[0]) === v); return i >= 0 ? i : dflt }
                function save(patch) { Backends.settings.changeSetting("mt", "bookings", JSON.stringify(patch)) }
                readonly property var days: ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
                // Teams' Xe: the saved hours, else 9–5 on weekdays.
                readonly property var hours: {
                    const bh = ((b.bookingServiceWindows || [])[0] || {}).bookableHours || []
                    if (!bh.length) return days.map(d => ({ day: d, enabled: days.indexOf(d) < 5, timeSlots: days.indexOf(d) < 5 ? [{ start: 540, end: 1020 }] : [] }))
                    return days.map(d => { var e = bh.find(x => x && x.day === d); var s = (e && e.timeSlots || []).map(t => ({ start: t.start || 0, end: t.end || 0 })); return { day: d, enabled: s.length > 0, timeSlots: s } })
                }
                readonly property bool custom: b.hasCustomServiceWindows === true || (((b.bookingServiceWindows || [])[0] || {}).bookableHours || []).length > 0
                function saveHours(list) { save({ hasCustomServiceWindows: true, bookingServiceWindows: [{ bookableHours: list.map(d => ({ day: d.day, timeSlots: d.enabled ? d.timeSlots : [] })) }] }) }
                function clockText(m) { if (m === 1440) return "12:00 AM"; const h = Math.floor(m / 60), mm = String(m % 60).padStart(2, "0"); return (h === 0 ? 12 : h > 12 ? h - 12 : h) + ":" + mm + " " + (h < 12 ? "AM" : "PM") }
                SettingsParts.SwitchRow {
                    label: qsTr("Enable scheduling follow-ups")
                    rowHeight: 49.6
                    on: fuCard.on
                    onToggled: v => pa.set({ enableBookingCalendar: v })
                }
                Repeater {
                    model: fuCard.on ? [
                        { label: qsTr("How long should follow-up events be"), list: fuCard.durations, cur: fuCard.pick(fuCard.durations, fuCard.b.defaultDuration, 1), key: "defaultDuration" },
                        { label: qsTr("How soon can follow-ups be scheduled"), list: fuCard.leads, cur: fuCard.pick(fuCard.leads, fuCard.b.minimumLeadTime, 0), key: "minimumLeadTime" },
                        { label: qsTr("How far in advance can follow-ups be scheduled"), list: fuCard.advances, cur: fuCard.pick(fuCard.advances, fuCard.b.maximumAdvanceTime, 3), key: "maximumAdvanceTime" }
                    ] : []
                    Column {
                        id: fuRow
                        required property var modelData
                        width: parent.width
                        SettingsParts.Divider {}
                        SettingsParts.Gap { size: 25.3 }
                        SettingsParts.SubHeading { textFormat: Text.PlainText; text: fuRow.modelData.label }
                        SettingsParts.Gap { size: 10.7 }
                        OutlineDropdown {
                            width: 293.3; height: 30
                            options: fuRow.modelData.list.map(o => ({ label: o[1] }))
                            current: fuRow.modelData.cur
                            accessibleName: fuRow.modelData.label
                            onPicked: i => { const p = {}; p[fuRow.modelData.key] = fuRow.modelData.list[i][0]; fuCard.save(p) }
                        }
                        SettingsParts.Gap { size: 23.3 }
                    }
                }
                Column {
                    visible: fuCard.on
                    width: parent.width
                    SettingsParts.Divider {}
                    SettingsParts.Gap { size: 25.3 }
                    SettingsParts.SubHeading { text: qsTr("Define available hours") }
                    SettingsParts.Gap { size: 10.7 }
                    OutlineDropdown {
                        width: 293.3; height: 30
                        options: [{ label: qsTr("Use work hours") }, { label: qsTr("Use custom hours") }]
                        current: fuCard.custom ? 1 : 0
                        accessibleName: qsTr("Define available hours")
                        onPicked: i => { if (i === 0) fuCard.save({ hasCustomServiceWindows: false, bookingServiceWindows: [] }); else fuCard.saveHours(fuCard.hours) }
                    }
                    // Custom hours (measured on winpc 2026-11-22): a row per
                    // day (Teams shows the day's English name), 15 below the
                    // one before, with Available / Unavailable 16 before its
                    // switch (8 in from the right); then, 8 apart and
                    // right-aligned, its slots: start "to" end (120 x 32
                    // filled-darker selects, 8 apart), + on the first (while
                    // under five), delete on the others (24 x 23.3, a 20 px
                    // icon that turns brand on hover).
                    Repeater {
                        model: fuCard.custom ? fuCard.hours : []
                        Column {
                            id: dayCol
                            required property var modelData
                            required property int index
                            width: parent.width - 27.3
                            topPadding: 15
                            spacing: 8
                            Item {
                                width: parent.width; height: 36
                                Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: dayCol.modelData.day; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                                Row {
                                    anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter
                                    spacing: 16
                                    Text { anchors.verticalCenter: parent.verticalCenter; text: dayCol.modelData.enabled ? qsTr("Available") : qsTr("Unavailable"); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                                    SettingsParts.Toggle {
                                        anchors.verticalCenter: parent.verticalCenter
                                                            on: dayCol.modelData.enabled
                                        accessibleName: qsTr("%1 availability").arg(dayCol.modelData.day)
                                        onToggled: v => { const l = JSON.parse(JSON.stringify(fuCard.hours)); l[dayCol.index].enabled = v; if (v && !l[dayCol.index].timeSlots.length) l[dayCol.index].timeSlots = [{ start: 540, end: 1020 }]; fuCard.saveHours(l) }
                                    }
                                }
                            }
                            Repeater {
                                model: dayCol.modelData.enabled ? dayCol.modelData.timeSlots : []
                                Row {
                                    id: slotRow
                                    required property var modelData
                                    required property int index
                                    anchors.right: parent ? parent.right : undefined
                                    spacing: 8
                                    readonly property var starts: Array.from({ length: 96 }, (x, i) => i * 15)
                                    function change(start, end) {
                                        const l = JSON.parse(JSON.stringify(fuCard.hours))
                                        l[dayCol.index].timeSlots[slotRow.index] = { start: start, end: end > start ? end : start + 15 }
                                        fuCard.saveHours(l)
                                    }
                                    OutlineDropdown {
                                        width: 120; height: 32; filled: true
                                        options: slotRow.starts.map(m => ({ label: fuCard.clockText(m) }))
                                        current: Math.max(0, slotRow.starts.indexOf(slotRow.modelData.start))
                                        accessibleName: qsTr("%1 start time %2").arg(dayCol.modelData.day).arg(slotRow.index + 1)
                                        onPicked: i => slotRow.change(slotRow.starts[i], slotRow.modelData.end)
                                    }
                                    Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("to"); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                                    OutlineDropdown {
                                        readonly property var ends: slotRow.starts.filter(m => m > slotRow.modelData.start).concat([1440])
                                        width: 120; height: 32; filled: true
                                        options: ends.map(m => ({ label: fuCard.clockText(m) }))
                                        current: Math.max(0, ends.indexOf(slotRow.modelData.end))
                                        accessibleName: qsTr("%1 end time %2").arg(dayCol.modelData.day).arg(slotRow.index + 1)
                                        onPicked: i => slotRow.change(slotRow.modelData.start, ends[i])
                                    }
                                    Rectangle {
                                        id: slotBtn
                                        readonly property bool adds: slotRow.index === 0 && dayCol.modelData.timeSlots.length < 5
                                        readonly property string label: adds ? qsTr("Add time slot for %1").arg(dayCol.modelData.day) : qsTr("Remove time slot %1 for %2").arg(slotRow.index).arg(dayCol.modelData.day)
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: 24; height: 23.33; radius: 4
                                        color: "transparent"
                                        border.width: activeFocus ? 2 : 0; border.color: root.th.text
                                        FluentIcon { anchors.centerIn: parent; name: slotBtn.adds ? "add-20" : "delete-20"; size: 20; color: slotHover.hovered ? root.th.brand : root.th.textStrong }
                                        HoverHandler { id: slotHover; cursorShape: Qt.PointingHandCursor }
                                        TapHandler { onTapped: slotBtn.clicked() }
                                        activeFocusOnTab: true
                                        Keys.onSpacePressed: clicked()
                                        Accessible.role: Accessible.Button
                                        Accessible.name: label
                                        function clicked() {
                                            const l = JSON.parse(JSON.stringify(fuCard.hours))
                                            if (adds) l[dayCol.index].timeSlots.push({ start: 540, end: 1020 })
                                            else l[dayCol.index].timeSlots.splice(slotRow.index, 1)
                                            fuCard.saveHours(l)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            GreetingDialog {
                id: greetingDialog
                property bool oof: false
                onSaved: text => calls.setVm(oof ? "vmDefaultOofGreetingPromptOverwrite" : "vmDefaultGreetingPromptOverwrite", text)
            }

            // ---- Recognition (Teams' biometric-enrollment app, measured on
            // winpc 2026-11-15): two cards 35 apart, 8 lower than other
            // pages' first card; a bold 14 px title over 12/16 secondary
            // text, the consent (or retention) line with Learn More and
            // Privacy Policy, a status badge; the card's top control centred
            // on that text (voice: Start voice capture, which opts you in to
            // passive enrollment, then Opt out; face: Opt out once you have
            // a profile), and the "Create/Update my … profile now" row.
            // Profiles: api::biometric (Teams' biometric service). ----
            Column {
                id: recognition
                objectName: "cardGroup"
                visible: root.page === "recognition"
                width: parent ? parent.width : 790
                topPadding: 8
                spacing: 35
                readonly property var st: Backends.call.recognitionJson ? JSON.parse(Backends.call.recognitionJson) : ({})
                readonly property bool inCall: Backends.call.callState !== "" && Backends.call.callState !== "ended"
                onVisibleChanged: if (visible) Backends.call.loadRecognition()
                // Teams: "You are currently in a meeting…" and no changes.
                Rectangle {
                    visible: recognition.inCall
                    width: parent.width; height: 36; radius: 4
                    color: root.th.pick("#FDF3F4", "#3F1011", "#000000")
                    border.color: root.th.pick("#EEACB2", "#6E0811", "#FFFFFF"); border.width: 0.67
                    FluentIcon { x: 12; anchors.verticalCenter: parent.verticalCenter; name: "error-circle-20-filled"; size: 16; color: root.th.pick("#BC2F32", "#DC626D", "#FFFFFF") }
                    Text { x: 36; anchors.verticalCenter: parent.verticalCenter; text: qsTr("You are currently in a meeting. To modify your profile, please return after your meeting."); font.family: root.th.font; font.pixelSize: 12; color: root.th.text }
                }
                    // Teams' voice card, by whether you have a profile and whether
                // you opted in to keeping it up to date from your calls
                // (passive enrollment):
                // - neither: the consent text and Start voice capture (opt in);
                // - opted in: "Generating voice profile", Opt out, Create;
                // - a profile: "Voice profile complete", Export, Opt out (i),
                //   and the opt-in section;
                // - both: "Voice profile complete", Opt out (i), Export, Update.
                RecognitionCard {
                    readonly property bool enrolled: !!recognition.st.voice
                    readonly property bool joined: !!recognition.st.passiveVoice
                    icon: "mic-20-filled"; title: qsTr("Voice Recognition")
                    enabled: !recognition.inCall && !!recognition.st.loaded
                    textWidth: !enrolled && !joined ? 484.3 : enrolled && !joined ? 416.7 : 532.7
                    about: enrolled && !joined
                        ? qsTr("Your voice profile is used to suppress background noises in Teams meetings through voice isolation and to identify you in meeting rooms, transcripts, and notes.")
                        : qsTr("Microsoft Teams, on behalf of your organization, collects and processes your pitch, inflection, and speech patterns to build and update your unique voice profile, which may be considered biometric data. Your voice profile is used to suppress background noises in Teams meetings through voice isolation and to identify you in meeting rooms, transcripts, and notes.")
                    consent: enrolled && !joined ? ""
                        : joined ? qsTr("Your voice profile will be retained as described in the data retention section of this <a>Learn More</a>.")
                        : qsTr("When you click \u201cStart voice capture\u201d you are consenting to the collection and use of your data. Your voice profile will be retained as described in the data retention section of this <a>Learn More</a>.")
                    privacyName: qsTr("Privacy policy - Voice recognition")
                    badge: enrolled ? qsTr("Voice profile complete") : joined ? qsTr("Generating voice profile") : ""
                    badgeWave: !enrolled
                    topButtons: !enrolled && !joined ? [{ label: qsTr("Start voice capture"), x: 591, act: "optin" }]
                        : enrolled && !joined ? [{ label: qsTr("Export"), x: 523.3, act: "export" }, { label: qsTr("Opt out"), x: 634.3, act: "optout" }]
                        : [{ label: qsTr("Opt out"), x: 639.3, act: "optout" }]
                    infoTip: enrolled ? qsTr("Opting out will remove your voice profile, disabling all features that use it.") : ""
                    optIn: enrolled && !joined
                    optInTitle: qsTr("Opt in to keep my voice profile up to date automatically")
                    optInAbout: qsTr("Microsoft Teams, on behalf of your organization, collects and processes your pitch, inflection, and speech patterns to build and update your unique voice profile, which may be considered biometric data.")
                    optInConsent: qsTr("When you click \u201cStart voice capture\u201d you are consenting to the collection and use of your data. Your voice profile will be retained as described in the data retention section of this <a>Learn More</a>.")
                    rowLabel: joined ? (enrolled ? qsTr("Update my voice profile now") : qsTr("Create my voice profile now")) : ""
                    rowButtons: enrolled ? [{ label: qsTr("Export"), x: 533.3, act: "export" }, { label: qsTr("Update"), x: 639.3, act: "capture" }]
                                         : [{ label: qsTr("Create"), x: 639.3, act: "capture" }]
                    onAct: what => {
                        if (what === "optin") Backends.call.recognitionPassiveVoice(true)
                        else if (what === "optout") { if (joined) Backends.call.recognitionPassiveVoice(false); else Backends.call.recognitionRemoveVoice() }
                        else if (what === "export") Backends.call.recognitionExport("voice")
                        else root.startRecognition("voice")
                    }
                }
                RecognitionCard {
                    readonly property bool enrolled: !!recognition.st.face
                    icon: "video-person-20-filled"; title: qsTr("Face Recognition")
                    enabled: !recognition.inCall && !!recognition.st.loaded
                    textWidth: enrolled ? 527.7 : 572.7
                    about: qsTr("Microsoft Teams, on behalf of your organization, collects and processes facial data to build and update your unique face profile, which may be considered biometric data. Your face profile is used to automatically recognize you during meetings, display your name, and add your name to the participant list as you walk into a Microsoft Teams Rooms with supported equipment.")
                    consent: enrolled ? qsTr("Your face profile will be retained as described in the data retention section of this <a>Learn More</a>.")
                                      : qsTr("When you click \u201cStart face capture\u201d, you are consenting to the collection and use of your data. Your face profile will be retained as described in the data retention section of this <a>Learn More</a>.")
                    privacyName: qsTr("Privacy policy - Face recognition")
                    badge: enrolled ? qsTr("Face profile complete") : ""
                    topButtons: enrolled ? [{ label: qsTr("Opt out"), x: 634.3, act: "optout" }] : []
                    infoTip: enrolled ? qsTr("Opting out will remove your face profile, disabling all features that use it.") : ""
                    rowLabel: enrolled ? qsTr("Update my face profile now") : qsTr("Create my face profile now")
                    rowButtons: enrolled ? [{ label: qsTr("Export"), x: 528.3, act: "export" }, { label: qsTr("Update"), x: 639.3, act: "capture" }]
                                         : [{ label: qsTr("Start face capture"), x: 597.9, act: "capture" }]
                    onAct: what => {
                        if (what === "optout") Backends.call.recognitionRemoveFace()
                        else if (what === "export") Backends.call.recognitionExport("face")
                        else root.startRecognition("face")
                    }
                }
            }

            // ---- App permissions (measured on winpc 2026-11-13) ----
            // One card (790, a 0.67 #F0F0F0 edge, radius 8): the shield (20)
            // at 18.7, 22.7, "App permissions" (14/20) at 68.5, 5.5 over the
            // explanation (12, line 17.14) with Learn more (#4F52B2). Then an
            // expander per app, 65.33 tall and 75 apart from 64.7: its icon
            // (32, a 0.67 #F0F0F0 edge, radius 6) at 19.3, 16.6, the name
            // (14/20) at 69.3, 22.6 and a 20 px chevron at 754.7. Open, each
            // permission it asks for: Teams' glyphs at 59.3 and 94.3, the
            // title (14/20) at 129.3 and its subtitle (12/16, light) under
            // it, a switch at 698.7; then "Note: Permission updates will be
            // applied the next time you open or refresh this app." The apps:
            // api::app_details::permission_apps (Teams' rule); the switches
            // stay on this device, as Teams keeps them, and OST's app views
            // honour them.
            Rectangle {
                id: appPerms
                visible: root.page === "apppermissions"
                readonly property var data_: Backends.appHost.permissionAppsJson ? JSON.parse(Backends.appHost.permissionAppsJson) : ({ apps: [] })
                property string open: ""
                property int rev: 0
                width: parent ? parent.width : 790
                height: 64.7 + permList.height + 10
                radius: 8; color: "transparent"
                border.width: 0.67; border.color: root.th.pick("#F0F0F0", "#3D3D3D", "#FFFFFF")
                FluentIcon { x: 18.7; y: 22.7; size: 20; name: "shield-20"; color: root.th.text }
                Text { x: 68.5; y: 5.5; text: qsTr("App permissions"); font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text }
                Text {
                    x: 68.5; y: 25.5; width: parent.width - 68.5 - 1
                    wrapMode: Text.Wrap
                    textFormat: Text.RichText
                    text: qsTr("Control what your apps can access when using Teams. Some apps have permissions enabled by default for your convenience.") + " <a href=\"https://go.microsoft.com/fwlink/?linkid=2166702&clcid=0x409\" style=\"color:" + root.th.brandLink + ";text-decoration:none\">" + qsTr("Learn more") + "</a>"
                    font.family: root.th.font; font.pixelSize: 12; lineHeight: 17.14; lineHeightMode: Text.FixedHeight
                    color: root.th.text
                    onLinkActivated: l => Backends.core.openExternal(l)
                }
                Column {
                    id: permList
                    x: 0.7; y: 64.7; width: parent.width - 1.4
                    spacing: 9.7
                    Repeater {
                        model: appPerms.data_.apps || []
                        Item {
                            id: permAppRow
                            required property var modelData
                            required property int index
                            readonly property bool expanded: appPerms.open === modelData.id
                            width: permList.width
                            height: expanded ? 94.6 + permCol.height + 2.5 + 13 : 65.33
                            Rectangle {
                                visible: permAppRow.index > 0
                                x: 18.6; y: -5.3; width: parent.width - 37.2; height: root.th.tableBorder
                                color: root.th.pick("#EBEBEB", "#3D3D3D", "#000000")
                            }
                            Item {
                                width: parent.width; height: 65.33
                                Image {
                                    x: 18.6; y: 16.6; width: 32; height: 32
                                    source: { Backends.core.emoticonsVersion; return Backends.core.appPicture(permAppRow.modelData.icon || "") }
                                    sourceSize: Qt.size(64, 64); fillMode: Image.PreserveAspectFit; asynchronous: true
                                    Rectangle { anchors.fill: parent; radius: 6; color: "transparent"; border.width: 0.67; border.color: root.th.pick("#F0F0F0", "#3D3D3D", "#FFFFFF") }
                                }
                                Text { x: 68.6; y: 22.6; width: parent.width - 68.6 - 60; elide: Text.ElideRight; textFormat: Text.PlainText; text: permAppRow.modelData.name; font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text; Accessible.role: Accessible.Heading; Accessible.name: text }
                                FluentIcon { x: parent.width - 34.6; y: 22.6; size: 20; name: permAppRow.expanded ? "chevron-up-20" : "chevron-down-20"; color: root.th.textStrong }
                                HoverHandler { cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: appPerms.open = permAppRow.expanded ? "" : permAppRow.modelData.id }
                                Accessible.role: Accessible.Button
                                Accessible.name: qsTr("App permissions for %1").arg(permAppRow.modelData.name)
                            }
                            Column {
                                id: permCol
                                visible: permAppRow.expanded
                                x: 58.6; y: 94.6; width: parent.width - 58.6 - 40
                                Repeater {
                                    model: permAppRow.expanded ? permAppRow.modelData.permissions : []
                                    Item {
                                        id: permRow
                                        required property var modelData
                                        readonly property var glyph: ({ media: "camera", geolocation: "location", notifications: "alert", midi: "music-note-2", openExternal: "open" })[modelData.kind] || "shield"
                                        // (A narrow window: the title and subtitle wrap before the
                                        // toggle and the row grows, rather than run under it.)
                                        readonly property real textWidth: width - 70.7 - 49.9 - 12
                                        width: parent.width; height: Math.max(48, (permSub.visible ? permSub.y + permSub.height : permTitle.height) + 9.5)
                                        FluentIcon { x: 0; y: 7.3; size: 20; name: permRow.glyph + "-20-filled"; color: root.th.text }
                                        FluentIcon { x: 35; y: 7.3; size: 20; name: permRow.glyph + "-20"; color: root.th.text }
                                        Text { id: permTitle; x: 70.7; y: 0; width: permRow.textWidth; wrapMode: Text.Wrap; textFormat: Text.PlainText; text: permRow.modelData.title; font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text }
                                        Text { id: permSub; visible: !!permRow.modelData.subtitle; x: 70.7; y: permTitle.height + 2.5; width: permRow.textWidth; wrapMode: Text.Wrap; textFormat: Text.PlainText; text: permRow.modelData.subtitle; font.family: root.th.font; font.pixelSize: 12; font.weight: Font.ExtraLight; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.text }
                                        SettingsParts.Toggle {
                                            x: parent.width - 49.9; y: 9.3
                                                                    on: { appPerms.rev; return Backends.appHost.appPermission(permAppRow.modelData.id, permRow.modelData.kind) }
                                            accessibleName: qsTr("%1 for %2").arg(permRow.modelData.title).arg(permAppRow.modelData.name)
                                            onToggled: v => { Backends.appHost.setAppPermission(permAppRow.modelData.id, permRow.modelData.kind, v); appPerms.rev++ }
                                        }
                                    }
                                }
                                Text {
                                    y: 2.5
                                    width: parent.width; wrapMode: Text.Wrap
                                    textFormat: Text.StyledText
                                    text: qsTr("<strong>Note:</strong> Permission updates will be applied the next time you open or refresh this app.")
                                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                                    color: root.th.text
                                }
                            }
                        }
                    }
                }
                Text {
                    visible: !!appPerms.data_.loading
                    x: 68.5; y: 72; text: qsTr("Loading…"); font.family: root.th.font; font.pixelSize: 14; color: root.th.textSecondary
                }
            }

            // ---- Files and links ----
            SettingsParts.Card {
                id: downloads
                visible: root.page === "files"
                icon: "arrow-download-20"; title: qsTr("Downloads"); subtitle: qsTr("Location")
                property string where: root.page === "files" ? Backends.files.downloadLocation() : ""
                Item {
                    width: parent.width; height: 47
                    Text { y: 4; width: parent.width - 140; elide: Text.ElideMiddle; textFormat: Text.PlainText; text: downloads.where; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                    Rectangle {
                        id: hcFill8
                        anchors.right: parent.right; anchors.rightMargin: 28; y: -2
                        width: changeRow.implicitWidth + 16; height: 31.3; radius: 4
                        color: changeHover.hovered ? root.th.menuHover : "transparent"
                        Row { id: changeRow; anchors.centerIn: parent; spacing: 4
                            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "folder-20"; size: 20; color: root.th.onFill(hcFill8, root.th.textStrong) }
                            Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Change"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill8, root.th.text) } }
                        HoverHandler { id: changeHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: folderPick.open() }
                        enabled: !root.locked("downloadDir")
                        opacity: enabled ? 1 : 0.5
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Change download location")
                    }
                }
                SettingsParts.Managed { visible: root.locked("downloadDir") }
                // Teams' "Always ask where to save downloaded file" (this
                // device's): each download asks for its place first.
                SettingsParts.SwitchRow {
                    label: qsTr("Always ask where to save downloaded file")
                    on: root.local("askDownloadLocation", "false") === "true"
                    usable: !root.locked("askDownloadLocation")
                    onToggled: v => Backends.settings.setSetting("askDownloadLocation", v ? "true" : "false")
                }
                SettingsParts.Managed { visible: root.locked("askDownloadLocation") }
                FolderDialog {
                    id: folderPick
                    title: qsTr("Choose a download location")
                    currentFolder: "file://" + downloads.where
                    onAccepted: { const p = decodeURIComponent(String(selectedFolder).replace(/^file:\/\//, "")); Backends.settings.setSetting("downloadDir", p); downloads.where = Backends.files.downloadLocation() }
                }
            }
            SettingsParts.Card {
                visible: root.page === "files"
                id: openIn
                icon: "document-20"; title: qsTr("Always open Word, PowerPoint, and Excel files in:")
                bodyGap: 26
                // Teams' choices (docs/spec/file-actions.md): Teams (Office
                // for the web inside its window, synced "teamsV2"), Desktop
                // app when Office is installed (kept on the device; OST
                // offers the desktop's own app for Word files) and Browser
                // (synced "web"). OST opens Teams' choice in its app host
                // (api::office_open) and keeps the device's choice in
                // "fileOpenIn"; without one, the synced value decides.
                readonly property string app: root.page === "files" ? Backends.core.officeAppName() : ""
                readonly property string synced: root.prop("userPersonalSettings", ["filesSettings", "fileOpenPreference"], "teamsV2")
                property string choice: root.page === "files" ? (Backends.settings.setting("fileOpenIn") || (synced === "web" ? "web" : "teams")) : ""
                function pick(v) {
                    Backends.settings.setSetting("fileOpenIn", v); choice = v
                    if (v === "web" || v === "teams") root.setProp("userPersonalSettings", "filesSettings.fileOpenPreference", v === "web" ? "web" : "teamsV2")
                }
                // Teams free offers no Teams choice (Teams desktop 26304 with
                // OST Personal 2: Browser, and the desktop app when there).
                SettingsParts.RadioRow { visible: !root.personal; usable: !root.locked("fileOpenIn"); label: qsTr("Teams"); checked: openIn.choice === "teams"; onPicked: openIn.pick("teams") }
                SettingsParts.RadioRow { visible: !!openIn.app; usable: !root.locked("fileOpenIn"); label: qsTr("Desktop app"); checked: openIn.choice === "desktop" && !!openIn.app; onPicked: openIn.pick("desktop") }
                SettingsParts.RadioRow { usable: !root.locked("fileOpenIn"); label: qsTr("Browser"); checked: openIn.choice === "web" || (openIn.choice === "desktop" && !openIn.app) || (root.personal && openIn.choice === "teams"); onPicked: openIn.pick("web") }
                SettingsParts.Managed { indent: 28; visible: root.locked("fileOpenIn") }
            }
            // Teams' "Links open preference": web links open in the default
            // browser or Microsoft Edge (when installed; Teams' default).
            SettingsParts.Card {
                id: linksPref
                visible: root.page === "files"
                icon: "link-20"; title: qsTr("Links open preference")
                readonly property var browsers: root.page === "files" ? JSON.parse(Backends.core.webBrowsers()) : []
                readonly property string choice: root.local("linkBrowser", browsers.some(b => b.key === "edge") ? "edge" : "default")
                SettingsParts.SubHeading { text: qsTr("Always open web links in:") }
                SettingsParts.Gap { size: 10.6 }
                OutlineDropdown {
                    width: 293.3; height: 30
                    options: linksPref.browsers.map(b => ({ label: b.label }))
                    current: Math.max(0, linksPref.browsers.findIndex(b => b.key === linksPref.choice))
                    accessibleName: qsTr("Always open web links in:")
                    enabled: !root.locked("linkBrowser")
                    opacity: enabled ? 1 : 0.5
                    onPicked: i => Backends.settings.setSetting("linkBrowser", linksPref.browsers[i].key)
                }
                SettingsParts.Managed { visible: root.locked("linkBrowser") }
                
            }
            SettingsParts.Card {
                visible: root.page === "files" && !root.personal
                icon: "image-20"; title: qsTr("File previews")
                subtitle: qsTr("Show preview cards for files shared in chats, channels, and groups, including files you share.")
                trailing: Component { SettingsParts.Toggle { on: root.prop("userPersonalSettings", ["filesSettings", "enableThumbnailPreview"], true) !== false; accessibleName: qsTr("File previews"); onToggled: v => root.setProp("userPersonalSettings", "filesSettings.enableThumbnailPreview", v) } }
            }

            // ---- About (Teams' About Teams, measured on winpc 2026-11-14) ----
            // Four cards, 20.7 padding, the 20 px glyph at 18.7 centred on
            // the text: Version (the app's mark), Legal information, Privacy
            // and cookies, Third party notice. OST's own documents stand in
            // for Microsoft's; Teams' "Web" notices have no OST counterpart.
            // The update line checks OST's GitHub releases.
            AboutCard {
                title: qsTr("Version")
                Text {
                    width: parent.width; height: 20.7; verticalAlignment: Text.AlignVCenter
                    textFormat: Text.StyledText
                    text: qsTr("You have OST version <0>%1</0>.").arg(Qt.application.version).replace("<0>", "<b>").replace("</0>", "</b>")
                    font.family: root.th.font; font.pixelSize: 14; color: root.th.textSecondary
                }
                // Teams' update line (settings-app `vd`), from OST's release
                // channel (api::updates): checking, up to date with the day
                // of the last check, an update, or the check's error.
                Item {
                    width: parent.width; height: 18.7
                    readonly property var u: Backends.settings.updateJson ? JSON.parse(Backends.settings.updateJson) : ({ state: "checking" })
                    Row {
                        visible: parent.u.state === "checking"
                        spacing: 8; anchors.verticalCenter: parent.verticalCenter
                        BusyIndicator { width: 16; height: 16; running: parent.visible }
                        Text { text: qsTr("Checking for updates"); font.family: root.th.font; font.pixelSize: 14; color: root.th.textSecondary }
                    }
                    Text {
                        visible: parent.u.state !== "checking"
                        width: parent.width; height: 18.7; verticalAlignment: Text.AlignVCenter
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: parent.u.state === "managed" ? qsTr("Updates are managed by your organization.")
                            : parent.u.state === "error" ? qsTr("Issue occurred while checking for updates.")
                            : parent.u.state === "available" ? qsTr("An update is available.")
                            : qsTr("You've got the latest version. %1").arg(parent.u.checkedAt ? qsTr("It was last checked on %1.").arg(Backends.core.numericDate(new Date(parent.u.checkedAt).getTime())) : "").trim()
                        font.family: root.th.font; font.pixelSize: 14; color: root.th.textSecondary
                    }
                }
                // Teams' ring line (settings-app `wy`, Teams 26304) for
                // Early Access users (ECS Segmentation.TeamsRing ring3_6):
                // "<b>Early Access</b> through" and the ring's link with
                // the open glyph after it.
                Row {
                    id: ringRow
                    readonly property var ring: (Backends.settings.updateJson ? JSON.parse(Backends.settings.updateJson) : ({})).ring
                    visible: !!ring
                    height: 20; spacing: 4
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.StyledText
                        text: qsTr("<0>Early Access</0> through").replace("<0>", "<b>").replace("</0>", "</b>")
                        font.family: root.th.font; font.pixelSize: 14; color: root.th.textSecondary
                    }
                    Row {
                        anchors.verticalCenter: parent.verticalCenter
                        Text {
                            id: ringLink
                            anchors.verticalCenter: parent.verticalCenter
                            textFormat: Text.PlainText
                            text: ringRow.ring ? ringRow.ring.text : ""
                            font.family: root.th.font; font.pixelSize: 14; font.underline: aboutRingHover.hovered
                            color: aboutRingHover.hovered ? root.th.brandHover : root.th.brandForeground1
                        }
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "open-20"; size: 20; color: ringLink.color }
                        HoverHandler { id: aboutRingHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: if (ringRow.ring && ringRow.ring.url) Backends.core.openExternal(ringRow.ring.url) }
                        Accessible.role: Accessible.Link
                        Accessible.name: ringLink.text
                    }
                }
            }
            AboutCard {
                icon: "info-20"; title: qsTr("Legal information")
                // OST's trademark disclaimer (README, metainfo), where Teams
                // has its own legal line.
                Text {
                    width: parent.width; wrapMode: Text.WordWrap
                    text: qsTr("OST is an independent project, not affiliated with or endorsed by Microsoft. Microsoft and Microsoft Teams are trademarks of the Microsoft group of companies.")
                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.textSecondary
                }
                Item { width: 1; height: 8 }
                AboutLink { label: qsTr("OST Legal Information"); url: "https://github.com/RandyNorthrup/ost/blob/main/LICENSE" }
            }
            AboutCard {
                icon: "cookies-20"; title: qsTr("Privacy and cookies")
                AboutLink { label: qsTr("OST Privacy Statement"); url: "https://github.com/RandyNorthrup/ost/blob/main/PRIVACY.md" }
            }
            AboutCard {
                icon: "document-text-20"; title: qsTr("Third party notice")
                AboutLink { label: qsTr("Desktop"); external: false; onActivated: { const u = Backends.core.thirdPartyNoticesUrl(); if (u) Backends.core.openLocalPath(u) } }
            }
            // Teams' Early access card, after Third party notice (Teams 26304, measured on winpc
            // 2026-11-20, 121.3 tall: the title row, then "Public preview",
            // a checkbox): offered where the update policy allows public
            // preview (teamsUpdateManagementPolicy.allowPublicPreview).
            // Teams' host starts its preview build on the next launch; OST
            // follows its pre-releases (the update check above).
            SettingsParts.Card {
                readonly property var u: Backends.settings.updateJson ? JSON.parse(Backends.settings.updateJson) : ({})
                visible: root.page === "about" && !root.subPage && !!u.previewAllowed && !root.personal
                icon: "rocket-20"; title: qsTr("Early access")
                SettingsParts.CheckRow {
                    rowHeight: 32
                    label: qsTr("Public preview")
                    checked: root.local("publicPreview", "false") === "true"
                    onToggled: on => { Backends.settings.setSetting("publicPreview", on ? "true" : "false"); checked = on; Backends.settings.checkForUpdates() }
                }
            }

            // (A failed save shows nothing, as in Teams desktop 26304: its
            // settings app saves a preference optimistically and, when the
            // service refuses (a 429 included), only logs it while the
            // control goes back; settings_error still names the setting.
            // TASK-0728, read from settings-app's read receipts and locale
            // mutations.)
        }
    }
    /// Your presence, for the account card.
    property string myPresence: ""
    signal showShortcuts()
    // Teams' section headings on long pages (16/22 semibold, 20 in).
    // Teams' section headings (Notifications and activity, measured on
    // winpc 2026-11-14): 14/700 on a 20 px line, 18 above and below (the
    // first one 6, and 8 under the page's top), cards 12 above.
    /// Teams' section collapse button (32 x 31.3, chevron up while open).
    /// Intelligent call delegation's test call row: "Test voice quality
    /// and interaction behavior" and Make a test call (VideoPersonCall).
    // A group of the stationary location list (Fluent's OptionGroup:
    // its label, then the options 2 apart, and before another group
    // a NeutralStroke2 line across the list, 4 under and 4 over).
    component BuildingGroup: Column {
        id: group
        property string label
        property string icon
        property var model: []
        property bool divider: false
        property string chosen
        signal picked(var building)
        width: 292
        spacing: 2
        Item {
            width: 292; height: 32
            Text { x: 6; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: group.label; font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.pick("#616161", "#ADADAD", "#FFFFFF") }
            Accessible.role: Accessible.StaticText
            Accessible.name: group.label
        }
        Repeater {
            model: group.model
            Rectangle {
                id: hcFill6
                required property var modelData
                width: 292; height: 32; radius: 4
                color: bHover.hovered ? root.th.menuHover : "transparent"
                FluentIcon { x: 6; anchors.verticalCenter: parent.verticalCenter; visible: parent.modelData.id === group.chosen; name: "checkmark-16"; size: 16; color: root.th.onFill(hcFill6, root.th.text) }
                FluentIcon { x: 28; anchors.verticalCenter: parent.verticalCenter; name: group.icon; size: 14; color: root.th.onFill(hcFill6, root.th.pick("#424242", "#D6D6D6", "#FFFFFF")) }
                Text { x: 54; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 62; elide: Text.ElideRight; textFormat: Text.PlainText; text: parent.modelData.name; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFill6, root.th.text) }
                HoverHandler { id: bHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: group.picked(parent.modelData) }
                Accessible.role: Accessible.ListItem
                Accessible.name: modelData.name
            }
        }
        Item {
            visible: group.divider
            width: 292; height: 9
            Rectangle { x: -4; y: 4; width: 300; height: 1; color: root.th.pick("#E0E0E0", "#525252", "#FFFFFF") }
        }
    }

    component PaTestCallRow: Item {
        width: parent ? parent.width : 0
        height: 31.33
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: qsTr("Test voice quality and interaction behavior", "calling:k9n774j15")
            font.family: root.th.font; font.pixelSize: 14; color: root.th.text
        }
        SettingsParts.Button {
            anchors.right: parent.right; anchors.rightMargin: 27.3
            icon: "video-person-call-20"
            label: qsTr("Make a test call")
            onClicked: Backends.call.callPersonalAttendant()
        }
    }
    /// Fluent's transparent icon button (32 x 31.3, a 20 px glyph; small:
    /// 24, 16 px).
    component PaIconButton: Rectangle {
        id: pib
        property string icon
        property string label
        property bool small: icon.endsWith("-16")
        signal clicked()
        width: small ? 24 : 32; height: small ? 24 : 31.3; radius: 4
        color: pibh.hovered ? root.th.pick("#F5F5F5", "#3D3D3D", "#1AEBFF") : "transparent"
        FluentIcon { anchors.centerIn: parent; name: pib.icon; size: pib.small ? 16 : 20; color: root.th.onFill(pib, root.th.text) }
        HoverHandler { id: pibh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: pib.clicked() }
        activeFocusOnTab: true
        Keys.onSpacePressed: clicked()
        Accessible.role: Accessible.Button
        Accessible.name: label
    }
    component OtherAccountCard: Rectangle {
        id: oac
        property var modelData: ({})
        width: parent ? parent.width : 790; height: 120.7
        radius: 8; color: root.th.surface
        border.color: root.th.pick("#D1D1D1", "#3D3D3D", "#FFFFFF"); border.width: 0.67
        clip: true
        Avatar { x: 10.7; y: 10.7; size: 56; name: oac.modelData.name || oac.modelData.upn; photoId: oac.modelData.objectId || ""; presence: oac.modelData.availability || "" }
        Column {
            x: 76.7; y: 20.7
            Text { textFormat: Text.PlainText; text: oac.modelData.name || oac.modelData.upn; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Bold; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text }
            Text { textFormat: Text.PlainText; text: oac.modelData.upn; font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.textSecondary }
        }
        Rectangle {
            id: oacManage
            x: parent.width - 118.7; y: 21.2
            width: 96; height: 32; radius: 4
            color: oacHover.hovered ? root.th.pick("#F5F5F5", "#3D3D3D", "#1AEBFF") : root.th.surface
            border.color: root.th.pick("#D1D1D1", "#5C5C5C", "#FFFFFF"); border.width: 0.67
            Row {
                anchors.centerIn: parent; spacing: 6
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Manage"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(oacManage, root.th.text) }
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "open-16"; size: 14; color: root.th.onFill(oacManage, root.th.text) }
            }
            HoverHandler { id: oacHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: Backends.core.openExternal(oac.modelData.personal ? "https://account.microsoft.com/" : "https://myaccount.microsoft.com/?login_hint=" + encodeURIComponent(oac.modelData.upn)) }
            Accessible.role: Accessible.Link
            Accessible.name: qsTr("Manage Account for %1 (opens in new tab)").arg(oac.modelData.name || oac.modelData.upn)
        }
        Rectangle { y: 72; width: parent.width; height: root.th.tableBorder; color: root.th.pick("#D1D1D1", "#3D3D3D", "#000000") }
        Rectangle {
            x: 0.67; y: 72.67; width: parent.width - 1.33; height: 47.3
            color: root.th.pick("#FAFAFA", "#242424", "#000000")
            Text { x: 10; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: oac.modelData.personal ? qsTr("Personal") : (oac.modelData.org || ""); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
            Accessible.role: Accessible.ListItem
            Accessible.name: oac.modelData.personal ? qsTr("Personal") : (oac.modelData.org || "")
        }
    }
    component CollapseButton: Rectangle {
        id: cb
        property bool collapsed: false
        signal clicked()
        width: 32; height: 31.3; radius: 4
        color: cbh.hovered ? root.th.pick("#F5F5F5", "#3D3D3D", "#1AEBFF") : "transparent"
        FluentIcon { anchors.centerIn: parent; name: cb.collapsed ? "chevron-down-20" : "chevron-up-20"; size: 20; color: root.th.text }
        HoverHandler { id: cbh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: cb.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: collapsed ? qsTr("Expand") : qsTr("Collapse")
    }
    /// The people's pictures (32, 4 apart) on the Calls page's Call group
    /// and Delegates cards.
    component MemberPictures: Row {
        property var mris: []
        spacing: 4
        Component.onCompleted: Backends.core.resolveNames(JSON.stringify(mris.filter(m => !m.startsWith("4:"))))
        Repeater {
            model: parent.mris
            Avatar {
                required property string modelData
                size: 32
                name: { const n = Backends.core.peopleNamesJson ? JSON.parse(Backends.core.peopleNamesJson) : ({}); return n[modelData] || modelData.replace(/^4:/, "") }
                photoId: modelData.replace(/^8:orgid:/, "")
                Accessible.name: name
            }
        }
    }
    /// A call group member or delegate (Teams' contact card: 48 tall,
    /// #F0F0F0, radius 4, picture 32 with presence 12 in (after the
    /// chevron for a delegate), the name 14/20, Delete 7 from the end).
    component MemberRow: Rectangle {
        id: mr
        property string mri
        property bool expander: false
        property bool expanded: false
        property bool draggable: false
        property real bottomGap: 0
        readonly property real trailingGap: bottomGap
        signal remove()
        signal toggle()
        signal moveTo(int delta)
        width: parent ? parent.width - (expander ? 0 : 27.3) : 0
        height: 48
        radius: expander && expanded ? 0 : 4
        color: root.th.pick("#F0F0F0", "#2E2E2E", "#000000")
        readonly property string personName: { const n = Backends.core.peopleNamesJson ? JSON.parse(Backends.core.peopleNamesJson) : ({}); return n[mri] || mri.replace(/^4:/, "") }
        FluentIcon { visible: mr.expander; x: 12; anchors.verticalCenter: parent.verticalCenter; name: mr.expanded ? "chevron-down-20" : "chevron-right-20"; size: 20; color: root.th.text }
        Avatar {
            id: mrPic
            x: mr.expander ? 36 : 12; anchors.verticalCenter: parent.verticalCenter
            size: 32; name: mr.personName; photoId: mr.mri.replace(/^8:orgid:/, "")
            presence: { const n = Backends.chat.peoplePresenceJson ? JSON.parse(Backends.chat.peoplePresenceJson) : ({}); return n[mr.mri] || "" }
        }
        Text { x: mrPic.x + 40; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: mr.personName; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
        TapHandler { enabled: mr.expander; onTapped: mr.toggle() }
        DragHandler {
            id: mrDrag
            enabled: mr.draggable
            target: null
            yAxis.enabled: true; xAxis.enabled: false
            onActiveChanged: if (!active) { const d = Math.round(translation.y / 56); if (d !== 0) mr.moveTo(d) }
        }
        HoverHandler { cursorShape: mr.draggable ? Qt.OpenHandCursor : (mr.expander ? Qt.PointingHandCursor : Qt.ArrowCursor) }
        Rectangle {
            anchors.right: parent.right; anchors.rightMargin: 7; anchors.verticalCenter: parent.verticalCenter
            width: 32; height: 31.3; radius: 4
            color: delH.hovered ? root.th.pick("#E0E0E0", "#3D3D3D", "#1AEBFF") : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "delete-20"; size: 20; color: root.th.text }
            HoverHandler { id: delH; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: mr.remove() }
            ToolTip.visible: delH.hovered
            ToolTip.text: qsTr("Delete")
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Delete")
        }
        Accessible.role: mr.expander ? Accessible.Button : Accessible.ListItem
        Accessible.name: personName
    }
    component SectionTitle: Text {
        property bool first: false
        width: parent ? parent.width : 0
        height: first ? 52 : 44
        topPadding: first ? 14 : 18
        font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Bold; lineHeight: 20; lineHeightMode: Text.FixedHeight
        color: root.th.text
        Accessible.role: Accessible.Heading
        Accessible.name: text
    }
    function setPropForTest(name, path, value) { setProp(name, path, value) }
    /// The Video settings card in view, its camera list open.
    function openCameraListForTest() {
        content.contentY = Math.max(0, Math.min(content.contentHeight - content.height,
            content.contentY + videoCard.mapToItem(content, 0, 0).y - 20))
        Qt.callLater(cameraDropdown.openList)
    }
    function pageForTest(p, sub) { page = p; subPage = sub || ""; content.contentY = 0 }
    /// --headset-take-at: Devices' "Transfer controls to this app" as its
    /// tap does it, when it's enabled; returns whether it was.
    function transferControlsForTest() {
        hidRow.refresh()
        if (!transferBtn.usable) return false
        Backends.call.headsetTakeControl(); hidRow.refresh()
        return true
    }
    function transferButtonUsableForTest() { hidRow.refresh(); return transferBtn.usable }
    // --work-location-test: the work location card's state and geometry,
    // its dialog, and the stationary location list.
    function workLocationForTest(what) {
        if (what === "dialog") { autoLocationDialog.open(); return "" }
        if (what === "closeDialog") { autoLocationDialog.close(); return "" }
        if (what === "list") { buildingList.open(); return "" }
        if (what === "on" || what === "off") { workLocationCard.setAuto(what === "on"); return "" }
        const c = workLocationCard
        const at = it => { var p = it.mapToItem(c, 0, 0); return [Math.round(p.x * 10) / 10, Math.round(p.y * 10) / 10, Math.round(it.width * 10) / 10, Math.round(it.height * 10) / 10] }
        const kids = []
        const walk = it => { for (var i = 0; i < it.children.length; i++) { var k = it.children[i]; if (!k.visible) continue; if (k.text !== undefined && k.text) kids.push([String(k.text).replace(/<[^>]+>/g, "").slice(0, 40)].concat(at(k))); else if (k.label !== undefined && k.label) kids.push([k.label].concat(at(k))); walk(k) } }
        walk(c)
        return JSON.stringify({ policy: c.policy, detection: c.detection, stationary: c.stationary, autoOn: c.autoOn, outlookLink: c.outlookLink, card: [c.width, c.height], trailingY: c.trailingY, items: kids, buildings: stationaryPage.buildings, chosen: stationaryPage.chosen })
    }
    // --stationary-test: Privacy ▸ Stationary device location's state and
    // geometry (the page's items from the page, the list's rows from the
    // list), and its actions: "open", "close", "type:<search>",
    // "pick:<building id>", "delete".
    function stationaryForTest(what) {
        if (what === "open") { buildingField.forceActiveFocus(); buildingList.open(); return "" }
        if (what === "close") { buildingList.close(); return "" }
        if (what.startsWith("type:")) { if (!buildingList.opened) buildingList.open(); buildingField.text = what.slice(5); stationaryPage.query = what.slice(5); return "" }
        if (what.startsWith("pick:")) {
            // (from the list as it opens: the search cleared)
            if (!buildingList.opened) buildingList.open()
            const id = what.slice(5), o = stationaryPage.options
            const b = (o.suggested || []).concat(o.all || []).find(x => x.id === id)
            if (b) stationaryPage.choose(b)
            return b ? b.name : ""
        }
        if (what === "delete") { if (deleteButton.visible) stationaryPage.remove(); return "" }
        const r1 = v => Math.round(v * 10) / 10
        const at = (it, rel) => { var p = it.mapToItem(rel, 0, 0); return [r1(p.x), r1(p.y), r1(it.width), r1(it.height)] }
        const collect = (top, rel) => {
            var out = []
            var walk = it => { for (var i = 0; i < it.children.length; i++) { var k = it.children[i]; if (!k.visible) continue; if (k.text !== undefined && k.text) out.push([String(k.text).slice(0, 40)].concat(at(k, rel))); else if (k.name !== undefined && typeof k.name === "string" && k.name && k.sourceSize !== undefined) out.push(["icon:" + k.name].concat(at(k, rel))); else if (k.radius !== undefined && k.height === 1) out.push(["line"].concat(at(k, rel))); walk(k) } }
            walk(top)
            return out
        }
        return JSON.stringify({ loading: stationaryPage.loading, error: stationaryPage.data_.error || "", suggestedId: root.stationarySuggestedId, loadedSuggested: stationaryPage.data_.suggested || null,
                                chosen: stationaryPage.chosen, setting: Backends.settings.setting("deviceHomeBuildingId"), field: buildingField.text, query: stationaryPage.query,
                                notFound: stationaryPage.notFound, deleteVisible: deleteButton.visible, office: stationaryPage.office, options: stationaryPage.options,
                                page: collect(stationaryPage, stationaryPage), listOpen: buildingList.opened, list: buildingList.opened ? [at(buildingList.background, buildingBox)].concat(collect(buildingList.contentItem, buildingList.background)) : [] })
    }
    /// Teams' "Green screen settings" (the effects pane's link): Devices,
    /// scrolled to Green Screen.
    function showGreenScreen() {
        page = "devices"; subPage = ""
        Qt.callLater(() => { content.contentY = Math.max(0, greenScreenRow.mapToItem(content.contentItem, 0, 0).y - 40) })
    }
    // ---- Links into Settings (TASK-0088 AC3) ----
    // Teams opens Settings with settings.launch(command, id) and
    // settings.launchSection(id, command, {settingCategory, settingId,
    // settingSectionId, focusId}); its settings app resolves them (Teams
    // 26304, settings-app Ar/LV): no id is General; a category with a
    // setting id opens that page with the setting brought into view; a
    // sub-page's id opens "Page › Sub-page"; any other id is a page.
    readonly property var teamsPages: ({ plans: "plans", plans_and_upgrades: "plans", insider: "insider", teams_insider: "insider", people: "people", general: "general", appearance: "appearance", chats_and_channels: "chats", notifications: "notifications", accounts: "accounts", privacy: "privacy", accessibility: "accessibility", devices: "devices", calls: "calls", files_and_links: "files", app_permissions: "apppermissions", recognition: "recognition", about: "about" })
    readonly property var teamsSubPages: ({
        general_settings_oof_settings_page_title: ["general", "oof"],
        general_settings_editor_sdk_manage_spellcheck_languages_page_title: ["general", "spellcheck"],
        follow_presence_settings: ["notifications", "status"],
        shown_channels_centralized_settings: ["notifications", "channelNotifs"],
        privacy_manage_priority_access: ["privacy", "priority"],
        privacy_manage_blocked_users: ["privacy", "blocked"],
        // Teams' VIP contacts page (OST has none yet): Privacy.
        privacy_manage_vip_contacts: ["privacy", ""],
        privacy_diagnostic_data_viewer: ["privacy", "ddv"],
        privacy_device_home_building_settings: ["privacy", "stationary"],
        appearance_settings_manage_interpreters: ["accessibility", "interpreters"],
        better_together_devices_dialog_title: ["devices", "connected"],
        call_group_section_subpage_title: ["calls", "callGroup"],
        delegation_section_subpage_title: ["calls", "delegates"],
        personal_attendant_group_section_title: ["calls", "attendant"],
        personal_attendant_custom_greeting_title: ["calls", "attendantGreeting"],
        personal_attendant_custom_instructions_title: ["calls", "attendantInstructions"],
        personal_attendant_booking_manage_hours: ["calls", "attendantHours"]
    })
    /// The setting (and section) elements Teams' setting ids name.
    function settingItem(id) {
        switch (id) {
        case "app-bar-settings": return appBarCard
        case "translation-settings": return translationCard
        case "optimized-perf-section": return efficiencyCard
        case "editor-spellcheck-section": return editorSpellCard
        case "configure-enter-to-send-setting": return enterCard
        case "auto-follow-threads-settings": return autoFollowCard
        }
        return null
    }
    /// The first control in an item Tab would reach, depth first.
    function firstFocusable(it) {
        if (!it || !it.visible || !it.enabled) return null
        if (it.activeFocusOnTab) return it
        for (let i = 0; i < it.children.length; i++) {
            const f = firstFocusable(it.children[i])
            if (f) return f
        }
        return null
    }
    function launchSection(id, opts) {
        opts = opts || {}
        let pg = "general", sub = ""
        const withSetting = !!opts.settingCategory && !!opts.settingId
        if (withSetting) pg = teamsPages[opts.settingCategory] || "general"
        else if (id && teamsSubPages[id]) { pg = teamsSubPages[id][0]; sub = teamsSubPages[id][1] }
        else if (id) pg = teamsPages[id] || "general"
        stationarySuggestedId = id === "privacy_device_home_building_settings" && opts.suggestedBuildingId ? opts.suggestedBuildingId : ""
        page = pg
        subPage = sub
        if (stationaryPage.visible) Qt.callLater(stationaryPage.reload)
        scrollAnim.stop()
        highlight.stop()
        content.contentY = 0
        arrival.opts = opts
        arrival.withSetting = withSetting
        // Teams brings a setting in 50 ms after the page renders; with no
        // setting it focuses the page's first control after 100 ms, unless
        // something still has focus (the window's last focused control
        // stays focused when you came from a menu).
        arrival.interval = withSetting ? 50 : 100
        // (Settings' own controls don't count: Teams unmounts them when you
        // leave Settings.)
        const f = window.activeFocusItem
        let inside = false
        for (let p = f; p; p = p.parent) if (p === root) { inside = true; break }
        arrival.hadFocus = !!f && f.visible && !inside
        arrival.restart()
    }
    /// Settings and more ▸ Settings and Ctrl+, (Teams' launch(command,
    /// General)): General, the search box focused.
    function launchGeneral() {
        launchSection("general")
        arrival.stop()
        Qt.callLater(() => find.forceActiveFocus(Qt.OtherFocusReason))
    }
    Timer {
        id: arrival
        property var opts: ({})
        property bool withSetting: false
        property bool hadFocus: false
        onTriggered: {
            if (withSetting) {
                // (a Find in Settings result: by its own and its section's
                // titles where OST has no element for Teams' id)
                const target = root.settingItem(opts.focusId || opts.settingId)
                    || (opts.searchTitle !== undefined ? root.searchTargetItem(opts.searchSection, opts.searchTitle) : null)
                const section = root.settingItem(opts.settingSectionId)
                    || (opts.searchSection ? root.searchSectionItem(opts.searchSection) : null) || target
                if (!target || !target.visible) return
                // scrollIntoView({block: "center"}), smooth
                const y = target.mapToItem(content.contentItem, 0, 0).y
                scrollAnim.to = Math.max(0, Math.min(y + target.height / 2 - content.height / 2, content.contentHeight - content.height))
                scrollAnim.restart()
                const f = root.firstFocusable(target)
                if (f) f.forceActiveFocus(Qt.TabFocusReason)
                if (section && section.visible) highlight.show(section)
                return
            }
            // Notifications: "Replies to followed threads and posts" (the
            // channel follow dialog's and the auto-follow card's link)
            // scrolls itself to the top of the view and takes focus.
            if (opts.settingId === "replies-to-threads-and-posts-settings" && root.page === "notifications") {
                const card = notifTypeCards.itemAt(0)
                if (card && card.visible) {
                    scrollAnim.to = Math.max(0, Math.min(card.mapToItem(content.contentItem, 0, 0).y, content.contentHeight - content.height))
                    scrollAnim.restart()
                    const f = root.firstFocusable(card)
                    if (f) f.forceActiveFocus(Qt.TabFocusReason)
                }
                return
            }
            if (hadFocus) return
            const f = root.firstFocusable(pageCol)
            if (f) f.forceActiveFocus(Qt.TabFocusReason)
        }
    }
    NumberAnimation { id: scrollAnim; target: content; property: "contentY"; duration: 300; easing.type: Easing.InOutQuad }
    // A control in the page that takes the keyboard's focus is scrolled into
    // view (Codex on #794: the open page's first control, focused from the
    // pages list by Tab, Enter or Space, could sit above the viewport, and
    // Space then change a setting out of sight).
    function revealInPage(it) {
        let up = it
        while (up && up !== pageCol) up = up.parent
        if (!it || up !== pageCol) return
        pageCol.forceLayout()
        const y = it.mapToItem(content.contentItem, 0, 0).y, m = 12
        if (y < content.contentY) content.contentY = Math.max(0, y - m)
        else if (y + it.height > content.contentY + content.height)
            content.contentY = Math.max(0, Math.min(content.contentHeight - content.height, y + it.height - content.height + m))
    }
    Connections {
        target: root.Window.window
        function onActiveFocusItemChanged() { if (root.visible) root.revealInPage(root.Window.window.activeFocusItem) }
    }
    /// Customize app bar: Appearance at the App bar card.
    function showSetting(category, settingId) {
        launchSection(category, { settingCategory: category, settingId: settingId, settingSectionId: settingId })
    }
    function followLinkForTest() { autoFollowCard.linkActivated("followed") }
    /// --seti-pa: the greeting dialog, a custom-instructions category, and
    /// saves as the pages' own controls make them.
    function paForTest(what) {
        if (what === "greetingDialog") paGreetingDialog.show(pa.custom.customGreeting || "")
        else if (what === "closeDialog") paGreetingDialog.close()
        else if (what.startsWith("tab:")) ciCard.tab = what.slice(4)
        else if (what.startsWith("setGreeting:")) pa.setCustom({ customGreeting: what.slice(12) })
        else if (what.startsWith("setInstructions:")) {
            const tag = "<route name=\"OST Test 2\" mri=\"8:orgid:9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5\" tenantId=\"" + Backends.core.tenantId() + "\">"
            pa.setCustom({ customInstructions: what.slice(16).split("@OST Test 2").join(tag), useCustomInstructions: true })
        } else if (what.startsWith("showInstructions:")) {
            // (in the box only, not saved)
            ciCard.load(what.slice(17).split("@OST Test 2").join("<route name=\"OST Test 2\" mri=\"8:orgid:9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5\" tenantId=\"" + Backends.core.tenantId() + "\">").split("@OST Test 3").join("<contact name=\"OST Test 3\" mri=\"8:orgid:01c4860d-5776-4b16-8736-6a739fcc8b34\" tenantId=\"" + Backends.core.tenantId() + "\">"))
        } else if (what === "typeMention") {
            // "@" typed at the end, as the keyboard would, then a person
            // picked in the menu and search (Share contact: OST Test 3)
            ciArea.forceActiveFocus(); ciArea.cursorPosition = ciArea.length
            ciArea.insert(ciArea.length, " @"); ciMention.at = ciArea.length - 1; ciMention.open()
        } else if (what === "pickContact") {
            ciMention.close(); ciMention.kind = "contact"
            const pos = ciRich.chipInsert(ciMention.at, ciMention.at + 1, JSON.stringify(ciCard.chip("contact", "OST Test 3", "8:orgid:01c4860d-5776-4b16-8736-6a739fcc8b34", Backends.core.tenantId())))
            if (pos >= 0) ciArea.cursorPosition = pos
            ciCard.refresh()
        } else if (what.startsWith("restore:")) pa.set({ calleeName: what.slice(8) })
    }
    function paChipsForTest() { return { raw: ciCard.rawText, boxes: ciCard.boxes, length: ciCard.length, unchanged: ciCard.unchanged, mention: ciMention.opened, menuX: Math.round(ciMention.x), menuY: Math.round(ciMention.y) } }
    function highlightForTest() { return { shown: highlight.visible, opacity: Math.round(highlight.opacity * 100) / 100, y: Math.round(highlight.mapToItem(null, 0, 0).y), h: Math.round(highlight.height), border: String(highlight.border.color), width: highlight.border.width, focus: window.activeFocusItem ? String(window.activeFocusItem.Accessible.name || window.activeFocusItem.accessibleName || window.activeFocusItem.label || window.activeFocusItem) : "", contentY: Math.round(content.contentY) } }
    function oofForTest() { return oofPage }
    function scrollForTest() { content.contentY = Math.max(0, content.contentHeight - content.height) }
    function scrollByForTest(dy) { content.contentY = Math.max(0, Math.min(content.contentHeight - content.height, content.contentY + dy)) }
    /// The page title's divider (TASK-0865's --settings-divider-test): its
    /// place and colour in the window, where the page starts and whether it
    /// clips there, and how far the page is scrolled.
    function titleDividerForTest() {
        const d = titleDivider.mapToItem(null, 0, 0), c = content.mapToItem(null, 0, 0)
        return { x: d.x, y: d.y, width: titleDivider.width, height: titleDivider.height, color: String(titleDivider.color),
            headerBottom: header.mapToItem(null, 0, header.height).y, pageTop: c.y, clips: content.clip, scrolled: content.contentY }
    }
    /// Where the page is scrolled to, and how far it goes.
    function scrollStateForTest() { return { y: content.contentY, max: Math.max(0, content.contentHeight - content.height) } }
    /// The shown dropdowns on the page (Notifications and activity's rows,
    /// TASK-0670's --notif-rows-test): each one's box and its label's (the
    /// text naming it) in its card, the card's width, the label's lines and
    /// whether it's cut short; whether the rows are stacked, and the page
    /// area's width. (Only shown items: hidden ones aren't walked.)
    function notifRowsForTest() {
        const all = []
        const walk = it => {
            for (var i = 0; i < it.children.length; i++) {
                var c = it.children[i]
                if (!c.visible) continue
                all.push(c)
                walk(c)
            }
        }
        walk(pageCol)
        const cardOf = it => {
            var c = it
            while (c && c !== pageCol && !(c.radius === 8 && c.title !== undefined)) c = c.parent
            return c === pageCol ? null : c
        }
        const r = v => Math.round(v * 10) / 10
        const box = (it, card) => {
            var p = it.mapToItem(card || pageCol, 0, 0)
            return [r(p.x), r(p.y), r(it.width), r(it.height)]
        }
        const rows = []
        for (var k = 0; k < all.length; k++) {
            var d = all[k]
            if (typeof d.openList !== "function" || d.accessibleName === undefined) continue
            var card = cardOf(d)
            var label = all.find(t => typeof t.text === "string" && t.lineCount !== undefined && t.text === d.accessibleName && cardOf(t) === card)
            rows.push({ name: d.accessibleName, card: card ? r(card.width) : null, drop: box(d, card), label: label ? box(label, card) : null,
                lines: label ? label.lineCount : 0, cut: label ? label.truncated : false })
        }
        return JSON.stringify({ stacked: notifStacked, area: r(content.width), page: r(pageCol.width), rows: rows })
    }
    /// The pages list (TASK-0681's --settings-tabs-test): the open page
    /// takes the focus as Tab would bring it there.
    function focusOpenTabForTest() {
        const it = nav.navItems().find(n => n.sel)
        if (it) it.forceActiveFocus(Qt.TabFocusReason)
        return !!it
    }
    /// The open page's first control (what the pages list's Tab, Enter and
    /// Space focus) and the page's scroll: whether that control is in view.
    function firstControlForTest() {
        const f = root.firstFocusable(pageCol)
        const y = f ? f.mapToItem(content.contentItem, 0, 0).y : 0
        return { name: f ? String(f.Accessible.name || f.accessibleName || f.label || f.text || f) : "", y: Math.round(y), height: f ? Math.round(f.height) : 0,
            contentY: Math.round(content.contentY), view: Math.round(content.height), max: Math.round(Math.max(0, content.contentHeight - content.height)),
            inView: !!f && y >= content.contentY && y + f.height <= content.contentY + content.height }
    }
    /// The focused page's label ("" when the focus isn't on a page), the
    /// open page, and whether the focused page shows its ring.
    function tabsStateForTest() {
        const tabs = nav.navItems(), i = Window.window ? tabs.indexOf(Window.window.activeFocusItem) : -1
        const tab = i >= 0 ? tabs[i] : null
        const f = Window.window ? Window.window.activeFocusItem : null
        let up = f
        while (up && up !== pageCol) up = up.parent
        const inPage = up === pageCol
        // (in the page: whether the focused control is within the viewport)
        const y = inPage ? f.mapToItem(content.contentItem, 0, 0).y : 0
        const inView = inPage && y >= content.contentY && y + f.height <= content.contentY + content.height
        return { focused: tab ? tab.def.label : "", page: page, ring: tab ? tab.ringShown : false, inPage: inPage, inView: inView }
    }
    function greetingDialogForTest() { return greetingDialog }
    /// Each visible card on the page: [y in the window, height, first text].
    function cardsForTest() {
        const out = []
        const all = []
        for (let i = 0; i < pageCol.children.length; i++) {
            const c = pageCol.children[i]
            if (c.objectName === "cardGroup" && c.visible) { for (let j = 0; j < c.children.length; j++) all.push(c.children[j]) }
            else all.push(c)
        }
        for (const c of all) {
            if (!c.visible || c.radius !== 8 || c.height <= 0) continue
            let t = c.title !== undefined ? c.title : ""
            out.push([Math.round(c.mapToItem(null, 0, 0).y * 10) / 10, Math.round(c.height * 10) / 10, t])
        }
        return out
    }
    /// The visible texts of the card titled `title` as [y, height, text]
    /// relative to the card (rows compared with Teams' cardrows dump).
    function cardRowsForTest(title) {
        const all = []
        for (let i = 0; i < pageCol.children.length; i++) {
            const c = pageCol.children[i]
            if (c.objectName === "cardGroup") { for (let j = 0; j < c.children.length; j++) all.push(c.children[j]) }
            else all.push(c)
        }
        const card = all.find(c => c.visible && c.radius === 8 && c.title === title)
        if (!card) return []
        const out = []
        const walk = it => {
            for (var ch of it.children) {
                if (!ch.visible) continue
                if (ch.text !== undefined && typeof ch.text === "string" && ch.text.length && ch.width > 0)
                    out.push([Math.round(ch.mapToItem(card, 0, 0).y * 10) / 10, Math.round(ch.height * 10) / 10, ch.text.slice(0, 40)])
                walk(ch)
            }
        }
        walk(card)
        return out.sort((a, b) => a[0] - b[0])
    }
    function scrollToForTest(y) { content.contentY = Math.max(0, Math.min(y, content.contentHeight - content.height)) }
    /// Test hooks: Notifications ▸ Apps' panels, a row's choice.
    function openAppsForTest() { const o = {}; (mt.appNotifications || []).forEach(a => o[a.id] = true); appNotif.open = o }
    function appLevelForTest(id, types, toastDefault) {
        const sv = prop("userGraphSettings", [id], {})
        const g = t => ((sv.activityGenerationSettings || {})[t]) !== false
        const b = t => { var v = (sv.toastSettings || {})[t]; return v === undefined ? toastDefault : v === true }
        return !types.some(g) ? 2 : types.some(b) ? 0 : 1
    }
    function setAppLevelForTest(id, types, lv) {
        const gen = {}, toast = {}
        for (const t of types) { gen[t] = lv !== 2; toast[t] = lv === 0 }
        const p = {}; p[id] = { activityGenerationSettings: gen, toastSettings: toast }
        Backends.settings.changeSetting("prop", "userGraphSettings", JSON.stringify(p))
    }
    /// --vm-transfer-test (TASK-0180): the voicemail answer rule and its
    /// transfer target: "state", "rule" <rule>, "type" <text>, "pick"
    /// <mri> <oid>, "remove", "raw" <settings JSON> (a whole voicemail
    /// settings save, to put settings back).
    function vmTransferForTest(what, a, b) {
        if (what === "rule") calls.pickRule(a)
        else if (what === "type") transferPicker.typeForTest(a)
        else if (what === "pick") calls.pickTarget(a, b)
        else if (what === "remove") transferPicker.removed()
        else if (what === "raw") setMt("voicemail", JSON.parse(a))
        const at = it => { var p = it.mapToItem(null, 0, 0); return [Math.round(p.x * 10) / 10, Math.round(p.y * 10) / 10, Math.round(it.width * 10) / 10, Math.round(it.height * 10) / 10] }
        return JSON.stringify({ rule: calls.rule, pending: calls.pendingRule, saved: calls.vm, targetMri: calls.targetMri, cleared: calls.targetCleared,
            picker: transferPicker.visible ? at(transferPicker) : null, rows: transferPicker.visible ? transferPicker.rowsForTest() : [] })
    }
    // Settings ▸ Devices' camera controls and spatial audio, and
    // Accessibility's TTY card (TASK-0158, 0157, 0151 harnesses).
    function scrollToCardForTest(card) { const c = card === "video" ? videoCard : card === "tty" ? ttyCard : devices; content.contentY = Math.max(0, Math.min(pageCol.y + c.y - 12, content.contentHeight - content.height)) }
    function cameraForTest() { return { camera: videoCard.currentCamera, cameras: videoCard.cameras.map(c => c.name), previewing: videoCard.previewing, autoOn: autoCamRow.on, rowY: autoCamRow.mapToItem(videoCard, 0, 0).y, cardH: videoCard.height, blocked: videoCard.blocked } }
    function toggleAutoCameraForTest(on) { autoCamRow.toggled(on) }
    function openCameraSettingsForTest() { cameraSettings.show(videoCard.currentCamera, (videoCard.cameras.find(c => c.path === videoCard.currentCamera) || {}).name || "") }
    function cameraSettingsForTest() { return cameraSettings }
    function spatialRowForTest() { return { on: spatialRow.on, usable: spatialRow.usable, capable: spatialRow.capable, y: spatialRow.mapToItem(devices, 0, 0).y, h: spatialRow.height, cardH: devices.height } }
    function toggleSpatialForTest(on) { spatialRow.toggled(on) }
    function ttyForTest() { return { changed: ttyCard.changed, h: ttyCard.height, setting: Backends.settings.setting("ttyMode") } }
    function toggleTtyForTest(on) { Backends.settings.setSetting("ttyMode", on ? "true" : "false"); ttyCard.changed = true }
    /// Editor spellcheck (the Editor card's links): General scrolled to it,
    /// or its Manage spellcheck languages page.
    // Teams' Editor card links (compose-add-ons): Manage languages... opens
    // General › Manage spellcheck languages; Editor settings... General at
    // its "editor-spellcheck-section".
    function showEditor(manage) {
        if (manage) launchSection("general_settings_editor_sdk_manage_spellcheck_languages_page_title")
        else launchSection("general-editor-spellcheck-section", { settingCategory: "general", settingId: "editor-spellcheck-section", settingSectionId: "editor-spellcheck-section" })
    }
    /// Test hooks: General scrolled to Language and regional formats; the card.
    function scrollToRegionalForTest() { content.contentY = Math.max(0, Math.min(pageCol.y + regionalCard.y - 12, content.contentHeight - content.height)) }
    function regionalForTest() { return regionalCard }
    /// Test hook: General scrolled to the Translation card.
    function openTranslationTargetForTest(open) { if (open) translationTargetBox.openList(); else translationTargetBox.closeList() }
    function scrollToTranslationForTest() { content.contentY = Math.max(0, Math.min(pageCol.y + translationCard.y - 12, content.contentHeight - content.height)) }

    // A Synced contacts source (Teams' sync source control, 700 x 70, a
    // #D1D1D1 edge, radius 4): its 20 px glyph at 22, the source (14 bold)
    // over the account (12 bold) at 72, and Sync or Remove (14 semibold,
    // brand) at the end, or the mobile device's chevron.
    component SyncSource: Rectangle {
        id: src
        property string title
        property string account: ""
        property string action: ""
        property bool mobile: false
        signal act()
        // (As wide as the page allows, at most 700: Sync and Remove stay in
        // view in a narrow window.)
        width: parent ? Math.min(parent.width, 700) : 700; height: 70; radius: 4
        color: src.mobile && srcHover.hovered ? root.th.rowHover : "transparent"
        border.width: 1; border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF")
        FluentIcon {
            x: 22; anchors.verticalCenter: parent.verticalCenter; size: 20
            name: src.mobile ? "phone-mobile-20" : "outlook-logo-20"
            color: src.mobile ? root.th.hc("#6264A2", "#FFFFFF") : root.th.textStrong
        }
        Column {
            x: 72; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 72 - 120
            Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: src.title; font.family: root.th.font; font.pixelSize: 14; font.bold: true; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.text }
            Text { visible: !!src.account; width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: src.account; font.family: root.th.font; font.pixelSize: 12; font.bold: true; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.text }
        }
        FluentIcon { visible: src.mobile; x: parent.width - 22 - 24; anchors.verticalCenter: parent.verticalCenter; name: "chevron-right-20"; size: 24; color: root.th.textStrong }
        Text {
            id: actText
            visible: !src.mobile && !!src.action
            anchors.right: parent.right; anchors.rightMargin: 26; anchors.verticalCenter: parent.verticalCenter
            textFormat: Text.PlainText
            text: src.action; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.brandForeground1
            font.underline: actHover.hovered
            HoverHandler { id: actHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: src.act() }
            Accessible.role: Accessible.Button
            Accessible.name: src.title + " " + src.account + " " + src.action
            Accessible.onPressAction: src.act()
        }
        HoverHandler { id: srcHover; enabled: src.mobile; cursorShape: Qt.PointingHandCursor }
        TapHandler { enabled: src.mobile; onTapped: src.act() }
        Accessible.role: src.mobile ? Accessible.Button : Accessible.Grouping
        Accessible.name: src.title
    }
}
