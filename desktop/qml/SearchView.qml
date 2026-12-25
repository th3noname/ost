pragma ComponentBehavior: Bound
// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic
import QtQuick.Window
import "search_layout.mjs" as SearchLayout

// Teams' search results page (Enter in the title bar's search; measured on
// winpc 2026-11-10), right of the app bar on white. Since Teams 26334
// (TASK-0671, search_layout.mjs): the column is 816 at most, centred left
// of the 14 px scrollbar gutter, padding 30 left (tabs and results start at
// 141 at 984); All's results are 778 wide, the other tabs' cards 760; All
// lists People, Messages, Group chats, Channels, Files and Meetings, People,
// Group chats and Channels as carousels; Meetings is a main tab (+2).
// - tab pills 16 down from 12 in on the column (32 tall, radius 16,
//   padding 0 12, 12 apart; #F5F5F5, the chosen one #E8EBFA with a brand
//   0.67 border): All, Messages, Files, People, Channels, Group chats, +3
//   (Meetings, Images); a #EBEBEB line under them;
// - the tab's filters (24 tall, 14 px #616161 with a 10 px chevron, 8
//   apart, 12 in): All In, Person, Date; Messages Type, In, Person, Date,
//   More; Files File Type, In, Person, Date; Group chats Person; Meetings
//   Person, Date; Images In, Person, Date; a line under them;
// - results on the 692 column (Files 760): section headings 14/700 with
//   "Send feedback 👍 👎" (14 #616161) on the right; cards white, radius
//   8, Fluent shadow 2, 16 apart:
//   - a message: its place (a 20 px picture, the chat's name or "team ›
//     channel", 12 #616161) over a line, then the sender's 28 px picture
//     with presence, name (14, the terms bold) and time (12), and the text
//     (14, the terms on #F9E2AE);
//   - a group chat (70.6): its 32 px picture, name (14, terms bold), the
//     last message's date (12 #424242) and its people (12);
//   - a channel (64): the team's 32 px square picture, the channel (14)
//     and team (12), Copy link;
//   - a file (Files, 760 wide): its type icon, name (terms bold), place,
//     who and when, and the summary;
//   - a meeting (75.3): a 40 px date box (day 14/600, month 10), subject
//     (terms bold), times (12), Chat (Teams meetings) or Edit (yours);
//   - an image (242.3 x 216.3): the picture over its sender, date and chat.
// Messages open where they were said; the terms are marked there.
Rectangle {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    color: root.th.surface
    property string query: ""
    property string tab: "all"
    /// Chats and teams (to name a result's place).
    property var chats: []
    property var teams: []
    property var members: []
    signal openChat(string id, string name, string messageId, var terms)
    signal openChannel(string id, string name, string messageId, string postId, var terms)
    signal openPerson(string mri, string name)
    signal openMeeting(var event)
    signal joinMeeting(string url)
    signal openChatWindow(string id, string name)
    signal tabChanged2(string tab)

    // The filters.
    property string kind: ""           // Type ▾ (Messages): chat / channel
    property var inPlace: null         // In ▾: {kind, thread, group, name}
    property var person: null          // Person ▾: {name, mail, mri, from}
    property string dateKey: ""
    property date customFrom: new Date()
    property date customTo: new Date()
    property bool mentions: false
    property bool attachment: false
    property bool hideBots: false
    property string fileType: ""
    // Files' Grid view / List view (Teams keeps the choice).
    property string fileLayout: Backends.settings.setting("searchResultLayout") === "grid" ? "grid" : "list"
    readonly property bool fileGrid: tab === "files" && fileLayout === "grid"
    function setFileLayout(l) {
        if (l === fileLayout) return
        fileLayout = l
        Backends.settings.setSetting("searchResultLayout", l)
        run()
    }
    property int generation: 0
    /// The result open in the preview pane (Teams' preview beside the
    /// results: 40% of the page).
    property var preview: null
    readonly property real previewWidth: preview || copilotOpen ? Math.round(width * 0.4) : 0
    // Copilot asked from the search box (Teams' "Ask Copilot about …",
    // TASK-0165): the Microsoft 365 Copilot app in the results' right pane
    // (the preview's place, measured on winpc 2026-11-20: a 60.7 tall
    // header with Copilot's colour mark at 26.7, "Copilot" 16/600 at 50 and
    // Close), told the Search context and handed the query.
    property bool copilotOpen: false
    property var copilotLaunch: null
    property string copilotTag: ""
    property bool copilotSent: false
    function askCopilot(q) {
        preview = null
        copilotLaunch = null; copilotSent = false; copilotReady = false; copilotOpen = true
        copilotTag = "searchcopilot:" + Date.now()
        const g = "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".replace(/[xy]/g, c => { var r = Math.random() * 16 | 0; return (c === "x" ? r : (r & 3 | 8)).toString(16) })
        Backends.core.eventsRequest("searchCopilot", copilotTag, JSON.stringify({ session: g, query: q, theme: root.th.highContrast ? "contrast" : root.th.dark ? "dark" : "default" }))
    }
    // The app reports ChatReady, then success (its TeamsJS start): the
    // Search context goes on ChatReady, the query once it has started.
    property bool copilotReady: false
    function sendCopilotContext() {
        const app = copilotHost.item as WebApp
        if (!copilotLaunch || !app) return
        app.sendFrameMessage("contextualChatChanged", [copilotLaunch.contextualChat])
        app.sendFrameMessage("updateCapabilities", [copilotLaunch.capabilities])
    }
    function sendCopilotPrompt() {
        const app = copilotHost.item as WebApp
        if (!copilotLaunch || !app || copilotSent) return
        copilotSent = true
        app.sendFrameMessage("updatePromptInputData", [Object.assign({ promptTimestamp: Date.now().toString() }, copilotLaunch.prompt)])
        console.info("SEARCH copilot prompt sent")
    }
    Connections {
        target: Backends.core
        function onEventsReply(id, json) {
            if (id !== root.copilotTag) return
            let v = {}
            try { v = JSON.parse(json) } catch (e) {}
            root.copilotLaunch = v.error ? null : v
            console.info("SEARCH copilot", v.error || "ready")
        }
    }
    onPreviewChanged: if (preview) copilotOpen = false
    readonly property real resultsWidth: width - previewWidth
    // The results column: where the tabs and results start and how wide the
    // results are on this tab (search_layout.mjs, TASK-0671).
    readonly property var col: SearchLayout.column(resultsWidth, tab)
    readonly property string key: tab + "#" + query + "#" + generation
    readonly property var result: { try { const r = JSON.parse(Backends.chat.searchPageJson || "{}"); return r.key === key ? r : null } catch (e) { return null } }
    readonly property var page: result && result.page ? result.page : null
    readonly property var terms: page && page.terms && page.terms.length ? page.terms : query.split(/\s+/).filter(t => !!t)
    readonly property bool hasFilters: !!kind || !!inPlace || !!person || !!dateKey || mentions || attachment || hideBots || !!fileType

    readonly property var tabNames: ({ all: qsTr("All"), messages: qsTr("Messages"), files: qsTr("Files"), people: qsTr("People"), channels: qsTr("Channels"), groupchats: qsTr("Group chats"), meetings: qsTr("Meetings"), images: qsTr("Images"), communities: qsTr("Communities") })
    readonly property var mainTabs: SearchLayout.MAIN_TABS
    readonly property var moreTabs: SearchLayout.MORE_TABS
    // An overflow tab picked takes the last slot before +2, as in Teams.
    readonly property var shownTabs: SearchLayout.shownTabs(tab)
    readonly property var hiddenTabs: SearchLayout.hiddenTabs(tab)
    readonly property var filterKeys: ({ all: ["in", "person", "date"], messages: ["type", "in", "person", "date", "more"], files: ["filetype", "in", "person", "date"],
                                         people: [], channels: [], groupchats: ["person"], meetings: ["person", "date"], images: ["in", "person", "date"] })[tab] || []

    function dayStart(d) { return new Date(d.getFullYear(), d.getMonth(), d.getDate()) }
    function range() {
        const t = dayStart(new Date())
        const add = (d, n) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n)
        switch (dateKey) {
        case "today": return [t, add(t, 1)]
        case "yesterday": return [add(t, -1), t]
        case "week": { const s = add(t, -t.getDay()); return [s, add(s, 7)] }
        case "month": return [new Date(t.getFullYear(), t.getMonth(), 1), new Date(t.getFullYear(), t.getMonth() + 1, 1)]
        case "custom": return [dayStart(customFrom), add(dayStart(customTo), 1)]
        }
        return null
    }
    function filters() {
        const r = range()
        return {
            kind: kind,
            in_kind: inPlace ? inPlace.kind : "", in_thread: inPlace ? inPlace.thread || "" : "", in_group: inPlace ? inPlace.group || "" : "",
            person_mail: person ? person.mail : "", person_oid: person ? String(person.mri || "").split(":").pop() : "", person_from: !!(person && person.from),
            start: r ? r[0].toISOString() : "", end: r ? r[1].toISOString() : "",
            mentions: mentions, attachment: attachment, hide_bots: hideBots, file_type: fileType, grid: fileGrid,
        }
    }
    function run() {
        preview = null
        generation++
        if (query || hasFilters) Backends.chat.searchPage(key, tab, personKeywords || query, JSON.stringify(filters()), 0)
        list.contentY = 0
    }
    function more() {
        if (!page || !result || result.loading) return
        const set = tab === "files" ? page.files : tab === "images" ? page.images : page.messages
        if (set && set.more) Backends.chat.searchPage(key, tab, personKeywords || query, JSON.stringify(filters()), set.hits.length)
    }
    // `f`: the search box's KQL filters (TitleBar.resultFilters: person,
    // inPlace, fileType, mentions, attachment), which replace the tab's.
    property bool boxFilters: false
    function search(q, t, f) {
        query = q
        personKeywords = ""
        if (t && t !== tab) { tab = t; clearFilters(false) }
        // (The box's filters stand until a search without them clears
        // them; ones set here on the page stay.)
        if (f) {
            clearFilters(false)
            if (f.person) person = f.person
            if (f.inPlace) inPlace = f.inPlace
            if (f.fileType) fileType = f.fileType
            mentions = !!f.mentions
            attachment = !!f.attachment
            boxFilters = true
        } else if (boxFilters) {
            clearFilters(false)
            boxFilters = false
        }
        run()
    }
    // The search box's "<person> in all results" (Teams' people-centric
    // search): everything with that person, found by their address, with
    // Person ▾ set to them; the box shows their name.
    property string personKeywords: ""
    // Person ▾ cleared (its chip, Clear all, another tab) or set to someone
    // else: the box's words again.
    onPersonChanged: if (!person || String(person.mail || person.name || "") !== personKeywords) personKeywords = ""
    function searchPerson(p) {
        query = p.name
        tab = "all"; clearFilters(false)
        personKeywords = p.mail || p.name
        person = p
        run()
    }
    function setTab(t) { if (t === tab) return; tab = t; clearFilters(false); tabChanged2(t); run() }
    function clearFilters(rerun) {
        kind = ""; inPlace = null; person = null; dateKey = ""; mentions = false; attachment = false; hideBots = false; fileType = ""
        if (rerun) run()
    }

    // Names and places.
    function chatName(id) { const c = chats.find(c => c.id === id); return c ? c.name : "" }
    function channelOf(thread) {
        for (const t of teams) { const c = (t.channels || []).find(c => c.id === thread); if (c) return { team: t, channel: c } }
        return null
    }
    // A message card's time: Teams' message date format (its card time,
    // 70312 `cY`, is `r6`), whole days for the weekday as in a chat
    // (TASK-0451).
    function when(iso) {
        const d = new Date(iso)
        return isNaN(d) ? "" : root.th.messageStamp(d)
    }
    // A group chat card's last message (70312 `V5`): the time today, else
    // M/d, or M/d/yy before this year; no weekday (TASK-0451).
    function chatDate(iso) {
        const d = new Date(iso)
        return isNaN(d) ? "" : root.th.sliceStamp(d)
    }
    function shortDate(iso) {
        const d = new Date(iso)
        if (isNaN(d)) return ""
        const days = Math.round((dayStart(new Date()) - dayStart(d)) / 86400000)
        return days === 0 ? root.th.time(d) : d.getFullYear() === new Date().getFullYear() ? root.th.dateNoYear(d) : root.th.date(d)
    }
    function bold(t) { return root.th.escMarked(t, root.th.termPattern(terms), "$1<b>$2</b>") }
    function marked(t) { return root.th.markText(t, terms) }
    function isMe(mri) { return (mri || "").toLowerCase() === (Backends.core.userMri || "").toLowerCase() }
    function presenceOf(mri) { const m = members.find(m => (m.mri || "").toLowerCase() === (mri || "").toLowerCase()); return m ? m.presence || "" : "" }
    function feedback(kind) {
        Backends.core.requestFeedback(kind, "Search", "Search: “" + query + "” (" + Backends.core.englishText(tabNames[tab]) + (hasFilters ? ", filtered" : "") + ")")
    }
    function openHit(h) {
        const ch = channelOf(h.thread)
        if (ch) root.openChannel(h.thread, ch.channel.name, h.id, h.parent_id || "", terms)
        else root.openChat(h.thread, chatName(h.thread) || h.subject || "", h.id, terms)
    }
    FontMetrics { id: fm14; font.family: root.th.font; font.pixelSize: 14 }

    // Tabs.
    Row {
        id: tabRow
        x: root.col.x - (root.tab === "files" ? 2 : 0); y: 16.2; spacing: 12
        Repeater {
            model: root.shownTabs.concat(root.hiddenTabs.length ? ["+"] : [])
            Rectangle {
                id: pill
                required property string modelData
                readonly property bool chosen: modelData === root.tab
                height: 32; radius: 16
                width: label.implicitWidth + 24
                color: chosen ? root.th.hc(root.th.brandTint, root.th.hcHighlight) : ph.hovered ? root.th.pick("#EBEBEB", "#3D3D3D", "#1AEBFF") : root.th.pick("#F5F5F5", "#2E2E2E", "#000000")
                // (High contrast: Teams' pills have a white edge, the chosen
                // one its cyan fill, TASK-0672.)
                // (Only High contrast fills a resting pill black.)
                border.width: 0.67; border.color: chosen ? root.th.brand : Qt.colorEqual(color, "#000000") ? "#FFFFFF" : color
                Text {
                    id: label
                    anchors.centerIn: parent
                    textFormat: Text.PlainText
                    text: pill.modelData === "+" ? "+" + root.hiddenTabs.length : root.tabNames[pill.modelData]
                    font.family: root.th.font; font.pixelSize: 14; font.weight: pill.chosen ? Font.DemiBold : Font.Normal; color: root.th.onFill(pill, root.th.text)
                }
                HoverHandler { id: ph; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: pill.modelData === "+" ? overflow.open() : root.setTab(pill.modelData) }
                Accessible.role: Accessible.PageTab
                Accessible.name: label.text
                Accessible.selected: chosen
                MenuPopup {
                    id: overflow
                    y: parent.height + 4
                    items: root.hiddenTabs.map(t => ({ label: root.tabNames[t] }))
                    onPicked: i => { close(); root.setTab(root.hiddenTabs[i]) }
                }
            }
        }
    }
    Rectangle { y: 60.7; width: root.resultsWidth; height: root.th.tableBorder; color: root.th.pick("#EBEBEB", "#3D3D3D", "#000000") }

    // Filters.
    Item {
        id: filterRow
        visible: root.filterKeys.length > 0
        x: column.x; y: 61; width: column.width; height: visible ? 40 : 0
        component FilterButton: Rectangle {
            id: fb
            property string label
            property bool on: false
            signal clicked()
            signal cleared()
            height: 24; radius: 4
            width: fbText.implicitWidth + 12 + 4 + 10 + 12 + (on ? 20 : 0)
            color: fbh.hovered ? root.th.hover : "transparent"
            Text { id: fbText; x: 12; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: fb.label; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(fb, fb.on ? root.th.text : root.th.textSecondary); font.weight: fb.on ? Font.DemiBold : Font.Normal }
            FluentIcon { visible: !fb.on; x: fbText.x + fbText.implicitWidth + 9; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-20"; size: 10; color: root.th.onFill(fb, root.th.textSecondary) }
            HoverHandler { id: fbh; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: fb.clicked() }
            Rectangle {
                id: hcFill1
                visible: fb.on
                x: fbText.x + fbText.implicitWidth + 6; anchors.verticalCenter: parent.verticalCenter
                width: 20; height: 20; radius: 4
                color: fxh.hovered ? root.th.hover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 12; color: root.th.onFill(hcFill1, root.th.textSecondary) }
                HoverHandler { id: fxh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: fb.cleared() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Clear selection")
            }
            Accessible.role: Accessible.Button
            Accessible.name: fb.label + " filter"
        }
        Row {
            x: 12; anchors.verticalCenter: parent.verticalCenter; spacing: 8
            Repeater {
                model: root.filterKeys
                FilterButton {
                    id: fbtn
                    required property string modelData
                    on: modelData === "type" ? !!root.kind : modelData === "in" ? !!root.inPlace : modelData === "person" ? !!root.person
                      : modelData === "date" ? !!root.dateKey : modelData === "filetype" ? !!root.fileType : (root.mentions || root.attachment || root.hideBots)
                    label: modelData === "type" ? (root.kind ? (root.kind === "chat" ? qsTr("Chat") : qsTr("Channel")) : qsTr("Type"))
                         : modelData === "in" ? (root.inPlace ? root.inPlace.name : qsTr("In"))
                         : modelData === "person" ? (root.person ? (root.person.from ? qsTr("From %1") : qsTr("With %1")).arg(root.person.name) : qsTr("Person"))
                         : modelData === "date" ? (root.dateKey ? root.dateLabel() : qsTr("Date"))
                         : modelData === "filetype" ? (root.fileType ? root.fileTypeNames[root.fileType] : qsTr("File Type"))
                         : ((root.mentions || root.attachment || root.hideBots) ? qsTr("More (%1)").arg([root.mentions, root.attachment, root.hideBots].filter(x => x).length) : qsTr("More"))
                    onClicked: {
                        const p = fbtn.mapToItem(root, 0, fbtn.height + 4)
                        if (modelData === "type") { typeMenu.x = p.x; typeMenu.y = p.y; typeMenu.open() }
                        else if (modelData === "filetype") { fileTypeMenu.x = p.x; fileTypeMenu.y = p.y; fileTypeMenu.open() }
                        else if (modelData === "in") { inPop.x = p.x; inPop.y = p.y; inPop.open() }
                        else if (modelData === "person") { personPop.x = p.x; personPop.y = p.y; personPop.open() }
                        else if (modelData === "date") { datePop.x = p.x; datePop.y = p.y; datePop.open() }
                        else { morePop.x = p.x; morePop.y = p.y; morePop.open() }
                    }
                    onCleared: {
                        if (modelData === "type") root.kind = ""
                        else if (modelData === "in") root.inPlace = null
                        else if (modelData === "person") root.person = null
                        else if (modelData === "date") root.dateKey = ""
                        else if (modelData === "filetype") root.fileType = ""
                        else { root.mentions = false; root.attachment = false; root.hideBots = false }
                        root.run()
                    }
                }
            }
            Text {
                visible: root.hasFilters
                height: 24; verticalAlignment: Text.AlignVCenter
                text: qsTr("Clear all"); font.family: root.th.font; font.pixelSize: 14; color: root.th.textSecondary
                font.underline: cah.hovered
                HoverHandler { id: cah; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.clearFilters(true) }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Clear all")
            }
        }
        Rectangle { y: 40.7; x: -column.x; width: root.resultsWidth; height: root.th.tableBorder; color: root.th.pick("#EBEBEB", "#3D3D3D", "#000000") }
        // Files' Grid view / List view (Teams: 30.67 + 32 x 31.33 outline
        // buttons sharing a #D1D1D1 edge, radius 4 outside, 52.5 in from
        // the list's right; the chosen one's icon filled in brand colour).
        Row {
            visible: root.tab === "files"
            x: parent.width - 52.5 - width; y: 4.33
            Repeater {
                model: [{ key: "grid", label: qsTr("Grid view"), icon: "grid-20" }, { key: "list", label: qsTr("List view"), icon: "text-align-left-20" }]
                Item {
                    id: lb
                    required property var modelData
                    required property int index
                    readonly property bool on: root.fileLayout === modelData.key
                    width: index === 0 ? 30.67 : 32; height: 31.33
                    Rectangle {
                        id: hcFill2
                        // Rounded outside only: the inner corners hide under the clip.
                        x: lb.index === 0 ? 0 : -6; width: parent.width + 6; height: parent.height; radius: 4
                        color: lbh.hovered ? root.th.hover : "transparent"
                        border.width: 0.67; border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF")
                    }
                    clip: true
                    Rectangle { visible: lb.index === 1; width: root.th.tableBorder; height: parent.height; color: root.th.pick("#D1D1D1", "#666666", "#000000") }
                    FluentIcon {
                        anchors.centerIn: parent; size: 16
                        name: lb.modelData.icon + (lb.on ? "-filled" : "")
                        color: root.th.onFill(hcFill2, lb.on ? root.th.brandForeground1 : root.th.textStrong)
                    }
                    HoverHandler { id: lbh; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.setFileLayout(lb.modelData.key) }
                    ToolTip.visible: lbh.hovered; ToolTip.delay: 500; ToolTip.text: modelData.label
                    Accessible.role: Accessible.RadioButton
                    Accessible.name: modelData.label
                    Accessible.checked: on
                }
            }
        }
    }
    readonly property var fileTypeKeys: ["excel", "images", "loop", "onenote", "pdf", "powerpoint", "text", "word"]
    readonly property var fileTypeNames: ({ excel: "Excel", images: qsTr("Images"), loop: "Loop", onenote: "OneNote", pdf: "PDF", powerpoint: "PowerPoint", text: qsTr("Text file"), word: "Word" })
    function dateLabel() {
        switch (dateKey) {
        case "today": return qsTr("Today")
        case "yesterday": return qsTr("Yesterday")
        case "week": return qsTr("This week")
        case "month": return qsTr("This month")
        case "custom": return root.th.date(customFrom) + " - " + root.th.date(customTo)
        }
        return ""
    }
    RadioMenu {
        id: typeMenu
        items: [{ label: qsTr("Chat"), checked: root.kind === "chat" }, { label: qsTr("Channel"), checked: root.kind === "channel" }]
        onPicked: i => { close(); root.kind = i === 0 ? "chat" : "channel"; root.run() }
    }
    MenuPopup {
        id: fileTypeMenu
        perItemIcons: true
        items: root.fileTypeKeys.map(k => ({ label: root.fileTypeNames[k], icon: ({ excel: "ft-xlsx-20", images: "ft-photo-20", loop: "ft-loop-20", onenote: "ft-one-20", pdf: "ft-pdf-20", powerpoint: "ft-pptx-20", text: "ft-txt-20", word: "ft-docx-20" })[k] }))
        onPicked: i => { close(); root.fileType = root.fileTypeKeys[i]; root.run() }
    }
    // In ▾ (350 wide): "Filter by Group chats, Teams and Channels" and the
    // matches, grouped.
    Popup {
        id: inPop
        // (No meeting's people: a search filter; what is typed in it stays when a
        // meeting's masking tightens. TASK-0642.)
        property bool keepOnMasking: true
        width: 350; padding: 0
        height: 67 + Math.min(320, inList.contentHeight + (inList.count ? 8 : 0))
        onOpened: { inField.text = ""; inField.forceActiveFocus() }
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        readonly property var items: {
            try {
                const r = JSON.parse(Backends.chat.searchInJson || "{}")
                if (!inField.text.trim() || r.keyword !== inField.text.trim()) return []
                return (r.groups || []).reduce((a, g) => a.concat(g.items || []), [])
            } catch (e) { return [] }
        }
        Rectangle {
            x: 12.7; y: 16.7; width: parent.width - 25.4; height: 33.3; radius: 4
            color: root.th.pick("#F5F5F5", "#141414", "#000000")
            Rectangle { anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: inField.activeFocus ? 2 : root.th.tableBorder; color: inField.activeFocus ? root.th.brand : root.th.textSecondary }
            TextInput {
                id: inField
                x: 12; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter
                font.family: root.th.font; font.pixelSize: 14; color: root.th.text; clip: true
                onTextChanged: inTimer.restart()
                Keys.onEscapePressed: inPop.close()
                Text { visible: !inField.text; text: qsTr("Filter by Group chats, Teams and Channels"); font: inField.font; color: root.th.textSecondary }
                Accessible.role: Accessible.EditableText
                Accessible.name: qsTr("Filter by Group chats, Teams and Channels")
            }
            Timer { id: inTimer; interval: 250; onTriggered: Backends.chat.searchInSuggest(inField.text) }
        }
        ListView {
            id: inList
            x: 4; y: 58; width: parent.width - 8; height: parent.height - y - 4
            clip: true
            model: inPop.items
            delegate: Rectangle {
                id: hcFill3
                required property var modelData
                width: inList.width; height: 48; radius: 4
                color: ih.hovered ? root.th.pick("#F5F5F5", "#2E2E2E", "#1AEBFF") : "transparent"
                Avatar {
                    x: 12; anchors.verticalCenter: parent.verticalCenter; size: 32
                    name: hcFill3.modelData.kind === "chat" ? hcFill3.modelData.name : hcFill3.modelData.team || hcFill3.modelData.name
                    square: hcFill3.modelData.kind !== "chat"; squareRadius: 4
                    group: hcFill3.modelData.kind === "chat"
                    photoId: hcFill3.modelData.kind === "chat" ? "" : (hcFill3.modelData.group ? "team:" + hcFill3.modelData.group : "")
                }
                Column {
                    x: 56; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 64
                    Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: hcFill3.modelData.name; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFill3, root.th.text) }
                    Text { visible: !!hcFill3.modelData.team && hcFill3.modelData.kind === "channel"; width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: hcFill3.modelData.team || ""; font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(hcFill3, root.th.textSecondary) }
                }
                HoverHandler { id: ih; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { root.inPlace = { kind: hcFill3.modelData.kind, thread: hcFill3.modelData.thread, group: hcFill3.modelData.group, name: hcFill3.modelData.name }; inPop.close(); root.run() } }
                Accessible.role: Accessible.ListItem
                Accessible.name: modelData.name
            }
        }
    }
    // Person ▾ (350 wide): "Filter by person", With / From, Apply.
    Popup {
        id: personPop
        // (No meeting's people: a search filter; what is typed in it stays when a
        // meeting's masking tightens. TASK-0642.)
        property bool keepOnMasking: true
        width: 350; padding: 0
        height: 219 + (picked ? 0 : Math.min(240, people.length * 50))
        property var picked: null
        property bool from: false
        onOpened: { picked = root.person; from = !!(root.person && root.person.from); pField.text = ""; pField.forceActiveFocus() }
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        readonly property var people: { try { return pField.text.trim().length >= 2 ? JSON.parse(Backends.chat.peopleJson || "[]") : [] } catch (e) { return [] } }
        Rectangle {
            x: 12.7; y: 16.7; width: parent.width - 25.4; height: 33.3; radius: 4
            color: root.th.pick("#F5F5F5", "#141414", "#000000")
            Rectangle { anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: pField.activeFocus ? 2 : root.th.tableBorder; color: pField.activeFocus ? root.th.brand : root.th.textSecondary }
            Rectangle {
                id: pickedChip
                visible: !!personPop.picked
                x: 6; anchors.verticalCenter: parent.verticalCenter
                height: 24; radius: 4; width: pcText.implicitWidth + 36
                color: root.th.pick("#EBEBEB", "#3D3D3D", "#000000")
                Text { id: pcText; x: 8; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: personPop.picked ? personPop.picked.name : ""; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                FluentIcon { anchors.right: parent.right; anchors.rightMargin: 6; anchors.verticalCenter: parent.verticalCenter; name: "dismiss-20"; size: 12; color: root.th.textSecondary
                    TapHandler { onTapped: personPop.picked = null } }
            }
            TextInput {
                id: pField
                x: pickedChip.visible ? pickedChip.x + pickedChip.width + 6 : 12; width: parent.width - x - 12; anchors.verticalCenter: parent.verticalCenter
                font.family: root.th.font; font.pixelSize: 14; color: root.th.text; clip: true
                onTextChanged: Backends.chat.searchPeopleWithMe(text)
                Keys.onEscapePressed: personPop.close()
                Text { visible: !pField.text && !personPop.picked; text: qsTr("Filter by person"); font: pField.font; color: root.th.textSecondary }
                Accessible.role: Accessible.EditableText
                Accessible.name: qsTr("Filter by person")
            }
        }
        Column {
            visible: !personPop.picked && personPop.people.length > 0
            x: 4; y: 54; width: parent.width - 8
            Repeater {
                model: personPop.people.slice(0, 5)
                Rectangle {
                    id: hcFill4
                    required property var modelData
                    width: parent.width; height: 50; radius: 4
                    color: pph.hovered ? root.th.pick("#F5F5F5", "#2E2E2E", "#1AEBFF") : "transparent"
                    Avatar { x: 12; anchors.verticalCenter: parent.verticalCenter; size: 32; name: hcFill4.modelData.name || ""; photoId: hcFill4.modelData.mri || "" }
                    Column {
                        x: 56; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 64
                        Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: (root.isMe(hcFill4.modelData.mri) ? ("%1 " + qsTr("(You)", "autosuggest:k9m83y7y2")) : "%1").arg(hcFill4.modelData.name || ""); font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFill4, root.th.text) }
                        Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: hcFill4.modelData.mail || hcFill4.modelData.upn || ""; font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(hcFill4, root.th.textSecondary) }
                    }
                    HoverHandler { id: pph; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { personPop.picked = { name: hcFill4.modelData.name, mail: hcFill4.modelData.mail || hcFill4.modelData.upn || "", mri: hcFill4.modelData.mri || Mri.work(hcFill4.modelData.id || "") }; pField.text = "" } }
                }
            }
        }
        Column {
            y: personPop.picked || !personPop.people.length ? 62 : 62 + Math.min(240, personPop.people.length * 50)
            x: 12.7; spacing: 6
            Repeater {
                model: [{ label: qsTr("With"), hint: qsTr("Shows all results related to a person"), from: false }, { label: qsTr("From"), hint: qsTr("Shows results sent by a person"), from: true }]
                Item {
                    id: fromOption
                    required property var modelData
                    width: 320; height: 40
                    Rectangle {
                        y: 4; width: 16; height: 16; radius: 8; color: "transparent"; border.width: 1
                        border.color: personPop.from === fromOption.modelData.from ? root.th.brand : root.th.textSecondary
                        Rectangle { anchors.centerIn: parent; width: 10; height: 10; radius: 5; color: root.th.brand; visible: personPop.from === fromOption.modelData.from }
                    }
                    Text { x: 26; y: 0; textFormat: Text.PlainText; text: fromOption.modelData.label; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                    Text { x: 26; y: 20; textFormat: Text.PlainText; text: fromOption.modelData.hint; font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
                    TapHandler { onTapped: personPop.from = fromOption.modelData.from }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    Accessible.role: Accessible.RadioButton
                    Accessible.name: modelData.label
                    Accessible.checked: personPop.from === modelData.from
                }
            }
        }
        Rectangle {
            id: hcFill5
            anchors.right: parent.right; anchors.rightMargin: 12.7; anchors.bottom: parent.bottom; anchors.bottomMargin: 12.7
            width: 96; height: 32; radius: 4
            readonly property bool usable: !!personPop.picked
            color: usable ? (aph.hovered ? root.th.brandHover : root.th.brandFill) : root.th.pick("#F0F0F0", "#2E2E2E", "#000000")
            Text { anchors.centerIn: parent; text: qsTr("Apply"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill5, parent.usable ? "#FFFFFF" : root.th.pick("#BDBDBD", "#5C5C5C", "#3FF23F")) }
            HoverHandler { id: aph; cursorShape: parent.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
            TapHandler { enabled: parent.usable; onTapped: { root.person = Object.assign({}, personPop.picked, { from: personPop.from }); personPop.close(); root.run() } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Apply")
        }
    }
    // Date ▾ (302 wide): "Date", the four ranges, From / To, Clear and Apply.
    Popup {
        id: datePop
        width: 302; padding: 0; height: 372
        property bool fromSet: false
        property date fromDate: new Date()
        property date toDate: new Date()
        onAboutToShow: { fromSet = root.dateKey === "custom"; fromDate = fromSet ? root.customFrom : new Date(); toDate = fromSet ? root.customTo : new Date() }
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        Text { x: 16; y: 14; text: qsTr("Date"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text }
        Column {
            x: 1; y: 40; width: parent.width - 2
            Repeater {
                model: [{ k: "today", l: qsTr("Today") }, { k: "yesterday", l: qsTr("Yesterday") }, { k: "week", l: qsTr("This week") }, { k: "month", l: qsTr("This month") }]
                Rectangle {
                    id: hcFill6
                    required property var modelData
                    width: parent.width; height: 32
                    color: dh.hovered ? root.th.pick("#F5F5F5", "#2E2E2E", "#1AEBFF") : root.dateKey === modelData.k ? root.th.pick("#EBEBEB", "#383838", "#000000") : "transparent"
                    Text { x: 16; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: hcFill6.modelData.l; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFill6, root.th.text) }
                    HoverHandler { id: dh; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { root.dateKey = hcFill6.modelData.k; datePop.close(); root.run() } }
                    Accessible.role: Accessible.ListItem
                    Accessible.name: modelData.l
                }
            }
        }
        Rectangle { x: 1; y: 176; width: parent.width - 2; height: root.th.tableBorder; color: root.th.pick("#E0E0E0", "#3D3D3D", "#000000") }
        Text { x: 16; y: 190; text: qsTr("From"); font.family: root.th.font; font.pixelSize: 12; color: root.th.text }
        DatePickerField {
            x: 16; y: 210; width: parent.width - 32
            filled: true; format: "dddd, MMMM d, yyyy"; iconSize: 16; iconRight: 6
            empty: !datePop.fromSet; placeholder: qsTr("Select a date")
            date: datePop.fromDate; maxDate: datePop.toDate
            onPicked: d => { datePop.fromDate = d; datePop.fromSet = true }
        }
        Text { x: 16; y: 254; text: qsTr("To"); font.family: root.th.font; font.pixelSize: 12; color: root.th.text }
        DatePickerField {
            x: 16; y: 274; width: parent.width - 32
            filled: true; format: "dddd, MMMM d, yyyy"; iconSize: 16; iconRight: 6
            date: datePop.toDate; minDate: datePop.fromSet ? datePop.fromDate : new Date(1900, 0, 1); maxDate: new Date()
            onPicked: d => datePop.toDate = d
        }
        Rectangle {
            id: hcFill7
            x: parent.width - 16 - 96 - 8 - 54.7; y: 324; width: 54.7; height: 32; radius: 4
            readonly property bool usable: datePop.fromSet || !!root.dateKey
            color: usable && dch.hovered ? root.th.hover : "transparent"
            Text { anchors.centerIn: parent; text: qsTr("Clear"); font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFill7, parent.usable ? root.th.text : root.th.pick("#BDBDBD", "#5C5C5C", "#3FF23F")) }
            HoverHandler { id: dch; cursorShape: parent.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
            TapHandler { enabled: parent.usable; onTapped: { datePop.fromSet = false; if (root.dateKey) { root.dateKey = ""; datePop.close(); root.run() } } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Clear")
        }
        Rectangle {
            id: hcFill8
            x: parent.width - 16 - 96; y: 324; width: 96; height: 32; radius: 4
            readonly property bool usable: datePop.fromSet
            color: usable ? (dah.hovered ? root.th.brandHover : root.th.brandFill) : root.th.pick("#F0F0F0", "#2E2E2E", "#000000")
            Text { anchors.centerIn: parent; text: qsTr("Apply"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill8, parent.usable ? "#FFFFFF" : root.th.pick("#BDBDBD", "#5C5C5C", "#3FF23F")) }
            HoverHandler { id: dah; cursorShape: parent.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
            TapHandler { enabled: parent.usable; onTapped: { root.customFrom = datePop.fromDate; root.customTo = datePop.toDate; root.dateKey = "custom"; datePop.close(); root.run() } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Apply")
        }
    }
    // More ▾ (398 x 202): "More filters": @mentions me, Has attachment, Hide
    // apps & bots; Clear and Apply.
    Popup {
        id: morePop
        width: 398; height: 202; padding: 0
        property bool m: false
        property bool a: false
        property bool b: false
        onAboutToShow: { m = root.mentions; a = root.attachment; b = root.hideBots }
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        Text { x: 20; y: 18; text: qsTr("More filters"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text }
        component Check: Item {
            id: ck
            property string label
            property bool checked
            signal toggled()
            width: 170; height: 32
            Rectangle {
                id: hcFill9
                anchors.verticalCenter: parent.verticalCenter
                width: 16; height: 16; radius: 2
                color: ck.checked ? root.th.brand : "transparent"; border.width: 1; border.color: ck.checked ? root.th.brand : root.th.textSecondary
                FluentIcon { anchors.centerIn: parent; visible: ck.checked; name: "checkmark-12"; size: 12; color: root.th.onFill(hcFill9, "#FFFFFF") }
            }
            Text { x: 26; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: ck.label; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
            TapHandler { onTapped: ck.toggled() }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            Accessible.role: Accessible.CheckBox
            Accessible.name: ck.label
            Accessible.checked: ck.checked
        }
        Grid {
            x: 20; y: 54; columns: 2; columnSpacing: 20; rowSpacing: 0
            Check { label: qsTr("@mentions me"); checked: morePop.m; onToggled: morePop.m = !morePop.m }
            Check { label: qsTr("Has attachment"); checked: morePop.a; onToggled: morePop.a = !morePop.a }
            Check { label: qsTr("Hide apps & bots"); checked: morePop.b; onToggled: morePop.b = !morePop.b }
        }
        Rectangle {
            id: hcFill10
            x: parent.width - 20 - 96 - 8 - 60; y: 150; width: 60; height: 32; radius: 4
            color: mch.hovered ? root.th.hover : "transparent"
            Text { anchors.centerIn: parent; text: qsTr("Clear"); font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFill10, root.th.text) }
            HoverHandler { id: mch; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { morePop.m = false; morePop.a = false; morePop.b = false } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Clear")
        }
        Rectangle {
            id: hcFill11
            x: parent.width - 20 - 96; y: 150; width: 96; height: 32; radius: 4
            color: mah.hovered ? root.th.brandHover : root.th.brandFill
            Text { anchors.centerIn: parent; text: qsTr("Apply"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill11, "#FFFFFF") }
            HoverHandler { id: mah; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { root.mentions = morePop.m; root.attachment = morePop.a; root.hideBots = morePop.b; morePop.close(); root.run() } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Apply")
        }
    }

    // The results.
    // Teams' file grid (760, centred past a 62 margin and the same 112
    // padding, then 54 left) starts at width / 2 - 323: 34 right of the list.
    readonly property real gridShift: fileGrid ? Math.max(0, Math.min(34, resultsWidth - column.x - column.width - 16)) : 0
    Item {
        id: column
        // Teams' 816 column (TASK-0671): the cards start at 141 at 984,
        // Files' at 143; All's are 778 wide, the other tabs' 760.
        x: root.col.x
        width: root.col.width
        y: filterRow.visible ? 101.7 : 61.4; height: root.height - y
    }
    // Messages without apps' and bots' (Hide apps & bots: the service
    // leaves them out of the page it sends; this keeps any it missed off).
    function visibleMessages(hits) { return hideBots ? (hits || []).filter(h => !String(h.sender_mri || "").startsWith("28:")) : (hits || []) }
    // What the list shows: [{t: "heading"|"message"|"chat"|"channel"|"file"|"person"|"event"|"image-row"|"more"|"none"|"feedback"|"carousel", …}].
    readonly property var rows: {
        const out = []
        if (!page) return out
        const msgs = visibleMessages(page.messages ? page.messages.hits : [])
        const heading = (title, feedbackToo) => out.push({ t: "heading", title: title, feedback: feedbackToo })
        if (tab === "all") {
            // Teams 26334 (TASK-0671): "Send feedback" on a row of its own,
            // then the sections in Teams' order, whatever order the service
            // sends; People, Group chats and Channels as carousels.
            let first = true
            const more = (label, t) => out.push({ t: "more", label: label, tab: t })
            const carousel = (kind, title, items) => out.push({ t: "carousel", kind: kind, title: title, first: first,
                                                                 items: items.slice(0, SearchLayout.CAROUSELS[kind].max) })
            for (const s of SearchLayout.ALL_ORDER) {
                if (first && out.length === 0) out.push({ t: "feedback" })
                const before = out.length
                if (s === "people" && page.people.length) { carousel("people", qsTr("People"), page.people); more(qsTr("More people"), "people") }
                else if (s === "messages" && msgs.length) { heading(qsTr("Messages"), false); for (const h of msgs.slice(0, 5)) out.push({ t: "message", h: h }); more(qsTr("More messages"), "messages") }
                else if (s === "groupchats" && page.chats.length) { carousel("groupchats", qsTr("Group chats"), page.chats); more(qsTr("More group chats"), "groupchats") }
                else if (s === "channels" && page.channels.length) { carousel("channels", qsTr("Channels"), page.channels); more(qsTr("More channels"), "channels") }
                else if (s === "files" && page.files && page.files.hits.length) { heading(qsTr("Files"), false); for (const f of page.files.hits.slice(0, 3)) out.push({ t: "file", h: f }); more(qsTr("More files"), "files") }
                else if (s === "meetings" && page.events.length) { heading(qsTr("Meetings"), false); for (const e of page.events.slice(0, 5)) out.push({ t: "event", e: e }); more(qsTr("More meetings"), "meetings") }
                if (out.length > before) first = false
            }
            if (first) out.length = 0   // no section: no feedback row either
        } else if (tab === "messages") {
            if (msgs.length) heading(qsTr("Top results"), true)
            for (const h of msgs) out.push({ t: "message", h: h })
        } else if (tab === "files" && fileGrid) {
            const hits = page.files ? page.files.hits : []
            if (hits.length) out.push({ t: "grid-heading" })
            for (let i = 0; i < hits.length; i += 3) out.push({ t: "file-grid", items: hits.slice(i, i + 3) })
        } else if (tab === "files") {
            if (page.files && page.files.hits.length) heading("", true)
            for (const f of page.files ? page.files.hits : []) out.push({ t: "file", h: f })
        } else if (tab === "people") {
            if (page.people.length) heading("", true)
            for (const p of page.people) out.push({ t: "person", p: p })
        } else if (tab === "channels") {
            if (page.channels.length) heading("", true)
            for (const c of page.channels) out.push({ t: "channel", c: c })
        } else if (tab === "groupchats") {
            if (page.chats.length) heading("", true)
            for (const c of page.chats) out.push({ t: "chat", c: c })
        } else if (tab === "meetings") {
            if (page.events.length) heading("", true)
            for (const e of page.events) out.push({ t: "event", e: e })
        } else if (tab === "communities") {
            const cs = page.communities || []
            if (cs.length) heading("", true)
            for (const c of cs) out.push({ t: "community", c: c })
        } else if (tab === "images") {
            const imgs = page.images ? page.images.hits : []
            if (imgs.length) heading("", true)
            for (let i = 0; i < imgs.length; i += 4) out.push({ t: "image-row", items: imgs.slice(i, i + 4) })
        }
        if (!out.length && result && !result.loading) out.push({ t: "none" })
        return out
    }

    ListView {
        id: list
        x: column.x - 16; width: column.width + 32 + root.gridShift
        y: column.y; height: column.height
        clip: true
        spacing: 0
        model: root.rows
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        onContentYChanged: if (contentY + height > contentHeight - 300) root.more()
        header: Item { width: 1; height: 20 }
        footer: Item {
            width: list.width; height: root.result && root.result.loading ? 60 : 24
            BusyIndicator { anchors.centerIn: parent; width: 28; height: 28; running: !!root.result && root.result.loading; visible: running }
        }
        delegate: ResultRow {
            id: rowLoader
            width: list.width
            sourceComponent: ({ heading: headingRow, message: messageCard, chat: chatCard, channel: channelCard, file: fileCard, person: personCard,
                                event: eventCard, more: moreLink, none: noneRow, feedback: feedbackRow, "image-row": imageRow,
                                "grid-heading": gridHeading, "file-grid": fileGridRow, community: communityCard })[rowLoader.modelData.t] || null
            // All's People, Group chats and Channels (SearchCarousel.qml).
            Component.onCompleted: if (rowLoader.modelData.t === "carousel") setSource("SearchCarousel.qml", { row: rowLoader.modelData, view: root })
        }
    }

    Rectangle {
        id: copilotPane
        visible: root.copilotOpen && !root.preview
        anchors { top: parent.top; bottom: parent.bottom; right: parent.right }
        width: root.previewWidth
        color: root.th.surface
        Rectangle { width: root.th.tableBorder; height: parent.height; color: root.th.divider }
        Item {
            id: copilotHead
            width: parent.width; height: 60.7
            FluentIcon { x: 26.7; anchors.verticalCenter: parent.verticalCenter; size: 20; name: "copilot-color-48"; color: root.th.text }
            Text {
                x: 50; anchors.verticalCenter: parent.verticalCenter
                text: qsTr("Copilot")
                font.family: root.th.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: root.th.text
                Accessible.role: Accessible.Heading; Accessible.name: text
            }
            BarButton {
                x: parent.width - 51; anchors.verticalCenter: parent.verticalCenter; width: 32; height: 31.3
                icon: "dismiss-20"; tip: qsTr("Close")
                onClicked: root.copilotOpen = false
                Accessible.name: qsTr("Close")
            }
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.th.tableBorder; color: root.th.divider }
        }
        BusyIndicator { anchors.centerIn: parent; running: copilotPane.visible && !root.copilotLaunch; visible: running }
        Loader {
            id: copilotHost
            anchors { top: copilotHead.bottom; left: parent.left; leftMargin: 0.67; right: parent.right; bottom: parent.bottom }
            active: root.copilotOpen && !!root.copilotLaunch
            sourceComponent: WebApp {
                showHeader: false; teamsHost: true; deepNaa: true
                appName: "Copilot"; appId: "b5abf2ae-c16b-4310-8f8a-d3bcdb52f162"
                frameContext: "sidePanel"
                ssr: true
                runtimeSupports: ({ appPerformanceMetrics: {}, copilot: { eligibility: {} }, mouseRelay: {} })
                hostContext: root.copilotLaunch.context
                home: root.copilotLaunch.url
                onHostEvent: (name, json) => {
                    if (name === "ChatReady") { root.sendCopilotContext(); if (root.copilotReady) root.sendCopilotPrompt() }
                    else if (name === "success") { root.copilotReady = true; root.sendCopilotPrompt() }
                }
            }
        }
    }
    SearchPreview {
        id: previewPane
        visible: !!root.preview
        anchors { top: parent.top; bottom: parent.bottom; right: parent.right }
        width: root.previewWidth
        hit: root.preview
        terms: root.terms
        place: root.preview ? root.channelOf(root.preview.thread) : null
        chatName: root.preview ? (String(root.preview.thread).startsWith("48:") ? qsTr("%1 (You)", "messaging:kdq26mx1z").arg(Backends.core.userName) : root.chatName(root.preview.thread) || root.preview.sender_name || "") : ""
        onClosed: root.preview = null
        onGoTo: { const h = root.preview; root.preview = null; root.openHit(h) }
        onPopOut: {
            const h = root.preview
            const ch = root.channelOf(h.thread)
            root.openChatWindow(h.thread, ch ? ch.channel.name : root.chatName(h.thread))
        }
    }

    // Send feedback 👍 👎 (14 px #616161; the thumbs 16, 8 apart).
    component FeedbackThumbs: Row {
        property int textSize: 14
        spacing: 8
        Text { height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Send feedback"); font.family: root.th.font; font.pixelSize: parent.textSize; color: root.th.textSecondary }
        Repeater {
            model: [{ icon: "thumb-like-20", name: qsTr("This was helpful"), kind: "compliment" }, { icon: "thumb-dislike-20", name: qsTr("Didn't help"), kind: "problem" }]
            Item {
                id: thumbItem
                required property var modelData
                width: 16; height: 20
                FluentIcon { y: 2; size: 16; name: thumbItem.modelData.icon; color: tth.hovered ? root.th.brand : root.th.textStrong }
                HoverHandler { id: tth; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.feedback(thumbItem.modelData.kind) }
                Accessible.role: Accessible.Button
                Accessible.name: modelData.name
            }
        }
    }
    // A white card (radius 8, Fluent shadow 2).
    // Teams 26334's cards on its search page: white; #292929 on the #1F1F1F
    // page in Dark (sampled 2026-12-21, TASK-0671); black in High contrast.
    readonly property color cardFill: th.pick("#FFFFFF", "#292929", "#000000")
    component Card: FluentSurface {
        objectName: "search-card"
        x: 16; width: list.width - 32
        depth: 2; radius: 8; color: root.cardFill
    }
    // A 32 px icon button (Copy link, Open chat in new window, Reply).
    component CardAction: Rectangle {
        id: ca
        property string icon
        property string label
        signal clicked()
        width: 32; height: 31.3; radius: 4
        color: cah2.hovered ? root.th.hover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: ca.icon; size: 18; color: root.th.onFill(ca, root.th.textStrong) }
        HoverHandler { id: cah2; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: ca.clicked() }
        ToolTip.visible: cah2.hovered; ToolTip.delay: 500; ToolTip.text: ca.label
        Accessible.role: Accessible.Button
        Accessible.name: ca.label
    }

    // A result row: the card its kind names (the Components below), which
    // reads the row through `row`.
    component ResultRow: Loader {
        required property var modelData
        readonly property var row: modelData
    }

    Component {
        id: headingRow
        Item {
            id: headingItem
            // (Its row, from the ResultRow that loads it.)
            readonly property var row: (parent as ResultRow)?.row ?? ({})
            // 28 (20 + 8): the cards, or a tab's results, right under it
            // (Teams 26334, TASK-0671).
            height: 28
            Text {
                visible: !!headingItem.row.title
                x: 16; y: 0; height: 20
                textFormat: Text.PlainText
                text: headingItem.row.title; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Bold; color: root.th.text
                Accessible.role: Accessible.Heading
            }
            FeedbackThumbs { visible: headingItem.row.feedback; anchors.right: parent.right; anchors.rightMargin: 16 }
        }
    }
    Component {
        id: moreLink
        Item {
            id: moreItem
            // (Its row, from the ResultRow that loads it.)
            readonly property var row: (parent as ResultRow)?.row ?? ({})
            // "More …" 16 under the last card; the next heading 48 under it.
            height: 48
            Text {
                x: 16; y: 0
                textFormat: Text.PlainText
                text: moreItem.row.label; font.family: root.th.font; font.pixelSize: 14; color: root.th.brandLink
                font.underline: mlh.hovered
                HoverHandler { id: mlh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.setTab(moreItem.row.tab) }
                Accessible.role: Accessible.Link
                Accessible.name: moreItem.row.label
            }
        }
    }
    // "Send feedback 👍 👎" on a row of its own above All's first section
    // (Teams 26334, TASK-0671): 28, the first heading right under it.
    Component {
        id: feedbackRow
        Item {
            height: 28
            FeedbackThumbs { anchors.right: parent.right; anchors.rightMargin: 16 }
        }
    }
    Component {
        id: noneRow
        Item {
            height: 420
            Image { anchors.horizontalCenter: parent.horizontalCenter; y: 40; width: 220; height: 220; sourceSize: Qt.size(440, 440); source: "../assets/illustrations/search-exclamation-l-standard.svg" }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter; y: 270; width: 300
                horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
                textFormat: Text.PlainText
                text: root.result && root.result.error ? qsTr("Something went wrong") : qsTr("We couldn't find any results for '%1'").arg(root.query)
                font.family: root.th.font; font.pixelSize: 18; font.weight: Font.Bold; color: root.th.text
            }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter; y: 340; width: 360
                horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap
                textFormat: Text.PlainText
                text: root.result && root.result.error ? root.result.error : qsTr("Check for spelling or try searching for another term")
                font.family: root.th.font; font.pixelSize: 14; color: root.th.textSecondary
            }
        }
    }
    // A message (Teams' search card, 116 tall for a line of text).
    Component {
        id: messageCard
        Item {
            id: mc
            // (Its row, from the ResultRow that loads it.)
            readonly property var row: (parent as ResultRow)?.row ?? ({})
            readonly property var h: row.h
            readonly property var place: root.channelOf(h.thread)
            readonly property bool notes: String(h.thread).startsWith("48:")
            readonly property bool posted: !!place && (!h.parent_id || h.parent_id === h.id)
            height: card.height + 16
            HoverHandler { id: mch2 }
            Card {
                id: card
                height: 80 + mtext.height
                color: root.preview && root.preview.id === mc.h.id ? root.th.pick("#FAFAFA", "#2E2E2E", "#000000") : root.cardFill
                // Its place.
                Avatar {
                    x: 20; y: 16; size: 20
                    name: mc.place ? mc.place.team.name : mc.notes ? Backends.core.userName : (root.chatName(mc.h.thread) || mc.h.sender_name || "")
                    square: !!mc.place; squareRadius: 4
                    photoId: mc.place ? "team:" + mc.place.team.id : mc.notes ? (Backends.core.userMri || "") : ""
                    group: !mc.place && !mc.notes && String(mc.h.thread).indexOf("@thread") > 0
                }
                Text {
                    x: 52; y: 17; width: parent.width - 52 - 16 - (mch2.hovered ? 220 : 0); height: 17.1
                    textFormat: Text.StyledText; elide: Text.ElideRight
                    text: mc.place ? root.bold(mc.place.team.name) + " &nbsp;›&nbsp; " + root.bold(mc.place.channel.name)
                        : mc.notes ? qsTr("%1 (You)", "messaging:kdq26mx1z").arg(root.th.esc(Backends.core.userName)) : root.bold(root.chatName(mc.h.thread) || mc.h.sender_name || "")
                    font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary
                }
                Row {
                    visible: mch2.hovered
                    anchors.right: parent.right; anchors.rightMargin: 16; y: 10
                    spacing: 6
                    FeedbackThumbs { textSize: 12; anchors.verticalCenter: parent.verticalCenter }
                    Rectangle { width: 1; height: 14; anchors.verticalCenter: parent.verticalCenter; color: root.th.stroke }
                    CardAction { icon: mc.place ? "chat-20" : "arrow-reply-20"; label: mc.place ? qsTr("Reply in thread") : qsTr("Reply to this message"); onClicked: root.preview = mc.h }
                    CardAction {
                        icon: "open-window-20"; label: qsTr("Open chat in new window")
                        onClicked: root.openChatWindow(mc.h.thread, mc.place ? mc.place.channel.name : root.chatName(mc.h.thread))
                    }
                }
                Rectangle { x: 16; y: 52; width: parent.width - 32; height: root.th.tableBorder; color: root.th.pick("#E0E0E0", "#3D3D3D", "#000000") }
                Avatar {
                    x: 16; y: 56
                    size: 28
                    name: mc.h.sender_name || ""
                    photoId: mc.h.sender_mri || ""
                    presence: root.presenceOf(mc.h.sender_mri)
                }
                Text {
                    id: who
                    x: 52; y: 56; height: 20
                    textFormat: Text.StyledText
                    text: (root.isMe(mc.h.sender_mri) ? ("%1 " + qsTr("(You)", "autosuggest:k9m83y7y2")) : "%1").arg(root.bold(mc.h.sender_name || ""))
                    font.family: root.th.font; font.pixelSize: 14; color: root.th.textSecondary
                }
                Text { x: who.x + who.implicitWidth + 12; y: 57.4; textFormat: Text.PlainText; text: root.when(mc.h.time); font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
                Text {
                    id: mtext
                    x: 52; y: 80; width: parent.width - 52 - 16
                    textFormat: Text.RichText; wrapMode: Text.Wrap; maximumLineCount: 3; elide: Text.ElideRight
                    text: root.marked(mc.h.text || "")
                    lineHeight: 20; lineHeightMode: Text.FixedHeight
                    font.family: root.th.font; font.pixelSize: 14; color: root.th.text
                }
                TapHandler { onTapped: root.preview = mc.h }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
            }
            Accessible.role: Accessible.ListItem
            Accessible.name: qsTr("Message from %1.").arg(h.sender_name || "") + " " + (h.text || "")
        }
    }
    // A group chat row (Group chats tab: 70.6 tall).
    Component {
        id: chatCard
        Item {
            id: chatCardItem
            // (Its row, from the ResultRow that loads it.)
            readonly property var row: (parent as ResultRow)?.row ?? ({})
            readonly property var c: row.c
            height: 70.6 + 16
            Card {
                height: 70.6
                Avatar { x: 16; y: 16; size: 32; name: chatCardItem.c.name; group: true; meeting: String(chatCardItem.c.thread).indexOf("meeting_") >= 0 }
                Text { x: 60; y: 15; width: parent.width - 60 - 120; elide: Text.ElideRight; textFormat: Text.StyledText; text: root.bold(chatCardItem.c.name); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                Text { x: 60; y: 38.3; width: parent.width - 60 - 120; elide: Text.ElideRight; textFormat: Text.PlainText; text: root.membersLine(chatCardItem.c); font.family: root.th.font; font.pixelSize: 12; color: root.th.text }
                Text { anchors.right: parent.right; anchors.rightMargin: 17; y: 16; textFormat: Text.PlainText; text: root.chatDate(chatCardItem.c.last_message); font.family: root.th.font; font.pixelSize: 12; color: root.th.textStrong }
                TapHandler { onTapped: root.openChat(chatCardItem.c.thread, chatCardItem.c.name, "", []) }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
            }
            Accessible.role: Accessible.ListItem
            Accessible.name: qsTr("Group chat %1").arg(c.name)
        }
    }
    function teamGroupOf(thread) {
        const t = teams.find(t => t.id === thread || (t.channels || []).some(c => c.id === thread))
        return t && t.group_id ? "team:" + t.group_id : t ? "team:" + t.id : ""
    }
    function membersLine(c) {
        const others = (c.members || []).filter(n => n !== Backends.core.userName)
        if (!others.length) return qsTr("You")
        const first = others.map(n => n.split(" ")[0])
        // Teams' groupChatContext_mf for one or two others (its =1 and =2 forms).
        if (first.length <= 2) return qsTr("You, %1, %2%3", "search:kbs4wjktu_mf", first.length).arg(first[0]).arg(first[1] || "").arg("")
        return qsTr("You, %1 and %2").arg(first.slice(0, -1).join(", ")).arg(first[first.length - 1])
    }
    // A channel row (Channels tab: 64 tall).
    // A Viva Engage community (Teams' Communities tab; the service's
    // CommunitySearchTeams). Measured on winpc 2026-11-16 ("OST Test
    // Community"): a 60 px card (search-card, radius 8, shadow 2, padding
    // 12) with one 36 px row: the community's picture (32, square, radius
    // 4; without one Fluent's colourful initials by name, as "OC" on
    // #EFC4AD) at 18, 14 and its name 14/20 at 62, centred, the matched
    // words bold. No second line. It opens in Viva Engage on the web.
    Component {
        id: communityCard
        Item {
            id: communityCardItem
            // (Its row, from the ResultRow that loads it.)
            readonly property var row: (parent as ResultRow)?.row ?? ({})
            readonly property var c: row.c
            height: 60 + 16
            Card {
                height: 60
                Avatar {
                    x: 18; y: 14; size: 32; square: true; squareRadius: 4
                    colorful: true
                    name: communityCardItem.c.name
                    visible: !communityCardItem.c.avatar
                }
                Image {
                    visible: !!communityCardItem.c.avatar
                    x: 18; y: 14; width: 32; height: 32
                    source: { Backends.core.emoticonsVersion; const a = communityCardItem.c.avatar; return a ? Backends.core.cardImage(a.replace("{width}", "64").replace("{height}", "64")) : "" }
                    fillMode: Image.PreserveAspectCrop
                    RoundedCorners { anchors.fill: parent; radius: 4; background: root.th.surface }
                }
                Text { x: 62; y: 20; width: parent.width - 80; elide: Text.ElideRight; textFormat: Text.StyledText; text: root.bold(communityCardItem.c.name); lineHeight: 20; lineHeightMode: Text.FixedHeight; font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                TapHandler { onTapped: Backends.core.openExternal("https://web.yammer.com/main/groups/" + encodeURIComponent(communityCardItem.c.id)) }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
            }
            Accessible.role: Accessible.ListItem
            Accessible.name: c.name + " community"
        }
    }
    Component {
        id: channelCard
        Item {
            id: channelCardItem
            // (Its row, from the ResultRow that loads it.)
            readonly property var row: (parent as ResultRow)?.row ?? ({})
            readonly property var c: row.c
            height: 64 + 16
            HoverHandler { id: chh }
            Card {
                height: 64
                Avatar { x: 16; y: 16; size: 32; square: true; squareRadius: 4; name: channelCardItem.c.team || channelCardItem.c.name; photoId: channelCardItem.c.group ? "team:" + channelCardItem.c.group : root.teamGroupOf(channelCardItem.c.thread) }
                Text { x: 60; y: 11.3; width: parent.width - 60 - 90; elide: Text.ElideRight; textFormat: Text.StyledText; text: root.bold(channelCardItem.c.name); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                Text { x: 60; y: 32; width: parent.width - 60 - 90; elide: Text.ElideRight; textFormat: Text.PlainText; text: channelCardItem.c.team; font.family: root.th.font; font.pixelSize: 12; color: root.th.text }
                Row {
                    visible: chh.hovered
                    anchors.right: parent.right; anchors.rightMargin: 16; anchors.verticalCenter: parent.verticalCenter
                    CardAction { icon: "link-20"; label: qsTr("Copy link"); onClicked: Backends.core.copyText("https://teams.microsoft.com/l/channel/" + encodeURIComponent(channelCardItem.c.thread) + "/" + encodeURIComponent(channelCardItem.c.name) + "?groupId=" + channelCardItem.c.group) }
                    CardAction { icon: "open-window-20"; label: qsTr("Open chat in new window"); onClicked: root.openChatWindow(channelCardItem.c.thread, channelCardItem.c.name) }
                }
                TapHandler { onTapped: root.openChannel(channelCardItem.c.thread, channelCardItem.c.name, "", "", []) }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
            }
            Accessible.role: Accessible.ListItem
            Accessible.name: qsTr("%1 channel in %2 team. Press enter to select the card.").arg(c.name).arg(c.team)
        }
    }
    // All: group chats and channels side by side (294 x 82, 8 apart).
    // A file (Files tab, measured on winpc 2026-11-11): 760 wide, padding
    // 16; the 32 px type icon at 16, 20; at 60 the name (14/20, terms
    // bold) at 16, the place at 42, "Shared by OST Test 1 6 days ago" at 62
    // (both 12/16 #616161) and the summary (14/20 #424242, two lines) at 84.
    Component {
        id: fileCard
        Item {
            id: fileCardItem
            // (Its row, from the ResultRow that loads it.)
            readonly property var row: (parent as ResultRow)?.row ?? ({})
            readonly property var f: row.h
            height: card2.height + 16
            HoverHandler { id: fh2 }
            Card {
                id: card2
                height: fcol.height + 32
                FluentIcon { x: 16; y: 20; size: 32; name: root.fileIcon(fileCardItem.f.file_type, fileCardItem.f.file_name) }
                Column {
                    id: fcol
                    x: 60; y: 16; width: parent.width - 60 - 56
                    Item {
                        width: parent.width; height: 26
                        Text { y: -0.67; width: parent.width; height: 20; elide: Text.ElideRight; textFormat: Text.StyledText; text: root.bold(fileCardItem.f.file_name); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                    }
                    PlaceLine { visible: segments.length > 0; segments: root.filePlace(fileCardItem.f); height: 20 }
                    Item {
                        visible: !!lineText.text
                        width: parent.width; height: 22
                        Text { id: lineText; width: parent.width; height: 16; elide: Text.ElideRight; textFormat: Text.PlainText; text: root.fileLine(fileCardItem.f); font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
                    }
                    Text {
                        visible: !!fileCardItem.f.text
                        width: parent.width; wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
                        lineHeight: 20; lineHeightMode: Text.FixedHeight
                        textFormat: Text.RichText; text: root.marked(fileCardItem.f.text)
                        font.family: root.th.font; font.pixelSize: 14; color: root.th.textStrong
                    }
                }
                CardAction {
                    visible: fh2.hovered
                    anchors.right: parent.right; anchors.rightMargin: 16; y: 12
                    icon: "link-20"; label: qsTr("Copy link")
                    onClicked: Backends.core.copyText(fileCardItem.f.url)
                }
                TapHandler { onTapped: Backends.files.openFile(fileCardItem.f.url, fileCardItem.f.file_name, "") }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
            }
            Accessible.role: Accessible.ListItem
            Accessible.name: f.file_name
        }
    }
    // Teams' "Shared by OST Test 1 6 days ago" (or Created / Modified by;
    // just the author when that's all there is).
    function fileLine(f) {
        if (!f.file_action) return f.file_by || ""
        return f.file_action + " " + f.file_by + (f.file_when ? " " + ago(f.file_when) : "")
    }
    // The grid's "OST T." (the first word and the second's initial).
    function gridName(n) { const p = String(n || "").split(" "); return p[0] + " " + (p[1] ? p[1][0] + "." : "") }
    // Where a file is, as Teams' place line shows it: team › channel.
    // The team is the channel file's team (ChannelGroupId), else the joined
    // team whose site (or a channel's own site) is the file's, else the
    // site address's name; the channel is the first folder under the
    // library in the file's address, else "Shared Documents". A file never
    // opened (no Path) has no place.
    function filePlace(f) {
        if (!f || f.file_unredeemed) return []
        const teams = Backends.chat.teamsJson ? JSON.parse(Backends.chat.teamsJson) : []
        const site = String(f.file_site || "").toLowerCase()
        let t = f.file_group_id ? teams.find(t => t.id === f.file_group_id) : null
        if (!t && site) t = teams.find(t => String(t.site_url || "").toLowerCase() === site || (t.channels || []).some(c => String(c.site_url || "").toLowerCase() === site))
        const team = t ? t.name : String(f.file_site || "").split("/")[4]
        if (!team) return []
        let url = ""
        try { url = decodeURI(f.file_url || "") } catch (e) { url = "" }
        const m = url.match(/^https:\/\/[^\/]+\/[^\/]+\/(:w:\/|:v:\/)?(r\/)?([^\/]+)\/([^\/]+)\/([^\/]+)\/([^\/]+)/)
        return [team, (m && m[5]) || qsTr("Shared Documents")]
    }
    // Teams' place line: the parts (12/16 #616161, capitalized) between
    // 8 px chevrons 8 apart, all within 320; parts too long share the room.
    component PlaceLine: Row {
        id: pl
        property var segments: []
        spacing: 8
        FontMetrics { id: plm; font.family: root.th.font; font.pixelSize: 12; font.capitalization: Font.Capitalize }
        readonly property var widths: {
            const natural = segments.map(t => Math.ceil(plm.advanceWidth(t)))
            let room = 320 - 16 * Math.max(0, segments.length - 1)
            const out = natural.slice()
            const order = natural.map((w, i) => i).sort((a, b) => natural[a] - natural[b])
            let left = order.length
            for (const i of order) { const share = room / left; out[i] = Math.min(natural[i], share); room -= out[i]; left-- }
            return out
        }
        Repeater {
            model: pl.segments
            Row {
                id: placeStep
                required property string modelData
                required property int index
                spacing: 8
                FluentIcon { visible: placeStep.index > 0; y: 4; size: 8; name: "chevron-right-20"; color: root.th.textSecondary }
                Text {
                    width: pl.widths[placeStep.index] || 0; height: 16; elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: placeStep.modelData; font.family: root.th.font; font.pixelSize: 12; font.capitalization: Font.Capitalize; color: root.th.textSecondary
                }
            }
        }
    }
    function ago(iso) {
        const d = new Date(iso), days = Math.round((dayStart(new Date()) - dayStart(d)) / 86400000)
        return days <= 0 ? qsTr("today") : days === 1 ? qsTr("yesterday") : days < 30 ? qsTr("%1 days ago").arg(days) : root.th.date(d)
    }
    function fileIcon(type, name) {
        const t = String(type || String(name || "").split(".").pop()).toLowerCase()
        const kind = t === "doc" || t === "docx" ? "docx" : t === "xls" || t === "xlsx" ? "xlsx" : t === "ppt" || t === "pptx" ? "pptx"
                   : t === "pdf" ? "pdf" : t === "one" || t === "onetoc2" ? "one" : t === "loop" || t === "fluid" ? "loop"
                   : t === "txt" ? "txt" : ["png", "jpg", "jpeg", "gif", "bmp", "webp"].indexOf(t) >= 0 ? "photo"
                   : ["mp4", "mov", "wmv", "avi", "mkv", "webm", "m4v"].indexOf(t) >= 0 ? "video" : "genericfile"
        return "ft-" + kind + "-32"
    }
    // A person.
    Component {
        id: personCard
        Item {
            id: personCardItem
            // (Its row, from the ResultRow that loads it.)
            readonly property var row: (parent as ResultRow)?.row ?? ({})
            readonly property var p: row.p
            height: 64 + 16
            Card {
                height: 64
                // Teams: hovering the picture opens the person's card.
                Avatar { x: 16; y: 16; size: 32; name: personCardItem.p.name; photoId: personCardItem.p.mri; presence: root.presenceOf(personCardItem.p.mri); opensProfile: true }
                Text { x: 60; y: 11.3; width: parent.width - 76; elide: Text.ElideRight; textFormat: Text.StyledText; text: (root.isMe(personCardItem.p.mri) ? ("%1 " + qsTr("(You)", "autosuggest:k9m83y7y2")) : "%1").arg(root.bold(personCardItem.p.name)); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                Text { x: 60; y: 32; width: parent.width - 76; elide: Text.ElideRight; textFormat: Text.PlainText; text: [personCardItem.p.title, personCardItem.p.department, personCardItem.p.mail].filter(x => !!x).join(" · "); font.family: root.th.font; font.pixelSize: 12; color: root.th.text }
                TapHandler { onTapped: root.openPerson(personCardItem.p.mri, personCardItem.p.name) }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
            }
            Accessible.role: Accessible.ListItem
            Accessible.name: p.name
        }
    }
    // A meeting (75.3 tall): the date box, subject, times, Chat or Edit.
    Component {
        id: eventCard
        Item {
            id: eventCardItem
            // (Its row, from the ResultRow that loads it.)
            readonly property var row: (parent as ResultRow)?.row ?? ({})
            readonly property var e: row.e
            readonly property date start: new Date(e.start)
            height: 75.3 + 16
            Card {
                height: 75.3
                Rectangle {
                    x: 16.7; y: 18.6; width: 40; height: 40; radius: 4
                    color: "transparent"; border.color: root.th.stroke; border.width: 0.67
                    Text { anchors.horizontalCenter: parent.horizontalCenter; y: 0.7; textFormat: Text.PlainText; text: eventCardItem.start.getDate(); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text }
                    Text { anchors.horizontalCenter: parent.horizontalCenter; y: 22.7; textFormat: Text.PlainText; text: root.th.fmtDate(eventCardItem.start, "MMM").toUpperCase(); font.family: root.th.font; font.pixelSize: 10; color: root.th.textSecondary }
                }
                Text { x: 72.7; y: 17.3; width: parent.width - 72.7 - 130; elide: Text.ElideRight; textFormat: Text.StyledText; text: root.bold(eventCardItem.e.subject); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                Text { x: 72.7; y: 38.6; textFormat: Text.PlainText; text: root.th.fmtDate(eventCardItem.start, "dddd") + " " + root.th.time(eventCardItem.start) + " - " + root.th.time(new Date(eventCardItem.e.end)) + (eventCardItem.e.location ? "  |  " + eventCardItem.e.location : ""); font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
                Row {
                    anchors.right: parent.right; anchors.rightMargin: 16; y: 17
                    spacing: 0
                    Rectangle {
                        id: hcFill12
                        readonly property bool chat: !!eventCardItem.e.join_url && !eventCardItem.e.is_organizer || (!!eventCardItem.e.join_url && new Date(eventCardItem.e.end) < new Date())
                        width: ebText.implicitWidth + 16 + 6 + 20; height: 23.3; radius: 4
                        color: ebh.hovered ? root.th.hover : root.th.surface; border.color: root.th.stroke; border.width: 0.67
                        FluentIcon { x: 10.6; anchors.verticalCenter: parent.verticalCenter; name: hcFill12.chat ? "chat-20" : "edit-20"; size: 16; color: root.th.onFill(hcFill12, root.th.text) }
                        Text { id: ebText; x: 32.6; anchors.verticalCenter: parent.verticalCenter; text: hcFill12.chat ? qsTr("Chat") : qsTr("Edit"); font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.th.onFill(hcFill12, root.th.text) }
                        HoverHandler { id: ebh; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.openMeeting(eventCardItem.e) }
                        Accessible.role: Accessible.Button
                        Accessible.name: hcFill12.chat ? qsTr("Chat with participants") + ", " + eventCardItem.e.subject : qsTr("Edit %1").arg(eventCardItem.e.subject)
                    }
                }
                TapHandler { onTapped: root.openMeeting(eventCardItem.e) }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
            }
            Accessible.role: Accessible.ListItem
            Accessible.name: e.subject
        }
    }
    // Images: cards of 242.3 x 216.3 (the picture 136.3 over an 80 footer).
    Component {
        id: imageRow
        Item {
            id: imageRowItem
            // (Its row, from the ResultRow that loads it.)
            readonly property var row: (parent as ResultRow)?.row ?? ({})
            height: 216.3 + 16
            Row {
                x: 16; spacing: 16
                Repeater {
                    model: imageRowItem.row.items
                    FluentSurface {
                        id: gridTile
                        required property var modelData
                        width: 242.3; height: 216.3; depth: 2; radius: 6; color: root.th.surface
                        Rectangle {
                            width: parent.width; height: 136.3; radius: 6; color: root.th.pick("#F5F5F5", "#2E2E2E", "#000000"); clip: true
                            Image { anchors.fill: parent; fillMode: Image.PreserveAspectCrop; asynchronous: true; source: root.imageOf(gridTile.modelData) }
                        }
                        Rectangle { y: 136.3; width: parent.width; height: 80; color: root.th.pick("#FAFAFA", "#1A1A1A", "#000000"); radius: 6 }
                        Avatar { x: 12.7; y: 142.9; size: 20; name: gridTile.modelData.sender_name || ""; photoId: gridTile.modelData.sender_mri || "" }
                        Text { x: 40.7; y: 144.9; textFormat: Text.PlainText; text: root.shortName(gridTile.modelData.sender_name) + "   "; font.family: root.th.font; font.pixelSize: 12; color: root.th.text }
                        Text { x: 82.6; y: 144.9; textFormat: Text.PlainText; text: root.shortDate(gridTile.modelData.time); font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
                        Text { x: 12.7; y: 165.9; width: parent.width - 25; elide: Text.ElideRight; textFormat: Text.StyledText; text: root.bold(root.chatName(gridTile.modelData.thread) || gridTile.modelData.file_name || ""); font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
                        Text { x: 12.7; y: 191.2; width: parent.width - 25; elide: Text.ElideRight; textFormat: Text.StyledText; text: root.bold(gridTile.modelData.text || ""); font.family: root.th.font; font.pixelSize: 12; color: root.th.text }
                        TapHandler { onTapped: gridTile.modelData.file_name ? Backends.files.openFile(gridTile.modelData.url, gridTile.modelData.file_name, "") : root.openHit(gridTile.modelData) }
                        HoverHandler { cursorShape: Qt.PointingHandCursor }
                        Accessible.role: Accessible.ListItem
                        // Teams' image card label (image_card_aria_label_with/without_location).
                        Accessible.name: {
                            const loc = root.chatName(modelData.thread)
                            const title = modelData.file_name || "", by = modelData.sender_name || "", when = root.shortDate(modelData.time), body = modelData.text || ""
                            return loc ? qsTr("%1 shared by %2 in %3 on %4 %5").arg(title).arg(by).arg(loc).arg(when).arg(body)
                                       : qsTr("%1 shared by %2 on %3 %4").arg(title).arg(by).arg(when).arg(body)
                        }
                    }
                }
            }
        }
    }
    // Grid view: Send feedback over the grid's right edge, the cards 44
    // below it (Teams: feedback 28 under the filters, cards at 72).
    Component {
        id: gridHeading
        Item {
            height: 52
            FeedbackThumbs { y: 8; anchors.right: parent.right; anchors.rightMargin: 16 }
        }
    }
    // Grid view (Teams, measured on winpc 2026-11-11): three 242.27 x
    // 186.27 cards 15.6 apart (radius 6, Fluent shadow 2). The file's
    // preview (c960x540 thumbnail, cropped from the top) fills 136.27 on
    // #F5F5F5, or a 28 px generic file picture when it has none; under it a
    // #FAFAFA footer, 50 tall: the 32 px type icon at 12.67, the name (14/20
    // semibold, terms bold) at 52.67, 7 and "OST T." + "6 days ago" (12/16
    // #616161, 4 apart) at 27, and "More attachment options" (32 px, a 16 px
    // ···) at 202.6, 9.
    Component {
        id: fileGridRow
        Item {
            id: fileGridItem
            // (Its row, from the ResultRow that loads it.)
            readonly property var row: (parent as ResultRow)?.row ?? ({})
            height: 186.27 + 15.6
            Row {
                x: 16 + root.gridShift; spacing: 15.6
                Repeater {
                    model: fileGridItem.row.items
                    FluentSurface {
                        id: gcard
                        required property var modelData
                        readonly property string link: modelData.file_url || modelData.url || ""
                        property string thumb: Backends.core.fileThumbnail(link)
                        Connections {
                            target: Backends.core
                            function onThumbnailReady(url) { if (url === gcard.link) gcard.thumb = Backends.core.fileThumbnail(gcard.link) }
                        }
                        width: 242.27; height: 186.27; depth: 2; radius: 6; color: root.th.surface
                        // Rounded at the top only: the footer covers the rest.
                        Rectangle { width: parent.width; height: 136.27 + 6; radius: 6; color: root.th.pick("#F5F5F5", "#2E2E2E", "#000000") }
                        FluentIcon { visible: gimg.status !== Image.Ready; x: (parent.width - 28) / 2; y: (136.27 - 28) / 2; size: 28; name: "ft-genericfile-32" }
                        // The picture, cropped from its top to fill the area
                        // and clipped to the card's top corners on a canvas
                        // (painted at twice the size, like Avatar's).
                        Image {
                            id: gimg
                            visible: false; asynchronous: true; source: gcard.thumb
                            sourceSize.width: Math.ceil(gcard.width * 2 * Math.max(1, Screen.devicePixelRatio))
                            onStatusChanged: { gpic.requestPaint(); if (status === Image.Ready) grepaint.restart() }
                        }
                        Timer { id: grepaint; interval: 50; onTriggered: gpic.requestPaint() }
                        Canvas {
                            id: gpic
                            width: gcard.width * 2; height: 136.27 * 2; scale: 0.5; transformOrigin: Item.TopLeft
                            smooth: true; antialiasing: true
                            visible: gimg.status === Image.Ready
                            onPaint: {
                                const ctx = getContext("2d")
                                ctx.reset()
                                const iw = gimg.implicitWidth, ih = gimg.implicitHeight
                                if (gimg.status !== Image.Ready || !iw || !ih) return
                                const r = 12
                                ctx.beginPath()
                                ctx.moveTo(0, height); ctx.lineTo(0, r); ctx.arcTo(0, 0, r, 0, r)
                                ctx.lineTo(width - r, 0); ctx.arcTo(width, 0, width, r, r); ctx.lineTo(width, height)
                                ctx.closePath()
                                ctx.clip()
                                const k = Math.max(width / iw, height / ih), sw = width / k, sh = height / k
                                ctx.drawImage(gimg, (iw - sw) / 2, 0, sw, sh, 0, 0, width, height)
                            }
                        }
                        Rectangle { y: 136.27; width: parent.width; height: 50; radius: 6; color: root.th.pick("#FAFAFA", "#1A1A1A", "#000000") }
                        Rectangle { y: 136.27; width: parent.width; height: 8; color: root.th.pick("#FAFAFA", "#1A1A1A", "#000000") }
                        FluentIcon { x: 12.67; y: 145.27; size: 32; name: root.fileIcon(gcard.modelData.file_type, gcard.modelData.file_name) }
                        Text {
                            x: 52.67; y: 143.27; width: 144.67; height: 20; verticalAlignment: Text.AlignVCenter
                            elide: Text.ElideRight; textFormat: Text.StyledText; text: root.bold(gcard.modelData.file_name || "")
                            font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text
                        }
                        Row {
                            x: 52.67; y: 163.27; spacing: 4
                            Text { textFormat: Text.PlainText; text: gcard.modelData.file_action ? root.gridName(gcard.modelData.file_by) : (gcard.modelData.file_by || ""); height: 16; font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
                            Text { visible: !!gcard.modelData.file_action && !!gcard.modelData.file_when; textFormat: Text.PlainText; text: root.ago(gcard.modelData.file_when); height: 16; font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
                        }
                        HoverHandler { id: gch; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: Backends.files.openFile(gcard.modelData.url, gcard.modelData.file_name, "") }
                        ToolTip.visible: gch.hovered && !gmore.hovered && !gmenu.visible; ToolTip.delay: 700
                        ToolTip.text: [gcard.modelData.file_name, root.fileLine(gcard.modelData), gcard.modelData.url].filter(x => !!x).join("\n")
                        Rectangle {
                            id: gmoreBtn
                            x: 202.6; y: 145.27; width: 32; height: 32; radius: 4
                            color: gmore.hovered ? root.th.hover : "transparent"
                            FluentIcon { anchors.centerIn: parent; size: 16; name: "more-horizontal-20"; color: root.th.onFill(gmoreBtn, root.th.textSecondary) }
                            HoverHandler { id: gmore; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: gmenu.open() }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("More attachment options")
                            // Teams: 180 wide under the button, from its left.
                            MenuPopup {
                                id: gmenu
                                x: 0; y: parent.height + 4; width: 180
                                readonly property bool loop: /\.(loop|fluid)$/i.test(gcard.modelData.file_name || "")
                                items: [{ label: qsTr("Open in Browser"), icon: "globe-20" }]
                                    .concat(loop ? [] : [{ label: qsTr("Download"), icon: "arrow-download-20" }])
                                    .concat([{ label: qsTr("Share"), icon: "share-20" }, { label: qsTr("Copy link"), icon: "link-20" }, { label: qsTr("Favorite"), icon: "star-20" }])
                                onPicked: i => {
                                    close()
                                    const label = items[i].label
                                    if (label === qsTr("Open in Browser")) Backends.core.openExternal(gcard.modelData.url)
                                    else if (label === qsTr("Share")) shareFile.openFor({ site: gcard.modelData.file_site, list: gcard.modelData.file_list, item: gcard.modelData.id }, gcard.modelData.file_name, gcard.modelData.file_type, gcard.link)
                                    else if (label === qsTr("Download")) Backends.chat.findFileAction("download", gcard.link)
                                    else if (label === qsTr("Copy link")) { Backends.core.copyText(gcard.modelData.url); Backends.core.statusText = qsTr("Link copied") }
                                    else Backends.chat.findFileAction("favorite", gcard.link)
                                }
                            }
                        }
                        function openMenu() { gmenu.open() }
                        function closeMenu() { gmenu.close() }
                        Accessible.role: Accessible.ListItem
                        Accessible.name: (modelData.file_name || "") + " " + root.fileLine(modelData)
                    }
                }
            }
        }
    }
    function shortName(n) { const p = String(n || "").split(" "); return p.length > 1 ? p[0] + " " + p[p.length - 1][0] + "." : String(n || "") }
    function imageOf(h) { return h.image_url || (h.file_name ? "" : "") }

    // Teams' "Share this file" (Share in a file card's ···).
    ShareFileDialog { id: shareFile }

    // Test hooks.
    function rowsForTest() { return rows }
    // Where the tabs and the results sit in the window (TASK-0671 side by side).
    function geometryForTest() {
        const c = column.mapToItem(null, 0, 0), t = tabRow.mapToItem(null, 0, 0)
        return { tabsX: Math.round(t.x * 10) / 10, resultsX: Math.round(c.x * 10) / 10, resultsWidth: column.width, window: Window.width }
    }
    function shareFileForTest() { return shareFile }
    property Item gridMenuOwner: null
    function openGridMenuForTest() {
        const row = list.itemAtIndex(1) as ResultRow
        const card = row && row.item ? Array.from(row.item.children[0].children).find(c => !!c.openMenu) : null
        if (card && card.openMenu) { gridMenuOwner = card; card.openMenu() }
    }
    function closeGridMenuForTest() { if (gridMenuOwner) gridMenuOwner.closeMenu() }
}
