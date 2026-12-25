// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Teams' quick-start dialog for an app you have ("Let's go": the app
// details dialog's ContextlessConfigPicker view), as a Store card of an
// app you have opens it (Teams 26304, measured on testpc1 2026-11-27 over
// read-only CDP; docs/spec/store.md §5). CSS px, dialog coordinates:
// - 520 wide, 720 tall (less when the window is lower), radius 8; 620
//   tall when the app can't be used in a channel, chat or meeting (Teams'
//   isShortDialog: no contextless install scope but personal), where
//   "Let's go" and what follows sit 54 lower (Avatars, 2026-11-27); the
//   close button (32) at (432, 24).
// - A 486 x 136 band at (16, 0) shaded from the app's accent colour (0 to
//   20% alpha, top to bottom; #242424 for a white or missing accent) under
//   a white-clear-white horizontal veil; the app's 96 px picture at
//   (211, 56); its name 16/22.86 semibold at 164; "Let's go" 28/40
//   semibold at 232.8; the line under it 15/21.43 at 280.8 (350 wide).
// - Open (173 x 32, brand, radius 4) at 334.3 for an app you can use on
//   your own, then "Or choose a place to use the app" (15/21.43) at 390.3.
// - The search (456 x 40 at (32, 435.7), #F5F5F5, radius 4, a 16 px
//   search glyph at 43) names the places the app supports ("Search for a
//   channel, chat or meeting").
// - Per place: "Select a channel" / "Select a chat" / "Select a meeting"
//   (14/20 #424242) and "View more" (14/20, brand) 20 below, then three
//   56 px rows from 32 below: a 16 px radio at 52, a 32 px picture at 88
//   (the team's square picture, a chat's round one, a meeting's calendar)
//   and the name 14/20 at 132 (a channel's team 12/16 under it). A picked
//   row is #EBEBEB.
// - Scrolled past 240 (220 without Open), a 486 x 88 header at (16, 0)
//   with the app's 48 px picture (radius 6) at (32, 20) and "Choose where
//   to get started" 16/22 semibold at (96, 33), over a #E0E0E0 line.
// - A pick brings the footer (486 x 72 at the bottom, #E0E0E0 line on
//   top) with Go (96 x 40, brand) 16 from its right; View more shows the
//   place's whole list under a header naming it, with Back in the footer.
// Places come as Teams' appInstallOptions resolver makes them: your
// teams' channels (recently read first, then favourite teams, General, the
// teams' order and name), your chats (no bots, meetings, hidden or system
// threads) and the Teams meetings Teams' calendar store holds (this week,
// Sunday to Saturday midnight, cancelled ones too; upcoming first) with
// your other meeting chats after them; a search adds the channel meetings
// Teams' meeting search finds.
// Each place shows as Teams' picker sections do (`oo` and `or`, Teams web
// 2026-11-29, docs/spec/store.md §9): the places that can take the app,
// the one picked when the view opened first, at most 12 of them; three
// under the place's title with View more (always there), all 12 in View
// more or while searching. While searching a section is headed by the
// place ("Channels", "Chats", "Meetings"), has no View more, and the places
// that can't take the app follow in their own section ("Can't add to the
// following channels"), at most 12; without a search they aren't shown.
// Their rows have a disabled radio and an info icon at the end whose
// tooltip says why. Every channel meeting and private meeting is listed;
// one the app can't use (an app with meeting support only for teams or
// only for group chats) is a place that can't take it.
// Searching also shows Teams' scope pills (8 apart, 16 under the search,
// 24 tall, 12/16 text, #E8EBFA; picked: brand, white text): one keeps only
// its place. A search of more than three letters asks Teams' powerbar
// (800 ms after typing) and adds the chats it suggests, and the 1:1 chats
// of the people it suggests, after the chats that match.
// An app with a preferred place (its manifest's defaultInstallScope) has
// that place first, its pill first, and "Recommended" beside its heading
// (Teams' app details `wt` and the section header's `preferred` badge, Teams
// web 2026-11-29: 80 x 20, 10 right of the heading, radius 4, a 1 px
// colorBrandStroke2 border on colorBrandBackground2, 10 px semibold
// colorBrandForeground2 text centred); not on the places that can't take
// the app, nor in View more.
Popup {
    id: root
    // (No meeting's people: an app's places; what is typed in it stays when a
    // meeting's masking tightens. TASK-0642.)
    property bool keepOnMasking: true
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// The Store card's app ({id, name, icon, config_url, features}).
    property var app: null
    /// Go: use the app there ({kind: "channel" | "chat" | "meeting", id,
    /// name, teamId, teamThread}); `info` adds the app's places.
    signal useIn(var app, var place)
    /// Open: the app on your own.
    signal openApp(string appId, string name)
    modal: true; focus: true
    padding: 0
    width: Math.min(520, (parent ? parent.width : 520) - 32)
    height: Math.min(shortDialog ? 620 : 720, parent ? parent.height : 720)
    anchors.centerIn: Overlay.overlay
    closePolicy: Popup.CloseOnEscape
    background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
    Overlay.modal: Rectangle { color: root.th.hc("#66000000", "#80000000") }

    readonly property var info: { const r = Backends.appHost.appDetailsJson ? JSON.parse(Backends.appHost.appDetailsJson) : null; return r && app && r.app === app.id ? r : null }
    readonly property var d: info && info.details ? info.details : null
    readonly property var places: d && d.places ? d.places : ({})
    /// The places it supports, in Teams' order: the app's preferred place
    /// first (Teams' `wt` sort), then channels, chats and meetings.
    readonly property var kinds: {
        const k = ["channel", "chat", "meeting"].filter(k => k === "channel" ? !!places.team : k === "chat" ? !!places.chat : !!places.meeting)
        const p = places.preferred || ""
        return k.indexOf(p) > 0 ? [p].concat(k.filter(x => x !== p)) : k
    }
    /// The place Teams marks "Recommended".
    readonly property string preferred: kinds.indexOf(places.preferred || "") >= 0 ? places.preferred : ""
    readonly property bool personal: !!places.personal
    /// Teams' short dialog: nothing but Open.
    readonly property bool shortDialog: !!d && kinds.length === 0
    /// "", or the place whose whole list shows (Teams' L2).
    property string expanded: ""
    property var picked: null
    /// The place picked when the view (the dialog or View more) opened:
    /// Teams lists it first among its place's rows (its bubbled option).
    property var bubble: null
    /// While searching: "" or the place a scope pill keeps.
    property string scope: ""
    property string query: ""
    property var meetings: []
    readonly property string meetingsTag: "appplaces" + Math.floor(Math.random() * 1e9).toString(36)
    /// Group chats whose thread is an external access one (`cfet`), read
    /// as the dialog opens (the chat list doesn't carry the mark).
    property var cfetIds: []
    /// The marks came back (Go waits for them on a group chat).
    property bool cfetChecked: false
    /// Go is allowed: something picked, and a picked group chat's mark read.
    readonly property bool pickReady: !!picked && !(picked.kind === "chat" && !!picked.chat && picked.chat.isGroup === true && !cfetChecked)
    readonly property string chatsTag: meetingsTag + "c"

    function show(a) {
        app = a; expanded = ""; picked = null; bubble = null; scope = ""; query = ""; search.text = ""; cfetIds = []; cfetChecked = false
        found = []; fresh = []; powerQuery = ""; meetingHits = []
        flick.contentY = 0
        Backends.appHost.appDetailsLoad(a.id)
        Backends.core.eventsRequest("appPlaceMeetings", meetingsTag, "{}")
        // (Hidden ones too: a search can offer them.)
        Backends.core.eventsRequest("appPlaceChats", chatsTag, JSON.stringify({ chats: chatsList.filter(c => c.isGroup === true && !c.unlisted && !isMeetingChat(c)).map(c => c.id) }))
        open()
    }
    Connections {
        target: Backends.core
        function onEventsReply(id, json) {
            if (id === root.chatsTag) {
                try { root.cfetIds = JSON.parse(json).cfet || [] } catch (e) { root.cfetIds = [] }
                root.cfetChecked = true
                // (A chat picked meanwhile that turns out to be one is let go.)
                if (root.picked && root.picked.kind === "chat" && root.cfetIds.indexOf(root.picked.id) >= 0) root.picked = null
                return
            }
            if (id === root.searchTag) {
                root.powerReplyForTest = String(json).slice(0, 600)
                try {
                    const v = JSON.parse(json)
                    if (v.query !== root.powerQuery) return
                    root.fresh = root.powerChats(v.people || [], v.chats || [])
                } catch (e) { }
                return
            }
            if (id === root.meetingSearchTag) {
                try {
                    const v = JSON.parse(json)
                    // (Only the latest search's reply counts, as Teams'
                    // request id check; Teams keeps what earlier searches
                    // added, as its options' state does, until the dialog
                    // closes.)
                    if (v.query !== root.query) return
                    const have = {}
                    root.meetingHits.forEach(h => { have[h.chat_id || h.message_id] = true })
                    root.meetingHits = root.meetingHits.concat((v.meetings || []).filter(h => !have[h.chat_id || h.message_id]))
                } catch (e) { }
                return
            }
            if (id !== root.meetingsTag) return
            try { const v = JSON.parse(json); root.meetings = v.meetings || [] } catch (e) { root.meetings = [] }
        }
    }

    // Teams' search (571721 `rU` / `rZ`, Teams web 2026-11-29): the text as
    // typed, lower case without accents (lodash's deburr), split at each
    // space, each word once, one-letter words (and a blank) only first; a
    // place counts the words its name holds (a channel its team's name's
    // as well, the two added up), and those holding none are left out,
    // the most words first.
    function deburr(t) {
        const extra = { "æ": "ae", "ð": "d", "ø": "o", "þ": "th", "ß": "ss", "đ": "d", "ħ": "h", "ı": "i", "ĳ": "ij", "ŀ": "l", "ł": "l", "ŉ": "'n", "ŋ": "n", "œ": "oe", "ŧ": "t", "ſ": "s" }
        return String(t || "").toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/[æðøþßđħıĳŀłŉŋœŧſ]/g, c => extra[c])
    }
    readonly property var tokens: { if (!query) return []; const w = deburr(query).split(" "); return w.filter((x, i) => w.indexOf(x) === i).filter((x, i) => x.length > 1 || i === 0) }
    function count(text) { const t = deburr(text); return tokens.reduce((n, w) => n + (t.indexOf(w) >= 0 ? 1 : 0), 0) }
    function matches(p) { return p.kind === "channel" ? count(p.teamName) + count(p.name) : count(p.name) }
    function searched(list) {
        if (!searching) return list
        return list.map((p, i) => ({ p: p, n: matches(p), i: i })).filter(x => x.n > 0).sort((a, b) => b.n - a.n || a.i - b.i).map(x => x.p)
    }

    readonly property bool searching: query.length > 0
    /// The places shown: while searching with a pill on, only its place.
    readonly property var shownKinds: searching && scope && !expanded && kinds.indexOf(scope) >= 0 ? [scope] : kinds
    function samePlace(a, b) { return !!a && !!b && a.kind === b.kind && a.id === b.id && a.messageId === b.messageId }
    /// A place's rows as Teams' `oo` makes them: the bubbled place first,
    /// then those that can (or, `off`, can't) take the app, at most 12.
    function rowsOf(kind, off) {
        let l = listOf(kind)
        if (bubble && bubble.kind === kind && l.some(p => samePlace(p, bubble)))
            l = [bubble].concat(l.filter(p => !samePlace(p, bubble)))
        return l.filter(p => !!p.why === !!off).slice(0, 12)
    }

    // Teams' powerbar step (useGetPowerbarOptions, 800 ms after the search
    // settles, more than three letters): the chats and the people's 1:1
    // chats it suggests that the chat list didn't offer, as its `oh` check
    // lets them (yours, no bot, external or meeting chat; a hidden one too).
    // `fresh` are this search's, listed after the matching chats as they
    // come; `found` are earlier searches', matched like the rest.
    property var found: []
    property var fresh: []
    property string powerQuery: ""
    /// The harness: the last powerbar reply as it came.
    property string powerReplyForTest: ""
    readonly property string searchTag: meetingsTag + "s"
    // Teams' meeting search (`useGetMeetingOptions` with the debounced
    // text, any length: Substrate's `searchMeetings`): the meetings it
    // finds, added to the meetings as `meetingPlaces` says.
    property var meetingHits: []
    readonly property string meetingSearchTag: meetingsTag + "m"
    onQueryChanged: {
        if (query && (!d || places.meeting)) Backends.core.eventsRequest("appPlaceMeetingSearch", meetingSearchTag, JSON.stringify({ query: query }))
        // (Teams moves a search's suggestions in with the others when the
        // search changes.)
        const ids = {}
        found.forEach(p => { ids[p.id] = true })
        found = found.concat(fresh.filter(p => !ids[p.id]))
        fresh = []
        powerQuery = ""
        powerDelay.restart()
    }
    Timer {
        id: powerDelay; interval: 800
        onTriggered: {
            // (Teams asks whatever the app; OST waits for the app's places
            // when they're still loading, then asks if it takes chats.)
            if (root.query.length <= 3) return
            if (!root.d) { restart(); return }
            if (!root.places.chat) return
            root.powerQuery = root.query
            Backends.core.eventsRequest("appPlaceSearch", root.searchTag, JSON.stringify({ query: root.query }))
        }
    }
    // (Not an external access thread either: OST offers no app there, as
    // the chat list's rule above; group chats' marks are read as the dialog
    // opens, and Go waits for them.) A chat you hid comes back this way:
    // Teams web listed "OST 0.2.0 release" and "OST TEST group call", both
    // hidden (historyHiddenTime after their last message) and so not in the
    // list without a search, for "Release" and "group" (2026-11-29).
    function powerOk(c) {
        return !!c && !c.cfet && cfetIds.indexOf(c.id) < 0 && !c.isSelf && !c.unlisted && !c.left && !c.bot && !c.external && !isMeetingChat(c)
               && !String(c.id).startsWith("48:") && !String(c.peerMri || "").startsWith("28:")
    }
    function powerChats(people, ids) {
        // (Suggested chats the list already offers aren't asked again.)
        const offered = {}
        chats.forEach(p => { offered[p.id] = true })
        const out = [], seen = {}
        const add = c => { if (powerOk(c) && !seen[c.id]) { seen[c.id] = true; out.push({ kind: "chat", id: c.id, name: c.name || "", sub: "", chat: c, muted: !!c.muted }) } }
        const byId = {}
        chatsList.forEach(c => { byId[c.id] = c })
        const groupChats = ids.filter(id => !offered[id]).map(id => byId[id]).filter(c => !!c)
        const ones = people.map(m => chatsList.find(c => c.isGroup !== true && String(c.peerMri || "").toLowerCase() === String(m).toLowerCase())).filter(c => !!c)
        // (One of each at a time, as Teams' picker resolves them.)
        for (let i = 0; i < Math.max(groupChats.length, ones.length); i++) {
            if (i < ones.length) add(ones[i])
            if (i < groupChats.length) add(groupChats[i])
        }
        return out
    }

    readonly property var teamsList: { try { return JSON.parse(Backends.chat.teamsJson || "[]") } catch (e) { return [] } }
    readonly property var chatsList: chatStore.list
    /// Why a channel can't take the app (Teams' unsupported text), or "".
    function unsupported(t, c) {
        if (t.archived || c.archived) return qsTr("Apps can't be added to archived channels. Select an active channel.")
        if (t.role !== "admin" && t.member_apps === false) return qsTr("Permissions needed. Ask a team owner to add the app to this channel.")
        if (t.role === "guest" && !t.guest_apps) return qsTr("Permission needed. Ask a team member to add this app to the channel.")
        if (c.channel_type === 1 && !places.private_channels) return qsTr("App isn’t supported in private channels. Select another channel.")
        if (c.channel_type === 2 && !places.shared_channels) return qsTr("App isn’t supported in shared channels. Select another channel.")
        return ""
    }
    readonly property var channels: {
        const out = []
        teamsList.forEach((t, order) => (t.channels || []).forEach(c => out.push({
            kind: "channel", id: c.id, name: c.name || (c.general ? qsTr("General") : ""), sub: t.name, teamId: t.id, teamThread: t.thread_id,
            teamName: t.name, read: c.read_ms || 0, favorite: !!t.favorite, general: !!c.general, order: order, why: unsupported(t, c) })))
        return out.sort((a, b) => b.read - a.read || (b.favorite - a.favorite) || (b.general - a.general) || a.order - b.order || a.name.localeCompare(b.name))
    }
    function isMeetingChat(c) { return !!c.meeting || String(c.id).indexOf("19:meeting_") === 0 }
    // Teams' rule (its worker's appInstallOptions with the conversations
    // manager, shared worker 40799 `_e`/`we` and 80647 `Q9`, then the
    // dialog's `zd`; read 2026-11-27): the chats its chat list shows —
    // not hidden (Hide, Remove chat history), not one you left, not a lobby,
    // dead or empty one, no bot chat, no 1:1 with a phone number — and
    // not a meeting's chat (those are meetings), not an external access
    // thread (`cfet`, as a chat that once held someone on Teams free). A
    // 1:1 with someone on Teams free stays.
    function chatListed(c) { return !c.isSelf && !c.hidden && !c.empty && !c.unlisted && !c.left && !c.cfet && cfetIds.indexOf(c.id) < 0 && !c.bot && !String(c.id).startsWith("48:") && !String(c.peerMri || "").startsWith("28:") }
    readonly property var chats: chatsList.filter(c => chatListed(c) && !isMeetingChat(c))
                                          .map((c, i) => ({ kind: "chat", id: c.id, name: c.name || "", sub: "", chat: c, muted: !!c.muted, i: i }))
                                          .sort((a, b) => (a.muted - b.muted) || a.i - b.i)
    /// Why a meeting can't take the app, or "" (Teams' picker, 571721
    /// `useGetMeetingOptions`): a channel meeting (team `t`, channel `c`)
    /// when the app has no meeting support for teams, else as its channel
    /// can't; a private meeting when the app has none for group chats.
    function meetingWhy(t, c) {
        if (!t) return places.meeting_chat ? "" : qsTr("App is made for channel meetings only. Select a channel meeting.")
        return places.meeting_channel ? unsupported(t, c) : qsTr("App isn't supported in channel meetings. Select another meeting.")
    }
    readonly property var meetingPlaces: {
        const known = {}
        chatsList.forEach(c => { known[c.id] = c })
        const channelIds = {}
        teamsList.forEach(t => (t.channels || []).forEach(c => { channelIds[c.id] = { t: t, c: c } }))
        const out = [], seen = {}
        for (const m of meetings) {
            if (m.chat_id) {
                // (Teams lists a meeting whose chat hasn't started yet too:
                // its resolver marks it isConversationInitialized false.)
                if (seen[m.chat_id]) continue
                seen[m.chat_id] = true
                out.push({ kind: "meeting", id: m.chat_id, name: m.title, sub: "", initialized: !!known[m.chat_id], why: meetingWhy() })
            } else if (channelIds[m.channel_id] && !channelIds[m.channel_id].t.archived) {
                // A channel meeting is listed whatever the app supports
                // (Teams' resolver leaves out those of an archived team);
                // `meetingWhy` says when it can't take the app.
                const t = channelIds[m.channel_id].t, c = channelIds[m.channel_id].c
                out.push({ kind: "meeting", id: m.channel_id, messageId: m.message_id, name: m.title, sub: "", teamId: t.id, teamThread: t.thread_id, channelMeeting: true, why: meetingWhy(t, c) })
            }
        }
        // Meeting chats not on the calendar follow: those the chat rule
        // keeps (Teams adds its resolver's meeting chats, which pass the
        // same checks as the chats: not hidden, not left, not empty).
        for (const c of chatsList) if (isMeetingChat(c) && !seen[c.id] && chatListed(c)) { seen[c.id] = true; out.push({ kind: "meeting", id: c.id, name: c.name || "", sub: "", why: meetingWhy() }) }
        // Then what the meeting search found (Teams' `oj` and its merge):
        // a channel meeting not listed yet, in a channel of your teams; a
        // private one only when the dialog offers its chat (which the
        // loop above has then listed already).
        const posts = {}
        out.forEach(p => { if (p.channelMeeting) posts[p.messageId] = true })
        for (const h of meetingHits) {
            if (h.channel_id) {
                if (posts[h.message_id] || !channelIds[h.channel_id]) continue
                posts[h.message_id] = true
                const t = channelIds[h.channel_id].t, c = channelIds[h.channel_id].c
                out.push({ kind: "meeting", id: h.channel_id, messageId: h.message_id, name: h.title, sub: "", teamId: t.id, teamThread: t.thread_id, channelMeeting: true, why: meetingWhy(t, c) })
            } else if (!seen[h.chat_id] && known[h.chat_id] && chatListed(known[h.chat_id])) {
                seen[h.chat_id] = true
                out.push({ kind: "meeting", id: h.chat_id, name: h.title, sub: "", why: meetingWhy() })
            }
        }
        return out
    }
    function listOf(kind) {
        if (kind !== "chat") return searched(kind === "channel" ? channels : meetingPlaces)
        if (!searching) return chats
        const ids = {}
        const out = searched(chats.concat(found.filter(p => !chats.some(c => c.id === p.id) && powerOk(p.chat))))
        out.forEach(p => { ids[p.id] = true })
        return out.concat(fresh.filter(p => !ids[p.id] && powerOk(p.chat)))
    }
    function title(kind) { return kind === "channel" ? qsTr("Select a channel") : kind === "chat" ? qsTr("Select a chat") : qsTr("Select a meeting") }
    function heading(kind) { return kind === "channel" ? qsTr("Channels") : kind === "chat" ? qsTr("Chats") : qsTr("Meetings") }
    /// The section of places that can't take the app (while searching).
    function offTitle(kind) { return kind === "channel" ? qsTr("Can't add to the following channels") : kind === "chat" ? qsTr("Chats") : qsTr("Can't add to the following meetings") }
    readonly property string placeholder: {
        const k = expanded ? [expanded] : kinds
        if (k.length === 1) return k[0] === "channel" ? qsTr("Search for a channel") : k[0] === "chat" ? qsTr("Search for a chat") : qsTr("Search for a meeting")
        if (k.length === 2) return k.indexOf("channel") < 0 ? qsTr("Search for a chat or meeting") : k.indexOf("chat") < 0 ? qsTr("Search for a channel or meeting") : qsTr("Search for a channel or chat")
        return qsTr("Search for a channel, chat or meeting")
    }
    readonly property string subText: personal && kinds.length ? qsTr("How would you like to use this app today?")
                                      : personal ? qsTr("Let's head straight to the app ...")
                                      : kinds.length ? qsTr("Choose a place to use the app.")
                                      : qsTr("This app is not available. Please check with your admin for more details")
    readonly property color accent: { const a = d && d.accent_color ? String(d.accent_color) : ""; return /^#[0-9a-f]{6}$/i.test(a) && a.toUpperCase() !== "#FFFFFF" ? a : "#242424" }
    readonly property bool sticky: !expanded && flick.contentY > (personal ? 240 : 220)

    function go() {
        if (!pickReady || !app) return
        // (Cards from Your agents and apps carry no configuration page:
        // the definition's is used.)
        const a = Object.assign({}, app, { team_tab: !!places.team_tab, chat_tab: !!places.chat_tab, meeting_tab: !!places.meeting_tab, channel_meeting_tab: !!places.channel_meeting_tab, icon: app.icon || (d ? d.icon : ""),
                                           config_url: app.config_url || (d ? d.config_url || "" : "") })
        const p = picked
        close()
        root.useIn(a, p)
    }

    onClosed: { picked = null; expanded = ""; bubble = null; scope = "" }
    /// View more and Back: the view opens with what's picked first.
    function openView(kind) { bubble = picked; expanded = kind; flick.contentY = 0 }

    // A place's row: the radio, the picture and its names.
    component PlaceRow: Item {
        id: pr
        property var place
        readonly property bool on: !!root.picked && root.picked.id === place.id && root.picked.kind === place.kind && root.picked.messageId === place.messageId
        readonly property bool off: !!place.why
        width: 456; height: 56
        Rectangle { id: hcRow; anchors.fill: parent; radius: 4; color: pr.on ? root.th.pick("#EBEBEB", "#383838", "#1AEBFF") : rowHover.hovered && !pr.off ? root.th.pick("#F5F5F5", "#2E2E2E", "#1AEBFF") : "transparent" }
        Rectangle {
            x: 20; y: 20; width: 16; height: 16; radius: 8
            color: "transparent"; border.width: 1
            border.color: pr.off ? root.th.pick("#F0F0F0", "#424242", "#3FF23F") : pr.on ? root.th.brand : root.th.onFill(hcRow, root.th.pick("#616161", "#D6D6D6", "#FFFFFF"))
            Rectangle { visible: pr.on; anchors.centerIn: parent; width: 10; height: 10; radius: 5; color: root.th.brand }
        }
        Avatar {
            x: 56; y: 12; size: 32
            visible: pr.place.kind !== "meeting"
            square: pr.place.kind === "channel"
            name: pr.place.kind === "channel" ? pr.place.teamName : pr.place.name
            initialsText: pr.place.kind === "channel" ? String(pr.place.teamName || "").split(/\s+/).filter(w => w).slice(0, 2).map(w => w[0]).join("").toUpperCase() : ""
            photoId: pr.place.kind === "channel" ? "team:" + pr.place.teamId
                     : pr.place.chat ? (pr.place.chat.peerMri || (pr.place.chat.isGroup === true ? "chat:" + pr.place.id : "")) : ""
            group: pr.place.kind === "chat" && !!pr.place.chat && pr.place.chat.isGroup === true && !pr.place.chat.peerMri
        }
        // A meeting: the calendar in a lavender circle.
        Rectangle {
            visible: pr.place.kind === "meeting"
            x: 56; y: 12; width: 32; height: 32; radius: 16
            color: root.th.pick("#C5CBFA", "#3D3E78", "#000000")
            FluentIcon { anchors.centerIn: parent; name: "calendar-20"; size: 20; color: root.th.pick("#5B5FC7", "#E0E0E0", "#FFFFFF") }
        }
        Column {
            x: 100; width: 356 - 8; anchors.verticalCenter: parent.verticalCenter
            Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: pr.place.name; font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.onFill(hcRow, root.th.text) }
            Text {
                visible: !!pr.place.sub
                width: parent.width; elide: Text.ElideRight
                textFormat: Text.PlainText
                text: pr.place.sub || ""
                font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
                color: root.th.onFill(hcRow, root.th.text)
            }
        }
        // Why it can't take the app: Teams' info icon at the row's end, the
        // reason in its tooltip (16 px, NeutralForeground1; Teams web
        // 2026-11-29).
        FluentIcon {
            visible: pr.off
            x: 418; y: 21
            name: "info-16-regular"; size: 16; color: root.th.text
            HoverHandler { id: whyHover }
            ArrowTip { tipText: pr.place.why || ""; visible: whyHover.hovered && pr.off }
            Accessible.role: Accessible.Graphic
            Accessible.name: pr.place.why || ""
        }
        HoverHandler { id: rowHover; cursorShape: pr.off ? Qt.ArrowCursor : Qt.PointingHandCursor }
        TapHandler { enabled: !pr.off; onTapped: root.picked = pr.place }
        Accessible.role: Accessible.RadioButton
        Accessible.name: pr.place.name + (pr.place.sub ? ", " + pr.place.sub : "")
        Accessible.description: pr.place.why || ""
        Accessible.checked: pr.on
    }

    // A place's section: its title, View more and its first three rows
    // (twelve while searching); `off`, its places that can't take the app.
    component PlaceSection: Column {
        id: ps
        property string kind
        property bool off: false
        readonly property var list: root.rowsOf(kind, off)
        visible: list.length > 0 && (!off || root.searching)
        width: 456
        Item { width: 1; height: 20 }
        Item {
            width: 456; height: 20
            Row {
                width: 360; height: 20; spacing: 10
                Text {
                    id: sectionTitle
                    width: Math.min(implicitWidth, parent.width - (badge.visible ? badge.width + parent.spacing : 0)); height: 20
                    verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: ps.off ? root.offTitle(ps.kind) : root.searching ? root.heading(ps.kind) : root.title(ps.kind); font.family: root.th.font; font.pixelSize: 14; color: root.th.textStrong
                }
                // The app's preferred place (Teams' `preferred` badge).
                Rectangle {
                    id: badge
                    visible: !ps.off && ps.kind === root.preferred
                    width: 80; height: 20; radius: 4
                    color: root.th.pick("#E8EBFA", "#2F2F4A", "#000000")
                    border.width: 1; border.color: root.th.pick("#C5CBFA", "#3D3E78", "#FFFFFF")
                    Text { anchors.centerIn: parent; text: qsTr("Recommended"); font.family: root.th.font; font.pixelSize: 10; font.weight: Font.DemiBold; color: root.th.pick("#4F52B2", "#9299F7", "#FFFFFF") }
                }
            }
            Text {
                visible: !ps.off && !root.searching
                anchors.right: parent.right; height: 20; verticalAlignment: Text.AlignVCenter
                text: qsTr("View more"); font.family: root.th.font; font.pixelSize: 14; color: root.th.brandForeground1
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.openView(ps.kind) }
                Accessible.role: Accessible.Button; Accessible.name: qsTr("View more %1").arg(root.heading(ps.kind))
            }
        }
        Item { width: 1; height: 12 }
        Repeater { model: ps.list.slice(0, root.searching ? 12 : 3); PlaceRow { required property var modelData; place: modelData } }
    }

    Flickable {
        id: flick
        anchors.fill: parent
        anchors.bottomMargin: footer.visible ? footer.height : 0
        contentHeight: body.height + 24
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        Item {
            id: body
            width: root.width
            height: (root.expanded ? listCol.y + listCol.height : placesCol.y + placesCol.height)
            // The accent band and its veil.
            Rectangle {
                visible: !root.expanded
                x: 16; width: parent.width - 34; height: 136
                gradient: Gradient {
                    GradientStop { position: 0; color: Qt.rgba(root.accent.r, root.accent.g, root.accent.b, 0) }
                    GradientStop { position: 1; color: Qt.rgba(root.accent.r, root.accent.g, root.accent.b, root.th.highContrast ? 0 : 0.2) }
                }
                Rectangle {
                    anchors.fill: parent
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0; color: root.th.surface }
                        GradientStop { position: 0.5; color: "transparent" }
                        GradientStop { position: 1; color: root.th.surface }
                    }
                }
            }
            Item {
                visible: !root.expanded
                x: (parent.width - 96) / 2 - 1; y: 56; width: 96; height: 96
                Rectangle { anchors.fill: parent; radius: 48; color: root.th.quoteFill }
                Image { anchors.fill: parent; source: { Backends.core.emoticonsVersion; return Backends.core.appPicture(root.app ? (root.app.icon || (root.d ? root.d.icon : "")) : "") }
                    sourceSize: Qt.size(192, 192); fillMode: Image.PreserveAspectFit; asynchronous: true; smooth: true }
                // (Its corners take the band's shade: the accent at 20% of
                // the way down the band, the veil's fifth at the edges.)
                RoundedCorners {
                    anchors.fill: parent; squircle: true; background: root.th.surface
                    readonly property real a: root.th.highContrast ? 0 : 0.2 * 0.8
                    function mix(f) { const s = root.th.surface, c = root.accent; return Qt.rgba(s.r + (c.r - s.r) * f, s.g + (c.g - s.g) * f, s.b + (c.b - s.b) * f, 1) }
                    stops: [{ at: 0, color: mix(a * 56 / 136) }, { at: 80 / 96, color: mix(a) }, { at: 80.5 / 96, color: root.th.surface }, { at: 1, color: root.th.surface }]
                }
            }
            Column {
                id: headCol
                visible: !root.expanded
                y: 164; width: parent.width
                Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; textFormat: Text.PlainText; text: root.app ? root.app.name : ""; font.family: root.th.font; font.pixelSize: 16; font.weight: Font.DemiBold; lineHeight: 22.86; lineHeightMode: Text.FixedHeight; color: root.th.text }
                // (The short dialog, Open only, sets "Let's go" 54 lower:
                // at 286.8, measured with Avatars on testpc1 2026-11-27.)
                Item { width: 1; height: root.shortDialog ? 100 : 46 }
                Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: qsTr("Let's go"); font.family: root.th.font; font.pixelSize: 28; font.weight: Font.DemiBold; lineHeight: 40; lineHeightMode: Text.FixedHeight; color: root.th.text; Accessible.role: Accessible.Heading; Accessible.name: text }
                Item { width: 1; height: 8 }
                Text { x: (parent.width - width) / 2; width: 350; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap; textFormat: Text.PlainText; text: root.subText; font.family: root.th.font; font.pixelSize: 15; lineHeight: 21.43; lineHeightMode: Text.FixedHeight; color: root.th.text }
                Item { visible: root.personal; width: 1; height: 32 }
                Rectangle {
                    id: openButton
                    visible: root.personal
                    x: (parent.width - width) / 2 - 1; width: 173; height: 32; radius: 4
                    color: openTap.pressed ? root.th.brandPressed : openHover.hovered ? root.th.brandHover : root.th.brandFill
                    Text { anchors.centerIn: parent; text: qsTr("Open"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.textOnBrand }
                    HoverHandler { id: openHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { id: openTap; onTapped: { const a = root.app; root.close(); root.openApp(a.id, a.name) } }
                    Accessible.role: Accessible.Button; Accessible.name: qsTr("Open")
                }
                Item { visible: root.personal && root.kinds.length > 0; width: 1; height: 24 }
                Text { visible: root.personal && root.kinds.length > 0; width: parent.width; horizontalAlignment: Text.AlignHCenter; text: qsTr("Or choose a place to use the app"); font.family: root.th.font; font.pixelSize: 15; lineHeight: 21.43; lineHeightMode: Text.FixedHeight; color: root.th.text }
                Item { width: 1; height: 24 }
            }
            // The search, then the places.
            Rectangle {
                id: searchBox
                visible: root.kinds.length > 0
                x: 32; y: root.expanded ? 104 : headCol.y + headCol.height
                width: parent.width - 64; height: 40; radius: 4
                color: root.th.pick("#F5F5F5", "#292929", "#000000")
                border.width: root.th.highContrast ? 1 : 0; border.color: root.th.stroke
                Rectangle { visible: search.activeFocus; anchors.bottom: parent.bottom; width: parent.width; height: 2; color: root.th.brand }
                FluentIcon { x: 11; anchors.verticalCenter: parent.verticalCenter; name: "search-16"; size: 16; color: root.th.textSecondary }
                TextField {
                    id: search
                    x: 29; width: parent.width - 39; anchors.verticalCenter: parent.verticalCenter
                    placeholderText: root.placeholder; placeholderTextColor: root.th.textSecondary
                    background: null; font.family: root.th.font; font.pixelSize: 14; color: root.th.text
                    onTextChanged: queryDelay.restart()
                    Accessible.name: root.placeholder
                }
                // (Teams' search box waits 200 ms: its `w2`.)
                Timer { id: queryDelay; interval: 200; onTriggered: root.query = search.text }
            }
            // Searching: Teams' scope pills.
            Row {
                id: pills
                visible: root.searching && !root.expanded
                x: 32; y: searchBox.y + searchBox.height + 16; spacing: 8
                Repeater {
                    model: pills.visible ? root.kinds : []
                    Rectangle {
                        id: pill
                        required property string modelData
                        readonly property bool on: root.scope === modelData
                        width: pillText.implicitWidth + 18; height: 24; radius: 12
                        // (Hovered: #DCE0FA, or the picked one #4F52B2, under a
                        // #C7C7C7 border; measured in light mode only.)
                        color: on ? (pillHover.hovered ? root.th.brandHover : root.th.brandFill)
                                  : pillHover.hovered && !root.th.dark && !root.th.highContrast ? "#DCE0FA" : root.th.brandTint
                        border.width: 1; border.color: root.th.highContrast ? root.th.stroke : pillHover.hovered && !root.th.dark ? "#C7C7C7" : color
                        Text { id: pillText; anchors.centerIn: parent; textFormat: Text.PlainText; text: root.heading(pill.modelData); font.family: root.th.font; font.pixelSize: 12; color: pill.on ? root.th.textOnBrand : root.th.text }
                        HoverHandler { id: pillHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.scope = pill.on ? "" : pill.modelData }
                        Accessible.role: Accessible.Button; Accessible.name: pillText.text; Accessible.checkable: true; Accessible.checked: pill.on
                    }
                }
            }
            Column {
                id: placesCol
                visible: !root.expanded
                x: 32; y: pills.visible ? pills.y + pills.height : searchBox.y + searchBox.height
                Repeater {
                    model: root.shownKinds
                    Column {
                        id: kindCol
                        required property string modelData
                        PlaceSection { kind: kindCol.modelData }
                        PlaceSection { kind: kindCol.modelData; off: true }
                    }
                }
                Column {
                    visible: root.searching && root.shownKinds.every(k => root.listOf(k).length === 0)
                    width: 456; topPadding: 40; spacing: 4
                    Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: qsTr("No results found"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text }
                    Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: qsTr("Check your spelling and spacing or try another search"); font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
                }
            }
            // View more: the place's whole list.
            Column {
                id: listCol
                visible: !!root.expanded
                x: 32; y: searchBox.y + searchBox.height + 12
                Repeater { model: root.expanded ? root.rowsOf(root.expanded, false) : []; PlaceRow { required property var modelData; place: modelData } }
                PlaceSection { visible: !!root.expanded && root.searching && list.length > 0; kind: root.expanded; off: true }
            }
        }
    }
    // The header that stays: scrolled down, or a place's whole list.
    Rectangle {
        visible: root.sticky || !!root.expanded
        x: 16; width: parent.width - 34; height: 88
        color: root.th.surface
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: root.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF") }
        Item {
            visible: !root.expanded
            x: 16; y: 20; width: 48; height: 48
            Image { anchors.fill: parent; source: { Backends.core.emoticonsVersion; return Backends.core.appPicture(root.app ? (root.app.icon || "") : "") }
                sourceSize: Qt.size(96, 96); fillMode: Image.PreserveAspectFit; asynchronous: true; smooth: true }
            RoundedCorners { anchors.fill: parent; radius: 6; background: root.th.surface }
        }
        Text {
            x: root.expanded ? 16 : 80; y: root.expanded ? 0 : 33; height: root.expanded ? 88 : 22; verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
            text: root.expanded ? root.heading(root.expanded) : qsTr("Choose where to get started")
            font.family: root.th.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: root.th.text
            Accessible.role: Accessible.Heading; Accessible.name: text
        }
    }
    // Close.
    Rectangle {
        x: parent.width - 88; y: 24; width: 32; height: 32; radius: 4
        color: closeHover.hovered ? root.th.pick("#F5F5F5", "#2E2E2E", "#1AEBFF") : "transparent"
        FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.icon }
        HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.close() }
        Accessible.role: Accessible.Button; Accessible.name: qsTr("Close")
    }
    // The footer: Back (a place's whole list) and Go (a place picked).
    Rectangle {
        id: footer
        visible: !!root.picked || !!root.expanded
        x: 16; y: parent.height - height; width: parent.width - 34; height: 72
        color: root.th.surface
        Rectangle { width: parent.width; height: 1; color: root.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF") }
        Row {
            visible: !!root.expanded
            x: 16; anchors.verticalCenter: parent.verticalCenter; spacing: 6
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "arrow-left-20"; size: 20; color: root.th.icon }
            Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Back"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.openView("") }
            Accessible.role: Accessible.Button; Accessible.name: qsTr("Back")
        }
        Rectangle {
            visible: !!root.picked
            anchors.right: parent.right; anchors.rightMargin: 0; anchors.verticalCenter: parent.verticalCenter
            width: 96; height: 40; radius: 4
            // (Disabled until a picked group chat's mark is read.)
            color: !root.pickReady ? root.th.pick("#F0F0F0", "#141414", "#3FF23F") : goHover.hovered ? root.th.brandHover : root.th.brandFill
            Text { anchors.centerIn: parent; text: qsTr("Go"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.pickReady ? root.th.textOnBrand : root.th.pick("#BDBDBD", "#5C5C5C", "#000000") }
            HoverHandler { id: goHover; enabled: root.pickReady; cursorShape: Qt.PointingHandCursor }
            TapHandler { enabled: root.pickReady; onTapped: root.go() }
            Accessible.role: Accessible.Button; Accessible.name: qsTr("Go")
        }
    }

    // Test hooks.
    function stateForTest() {
        return JSON.stringify({ app: app ? app.name : "", loaded: !!d, short: shortDialog, personal: personal, kinds: kinds, recommended: preferred, placeholder: placeholder, sub: subText,
                                sections: shownKinds.map(k => [k, rowsOf(k, false).slice(0, searching ? 12 : 3).map(p => p.name + (p.sub ? " (" + p.sub + ")" : ""))]),
                                off: searching ? shownKinds.map(k => [k, rowsOf(k, true).map(p => p.name + " [" + p.why + "]")]) : [],
                                more: expanded ? rowsOf(expanded, false).map(p => p.name) : [],
                                meetings: meetings.length, meetingHits: meetingHits.map(h => h.title + (h.channel_id ? " [channel]" : "")), picked: picked ? picked.name : "", expanded: expanded, scope: scope, sticky: sticky,
                                power: { query: powerQuery, fresh: fresh.map(p => p.name), found: found.map(p => p.name), reply: powerReplyForTest, why: powerWhyForTest() } })
    }
    function powerWhyForTest() {
        let v = {}
        try { v = JSON.parse(powerReplyForTest) } catch (e) { return "" }
        const flags = c => ["hidden", "unlisted", "left", "bot", "external", "cfet", "empty", "isGroup"].filter(k => !!c[k]).join("+")
        return (v.chats || []).map(id => { var c = chatsList.find(x => x.id === id); return id.slice(0, 12) + ":" + (c ? c.name + (powerOk(c) ? " ok " : " no ") + flags(c) : "unknown") })
            .concat((v.people || []).map(m => { var c = chatsList.find(x => x.isGroup !== true && String(x.peerMri || "").toLowerCase() === String(m).toLowerCase()); return m.slice(-8) + ":" + (c ? c.name + (powerOk(c) ? " ok" : " no") : "no 1:1") }))
    }
    function pickForTest(kind, i) { const l = listOf(kind); if (l[i]) picked = l[i]; return picked ? picked.name : "" }
    function scrollForTest(y) { flick.contentY = Math.min(y, Math.max(0, flick.contentHeight - flick.height)) }
    function searchForTest(t) { search.text = t; root.query = t }
    function expandForTest(kind) { openView(kind) }
    function scopeForTest(kind) { scope = kind }
}
