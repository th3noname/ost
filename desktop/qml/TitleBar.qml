import QtQuick
import QtQuick.Window
import QtQuick.Controls.Basic
import "mention_query.mjs" as MentionQuery

// Top bar, laid out as Teams desktop's (measured from its DOM at 1x):
// sidebar toggle, back/forward, search, settings-and-more, profile, and the
// window buttons. Empty areas drag the window; double-click maximises.
Rectangle {
    id: root
    property string userName
    /// Your own availability (from the presence service).
    property string presence: "Available"
    /// Suggestions while searching: chats from the list, people from the
    /// directory (set by Main).
    property var chats: []
    property var people: []
    /// History navigation (Main keeps the stack).
    property bool canGoBack: false
    property bool canGoForward: false
    /// Draw our own minimise/maximise/close (frameless window).
    property bool windowButtons: true
    signal signOut()
    signal searchPeople(string query)
    /// Enter in search: Teams' results page for the text (with any
    /// "is:Messages" style tab in it).
    signal searchSubmitted(string text, var filters)
    /// Copilot in search (Teams' Serp catalyst, a licensed user with ECS
    /// autosuggest.enableSerpCatalystEntrySuggestion): the placeholders
    /// name Copilot and a query of two words or more is offered as "Ask
    /// Copilot about …", which opens the results with Copilot asked.
    property bool copilotSearch: false
    signal askCopilot(string text)
    /// Put text in the search box (the results page's tab adds "is:…").
    function setSearchText(t) { field.text = t }
    function suggestionsForTest() { return suggestions.items }
    function placeholderForTest() { return root.copilotSearch ? (field.activeFocus ? "focused-copilot" : "copilot") : "plain" }
    function chooseForTest(i) { suggestions.choose(suggestions.items[i]) }
    signal openChat(string id, string name)
    signal openPerson(string oid, string name)
    /// Rows' secondary actions: a person's or chat's Open in new window,
    /// Show Contact Card, a meeting's Join and Meeting Recap.
    signal popOutPerson(string mri, string name, string thread)
    signal popOutChat(string id, string name)
    signal showContactCard(string mri)
    signal joinMeeting(string url, string subject)
    signal openMeetingRecap(string thread, string subject, string uid, string start, string end)
    /// A meeting suggestion: its details (join link, iCal uid, start).
    signal openMeeting(string joinUrl, string uid, string start)
    /// A message (or image) suggestion: the chat or channel at it.
    signal openMessage(string thread, string messageId, string parentId, bool channel, var terms)
    /// "<person> in all results": the results page for that person.
    signal searchPerson(var person)
    /// Send feedback's thumbs under the suggestions.
    signal searchFeedback(string kind, string query)
    signal goBack()
    signal goForward()
    signal toggleRail()
    signal openSettings()
    signal openShortcuts()
    /// Settings and more ▸ Help (F1), and Feedback ▸ (Report a problem,
    /// Give a compliment: "problem" / "compliment"; Suggest a feature).
    signal openHelp()
    signal openFeedback(string kind)
    signal suggestFeature()
    /// Pin window on top (Ctrl+Shift+T).
    property bool pinned: false
    signal togglePin()
    function focusSearch() { field.forceActiveFocus() }
    function openProfileForTest() { menu.visible = true; statusMenu.open() }
    function profilePageForTest(page) { statusMenu.close(); if (page === "duration") durationPage.start(); if (page === "note") notePage.start(); menu.visible = true; menu.page = page }
    function closeProfileForTest() { menu.visible = false }
    /// The flyout's organization line: its text, box and whether "…" cut it.
    function orgLineForTest() { return { text: orgLine.text, x: orgLine.x, width: orgLine.width, weight: orgLine.font.weight, px: orgLine.font.pixelSize, truncated: orgLine.truncated } }
    function pauseForTest(what) {
        if (what === "flyout") { statusMenu.close(); menu.page = "main"; menu.visible = true }
        else if (what === "menu") pauseMenu.open()
        else if (what === "edit") editMenu.open()
        else if (what === "custom") { menu.visible = false; pauseDialog.start() }
        else if (what === "calendar") pauseDialog.datePickerForTest().openForTest()
        else if (what === "close") { pauseMenu.close(); editMenu.close(); pauseDialog.close(); menu.visible = false }
        else if (what === "resume") root.setStatusUntil("Reset", "Never")
        else if (what === "work") workMenu.open()
        else if (what === "Office" || what === "Remote" || what === "clear") { menu.visible = false; root.setWorkLocation(what === "clear" ? "" : what) }
        else if (what === "dbg") return [pauseMenu.implicitWidth, pauseMenu.width, pauseMenu.rowLabelX(pauseItems[6]), pauseMenu.perItemIcons].join(",")
        else { const i = pauseItems.findIndex(x => x.label === what); if (i >= 0) pickPause(i) }
    }
    function noteTypeForTest(t) { noteText.insert(noteText.cursorPosition, t); noteText.cursorPosition = noteText.length }
    /// The status note's @ list: its rows' names while open, else null.
    function notePickerForTest() { return notePicker.opened ? notePicker.people.map(p => p.name) : null }
    function noteDismissForTest() { notePicker.close() }
    function notePickForTest() { if (notePicker.people.length) notePage.pickMention(notePicker.people[0]); return notePicker.people.length }
    function noteHtmlForTest() { return noteText.text }
    /// The status note's text and its count ("n / 280").
    function noteTextForTest() { return { text: noteText.getText(0, noteText.length), count: noteText.count } }
    function noteSaveForTest() { notePage.saving = true; root.setStatusNote(noteText.text, pinBox.checked, "Never") }
    // Test hook: type into search and keep the suggestions open offscreen,
    // where the window never has focus.
    property bool keepSuggestionsOpen: false
    function typeSearch(t) { keepSuggestionsOpen = true; field.text = t; peopleDebounce.restart() }
    // --search-steps: one step ("focus", "type:<text>", "pill:<label>",
    // "pick:<n>", "hover:<n>", "action:<n>:<act>", "tab", "enter", "esc",
    // "backspace", "goto", "down").
    function searchStepForTest(step) {
        const i = step.indexOf(":"), op = i < 0 ? step : step.slice(0, i), arg = i < 0 ? "" : step.slice(i + 1)
        if (op === "focus") { keepSuggestionsOpen = true; field.forceActiveFocus(); askSuggestions() }
        else if (op === "type") { keepSuggestionsOpen = true; field.insert(field.cursorPosition, arg); peopleDebounce.restart() }
        else if (op === "pill") {
            const list = suggestions.pillList.length ? suggestions.pillList : suggestions.pills.map(p => Object.assign({ kind: "scope" }, p))
            const p = list.find(p => p.label === arg) || list.find(p => p.label.indexOf(arg) === 0)
            if (p && suggestions.pillList.length) suggestions.pickPill(p)
            else if (p) suggestions.pickScope(p.key)
        }
        else if (op === "pick") root.pick(suggestions.options[Number(arg)])
        else if (op === "hover") suggestions.current = Number(arg)
        else if (op === "action") { const j = arg.indexOf(":"); root.rowAction(suggestions.options[Number(arg.slice(0, j))], arg.slice(j + 1)) }
        else if (op === "tab") { if (box.picker && suggestions.current >= 0) root.pick(suggestions.options[suggestions.current]) }
        else if (op === "enter") root.enter()
        else if (op === "esc") { if (gotoOn) leaveGoto(); else { field.text = ""; kqlPicks = [] } }
        else if (op === "backspace") { if (gotoOn && !field.text) leaveGoto(); else field.remove(field.text.length - 1, field.text.length) }
        else if (op === "goto") { keepSuggestionsOpen = true; gotoMode() }
        else if (op === "down") suggestions.move(1)
    }
    function searchStateForTest() {
        const row = it => [it.kql ? it.kql + ":" : "", it.kind, it.plain_name || it.name || it.title || "", it.sub || it.who || it.place || ""].join("|")
        const cur = suggestions.current >= 0 ? suggestions.options[suggestions.current] : null
        return JSON.stringify({ text: field.text, styled: boxStyled !== "", mode: suggestMode, ghost: ghost, placeholder: gotoOn ? "goto" : "",
            pills: (suggestions.pillList.length ? suggestions.pillList : suggestions.showPills ? suggestions.pills : []).map(p => p.label + (p.chosen ? "*" : "")),
            groups: suggestions.groups.map(g => [g.id, g.title, g.items.map(row)]),
            current: suggestions.current, actions: cur ? suggestions.actionsFor(cur).map(a => a.label) : [],
            enter: suggestions.showEnter ? suggestions.enterLabel : "", feedback: suggestions.showPills,
            reply: [String(reply.query || ""), (reply.groups || []).length] })
    }
    color: theme.titleBar
    height: theme.titleBarHeight

    // Drag the window by its title bar, as on every desktop app.
    DragHandler {
        target: null
        grabPermissions: PointerHandler.CanTakeOverFromAnything
        onActiveChanged: if (active && root.Window.window) root.Window.window.startSystemMove()
    }
    TapHandler {
        onDoubleTapped: {
            const w = root.Window.window
            if (w) w.visibility = w.visibility === Window.Maximized ? Window.Windowed : Window.Maximized
        }
    }
    // Hairline under the bar (rgba(0,0,0,0.06) on the chrome colour).
    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: theme.titleHairline }

    component BarButton: Rectangle {
        id: btn
        property alias icon: glyph.name
        property bool usable: true
        signal clicked()
        width: 32; height: 32; radius: theme.radius
        color: hover.hovered && btn.usable ? theme.titleHover : "transparent"
        HoverHandler { id: hover }
        TapHandler { enabled: btn.usable; onTapped: btn.clicked() }
        FluentIcon { id: glyph; anchors.centerIn: parent; size: 20; color: theme.onFill(btn, btn.usable ? theme.titleIcon : theme.titleIconDisabled) }
    }

    BarButton {
        icon: "panel-left-text-20-filled"; x: 18; anchors.verticalCenter: parent.verticalCenter
        Accessible.name: qsTr("Collapse app bar")
        onClicked: root.toggleRail()
    }
    BarButton {
        icon: "chevron-left-20"; x: 68; anchors.verticalCenter: parent.verticalCenter
        usable: root.canGoBack
        Accessible.name: qsTr("Back")
        onClicked: root.goBack()
    }
    BarButton {
        icon: "chevron-right-20"; x: 100; anchors.verticalCenter: parent.verticalCenter
        usable: root.canGoForward
        Accessible.name: qsTr("Forward")
        onClicked: root.goForward()
    }

    // Teams' title-bar search (measured on winpc at 800-1280 px, widths
    // from its responsiveSearchAndSERPWidths config): below 1024 px it
    // starts at x 138 and is at most 468 wide, ending 9 px before
    // "Settings and more"; from 1024 px it is centred in the window, 468
    // wide, then 624 from 1280, 664 from 1440 and 760 from 1680. Below
    // 720 px it folds into a search button until clicked.
    readonly property bool searchFolded: width < 720
    property bool searchOpen: false
    readonly property real searchRoomEnd: (premiumPill.visible ? premiumPill.x : moreButton.x) - 9
    readonly property real searchWide: width >= 1680 ? 760 : width >= 1440 ? 664 : width >= 1280 ? 624 : 468
    BarButton {
        id: searchButton
        visible: root.searchFolded && !root.searchOpen
        icon: "search-20"; x: 150; anchors.verticalCenter: parent.verticalCenter
        Accessible.name: qsTr("Search")
        onClicked: { root.searchOpen = true; field.forceActiveFocus() }
    }
    Rectangle {
        id: search
        visible: !root.searchFolded || root.searchOpen
        x: root.width >= 1024 ? Math.max(138, (root.width - root.searchWide - 15) / 2 + 6) : 138
        width: Math.max(0, Math.min(root.width >= 1024 ? root.searchWide : 468, root.searchRoomEnd - x))
        height: 32; radius: theme.radius
        anchors.verticalCenter: parent.verticalCenter
        color: theme.titleSearchFill
        border.color: field.activeFocus ? theme.brand : "transparent"
        FluentIcon { visible: !root.gotoOn; name: "search-20"; size: 16; x: 25; anchors.verticalCenter: parent.verticalCenter; color: theme.onFill(search, theme.titleSearchIcon) }
        // Go-to mode's "/goto" (Teams' command chip: the box's left, a line
        // after it).
        Rectangle {
            id: gotoChip
            visible: root.gotoOn
            x: 1; y: 1; height: parent.height - 2; width: gotoText.implicitWidth + 20
            radius: theme.radius; color: "transparent"
            Text { id: gotoText; anchors.centerIn: parent; text: "/" + qsTr("goto"); font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold; color: theme.onFill(search, theme.text) }
            Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: theme.pick("#E0E0E0", "#3D3D3D", "#FFFFFF") }
        }
        TextInput {
            id: field
            // The input starts at 51 px with 8.5 px of padding, as in Teams.
            x: root.gotoOn ? gotoChip.width + 10 : 60
            width: parent.width - x - (clearButton.visible ? 42 : 10)
            anchors.verticalCenter: parent.verticalCenter
            font.family: theme.font; font.pixelSize: theme.base
            // A scope and the picked filters show in the brand colour
            // (drawn by boxText over the box's own).
            color: boxText.visible ? "transparent" : theme.onFill(search, theme.text)
            selectedTextColor: boxText.visible ? "transparent" : theme.textOnBrand
            clip: true
            onTextEdited: peopleDebounce.restart()
            Keys.onEscapePressed: {
                if (root.gotoOn) { root.leaveGoto(); return }
                text = ""; root.kqlPicks = []; focus = false; root.searchOpen = false
            }
            onActiveFocusChanged: if (!activeFocus) { if (root.gotoOn && !root.keepSuggestionsOpen) root.leaveGoto(); if (text.length === 0) root.searchOpen = false }
            // The arrows move through the suggestions; Enter opens the one
            // picked, else the results.
            Keys.onDownPressed: suggestions.move(1)
            Keys.onUpPressed: suggestions.move(-1)
            // Alt+arrows scroll the scope pills that don't fit.
            Keys.onLeftPressed: e => { if (e.modifiers & Qt.AltModifier) suggestions.scrollPills(-1); else e.accepted = false }
            Keys.onRightPressed: e => { if (e.modifiers & Qt.AltModifier) suggestions.scrollPills(1); else e.accepted = false }
            // Tab takes a picker's pick (its name shows after the cursor).
            Keys.onTabPressed: e => {
                if (root.box.picker && suggestions.current >= 0 && suggestions.options[suggestions.current]) root.pick(suggestions.options[suggestions.current])
                else e.accepted = false
            }
            // Backspace in an empty go-to box leaves go-to mode.
            Keys.onPressed: e => { if (e.key === Qt.Key_Backspace && root.gotoOn && !text) { root.leaveGoto(); e.accepted = true } }
            Keys.onReturnPressed: root.enter()
            Keys.onEnterPressed: root.enter()
            Text {
                id: boxText
                visible: root.boxStyled !== ""
                // (Asked again as the box scrolls with the text.)
                x: { field.text; field.cursorPosition; field.width; return field.positionToRectangle(0).x }
                height: field.height
                textFormat: Text.StyledText
                text: root.boxStyled
                font: field.font
                color: theme.onFill(search, theme.text)
            }
            // A picker's first pick: the rest of its name after the cursor
            // and the Tab key.
            Row {
                visible: root.ghost !== "" && field.cursorPosition === field.text.length
                x: { field.text; field.cursorPosition; return field.positionToRectangle(field.text.length).x }
                anchors.verticalCenter: parent.verticalCenter
                spacing: 8
                Text { textFormat: Text.PlainText; text: root.ghost; font: field.font; color: theme.onFill(search, theme.textTertiary) }
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: tabText.implicitWidth + 17.3; height: 20; radius: 2; color: "transparent"
                    border.width: 0.67; border.color: theme.pick("#D1D1D1", "#666666", "#FFFFFF")
                    Text { id: tabText; anchors.centerIn: parent; text: qsTr("Tab"); font.family: theme.font; font.pixelSize: 12; color: theme.textSecondary }
                }
            }
            Text {
                visible: !field.text
                textFormat: Text.PlainText
                text: root.gotoOn ? qsTr("Type a chat or channel")
                    : root.copilotSearch
                    ? (field.activeFocus ? qsTr("Look for people, messages, files and more or ask Copilot") : qsTr("Search or ask Copilot (%1)").arg("Ctrl+E"))
                    : field.activeFocus ? qsTr("Press %1 to go right to a chat or channel").arg("Ctrl+G") : qsTr("Search (%1)").arg("Ctrl+E")
                color: theme.onFill(search, theme.textTertiary)
                font: field.font
            }
            Accessible.name: qsTr("Search")
        }
        // Teams' Clear query (Clear command in go-to mode).
        Rectangle {
            id: clearButton
            visible: !!field.text || root.gotoOn
            anchors.right: parent.right; anchors.rightMargin: 1; anchors.verticalCenter: parent.verticalCenter
            width: 32; height: 30; radius: theme.radius
            color: clh.hovered ? theme.titleHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "dismiss-16"; size: 16; color: theme.onFill(search, theme.titleSearchIcon) }
            HoverHandler { id: clh; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { if (root.gotoOn && !field.text) root.leaveGoto(); else { field.text = ""; root.kqlPicks = [] } field.forceActiveFocus(); root.askSuggestions() } }
            Accessible.role: Accessible.Button
            Accessible.name: root.gotoOn ? qsTr("Clear command") : qsTr("Clear query")
        }
    }

    // The box, as Teams reads it: "is:<Domain>" (a scope pill puts it
    // there), the picked filters (each a token Teams writes into the box,
    // "from:OST Test 2", with what it stands for in kqlPicks), a from:, in:
    // or filetype: being typed (its picker), and the words.
    readonly property var scopeKeys: ({ messages: "Messages", files: "Files", channels: "Channels", groupchats: "Group chats", meetings: "Meetings", images: "Images" })
    readonly property var scopeRe: /\bis:(messages|files|channels|groupchats|group chats|meetings|images)\b/i
    /// Picked filters: {kw: "from"|"in"|"filetype"|"has", token, label,
    /// data (a person or place), value (a type), photo, icon, square}.
    property var kqlPicks: []
    function parseBox(text, picks) {
        let rest = String(text)
        let scope = "", scopeToken = ""
        const m = rest.match(root.scopeRe)
        if (m) { scope = m[1].toLowerCase().replace(" ", ""); scopeToken = m[0]; rest = rest.replace(m[0], " ") }
        const active = []
        for (const k of picks.slice().sort((a, b) => b.token.length - a.token.length)) {
            const i = rest.indexOf(k.token)
            if (i < 0) continue
            active.push(k)
            rest = rest.slice(0, i) + " " + rest.slice(i + k.token.length)
        }
        active.sort((a, b) => picks.indexOf(a) - picks.indexOf(b))
        let picker = null
        const pm = rest.match(/(?:^|\s)(from|in|filetype):(.*)$/i)
        if (pm) { picker = { kw: pm[1].toLowerCase(), q: pm[2].replace(/^\s+/, "") }; rest = rest.slice(0, pm.index) }
        return { scope: scope, scopeToken: scopeToken, active: active, picker: picker, words: rest.replace(/\s+/g, " ").trim() }
    }
    readonly property var box: parseBox(field.text, kqlPicks)
    readonly property string searchScope: box.scope
    readonly property string searchWords: box.words
    readonly property bool kqlMode: !!box.scope || box.active.length > 0 || !!box.picker
    readonly property string suggestMode: gotoOn ? "goto" : box.picker ? "picker" : kqlMode ? "scoped" : "plain"
    readonly property string suggestKey: gotoOn ? "goto:" + field.text.trim() : kqlMode ? "kql:" + field.text.trim() : searchWords
    // The box with the scope and picked filters in the brand colour.
    readonly property string boxStyled: {
        if (!box.scopeToken && !box.active.length) return ""
        const t = field.text, marks = []
        const add = tok => { const i = t.indexOf(tok); if (i >= 0) marks.push([i, i + tok.length]) }
        if (box.scopeToken) add(box.scopeToken)
        for (const k of box.active) add(k.token)
        marks.sort((a, b) => a[0] - b[0])
        const esc = x => theme.esc(x).replace(/ /g, "&nbsp;")
        let out = "", at = 0
        for (const [a, b] of marks) {
            if (a < at) continue
            out += esc(t.slice(at, a)) + "<font color=\"" + theme.brand + "\">" + esc(t.slice(a, b)) + "</font>"
            at = b
        }
        return out + esc(t.slice(at))
    }
    // The rest of a picker's first name ("from:ost" → " Test 2").
    readonly property string ghost: {
        if (!box.picker || !box.picker.q || suggestions.current !== 0) return ""
        const o = suggestions.options[0]
        const n = o ? String(o.plain_name || o.name || o.title || "") : ""
        return n.toLowerCase().startsWith(box.picker.q.toLowerCase()) ? n.slice(box.picker.q.length) : ""
    }
    // What a scoped request says (api::autosuggest::kql_request's spec).
    function kqlSpec() {
        const b = box
        const ft = b.active.find(k => k.kw === "filetype")
        // (Teams' query string has the scope, the words, then the filters
        // — the order its box has them when the words came first; the
        // service reads words after a has: as part of it.)
        const canonical = [b.scopeToken, b.words].concat(b.active.map(k => k.token)).filter(x => !!x).join(" ") + " "
        return { key: suggestKey, text: b.picker ? field.text : canonical, words: b.words, scope: b.scope,
                 // (An in:<person> is your one-on-one with them, as the
                 // results page reads it; the message backfill searches it.)
                 picks: b.active.filter(k => k.kw === "from" || k.kw === "in").map(k => k.kw === "in" && k.data && k.data.kind === "person"
                     ? Object.assign({}, k.data, { thread: root.oneOnOneThread(k.data.mri || ("8:orgid:" + k.data.oid)) || "" }) : k.data),
                 filetype: ft ? ft.value : "", mentions: b.active.some(k => k.token === "has:@Mentions"), attachments: b.active.some(k => k.token === "has:Attachments"),
                 picker: b.picker ? b.picker.kw : "", picker_query: b.picker ? b.picker.q : "" }
    }
    function askSuggestions() {
        if (root.gotoOn) {
            // Teams' own list first; the service only when nothing matches
            // (your top people come with the empty box's suggestions).
            if (!field.text.trim()) { if (!root.topPeople.length) backend.searchSuggest(""); return }
            if (!root.gotoLocal.length) backend.searchSuggestKql(JSON.stringify({ key: suggestKey, goto: true, words: field.text.trim() }))
            return
        }
        if (!kqlMode) { backend.searchSuggest(root.searchWords); return }
        if (box.picker && box.picker.kw === "filetype") return
        backend.searchSuggestKql(JSON.stringify(kqlSpec()))
    }
    Timer { id: peopleDebounce; interval: 150; onTriggered: root.askSuggestions() }

    // The scope pills (Teams' domainPillsOrder) and each one's filters
    // (ECS autosuggest.nestedFiltersConfig).
    readonly property var scopeOrder: ["messages", "files", "channels", "groupchats", "meetings", "images"]
    readonly property var nestedFilters: ({ messages: ["from", "in", "has:@Mentions", "has:Attachments"], files: ["from", "in", "filetype"] })
    function filterLabel(f) { return f === "has:@Mentions" ? qsTr("@Mentions") : f === "has:Attachments" ? qsTr("Has attachments") : f + ":" }
    function personPill(p, chosen) {
        return { kind: chosen ? "chosen" : "pcs", chosen: chosen, label: "from:" + (p.plain_name || p.name || p.title || ""), name: p.plain_name || p.name || p.title || "", photo: p.mri || "", person: p }
    }
    readonly property var reply: backend.suggestJson ? JSON.parse(backend.suggestJson) : ({})
    // The from:<person> pill Teams offers for a person in the words.
    readonly property var pcsPerson: {
        if (suggestMode === "plain" && searchWords) {
            if (String(reply.query || "") !== searchWords) return null
            for (const g of (reply.groups || [])) for (const it of g.items) if (it.kind === "pcs") return { kind: "person", name: it.title, plain_name: it.title, mail: it.mail, mri: it.mri, oid: String(it.mri || "").split(":").pop() }
            return null
        }
        if (suggestMode === "scoped" && box.words && String(reply.query || "") === suggestKey && reply.pcs && !box.active.some(k => k.kw === "from")) return reply.pcs
        return null
    }
    readonly property var pillList: {
        const b = box, out = []
        const chosenPill = k => ({ kind: "chosen", chosen: true, token: k.token, label: k.label, name: k.name || "", photo: k.photo || "", icon: k.icon || "", square: !!k.square })
        if (suggestMode !== "scoped" && suggestMode !== "plain") return []
        if (b.scope) {
            out.push({ kind: "scope", key: b.scope, chosen: true, label: suggestions.pills.find(p => p.key === b.scope).label })
            for (const k of b.active) out.push(chosenPill(k))
            if (pcsPerson) out.push(personPill(pcsPerson, false))
            for (const f of (nestedFilters[b.scope] || [])) {
                if (b.active.some(k => k.token === f || k.kw === f)) continue
                if (f === "from" && pcsPerson) continue
                out.push({ kind: "nested", kw: f, label: filterLabel(f) })
            }
            return out
        }
        // A person picked with no scope (people-centric search): them, then
        // the scopes but Channels.
        for (const k of b.active) out.push(chosenPill(k))
        if (!b.active.length && pcsPerson) out.push(personPill(pcsPerson, false))
        for (const p of suggestions.pills) if (!(b.active.length && p.key === "channels")) out.push({ kind: "scope", key: p.key, label: p.label })
        return out
    }
    // Everything Teams' Select a file type offers (its names; the filter
    // is Teams' ExtensionType, the results page's File Type key).
    readonly property var fileTypes: [
        { label: qsTr("Excel"), value: "Excel", key: "excel", ext: "xlsx" }, { label: qsTr("Loop"), value: "Loop", key: "loop", ext: "loop" },
        { label: qsTr("PDF"), value: "Pdf", key: "pdf", ext: "pdf" }, { label: qsTr("PowerPoint"), value: "Powerpoint", key: "powerpoint", ext: "pptx" },
        { label: qsTr("Text file"), value: "Text", key: "text", ext: "txt" }, { label: qsTr("Word"), value: "Word", key: "word", ext: "docx" }]
    readonly property var localGroups: {
        if (gotoOn) {
            const list = gotoLocal
            if (list.length || !field.text.trim()) return [{ id: "GOTO", title: "", items: list }]
            return null
        }
        if (box.picker && box.picker.kw === "filetype") {
            const q = box.picker.q.toLowerCase()
            return [{ id: "FILETYPES", title: qsTr("Select a file type"), items: fileTypes.filter(t => t.label.toLowerCase().indexOf(q) >= 0).map(t => Object.assign({ kind: "filetype", title: t.label }, t)) }]
        }
        return null
    }

    // Typed words the service hasn't answered yet: your top people whose
    // name or address the words start (Teams' local people store answers
    // first; the service's groups replace them), TASK-0496.
    readonly property var interimGroups: {
        if (suggestMode !== "plain") return null
        const q = searchWords.toLowerCase().replace(/\s+/g, " ").trim()
        if (!q) return null
        const words = q.split(" ")
        const parts = t => String(t || "").toLowerCase().split(/[\s@._\-]+/).filter(x => !!x)
        const fits = t => { const p = parts(t); return words.every(w => p.some(x => x.startsWith(w))) }
        const store = gotoPeople.length ? gotoPeople : topPeople
        const hits = store.filter(p => fits(p.plain_name || p.name) || fits(p.mail || p.upn))
            .slice(0, 3).map(p => Object.assign({}, p, { kind: "person" }))
        return hits.length ? [{ id: "TOPHITS", title: "", items: hits }] : null
    }

    // Go-to mode (Ctrl+G, the tip): Teams' local go-to list (its
    // search-suggestions resolver, Teams 26304): your top people that match
    // (two), then your conversations — group and meeting chats, channels
    // and teams (as their General channel), your own chat and, once
    // something is typed, one-on-one chats as their people — ranked by
    // Teams' weighted relevance (how well the name matches, how recently you
    // read it, your affinity with it; your own chat counts as full
    // affinity), more of your top people after every three of them, ten in
    // all. A name matches when each typed word starts one of its words;
    // group and meeting chats match their members' names too (Teams'
    // roster title, chatTitle.longTitle: every member, you included), and a
    // named one shows its members under its topic. Your top people are
    // Teams' stored top-N (its people store, in ItemRank order; see
    // backend.loadGotoPeople).
    property bool gotoOn: false
    property var teams: []
    property var topPeople: []
    readonly property var gotoPeople: { try { return JSON.parse(backend.gotoPeopleJson || "[]") } catch (e) { return [] } }
    Connections {
        target: backend
        function onSuggestJsonChanged() {
            const r = root.reply
            if (String(r.query || "") !== "") return
            const g = (r.groups || []).find(g => g.id === "PEOPLE")
            if (g) root.topPeople = g.items
        }
    }
    readonly property var gotoAffinity: { try { return JSON.parse(backend.gotoAffinityJson || "{}") } catch (e) { return {} } }
    readonly property var gotoLocal: {
        if (!gotoOn) return []
        const q = field.text.toLowerCase().replace(/\s+/g, " ").trim()
        const words = q ? q.split(" ") : []
        const parts = t => String(t || "").toLowerCase().split(/[\s@._\-]+/).filter(x => !!x)
        const fits = t => { const p = parts(t); return words.every(w => p.some(x => x.startsWith(w))) }
        const match = function () { return !words.length || fits([].slice.call(arguments).join(" ")) }
        // Teams' match buckets (its RANK values: 2 the name holds the words
        // as typed, 4 they only start its words), by the first title that
        // fits; -1 none does.
        const bucket = titles => {
            if (!words.length) return 1
            for (const t of titles) if (t && fits(t)) return String(t).toLowerCase().indexOf(q) >= 0 ? 2 : 4
            return -1
        }
        const key = m => String(m || "").toLowerCase()
        const store = gotoPeople.length ? gotoPeople : topPeople
        const topOf = mri => store.find(p => key(p.mri) === key(mri))
        // Your top people that match (Teams' full-text search of its store
        // on the name and the address), the first two.
        const tops = store.filter(p => match(p.plain_name || p.name, p.sub, p.mail || p.upn))
        const chatOf = mri => chats.find(c => !c.isGroup && !c.meeting && key(c.peerMri) === key(mri))
        const asPerson = p => { const c = chatOf(p.mri); return Object.assign({}, p, { kind: "person" }, c ? { chat: c.id } : {}) }
        const people = tops.slice(0, 2).map(asPerson)
        const shown = {}
        for (const p of people) shown[key(p.mri)] = true
        // The conversations, with what Teams ranks them by.
        const cands = []
        const scores = gotoAffinity.scores || {}, means = gotoAffinity.means || {}
        const week = 7 * 24 * 3600 * 1000, now = Date.now()
        const affinity = (id, mean, created) => scores[id] !== undefined ? scores[id] : (created && now - created < week ? (means[mean] || 0) : 0)
        for (const c of chats) {
            if (c.isSelf) {
                const b = bucket([c.plain_name || c.name])
                if (b < 0) continue
                cands.push({ id: c.id, b: b, horizon: c.horizon || 0, aff: 1, row: { kind: "person", oid: String(c.peerMri).split(":").pop(), mri: c.peerMri, name: c.name, plain_name: c.plain_name || c.name, you: true, sub: backend.userMail || "", chat: c.id } })
            } else if (!c.isGroup && !c.meeting && c.peerMri) {
                if (!words.length || shown[key(c.peerMri)] || c.unlisted) continue
                const b = bucket([c.plain_name || c.name])
                if (b < 0) continue
                const t = topOf(c.peerMri)
                cands.push({ id: c.id, b: b, horizon: c.horizon || 0, aff: 0, row: { kind: "person", oid: String(c.peerMri).split(":").pop(), mri: c.peerMri, name: c.name, plain_name: c.plain_name || c.name, you: false, sub: t ? (t.mail || t.upn || "") : "", chat: c.id } })
            } else if ((c.isGroup || c.meeting) && !c.left && !(c.unlisted && !c.meeting) && !(c.alone && !c.named)) {
                // Teams' titles (its go-to match, Teams 26304): a group
                // chat's one title is its name and roster together; a
                // meeting chat's its topic, then the topic with its roster.
                const roster = (c.memberNames || []).join(", ")
                const both = roster ? c.name + " " + roster : ""
                const b = bucket(c.meeting ? [c.name, both] : [both || c.name])
                if (b < 0) continue
                cands.push({ id: c.id, b: b, horizon: c.horizon || 0, aff: affinity(c.id, "UGCMean", c.created), row: { kind: "chat", thread: c.id, title: c.name, meeting: !!c.meeting, named: !!c.named, time: c.time || "", sub: c.named && !c.meeting ? (c.memberTitle || "") : "" } })
            }
        }
        for (const t of teams) for (const ch of (t.channels || [])) {
            if (ch.shown === false || ch.archived) continue
            const b = bucket([ch.name, t.name, t.name + " " + ch.name])
            if (b < 0) continue
            cands.push({ id: ch.id, b: b, horizon: ch.horizon_ms || 0, aff: ch.general ? affinity(t.thread_id || ch.id, "UTMean", 0) : affinity(ch.id, "UCMean", 0), row: { kind: "channel", thread: ch.id, group: t.id, title: ch.name, sub: t.name, time: ch.last_active || "" } })
        }
        // Teams' weighted relevance (gotoRelevanceWeights 33/33/34): the
        // match rank scaled over the candidates, recency 0.97 per hour since
        // you read it, affinity. Its sort is stable over the candidates in
        // match-bucket order, each bucket in its conversation store's order
        // (by conversation id): conversations that score the same, such as
        // never-read chats with no affinity (recency and affinity 0), keep
        // that order (seen on winpc 2026-11-29: "and" lists the five
        // unnamed "OST and OST Test 3" chats by id).
        cands.sort((a, b) => a.b - b.b || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0))
        const ranks = cands.map(x => 7 - x.b)
        const lo = Math.min.apply(null, ranks), hi = Math.max.apply(null, ranks)
        cands.forEach((x, i) => {
            const m = hi > lo ? (ranks[i] - lo) / (hi - lo) : 0
            const r = x.horizon > 0 ? Math.pow(0.97, (now - x.horizon) / 3600000) : 0
            x.score = (33 * m + 33 * r + 34 * x.aff) / 100
            x.i = i
        })
        cands.sort((a, b) => b.score - a.score || a.i - b.i)
        const convs = cands.slice(0, 10).map(x => x.row)
        for (const r of convs) if (r.kind === "person") shown[key(r.mri)] = true
        // More of your top people for the places left, two after every
        // three conversations (enableReorderGotoSuggestions).
        const more = tops.slice(2).filter(p => !shown[key(p.mri)]).slice(0, Math.max(0, 8 - convs.length)).map(asPerson)
        const out = people.slice()
        for (let i = 0, j = 0; i < convs.length || j < more.length; i += 3, j += 2)
            out.push.apply(out, convs.slice(i, i + 3).concat(more.slice(j, j + 2)))
        const seen = {}
        return out.filter(r => { const k = r.kind === "person" ? key(r.mri) : r.thread; if (seen[k]) return false; seen[k] = true; return true }).slice(0, 10)
    }
    function gotoMode() {
        backend.loadGotoAffinity()
        backend.loadGotoPeople()
        root.gotoOn = true
        field.text = ""; root.kqlPicks = []
        root.searchOpen = true
        field.forceActiveFocus()
        root.askSuggestions()
    }
    function leaveGoto() { root.gotoOn = false; field.text = ""; root.askSuggestions() }

    // Search suggestions (Teams' powerbar, SearchSuggest.qml): asked as the
    // box gets focus with nothing typed, and as you type.
    SearchSuggest {
        id: suggestions
        visible: field.activeFocus || root.keepSuggestionsOpen
        z: 100
        x: search.x; y: search.y + search.height + 2
        width: search.width
        maxHeight: Math.round((root.Window.window ? root.Window.window.height : 680) * 0.7)
        query: root.box.picker ? root.box.picker.q : root.gotoOn ? field.text.trim() : root.searchWords
        scope: root.searchScope
        mode: root.suggestMode
        key: root.suggestKey
        pillList: root.suggestMode === "plain" && !root.pcsPerson ? [] : root.pillList
        local: root.localGroups
        interim: root.interimGroups
        // (Teams' Messages pill with only an in: place shows no Press Enter.)
        enterShown: !!root.searchWords || root.box.active.some(k => k.kw === "from" || (k.kw === "in" && root.searchScope !== "messages") || k.kw === "filetype")
        reply: root.reply
        chats: root.chats
        copilot: root.copilotSearch
        readonly property var items: options
        // Opening asks again: nothing typed (Teams asks on every focus), or
        // words the last answer wasn't for (a picked search put them there).
        onVisibleChanged: if (visible && (!field.text.trim() || String((reply || {}).query || "").trim() !== root.suggestKey.trim())) root.askSuggestions()
        function choose(item) { root.pick(item) }
        onActivate: item => root.pick(item)
        onPickScope: key => root.setScope(key)
        onPickPill: p => {
            if (p.kind === "scope") root.setScope(p.chosen ? "" : p.key)
            else if (p.kind === "chosen") root.removeToken(p.token)
            else if (p.kind === "pcs") root.addPick(root.personPick(p.person, "from"), true)
            else if (p.kind === "nested") {
                if (p.kw.indexOf("has:") === 0) root.addPick({ kw: "has", token: p.kw, label: root.filterLabel(p.kw) }, false)
                else root.setBox(field.text.replace(/\s+$/, "") + " " + p.kw + ":")
            }
        }
        onAction: (item, act) => root.rowAction(item, act)
        onFeedback: kind => root.searchFeedback(kind, root.searchWords)
    }
    // Put text in the box (a pill, a pick) and ask for its suggestions.
    function setBox(t) {
        field.text = t
        field.cursorPosition = t.length
        field.forceActiveFocus()
        root.askSuggestions()
    }
    // A scope pill: "is:<Domain>" after what's there (Teams writes it
    // after the words); its ×: the scope and its own filters go.
    function setScope(key) {
        if (key) {
            const rest = field.text.replace(root.scopeRe, " ").replace(/\s+$/, "")
            root.setBox((rest.trim() ? rest + " " : "") + "is:" + root.scopeKeys[key] + " ")
            return
        }
        let t = field.text.replace(root.scopeRe, " ")
        for (const k of root.box.active) if (k.kw === "filetype" || k.kw === "has") t = t.replace(k.token, " ")
        root.kqlPicks = root.kqlPicks.filter(k => k.kw === "from" || k.kw === "in")
        root.setBox(t.replace(/\s+/g, " ").replace(/^\s+/, ""))
    }
    function removeToken(token) {
        root.kqlPicks = root.kqlPicks.filter(k => k.token !== token)
        root.setBox(field.text.replace(token, " ").replace(/\s+/g, " ").replace(/^\s+/, ""))
    }
    // A picked person or place as a filter (a picker's row; the
    // from:<person> pill).
    function personPick(p, kw) {
        const name = p.plain_name || p.name || p.title || ""
        return { kw: kw, token: kw + ":" + name, label: kw + ":" + name, name: name, photo: p.mri || "",
                 data: { kw: kw, kind: "person", name: name, mail: p.mail || p.upn || "", mri: p.mri || "", oid: p.oid || String(p.mri || "").split(":").pop(), sub: p.sub || "" } }
    }
    function placePick(it) {
        const kind = it.kind === "person" ? "person" : it.kind === "channel" ? "channel" : it.kind === "team" ? "team" : "chat"
        if (kind === "person") return root.personPick(it, "in")
        const name = kind === "chat" ? suggestions.chatName(it) : (it.title || "")
        return { kw: "in", token: "in:" + name, label: "in:" + name, name: name, square: kind !== "chat",
                 photo: kind === "chat" ? (it.meeting ? "" : "chat:" + it.thread) : it.group ? "team:" + it.group : "",
                 data: { kw: "in", kind: kind, name: name, thread: it.thread || "", group: it.group || "", ctype: it.ctype || "" } }
    }
    // A filter picked: its token replaces what the picker had in the box
    // (`replaceWords`: the from:<person> pill takes the words' place).
    function addPick(k, replaceWords) {
        let t = field.text
        const b = root.box
        if (b.picker) {
            // (The picker is the box's last operator; picked ones before it
            // may use the same word.)
            const i = t.toLowerCase().lastIndexOf(b.picker.kw + ":")
            if (i >= 0) t = t.slice(0, i)
        } else if (replaceWords && b.words) {
            const i = t.lastIndexOf(b.words)
            if (i >= 0) t = t.slice(0, i) + t.slice(i + b.words.length)
        }
        root.kqlPicks = root.kqlPicks.filter(x => x.token !== k.token).concat([k])
        t = t.replace(/\s+$/, "")
        root.setBox((t.trim() ? t + " " : "") + k.token + " ")
    }
    function submit(text, filters) {
        root.keepSuggestionsOpen = false
        field.text = text
        field.focus = false
        root.searchSubmitted(text, filters || null)
    }
    // The results page's filters for the picked KQL filters (Person ▾,
    // In ▾, File Type ▾, More ▾).
    function resultFilters() {
        const b = root.box, f = {}
        for (const k of b.active) {
            const d = k.data || {}
            if (k.kw === "from") f.person = { name: d.name, mail: d.mail || "", mri: d.mri || "", from: true }
            else if (k.kw === "in" && d.kind === "person") {
                const thread = root.oneOnOneThread(d.mri || ("8:orgid:" + d.oid))
                if (thread) f.inPlace = { kind: "chat", thread: thread, group: "", name: d.name }
            } else if (k.kw === "in") f.inPlace = { kind: d.kind, thread: d.thread, group: d.group || "", name: d.name }
            else if (k.kw === "filetype") f.fileType = (root.fileTypes.find(t => t.value === k.value) || {}).key || ""
            else if (k.token === "has:@Mentions") f.mentions = true
            else if (k.token === "has:Attachments") f.attachment = true
        }
        return Object.keys(f).length ? f : null
    }
    // Enter: the picked row, else the results (with the filters).
    function enter() {
        const o = suggestions.current >= 0 ? suggestions.options[suggestions.current] : null
        if (o) { root.pick(o); return }
        root.submitResults()
    }
    // The results for the box (the footer's Press Enter, Enter with no row
    // picked), with its filters.
    function submitResults() {
        if (root.gotoOn) { const t = field.text.trim(); if (t) { root.gotoOn = false; root.submit(t) } return }
        if (root.kqlMode) {
            const f = root.resultFilters()
            if (!root.searchWords && !f) return
            const words = root.searchWords + (root.searchScope ? " is:" + root.scopeKeys[root.searchScope] : "")
            root.keepSuggestionsOpen = false
            field.focus = false
            root.searchSubmitted(words.trim(), f)
            return
        }
        if (!root.searchWords) return
        root.submit(field.text)
    }
    // A person's 1:1 chat: the one in the chat list (yours: the notes), else
    // Teams' id for it (19:<oid>_<oid>@unq.gbl.spaces, the two object ids
    // in order).
    function oneOnOneThread(mri) {
        const m = String(mri || "").toLowerCase()
        const c = root.chats.find(c => !c.isGroup && !c.meeting && String(c.peerMri || "").toLowerCase() === m)
        if (c) return c.id
        const me = root.chats.find(c => c.isSelf)
        const mine = me ? String(me.peerMri || "").split(":").pop().toLowerCase() : ""
        const theirs = m.indexOf("8:orgid:") === 0 ? m.split(":").pop() : ""
        if (!mine || !theirs) return ""
        return "19:" + [mine, theirs].sort().join("_") + "@unq.gbl.spaces"
    }
    // A row's secondary action (Teams' hostAppActions for them).
    function rowAction(item, act) {
        const close = () => { root.keepSuggestionsOpen = false; field.text = ""; root.kqlPicks = []; field.focus = false }
        switch (act) {
        case "popout":
            if (item.kind === "person") root.popOutPerson(item.mri || ("8:orgid:" + item.oid), item.plain_name || item.name, root.oneOnOneThread(item.mri || ("8:orgid:" + item.oid)))
            else root.popOutChat(item.thread, item.kind === "chat" ? suggestions.chatName(item) : item.title)
            break
        case "card": root.showContactCard(item.mri || ("8:orgid:" + item.oid)); break
        case "pcs":
            close(); field.text = item.plain_name || item.name
            root.searchPerson({ name: item.plain_name || item.name, mail: item.mail || item.upn || "", mri: item.mri || "", from: false })
            return
        case "copylink":
            if (item.kind === "file") backend.copyText(item.url)
            else backend.copyText("https://teams.microsoft.com/l/channel/" + encodeURIComponent(item.thread) + "/" + encodeURIComponent(item.title) + "?groupId=" + (item.group || ""))
            return
        case "meetingchat": root.openChat(item.thread, item.title); break
        case "join": root.joinMeeting(item.join, item.title); break
        case "recap": root.openMeetingRecap(item.thread, item.title, item.uid || "", item.start || "", item.end || ""); break
        default: return
        }
        close()
    }
    // A suggestion picked (Teams' hostAppActions): people and chats open
    // their chat, teams and channels the channel, files the file, meetings
    // their details, messages the chat at the message; a recent or
    // suggested search, "See more messages" and Enter run the search. A
    // picker's row becomes a filter; go-to mode's opens and leaves.
    function pick(item) {
        if (item.kql === "from") { root.addPick(root.personPick(item, "from"), false); return }
        if (item.kql === "in") { root.addPick(root.placePick(item), false); return }
        if (item.kind === "filetype") { root.addPick({ kw: "filetype", token: "filetype:" + item.label, label: "filetype:" + item.value, value: item.value, icon: suggestions.fileIcon(item.ext) }, false); return }
        const done = () => { root.keepSuggestionsOpen = false; field.text = ""; root.kqlPicks = []; root.gotoOn = false; field.focus = false }
        const terms = root.searchWords.split(/\s+/).filter(w => !!w)
        switch (item.kind) {
        case "copilot": root.keepSuggestionsOpen = false; field.focus = false; root.askCopilot(item.title); return
        case "person": if (item.chat) root.openChat(item.chat, item.plain_name || item.name); else root.openPerson(item.oid, item.plain_name || item.name); break
        case "chat": root.openChat(item.thread, suggestions.chatName(item)); break
        case "team": case "channel": root.openChat(item.thread, item.title); break
        case "file": backend.openFile(item.url, item.title, ""); break
        case "community": backend.openExternal("https://web.yammer.com/main/groups/" + encodeURIComponent(item.id)); break
        case "event": root.openMeeting(item.join || "", item.uid || "", item.start || ""); break
        case "message": case "image": root.openMessage(item.thread, item.id, item.parent || "", !!item.channel, terms); break
        // A recent or suggested search keeps a chosen scope ("is:Files").
        case "text": root.submit((item.query || item.title) + (root.searchScope ? " is:" + root.scopeKeys[root.searchScope] : "")); return
        // "<person> in all results": the results with that person.
        case "pcs":
            root.keepSuggestionsOpen = false; field.text = item.title; field.focus = false
            root.searchPerson({ name: item.title, mail: item.mail || "", mri: item.mri || "", from: false })
            return
        case "seemore":
            // (With the box's filters: a person's or a place's messages.)
            if (item.from || root.kqlMode) { root.keepSuggestionsOpen = false; field.focus = false; root.searchSubmitted((item.query + " is:Messages").trim(), root.resultFilters()); return }
            root.submit(item.query + " is:Messages"); return
        case "enter": root.submitResults(); return
        case "tip": root.gotoMode(); return
        default: return
        }
        done()
    }

    BarButton {
        id: moreButton
        visible: !premiumPill.visible
        icon: "more-20"
        anchors.right: profile.left; anchors.rightMargin: 5
        anchors.verticalCenter: parent.verticalCenter
        Accessible.name: qsTr("Settings and more")
        onClicked: moreMenu.visible = !moreMenu.visible
    }
    // With Teams Premium's pill (api::premium::entry: a trial's "N days
    // left"; "Get Premium" during a promo, or for 14 days from when it
    // first shows after a trial ended — on a device that showed the trial,
    // only once its end date has passed) Teams turns Settings and more
    // into a bordered button (measured on winpc
    // 2026-11-15): 31.33 tall, white, 0.67 #D1D1D1, radius 4; the premium
    // glyph (16) 8.67 in, "60 days left" / "Get Premium" (14 semibold) 6
    // after it, then ··· (20) 6 after that, 8.67 from the right edge, which
    // stays where the plain button's is.
    // The label is Teams' more_options_menu_premium_trial_days ("{{days}}
    // days left"), which has no singular: Teams fills it with {days}, not an
    // i18next count, so its last day reads "1 days left" too (async-entry's
    // dnt(), Teams 26304).
    // Teams renders the pill only in a window at least 1280 px wide (its
    // more-options button's Bnt: 947 where Teams draws its own window
    // controls, which Teams desktop on Windows doesn't) and not in its
    // first 120 s (Ose(12e4)); otherwise it's the plain ···, and the pill's
    // device marks wait until it shows (async-entry Wse/Dse, Teams 26304;
    // seen on testpc1: plain ··· at 1024 px).
    property bool premiumPillDue: false
    Timer { interval: 120000; running: true; onTriggered: root.premiumPillDue = true }
    readonly property bool premiumPillShown: premiumPill.visible
    signal premiumPillShowed()
    Rectangle {
        id: premiumPill
        visible: root.premiumPill !== "" && root.premiumPillDue && root.width >= 1280
        onVisibleChanged: if (visible) root.premiumPillShowed()
        readonly property string label: root.premiumPill === "days" ? qsTr("%1 days left").arg(root.premiumDaysLeft) : qsTr("Get Premium")
        anchors.right: moreButton.right
        anchors.verticalCenter: parent.verticalCenter
        width: pillRow.implicitWidth + 17.33; height: 31.33; radius: 4
        color: pillHover.hovered ? theme.menuHover : theme.surface
        border.color: theme.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
        Row {
            id: pillRow
            x: 8.67; anchors.verticalCenter: parent.verticalCenter
            spacing: 6
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "premium-16"; size: 16; color: theme.onFill(premiumPill, theme.text) }
            Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: premiumPill.label; font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.onFill(premiumPill, theme.text) }
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "more-horizontal-20"; size: 20; color: theme.onFill(premiumPill, theme.text) }
        }
        HoverHandler { id: pillHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: moreMenu.visible = !moreMenu.visible }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Settings and more")
        Accessible.description: root.premiumPill === "days" ? qsTr("There are %1 days left in your premium trial").arg(root.premiumDaysLeft) : qsTr("Start your free 60 day Teams Premium trial")
        Accessible.onPressAction: moreMenu.visible = !moreMenu.visible
    }
    // "Settings and more", as Teams' (measured on winpc 2026-11-15): a
    // 238.47-wide popover centred under the button, 8 below it (radius 4,
    // padding 4, the depth-16 shadow); 32-tall rows 2 apart (radius 4, a
    // 20 px icon 6 in, the label 14 #424242 at 30, shortcuts 12 #616161
    // right-aligned 8 in); dividers across the whole popover with 4 above
    // and below. The Zoom row: "Zoom" 8 in, then Zoom out, "(100)%", Zoom
    // in and Reset (24 x 23.33 buttons, 8 apart) right-aligned. Get the
    // mobile app ends with Teams' "New" pill. Unlock Teams Premium shows
    // while you can start Teams' Premium trial.
    property int zoomPercent: 100
    /// Teams Premium's pill: "days" (N days left), "get" (Get Premium) or
    /// "" (the plain ···).
    property string premiumPill: ""
    /// Its ··· menu row: "unlock" (Unlock Teams Premium), "benefits"
    /// (Teams Premium benefits, in a trial), "get" (Get Teams Premium,
    /// after one) or "" (none).
    property string premiumMenu: ""
    /// Teams' separate Teams Premium benefits row (a Premium licence not
    /// in an active trial).
    property bool premiumBenefitsRow: false
    /// Days left in the trial (the button's "N days left").
    property int premiumDaysLeft: 0
    signal zoomOut()
    signal zoomIn()
    signal zoomReset()
    signal openPremium(string kind)
    signal openCast()
    signal openDownloads()
    signal openMobileApp()
    /// A personal account's Settings and more (Teams desktop 26304 with
    /// OST Personal 2): Upgrade first, then Pin window on top, Settings,
    /// Zoom, Help, Feedback, Keyboard shortcuts, Get the mobile app, Teams
    /// Insider and What's new; no Cast, Downloads or Teams Premium.
    signal openUpgrade()
    signal openInsider()
    signal openWhatsNew()
    // The title bar's flyouts (Settings and more, Feedback ▸, the profile
    // flyout), as Teams' popovers: Esc closes them (Teams desktop 26304:
    // Esc, then a click in the conversation, closed both) and so does a
    // press anywhere else, which still goes on to what's there. Each is a
    // Popup in its own button (CloseOnPressOutsideParent), so the button's
    // click toggles it instead of closing and opening it again; it takes
    // the keyboard while open and gives it back when it closes.
    component TitleFlyout: Popup {
        visible: false
        padding: 0
        focus: true
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent
        background: null
    }
    TitleFlyout {
        id: moreMenu
        width: 238.47; height: moreCol.implicitHeight + 9.33
        readonly property Item anchorButton: premiumPill.visible ? premiumPill : moreButton
        parent: anchorButton
        x: anchorButton.width / 2 - width / 2
        y: anchorButton.height + 8
        onVisibleChanged: if (!visible) feedbackMenu.visible = false
        contentItem: FluentSurface {
            id: moreSurface
            depth: 16; radius: 4; color: theme.menu
            component MenuRow: Rectangle {
                id: mr
                property string icon
                property string label
                property string keys
                property bool checked: false
                /// Opens a submenu (Feedback ▸) instead of picking.
                property bool submenu: false
                property real labelX: 30
                property bool pill: false
                signal picked()
                width: moreCol.width; height: 32; radius: 4
                color: mrh.hovered || (submenu && feedbackMenu.visible) ? theme.rowHover : "transparent"
                FluentIcon { x: 6; anchors.verticalCenter: parent.verticalCenter; name: mr.icon; size: 20; color: theme.onFill(mr, mr.checked ? theme.brand : theme.textStrong) }
                Text { x: mr.labelX; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: mr.label; font.family: theme.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: theme.onFill(mr, mrh.hovered ? theme.text : theme.textStrong) }
                Text { visible: !!mr.keys; anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: mr.keys; font.family: theme.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: theme.onFill(mr, theme.textSecondary) }
                FluentIcon { visible: mr.submenu; anchors.right: parent.right; anchors.rightMargin: 6; anchors.verticalCenter: parent.verticalCenter; name: "chevron-right-20"; size: 20; color: theme.onFill(mr, theme.textStrong) }
                Rectangle {
                    id: hcFill1
                    visible: mr.pill
                    anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter
                    width: 36.66; height: 20; radius: 10
                    color: theme.brandFill
                    Text { anchors.centerIn: parent; text: qsTr("New"); font.family: theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: theme.onFill(hcFill1, theme.textOnBrand) }
                }
                HoverHandler { id: mrh; cursorShape: Qt.PointingHandCursor; onHoveredChanged: if (hovered) feedbackMenu.showFor(mr.submenu ? mr : null) }
                TapHandler { onTapped: { if (mr.submenu) { feedbackMenu.showFor(mr); return } moreMenu.visible = false; mr.picked() } }
                Accessible.role: Accessible.MenuItem
                Accessible.name: mr.label
                Accessible.onPressAction: { if (mr.submenu) feedbackMenu.showFor(mr); else { moreMenu.visible = false; mr.picked() } }
            }
            component MenuDivider: Item {
                width: moreCol.width; height: 8.67
                Rectangle { x: -4.67; y: 4; width: moreMenu.width; height: Math.max(0.67, 1 / Screen.devicePixelRatio); antialiasing: true; color: theme.pick("#E0E0E0", "#3D3D3D", "#000000") }
            }
            component ZoomButton: Rectangle {
                id: zb
                property string icon
                property string label
                signal picked()
                width: 24; height: 23.33; radius: 4
                color: zbh.hovered ? theme.rowHover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: zb.icon; size: 20; color: theme.onFill(zb, theme.textStrong) }
                HoverHandler { id: zbh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: zb.picked() }
                ToolTip.visible: zbh.hovered; ToolTip.delay: 500; ToolTip.text: zb.label
                Accessible.role: Accessible.MenuItem
                Accessible.name: zb.label
                Accessible.onPressAction: zb.picked()
            }
            Column {
                id: moreCol
                x: 4.67; y: 4.67; width: parent.width - 9.33
                spacing: 2
                // Teams Premium: one row (Teams' "promo" item), then Teams
                // Premium benefits for a Premium licence outside a trial.
                MenuRow { visible: backend.personalAccount; icon: "premium-24"; label: qsTr("Upgrade"); onPicked: root.openUpgrade() }
                MenuDivider { visible: backend.personalAccount }
                MenuRow { visible: root.premiumMenu === "unlock" && !backend.personalAccount; icon: "premium-20"; label: qsTr("Unlock Teams Premium"); onPicked: root.openPremium("offer") }
                MenuRow { visible: root.premiumMenu === "get" && !backend.personalAccount; icon: "premium-20"; label: qsTr("Get Teams Premium"); onPicked: root.openPremium("get") }
                MenuRow { visible: root.premiumMenu === "benefits" && !backend.personalAccount; icon: "premium-20"; label: qsTr("Teams Premium benefits"); onPicked: root.openPremium("home") }
                MenuRow { visible: root.premiumBenefitsRow && !backend.personalAccount; icon: "premium-20"; label: qsTr("Teams Premium benefits"); onPicked: root.openPremium("home") }
                MenuDivider { visible: (root.premiumMenu !== "" || root.premiumBenefitsRow) && !backend.personalAccount }
                MenuRow { icon: "pin-20"; label: root.pinned ? qsTr("Unpin window") : qsTr("Pin window on top"); keys: "Ctrl+Shift+T"; checked: root.pinned; onPicked: root.togglePin() }
                MenuRow { icon: "settings-20"; label: qsTr("Settings"); keys: "Ctrl+,"; onPicked: root.openSettings() }
                MenuRow { visible: !backend.personalAccount; icon: "cast-20"; label: qsTr("Cast"); onPicked: root.openCast() }
                MenuRow { visible: !backend.personalAccount; icon: "arrow-download-20"; label: qsTr("Downloads"); onPicked: root.openDownloads() }
                MenuDivider {}
                Item {
                    width: moreCol.width; height: 27.33
                    Text { x: 8; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Zoom"); font.family: theme.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: theme.textStrong }
                    Row {
                        anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter
                        spacing: 8
                        ZoomButton { icon: "subtract-20"; label: qsTr("Zoom out"); onPicked: root.zoomOut() }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            textFormat: Text.PlainText
                            text: "(" + root.zoomPercent + ")%"
                            font.family: theme.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: theme.textStrong
                            Accessible.role: Accessible.StaticText
                            Accessible.name: qsTr("Zoom %1%").arg(root.zoomPercent)
                        }
                        ZoomButton { icon: "add-20"; label: qsTr("Zoom in"); onPicked: root.zoomIn() }
                        ZoomButton { icon: "page-fit-20"; label: qsTr("Reset zoom"); onPicked: root.zoomReset() }
                    }
                }
                MenuDivider {}
                MenuRow { icon: "question-circle-20"; label: qsTr("Help"); keys: "F1"; onPicked: root.openHelp() }
                MenuRow { id: feedbackRow; icon: "person-feedback-20"; label: qsTr("Feedback"); submenu: true }
                MenuRow { icon: "keyboard-20"; label: qsTr("Keyboard shortcuts"); keys: "Ctrl+."; onPicked: root.openShortcuts() }
                MenuRow { icon: "phone-20"; label: qsTr("Get the mobile app"); labelX: 32; pill: true; onPicked: root.openMobileApp() }
                MenuDivider { visible: backend.personalAccount }
                MenuRow { visible: backend.personalAccount; icon: "person-heart-20"; label: qsTr("Teams Insider"); pill: true; onPicked: root.openInsider() }
                MenuDivider { visible: backend.personalAccount }
                MenuRow { visible: backend.personalAccount; icon: "sparkle-20"; label: qsTr("What's new"); onPicked: root.openWhatsNew() }
            }
        }
    }
    function moreMenuForTest(open) { moreMenu.visible = open !== false; return moreMenu }
    // (--flyouts-test: the buttons and their flyouts.)
    readonly property Item moreButtonForTest: moreMenu.anchorButton
    readonly property Item profileButtonForTest: profile
    readonly property var profileFlyoutForTest: menu
    readonly property var settingsFlyoutForTest: moreMenu
    // Feedback ▸ (Teams' submenu, 245.4 wide, opening to the left with its
    // first row level with Feedback): Report a problem (Ctrl+Alt+Shift+R),
    // Give a compliment, Suggest a feature.
    // A popup in Settings and more (pressing in that menu leaves it open; a
    // press anywhere else closes both). It doesn't take the keyboard: Esc
    // closes Settings and more with it.
    TitleFlyout {
        id: feedbackMenu
        parent: moreSurface
        focus: false
        closePolicy: Popup.CloseOnPressOutsideParent
        width: 245.4; height: feedbackCol.implicitHeight + 8
        function showFor(row) {
            if (!row) { visible = false; return }
            x = -width + 4; y = row.mapToItem(moreSurface, 0, 0).y - 4
            visible = true
        }
        contentItem: Rectangle {
            radius: 8
            color: theme.menu
            border.color: theme.dividerSoft
            Column {
                id: feedbackCol
                x: 4; y: 4; width: parent.width - 8
                Repeater {
                    model: [{ key: "problem", icon: "bug-20", label: qsTr("Report a problem"), keys: "Ctrl+Alt+Shift+R" },
                            { key: "compliment", icon: "heart-20", label: qsTr("Give a compliment"), keys: "" },
                            { key: "suggest", icon: "microscope-20", label: qsTr("Suggest a feature"), keys: "" }]
                    Rectangle {
                        id: hcFill2
                        required property var modelData
                        width: feedbackCol.width; height: 36; radius: theme.radius
                        color: fbh.hovered ? theme.rowHover : "transparent"
                        FluentIcon { x: 12; anchors.verticalCenter: parent.verticalCenter; name: parent.modelData.icon; size: 20; color: theme.onFill(hcFill2, theme.textStrong) }
                        Text { x: 44; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: parent.modelData.label; font.family: theme.font; font.pixelSize: theme.base; color: theme.onFill(hcFill2, theme.text) }
                        Text { anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: parent.modelData.keys; font.family: theme.font; font.pixelSize: theme.small; color: theme.onFill(hcFill2, theme.textSecondary) }
                        HoverHandler { id: fbh; cursorShape: Qt.PointingHandCursor }
                        TapHandler {
                            onTapped: {
                                moreMenu.visible = false
                                if (parent.modelData.key === "suggest") root.suggestFeature()
                                else root.openFeedback(parent.modelData.key)
                            }
                        }
                        Accessible.role: Accessible.MenuItem
                        Accessible.name: modelData.label
                    }
                }
            }
        }
    }
    function feedbackMenuForTest() { moreMenu.visible = true; feedbackMenu.showFor(feedbackRow) }
    // This device's other accounts (refreshed every half minute and when
    // the flyout opens).
    property var otherAccounts: []
    function refreshAccounts() { otherAccounts = JSON.parse(backend.otherAccountsJson()) }
    Timer { interval: 30000; running: true; repeat: true; triggeredOnStart: true; onTriggered: root.refreshAccounts() }
    // Profile: a 40 px round button around the 28 px avatar. With more
    // accounts (Teams' MTMA, measured on winpc 2026-11-22) it is a 140 x 28
    // pill with the organisation's name (12/16 #424242 at 6.7, cut at
    // 107.9) before the avatar.
    // A personal account's window (Teams for personal use): its profile
    // menu says "Personal" and has no Pause notifications or work location.
    property bool personal: false
    Rectangle {
        id: profile
        // The pill names the org: only a work window next to another work
        // account has one (with only a personal account beside it, Teams
        // keeps the round picture; testpc2, 2026-11-27).
        readonly property bool multi: !root.personal && root.otherAccounts.some(a => !a.personal)
        width: multi ? 140 : 40; height: multi ? 28 : 40; radius: height / 2
        anchors.right: controls.left; anchors.rightMargin: root.windowButtons ? 8 : 0
        anchors.verticalCenter: parent.verticalCenter
        color: profileHover.hovered ? theme.titleHover : "transparent"
        HoverHandler { id: profileHover }
        TapHandler { onTapped: menu.visible = !menu.visible }
        Accessible.name: multi ? qsTr("Your profile, status %1 for %2 in %3").arg(root.statusLabel(root.presence)).arg(root.userMail).arg(root.orgName) : qsTr("Your profile")
        Text {
            visible: profile.multi
            x: 6.7; anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, 107.9); elide: Text.ElideRight
            textFormat: Text.PlainText
            text: root.orgName
            font.family: theme.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
            color: theme.textStrong
        }
        Avatar {
            id: avatar
            anchors.centerIn: profile.multi ? undefined : parent
            anchors.verticalCenter: parent.verticalCenter
            x: profile.multi ? parent.width - 23.1 : (parent.width - width) / 2
            name: root.userName || "?"
            photoId: "me"
            size: 28
            presence: root.presence
        }
    }

    // Window buttons: 44 px columns (measured), glyphs drawn like the
    // system ones.
    Row {
        id: controls
        anchors.right: parent.right
        height: parent.height
        width: root.windowButtons ? 132 : 6
        visible: root.windowButtons
        component CaptionButton: Rectangle {
            id: cap
            property string kind
            property bool danger: false
            signal clicked()
            width: 44; height: parent.height
            color: capHover.hovered ? (danger ? theme.hc("#C42B1C", "#1AEBFF") : theme.titleHover) : "transparent"
            HoverHandler { id: capHover }
            TapHandler { onTapped: cap.clicked() }
            Canvas {
                id: glyphs
                anchors.centerIn: parent
                width: 12; height: 12
                property color ink: capHover.hovered && cap.danger ? "white" : theme.titleIcon
                property bool maximized: root.Window.window ? root.Window.window.visibility === Window.Maximized : false
                onInkChanged: requestPaint()
                onMaximizedChanged: requestPaint()
                onPaint: {
                    const c = getContext("2d")
                    c.reset()
                    c.strokeStyle = ink
                    c.lineWidth = 1
                    c.beginPath()
                    if (cap.kind === "min") {
                        c.moveTo(1, 6.5); c.lineTo(11, 6.5)
                    } else if (cap.kind === "max") {
                        if (maximized) {
                            c.roundedRect(1.5, 3.5, 7, 7, 1.5, 1.5)
                            c.moveTo(3.5, 1.5); c.lineTo(9, 1.5)
                            c.arcTo(10.5, 1.5, 10.5, 3, 1.5); c.lineTo(10.5, 8.5)
                        } else {
                            c.roundedRect(1.5, 1.5, 9, 9, 1.5, 1.5)
                        }
                    } else {
                        c.moveTo(1.5, 1.5); c.lineTo(10.5, 10.5)
                        c.moveTo(10.5, 1.5); c.lineTo(1.5, 10.5)
                    }
                    c.stroke()
                }
            }
        }
        CaptionButton {
            kind: "min"; Accessible.name: qsTr("Minimize")
            onClicked: if (root.Window.window) root.Window.window.showMinimized()
        }
        CaptionButton {
            kind: "max"; Accessible.name: qsTr("Maximize")
            onClicked: {
                const w = root.Window.window
                if (w) w.visibility = w.visibility === Window.Maximized ? Window.Windowed : Window.Maximized
            }
        }
        CaptionButton {
            kind: "close"; danger: true; Accessible.name: qsTr("Close")
            onClicked: if (root.Window.window) root.Window.window.close()
        }
    }

    // Account flyout, as Teams lays it out: organisation and Sign out, your
    // picture, name and e-mail, then your status with its choices.
    property string userMail: ""
    property string orgName: ""
    signal setStatus(string status)
    readonly property var statuses: [
        { key: "Available", label: qsTr("Available") },
        { key: "Busy", label: qsTr("Busy") },
        { key: "DoNotDisturb", label: qsTr("Do not disturb") },
        { key: "BeRightBack", label: qsTr("Be right back") },
        { key: "Away", label: qsTr("Appear away") },
        { key: "Offline", label: qsTr("Appear offline") },
    ]
    function statusLabel(p) {
        const k = (p || "Available").toLowerCase()
        const s = statuses.find(s => s.key.toLowerCase() === k)
        return s ? s.label : (k === "inacall" || k === "inameeting" || k === "busyidle" ? qsTr("Busy") : k === "availableidle" ? qsTr("Available") : p)
    }
    readonly property var presenceInk: ({ available: "#13A10E", away: "#EAA300", busy: "#D13438", dnd: "#D13438", offline: "#616161" })
    function presenceKind(key) {
        const k = key.toLowerCase()
        return k === "available" ? "available" : (k === "away" || k === "berightback") ? "away"
            : k === "busy" ? "busy" : k === "donotdisturb" ? "dnd" : "offline"
    }
    // Pause notifications (Teams' me control, measured on winpc
    // 2026-11-09): Do not disturb until a time. Paused is Do not disturb
    // with an end (the presence service's forcedAvailability.expiry).
    property string statusUntil: ""
    /// Where you work today ("Office", "Remote" or "").
    property string workLocation: ""
    /// Its building and how it was set ({building, source}, JSON).
    property string workLocationDetail: ""
    signal setWorkLocation(string location)
    signal pauseUntil(string iso)
    signal openNotificationSettings()
    readonly property bool paused: (presence || "").toLowerCase() === "donotdisturb" && statusUntil.length > 0
    // Teams' "Until …": the time today, else "Nov 10, 12:02 AM".
    function untilText(iso) {
        const d = new Date(iso), now = new Date()
        const t = theme.time(d)
        return d.toDateString() === now.toDateString() ? t : theme.fmtDate(d, "MMM d") + ", " + t
    }
    readonly property var pauseItems: [
        { label: qsTr("10 minutes"), minutes: 10 }, { label: qsTr("30 minutes"), minutes: 30 }, { label: qsTr("1 hour"), minutes: 60 },
        { label: qsTr("Today"), minutes: -1 }, { label: qsTr("Custom"), custom: true },
        { separator: true }, { label: qsTr("Notifications settings"), icon: "settings-20", settings: true }
    ]
    function pickPause(i) {
        const it = pauseItems[i]
        menu.visible = false
        if (it.settings) { root.openNotificationSettings(); return }
        if (it.custom) { pauseDialog.start(); return }
        let end
        if (it.minutes > 0) end = new Date(Date.now() + it.minutes * 60000)
        else { end = new Date(); end.setHours(23, 59, 59, 999) }
        root.pauseUntil(end.toISOString())
    }
    PauseNotificationsDialog { id: pauseDialog; onSaved: d => root.pauseUntil(d.toISOString()) }
    // Your status message (Set status message), as last saved here.
    property string statusNote: ""
    /// The same with mentions marked (from the presence service).
    property string statusNoteHtml: ""
    property bool statusNotePinned: false
    // Teams' profile flyout: 320 wide, 8 from the window's right and 4
    // under the title bar; its pages replace one another. Like Teams' it
    // closes on Esc and on a press anywhere else (a Popup in the profile
    // button: a press on the button toggles it), and takes the keyboard.
    TitleFlyout {
        id: menu
        property string page: "main"
        width: 320; height: page === "main" ? menuCol.implicitHeight : (page === "duration" ? durationPage.implicitHeight : notePage.implicitHeight) + 8
        parent: profile
        x: root.width - 8 - width - profile.x
        y: root.height + 4 - profile.y
        onVisibleChanged: if (!visible) { statusMenu.close(); pauseMenu.close(); editMenu.close(); workMenu.close(); page = "main" }
        contentItem: Rectangle {
            radius: 8
            color: theme.menu
            border.color: theme.dividerSoft
            Column {
                id: menuCol
                visible: menu.page === "main"
                width: parent.width
                // The organization and Sign out (Teams' me control, read over
                // CDP 2026-11-29): a grid 16 in, its columns 8fr 1fr 7fr, so
                // the name gets 144 px of the 320 flyout, 14/20 bold (700),
                // colorNeutralForeground1, cut with "…"; Sign out 12/16 at
                // the right, 16 in.
                Item {
                    width: parent.width; height: 48
                    Text {
                        id: orgLine
                        x: 16; anchors.verticalCenter: parent.verticalCenter
                        width: (parent.width - 32) * 8 / 16; elide: Text.ElideRight
                        text: root.personal ? qsTr("Personal") : (root.orgName || qsTr("Signed in"))
                        font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.Bold; textFormat: Text.PlainText
                        lineHeight: 20; lineHeightMode: Text.FixedHeight
                        color: theme.text
                    }
                    Text {
                        anchors.right: parent.right; anchors.rightMargin: 16; anchors.verticalCenter: parent.verticalCenter
                        text: qsTr("Sign out")
                        font.family: theme.font; font.pixelSize: theme.small
                        color: theme.textStrong
                        HoverHandler { cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: { menu.visible = false; root.signOut() } }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Sign out")
                    }
                }
                Item {
                    width: parent.width; height: 80
                    Avatar { x: 18; anchors.verticalCenter: parent.verticalCenter; name: root.userName || "?"; size: 56; photoId: "me" }
                    Column {
                        x: 88; anchors.verticalCenter: parent.verticalCenter
                        width: parent.width - 100
                        Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: root.userName; font.family: theme.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: theme.text }
                        Text { visible: root.userMail.length > 0; width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: root.userMail; font.family: theme.font; font.pixelSize: theme.small; color: theme.textStrong }
                        // View account ↗ (opens the Microsoft account page in the
                        // browser, as Teams does); a personal account's is "My
                        // Microsoft account" (account.microsoft.com).
                        Row {
                            spacing: 4
                            readonly property string label: root.personal ? qsTr("My Microsoft account") : qsTr("View account")
                            Text { textFormat: Text.PlainText; text: parent.label; font.family: theme.font; font.pixelSize: theme.small; color: theme.textStrong }
                            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "open-16"; size: 12; color: theme.textStrong }
                            HoverHandler { cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: { menu.visible = false; backend.openExternal(root.personal ? "https://account.microsoft.com/" : "https://myaccount.microsoft.com/") } }
                            Accessible.role: Accessible.Link
                            Accessible.name: label
                        }
                    }
                }
                component FlyoutRow: Rectangle {
                    id: fr
                    property string icon
                    property string label
                    property bool chevron: true
                    property bool active: false
                    property color iconColor: theme.textStrong
                    default property alias lead: frLead.data
                    signal clicked()
                    width: menuCol.width - 8; x: 4; height: 36; radius: theme.radius
                    color: frh.hovered || active ? theme.rowHover : "transparent"
                    Item { id: frLead; x: 78; width: 20; height: 20; anchors.verticalCenter: parent.verticalCenter }
                    FluentIcon { visible: !!fr.icon; x: 78; anchors.verticalCenter: parent.verticalCenter; name: fr.icon; size: 20; color: theme.onFill(fr, fr.iconColor) }
                    Text { x: 108; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: fr.label; font.family: theme.font; font.pixelSize: theme.base; color: theme.onFill(fr, theme.text) }
                    FluentIcon { visible: fr.chevron; anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter; name: "chevron-right-12"; size: 12; color: theme.onFill(fr, theme.textStrong) }
                    HoverHandler { id: frh; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: fr.clicked() }
                    Accessible.role: Accessible.Button
                    Accessible.name: fr.label
                }
                // Your status: the Fluent status menu beside it.
                FlyoutRow {
                    id: statusRow
                    label: root.statusLabel(root.presence)
                    active: statusMenu.opened
                    PresenceBadge { anchors.centerIn: parent; total: 16; presence: root.presence || "Available" }
                    onClicked: statusMenu.opened ? statusMenu.close() : statusMenu.open()
                }
                // Pause notifications ▸ 10 minutes, 30 minutes, 1 hour, Today,
                // Custom | Notifications settings (a submenu to the flyout's
                // left, its top at the row's).
                FlyoutRow {
                    id: pauseRow
                    visible: !root.paused && !root.personal
                    icon: pauseMenu.opened || pauseRowHover.hovered ? "alert-20-filled" : "alert-20"
                    iconColor: pauseMenu.opened || pauseRowHover.hovered ? theme.brand : theme.textStrong
                    label: qsTr("Pause notifications")
                    active: pauseMenu.opened
                    HoverHandler { id: pauseRowHover }
                    onClicked: pauseMenu.opened ? pauseMenu.close() : pauseMenu.open()
                    MenuPopup {
                        id: pauseMenu
                        // (Not FlyoutRow's icon slot, where its default
                        // property would put it.)
                        parent: pauseRow
                        perItemIcons: true
                        x: -4 - implicitWidth + 3; y: 0
                        items: root.pauseItems
                        onPicked: i => root.pickPause(i)
                    }
                }
                // Paused: Teams' card (76 in, 234 x 54, #F5F5F5, radius 4,
                // padding 8): "Notifications paused" (12/20 semibold) and
                // "Until …" (10/10, #424242) 8 under it; on hover or focus Edit
                // pause duration (the same choices, below, end-aligned) and
                // Resume notifications (16 px icons in 20 px buttons, 184 and
                // 206 in, 17 down).
                Item {
                    visible: root.paused && !root.personal
                    width: parent.width; height: 58
                    Rectangle {
                        id: pausedCard
                        x: 76; y: 2; width: 234; height: 54; radius: 4
                        color: theme.pick("#F5F5F5", "#2E2E2E", "#000000")
                        HoverHandler { id: pausedHover }
                        readonly property bool actions: pausedHover.hovered || editPause.activeFocus || resumePause.activeFocus || editMenu.opened
                        Text { x: 8; y: 8; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Notifications paused"); font.family: theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: theme.text }
                        Text { x: 8; y: 36; height: 10; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: qsTr("Until %1").arg(root.statusUntil ? root.untilText(root.statusUntil) : ""); font.family: theme.font; font.pixelSize: 10; color: theme.textStrong }
                        Rectangle {
                            id: editPause
                            x: 184; y: 17; width: 20; height: 20; radius: 4
                            opacity: pausedCard.actions ? 1 : 0
                            color: "transparent"
                            activeFocusOnTab: true
                            FluentIcon { anchors.centerIn: parent; name: editHoverP.hovered || editMenu.opened ? "edit-16-filled" : "edit-16"; size: 16; color: editHoverP.hovered || editMenu.opened ? theme.brand : theme.textStrong }
                            HoverHandler { id: editHoverP; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: editMenu.opened ? editMenu.close() : editMenu.open() }
                            ToolTip.visible: editHoverP.hovered && !editMenu.opened; ToolTip.delay: 500; ToolTip.text: qsTr("Edit pause duration")
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Edit pause duration, Notifications paused, until %1, Your presence was changed to Do not disturb.").arg(root.statusUntil ? root.untilText(root.statusUntil) : "")
                            MenuPopup {
                                id: editMenu
                                perItemIcons: true
                                x: 42 - implicitWidth; y: 20 + 4
                                items: root.pauseItems
                                onPicked: i => root.pickPause(i)
                            }
                        }
                        Rectangle {
                            id: resumePause
                            x: 206; y: 17; width: 20; height: 20; radius: 4
                            opacity: pausedCard.actions ? 1 : 0
                            color: "transparent"
                            activeFocusOnTab: true
                            FluentIcon { anchors.centerIn: parent; name: resumeHover.hovered ? "dismiss-16-filled" : "dismiss-16"; size: 16; color: resumeHover.hovered ? theme.brand : theme.textStrong }
                            HoverHandler { id: resumeHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: root.setStatusUntil("Reset", "Never") }
                            ToolTip.visible: resumeHover.hovered; ToolTip.delay: 500; ToolTip.text: qsTr("Resume notifications")
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Resume notifications")
                        }
                    }
                }
                // Set work location (Teams' places control, measured on winpc
                // 2026-11-10): the row says "Set work location" (location-add),
                // "In the office" (building-checkmark, filled brand) or "Working
                // remotely" (home, filled brand). Its menu (240 wide, centred
                // under the row): "For today" (12/20 semibold #616161, 32
                // tall), Office (building) and Remote (home), icons 12 in and
                // labels 38; once set, a divider and Clear work location
                // (delete, 6 / 32 in). Picking sets it until the end of today.
                FlyoutRow {
                    id: workRow
                    visible: !root.personal
                    readonly property string loc: root.workLocation
                    // A check-in's (or a building you picked) names its
                    // building: Teams' status string "In <building>", or
                    // "Planned in <building>" from the work plan.
                    readonly property var detail: { try { return JSON.parse(root.workLocationDetail || "{}") } catch (e) { return {} } }
                    readonly property string building: loc ? (detail.building || "") : ""
                    // A check-in (VerifiedLocation) shows the regular
                    // building-checkmark in the row's text colour (Teams 26304 on
                    // winpc, 2026-11-23: #424242).
                    readonly property bool verified: loc === "Office" && detail.source === "VerifiedLocation"
                    icon: verified ? "building-checkmark-20" : loc === "Office" ? "building-checkmark-20-filled" : loc === "Remote" ? "home-20-filled" : "location-add-20"
                    iconColor: (loc === "Office" && !verified) || loc === "Remote" || workMenu.opened ? theme.brand : theme.textStrong
                    label: building && (detail.source === "VerifiedLocation" || detail.source === "ForcedLocation") ? qsTr("In %1").arg(building)
                        : building && detail.source === "ScheduledLocation" ? qsTr("Planned in %1").arg(building)
                        : loc === "Office" ? qsTr("In the office") : loc === "Remote" ? qsTr("Working remotely") : qsTr("Set work location")
                    active: workMenu.opened
                    onClicked: workMenu.opened ? workMenu.close() : workMenu.open()
                    Accessible.name: qsTr("Your current work location: %1").arg(label)
                    Popup {
                        id: workMenu
                        parent: workRow
                        x: (workRow.width - width) / 2; y: workRow.height
                        width: 240; padding: 4
                        background: FluentSurface { depth: 16; radius: 4; color: theme.menu }
                        contentItem: Column {
                            Text { width: parent.width; height: 32; leftPadding: 12; verticalAlignment: Text.AlignVCenter; text: qsTr("For today"); font.family: theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: theme.textSecondary }
                            Repeater {
                                model: [{ key: "Office", label: qsTr("Office"), icon: "building-20" }, { key: "Remote", label: qsTr("Remote"), icon: "home-20" }]
                                WorkItem { required property var modelData; iconX: 12; labelX: 38; icon: modelData.icon; label: modelData.label; onClicked: { menu.visible = false; root.setWorkLocation(modelData.key) } }
                            }
                            Item { visible: !!workRow.loc; width: parent.width; height: 8.6; Rectangle { x: -4; width: 240; height: 0.67; anchors.verticalCenter: parent.verticalCenter; color: theme.divider } }
                            WorkItem { visible: !!workRow.loc; iconX: 6; labelX: 32; icon: "delete-20"; label: qsTr("Clear work location"); onClicked: { menu.visible = false; root.setWorkLocation("") } }
                        }
                        component WorkItem: Rectangle {
                            id: wi
                            property real iconX
                            property real labelX
                            property string icon
                            property string label
                            signal clicked()
                            width: 230.7; height: 32; radius: 4
                            color: wiHover.hovered ? theme.menuHover : "transparent"
                            FluentIcon { x: wi.iconX; anchors.verticalCenter: parent.verticalCenter; name: wi.icon; size: 20; color: theme.onFill(wi, theme.textStrong) }
                            Text { x: wi.labelX; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: wi.label; font.family: theme.font; font.pixelSize: 14; color: theme.onFill(wi, theme.textStrong) }
                            HoverHandler { id: wiHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: wi.clicked() }
                            Accessible.role: Accessible.MenuItem
                            Accessible.name: wi.label
                        }
                    }
                }
                FlyoutRow {
                    visible: !root.statusNote
                    icon: "status-20"; label: qsTr("Set status message")
                    onClicked: { notePage.start(); menu.page = "note" }
                }
                // Your status message, as Teams shows it here (measured on
                // winpc): a 233-wide #F5F5F5 box, 76 in, its text 14/20 with
                // mentions in brand colour; on hover, edit and delete.
                Item {
                    visible: !!root.statusNote
                    width: parent.width; height: noteBox.height + 8
                    Rectangle {
                        id: noteBox
                        x: 76; y: 4; width: 233; height: Math.max(62, noteShown.implicitHeight + 24); radius: 4
                        color: theme.pick("#F5F5F5", "#2E2E2E", "#000000")
                        Text {
                            id: noteShown
                            x: 12; y: 12; width: parent.width - 24 - (noteHover.hovered ? 56 : 0)
                            wrapMode: Text.Wrap
                            textFormat: Text.RichText
                            text: "<style>.mention, .mention-me { color: " + theme.brandForeground1 + "; }</style>" + (root.statusNoteHtml || theme.esc(root.statusNote))
                            lineHeight: 20; lineHeightMode: Text.FixedHeight
                            font.family: theme.font; font.pixelSize: 14; color: theme.text
                        }
                        HoverHandler { id: noteHover }
                        TapHandler { onTapped: { notePage.start(); menu.page = "note" } }
                        Row {
                            visible: noteHover.hovered
                            anchors.right: parent.right; anchors.rightMargin: 4; y: 4
                            Rectangle {
                                id: hcFill3
                                width: 24; height: 24; radius: 4
                                color: editHover.hovered ? theme.menuHover : "transparent"
                                FluentIcon { anchors.centerIn: parent; name: "edit-20"; size: 16; color: theme.onFill(hcFill3, theme.textSecondary) }
                                HoverHandler { id: editHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: { notePage.start(); menu.page = "note" } }
                                Accessible.role: Accessible.Button; Accessible.name: qsTr("Set status message")
                            }
                            Rectangle {
                                id: hcFill4
                                width: 24; height: 24; radius: 4
                                color: delHover.hovered ? theme.menuHover : "transparent"
                                FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 16; color: theme.onFill(hcFill4, theme.textSecondary) }
                                HoverHandler { id: delHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: root.setStatusNote("", false, "Never") }
                                Accessible.role: Accessible.Button; Accessible.name: qsTr("Delete status message")
                            }
                        }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Your current status message: %1").arg(root.statusNote)
                    }
                }
                // Teams' accounts and orgs (its MTMA flyout, measured on winpc
                // 2026-11-22 with OST Test 2 added): under the white menu a
                // #F5F5F5 band, 80.3 tall per account: the 48 px picture at 16
                // with its 12 px presence at 36, 36, the name 14/600 at 76, 8 and
                // the address 12/16 under it; "Switch to account {upn},  Status
                // {availability}". OST keeps each account in its own profile and
                // window (its own sign-in).
                readonly property var otherAccounts: menu.visible ? root.otherAccounts : []
                Connections { target: menu; function onVisibleChanged() { if (menu.visible) root.refreshAccounts() } }
                Item { visible: menuCol.otherAccounts.length === 0; width: parent.width; height: 10 }
                Repeater {
                    model: menuCol.otherAccounts
                    Rectangle {
                        id: acctRow
                        required property var modelData
                        width: menuCol.width; height: 80.3
                        color: acctHover.hovered ? theme.pick("#EBEBEB", "#333333", "#1AEBFF") : theme.pick("#F5F5F5", "#292929", "#000000")
                        Avatar { x: 16; y: 0.6; size: 48; name: acctRow.modelData.name || acctRow.modelData.upn; photoId: acctRow.modelData.objectId || "" }
                        PresenceBadge { x: 52; y: 36.6; total: 12; presence: acctRow.modelData.availability || "Offline" }
                        Column {
                            x: 76; y: 8.6
                            width: parent.width - 92
                            Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: acctRow.modelData.name || acctRow.modelData.upn; font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: theme.onFill(acctRow, theme.text) }
                            Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: acctRow.modelData.upn; font.family: theme.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: theme.onFill(acctRow, theme.text) }
                        }
                        HoverHandler { id: acctHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: { menu.visible = false; backend.switchAccount(acctRow.modelData.profile) } }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Switch to account %1,  Status %2").arg(acctRow.modelData.upn).arg(root.statusLabel(acctRow.modelData.availability || "Offline"))
                    }
                }
                // Teams' footer (me-control-menu-add-account, measured on winpc
                // 2026-11-21): 65 tall under a 1.3 px #F5F5F5 rule on #F0F0F0,
                // a 32 px round slot at 26 with the 16 px person-add glyph
                // (#616161), "Add another account" 14/600 at 76.
                Rectangle {
                    id: addAcct
                    width: parent.width; height: 66.3
                    color: addHover.hovered ? theme.pick("#E0E0E0", "#3D3D3D", "#1AEBFF") : theme.pick("#F0F0F0", "#1F1F1F", "#000000")
                    bottomLeftRadius: 8; bottomRightRadius: 8
                    Rectangle { width: parent.width; height: 1.3; color: theme.pick("#F5F5F5", "#2E2E2E", "#FFFFFF") }
                    // Teams' 32 px round slot (#E6E6E6) with the glyph.
                    Rectangle {
                        x: 26; y: 1.3 + (65 - 32) / 2; width: 32; height: 32; radius: 16
                        color: theme.pick("#E6E6E6", "#3D3D3D", "#000000")
                        border.color: theme.highContrast ? "#FFFFFF" : "transparent"; border.width: 0.67
                        FluentIcon { anchors.centerIn: parent; name: "person-add-20"; size: 16; color: theme.onFill(addAcct, theme.textSecondary) }
                    }
                    Text { x: 76; y: 1.3 + (65 - 20) / 2; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Add another account"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.onFill(addAcct, theme.text) }
                    HoverHandler { id: addHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { menu.visible = false; backend.addAccount() } }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Add another account")
                }
            }
            // The status choices, as Teams' menu: the statuses, Duration, Reset status.
            MenuPopup {
                id: statusMenu
                x: 72; y: statusRow.y + statusRow.height + 2
                items: root.statuses.map(s => ({ label: s.label, icon: "presence-" + root.presenceKind(s.key) + "-16",
                                                   iconColor: root.presenceInk[root.presenceKind(s.key)] }))
                    .concat([{ separator: true }, { label: qsTr("Duration"), icon: "clock-20", chevron: true },
                             { separator: true }, { label: qsTr("Reset status"), icon: "arrow-reset-20" }])
                onPicked: i => {
                    const n = root.statuses.length
                    if (i < n) { menu.visible = false; root.setStatus(root.statuses[i].key) }
                    else if (i === n + 1) { durationPage.start(); menu.page = "duration" }
                    else if (i === n + 3) { menu.visible = false; root.setStatus("Reset") }
                }
            }
            // A Fluent dropdown of the flyout's pages (30 tall, as measured).
            // Teams' "Reset status after" / "Clear status message after" trigger
            // (clearStatusMenuTrigger on a Fluent secondary Button): 288 x 30,
            // NeutralBackground3, no border, 14 px regular text at 12, a 20 px
            // chevron 12 from the right; pressed NeutralBackground1Pressed; a 1 px
            // brand bottom border while focused. Its menu (288 wide, radio items)
            // opens on hover after Fluent's 500 ms delay, or on click.
            component Dropdown: Rectangle {
                id: dd
                property var options: []
                property int current: 0
                property var leadColor
                property string leadIcon
                width: parent ? parent.width : 288; height: 30; radius: 4
                color: ddTap.pressed ? theme.pressed : ddHover.hovered ? theme.menuHover : theme.inputFilled
                activeFocusOnTab: true
                Rectangle {
                    anchors.bottom: parent.bottom; width: parent.width; height: 1; radius: 0
                    color: theme.brand; visible: dd.activeFocus
                }
                FluentIcon { visible: !!dd.leadIcon; x: 12; anchors.verticalCenter: parent.verticalCenter; name: dd.leadIcon; size: 16; color: theme.onFill(dd, dd.leadColor || theme.text) }
                Text {
                    x: dd.leadIcon ? 36 : 12; anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - x - 12 - 20 - 4; elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: dd.options.length ? dd.options[dd.current].label : ""
                    font.family: theme.font; font.pixelSize: theme.base; color: theme.onFill(dd, theme.text)
                }
                FluentIcon { anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-20"; size: 20; color: theme.onFill(dd, theme.text) }
                HoverHandler { id: ddHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { id: ddTap; onTapped: { dd.forceActiveFocus(); ddMenu.opened ? ddMenu.close() : ddMenu.open() } }
                Keys.onPressed: e => { if (e.key === Qt.Key_Space || e.key === Qt.Key_Return || e.key === Qt.Key_Down) { ddMenu.open(); ddMenu.focusRing = true; e.accepted = true } }
                // Fluent Menu openOnHover: open after the hover delay; close once
                // the pointer has left both the trigger and the menu.
                Timer { interval: 500; running: ddHover.hovered && !ddMenu.opened; onTriggered: ddMenu.open() }
                Timer { interval: 500; running: ddMenu.opened && !ddHover.hovered && !ddMenu.hovered; onTriggered: ddMenu.close() }
                MenuPopup {
                    id: ddMenu
                    y: dd.height + 2; width: dd.width
                    items: dd.options.map((o, k) => ({ label: o.label, icon: o.icon, iconColor: o.color, checked: k === dd.current }))
                    onPicked: k => dd.current = k
                    onClosed: dd.forceActiveFocus()
                }
                Accessible.role: Accessible.ComboBox
                Accessible.name: dd.options.length ? dd.options[dd.current].label : ""
            }
            component PrimaryButton: Rectangle {
                id: pb
                property string label
                signal clicked()
                width: 100; height: 32; radius: 4
                color: !enabled ? theme.bgDisabled : pbh.hovered ? theme.brandHover : theme.brandFill
                Text { anchors.centerIn: parent; textFormat: Text.PlainText; text: pb.label; color: theme.onFill(pb, pb.enabled ? "white" : theme.disabled); font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold }
                HoverHandler { id: pbh; cursorShape: pb.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor }
                TapHandler { enabled: pb.enabled; onTapped: pb.clicked() }
                Accessible.role: Accessible.Button
                Accessible.name: label
            }
            // Duration, laid out as Teams' page (measured in the client, 320 x 273):
            // "Back"; Status and "Reset status after" (default Today) as Fluent
            // filled-darker Dropdowns; Done.
            Item {
                id: durationPage
                visible: menu.page === "duration"
                width: 320; implicitHeight: 273 - 8
                readonly property var durations: [
                    { key: "HalfHour", label: qsTr("30 minutes") }, { key: "OneHour", label: qsTr("1 hour") },
                    { key: "TwoHours", label: qsTr("2 hours") }, { key: "Today", label: qsTr("Today") }, { key: "ThisWeek", label: qsTr("This week") }
                ]
                function start() {
                    const i = root.statuses.findIndex(s => s.key.toLowerCase() === (root.presence || "Available").toLowerCase())
                    statusPick.current = Math.max(0, i)
                    durationPick.current = 3
                    statusPick.forceActiveFocus()
                }
                Rectangle {
                    id: hcFill5
                    x: 16; y: 18; width: 57; height: 21; radius: 4
                    color: durBack.hovered ? theme.menuHover : "transparent"
                    FluentIcon { x: 1; y: 1; name: "chevron-left-20"; size: 20; color: theme.onFill(hcFill5, theme.textStrong) }
                    Text { x: 27; y: 1; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Back"); font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold; color: theme.onFill(hcFill5, theme.textStrong) }
                    HoverHandler { id: durBack; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: menu.page = "main" }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Back")
                }
                Rectangle { x: 11; y: 43; width: 298; height: 1; color: theme.divider }   // Fluent MenuDivider (NeutralStroke2)
                Text { x: 16; y: 61; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Status"); font.family: theme.font; font.pixelSize: theme.base; color: theme.text }
                FilledDropdown {
                    id: statusPick
                    x: 16; y: 85
                    options: root.statuses.map(s => ({ label: s.label, icon: "presence-" + root.presenceKind(s.key) + "-16", color: root.presenceInk[root.presenceKind(s.key)] }))
                    leadIcon: options.length ? options[current].icon : ""
                    leadColor: options.length ? options[current].color : theme.text
                }
                Text { x: 16; y: 142; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Reset status after"); font.family: theme.font; font.pixelSize: theme.base; color: theme.textStrong }
                FilledDropdown { id: durationPick; x: 16; y: 166; options: durationPage.durations }
                PrimaryButton {
                    x: 208; y: 226; width: 96
                    label: qsTr("Done")
                    onClicked: { menu.visible = false; root.setStatusUntil(root.statuses[statusPick.current].key, durationPage.durations[durationPick.current].key) }
                }
            }
            // Fluent's Dropdown, filled-darker (as Teams' Duration page uses it):
            // 288 x 32, NeutralBackground3, a transparent 1 px border; hover
            // NeutralStroke1Hover with an accessible-hover bottom; pressed or
            // focused the pressed strokes and a 2 px brand underline that scales
            // in (200 ms) and out (50 ms); text 12 in, chevron 20 (#616161) 11 from
            // the right.
            component FilledDropdown: Rectangle {
                id: fd
                property var options: []
                property int current: 0
                property var leadColor
                property string leadIcon
                readonly property bool engaged: fd.activeFocus || fdMenu.opened
                width: 288; height: 32; radius: 4
                color: theme.inputFilled; border.color: theme.transparentStroke
                activeFocusOnTab: true
                border.width: 0
                // Borders drawn per side (the bottom one differs).
                Rectangle { anchors.fill: parent; radius: 4; color: "transparent"; border.width: 1; visible: fd.engaged || fdTap.pressed || fdHover.hovered
                    border.color: fd.engaged || fdTap.pressed ? theme.strokePressed : theme.strokeHover }
                Rectangle { x: 2; width: parent.width - 4; height: 1; anchors.bottom: parent.bottom; visible: fd.engaged || fdTap.pressed || fdHover.hovered
                    color: fd.engaged || fdTap.pressed ? theme.strokeAccessiblePressed : theme.strokeAccessibleHover }
                // Fluent's ::after: a 4 px bar with rounded bottom corners, of
                // which only the bottom 2 px show, scaled from the centre.
                Item {
                    y: parent.height - 2; width: parent.width; height: 2; clip: true
                    transform: Scale { origin.x: fd.width / 2; xScale: fd.engaged ? 1 : 0
                        Behavior on xScale { NumberAnimation { duration: fd.engaged ? 200 : 50; easing.type: fd.engaged ? Easing.OutCubic : Easing.InCubic } } }
                    Rectangle { y: -2; width: parent.width; height: 4; radius: 4; color: theme.brand }
                }
                FluentIcon { visible: !!fd.leadIcon; x: 13; anchors.verticalCenter: parent.verticalCenter; name: fd.leadIcon; size: 16; color: fd.leadColor || theme.text }
                Text {
                    x: fd.leadIcon ? 41 : 13; anchors.verticalCenter: parent.verticalCenter
                    width: parent.width - x - 11 - 20 - 4; elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: fd.options.length ? fd.options[fd.current].label : ""
                    font.family: theme.font; font.pixelSize: theme.base; color: theme.text
                }
                FluentIcon { anchors.right: parent.right; anchors.rightMargin: 11; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-20"; size: 20; color: theme.textSecondary }
                HoverHandler { id: fdHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { id: fdTap; onTapped: { fd.forceActiveFocus(); fdMenu.opened ? fdMenu.close() : fdMenu.open() } }
                Keys.onPressed: e => { if (e.key === Qt.Key_Space || e.key === Qt.Key_Return || e.key === Qt.Key_Down || (e.key === Qt.Key_Down && e.modifiers & Qt.AltModifier)) { fdMenu.open(); fdMenu.focusRing = true; e.accepted = true } }
                MenuPopup {
                    id: fdMenu
                    y: fd.height + 2; width: fd.width
                    items: fd.options.map((o, k) => ({ label: o.label, icon: o.icon, iconColor: o.color, checked: k === fd.current }))
                    onPicked: k => fd.current = k
                    onClosed: fd.forceActiveFocus()
                }
                Accessible.role: Accessible.ComboBox
                Accessible.name: fd.options.length ? fd.options[fd.current].label : ""
            }
            // Set status message, laid out as Teams' page (measured in the client,
            // 320 x 522): back button and title with your UPN; a 288 x 240 filled
            // editor (280 characters, counter inside); "Show when people message
            // me" with its info tooltip; "Clear status message after" (default
            // Never); Done / Saving....
            Item {
                id: notePage
                visible: menu.page === "note"
                width: 320; implicitHeight: 522 - 8
                property bool saving: false
                readonly property var clearAfter: [
                    { key: "Never", label: qsTr("Never") }, { key: "Today", label: qsTr("Today") }, { key: "OneHour", label: qsTr("1 hour") },
                    { key: "FourHours", label: qsTr("4 hours") }, { key: "ThisWeek", label: qsTr("This week") }
                ]
                // Teams focuses the editor when the page opens.
                function start() { saving = false; notePicker.asked = ({}); noteText.text = ""; noteText.insert(0, theme.esc(root.statusNote)); pinBox.checked = root.statusNotePinned; clearPick.current = 0; noteText.mentionAt = -1; notePicker.close(); noteText.forceActiveFocus() }
                // A picked person goes in as Teams' editor puts them: one token
                // per word of their name (sent as one mention), and no space
                // after it, only a word joiner (TASK-0449: ComposeBox's
                // afterPick, not counted or sent).
                function pickMention(p) {
                    const at = noteText.mentionAt, end = noteText.cursorPosition
                    if (at < 0) return
                    noteText.mentionAt = -1; notePicker.close()
                    const words = String(p.name || "").split(/\s+/).filter(w => w)
                    const style = 'style="color:' + theme.brandForeground1 + '; text-decoration:none"'
                    const html = words.map(w => '<a href="' + theme.esc('mention:' + p.mri) + '" ' + style + '>' + theme.esc(w) + '</a>').join("&nbsp;") + "&#x2060;"
                    noteText.remove(at, end)
                    noteText.insert(at, html)
                    noteText.cursorPosition = at + words.join(" ").length + 1
                    noteText.forceActiveFocus()
                }
                // Teams' mention suggestions (as the compose picker: 300 wide,
                // "Suggestions", 47.3 px person rows), left of the editor.
                Popup {
                    id: notePicker
                    property int current: 0
                    /// The queries asked since the page opened (an answer to
                    /// an earlier visit's query isn't shown).
                    property var asked: ({})
                    // The newest answer (Teams' top-N people for "@" alone,
                    // else its statusNote search; TASK-0439), every person
                    // it gives, in its order.
                    readonly property var people: {
                        let v = null
                        try { v = JSON.parse(backend.notePeopleJson || "null") } catch (e) {}
                        if (!v || !asked[v.query]) return []
                        return (v.people || []).map(p => ({ mri: p.mri, name: p.name || "", mail: p.mail || "" }))
                    }
                    readonly property real full: 43.2 + Math.max(1, people.length) * 47.3 + 8
                    // The caret line in the page.
                    readonly property real caretTop: 71 + 8 + noteText.cursorRectangle.y
                    // Teams: 128 left of the editor, its bottom on the caret
                    // line. A list too tall for that goes below the caret
                    // line, its right edge at the caret, as tall as the
                    // window allows (winpc, 2026-12-01: 14 people for "@").
                    readonly property bool below: caretTop + 6 - full < -40
                    readonly property real room: {
                        const w = notePage.Window.window
                        return w ? w.height - notePage.mapToItem(null, 0, caretTop + noteText.cursorRectangle.height - 1).y - 3 : full
                    }
                    x: below ? 16 + 8 + noteText.cursorRectangle.x - width : 16 - 128
                    y: below ? caretTop + noteText.cursorRectangle.height - 1 : caretTop + 6 - height
                    width: 300; padding: 0
                    height: below ? Math.max(43.2 + 47.3 + 8, Math.min(full, room)) : full
                    closePolicy: Popup.CloseOnPressOutside
                    focus: false
                    // Shown while people match: Teams' list closes on an
                    // empty answer (and the next key asks again).
                    // (Only while the note page is up, for the query being
                    // typed.)
                    onPeopleChanged: {
                        current = 0
                        if (noteText.mentionAt >= 0 && people.length && menu.visible && notePage.visible) { if (!opened) open() }
                        else if (opened) close()
                    }
                    // Dismissed with people in it (Escape, a press outside):
                    // that query is done; a search answer still on its way
                    // doesn't bring it back. The next key looks again.
                    onClosed: if (people.length) noteText.mentionAt = -1
                    background: FluentSurface { depth: 16; radius: 4; color: theme.surface }
                    Text { x: 20; y: 10.7; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Suggestions"); font.family: theme.font; font.pixelSize: 14; color: theme.textStrong }
                    // (Scrolls when the window can't hold every row.)
                    ListView {
                        id: noteRows
                        y: 43.2; width: parent.width; height: notePicker.height - 43.2 - 8
                        clip: true
                        boundsBehavior: Flickable.StopAtBounds
                        model: notePicker.people
                        currentIndex: notePicker.current
                        onCurrentIndexChanged: positionViewAtIndex(currentIndex, ListView.Contain)
                        ScrollBar.vertical: ScrollBar { policy: noteRows.contentHeight > noteRows.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }
                        delegate: Rectangle {
                            id: np
                            required property var modelData
                            required property int index
                            width: 298.7; height: 47.3; radius: 2.5
                            color: index === notePicker.current ? theme.pick("#E6E6E6", "#3D3D3D", "#1AEBFF") : npHover.hovered ? theme.menuHover : "transparent"
                            Avatar { x: 19.6; y: 7.6; size: 32; name: np.modelData.name; photoId: np.modelData.mri }
                            Text { x: 59.7; y: 5.7; height: 20; verticalAlignment: Text.AlignVCenter; width: 220; elide: Text.ElideRight; textFormat: Text.PlainText; text: np.modelData.name; font.family: theme.font; font.pixelSize: 14; color: theme.onFill(np, theme.text) }
                            Text { x: 59.7; y: 25.7; height: 16; verticalAlignment: Text.AlignVCenter; width: 220; elide: Text.ElideRight; textFormat: Text.PlainText; text: np.modelData.mail; font.family: theme.font; font.pixelSize: 12; color: theme.onFill(np, theme.text) }
                            HoverHandler { id: npHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: notePage.pickMention(np.modelData) }
                            Accessible.role: Accessible.ListItem; Accessible.name: np.modelData.name
                        }
                    }
                }
                Rectangle {
                    id: hcFill6
                    x: 16; y: 16; width: 21; height: 21; radius: 4
                    color: backHover.hovered ? theme.menuHover : "transparent"
                    FluentIcon { x: 1; y: 1; name: "chevron-left-20"; size: 20; color: theme.onFill(hcFill6, theme.textStrong) }
                    HoverHandler { id: backHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: menu.page = "main" }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Back")
                }
                Text { x: 53; y: 17; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Set status message"); font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold; color: theme.text }
                Text { x: 53; y: 37; height: 16; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: root.userMail; font.family: theme.font; font.pixelSize: theme.small; color: theme.textSecondary }
                Rectangle {
                    x: 16; y: 71; width: 288; height: 240; radius: 3
                    color: theme.editorFilled; border.color: theme.transparentStroke
                    clip: true
                    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 2; color: theme.brand; visible: noteText.activeFocus }
                    TextEdit {
                        id: noteText
                        x: 8; y: 8; width: parent.width - 16; height: parent.height - 16 - 20
                        wrapMode: TextEdit.Wrap
                        // Rich text: @mentions are tokens, as in Teams' editor.
                        textFormat: TextEdit.RichText
                        font.family: theme.font; font.pixelSize: theme.base; color: theme.text
                        // "@" and what follows it, before the cursor, by Teams'
                        // rule for the compose box's query (the status note
                        // is Teams' compose editor with the same mentions
                        // extension: an "@" at a word start within the last
                        // 4 words, followed while the list is open). It has
                        // no add-people mode, so no length limit
                        // (isAddPeopleModeAtMentionsEnabled false; TASK-0437).
                        property int mentionAt: -1
                        property string mentionQuery: ""
                        // Teams' count leaves the word joiners after picks
                        // out ("s OST Test 2" is 12, winpc 2026-12-02).
                        readonly property int count: length - (getText(0, length).match(/\u2060/g) || []).length
                        onTextChanged: {
                            if (count > 280) { const p = cursorPosition; remove(length - (count - 280), length); cursorPosition = Math.min(p, length) }
                            const found = MentionQuery.find(getText(0, cursorPosition), notePicker.opened ? mentionAt : -1)
                            if (found) {
                                mentionAt = found.at; mentionQuery = found.query
                                // Every key asks, from the "@" alone (Teams'
                                // status-note provider: "@" its top-N people,
                                // else its search with the query as typed,
                                // the first no-break space a space; TASK-0439).
                                const q = ("@" + found.query).replace(" ", " ")
                                const a = Object.assign({}, notePicker.asked); a[q] = true; notePicker.asked = a
                                backend.noteMentionPeople(q)
                                if (notePicker.people.length && !notePicker.opened) notePicker.open()
                            } else { mentionAt = -1; if (notePicker.opened) notePicker.close() }
                        }
                        // Backspace right after a picked person takes their
                        // last whole word, as the compose box does (Teams'
                        // editor: TASK-0446, TASK-0449).
                        function mentionHrefAt(i) {
                            if (i < 0 || i >= length) return ""
                            const m = getFormattedText(i, i + 1).match(/<a href="(mention[^"]*)"/)
                            return m ? m[1] : ""
                        }
                        Keys.onPressed: e => {
                            if (e.key === Qt.Key_Backspace && !(e.modifiers & (Qt.ControlModifier | Qt.AltModifier)) && selectionStart === selectionEnd) {
                                let k = cursorPosition
                                while (k > 0 && getText(k - 1, k) === "\u2060") k--
                                const cut = MentionQuery.mentionBackspace(i => getText(i, i + 1), mentionHrefAt, k, cursorPosition, length, false)
                                if (cut) { remove(cut.from, cut.to); e.accepted = true; return }
                            }
                            if (!notePicker.opened) return
                            if (e.key === Qt.Key_Down) { notePicker.current = Math.min(notePicker.current + 1, notePicker.people.length - 1); e.accepted = true }
                            else if (e.key === Qt.Key_Up) { notePicker.current = Math.max(notePicker.current - 1, 0); e.accepted = true }
                            else if ((e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Tab) && notePicker.people.length) { notePage.pickMention(notePicker.people[notePicker.current]); e.accepted = true }
                            else if (e.key === Qt.Key_Escape) { notePicker.close(); e.accepted = true }
                        }
                        Text { visible: noteText.length === 0; text: qsTr("Type @ to mention someone in your status"); font: parent.font; color: theme.textSecondary }
                        Accessible.name: qsTr("Type @ to mention someone in your status")
                    }
                    Text {
                        anchors.right: parent.right; anchors.rightMargin: 8; y: 211; height: 20
                        verticalAlignment: Text.AlignVCenter
                        textFormat: Text.PlainText
                        text: noteText.count + " / 280"
                        font.family: theme.font; font.pixelSize: theme.base; color: theme.textSecondary
                    }
                }
                Item {
                    x: 16; y: 341; width: 238; height: 39
                    // Teams free has no "Show when people message me".
                    visible: !backend.personalAccount
                    Rectangle {
                        id: pinBox
                        property bool checked: false
                        x: 2; y: 10; width: 16; height: 16; radius: 2
                        color: checked ? theme.checkedFill : "transparent"; border.color: checked ? theme.checkedFill : theme.textSecondary; border.width: 1
                        FluentIcon { anchors.centerIn: parent; visible: pinBox.checked; name: "checkmark-12-filled"; size: 12; color: theme.onFill(pinBox, "white") }
                        Accessible.role: Accessible.CheckBox
                        Accessible.checked: checked
                        Accessible.name: qsTr("Show when people message me")
                    }
                    Text { x: 30; y: 8; text: qsTr("Show when people message me"); font.family: theme.font; font.pixelSize: theme.base; color: theme.text }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: pinBox.checked = !pinBox.checked }
                }
                Rectangle {
                    x: 254; y: 349; width: 24; height: 24; radius: 4
                    visible: !backend.personalAccount
                    color: "transparent"
                    FluentIcon { x: 2; y: 2; name: "info-20"; size: 20; color: theme.textStrong }
                    HoverHandler { id: infoHover }
                    ToolTip {
                        visible: infoHover.hovered; width: 240
                        background: FluentSurface { depth: 16; radius: 4 }
                        contentItem: Text { text: qsTr("Your status message will show above the compose message box when someone sends you a message or @mentions you."); wrapMode: Text.Wrap; font.family: theme.font; font.pixelSize: theme.small; color: theme.text }
                    }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Your status message will show above the compose message box when someone sends you a message or @mentions you.")
                }
                Text { x: 16; y: 390; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Clear status message after"); font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold; color: theme.textStrong }
                Dropdown { id: clearPick; x: 16; y: 424; width: 288; options: notePage.clearAfter }
                // Teams' "Schedule out of office" link (16, 478) opens
                // Settings ▸ General ▸ Out of office.
                Text {
                    x: 18; y: 480; height: 20; verticalAlignment: Text.AlignVCenter
                    text: qsTr("Schedule out of office"); font.family: theme.font; font.pixelSize: theme.base; color: theme.brand
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { menu.visible = false; root.openOutOfOffice() } }
                    Accessible.role: Accessible.Link
                    Accessible.name: qsTr("Schedule out of office")
                }
                PrimaryButton {
                    x: 191; y: 474
                    label: notePage.saving ? qsTr("Saving...") : qsTr("Done")
                    enabled: !notePage.saving && (noteText.getText(0, noteText.length).trim().length > 0 || root.statusNote.length > 0)
                    onClicked: { notePage.saving = true; root.setStatusNote(noteText.getText(0, noteText.length).trim().length ? noteText.text : "", pinBox.checked && !backend.personalAccount, notePage.clearAfter[clearPick.current].key) }
                }
            }
        }
    }
    signal setStatusUntil(string status, string duration)
    signal setStatusNote(string message, bool pinned, string clearAfter)
    signal openOutOfOffice()
    // A status message save finished: close on success, as Teams does.
    function statusNoteSaved(ok, message, pinned, html) {
        notePage.saving = false
        if (ok) { root.statusNote = message; root.statusNoteHtml = html || ""; root.statusNotePinned = pinned; menu.visible = false }
    }
}
