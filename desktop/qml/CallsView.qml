// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic
import QtMultimedia

// The Calls app, laid out as Teams desktop's (measured at 1x): a header
// with the Calls tile, the Personal tab and View contacts; then three
// panes: dial (find someone and call), History, and Speed dial (or a
// call's Details while one is open).
//
// History as Teams' call history table (calls-main-app, read on winpc
// 2026-11-27 with the same account): each row is named as Teams names it
// (a group call by its chat's topic, else its other people; a call with
// one person by them), says Outgoing / Incoming / Missed incoming ("… from
// <caller>" on a group call), and has the time or date with the duration
// under it. Hovering shows ··· (and Call on a 1:1 row); clicking opens
// Details.
Item {
    id: root
    property var calls: []
    /// People search results for the dial box ([{id, name, mail, job_title}]).
    property var people: []
    /// Your MRI (Teams shows "you" where the log names you).
    property string myMri: ""
    /// A person's presence by MRI (empty when unknown).
    property var presenceFor: function(mri) { return "" }
    /// Whether a person is already one of your contacts (Teams then leaves
    /// out Add contact).
    property var isContact: function(mri) { return false }
    signal openChatWith(string mri, string name)
    signal callPerson(string oid, string name)
    signal searchPeople(string query)
    /// A group call's chat (by thread), a 1:1 chat with `mri`, or (a group
    /// call outside a chat) a new chat with its people ([{mri, name}]).
    signal openChat(string mri, string name, string threadId, var people)
    /// Call back: the person, or the group call's chat.
    signal startCall(string mri, string name, string threadId, bool video)
    signal quickMessage(string mri, string name, string threadId, string text)
    signal addContact(var person)
    signal showOrg(string mri)
    signal toast(string text)
    signal toastError(string text)
    /// Open Settings at Teams' section id (launchSection).
    signal openSettings(string id)
    /// A call's recording card (Details): its recap window, at a tab
    /// ("transcript", else its recording), and its Share menu.
    signal openCallRecap(var ref, string tab)
    signal shareCallRecap(var ref, Item anchor)
    /// A link the call's Copilot opened (a Source: a message link).
    signal copilotLink(string url)
    /// Whether a recording card offers Share (its menu is the main
    /// window's; a popped-out Calls window has none).
    property bool canShareRecap: true
    // The call backend's newer members, read untyped (TASK-0630).
    readonly property var callsBe: callBackend
    // The chat backend (block list, quick messages), read through here.
    readonly property var chatsBe: chatBackend
    // The theme and app backend for the Details' recording section, read
    // through the view (qualified).
    readonly property Theme th: theme
    readonly property var be: backend

    // Teams' calling settings (SettingsView's synced settings), loaded when
    // the app first shows.
    readonly property var synced: settingsBackend.settingsJson ? JSON.parse(settingsBackend.settingsJson) : ({ props: {}, mt: {} })
    readonly property var mt: synced.mt || {}
    onVisibleChanged: if (visible) { if (!synced.loaded) settingsBackend.loadSettings(); loadBlocked() }
    Component.onCompleted: if (visible) loadBlocked()
    // Intelligent call delegation (Teams' isUserPAEligible: ECS
    // enablePersonalAttendant, a Copilot licence unless ECS
    // disablePALicenseCheck, and the policy offering it) and its status
    // (the banner's: Active when on, Inactive once set up, else Requires
    // setup).
    readonly property var paPolicy: mt.attendantPolicy || {}
    /// Teams Phone lines (TASK-0631, backend_settings' phoneLines): the
    /// tabs after Personal (another number of yours, or a person you take
    /// calls for) and the numbers you can call from. Teams lists a tab's
    /// own calls (its call history service filters by the line or the
    /// delegator); OST can't read that yet, so the history stays yours.
    readonly property var phoneLines: phoneLinesForTest || mt.phoneLines || ({})
    readonly property var lineTabs: (phoneLines.tabs || []).filter(t => t.tabType !== "PERSONAL")
    readonly property var callFromLines: phoneLines.lines || []
    /// (Tests: lines handed in, as no test account has any.)
    property var phoneLinesForTest: null
    /// The tab shown ("" for Personal).
    property string lineTab: ""
    readonly property var peopleNames: backend.peopleNamesJson ? JSON.parse(backend.peopleNamesJson) : ({})
    onLineTabsChanged: {
        var sla = lineTabs.filter(t => t.tabType === "SLA").map(t => t.delegatorId)
        if (sla.length) backend.resolveNames(JSON.stringify(sla))
        if (lineTab !== "" && !lineTabs.some(t => t.id === lineTab)) lineTab = ""
    }
    // (The settings are read first: ECS lookups notify nothing, so a
    // binding that stopped at them would never be evaluated again.)
    readonly property bool paEligible: {
        const policy = paPolicy.personalAttendant, copilot = mt.copilot === true
        return (policy === "Enabled" || policy === "EnabledUserOverride")
            && backend.ecsSetting("calling", "enablePersonalAttendant") === "true"
            && (copilot || backend.ecsSetting("calling", "disablePALicenseCheck") === "true")
    }
    readonly property bool paOn: paEligible && (paPolicy.personalAttendant === "Enabled" || (paPolicy.personalAttendant === "EnabledUserOverride" && (mt.attendant || {}).isEnabled === true))
    readonly property bool paCompleted: (((((synced.props || {}).userPersonalSettings) || {}).callingUserSettings) || {}).paOnboardingCompleted === true
    readonly property string paStatus: paOn ? "active" : paCompleted ? "inactive" : "requiresSetup"
    property bool paOpen: false
    readonly property bool paShown: paOpen && paEligible
    function dialPaneForTest() { return dialPane }
    function paPaneForTest() { return paPane }

    /// The type filter: "" (Teams' All), missed, incoming, outgoing or
    /// voicemail.
    property string filter: ""
    readonly property var filterLabels: ({
        "": qsTr("All", "calling:kd8zny4lf"), missed: qsTr("Missed", "calling:k7xmrv4yl"), incoming: qsTr("Incoming", "calling:k2j3ykqvs"),
        outgoing: qsTr("Outgoing", "calling:kbaldu462"), voicemail: qsTr("Voicemail", "calling:k936zg0bf")
    })
    /// Filter mode (Teams' Filter button): the name box and its type.
    property bool filtering: false
    property string nameFilter: ""
    property string filterType: ""
    readonly property var shown: calls.filter(c => {
        var t = root.filtering ? root.filterType : root.filter
        if (t === "missed" && !root.isMissed(c)) return false
        if (t === "incoming" && !(c.direction === "incoming" && !root.isMissed(c))) return false
        if (t === "outgoing" && c.direction !== "outgoing") return false
        // A call with the voicemail its caller left (Teams' Voicemail
        // filter: isOwnVoicemail or voicemailMetadata).
        if (t === "voicemail" && !c.voicemail) return false
        if (root.filtering && root.nameFilter.trim()) {
            // Teams matches the person the call resolves to (not a group
            // call's chat name), ignoring spaces, brackets, - and +.
            var strip = s => String(s || "").toLocaleLowerCase().replace(/[ ()\-+]/g, "")
            if (!c.peer_name) return false
            if (strip(c.peer_name).indexOf(strip(root.nameFilter.trim())) < 0) return false
        }
        return true
    })
    /// Shown beside Activity for a missed call or voicemail (Teams' calls
    /// list entity: History, without the dial pane).
    property bool inActivity: false
    /// Open with History on a filter (Teams' defaultFilter: MissedCalls for
    /// a missed call's activity, Voicemail for a voicemail's).
    function showFilter(f) {
        historyOpen = true
        // (a name search left open here would hide what the activity asks for)
        closeFilter.go()
        if (root.filterLabels[f] !== undefined) root.filter = f
    }
    property bool historyOpen: true
    property bool speedDialShown: true
    // Speed dial: Teams keeps it in your account, as the speed dial
    // ("Favorites") system tag on your contacts (287061
    // setSpeedDialSystemTag; TASK-0630), so Teams and OST show one list.
    /// Your contacts ([{id, mri, name, speed_dial, …}], the People app's).
    property var contacts: []
    /// Whether `mri` is one of your contacts (the Add contact item).
    function hasContact(mri) {
        var m = String(mri).toLowerCase()
        return (root.contacts || []).some(function (c) { return (c.mri || "").toLowerCase() === m })
    }
    // (a contact with only a phone number is dialled by it: "4:<number>")
    readonly property var speedDial: contacts.filter(c => c.speed_dial && (c.mri || (c.phones || []).length > 0))
        .map(c => c.mri ? { id: oidOf(c.mri), mri: c.mri, name: c.name, contact: c }
                        : { id: "4:" + c.phones[0], mri: "4:" + c.phones[0], name: c.name || c.phones[0], contact: c })
    /// Add someone ({mri, name}): tags their contact, or (not a contact
    /// yet) opens Add contact for them, which tags it once saved, as
    /// Teams' editor in speed dial mode does.
    signal addSpeedDial(var person)
    signal removeSpeedDial(var contact)
    property bool addingSpeedDial: false
    /// The call whose Details are open (its message id), "" for none.
    property string selectedId: ""
    readonly property var selected: selectedId ? (calls.find(c => c.message_id === selectedId) || null) : null

    function isMissed(c) { return c.direction === "incoming" && String(c.state).toLowerCase() === "missed" }
    function kind(c) { return isMissed(c) ? "missed" : c.direction }
    function oidOf(mri) { return (mri || "").replace(/^8:orgid:/, "") }
    /// Teams' duration (durationInMs as whole seconds, cut off, not rounded):
    /// none under a second, and none on a missed call.
    function duration(c) {
        if (isMissed(c) || !c.duration_ms || c.duration_ms < 1000) return ""
        // "1h 5m" (no minutes when 0), "5m 3s", "3s"
        // (call_history_call_duration_long_mf / _short_mf).
        return backend.durationText("history", Math.floor(c.duration_ms / 1000))
    }
    /// Teams' friendly date (438547): the time today, Yesterday, the
    /// weekday after the day eight days ago (Teams showed Saturday for six
    /// days ago and the date for eight), else the date.
    function when(iso) {
        const d = new Date(iso), now = new Date()
        if (d.toDateString() === now.toDateString()) return root.th.time(d)
        const y = new Date(now); y.setDate(now.getDate() - 1)
        if (d.toDateString() === y.toDateString()) return qsTr("Yesterday", "framework:k94p81d45")
        const week = new Date(now); week.setDate(now.getDate() - 8); week.setHours(23, 59, 59, 999)
        if (d > week) return root.th.fmtDate(d, "dddd")
        return root.th.date(d)
    }
    /// A group call's people: the others (Teams' participantList).
    function people_(c) { return c.participants || [] }
    /// Teams' name-length limit for a group call's people (446636), by the
    /// history pane's width breakpoints.
    function nameLimit(w) {
        return w >= 1680 ? 110 : w >= 1440 ? 77 : w >= 1280 ? 68 : w >= 720 ? 60 : w >= 640 ? 50 : w >= 480 ? 25 : 10
    }
    /// The row's name and its full form (519822 YD / 185731): a group call
    /// by its chat's topic, its one other person, or their given names
    /// while they fit the limit, then ", +N".
    function names(c, w) {
        const unknown = qsTr("Unknown user", "calling:kbs1wcsq5")
        if (!c.is_group) { const n = c.peer_name || unknown; return { display: n, title: n } }
        if (c.title) return { display: c.title, title: c.title }
        const ps = people_(c)
        if (ps.length === 1) { const n = ps[0].name || unknown; return { display: n, title: n } }
        const limit = nameLimit(w)
        let display = "", title = "", over = 0
        ps.forEach((p, i) => {
            var first = p.given || p.name || unknown, full = p.name || unknown
            var last = i === ps.length - 1
            if (over || display.length > limit || (i && (display + ", " + first).length > limit)) {
                title += (last ? " and " : ", ") + full; over += 1; return
            }
            if (display) { display += ", " + first; title += (last ? " and " : ", ") + full }
            else { display = first; title = full }
        })
        if (over) display += ", +" + over
        return { display: display, title: title }
    }
    /// The second line (519822 Hi): "Transferred by …" on a call someone
    /// transferred to you; else Outgoing, Incoming, Missed incoming, a group
    /// call's "… from <caller>".
    function description(c) {
        if (c.transferor_mri) {
            const by = c.transferor_name || qsTr("Unknown user", "calling:kbs1wcsq5")
            return isMissed(c) ? qsTr("Missed transfer by %1", "calling:ka1jmib24").arg(by) : qsTr("Transferred by %1", "calling:k35zdx258").arg(by)
        }
        const caller = c.is_group ? (c.originator_name || "") : ""
        if (c.direction === "outgoing") return qsTr("Outgoing", "calling:kbaldu462")
        // A voicemail on a call that wasn't missed (forwarded straight to it).
        if (c.voicemail && !isMissed(c) && !caller) return qsTr("Forwarded to voicemail", "calling:k1o6yucp0")
        if (isMissed(c)) return caller ? qsTr("Missed incoming from %1", "calling:k6vhphwyh").arg(caller) : qsTr("Missed incoming", "calling:k36wdsx6g")
        return caller ? qsTr("Incoming from %1", "calling:k232pknp6").arg(caller) : qsTr("Incoming", "calling:k2j3ykqvs")
    }
    function icon(c) { return isMissed(c) ? "call-missed-16" : c.direction === "outgoing" ? "call-outbound-16" : "call-inbound-16" }
    /// Who the pictures show: a group call's others, else the person.
    function faces(c) {
        if (c.is_group && people_(c).length > 0) return people_(c).map(p => ({ mri: p.mri, name: p.name || "?" }))
        return [{ mri: c.peer_mri || "", name: c.peer_name || "?", phone: isPstn(c) }]
    }
    function isSelf(c) { return !!root.myMri && c.peer_mri === root.myMri }
    /// A call with a phone number (Teams' isPstn: its person is a 4: MRI).
    function isPstn(c) { return !!c && !c.is_group && String(c.peer_mri || "").startsWith("4:") }
    /// Teams' isPstnCallingAllowed (your calling policy): Call back and the
    /// row's Call reach a phone number only with it.
    readonly property bool pstnCalling: dialPane.pstn
    /// Whether the row's ··· has Call back and its hover a Call button
    /// (Teams' isAcsCallingAllowed rule: not yourself; a phone number only
    /// with PSTN calling).
    function canCallBack(c) { return !c.is_group && !!c.peer_mri && !isSelf(c) && (!isPstn(c) || root.pstnCalling) }
    /// Call the call's person: a phone number is dialled as the dial pad
    /// dials it, a Teams user rung from your 1:1 chat with them.
    function callBack(c) {
        if (isPstn(c)) callBackend.callPhoneNumber(String(c.peer_mri).slice(2))
        else root.callPerson(oidOf(c.peer_mri), c.peer_name)
    }
    /// The numbers and people you blocked (Teams' block list, as Settings ▸
    /// Privacy shows it), read when the app shows and after Block / Unblock.
    property var blocked: []
    function loadBlocked() { root.chatsBe.channelAction("people-list", "", "", JSON.stringify({ list: "blocked" })) }
    function isBlocked(mri) { const m = String(mri || "").toLowerCase(); return root.blocked.some(b => String(b).toLowerCase() === m) }
    /// Block list changes accepted in the last two minutes ({mri: {on, at}}).
    property var blockChanges: ({})
    function withChanges(list) {
        const now = Date.now()
        let out = list.map(b => String(b).toLowerCase())
        for (const m in root.blockChanges) {
            const c = root.blockChanges[m]
            if (now - c.at > 120000) continue
            out = out.filter(b => b !== m)
            if (c.on) out.push(m)
        }
        return out
    }
    function setBlocked(mri, on) { root.chatsBe.channelAction(on ? "people-list-add" : "people-list-remove", "", "", JSON.stringify({ list: "blocked", mri: mri })) }
    Connections {
        target: root.chatsBe
        function onChannelActionResultChanged() {
            let r = {}
            try { r = JSON.parse(root.chatsBe.channelActionResult || "{}") } catch (e) { return }
            if (r.op === "people-list" && r.ok && r.data && r.data.list === "blocked") root.blocked = root.withChanges(r.data.mris || [])
            // Teams updates its copy of the list when the change is accepted
            // (setCallBlockingQueryCache): the service's list can still be
            // the old one for a while after, so a list read in that time
            // keeps the change. (A failed Block or Unblock is only logged, as
            // Teams does.)
            else if ((r.op === "people-list-add" || r.op === "people-list-remove") && r.list === "blocked" && r.ok) {
                const ch = Object.assign({}, root.blockChanges)
                ch[String(r.mri || "").toLowerCase()] = { on: r.op === "people-list-add", at: Date.now() }
                root.blockChanges = ch
                root.blocked = root.withChanges(root.blocked)
            }
        }
    }
    /// The person (or chat) Call back, Chat and the Details buttons reach.
    function chatTarget(c) {
        return c.is_group ? { mri: "", name: names(c, history.width).title, thread: c.thread_id || "", people: people_(c) }
            : { mri: c.peer_mri || "", name: c.peer_name || "", thread: "", people: [] }
    }
    function openDetails(c) {
        root.selectedId = c.message_id
        if (c.unread && c.activity_id) callBackend.markCallRead(c.activity_id)
    }
    // The row's ··· menu (Teams' call history row menu jt, 26304): a 1:1
    // row has Call back, Chat, Remove from view, Add to speed dial, Add
    // contact and Report call; a group call's Chat, Remove from view and
    // Report call. A phone number's has no Chat (Teams' canChat: no SMS
    // chats) and has Block, or Unblock once it's on your block list
    // (Teams' isPstnContactBlocked), before Report call.
    function menuItems(c) {
        const its = []
        const pstn = isPstn(c)
        if (canCallBack(c)) its.push({ key: "callback", label: qsTr("Call back", "calling:k5hbq9mjl") })
        if (!pstn) its.push({ key: "chat", label: qsTr("Chat", "calling:kbjiypjsi") })
        its.push({ key: "remove", label: qsTr("Remove from view", "calling:k7kzq6d1n") })
        if (!c.is_group && c.peer_mri && !isSelf(c)) {
            if (!root.speedDial.some(s => s.id === oidOf(c.peer_mri) || String(c.peer_mri).startsWith("4:") && String(s.id).replace(/[^0-9]/g, "") === String(c.peer_mri).replace(/[^0-9]/g, ""))) its.push({ key: "speeddial", label: qsTr("Add to speed dial", "calling:kblargjnx") })
            if (!root.hasContact(c.peer_mri)) its.push({ key: "contact", label: qsTr("Add contact", "calling:k8q1n3jdg") })
        }
        if (pstn) its.push(isBlocked(c.peer_mri) ? { key: "unblock", label: qsTr("Unblock", "calling:k60kit4ha") } : { key: "block", label: qsTr("Block", "calling:kc2ylt7up") })
        its.push({ key: "report", label: qsTr("Report call", "calling:kjwuxd0j") })
        return its
    }
    function act(key, c) {
        const t = chatTarget(c)
        if (key === "callback") { if (isPstn(c)) callBack(c); else root.startCall(t.mri, t.name, t.thread, false) }
        else if (key === "chat") root.openChat(t.mri, t.name, t.thread, t.people)
        else if (key === "remove") { if (root.selectedId === c.message_id) root.selectedId = ""; callBackend.removeCall(c.message_id) }
        else if (key === "speeddial") root.addSpeedDial({ mri: c.peer_mri, name: c.peer_name })
        // (a phone number: a new contact with that number, as Teams' editor
        // opens for one)
        else if (key === "contact") root.addContact(isPstn(c) ? { phone: c.peer_number || String(c.peer_mri).slice(2) } : { mri: c.peer_mri, name: c.peer_name })
        else if (key === "block" || key === "unblock") setBlocked(c.peer_mri, key === "block")
        else if (key === "report") reportDialog.start(c)
    }

    Rectangle { anchors.fill: parent; color: root.th.surface }

    // Header: tile, title, Personal tab, View contacts, speed dial toggle.
    // Teams' calls header (26304, 2026-11-29): the emblem 28 x 28 (its
    // --vr-header-avatar-size, radius 3) 20 in, the call glyph 20 in it;
    // the title (18/700, line 24) with 4 padding after a 12 gap, so its
    // text starts 16 after the emblem.
    Item {
        id: header
        width: parent.width; height: 61
        Rectangle {
            id: hcFill1
            x: 20; y: 16; width: 28; height: 28; radius: 3
            color: root.th.brandFill
            FluentIcon { anchors.centerIn: parent; name: "call-filled"; size: 20; color: root.th.onFill(hcFill1, "white") }
        }
        Text {
            id: headerTitle
            // (its text 1 above the emblem's middle, as Teams draws it)
            x: hcFill1.x + hcFill1.width + 16; anchors.verticalCenter: parent.verticalCenter; anchors.verticalCenterOffset: -2.5
            text: qsTr("Calls")
            font.family: root.th.font; font.pixelSize: 18; font.weight: Font.Bold
            color: root.th.text
        }
        // The Personal tab right after the title (its box 75 wide from 127,
        // the indicator 51 x 3 under the centred text).
        Item {
            id: personalTab
            x: 127; y: 3; width: 75; height: 54
            Text {
                anchors.centerIn: parent
                text: qsTr("Personal")
                font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold
                color: root.th.text
            }
            Rectangle { visible: root.lineTab === ""; anchors.bottom: parent.bottom; x: 12; width: parent.width - 24; height: 3; radius: 1.5; color: root.th.brand }
            TapHandler { enabled: root.lineTabs.length > 0; onTapped: root.lineTab = "" }
            Accessible.role: Accessible.PageTab
            Accessible.name: qsTr("Personal")
            Accessible.selected: root.lineTab === ""
        }
        // Teams Phone lines (Teams' CallsAppTabs): a tab per other number
        // you have (its number) and per person you take calls for (their
        // picture and name), after Personal, as wide as their text with
        // Personal's 12 px either side. None without them.
        Row {
            x: personalTab.x + personalTab.width; y: 3
            Repeater {
                model: root.lineTabs
                Item {
                    id: lineTabItem
                    required property var modelData
                    readonly property bool sla: modelData.tabType === "SLA"
                    readonly property string label: sla ? (root.peopleNames[modelData.delegatorId] || "") : modelData.displayName
                    width: lineTabRow.implicitWidth + 24; height: 54
                    Row {
                        id: lineTabRow
                        anchors.centerIn: parent
                        spacing: 6
                        Avatar { visible: lineTabItem.sla; anchors.verticalCenter: parent.verticalCenter; size: 20; name: lineTabItem.label || "?"; photoId: lineTabItem.modelData.delegatorId }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: lineTabItem.label
                            textFormat: Text.PlainText
                            font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold
                            color: root.th.text
                        }
                    }
                    Rectangle { visible: root.lineTab === lineTabItem.modelData.id; anchors.bottom: parent.bottom; x: 12; width: parent.width - 24; height: 3; radius: 1.5; color: root.th.brand }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.lineTab = lineTabItem.modelData.id }
                    Accessible.role: Accessible.PageTab
                    Accessible.name: lineTabItem.label
                    Accessible.selected: root.lineTab === lineTabItem.modelData.id
                }
            }
        }
        Rectangle {
            id: hcFill2
            x: parent.width - 186; y: 15; width: 139; height: 31; radius: root.th.radius
            color: vch.hovered ? root.th.rowHover : root.th.input
            border.color: root.th.stroke
            Row {
                anchors.centerIn: parent
                spacing: 8
                Text { text: qsTr("View contacts"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.onFill(hcFill2, root.th.text) }
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "share-20"; size: 16; color: root.th.onFill(hcFill2, root.th.textStrong) }
            }
            HoverHandler { id: vch; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: backend.openExternal("https://outlook.office.com/people/") }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("View contacts")
        }
        Rectangle {
            id: hcFill3
            x: parent.width - 43; y: 15; width: 32; height: 31; radius: root.th.radius
            color: sdt.hovered ? root.th.rowHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "people"; size: 20; color: root.th.onFill(hcFill3, root.speedDialShown && !root.paOpen ? root.th.brand : root.th.textStrong) }
            HoverHandler { id: sdt; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { if (root.paOpen) { root.paOpen = false; root.speedDialShown = true } else root.speedDialShown = !root.speedDialShown } }
            Accessible.role: Accessible.Button
            Accessible.name: root.speedDialShown && !root.paOpen ? qsTr("Close speed dial") : qsTr("Open speed dial")
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: root.th.dividerSoft }
    }

    // Dial: find someone or a number, then call (CallsDialPane).
    Item {
        id: dial
        visible: !root.inActivity
        anchors { top: header.bottom; bottom: parent.bottom; left: parent.left }
        width: root.inActivity ? 0 : 380
        Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: root.th.dividerSoft }
        CallsDialPane {
            id: dialPane
            anchors.fill: parent
            people: root.people
            mt: root.mt
            attendantOn: root.paOn
            callFromLines: root.callFromLines
            delegators: root.lineTabs.filter(t => t.tabType === "SLA").map(t => ({ id: t.delegatorId, name: root.peopleNames[t.delegatorId] || "" }))
            tabLine: { var t = root.lineTabs.find(x => x.id === root.lineTab); return t && t.tabType === "PHONELINE" ? t.alternateId : "" }
            tabDelegator: { var t = root.lineTabs.find(x => x.id === root.lineTab); return t && t.tabType === "SLA" ? t.delegatorId : "" }
            onCallPerson: (oid, name) => root.callPerson(oid, name)
            onSearchPeople: q => root.searchPeople(q)
            onOpenSettings: id => root.openSettings(id)
            onUnpark: unparkDialog.start()
        }
    }

    // A call's pictures: one person, or a group call's first two people
    // side by side in one circle (Teams' group avatar: each picture's
    // middle, a 1 px gap between).
    component CallFaces: Item {
        id: cf
        property var faces: []
        property int size: 32
        property string presence: ""
        property color background: root.th.surface
        width: size; height: size
        Avatar {
            visible: cf.faces.length < 2
            size: cf.size
            name: cf.faces.length ? cf.faces[0].name : "?"
            photoId: cf.faces.length ? cf.faces[0].mri : ""
            phone: cf.faces.length === 1 && !!cf.faces[0].phone
            presence: cf.presence
        }
        Repeater {
            model: cf.faces.length >= 2 ? 2 : 0
            Item {
                required property int index
                x: index === 0 ? 0 : cf.size / 2 + 0.5
                width: cf.size / 2 - 0.5; height: cf.size
                clip: true
                Avatar {
                    x: -cf.size / 4 + (parent.index === 0 ? 0 : -0.5)
                    size: cf.size; square: true; squareRadius: 0; ring: false
                    name: cf.faces[parent.index].name
                    photoId: cf.faces[parent.index].mri
                }
            }
        }
        RoundedCorners {
            visible: cf.faces.length >= 2
            anchors.fill: parent
            radius: cf.size / 2
            background: cf.background
        }
    }

    // Teams' trust indicator after a phone number's name (icon only: the
    // person-warning 16 glyph in NeutralForeground3, 4 after the name and
    // centred on it; its aria label "External unfamiliar").
    component TrustGlyph: FluentIcon {
        name: "people-error-16-filled"; size: 16
        color: root.th.textSecondary
        Accessible.role: Accessible.StaticText
        Accessible.name: qsTr("External unfamiliar", "people:kgtydtx")
        Accessible.ignored: false
    }

    // History
    Item {
        id: history
        anchors { top: header.bottom; bottom: parent.bottom; left: dial.right; right: sidePane.visible ? sidePane.left : parent.right }
        Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: root.th.dividerSoft }
        // Teams' Intelligent call delegation banner (calls-main-app's
        // PA onboarding banner, for a user it's offered to: ECS
        // enablePersonalAttendant, a Copilot licence and the policy): its
        // glyph (24 at 20), the title (14/700, 10 after it), the status
        // badge 10 after that (10/600 #616161 on #F0F0F0, 16 tall, radius
        // 4: Requires setup, Inactive once set up, Active when on) and the
        // pane toggle at the end (padding 20); 49.3 tall over a #F0F0F0
        // line (measured over CDP on winpc 2026-11-27), #EBEBEB while the
        // pane is open.
        Rectangle {
            id: paBanner
            visible: root.paEligible
            width: parent.width; height: visible ? 50 : 0
            color: root.paOpen ? root.th.pick("#EBEBEB", "#2E2E2E", "#000000") : pbh.hovered ? root.th.rowHover : "transparent"
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.th.tableBorder; color: root.th.pick("#F0F0F0", "#2E2E2E", "#FFFFFF") }
            Image { x: 20; anchors.verticalCenter: parent.verticalCenter; width: 24; height: 24; source: "../assets/illustrations/personal-attendant-avatar.svg"; sourceSize: Qt.size(48, 48) }
            Text {
                id: paTitle
                x: 54; anchors.verticalCenter: parent.verticalCenter
                text: qsTr("Intelligent call delegation")
                font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Bold; color: root.th.onFill(paBanner, root.th.text)
            }
            Rectangle {
                id: paBadge
                x: paTitle.x + paTitle.implicitWidth + 10; anchors.verticalCenter: parent.verticalCenter
                height: 16; radius: 4; width: badgeRow.implicitWidth + 8
                color: root.paStatus === "active" ? root.th.pick("#F1FAF1", "#052505", "#000000") : root.th.pick("#F0F0F0", "#3D3D3D", "#000000")
                border.color: root.paStatus === "active" ? root.th.pick("#9FD89F", "#107C10", "#FFFFFF") : "transparent"
                Row {
                    id: badgeRow
                    anchors.centerIn: parent; spacing: 4
                    Rectangle { visible: root.paStatus !== "requiresSetup"; anchors.verticalCenter: parent.verticalCenter; width: 6; height: 6; radius: 3; color: root.paStatus === "active" ? root.th.pick("#107C10", "#54B054", "#FFFFFF") : root.th.textSecondary }
                    Text { text: root.paStatus === "active" ? qsTr("Active") : root.paStatus === "inactive" ? qsTr("Inactive") : qsTr("Requires setup"); font.family: root.th.font; font.pixelSize: 10; font.weight: Font.DemiBold; color: root.th.onFill(paBadge, root.th.textSecondary) }
                }
            }
            FluentIcon { anchors.right: parent.right; anchors.rightMargin: 20; anchors.verticalCenter: parent.verticalCenter; name: root.paOpen ? "panel-right-contract-20-filled" : "panel-right-expand-20"; size: 20; color: root.th.onFill(paBanner, root.th.textStrong) }
            HoverHandler { id: pbh; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { root.paOpen = !root.paOpen; if (root.paOpen) root.selectedId = "" } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Toggle intelligent call delegation settings panel")
            Accessible.checkable: true
            Accessible.checked: root.paOpen
        }
        Item {
            id: histHead
            y: paBanner.height
            width: parent.width; height: 48
            Rectangle {
                id: hcFill6
                visible: !root.filtering
                x: 17; y: 8; width: 88; height: 35; radius: root.th.radius
                color: hhh.hovered ? root.th.rowHover : "transparent"
                // Teams' accordion button: its icon slot (20) at the
                // button's start, CaretDown / CaretRight 20 filled drawn at
                // 12 in it (its glyph 25 into the pane), the heading 44 in.
                FluentIcon { id: historyCaret; x: 5; anchors.verticalCenter: parent.verticalCenter; name: root.historyOpen ? "caret-down-20-filled" : "caret-right-20-filled"; size: 12; color: root.th.onFill(hcFill6, root.th.text) }
                Text { x: 26; anchors.verticalCenter: parent.verticalCenter; text: qsTr("History"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.Bold; color: root.th.onFill(hcFill6, root.th.text) }
                HoverHandler { id: hhh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.historyOpen = !root.historyOpen }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("History")
            }
            // The type filter, as Teams' brand pill: its menu lists the
            // other choices (All, Missed, Incoming, Outgoing, Voicemail
            // without the current one).
            Rectangle {
                id: hcFill7
                visible: !root.filtering
                anchors.right: filterButton.left; anchors.rightMargin: 12; y: 13
                height: 25; radius: 12.5
                width: pillText.implicitWidth + 38
                color: pfh.hovered ? root.th.brandHover : root.th.brandFill
                Text { id: pillText; x: 12; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: root.filterLabels[root.filter]; font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.onFill(hcFill7, "white") }
                FluentIcon { anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 12; color: root.th.onFill(hcFill7, "white") }
                HoverHandler { id: pfh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: filterMenu.open() }
                Accessible.role: Accessible.ComboBox
                Accessible.name: qsTr("Show %1").arg(root.filterLabels[root.filter])
                MenuPopup {
                    id: filterMenu
                    width: 180; y: parent.height + 4
                    readonly property var keys: ["", "missed", "incoming", "outgoing", "voicemail"].filter(k => k !== root.filter)
                    items: keys.map(k => ({ label: root.filterLabels[k] }))
                    onPicked: i => root.filter = keys[i]
                }
            }
            Rectangle {
                id: filterButton
                visible: !root.filtering
                anchors.right: parent.right; anchors.rightMargin: 16; y: 8
                width: 32; height: 32; radius: root.th.radius
                color: fbh.hovered ? root.th.rowHover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "filter-20"; size: 20; color: root.th.onFill(filterButton, root.th.textStrong) }
                HoverHandler { id: fbh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { root.filtering = true; root.filterType = ""; nameBoxField.text = ""; nameBoxField.forceActiveFocus() } }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Filter", "calling:kbw1hyjb6")
            }
            // Filter mode: "Filter by name or number", its type (··· or the
            // chosen type's chip) and X.
            Rectangle {
                id: filterBox
                visible: root.filtering
                x: 20; y: 8; height: 32; radius: root.th.radius
                width: parent.width - 20 - (typeChip.visible ? typeChip.width + 8 : 40) - 48
                color: root.th.pick("#F5F5F5", "#292929", "#000000")
                border.color: root.th.hc("transparent", "#FFFFFF")
                Rectangle { anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: nameBoxField.activeFocus ? 2 : 0; radius: 1; color: root.th.brand }
                TextInput {
                    id: nameBoxField
                    x: 12; width: parent.width - 24
                    anchors.verticalCenter: parent.verticalCenter
                    font.family: root.th.font; font.pixelSize: root.th.base
                    color: root.th.text
                    clip: true
                    onTextChanged: root.nameFilter = text
                    Keys.onEscapePressed: closeFilter.go()
                    Text { visible: !nameBoxField.text; text: qsTr("Filter by name or number", "calling:k24cfd7mn"); color: root.th.textSecondary; font: nameBoxField.font }
                    Accessible.role: Accessible.EditableText
                    Accessible.name: qsTr("Filter by name or number", "calling:k24cfd7mn")
                }
            }
            Rectangle {
                id: typeMore
                visible: root.filtering && !root.filterType
                anchors.left: filterBox.right; anchors.leftMargin: 8; y: 8
                width: 32; height: 32; radius: root.th.radius
                color: tmh.hovered ? root.th.rowHover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: root.th.onFill(typeMore, root.th.brand) }
                HoverHandler { id: tmh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: typeMenu.open() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("More actions", "calling:k8bpyqfoc")
                MenuPopup {
                    id: typeMenu
                    width: 160; y: parent.height + 4
                    x: parent.width - width
                    readonly property var keys: ["outgoing", "incoming", "missed", "voicemail"]
                    items: keys.map(k => ({ label: root.filterLabels[k] }))
                    onPicked: i => root.filterType = keys[i]
                }
            }
            Rectangle {
                id: typeChip
                visible: root.filtering && !!root.filterType
                anchors.left: filterBox.right; anchors.leftMargin: 4; y: 12
                height: 24; radius: 12
                width: chipText.implicitWidth + 40
                color: root.th.pick("#EBEBEB", "#3D3D3D", "#000000")
                border.color: root.th.hc("transparent", "#FFFFFF")
                Text { id: chipText; x: 10; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: root.filterLabels[root.filterType] || ""; font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.onFill(typeChip, root.th.text) }
                FluentIcon { anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter; name: "dismiss-16"; size: 16; color: root.th.onFill(typeChip, root.th.text) }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.filterType = "" }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Remove filter %1", "calling:kvl9rc3x").arg(root.filterLabels[root.filterType] || "")
            }
            Rectangle {
                id: closeFilter
                visible: root.filtering
                anchors.right: parent.right; anchors.rightMargin: 16; y: 8
                width: 32; height: 32; radius: root.th.radius
                color: cfh.hovered ? root.th.rowHover : "transparent"
                function go() { root.filtering = false; root.filterType = ""; nameBoxField.text = "" }
                FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(closeFilter, root.th.textStrong) }
                HoverHandler { id: cfh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: closeFilter.go() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Close", "calling:k36hz6ymy")
            }
        }
        ListView {
            id: list
            visible: root.historyOpen
            anchors { top: histHead.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
            clip: true
            model: root.shown
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            delegate: Rectangle {
                id: row
                required property var modelData
                required property int index
                function openMenu() { rowMenu.open() }
                function closeMenu() { rowMenu.close() }
                readonly property string k: root.kind(modelData)
                readonly property bool missed: k === "missed"
                readonly property bool unread: missed && !!modelData.unread
                readonly property bool open: root.selectedId === modelData.message_id
                readonly property bool hot: rh.hovered || rowMenu.opened || root.testHover === index
                readonly property var label: root.names(modelData, history.width)
                readonly property bool oneToOne: !modelData.is_group && !!modelData.peer_mri && !root.isSelf(modelData)
                readonly property bool pstn: root.isPstn(modelData)
                width: list.width; height: 51
                color: hot ? root.th.rowHover : open ? root.th.pick("#F0F0F0", "#2E2E2E", "#1AEBFF") : "transparent"
                // An unread missed call's red dot.
                Rectangle {
                    visible: row.unread
                    x: 9; anchors.verticalCenter: parent.verticalCenter
                    width: 4; height: 4; radius: 2
                    color: root.th.redForeground1
                }
                CallFaces {
                    x: 18; anchors.verticalCenter: parent.verticalCenter
                    size: 32
                    faces: root.faces(row.modelData)
                    // (a single picture has the person's presence, as Teams)
                    presence: root.faces(row.modelData).length === 1 && !root.isSelf(row.modelData) ? root.presenceFor(root.faces(row.modelData)[0].mri) : ""
                    background: row.color.a > 0 ? row.color : root.th.surface
                }
                Column {
                    x: 64; anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - 64 - (row.hot ? (root.canCallBack(row.modelData) ? 130 : 60) : 100 + (row.modelData.voicemail ? 32 : 0))
                    Item {
                        width: parent.width; height: rowName.height
                        Text {
                            id: rowName
                            width: Math.min(implicitWidth, parent.width - (row.pstn ? 20 : 0)); elide: Text.ElideRight
                            textFormat: Text.PlainText
                            text: row.label.display
                            font.family: root.th.font; font.pixelSize: root.th.base; font.weight: row.unread ? Font.Bold : Font.Normal
                            color: root.th.onFill(row, root.th.text)
                        }
                        TrustGlyph {
                            visible: row.pstn
                            x: rowName.width + 4; anchors.verticalCenter: rowName.verticalCenter
                            color: root.th.onFill(row, root.th.textSecondary)
                        }
                    }
                    Row {
                        width: parent.width
                        spacing: 4
                        FluentIcon {
                            anchors.verticalCenter: parent.verticalCenter; size: 16
                            name: root.icon(row.modelData)
                            color: root.th.onFill(row, row.missed ? root.th.redForeground1 : root.th.textSecondary)
                        }
                        Text {
                            width: parent.width - 20; elide: Text.ElideRight
                            textFormat: Text.PlainText
                            text: root.description(row.modelData)
                            font.family: root.th.font; font.pixelSize: root.th.small; font.weight: row.unread ? Font.Bold : Font.Normal
                            color: root.th.onFill(row, row.missed ? root.th.redForeground1 : root.th.textSecondary)
                        }
                    }
                }
                // A voicemail left on the call (Teams' extra info cell, 287061
                // `ql`: the Voicemail glyph before the date, red on a missed
                // call; TASK-0606).
                FluentIcon {
                    visible: !row.hot && !!row.modelData.voicemail
                    anchors.right: timeCol.left; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
                    name: "voicemail-20"; size: 20
                    color: root.th.onFill(row, row.missed ? root.th.redForeground1 : root.th.textSecondary)
                    Accessible.role: Accessible.StaticText
                    Accessible.name: qsTr("Voicemail", "calling:k936zg0bf")
                }
                // The time or date, the duration under it.
                Column {
                    id: timeCol
                    visible: !row.hot
                    anchors.right: parent.right; anchors.rightMargin: 30; anchors.verticalCenter: parent.verticalCenter
                    Text {
                        anchors.right: parent.right
                        textFormat: Text.PlainText
                        text: root.when(row.modelData.start_time)
                        font.family: root.th.font; font.pixelSize: root.th.small; font.weight: row.unread ? Font.Bold : Font.Normal
                        color: root.th.onFill(row, root.th.textStrong)
                    }
                    Text {
                        anchors.right: parent.right
                        visible: text.length > 0
                        textFormat: Text.PlainText
                        text: root.duration(row.modelData)
                        font.family: root.th.font; font.pixelSize: root.th.small
                        color: root.th.onFill(row, root.th.textStrong)
                    }
                }
                // (not when the press was on ··· or Call)
                TapHandler { onTapped: if (!mah.hovered && !cbh2.hovered) root.openDetails(row.modelData) }
                // On hover: ··· (and Call on a 1:1 row).
                Row {
                    visible: row.hot
                    anchors.right: parent.right; anchors.rightMargin: 15; anchors.verticalCenter: parent.verticalCenter
                    spacing: 12
                    Rectangle {
                        id: hcFill8
                        width: 32; height: 32; radius: root.th.radius
                        anchors.verticalCenter: parent.verticalCenter
                        color: mah.hovered || rowMenu.opened ? root.th.selected : "transparent"
                        FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 20; color: root.th.onFill(hcFill8, mah.hovered || rowMenu.opened ? root.th.brand : root.th.textStrong) }
                        HoverHandler { id: mah; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: rowMenu.open() }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("More actions", "calling:k8bpyqfoc")
                        MenuPopup {
                            id: rowMenu
                            width: 190
                            x: parent.width - width; y: parent.height + 2
                            readonly property var entries: root.menuItems(row.modelData)
                            items: entries.map(e => ({ label: e.label }))
                            onPicked: i => root.act(entries[i].key, row.modelData)
                        }
                    }
                    Rectangle {
                        id: hcFill9
                        visible: root.canCallBack(row.modelData)
                        width: 64; height: 24; radius: root.th.radius
                        anchors.verticalCenter: parent.verticalCenter
                        color: cbh2.hovered ? root.th.rowHover : root.th.input
                        border.color: root.th.stroke
                        Row {
                            anchors.centerIn: parent
                            spacing: 4
                            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "call-20"; size: 16; color: root.th.onFill(hcFill9, root.th.text) }
                            Text { text: qsTr("Call", "calling:ka2l734dq"); font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.onFill(hcFill9, root.th.text) }
                        }
                        HoverHandler { id: cbh2; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.callBack(row.modelData) }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Call %1").arg(row.modelData.peer_name)
                    }
                }
                HoverHandler { id: rh }
                Accessible.role: Accessible.ListItem
                // (Teams' row label: a phone number's name with its trust
                // level, "+1 805-555-0100 External unfamiliar, Outgoing, …")
                Accessible.name: [row.pstn ? row.label.display + " " + qsTr("External unfamiliar", "people:kgtydtx") : row.label.display, root.description(row.modelData), root.when(row.modelData.start_time), root.duration(row.modelData)].filter(s => s).join(", ")
            }
            Text {
                visible: root.shown.length === 0
                x: 26; y: 12
                text: root.calls.length === 0 ? qsTr("Your calls will show up here.") : qsTr("No calls match this filter.")
                font.family: root.th.font; font.pixelSize: root.th.base
                color: root.th.textSecondary
            }
        }
    }

    // The right pane: a call's Details while one is open, else Intelligent
    // call delegation's pane while the banner has it open, else Speed dial.
    Item {
        id: sidePane
        visible: root.speedDialShown || !!root.selected || root.paShown
        anchors { top: header.bottom; bottom: parent.bottom; right: parent.right }
        width: 360
    }

    // Details (Teams' history item summary): the call's people and their
    // buttons (Chat, Organization on a 1:1 call, Video call, Audio call),
    // Send a quick message, then the call's timeline card.
    Item {
        id: details
        visible: !!root.selected
        anchors.fill: sidePane
        readonly property var c: root.selected
        readonly property var label: c ? root.names(c, history.width) : ({ display: "", title: "" })
        readonly property bool oneToOne: !!c && !c.is_group
        // The buttons as Teams enables them (800087): no chat without
        // someone to chat with; no calls to yourself.
        readonly property bool self_: !!c && root.isSelf(c)
        // A phone number (Teams' isPstn): no chat (Teams' canChat: no SMS
        // chats), organization or video; Audio call with PSTN calling.
        readonly property bool pstn: root.isPstn(c)
        readonly property bool canChat: !!c && !pstn && (c.is_group ? (c.participants || []).length > 0 : !!c.peer_mri)
        // (a group call outside a chat has no conversation to call or write
        // into from here: its Chat starts a new chat with its people; a
        // meeting's chat is joined from the meeting, not rung)
        readonly property bool canCall: !!c && !self_ && (c.is_group ? (c.participants || []).length > 0 && !!c.thread_id && !String(c.thread_id).startsWith("19:meeting_") : !!c.peer_mri && (!pstn || root.pstnCalling))
        // Teams' quick message: hidden on a 1:1 call to yourself and in a
        // chat you're no longer in.
        // (on a group call the log may name you as its person; the message
        // goes to its chat, so that doesn't matter there)
        readonly property bool canMessage: canChat && (c.is_group ? !!c.thread_id && !!c.member : !self_)
        // A draft is for this call's person or chat only (the list being
        // reloaded or another row removed doesn't change the call).
        property string draftFor: ""
        // The call's Copilot area and recording (TASK-0630), as Teams'
        // Details show them under the voicemail (Teams 26304's 187223 `fn`;
        // seen on 26300 on testpc1, 2026-12-12): Teams' Copilot or Recap
        // button by its rule (every call), then the recording's chat card.
        // Read for the call from its chat (a 1:1 call's: the chat with its
        // person); the backend gives the rule's outcome with it.
        readonly property string recapFor: c ? String(c.call_id || "") : ""
        // This view's answer for its call: each Calls view keeps its own
        // (the backend's last answer may be another window's call).
        property var recapResult: null
        readonly property string recapRaw: root.callsBe.callRecapJson || ""
        onRecapRawChanged: {
            const j = recapRaw ? JSON.parse(recapRaw) : null
            if (j && recapFor && j.key === recapFor) recapResult = j
        }
        onRecapForChanged: {
            copilotOpen = false
            const j = recapRaw ? JSON.parse(recapRaw) : null
            recapResult = j && recapFor && j.key === recapFor ? j : null
            if (recapFor) root.callsBe.loadCallRecap(c.is_group ? String(c.thread_id || "") : "", c.is_group ? "" : String(c.peer_mri || ""), recapFor)
        }
        readonly property var recap: recapResult && recapResult.recap ? recapResult.recap : null
        readonly property var copilotRule: recapResult && recapResult.copilot ? recapResult.copilot : ({})
        // Teams' newer recap (its chat card) or the older section.
        readonly property bool newRecap: !!(recapResult && recapResult.newRecap)
        // Who recorded it (the older tile's subtitle): you, the call's
        // person, or one of its people.
        function recorderName(rec) {
            if (!rec || !rec.initiator_id) return ""
            const oid = String(rec.initiator_id).split(":").pop().toLowerCase()
            if (oid && oid === String(root.myMri || "").split(":").pop().toLowerCase()) return root.be.userName || ""
            if (c && !c.is_group && String(c.peer_mri || "").toLowerCase().endsWith(oid)) return c.peer_name || ""
            const p = (c && c.participants || []).find(x => String(x.mri || "").toLowerCase().endsWith(oid))
            return p ? (p.name || "") : ""
        }
        // Where the recording's items start: under the voicemail, else 23
        // under the divider (Teams' first section after it).
        readonly property real recapTop: vmCard.visible ? vmCard.y + vmCard.height + 10 : detDivider.y + 23
        // The recap window's address for the call (Conversation.recapRef's,
        // for a call's own recording: no meeting thread on a 1:1 call).
        // Its organizer (who the call's Copilot is asked about, Teams'
        // storageId): the meeting's, as its cards name it; else a group
        // call's, its originator in the call log; a 1:1 call names none
        // (the backend then asks as you).
        function recapRef() {
            const r = recap || {}
            const rec = (r.recordings || [])[0] || {}
            const thread = c && c.thread_id ? String(c.thread_id) : ""
            const organizer = r.organizer_id || (c && c.is_group ? String(c.originator_mri || "").split(":").pop() : "")
            // (A transcript-only call's file is its transcript card's: the recap
            // and Copilot's vroom, as Teams' copilotDataInput takes it.)
            // (A transcript-only 1:1 call's cards give no time: the call log's,
            // which chatCopilot needs to find its transcript's file.)
            const start = r.start ? new Date(r.start).getTime() : c && c.start_time ? new Date(c.start_time).getTime() : 0
            const end = r.end ? new Date(r.end).getTime() : r.start ? start : start + (c && c.duration_ms > 0 ? c.duration_ms : 0)
            const ref = { thread_id: thread.indexOf("19:meeting_") === 0 ? thread : "", ical_uid: r.ical_uid || "", organizer_id: organizer,
                     call_id: recapFor, drive_id: rec.drive_id || r.transcript_drive_id || "", item_id: rec.item_id || r.transcript_item_id || "", file_url: rec.odb_url || "",
                     subject: r.subject || label.display, start_ms: start, end_ms: end,
                     recap_type: r.transcript && (r.recordings || []).length ? "RecordingAndTranscript" : r.transcript ? "Transcript" : "Recording" }
            // (the organizer's tenant only when named: the recap window and
            // Copilot default to yours)
            if (r.organizer_tenant_id) ref.tenant_id = r.organizer_tenant_id
            return ref
        }
        // Teams' call Copilot data (328833 `_K`): its call, organizer,
        // thread (the transcript's chat) and vroom (its recording's file, or
        // a transcript-only call's transcript file, which chatCopilot
        // resolves by the call's time as the conversation's Copilot does).
        // Without a transcript Teams' Copilot pane doesn't open.
        readonly property bool copilotData: !!recap && !!recap.transcript && !!(recapResult && recapResult.thread)
        // The call's Copilot (Teams' `rn`: Details' place, Back to them),
        // launched as Teams' Calls-app Copilot (kind "call": entry point
        // CallsApp, so its prompts are the call's).
        property bool copilotOpen: false
        readonly property var copilotRequest: copilotOpen && recapResult
            ? { kind: "call", chat: String(recapResult.thread || ""), recap: recapRef(), transcript: !!(recap && recap.transcript), live: false } : null
        function openCopilot(item) {
            // Recap (recap mode, no Copilot licence): Teams' pane shows the
            // call's intelligent recap; OST's is the recap window.
            if (item.key === "recap") {
                if (recap) root.openCallRecap(recapRef(), "")
                else console.info("CALLS copilot area: no recap for the call")
                return
            }
            // Copilot (the pane) and Microsoft 365 Copilot (Teams' bizChat
            // for the call) both open the call's Copilot in Details here.
            if (item.opens === "details" && !copilotData) { console.info("CALLS copilot area: no call Copilot data"); return }
            if (!recapResult || !recapResult.thread) return
            copilotOpen = true
            console.info("CALLS copilot area open", item.key, item.opens)
        }
        onCChanged: {
            const id = c ? c.message_id : ""
            if (id !== draftFor) quick.text = ""
            draftFor = id
        }
        // Details scroll when their content is taller than the window
        // (the recording card and Copilot area add up to 386).
        Flickable {
            id: detFlick
            anchors.fill: parent
            contentWidth: width; contentHeight: detBody.height
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: detFlick.contentHeight > detFlick.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }
            Item {
                id: detBody
                width: detFlick.width
                height: Math.max(detFlick.height, timeline.y + timeline.height + 20)
                Text { x: 20; y: 15; text: qsTr("Details", "calling:k62e0gpus"); font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold; color: root.th.text }
                Rectangle {
                    id: detClose
                    x: parent.width - 48; y: 10; width: 32; height: 32; radius: root.th.radius
                    color: dch.hovered ? root.th.rowHover : "transparent"
                    FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(detClose, root.th.textStrong) }
                    HoverHandler { id: dch; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.selectedId = "" }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Details, close", "calling:k16hlkex8")
                }
                // Teams' history item summary (26304, measured 2026-11-29): the
                // picture 70 at 20, 61; the name 14/700 23 after it, a phone
                // number's External badge 4 under and 4 in; the buttons 32 x 32
                // from 20, 141.
                CallFaces {
                    id: detFaces
                    x: 20; y: 61
                    size: 70
                    faces: details.c ? root.faces(details.c) : []
                    presence: details.oneToOne && !details.self_ ? root.presenceFor(details.c.peer_mri) : ""
                }
                Column {
                    x: 113; anchors.verticalCenter: detFaces.verticalCenter
                    width: parent.width - x - 20
                    spacing: 4
                    Text {
                        // (Teams wraps "OST Test 3, OST Test 2" after the comma, keeping
                        // each name whole)
                        width: Math.min(implicitWidth, parent.width)
                        wrapMode: Text.Wrap; maximumLineCount: 3; elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: details.c && details.c.is_group && !details.c.title && (details.c.participants || []).length > 1
                            ? details.c.participants.map(p => (p.name || qsTr("Unknown user", "calling:kbs1wcsq5")).replace(/ /g, "\u00a0")).join(", ") : details.label.display
                        font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Bold; color: root.th.text
                    }
                    Item {
                        visible: details.pstn
                        width: detBadge.width + 4; height: detBadge.height
                        ExternalBadge { id: detBadge; x: 4 }
                    }
                }
                Row {
                    id: detButtons
                    x: 20; y: 141; spacing: 0
                    Repeater {
                        model: [
                            { key: "chat", icon: "chat-20", label: qsTr("Show conversation", "calling:k1ktufzdp"), on: details.canChat, show: true },
                            { key: "org", icon: "org-20", label: qsTr("View organization", "calling:kbk5n6bov"), on: details.oneToOne && !details.self_ && !details.pstn && !!(details.c && details.c.peer_mri), show: details.oneToOne },
                            { key: "video", icon: "video-20", label: qsTr("Video call", "messaging:k64tfj4by"), on: details.canCall && !details.pstn, show: true },
                            { key: "call", icon: "call-20", label: qsTr("Audio call", "messaging:k3d71c6wb"), on: details.canCall, show: true }
                        ].filter(b => b.show)
                        Rectangle {
                            id: detBtn
                            required property var modelData
                            width: 32; height: 32; radius: root.th.radius
                            color: dbh.hovered && modelData.on ? root.th.rowHover : "transparent"
                            FluentIcon { anchors.centerIn: parent; name: detBtn.modelData.icon; size: 20; color: root.th.onFill(detBtn, detBtn.modelData.on ? root.th.textStrong : root.th.disabled) }
                            HoverHandler { id: dbh; cursorShape: detBtn.modelData.on ? Qt.PointingHandCursor : Qt.ArrowCursor }
                            TapHandler {
                                enabled: detBtn.modelData.on
                                onTapped: {
                                    const t = root.chatTarget(details.c)
                                    if (detBtn.modelData.key === "chat") root.openChat(t.mri, t.name, t.thread, t.people)
                                    else if (detBtn.modelData.key === "org") root.showOrg(details.c.peer_mri)
                                    else if (details.pstn) root.callBack(details.c)
                                    else root.startCall(t.mri, t.name, t.thread, detBtn.modelData.key === "video")
                                }
                            }
                            ToolTip.visible: dbh.hovered; ToolTip.delay: 500; ToolTip.text: modelData.label
                            Accessible.role: Accessible.Button
                            Accessible.name: modelData.label
                            Accessible.ignored: false
                        }
                    }
                }
                Item {
                    id: quickRow
                    visible: details.canMessage
                    x: 20; y: 183; width: parent.width - 35; height: 32
                    Rectangle {
                        id: quickBox
                        width: parent.width - 40; height: 32; radius: root.th.radius
                        color: root.th.pick("#F5F5F5", "#292929", "#000000")
                        border.color: root.th.hc("transparent", "#FFFFFF")
                        Rectangle { anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: quick.activeFocus ? 2 : 0; color: root.th.brand }
                        TextInput {
                            id: quick
                            x: 12; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter
                            clip: true
                            font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text
                            Keys.onReturnPressed: quickSend.go()
                            Text { visible: !quick.text; text: qsTr("Send a quick message", "calling:kburm40mp"); font: quick.font; color: root.th.textSecondary }
                            Accessible.role: Accessible.EditableText
                            Accessible.name: qsTr("Send a quick message", "calling:kburm40mp")
                        }
                    }
                    Rectangle {
                        id: quickSend
                        anchors.right: parent.right; width: 32; height: 32; radius: root.th.radius
                        color: qsh.hovered && quick.text.trim() && !sending ? root.th.rowHover : "transparent"
                        // What's being sent, given back to the box if it fails (one
                        // at a time: the next waits for this one's answer).
                        property var sending: null
                        function go() {
                            const t = quick.text.trim()
                            if (!t || !details.c || sending) return
                            // Refused before it goes (too large): it stays in
                            // the box, with why (0.6.2).
                            const why = root.chatsBe.sendRefusal("message", t, "[]", "", "", "")
                            if (why) { root.toastError(why); return }
                            const target = root.chatTarget(details.c)
                            sending = { id: root.selectedId, text: quick.text, target: target.thread || target.mri, sent: t }
                            quick.text = ""
                            root.quickMessage(target.mri, target.name, target.thread, t)
                        }
                        // (This send's own answer only: a profile card's
                        // quick message answers for itself, TASK-0951.)
                        Connections {
                            target: chatBackend
                            function onQuickMessageDone(target, text, ok) {
                                const s = quickSend.sending
                                if (!s || target !== s.target || text !== s.sent) return
                                quickSend.sending = null
                                if (ok) return
                                if (root.selectedId === s.id && !quick.text) quick.text = s.text
                                root.toastError(qsTr("Message didn't send. Check your connection or try again later.", "messaging:k15klm2m"))
                            }
                        }
                        FluentIcon { anchors.centerIn: parent; name: "send-20"; size: 20; color: root.th.onFill(quickSend, quick.text.trim() && !quickSend.sending ? root.th.brand : root.th.textSecondary) }
                        HoverHandler { id: qsh; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: quickSend.go() }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Send")
                    }
                }
                Rectangle {
                    id: detDivider
                    // (the line of Teams' 25-tall divider: 22 under the quick
                    // message box, 21 under the buttons without one)
                    x: 20; y: details.canMessage ? 237 : 194; width: parent.width - 35; height: 1; color: root.th.dividerSoft
                }
                // Teams' Copilot area (187223 `fn`): "Copilot" for a Copilot user
                // (call-summary-copilot-button: subtle, 42 high, 1 px #F0F0F0,
                // radius 4; its outline Copilot glyph, 20 px #424242, 12 in, then
                // the label, 14/600 #242424: testpc1 26304, 2026-12-13), with
                // "Microsoft 365 Copilot" under it when Calling's
                // enableBizChatM365CopilotForCallDetails is on; "Recap" in recap
                // mode without Copilot (call-summary-copilot-recap-button).
                Column {
                    id: copilotArea
                    visible: !!details.copilotRule.button
                    x: 20; y: details.recapTop; width: parent.width - 35; spacing: 8
                    Repeater {
                        model: details.copilotRule.button === "recap"
                            ? [{ key: "recap", label: qsTr("Recap"), icon: "sparkle-20", opens: "details" }]
                            : details.copilotRule.button === "copilot"
                            ? [{ key: "copilot", label: qsTr("Copilot"), icon: "ai-copilot", opens: details.copilotRule.opens }]
                                .concat(details.copilotRule.m365 ? [{ key: "m365", label: qsTr("Microsoft 365 Copilot"), icon: "ai-copilot", opens: "bizChat" }] : [])
                            : []
                        Rectangle {
                            id: areaBtn
                            required property var modelData
                            width: copilotArea.width; height: 42; radius: 4
                            color: areaHover.hovered ? root.th.rowHover : "transparent"
                            border.color: root.th.pick("#F0F0F0", "#3D3D3D", "#FFFFFF"); border.width: 1
                            Row {
                                x: 12; anchors.verticalCenter: parent.verticalCenter; spacing: 6
                                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: areaBtn.modelData.icon; size: 20; color: root.th.onFill(areaBtn, root.th.icon) }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    textFormat: Text.PlainText
                                    text: areaBtn.modelData.label
                                    font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(areaBtn, root.th.text)
                                }
                            }
                            HoverHandler { id: areaHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: details.openCopilot(areaBtn.modelData) }
                            Accessible.role: Accessible.Button
                            Accessible.name: areaBtn.modelData.label
                        }
                    }
                }
                // The recording's chat card (Teams' control-message-renderer: 10
                // under the Copilot button, the card 14 into it; 306 wide).
                RecapCard {
                    id: recapCard
                    // (Teams' newer recap: with Copilot or Teams Premium)
                    visible: !!details.recap && details.newRecap
                    x: 20; y: (copilotArea.visible ? copilotArea.y + copilotArea.height + 10 : details.recapTop) + 14
                    width: 306; narrow: true
                    shareable: root.canShareRecap
                    recap: details.recap || ({})
                    fallbackTitle: details.label.display
                    onOpenRecap: tab => root.openCallRecap(details.recapRef(), tab === "transcript" ? "transcript" : "")
                    onShare: anchor => root.shareCallRecap(details.recapRef(), anchor)
                }
                // A recorded call without Teams' newer recap (187223 `vt` with
                // isNewCallsRecapAvailable off: neither Copilot nor Teams
                // Premium; Teams 26334 on testpc2 as ost-test2, 2026-12-13):
                // - a box (1 px #F0F0F0, radius 4) titled "Recording and
                //   transcript" (14/700, 11 in, 10 down);
                // - the recording's tile (252 x 72, radius 4 4 0 0): its
                //   preview (128 x 72 on #242424) with the duration (14 px
                //   white on #242424, 6 from its corner), then "Recording"
                //   (14/600) over who recorded it (12);
                // - the expiration notice joined under it;
                // - the transcript's tile (250 x 53, 1 px #F0F0F0, radius 4).
                Rectangle {
                    id: recapPane
                    readonly property var rec: details.recap && (details.recap.recordings || []).length ? details.recap.recordings[0] : null
                    readonly property bool expires: !!rec && rec.expires_days !== null && rec.expires_days !== undefined
                    visible: !!details.recap && !details.newRecap
                    x: 20; y: copilotArea.visible ? copilotArea.y + copilotArea.height + 10 : details.recapTop
                    width: parent.width - 35; height: paneCol.y + paneCol.height + 11
                    radius: 4; color: "transparent"
                    border.color: root.th.pick("#F0F0F0", "#3D3D3D", "#FFFFFF"); border.width: 1
                    Column {
                        id: paneCol
                        x: 11; y: 10; width: parent.width - 22; spacing: 12
                        Text {
                            textFormat: Text.PlainText
                            text: qsTr("Recording and transcript")
                            font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Bold; color: root.th.text
                        }
                        Column {
                            visible: !!recapPane.rec
                            width: 252
                            Rectangle {
                                id: recTile
                                width: 252; height: 72
                                topLeftRadius: 4; topRightRadius: 4
                                color: recTileHover.hovered ? root.th.rowHover : root.th.surface
                                Rectangle {
                                    width: 128; height: 72; topLeftRadius: 4
                                    color: "#242424"; clip: true
                                    Image {
                                        anchors.fill: parent
                                        visible: !!recapPane.rec && !!recapPane.rec.thumb_local
                                        source: recapPane.rec && recapPane.rec.thumb_local ? recapPane.rec.thumb_local : ""
                                        fillMode: Image.PreserveAspectCrop; asynchronous: true
                                    }
                                    Rectangle {
                                        anchors { right: parent.right; rightMargin: 6; bottom: parent.bottom; bottomMargin: 6 }
                                        width: recDur.implicitWidth + 12; height: 20; radius: 2; color: "#242424"
                                        Text {
                                            id: recDur
                                            anchors.centerIn: parent
                                            textFormat: Text.PlainText
                                            text: recapPane.rec ? root.be.durationText("call", recapPane.rec.duration_seconds) : ""
                                            font.family: root.th.font; font.pixelSize: 14; color: "#FFFFFF"
                                        }
                                        Accessible.role: Accessible.StaticText
                                        Accessible.name: qsTr("Duration is %n seconds", "", recapPane.rec ? recapPane.rec.duration_seconds : 0)
                                    }
                                }
                                Column {
                                    x: 140; anchors.verticalCenter: parent.verticalCenter; width: parent.width - x - 8
                                    Text {
                                        textFormat: Text.PlainText
                                        text: qsTr("Recording")
                                        font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text
                                    }
                                    Text {
                                        width: parent.width; elide: Text.ElideRight
                                        textFormat: Text.PlainText
                                        text: details.recorderName(recapPane.rec)
                                        font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary
                                    }
                                }
                                HoverHandler { id: recTileHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: root.openCallRecap(details.recapRef(), "") }
                                Accessible.role: Accessible.Button
                                Accessible.name: qsTr("Recording")
                            }
                            // Teams' expiration notice (a red-bordered box joined to
                            // the tile; its links #4F52B2): here opens the
                            // recording, Learn more Microsoft's page on it.
                            Rectangle {
                                visible: recapPane.expires
                                width: 252; height: expiryText.implicitHeight + 16
                                bottomLeftRadius: 4; bottomRightRadius: 4
                                color: root.th.surface
                                border.color: root.th.pick("#F1BBBC", "#6E0811", "#FFFFFF"); border.width: 1
                                Text {
                                    id: expiryText
                                    x: 8; y: 8; width: parent.width - 16
                                    wrapMode: Text.Wrap
                                    textFormat: Text.StyledText
                                    text: qsTr("This recording has an expiration date. Click <a href=\"here\">here</a> to view or change it. <a href=\"learn\">Learn more</a>")
                                    linkColor: root.th.pick("#4F52B2", "#7F85F5", "#FFFF00")
                                    font.family: root.th.font; font.pixelSize: 12; color: root.th.text
                                    onLinkActivated: link => {
                                        if (link === "here") root.openCallRecap(details.recapRef(), "")
                                        else root.be.openExternal("https://learn.microsoft.com/microsoftteams/tmr-meeting-recording-change")
                                    }
                                }
                            }
                        }
                        Rectangle {
                            id: trTile
                            visible: !!details.recap && !!details.recap.transcript
                            width: 250; height: 53; radius: 4
                            color: trHover.hovered ? root.th.rowHover : root.th.surface
                            border.color: root.th.pick("#F0F0F0", "#3D3D3D", "#FFFFFF"); border.width: 1
                            FluentIcon { x: 16; anchors.verticalCenter: parent.verticalCenter; name: "document-text-20"; size: 20; color: root.th.onFill(trTile, root.th.icon) }
                            Text {
                                x: 56; anchors.verticalCenter: parent.verticalCenter
                                textFormat: Text.PlainText
                                text: qsTr("Transcript")
                                font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(trTile, root.th.text)
                            }
                            HoverHandler { id: trHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: root.openCallRecap(details.recapRef(), "transcript") }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Transcript")
                        }
                    }
                }
                // The timeline card: the day, the call (direction, time, who made
                // or answered it), when it ended, and its total time.
                Rectangle {
                    id: timeline
                    // (under the call's voicemail when it has one, 10 apart)
                    x: 20; y: recapCard.visible ? recapCard.y + recapCard.height + 10 : recapPane.visible ? recapPane.y + recapPane.height + 10
                        : copilotArea.visible ? copilotArea.y + copilotArea.height + 10 : details.recapTop
                    width: parent.width - 35
                    height: tlCol.implicitHeight + 16
                    radius: 4
                    color: root.th.surface
                    border.color: root.th.dividerSoft
                    readonly property var c: details.c
                    readonly property bool missed: !!c && root.isMissed(c)
                    readonly property bool ended: !!c && !missed && (c.duration_ms || 0) >= 1000
                    readonly property string who: !c || missed ? "" : c.direction === "outgoing" ? qsTr("Made by you", "calling:k4mnmp1a7") : qsTr("Answered by you", "calling:k9ru9m10s")
                    Column {
                        id: tlCol
                        x: 12; y: 8; width: parent.width - 24
                        Item {
                            width: parent.width; height: 38
                            Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: timeline.c ? root.th.longDate(new Date(timeline.c.start_time)) : ""; font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.Bold; color: root.th.text }
                        }
                        Item {
                            width: parent.width; height: 32
                            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: timeline.c ? root.icon(timeline.c) : ""; size: 16; color: timeline.missed ? root.th.redForeground1 : root.th.textStrong }
                            Text {
                                x: 22; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 110; elide: Text.ElideRight
                                textFormat: Text.PlainText
                                text: timeline.c ? root.description(timeline.c) : ""
                                font.family: root.th.font; font.pixelSize: root.th.base; color: timeline.missed ? root.th.redForeground1 : root.th.text
                            }
                            Text { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: timeline.c ? root.th.time(new Date(timeline.c.start_time)) : ""; font.family: root.th.font; font.pixelSize: root.th.base; color: timeline.missed ? root.th.redForeground1 : root.th.text }
                        }
                        Item {
                            visible: !!timeline.who
                            width: parent.width; height: 28
                            Text { x: 22; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: timeline.who; font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.textSecondary }
                        }
                        Item {
                            visible: timeline.ended
                            width: parent.width; height: 32
                            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "call-end"; size: 16; color: root.th.textStrong }
                            Text { x: 22; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Call ended", "calling:kdi32uxe1"); font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text }
                            Text { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: timeline.c && timeline.c.end_time ? root.th.time(new Date(timeline.c.end_time)) : ""; font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text }
                        }
                        Rectangle { visible: timeline.ended; width: parent.width; height: 1; color: root.th.dividerSoft }
                        Item {
                            visible: timeline.ended
                            width: parent.width; height: 40
                            Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Total call time", "calling:k8fmyxpa1"); font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text }
                            Text { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: timeline.c ? root.duration(timeline.c) : ""; font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text }
                        }
                    }
                }
                // The call's voicemail, above its timeline (TASK-0630; Teams' history
                // item summary, 287061 VoicemailAudioRenderer, measured in Teams on
                // the web 26304, 2026-12-09): a 325-wide card (1 px #F0F0F0, radius
                // 4, padding 10), "Voicemail" (12/700), 16 under it the transcript
                // (14/20 italic; Teams' unavailable sentence without one), 16 under
                // that the player row: play / pause (32, the glyph 20 brand), the
                // position slider (arrow keys step), the time played (12) and the
                // playback speed (96 wide, "1x" 12/600 and a chevron; 2x, 1.5x, 1x,
                // 0.5x).
                Rectangle {
                    id: vmCard
                    readonly property var vm: details.c && details.c.voicemail ? details.c.voicemail : null
                    readonly property var vmData: {
                        const j = callBackend.voicemailJson ? JSON.parse(callBackend.voicemailJson) : null
                        return j && vm && j.key === vm.internet_message_id ? j : null
                    }
                    // (asked each time: the one shown is the latest, so a load
                    // still out for another doesn't replace it; it isn't fetched
                    // again when it's the one loaded)
                    onVmChanged: { vmPlayer.stop(); if (vm && vm.internet_message_id) callBackend.loadVoicemail(vm.internet_message_id) }
                    visible: !!vm
                    x: 20; y: detDivider.y + 23; width: parent.width - 35
                    height: vmCol.implicitHeight + 22
                    radius: 4
                    color: "transparent"
                    border.color: root.th.dividerSoft
                    property real rate: 1
                    MediaPlayer {
                        id: vmPlayer
                        source: vmCard.vmData && vmCard.vmData.audio ? "file://" + vmCard.vmData.audio : ""
                        audioOutput: AudioOutput {}
                        playbackRate: vmCard.rate
                    }
                    Column {
                        id: vmCol
                        x: 11; y: 11; width: parent.width - 22
                        Text {
                            height: 17.14; verticalAlignment: Text.AlignVCenter
                            text: qsTr("Voicemail", "calling:k936zg0bf")
                            font.family: root.th.font; font.pixelSize: 12; font.weight: Font.Bold; color: root.th.text
                            Accessible.role: Accessible.Heading; Accessible.name: text
                        }
                        Item { width: 1; height: 16 }
                        // A long transcript scrolls in its own space (Play and the
                        // timeline below it stay in view).
                        Flickable {
                            id: vmTranscriptFlick
                            width: parent.width
                            height: Math.min(vmTranscript.implicitHeight, 160)
                            contentHeight: vmTranscript.implicitHeight
                            clip: true
                            boundsBehavior: Flickable.StopAtBounds
                            interactive: contentHeight > height
                            ScrollBar.vertical: ScrollBar { policy: vmTranscriptFlick.interactive ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }
                            Text {
                                id: vmTranscript
                                width: vmTranscriptFlick.width - (vmTranscriptFlick.interactive ? 10 : 0)
                                wrapMode: Text.Wrap
                                textFormat: Text.PlainText
                                text: vmCard.vmData && vmCard.vmData.transcript ? vmCard.vmData.transcript
                                      : qsTr("Voicemail transcript is unavailable because the audio quality was not clear enough to transcribe.")
                                font.family: root.th.font; font.pixelSize: 14; font.italic: !(vmCard.vmData && vmCard.vmData.transcript)
                                lineHeight: 20; lineHeightMode: Text.FixedHeight
                                color: root.th.text
                            }
                        }
                        Item { width: 1; height: 16 }
                        Row {
                            width: parent.width; height: 32
                            Rectangle {
                                id: vmPlay
                                width: 32; height: 32; radius: 4
                                color: vpH.hovered ? root.th.rowHover : "transparent"
                                readonly property bool playing: vmPlayer.playbackState === MediaPlayer.PlayingState
                                FluentIcon { anchors.centerIn: parent; name: vmPlay.playing ? "pause" : "play-20"; size: 20; color: root.th.onFill(vmPlay, root.th.brandForeground1) }
                                HoverHandler { id: vpH; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: vmPlay.playing ? vmPlayer.pause() : vmPlayer.play() }
                                Accessible.role: Accessible.Button
                                Accessible.name: vmPlay.playing ? qsTr("Pause", "calling:kbu0gbyiv") : qsTr("Play Voicemail", "calling:k1iy8aaqr")
                                Accessible.onPressAction: vmPlay.playing ? vmPlayer.pause() : vmPlayer.play()
                                enabled: !!vmCard.vmData && !!vmCard.vmData.audio
                            }
                            Slider {
                                id: vmSlider
                                anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - vmPlay.width - vmTime.width - vmRate.width
                                height: 20
                                from: 0; to: Math.max(1, vmPlayer.duration)
                                stepSize: 5000
                                onMoved: vmPlayer.position = value
                                // (a Binding, not value's own: a seek sets value,
                                // which would end a plain binding and freeze the
                                // thumb while playback goes on)
                                Binding on value { value: vmPlayer.position; when: !vmSlider.pressed }
                                Accessible.name: qsTr("Voicemail playback position slider")
                                background: Rectangle {
                                    x: vmSlider.leftPadding; y: (vmSlider.height - height) / 2
                                    width: vmSlider.availableWidth; height: 4; radius: 2
                                    color: root.th.pick("#C7C7C7", "#5C5C5C", "#FFFFFF")
                                    Rectangle { width: vmSlider.visualPosition * parent.width; height: parent.height; radius: 2; color: root.th.brandFill }
                                }
                                handle: Rectangle {
                                    x: vmSlider.leftPadding + vmSlider.visualPosition * (vmSlider.availableWidth - width)
                                    y: (vmSlider.height - height) / 2
                                    width: 20; height: 20; radius: 10
                                    color: root.th.brandFill
                                    border.width: 4; border.color: root.th.surface
                                }
                            }
                            Text {
                                id: vmTime
                                width: 24; height: 32; verticalAlignment: Text.AlignVCenter
                                textFormat: Text.PlainText
                                text: {
                                    const s = Math.ceil(vmPlayer.position / 1000)
                                    return Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0")
                                }
                                font.family: root.th.font; font.pixelSize: 12; color: root.th.text
                            }
                            Rectangle {
                                id: vmRate
                                width: 96; height: 32; radius: 4
                                color: vrH.hovered ? root.th.rowHover : "transparent"
                                Row {
                                    anchors.centerIn: parent; spacing: 4
                                    Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: vmCard.rate + "x"; font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.th.textStrong }
                                    FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 12; color: root.th.textStrong }
                                }
                                HoverHandler { id: vrH; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: rateMenu.open() }
                                Accessible.role: Accessible.Button
                                Accessible.name: qsTr("Playback speed %1x").arg(vmCard.rate)
                                Menu {
                                    id: rateMenu
                                    y: parent.height
                                    Repeater {
                                        model: [2, 1.5, 1, 0.5]
                                        MenuItem {
                                            required property var modelData
                                            text: modelData + "x"
                                            checkable: true
                                            checked: vmCard.rate === modelData
                                            onTriggered: vmCard.rate = modelData
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        // The call's Copilot (Teams' `rn`: an info-pane header with Back,
        // then its meeting collab panel for the call; OST's Copilot pane,
        // Microsoft 365 Copilot told the call, its chat and its recording).
        Rectangle {
            id: copilotPanel
            visible: details.copilotOpen
            anchors.fill: parent
            color: root.th.surface
            Rectangle {
                id: cpBack
                x: 12; y: 10; width: 32; height: 32; radius: root.th.radius
                color: cpBackHover.hovered ? root.th.rowHover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "arrow-left-20"; size: 20; color: root.th.onFill(cpBack, root.th.textStrong) }
                HoverHandler { id: cpBackHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: details.copilotOpen = false }
                ToolTip.visible: cpBackHover.hovered; ToolTip.delay: 500; ToolTip.text: qsTr("Back")
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Back")
            }
            Row {
                x: cpBack.x + cpBack.width + 8; anchors.verticalCenter: cpBack.verticalCenter; spacing: 6
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "copilot-color-48"; size: 20; color: root.th.text }
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Copilot"); font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold; color: root.th.text }
            }
            CopilotPane {
                anchors { top: cpBack.bottom; topMargin: 10; left: parent.left; right: parent.right; bottom: parent.bottom }
                headerShown: false
                open: details.copilotOpen
                request: details.copilotRequest
                onOpenLink: url => root.copilotLink(url)
            }
        }
    }
    // Speed dial
    Item {
        id: speedPane
        visible: root.speedDialShown && !root.selected && !root.paShown
        anchors.fill: sidePane
        Text { x: 20.7; y: 14.6; text: qsTr("Speed dial"); font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold; color: root.th.text }
        Rectangle {
            id: hcFill10
            x: 308; y: 10.7; width: 32; height: 31; radius: root.th.radius
            color: sah.hovered ? root.th.rowHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "people-add-20"; size: 20; color: root.th.onFill(hcFill10, root.th.textStrong) }
            HoverHandler { id: sah; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { root.addingSpeedDial = true; addField.forceActiveFocus() } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("add contact to speed dial")
        }
        // Adding: search and pick someone.
        Rectangle {
            id: addBox
            visible: root.addingSpeedDial
            x: 20; y: 52; width: parent.width - 40; height: 32; radius: root.th.radius
            color: root.th.input
            border.color: addField.activeFocus ? root.th.brand : root.th.stroke
            TextInput {
                id: addField
                x: 10; width: parent.width - 20
                anchors.verticalCenter: parent.verticalCenter
                font.family: root.th.font; font.pixelSize: root.th.base
                color: root.th.text
                clip: true
                onTextEdited: if (text.trim().length > 1) addDelay.restart()
                Keys.onEscapePressed: { text = ""; root.addingSpeedDial = false }
                Text { visible: !addField.text; text: qsTr("Add someone"); color: root.th.textTertiary; font: addField.font }
            }
            Timer { id: addDelay; interval: 300; onTriggered: root.searchPeople(addField.text.trim()) }
        }
        Column {
            id: addResults
            visible: root.addingSpeedDial && addField.text.trim().length > 1
            x: 20; y: 88; width: parent.width - 40
            Repeater {
                model: root.people.slice(0, 5)
                Rectangle {
                    id: hcFill11
                    required property var modelData
                    width: addResults.width; height: 40; radius: root.th.radius
                    color: arh.hovered ? root.th.rowHover : "transparent"
                    Avatar { x: 6; anchors.verticalCenter: parent.verticalCenter; size: 28; name: parent.modelData.name; photoId: parent.modelData.id }
                    Text { x: 44; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: parent.modelData.name; font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.onFill(hcFill11, root.th.text) }
                    HoverHandler { id: arh; cursorShape: Qt.PointingHandCursor }
                    TapHandler {
                        onTapped: {
                            const p = parent.modelData
                            if (!root.speedDial.some(s => s.id === p.id)) root.addSpeedDial({ mri: "8:orgid:" + p.id, name: p.name, mail: p.mail || "" })
                            addField.text = ""; root.addingSpeedDial = false
                        }
                    }
                }
            }
        }
        ListView {
            id: speedList
            visible: !root.addingSpeedDial && root.speedDial.length > 0
            x: 8; y: 52; width: parent.width - 16; height: parent.height - y
            clip: true
            model: root.speedDial
            delegate: Rectangle {
                id: sd
                required property var modelData
                width: speedList.width; height: 48; radius: root.th.radius
                color: sdh.hovered ? root.th.rowHover : "transparent"
                Avatar { x: 12; anchors.verticalCenter: parent.verticalCenter; size: 32; name: sd.modelData.name; photoId: sd.modelData.id; phone: String(sd.modelData.id).startsWith("4:") }
                Text { x: 54; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 140; elide: Text.ElideRight; textFormat: Text.PlainText; text: sd.modelData.name; font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.onFill(sd, root.th.text) }
                Row {
                    visible: sdh.hovered
                    anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter
                    spacing: 4
                    Repeater {
                        model: [{ icon: "call-20", l: qsTr("Call", "calling:ka2l734dq") }, { icon: "dismiss-12", l: qsTr("Remove from speed dial") }]
                        Rectangle {
                            id: hcFill12
                            required property var modelData
                            width: 32; height: 32; radius: root.th.radius
                            color: sbh.hovered ? root.th.selected : "transparent"
                            FluentIcon { anchors.centerIn: parent; name: parent.modelData.icon; size: parent.modelData.icon === "dismiss-12" ? 12 : 20; color: root.th.onFill(hcFill12, root.th.textStrong) }
                            HoverHandler { id: sbh; cursorShape: Qt.PointingHandCursor }
                            TapHandler {
                                // (a phone number from the history is dialled)
                                onTapped: parent.modelData.icon !== "call-20" ? root.removeSpeedDial(sd.modelData.contact)
                                    : String(sd.modelData.id).startsWith("4:") ? callBackend.callPhoneNumber(String(sd.modelData.id).slice(2))
                                    : root.callPerson(sd.modelData.id, sd.modelData.name)
                            }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("%1 %2").arg(modelData.l).arg(sd.modelData.name)
                        }
                    }
                }
                HoverHandler { id: sdh }
            }
        }
        // Empty: as Teams says it, with an Add button.
        Column {
            visible: !root.addingSpeedDial && root.speedDial.length === 0
            anchors.centerIn: parent
            // Teams' speed dial empty state (Nova speed dial): its
            // avatar-add-multiple illustration 20rem (200) tall with 3rem
            // under it, the text bold at 75% of the pane with 1rem under.
            Image {
                anchors.horizontalCenter: parent.horizontalCenter
                width: 200; height: 200
                source: visible ? "../assets/illustrations/avatar-add-multiple-" + (root.th.dark || root.th.highContrast ? "d" : "l") + "-standard.svg" : ""
                sourceSize: Qt.size(400, 400)
                fillMode: Image.PreserveAspectFit
                Accessible.role: Accessible.Graphic
                Accessible.name: qsTr("Add to speed dial icon")
            }
            Item { width: 1; height: 30 }
            Text {
                width: 270; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
                text: qsTr("Add people to speed dial for quick access.")
                font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.Bold; color: root.th.text
            }
            Item { width: 1; height: 10 }
            Rectangle {
                id: hcFill13
                anchors.horizontalCenter: parent.horizontalCenter
                width: 96; height: 31; radius: root.th.radius
                color: abh.hovered ? root.th.rowHover : root.th.input
                border.color: root.th.stroke
                Row {
                    anchors.centerIn: parent; spacing: 6
                    FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "people-add-20"; size: 16; color: root.th.onFill(hcFill13, root.th.text) }
                    Text { text: qsTr("Add"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.onFill(hcFill13, root.th.text) }
                }
                HoverHandler { id: abh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { root.addingSpeedDial = true; addField.forceActiveFocus() } }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Add", "calling:kdky0ihug")
            }
        }
    }
    // Report call: Teams' "Report a concern" (report-call-dialog, read on
    // winpc 2026-11-27): 600 wide, radius 8, content 25 in; the title
    // (20/28 semibold) and Close; the call as a card (its picture, name,
    // direction, date and duration on #F5F5F5); "Enter an explanation
    // (optional)" (at most 250 characters, a brand underline, the counter
    // under it); Teams' notice; Cancel and Report. Sending says "Report was
    // sent".
    Popup {
        id: reportDialog
        // (Closed when a meeting's masking tightens: it names the call's people as copied. TASK-0642.)
        property bool keepOnMasking: false
        property var call: null
        // One report at a time: while one is on its way (even with the
        // dialog closed) Report waits, so its answer is that report's.
        property bool sending: false
        property string sentFor: ""
        /// The number the report on its way blocks once it's sent.
        property string blockFor: ""
        property bool failed: false
        // Teams' report dialog offers Block for a phone number not yet
        // blocked (showBlockCheckbox: isPstn, not a group call, not
        // blocked); with it ticked, Report then blocks the number.
        readonly property bool offersBlock: !!call && root.isPstn(call) && !root.isBlocked(call.peer_mri)
        property bool blockCaller: false
        function start(c) { call = c; failed = false; blockCaller = false; why.text = ""; open(); why.forceActiveFocus() }
        modal: true; focus: true
        parent: Overlay.overlay
        anchors.centerIn: Overlay.overlay
        width: 600; padding: 0
        height: repCol.implicitHeight + 50
        closePolicy: Popup.CloseOnEscape
        background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
        Overlay.modal: Rectangle { color: root.th.hc("#66000000", "#80000000") }
        Connections {
            target: callBackend
            function onCallActionDone(op, ok) {
                if (op !== "report" || !reportDialog.sending) return
                const mine = reportDialog.opened && !!reportDialog.call && reportDialog.call.message_id === reportDialog.sentFor
                reportDialog.sending = false
                if (!ok) {
                    reportDialog.blockFor = ""
                    if (mine) reportDialog.failed = true
                    else root.toastError(qsTr("Failed to submit report. Please try again.", "calling:k8r0elqd8"))
                    return
                }
                if (reportDialog.blockFor) root.setBlocked(reportDialog.blockFor, true)
                reportDialog.blockFor = ""
                if (mine) reportDialog.close()
                root.toast(qsTr("Report was sent", "calling:k8i8e9itj"))
            }
        }
        Column {
            id: repCol
            x: 25; y: 25; width: 550; spacing: 0
            Item {
                width: parent.width; height: 44
                Text { height: 28; verticalAlignment: Text.AlignVCenter; text: qsTr("Report a concern", "calling:kdl06hw7q"); font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: root.th.text }
                Rectangle {
                    id: repClose
                    anchors.right: parent.right; y: -2; width: 32; height: 32; radius: 4
                    color: rch.hovered ? root.th.menuHover : "transparent"
                    FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(repClose, root.th.textStrong) }
                    HoverHandler { id: rch; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: reportDialog.close() }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Close", "calling:k36hz6ymy")
                }
            }
            Rectangle {
                id: repCard
                width: parent.width; height: 64; radius: 4
                color: root.th.pick("#F5F5F5", "#292929", "#000000")
                border.color: root.th.hc("transparent", "#FFFFFF")
                readonly property var c: reportDialog.call
                CallFaces {
                    x: 12; anchors.verticalCenter: parent.verticalCenter
                    size: 32
                    faces: repCard.c ? root.faces(repCard.c) : []
                    background: repCard.color
                }
                Column {
                    x: 56; anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - 56 - 110
                    Item {
                        width: parent.width; height: repName.height
                        Text { id: repName; width: Math.min(implicitWidth, parent.width - 20); elide: Text.ElideRight; textFormat: Text.PlainText; text: repCard.c ? root.names(repCard.c, history.width).display : ""; font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.text }
                        TrustGlyph { visible: !!repCard.c && root.isPstn(repCard.c); x: repName.width + 4; anchors.verticalCenter: repName.verticalCenter }
                    }
                    Row {
                        spacing: 4
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 16; name: repCard.c ? root.icon(repCard.c) : ""; color: root.th.textSecondary }
                        Text { textFormat: Text.PlainText; text: repCard.c ? root.description(repCard.c) : ""; font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.textSecondary }
                    }
                }
                Column {
                    anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
                    Text { anchors.right: parent.right; textFormat: Text.PlainText; text: repCard.c ? root.when(repCard.c.start_time) : ""; font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.textSecondary }
                    Text { anchors.right: parent.right; visible: text.length > 0; textFormat: Text.PlainText; text: repCard.c ? root.duration(repCard.c) : ""; font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.textSecondary }
                }
            }
            Item { width: 1; height: 16 }
            Rectangle {
                width: parent.width; height: 100; radius: 4
                color: root.th.surface
                border.color: root.th.hc("transparent", "#FFFFFF")
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: why.activeFocus ? 2 : 1; color: why.activeFocus ? root.th.brand : root.th.textStrong }
                TextEdit {
                    id: why
                    x: 12; y: 10; width: parent.width - 24; height: parent.height - 20
                    wrapMode: TextEdit.Wrap
                    font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text
                    onTextChanged: if (text.length > 250) { const p = cursorPosition; text = text.slice(0, 250); cursorPosition = Math.min(p, 250) }
                    Text { visible: !why.text; text: qsTr("Enter an explanation (optional)", "calling:kixgls6v"); font: why.font; color: root.th.textSecondary }
                    Accessible.role: Accessible.EditableText
                    Accessible.name: qsTr("Enter an explanation (optional)", "calling:kixgls6v")
                }
            }
            Item { width: 1; height: 8 }
            Text { height: 20; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: qsTr("%1/%2 maximum characters", "calling:k75hylk33").arg(why.text.length).arg(250); font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text }
            // Block (Teams' Fluent checkbox, measured 2026-11-29): 24 under
            // the counter, 32 tall, the 16 box (1 px NeutralStroke-
            // Accessible, radius 2) 8 in, the label (14, NeutralForeground3)
            // 12 after it; 28 to the notice.
            Item { width: 1; height: reportDialog.offersBlock ? 24 : 20 }
            Item {
                id: repBlock
                visible: reportDialog.offersBlock
                width: blockLabel.x + blockLabel.implicitWidth + 8; height: 32
                Rectangle {
                    id: blockBox
                    x: 8; anchors.verticalCenter: parent.verticalCenter
                    width: 16; height: 16; radius: 2
                    color: reportDialog.blockCaller ? root.th.brandFill : "transparent"
                    border.width: reportDialog.blockCaller ? 0 : 1
                    border.color: rbh.hovered ? root.th.textStrong : root.th.textSecondary
                    FluentIcon { visible: reportDialog.blockCaller; anchors.centerIn: parent; name: "checkmark-12-filled"; size: 12; color: root.th.onFill(blockBox, "white") }
                }
                Text {
                    id: blockLabel
                    x: 36; anchors.verticalCenter: parent.verticalCenter
                    text: qsTr("Block", "calling:k6a87gn30")
                    font.family: root.th.font; font.pixelSize: root.th.base
                    color: rbh.hovered || reportDialog.blockCaller ? root.th.text : root.th.textSecondary
                }
                HoverHandler { id: rbh; cursorShape: Qt.PointingHandCursor; enabled: !reportDialog.sending }
                TapHandler { enabled: !reportDialog.sending; onTapped: reportDialog.blockCaller = !reportDialog.blockCaller }
                Accessible.role: Accessible.CheckBox
                Accessible.name: qsTr("Block", "calling:k6a87gn30")
                Accessible.checkable: true
                Accessible.checked: reportDialog.blockCaller
            }
            Item { visible: reportDialog.offersBlock; width: 1; height: 28 }
            Text {
                width: parent.width
                wrapMode: Text.Wrap
                text: qsTr("Information about this call will be shared with Microsoft to improve the accuracy of detection, and to enhance protection for you and our services against suspicious calls.", "calling:k96fgoyli")
                font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text
            }
            Row {
                visible: reportDialog.failed
                topPadding: 8; spacing: 6
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "warning-12-filled"; size: 16; color: root.th.redForeground1 }
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Failed to submit report. Please try again.", "calling:k8r0elqd8"); font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.redForeground1 }
            }
            Item { width: 1; height: 16 }
            Row {
                anchors.right: parent.right; spacing: 8
                Rectangle {
                    id: repCancel
                    width: 96; height: 32; radius: 4
                    color: rcah.hovered && !reportDialog.sending ? root.th.menuHover : root.th.surface; border.color: root.th.stroke
                    Text { anchors.centerIn: parent; text: qsTr("Cancel", "calling:k9przwwus"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.onFill(repCancel, reportDialog.sending ? root.th.disabled : root.th.text) }
                    HoverHandler { id: rcah; cursorShape: Qt.PointingHandCursor }
                    TapHandler { enabled: !reportDialog.sending; onTapped: reportDialog.close() }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Cancel", "calling:k9przwwus")
                }
                Rectangle {
                    id: repSend
                    width: 96; height: 32; radius: 4
                    color: reportDialog.sending ? root.th.bgDisabled : rsh.hovered ? root.th.brandHover : root.th.brandFill
                    Text { anchors.centerIn: parent; text: qsTr("Report", "calling:k3325pm06"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.onFill(repSend, reportDialog.sending ? root.th.disabled : "white") }
                    HoverHandler { id: rsh; cursorShape: Qt.PointingHandCursor }
                    TapHandler {
                        enabled: !reportDialog.sending && !!reportDialog.call
                        onTapped: {
                            const c = reportDialog.call
                            reportDialog.sending = true; reportDialog.failed = false; reportDialog.sentFor = c.message_id
                            reportDialog.blockFor = reportDialog.offersBlock && reportDialog.blockCaller ? c.peer_mri : ""
                            // Teams names the other person, none on a group call.
                            callBackend.reportCall(c.message_id, c.is_group ? "" : (c.peer_mri || ""), why.text)
                        }
                    }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Report", "calling:k3325pm06")
                }
            }
        }
    }
    // Intelligent call delegation's pane, in speed dial's place.
    PaPane {
        id: paPane
        visible: root.paShown && !root.selected
        anchors.fill: sidePane
        props: root.synced.props || {}
        mt: root.mt
        onClosed: root.paOpen = false
        onOpenSettings: id => root.openSettings(id)
    }
    UnparkDialog { id: unparkDialog }
    function openUnparkForTest() { unparkDialog.start() }
    function closeUnparkForTest() { unparkDialog.close() }

    // --calls-history-test (Main.qml): the rows as shown, and the states to capture.
    property int testHover: -1
    function rowsForTest() {
        return shown.map(c => [names(c, history.width).display, description(c), when(c.start_time), duration(c), c.unread ? "unread" : "", c.message_id].filter(s => s).join(" | "))
    }
    property var testRow: null
    function menuForTest(i) { testHover = i; list.positionViewAtIndex(i, ListView.Contain); testRow = list.itemAtIndex(i); if (testRow) testRow.openMenu(); return menuItems(shown[i]).map(e => e.label) }
    function closeMenusForTest() { if (testRow) testRow.closeMenu(); testRow = null; testHover = -1 }
    function detailsForTest(i) { openDetails(shown[i]) }
    function quickForTest() { return quick.text }
    function setQuickForTest(t) { quick.text = t }
    function sendQuickForTest() { quickSend.go() }
    function detailsButtonsForTest() { return { chat: details.canChat, call: details.canCall, message: details.canMessage } }
    // --calls-pstn-test (TASK-0398): a phone number's Details, its row's
    // menu actions, the report dialog's Block and the header's geometry.
    function detailsStateForTest() {
        const b = detButtons.children.filter(c => c.modelData).map(c => c.modelData.key + (c.modelData.on ? "+" : "-"))
        return { name: details.label.display, pstn: details.pstn, badge: detBadge.visible && detBadge.parent.visible, badgeText: "External", buttons: b.join(" "), quickMessage: quickRow.visible, avatar: detFaces.size }
    }
    function actForTest(i, key) { act(key, shown[i]) }
    function reportBlockForTest() { return { offered: reportDialog.offersBlock, shown: repBlock.visible } }
    function headerForTest() { return { emblem: [hcFill1.x, hcFill1.y, hcFill1.width, hcFill1.height, hcFill1.radius], titleX: headerTitle.x, historyIcon: historyCaret.name, historyIconX: hcFill6.x + historyCaret.x } }
    function filterForTest(text, type) { filtering = true; nameBoxField.text = text; filterType = type }
    function unfilterForTest() { closeFilter.go() }
    function reportForTest(i) { reportDialog.start(shown[i]) }
    function closeReportForTest() { reportDialog.close() }
    function findForTest(re) { return shown.findIndex(c => new RegExp(re).test([names(c, history.width).display, description(c)].join(" | "))) }

}
