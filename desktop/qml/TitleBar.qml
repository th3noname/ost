// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Window
import QtQuick.Controls.Basic
import com.ost.desktop
import "mention_query.mjs" as MentionQuery
import "title_nav.mjs" as TitleNav

// Top bar, laid out as Teams desktop's (measured from its DOM at 1x):
// sidebar toggle, back/forward, search, settings-and-more, profile, and the
// window buttons. Empty areas drag the window; double-click maximises.
Rectangle {
    id: root
    property string userName
    /// Your own availability (from the presence service; "" until it
    /// answers).
    property string presence: ""
    /// The rest of your presence as the service pushes it: {availability,
    /// activity, outOfOffice, focus, lastActive} (Teams' me control words
    /// your status from it: "In a call", "Focusing", "…, Out of office").
    property var presenceInfo: ({})
    readonly property string selfLabel: Presence.selfLabel(presenceInfo.availability ? presenceInfo : { availability: presence || "PresenceUnknown" })
    /// Suggestions while searching: chats from the list, people from the
    /// directory (set by Main).
    property var chats: []
    property var people: []
    /// History navigation (Main keeps the stack).
    property bool canGoBack: false
    property bool canGoForward: false
    /// The places Back and Forward go to, nearest first (Main.qml navBack /
    /// navForward: {index, label, icon, image, photo, name, square}), for
    /// Teams' history menus.
    property var backPlaces: []
    property var forwardPlaces: []
    signal navTo(int index)
    /// Teams' history menu rows (HistoryMenuItem*): the place's picture or
    /// glyph and its name, which shows again as the row's tooltip.
    function historyItems(list) {
        return list.map(p => ({ label: p.label, tip: p.label,
                                avatar: p.photo !== undefined ? { name: p.name || p.label, photo: p.photo, square: !!p.square } : null,
                                image: p.photo === undefined && p.image ? p.image : "",
                                icon: p.photo === undefined && !p.image ? (p.icon || "") : "" }))
    }
    /// Ctrl+H: Back's history menu, on its nearest place (Teams'
    /// OpenBackHistoryMenu toggles it).
    function toggleBackHistory() {
        if (backHistory.opened) { backHistory.close(); return }
        if (!canGoBack || !backPlaces.length) return
        forwardHistory.close()
        backHistory.focusRing = true
        backHistory.open()
    }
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
    // Leaving the results page empties the box, as Teams 26334 does
    // (TASK-0945: its box keeps the query only while the page it opened
    // shows; Back to the page leaves it empty). Not while you type in it.
    function leaveResults() {
        if (field.activeFocus || root.slashCmd || root.slashDone || root.gotoOn) return
        field.text = ""; root.kqlPicks = []; root.searchOpen = false
    }
    function boxForTest() { return field.text }
    // The box and its popup in window coordinates, and the popup's pills
    // (TASK-0687's side by side with Teams).
    function searchGeoForTest() {
        const b = search.mapToItem(null, 0, 0)
        const pills = suggestions.pillsForTest ? suggestions.pillsForTest() : []
        return { winW: root.Window.window ? root.Window.window.width : 0, x: b.x, y: b.y, w: search.width, h: search.height,
                 focused: field.activeFocus, popup: suggestions.visible ? { w: suggestions.width, h: suggestions.height } : null, pills: pills }
    }
    function focusForTest() { root.searchOpen = true; field.forceActiveFocus(); root.askSuggestions() }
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
    // (The theme and backends through these, for the search box's parts.)
    readonly property Theme th: theme
    readonly property Backend be: Backends.core
    readonly property ChatBackend cb: Backends.chat
    // Main.qml's QuickMessageSender: the "/chat <person>" message goes
    // through it, so one that fails is kept (TASK-1012). Required: without
    // it a failed message would be dropped with nothing said.
    required property var quickSender
    readonly property AppHostBackend ahb: Backends.appHost
    signal togglePin()
    // (Out of a slash command first: its rows hide the field, and a hidden
    // field can't take the focus.)
    function focusSearch() { if (root.slashCmd || root.slashDone || root.slashPerson) root.leaveSlash(); field.forceActiveFocus() }
    readonly property Item searchFieldItem: field
    // The profile flyout's parts (pages and menus), once what it shows is
    // made; profileParts() makes it first.
    property var pr: ({})
    /// A flyout's inside (its Loader), made when the pointer comes onto its
    /// button, so its first open costs no more than the next (TASK-0492).
    /// (Made at once: made in the background, the menus inside it did part
    /// of their making at their own first open, 10 ms more, measured.)
    function prepareInside(l) {
        if (l.active) return
        l.active = true
        // With the profile flyout, its status menu's rows: their presence
        // icons are decoded now, not inside the menu's first open (they were
        // 3-7 ms of it, measured with perf; TASK-0492).
        // And its pages (made 150 ms after an open without a warm-up).
        if (l === menuInside && root.pr.statusMenu) { root.pr.statusMenu.built = true; root.pr.needPages() }
    }
    function prepareProfileForTest() { prepareInside(menuInside) }
    function prepareMoreForTest() { prepareInside(moreInside) }
    /// The keyboard (or a screen reader) on the profile button and Settings
    /// and more.
    function focusProfileForTest() { profile.forceActiveFocus(Qt.TabFocusReason) }
    function focusMoreForTest() { (premiumPill.visible ? premiumPill : moreButton).forceActiveFocus(Qt.TabFocusReason) }
    function profileParts() { menuInside.active = true; root.pr.needPages(); return root.pr }
    function openProfileForTest() { menu.visible = true; profileParts().statusMenu.open() }
    function profilePageForTest(page) { profileParts().statusMenu.close(); if (page === "duration") profileParts().durationPage.start(); if (page === "note") profileParts().notePage.start(); menu.visible = true; menu.page = page }
    function closeProfileForTest() { menu.visible = false }
    /// The flyout's organization line: its text, box and whether "…" cut it.
    function orgLineForTest() { return { text: profileParts().orgLine.text, x: profileParts().orgLine.x, width: profileParts().orgLine.width, weight: profileParts().orgLine.font.weight, px: profileParts().orgLine.font.pixelSize, truncated: profileParts().orgLine.truncated } }
    function pauseForTest(what) {
        if (what === "flyout") { profileParts().statusMenu.close(); menu.page = "main"; menu.visible = true }
        else if (what === "menu") profileParts().pauseMenu.open()
        else if (what === "edit") profileParts().editMenu.open()
        else if (what === "custom") { menu.visible = false; pauseDialog.start() }
        else if (what === "calendar") pauseDialog.datePickerForTest().openForTest()
        else if (what === "close") { profileParts().pauseMenu.close(); profileParts().editMenu.close(); pauseDialog.close(); pictureDialog.close(); menu.visible = false }
        else if (what === "picture") { menu.visible = false; pictureDialog.open() }
        else if (what === "resume") root.setStatusUntil("Reset", "Never")
        else if (what === "work") profileParts().workMenu.open()
        else if (what === "Office" || what === "Remote" || what === "clear") { menu.visible = false; root.setWorkLocation(what === "clear" ? "" : what) }
        else if (what === "dbg") return [profileParts().pauseMenu.implicitWidth, profileParts().pauseMenu.width, profileParts().pauseMenu.rowLabelX(pauseItems[6]), profileParts().pauseMenu.perItemIcons].join(",")
        else { const i = pauseItems.findIndex(x => x.label === what); if (i >= 0) pickPause(i) }
    }
    function pictureDialogForTest() { return pictureDialog }
    function noteTypeForTest(t) { profileParts().noteText.insert(profileParts().noteText.cursorPosition, t); profileParts().noteText.cursorPosition = profileParts().noteText.length }
    /// The status note's @ list: its rows' names while open, else null.
    function notePickerForTest() { return profileParts().notePicker.opened ? profileParts().notePicker.people.map(p => p.name) : null }
    function noteDismissForTest() { profileParts().notePicker.close() }
    function notePickForTest() { if (profileParts().notePicker.people.length) profileParts().notePage.pickMention(profileParts().notePicker.people[0]); return profileParts().notePicker.people.length }
    function noteHtmlForTest() { return profileParts().noteText.text }
    /// The status note's text and its count ("n / 280").
    function noteTextForTest() { return { text: profileParts().noteText.getText(0, profileParts().noteText.length), count: profileParts().noteText.count } }
    function noteSaveForTest() { profileParts().notePage.saving = true; root.setStatusNote(profileParts().noteText.text, profileParts().pinBox.checked, "Never") }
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
    color: root.th.titleBar
    height: root.th.titleBarHeight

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
    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: root.th.titleHairline }

    component BarButton: Rectangle {
        id: btn
        signal pressedDown()
        property alias icon: glyph.name
        property bool usable: true
        /// Hovered a second (Teams' history menus: Fluent openOnHover with
        /// hoverDelay 1000), or right-clicked (openOnContext).
        signal held()
        signal clicked()
        /// The pointer is on it.
        readonly property bool hovered: hover.hovered
        // Tab reaches it and Enter or Space presses it, as Teams' title bar
        // buttons (tabIndex 0).
        activeFocusOnTab: btn.usable
        Keys.onPressed: e => { if (btn.usable && (e.key === Qt.Key_Space || e.key === Qt.Key_Return || e.key === Qt.Key_Enter)) { btn.clicked(); e.accepted = true } }
        Accessible.role: Accessible.Button
        Accessible.onPressAction: if (btn.usable) btn.clicked()
        Rectangle {
            anchors.fill: parent; anchors.margins: -2; radius: btn.radius + 2
            color: "transparent"; border.width: 2; border.color: root.th.pick("#000000", "#FFFFFF", "#FFFFFF")
            visible: btn.activeFocus
        }
        width: 32; height: 32; radius: root.th.radius
        color: hover.hovered && btn.usable ? root.th.titleHover : "transparent"
        HoverHandler { id: hover }
        TapHandler { enabled: btn.usable; onPressedChanged: if (pressed) btn.pressedDown(); onTapped: btn.clicked() }
        TapHandler { enabled: btn.usable; acceptedButtons: Qt.RightButton; onTapped: btn.held() }
        Timer { interval: 1000; running: hover.hovered && btn.usable; onTriggered: btn.held() }
        property color glyphColor: btn.usable ? root.th.titleIcon : root.th.titleIconDisabled
        FluentIcon { id: glyph; anchors.centerIn: parent; size: 20; color: root.th.onFill(btn, btn.glyphColor) }
    }

    // Collapse / Expand app bar (Ctrl+\; Teams 26304, measured on testpc2
    // 2026-12-09): collapsed, the button carries the app bar's badges added
    // up ("Expand app bar, 44 notifications"), and its right-click menu is
    // the app bar's Customize app bar.
    property bool railCollapsed: false
    property int railBadge: 0
    signal customizeRail()
    BarButton {
        id: railButton
        icon: "panel-left-text-20-filled"; x: 18; anchors.verticalCenter: parent.verticalCenter
        readonly property string label: root.railCollapsed
            ? (root.railBadge === 1 ? qsTr("Expand app bar, 1 notification") : root.railBadge > 1 ? qsTr("Expand app bar, %1 notifications").arg(root.railBadge) : qsTr("Expand app bar"))
            : qsTr("Collapse app bar")
        Accessible.name: label
        onClicked: root.toggleRail()
        HoverHandler { id: railHover }
        ToolTip.visible: railHover.hovered && !railMenu.opened; ToolTip.delay: 500; ToolTip.text: label + " (Ctrl+\\)"
        TapHandler { acceptedButtons: Qt.RightButton; onTapped: railMenu.open() }
        Rectangle {
            id: railBadgeFill
            visible: root.railCollapsed && root.railBadge > 0
            x: 15; y: 2
            width: Math.max(16, railBadgeText.implicitWidth + 8); height: 16; radius: 8
            color: root.th.badge
            border.color: root.th.titleBar; border.width: 1
            Text {
                id: railBadgeText
                anchors.centerIn: parent
                textFormat: Text.PlainText
                text: root.railBadge > 99 ? "99+" : root.railBadge
                color: root.th.onFill(railBadgeFill, "white")
                font.family: root.th.font; font.pixelSize: root.th.caption; font.weight: Font.DemiBold
            }
        }
        MenuPopup {
            id: railMenu
            x: 0; y: railButton.height + 2
            items: [{ label: qsTr("Customize app bar"), icon: "settings-20" }]
            onPicked: root.customizeRail()
        }
    }
    // Back and Forward, each with Teams' history menu (title bar
    // nav-control, Teams 26304 enableNavControlHistoryMenu, measured on
    // testpc2 2026-12-09): the places that way, nearest first, each its
    // picture or glyph (20 px at 6) and name (at 32, its tooltip under
    // it), 180 wide on a surface flush under the button.
    BarButton {
        id: backButton
        icon: "chevron-left-20"; x: 68; anchors.verticalCenter: parent.verticalCenter
        usable: root.canGoBack
        Accessible.name: qsTr("Back")
        onClicked: { backHistory.close(); root.goBack() }
        onHeld: if (root.backPlaces.length && !backHistory.opened) { forwardHistory.close(); backHistory.focusRing = false; backHistory.open() }
        MenuPopup {
            id: backHistory
            x: 1; y: backButton.height
            width: 188; labelInset: 32; tipBelow: true
            items: root.historyItems(root.backPlaces)
            onPicked: i => { if (root.backPlaces[i]) root.navTo(root.backPlaces[i].index) }
        }
    }
    BarButton {
        id: forwardButton
        icon: "chevron-right-20"; x: 100; anchors.verticalCenter: parent.verticalCenter
        usable: root.canGoForward
        Accessible.name: qsTr("Forward")
        onClicked: { forwardHistory.close(); root.goForward() }
        onHeld: if (root.forwardPlaces.length && !forwardHistory.opened) { backHistory.close(); forwardHistory.focusRing = false; forwardHistory.open() }
        MenuPopup {
            id: forwardHistory
            x: 1; y: forwardButton.height
            width: 188; labelInset: 32; tipBelow: true
            items: root.historyItems(root.forwardPlaces)
            onPicked: i => { if (root.forwardPlaces[i]) root.navTo(root.forwardPlaces[i].index) }
        }
    }

    // Teams' title-bar search (measured on winpc at 800-1280 px, widths
    // from its responsiveSearchAndSERPWidths config): below 1024 px it
    // starts at x 138 and is at most 468 wide, ending 9 px before
    // "Settings and more"; from 1024 px it is centred in the window, 468
    // wide, then 624 from 1280, 664 from 1440 and 760 from 1680. Below
    // 720 px it folds into a search button until clicked.
    readonly property bool searchFolded: width < 720
    property bool searchOpen: false
    readonly property real searchRoomEnd: (unpinButton.visible ? unpinButton.x : premiumPill.visible ? premiumPill.x : moreButton.x) - 9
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
        height: 32; radius: root.th.radius
        anchors.verticalCenter: parent.verticalCenter
        color: root.th.titleSearchFill
        border.color: field.activeFocus || slashMessage.activeFocus ? root.th.brand : "transparent"
        FluentIcon { visible: !root.gotoOn && !root.slashCmd && !root.slashDone; name: "search-20"; size: 16; x: 25; anchors.verticalCenter: parent.verticalCenter; color: root.th.onFill(search, root.th.titleSearchIcon) }
        // A status command's line: the status's badge and "Your status is
        // being set to …" (bold), in the box until it's left.
        Row {
            id: slashDoneRow
            visible: !!root.slashDone
            x: 16; anchors.verticalCenter: parent.verticalCenter; spacing: 8
            // (The keyboard stays in the box on this line, which goes once
            // the focus leaves the box or with Esc.)
            Keys.onEscapePressed: { root.leaveSlash(); root.searchOpen = false; focus = false }
            onActiveFocusChanged: if (!activeFocus && root.slashDone && !root.keepSuggestionsOpen) root.leaveSlash()
            Accessible.role: Accessible.StaticText
            Accessible.name: root.slashDone
            PresenceBadge { anchors.verticalCenter: parent.verticalCenter; total: 16; presence: root.slashDoneStatus }
            Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: root.slashDone; font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.onFill(search, root.th.text) }
        }
        // Go-to mode's "/goto" (Teams' command chip: the box's left, a line
        // after it).
        Rectangle {
            id: gotoChip
            visible: root.gotoOn || !!root.slashCmd
            x: 1; y: 1; height: parent.height - 2; width: gotoText.implicitWidth + 20
            radius: root.th.radius; color: "transparent"
            Text { id: gotoText; anchors.centerIn: parent; textFormat: Text.PlainText; text: "/" + (root.slashCmd || qsTr("goto")); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.onFill(search, root.th.text) }
            Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: root.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF") }
        }
        // /chat and /call's person: a 20 px person glyph, then its name box
        // ("Person"); /chat's message box after a line, and its send button.
        Rectangle {
            id: slashPersonGlyph
            visible: !!root.slashCmd
            x: gotoChip.width + 8; anchors.verticalCenter: parent.verticalCenter
            width: 20; height: 20; radius: 10
            color: root.th.pick("#E0E0E0", "#3D3D3D", "#000000")
            FluentIcon { anchors.centerIn: parent; name: "person-16"; size: 14; color: root.th.onFill(slashPersonGlyph, root.th.textStrong) }
        }
        Text {
            visible: !!root.slashPerson
            x: field.x; anchors.verticalCenter: parent.verticalCenter
            width: root.slashCmd === "chat" ? 104 : field.width; elide: Text.ElideRight
            textFormat: Text.PlainText; text: root.slashPerson ? root.slashPerson.name : ""
            font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.onFill(search, root.th.text)
        }
        Rectangle {
            visible: root.slashCmd === "chat"
            x: field.x + 110; anchors.verticalCenter: parent.verticalCenter
            width: 1; height: 20; color: root.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF")
        }
        TextInput {
            id: slashMessage
            objectName: "slashMessage"
            visible: root.slashCmd === "chat"
            x: field.x + 120; width: Math.max(0, parent.width - x - 76)
            anchors.verticalCenter: parent.verticalCenter
            font.family: root.th.font; font.pixelSize: root.th.base; clip: true
            color: root.th.onFill(search, root.th.text)
            Keys.onReturnPressed: root.sendSlashMessage()
            Keys.onEnterPressed: root.sendSlashMessage()
            Keys.onEscapePressed: { root.leaveSlash(); focus = false; root.searchOpen = false }
            onActiveFocusChanged: if (!activeFocus) Qt.callLater(() => { if (!field.activeFocus && !slashMessage.activeFocus && root.slashCmd) root.leaveSlash() })
            Text {
                visible: !slashMessage.text
                textFormat: Text.PlainText; text: qsTr("Type a message")
                font: slashMessage.font; color: root.th.onFill(search, root.th.textTertiary)
            }
            Accessible.role: Accessible.EditableText
            Accessible.name: qsTr("Type a message")
        }
        Rectangle {
            id: slashSend
            visible: root.slashCmd === "chat"
            anchors.right: parent.right; anchors.rightMargin: 42; anchors.verticalCenter: parent.verticalCenter
            width: 24; height: 24; radius: 12
            readonly property bool on: !!root.slashPerson && slashMessage.text.trim().length > 0
            color: on ? (slashSendHover.hovered ? root.th.brandHover : root.th.brandFill) : root.th.brandFill
            opacity: on ? 1 : 0.85
            FluentIcon { anchors.centerIn: parent; name: "chevron-right-16"; size: 16; color: root.th.onFill(slashSend, "white") }
            HoverHandler { id: slashSendHover; cursorShape: slashSend.on ? Qt.PointingHandCursor : Qt.ArrowCursor }
            TapHandler { enabled: slashSend.on; onTapped: root.sendSlashMessage() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Execute command")
        }
        TextInput {
            id: field
            objectName: "searchField"
            // The input starts at 51 px with 8.5 px of padding, as in Teams.
            x: root.slashCmd ? gotoChip.width + 36 : root.gotoOn ? gotoChip.width + 10 : 60
            width: root.slashCmd === "chat" ? 104 : parent.width - x - (clearButton.visible ? 42 : 10)
            visible: !root.slashDone && !root.slashPerson
            anchors.verticalCenter: parent.verticalCenter
            font.family: root.th.font; font.pixelSize: root.th.base
            // A scope and the picked filters show in the brand colour
            // (drawn by boxText over the box's own).
            color: boxText.visible ? "transparent" : root.th.onFill(search, root.th.text)
            selectedTextColor: boxText.visible ? "transparent" : root.th.textOnBrand
            clip: true
            onTextEdited: peopleDebounce.restart()
            Keys.onEscapePressed: {
                if (root.gotoOn) { root.leaveGoto(); return }
                if (root.slashCmd || root.slashDone) { root.leaveSlash(); focus = false; root.searchOpen = false; return }
                text = ""; root.kqlPicks = []; focus = false; root.searchOpen = false
            }
            onActiveFocusChanged: if (!activeFocus) {
                if (root.gotoOn && !root.keepSuggestionsOpen) root.leaveGoto()
                // (/chat keeps its person while the message box has it.)
                if (root.slashCmd && !slashMessage.activeFocus && !root.keepSuggestionsOpen) Qt.callLater(() => { if (!field.activeFocus && !slashMessage.activeFocus) root.leaveSlash() })
                if (text.length === 0 && !root.slashCmd) root.searchOpen = false
            }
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
            Keys.onPressed: e => {
                if (e.key === Qt.Key_Backspace && root.gotoOn && !text) { root.leaveGoto(); e.accepted = true }
                else if (e.key === Qt.Key_Backspace && root.slashCmd && !text) { root.leaveSlash(); e.accepted = true }
            }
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
                color: root.th.onFill(search, root.th.text)
            }
            // A picker's first pick: the rest of its name after the cursor
            // and the Tab key.
            Row {
                visible: root.ghost !== "" && field.cursorPosition === field.text.length
                x: { field.text; field.cursorPosition; return field.positionToRectangle(field.text.length).x }
                anchors.verticalCenter: parent.verticalCenter
                spacing: 8
                Text { textFormat: Text.PlainText; text: root.ghost; font: field.font; color: root.th.onFill(search, root.th.textTertiary) }
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: tabText.implicitWidth + 17.3; height: 20; radius: 2; color: "transparent"
                    border.width: 0.67; border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF")
                    Text { id: tabText; anchors.centerIn: parent; text: qsTr("Tab"); font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
                }
            }
            Text {
                visible: !field.text
                textFormat: Text.PlainText
                text: root.slashCmd ? qsTr("Person") : root.gotoOn ? qsTr("Type a chat or channel")
                    : root.copilotSearch
                    ? (field.activeFocus ? qsTr("Look for people, messages, files and more or ask Copilot") : qsTr("Search or ask Copilot (%1)").arg("Ctrl+E"))
                    : field.activeFocus ? qsTr("Press %1 to go right to a chat or channel").arg("Ctrl+G") : qsTr("Search (%1)").arg("Ctrl+E")
                color: root.th.onFill(search, root.th.textTertiary)
                font: field.font
            }
            Accessible.role: Accessible.EditableText
            Accessible.name: qsTr("Search")
        }
        // Teams' Clear query (Clear command in go-to mode).
        Rectangle {
            id: clearButton
            visible: !!field.text || root.gotoOn || !!root.slashCmd || !!root.slashDone
            anchors.right: parent.right; anchors.rightMargin: 1; anchors.verticalCenter: parent.verticalCenter
            width: 32; height: 30; radius: root.th.radius
            color: clh.hovered ? root.th.titleHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "dismiss-16"; size: 16; color: root.th.onFill(search, root.th.titleSearchIcon) }
            HoverHandler { id: clh; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { if (root.slashCmd || root.slashDone) root.leaveSlash(); else if (root.gotoOn && !field.text) root.leaveGoto(); else { field.text = ""; root.kqlPicks = [] } field.forceActiveFocus(); root.askSuggestions() } }
            Accessible.role: Accessible.Button
            Accessible.name: root.gotoOn || root.slashCmd ? qsTr("Clear command") : qsTr("Clear query")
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
    readonly property string suggestMode: gotoOn ? "goto" : slashCmd ? "slashperson" : slashOn ? "slash" : box.picker ? "picker" : kqlMode ? "scoped" : "plain"
    readonly property string suggestKey: gotoOn ? "goto:" + field.text.trim() : kqlMode ? "kql:" + field.text.trim() : searchWords
    // The box with the scope and picked filters in the brand colour.
    readonly property string boxStyled: {
        if (!box.scopeToken && !box.active.length) return ""
        const t = field.text, marks = []
        const add = tok => { var i = t.indexOf(tok); if (i >= 0) marks.push([i, i + tok.length]) }
        if (box.scopeToken) add(box.scopeToken)
        for (const k of box.active) add(k.token)
        marks.sort((a, b) => a[0] - b[0])
        const esc = x => root.th.esc(x).replace(/ /g, "&nbsp;")
        let out = "", at = 0
        for (const [a, b] of marks) {
            if (a < at) continue
            out += esc(t.slice(at, a)) + "<font color=\"" + root.th.brand + "\">" + esc(t.slice(a, b)) + "</font>"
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
        if (root.slashOn) { root.loadSlashApps(); return }
        if (root.slashCmd) { if (!root.slashPerson && field.text.trim()) root.searchPeople(field.text.trim()); else if (!root.topPeople.length) root.cb.searchSuggest(""); return }
        if (root.gotoOn) {
            // Teams' own list first; the service only when nothing matches
            // (your top people come with the empty box's suggestions).
            if (!field.text.trim()) { if (!root.topPeople.length) Backends.chat.searchSuggest(""); return }
            if (!root.gotoLocal.length) Backends.chat.searchSuggestKql(JSON.stringify({ key: suggestKey, goto: true, words: field.text.trim() }))
            return
        }
        if (!kqlMode) { Backends.chat.searchSuggest(root.searchWords); return }
        if (box.picker && box.picker.kw === "filetype") return
        Backends.chat.searchSuggestKql(JSON.stringify(kqlSpec()))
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
    readonly property var reply: Backends.chat.suggestJson ? JSON.parse(Backends.chat.suggestJson) : ({})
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
        if (slashOn) return [{ id: "SLASH", title: "", items: slashMatches }]
        if (slashCmd) return slashPerson ? [] : [{ id: "SLASHPEOPLE", title: "", items: slashPeople }]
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
        const fits = t => { var p = parts(t); return words.every(w => p.some(x => x.startsWith(w))) }
        const store = gotoPeople.length ? gotoPeople : topPeople
        const hits = store.filter(p => fits(p.plain_name || p.name) || fits(p.mail || p.upn))
            .slice(0, 3).map(p => Object.assign({}, p, { kind: "person" }))
        return hits.length ? [{ id: "TOPHITS", title: "", items: hits }] : null
    }

    // ---- Slash commands (Teams' powerbar, Teams 26304; measured on testpc2
    // 2026-12-09) ----
    // "/" first in the box lists Teams' commands, the first picked: /goto,
    // /available, /chat, /call, /away, /busy, /dnd, /brb, /offline, then the
    // apps with compose commands (yours, then Teams' suggested ones, which
    // open their Store page) and More apps; typing narrows them to the
    // commands the words start. A status command sets that status (with no
    // end, as Teams' setPresenceAvailability without an expiry) and the box
    // says "Your status is being set to …" until it's left; /goto is go-to
    // mode; /chat and /call ask for a person (your top people first), /chat
    // then for a message, sent as a quick message.
    readonly property var slashBuiltins: [
        { kind: "slash", name: "goto", desc: qsTr("Go right to a chat or channel %1").arg("(Ctrl+G)") },
        { kind: "slash", name: "available", status: "Available", desc: qsTr("Set your status to available"), done: qsTr("Your status is being set to available") },
        { kind: "slash", name: "chat", desc: qsTr("Send quick message to a person") },
        { kind: "slash", name: "call", desc: qsTr("Call someone") },
        { kind: "slash", name: "away", status: "Away", desc: qsTr("Set your status to away"), done: qsTr("Your status is being set to away") },
        { kind: "slash", name: "busy", status: "Busy", desc: qsTr("Set your status to busy"), done: qsTr("Your status is being set to busy") },
        { kind: "slash", name: "dnd", status: "DoNotDisturb", desc: qsTr("Set your status to do not disturb"), done: qsTr("Your status is being set to do not disturb") },
        { kind: "slash", name: "brb", status: "BeRightBack", desc: qsTr("Set your status to be right back"), done: qsTr("Your status is being set to be right back") },
        { kind: "slash", name: "offline", status: "Offline", desc: qsTr("Set your status to appear offline"), done: qsTr("Your status is being set to offline") }
    ]
    /// The apps the / list offers: yours, then the ones your organization
    /// features for you (appHostBackend's slash list, in Teams' order),
    /// loaded once the list opens.
    property var slashApps: []
    property bool slashAppsAsked: false
    function loadSlashApps() {
        if (slashAppsAsked) return
        slashAppsAsked = true
        root.ahb.composeAppRequest("slash", "slash-apps", JSON.stringify({}))
    }
    Connections {
        target: root.ahb
        function onComposeAppReply(id, json) {
            if (id !== "slash-apps") return
            let r = {}
            try { r = JSON.parse(json) } catch (e) {}
            if (!r.apps) { root.slashAppsAsked = false; return }
            root.slashApps = r.apps
        }
    }
    readonly property bool slashOn: !gotoOn && !slashCmd && !slashDone && field.text.charAt(0) === "/"
    readonly property var slashMatches: {
        if (!slashOn) return []
        // (Each app with its short description, as Teams 26304 lists them,
        // testpc1 2026-12-11; the featured ones in italics.)
        const apps = slashApps.map(a => ({ kind: "slash", name: a.name, app: a, suggested: !!a.featured, desc: a.short || "" }))
        return TitleNav.slashMatches(field.text, slashBuiltins, apps).concat([{ kind: "moreapps", title: qsTr("More apps") }])
    }
    /// /chat or /call while it asks for its person (and /chat its message).
    property var slashCmd: null
    property var slashPerson: null
    /// The status line after a status command ("Your status is being set
    /// to …"), with its status, until the box is left.
    property string slashDone: ""
    property string slashDoneStatus: ""
    readonly property var slashPeople: {
        if (!slashCmd || slashPerson) return []
        const q = field.text.toLowerCase().replace(/\s+/g, " ").trim()
        const words = q ? q.split(" ") : []
        const parts = t => String(t || "").toLowerCase().split(/[\s@._\-]+/).filter(x => !!x)
        const fits = t => { if (!words.length) return true; var p = parts(t); return words.every(w => p.some(x => x.startsWith(w))) }
        const me = String(root.be.userMri || "").toLowerCase()
        const store = (gotoPeople.length ? gotoPeople : topPeople).concat(q ? root.people.map(p => ({ name: p.displayName || p.name, plain_name: p.displayName || p.name, mri: p.mri || ("8:orgid:" + (p.id || p.oid || "")), sub: p.jobTitle || p.mail || "", mail: p.mail || "", upn: p.userPrincipalName || p.upn || "" })) : [])
        const seen = {}
        return store.filter(p => p.mri && fits((p.plain_name || p.name) + " " + (p.mail || p.upn || "")))
            .filter(p => { var k = String(p.mri).toLowerCase(); if (seen[k]) return false; seen[k] = true; return true })
            .slice(0, 8)
            .map(p => Object.assign({}, p, { kind: "person", slash: true, you: String(p.mri).toLowerCase() === me, oid: String(p.mri).split(":").pop() }))
    }
    signal startCallWith(string mri, string name)
    function runSlash(c) {
        if (c.kind === "moreapps" || c.app) {
            root.keepSuggestionsOpen = false; field.text = ""; field.focus = false
            root.openAppStore(c.app ? c.app.id : "")
            return
        }
        if (c.name === "goto") { root.gotoMode(); return }
        if (c.status) {
            root.setStatusUntil(c.status, "Never")
            // (The line takes the keyboard from the field it hides.)
            root.slashDoneStatus = c.status
            root.slashDone = c.done
            slashDoneRow.forceActiveFocus()
            field.text = ""
            return
        }
        // /chat, /call: their person first.
        root.slashCmd = c.name; root.slashPerson = null
        field.text = ""
        field.forceActiveFocus()
        root.askSuggestions()
    }
    function pickSlashPerson(p) {
        const name = p.plain_name || p.name || ""
        if (root.slashCmd === "call") {
            root.leaveSlash()
            field.focus = false
            root.startCallWith(p.mri, name)
            return
        }
        root.slashPerson = { mri: p.mri, name: name }
        field.text = ""
        slashMessage.forceActiveFocus()
    }
    function sendSlashMessage() {
        const t = slashMessage.text.trim()
        if (!t || !root.slashPerson) return
        // (Through the cards' sender, TASK-1012: one that fails is kept in
        // that person's card and you're told, never dropped. Their chat
        // isn't opened, as before.)
        root.quickSender.send(root.slashPerson.mri, root.slashPerson.name, t, true)
        slashMessage.text = ""
        root.leaveSlash()
        field.focus = false
    }
    /// Ctrl+/ (Teams' SlashCommands): the box open on "/" and its list.
    function showCommands() {
        if (root.gotoOn) root.leaveGoto()
        root.leaveSlash()
        root.searchOpen = true
        field.text = "/"
        field.cursorPosition = 1
        field.forceActiveFocus()
        root.askSuggestions()
    }
    function leaveSlash() { root.slashCmd = null; root.slashPerson = null; root.slashDone = ""; root.slashDoneStatus = ""; field.text = ""; slashMessage.text = "" }
    signal openAppStore(string appId)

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
    // Backends.chat.loadGotoPeople).
    property bool gotoOn: false
    property var teams: []
    property var topPeople: []
    readonly property var gotoPeople: { try { return JSON.parse(Backends.chat.gotoPeopleJson || "[]") } catch (e) { return [] } }
    Connections {
        target: Backends.chat
        function onSuggestJsonChanged() {
            const r = root.reply
            if (String(r.query || "") !== "") return
            const g = (r.groups || []).find(g => g.id === "PEOPLE")
            if (g) root.topPeople = g.items
        }
    }
    readonly property var gotoAffinity: { try { return JSON.parse(Backends.chat.gotoAffinityJson || "{}") } catch (e) { return {} } }
    readonly property var gotoLocal: gotoOn ? gotoRowsFor(field.text) : []
    /// The go-to list for `text` (also the compose box's /goto list).
    function gotoRowsFor(text) {
        const q = String(text || "").toLowerCase().replace(/\s+/g, " ").trim()
        const words = q ? q.split(" ") : []
        const parts = t => String(t || "").toLowerCase().split(/[\s@._\-]+/).filter(x => !!x)
        const fits = t => { var p = parts(t); return words.every(w => p.some(x => x.startsWith(w))) }
        const match = function () { return !words.length || fits([].slice.call(arguments).join(" ")) }
        // Teams' match buckets (its RANK values: 2 the name holds the words
        // as typed, 4 they only start its words), by the first title that
        // fits; -1 none does.
        const bucket = titles => {
            if (!words.length) return 1
            for (var t of titles) if (t && fits(t)) return String(t).toLowerCase().indexOf(q) >= 0 ? 2 : 4
            return -1
        }
        const key = m => String(m || "").toLowerCase()
        const store = gotoPeople.length ? gotoPeople : topPeople
        const topOf = mri => store.find(p => key(p.mri) === key(mri))
        // Your top people that match (Teams' full-text search of its store
        // on the name and the address), the first two.
        const tops = store.filter(p => match(p.plain_name || p.name, p.sub, p.mail || p.upn))
        const chatOf = mri => chats.find(c => !c.isGroup && !c.meeting && key(c.peerMri) === key(mri))
        const asPerson = p => { var c = chatOf(p.mri); return Object.assign({}, p, { kind: "person" }, c ? { chat: c.id } : {}) }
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
                cands.push({ id: c.id, b: b, horizon: c.horizon || 0, aff: 1, row: { kind: "person", oid: String(c.peerMri).split(":").pop(), mri: c.peerMri, name: c.name, plain_name: c.plain_name || c.name, you: true, sub: Backends.core.userMail || "", chat: c.id } })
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
            var m = hi > lo ? (ranks[i] - lo) / (hi - lo) : 0
            var r = x.horizon > 0 ? Math.pow(0.97, (now - x.horizon) / 3600000) : 0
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
        return out.filter(r => { var k = r.kind === "person" ? key(r.mri) : r.thread; if (seen[k]) return false; seen[k] = true; return true }).slice(0, 10)
    }
    function gotoMode() {
        if (root.slashCmd || root.slashDone || root.slashPerson) root.leaveSlash()
        Backends.chat.loadGotoAffinity()
        Backends.chat.loadGotoPeople()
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
        // (A slash command picks from its list: Enter with nothing in it
        // does nothing.)
        if (root.slashCmd || root.slashOn) return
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
            if (item.kind === "file") Backends.core.copyText(item.url)
            else Backends.core.copyText("https://teams.microsoft.com/l/channel/" + encodeURIComponent(item.thread) + "/" + encodeURIComponent(item.title) + "?groupId=" + (item.group || ""))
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
        if (root.slashOn && (item.kind === "slash" || item.kind === "moreapps")) { root.runSlash(item); return }
        if (root.slashCmd && item.slash) { root.pickSlashPerson(item); return }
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
        case "file": Backends.files.openFile(item.url, item.title, ""); break
        case "community": Backends.core.openExternal("https://web.yammer.com/main/groups/" + encodeURIComponent(item.id)); break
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
        onHoveredChanged: if (hovered) root.prepareInside(moreInside)
        onActiveFocusChanged: if (activeFocus) root.prepareInside(moreInside)
        // (A touch has no hover: the press, before the tap.)
        onPressedDown: root.prepareInside(moreInside)
    }
    // Pinned on top, Teams' title bar shows "Unpin window" before ···
    // (window-always-on-top-button; measured on testpc2 2026-12-09): the
    // pin in brand, its tooltip with the shortcut.
    BarButton {
        id: unpinButton
        visible: root.pinned
        icon: "pin-20-filled"; glyphColor: root.th.brand
        anchors.right: premiumPill.visible ? premiumPill.left : moreButton.left
        anchors.verticalCenter: parent.verticalCenter
        Accessible.name: qsTr("Unpin window")
        onClicked: root.togglePin()
        HoverHandler { id: unpinHover }
        ToolTip.visible: unpinHover.hovered; ToolTip.delay: 500; ToolTip.text: qsTr("Unpin window") + " (Ctrl+Shift+T)"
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
        color: pillHover.hovered ? root.th.menuHover : root.th.surface
        border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
        Row {
            id: pillRow
            x: 8.67; anchors.verticalCenter: parent.verticalCenter
            spacing: 6
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "premium-16"; size: 16; color: root.th.onFill(premiumPill, root.th.text) }
            Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: premiumPill.label; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(premiumPill, root.th.text) }
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "more-horizontal-20"; size: 20; color: root.th.onFill(premiumPill, root.th.text) }
        }
        HoverHandler { id: pillHover; cursorShape: Qt.PointingHandCursor; onHoveredChanged: if (hovered) root.prepareInside(moreInside) }
        // (A touch has no hover: the press, before the tap.)
        TapHandler { onPressedChanged: if (pressed) root.prepareInside(moreInside); onTapped: moreMenu.visible = !moreMenu.visible }
        // (In Settings and more's place, it's in the Tab order as the button
        // is: Enter or Space opens the menu, made when the focus arrives.)
        activeFocusOnTab: visible
        onActiveFocusChanged: if (activeFocus) root.prepareInside(moreInside)
        Keys.onPressed: e => { if (e.key === Qt.Key_Space || e.key === Qt.Key_Return || e.key === Qt.Key_Enter) { moreMenu.visible = !moreMenu.visible; e.accepted = true } }
        Rectangle {
            anchors.fill: parent; anchors.margins: -2; radius: parent.radius + 2
            color: "transparent"; border.width: 2; border.color: root.th.pick("#000000", "#FFFFFF", "#FFFFFF")
            visible: premiumPill.activeFocus
        }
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
        onAboutToShow: moreInside.active = true
        width: 238.47; height: moreHeight + 9.33
        // Its column's height, once what it shows is made.
        property real moreHeight: 0
        readonly property Item anchorButton: premiumPill.visible ? premiumPill : moreButton
        parent: anchorButton
        x: anchorButton.width / 2 - width / 2
        y: anchorButton.height + 8
        property bool updateStaged: false
        onVisibleChanged: { if (!visible) feedbackMenu.visible = false; else updateStaged = root.be.updateStaged() }
        // What it shows, made when it first opens (TASK-0492).
        contentItem: Loader {
            id: moreInside
            active: false
            sourceComponent: Component {
                FluentSurface {
                    id: moreSurface
                    depth: 16; radius: 4; color: root.th.menu
                    Binding { target: moreMenu; property: "moreHeight"; value: moreCol.implicitHeight }
                    Component.onCompleted: root.feedbackRowRef = feedbackRow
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
                        color: mrh.hovered || (submenu && feedbackMenu.visible) ? root.th.rowHover : "transparent"
                        FluentIcon { x: 6; anchors.verticalCenter: parent.verticalCenter; name: mr.icon; size: 20; color: root.th.onFill(mr, mr.checked ? root.th.brand : root.th.textStrong) }
                        Text { x: mr.labelX; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: mr.label; font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.onFill(mr, mrh.hovered ? root.th.text : root.th.textStrong) }
                        Text { visible: !!mr.keys; anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: mr.keys; font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.onFill(mr, root.th.textSecondary) }
                        FluentIcon { visible: mr.submenu; anchors.right: parent.right; anchors.rightMargin: 6; anchors.verticalCenter: parent.verticalCenter; name: "chevron-right-20"; size: 20; color: root.th.onFill(mr, root.th.textStrong) }
                        Rectangle {
                            id: hcFill1
                            visible: mr.pill
                            anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter
                            width: 36.66; height: 20; radius: 10
                            color: root.th.brandFill
                            Text { anchors.centerIn: parent; text: qsTr("New"); font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.th.onFill(hcFill1, root.th.textOnBrand) }
                        }
                        HoverHandler { id: mrh; cursorShape: Qt.PointingHandCursor; onHoveredChanged: if (hovered) feedbackMenu.showFor(mr.submenu ? mr : null) }
                        TapHandler { onTapped: { if (mr.submenu) { feedbackMenu.showFor(mr); return } moreMenu.visible = false; mr.picked() } }
                        Accessible.role: Accessible.MenuItem
                        Accessible.name: mr.label
                        Accessible.onPressAction: { if (mr.submenu) feedbackMenu.showFor(mr); else { moreMenu.visible = false; mr.picked() } }
                    }
                    component MenuDivider: Item {
                        width: moreCol.width; height: 8.67
                        Rectangle { x: -4.67; y: 4; width: moreMenu.width; height: Math.max(0.67, 1 / Screen.devicePixelRatio); antialiasing: true; color: root.th.pick("#E0E0E0", "#3D3D3D", "#000000") }
                    }
                    component ZoomButton: Rectangle {
                        id: zb
                        property string icon
                        property string label
                        signal picked()
                        width: 24; height: 23.33; radius: 4
                        color: zbh.hovered ? root.th.rowHover : "transparent"
                        FluentIcon { anchors.centerIn: parent; name: zb.icon; size: 20; color: root.th.onFill(zb, root.th.textStrong) }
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
                // Teams' "Update and restart Teams" (more_options_menu_initiate_update,
                // first while an update is waiting): a newer OST installed over
                // this one, started by restarting.
                MenuRow { id: updateRow; visible: moreMenu.updateStaged; icon: "arrow-sync-20"; label: qsTr("Update and restart OST"); onPicked: root.be.restartApp() }
                MenuDivider { visible: updateRow.visible }
                        MenuRow { visible: Backends.core.personalAccount; icon: "premium-24"; label: qsTr("Upgrade"); onPicked: root.openUpgrade() }
                        MenuDivider { visible: Backends.core.personalAccount }
                        MenuRow { visible: root.premiumMenu === "unlock" && !Backends.core.personalAccount; icon: "premium-20"; label: qsTr("Unlock Teams Premium"); onPicked: root.openPremium("offer") }
                        MenuRow { visible: root.premiumMenu === "get" && !Backends.core.personalAccount; icon: "premium-20"; label: qsTr("Get Teams Premium"); onPicked: root.openPremium("get") }
                        MenuRow { visible: root.premiumMenu === "benefits" && !Backends.core.personalAccount; icon: "premium-20"; label: qsTr("Teams Premium benefits"); onPicked: root.openPremium("home") }
                        MenuRow { visible: root.premiumBenefitsRow && !Backends.core.personalAccount; icon: "premium-20"; label: qsTr("Teams Premium benefits"); onPicked: root.openPremium("home") }
                        MenuDivider { visible: (root.premiumMenu !== "" || root.premiumBenefitsRow) && !Backends.core.personalAccount }
                        MenuRow { icon: "pin-20"; label: root.pinned ? qsTr("Unpin window") : qsTr("Pin window on top"); keys: "Ctrl+Shift+T"; checked: root.pinned; onPicked: root.togglePin() }
                        MenuRow { icon: "settings-20"; label: qsTr("Settings"); keys: "Ctrl+,"; onPicked: root.openSettings() }
                        MenuRow { visible: !Backends.core.personalAccount; icon: "cast-20"; label: qsTr("Cast"); onPicked: root.openCast() }
                        MenuRow { visible: !Backends.core.personalAccount; icon: "arrow-download-20"; label: qsTr("Downloads"); onPicked: root.openDownloads() }
                        MenuDivider {}
                        Item {
                            width: moreCol.width; height: 27.33
                            Text { x: 8; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Zoom"); font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.textStrong }
                            Row {
                                anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter
                                spacing: 8
                                ZoomButton { icon: "subtract-20"; label: qsTr("Zoom out"); onPicked: root.zoomOut() }
                                Text {
                                    anchors.verticalCenter: parent.verticalCenter
                                    textFormat: Text.PlainText
                                    text: "(" + root.zoomPercent + ")%"
                                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.textStrong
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
                        MenuDivider { visible: Backends.core.personalAccount }
                        MenuRow { visible: Backends.core.personalAccount; icon: "person-heart-20"; label: qsTr("Teams Insider"); pill: true; onPicked: root.openInsider() }
                        MenuDivider { visible: Backends.core.personalAccount }
                        MenuRow { visible: Backends.core.personalAccount; icon: "sparkle-20"; label: qsTr("What's new"); onPicked: root.openWhatsNew() }
                    }
                }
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
        // (In Settings and more's inside, which fills it: moreInside.)
        parent: moreInside
        focus: false
        closePolicy: Popup.CloseOnPressOutsideParent
        width: 245.4; height: feedbackCol.implicitHeight + 8
        function showFor(row) {
            if (!row) { visible = false; return }
            x = -width + 4; y = row.mapToItem(moreInside, 0, 0).y - 4
            visible = true
        }
        contentItem: Rectangle {
            radius: 8
            color: root.th.menu
            border.color: root.th.dividerSoft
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
                        width: feedbackCol.width; height: 36; radius: root.th.radius
                        color: fbh.hovered ? root.th.rowHover : "transparent"
                        FluentIcon { x: 12; anchors.verticalCenter: parent.verticalCenter; name: parent.modelData.icon; size: 20; color: root.th.onFill(hcFill2, root.th.textStrong) }
                        Text { x: 44; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: parent.modelData.label; font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.onFill(hcFill2, root.th.text) }
                        Text { anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: parent.modelData.keys; font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.onFill(hcFill2, root.th.textSecondary) }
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
    // (Feedback ▸, once Settings and more has been opened.)
    property var feedbackRowRef: null
    function feedbackMenuForTest() { moreMenu.visible = true; feedbackMenu.showFor(feedbackRowRef) }
    // This device's other accounts (refreshed every half minute and when
    // the flyout opens).
    property var otherAccounts: []
    // (Read again only when the device's accounts changed, as the app
    // bar's list does: parsing and handing out the same list every half
    // minute was idle work that brought code back after the away trim;
    // TASK-0492.)
    property string accountsStamp: ""
    function refreshAccounts() {
        const st = Backends.core.hubStamp()
        if (st === accountsStamp) return
        accountsStamp = st
        otherAccounts = JSON.parse(Backends.core.otherAccountsJson())
    }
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
        color: profileHover.hovered ? root.th.titleHover : "transparent"
        HoverHandler { id: profileHover; onHoveredChanged: if (hovered) root.prepareInside(menuInside) }
        // (A touch has no hover: the press, before the tap.)
        TapHandler { onPressedChanged: if (pressed) root.prepareInside(menuInside); onTapped: menu.visible = !menu.visible }
        // Tab reaches it and Enter or Space opens the flyout, as Teams'
        // (a button, tabIndex 0); the flyout is made when the keyboard (or
        // a screen reader) comes onto it, as on hover.
        activeFocusOnTab: true
        onActiveFocusChanged: if (activeFocus) root.prepareInside(menuInside)
        Keys.onPressed: e => { if (e.key === Qt.Key_Space || e.key === Qt.Key_Return || e.key === Qt.Key_Enter) { menu.visible = !menu.visible; e.accepted = true } }
        Accessible.role: Accessible.Button
        Accessible.onPressAction: menu.visible = !menu.visible
        Rectangle {
            anchors.fill: parent; anchors.margins: -2; radius: parent.radius + 2
            color: "transparent"; border.width: 2; border.color: root.th.pick("#000000", "#FFFFFF", "#FFFFFF")
            visible: profile.activeFocus
        }
        Accessible.name: multi ? qsTr("Your profile, status %1 for %2 in %3").arg(root.selfLabel).arg(root.userMail).arg(root.orgName) : qsTr("Your profile")
        Text {
            visible: profile.multi
            x: 6.7; anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, 107.9); elide: Text.ElideRight
            textFormat: Text.PlainText
            text: root.orgName
            font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
            color: root.th.textStrong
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
            outOfOffice: !!root.presenceInfo.outOfOffice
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
            color: capHover.hovered ? (danger ? root.th.hc("#C42B1C", "#1AEBFF") : root.th.titleHover) : "transparent"
            HoverHandler { id: capHover }
            TapHandler { onTapped: cap.clicked() }
            Canvas {
                id: glyphs
                anchors.centerIn: parent
                width: 12; height: 12
                property color ink: capHover.hovered && cap.danger ? "white" : root.th.titleIcon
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
    readonly property var statuses: Presence.statuses
    // A status as the menu names it (Appear away…); any other value as
    // cards do (Presence.label).
    function statusLabel(p) {
        const k = (p || "Available").toLowerCase()
        const s = statuses.find(s => s.key.toLowerCase() === k)
        return s ? s.label : (Presence.label(p) || p)
    }
    readonly property var presenceInk: ({ available: "#13A10E", away: "#EAA300", busy: "#D13438", dnd: "#D13438", offline: "#616161" })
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
        const t = root.th.time(d)
        return d.toDateString() === now.toDateString() ? t : root.th.fmtDate(d, "MMM d") + ", " + t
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
    ProfilePictureDialog { id: pictureDialog; work: !root.personal }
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
        onAboutToShow: menuInside.active = true
        property string page: "main"
        width: 320; height: page === "main" ? mainHeight : (page === "duration" ? durationHeight : noteHeight) + 8
        // Its pages' heights, once what it shows is made.
        property real mainHeight: 0
        property real durationHeight: 0
        property real noteHeight: 0
        parent: profile
        x: root.width - 8 - width - profile.x
        y: root.height + 4 - profile.y
        onVisibleChanged: if (!visible) {
            if (root.pr.statusMenu) { root.pr.statusMenu.close(); root.pr.pauseMenu.close(); root.pr.editMenu.close(); root.pr.workMenu.close() }
            page = "main"
        }
        // What it shows, made when it first opens (TASK-0492).
        contentItem: Loader {
            id: menuInside
            active: false
            sourceComponent: Component {
                Rectangle {
                    id: flyoutBody
                    radius: 8
                    color: root.th.menu
                    border.color: root.th.dividerSoft
                    Binding { target: menu; property: "mainHeight"; value: menuCol.implicitHeight }
                    Binding { target: menu; property: "durationHeight"; value: durationLoader.implicitHeight }
                    Binding { target: menu; property: "noteHeight"; value: noteLoader.implicitHeight }
                    // (The pages add theirs as they're made.)
                    Component.onCompleted: root.pr = { statusMenu: statusMenu, pauseMenu: pauseMenu, editMenu: editMenu, workMenu: workMenu, orgLine: orgLine,
                                                       needPages: flyoutBody.needPages }
                    /// Its Duration and Set status message pages: made with the
                    /// warm-up (the pointer, the keyboard or a press on the
                    /// profile button), else 150 ms after an open without one, so
                    /// that open (an accessibility press) shows the main page
                    /// without making them; or at once when one is asked for
                    /// (TASK-0492).
                    function needPages() { durationLoader.active = true; noteLoader.active = true }
                    function showPage(name) {
                        needPages()
                        if (name === "note") root.pr.notePage.start(); else root.pr.durationPage.start()
                        menu.page = name
                    }
                    Timer { interval: 150; running: menu.opened && !noteLoader.active; onTriggered: flyoutBody.needPages() }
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
                                font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.Bold; textFormat: Text.PlainText
                                lineHeight: 20; lineHeightMode: Text.FixedHeight
                                color: root.th.text
                            }
                            Text {
                                anchors.right: parent.right; anchors.rightMargin: 16; anchors.verticalCenter: parent.verticalCenter
                                text: qsTr("Sign out")
                                font.family: root.th.font; font.pixelSize: root.th.small
                                color: root.th.textStrong
                                HoverHandler { cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: { menu.visible = false; root.signOut() } }
                                Accessible.role: Accessible.Button
                                Accessible.name: qsTr("Sign out")
                            }
                        }
                        Item {
                            width: parent.width; height: 80
                    // Your picture changes your picture (Teams' "Change profile
                    // photo" item: on hover the picture dims under a camera and
                    // says "Change or add profile picture").
                    Item {
                        id: meAvatar
                        x: 18; anchors.verticalCenter: parent.verticalCenter; width: 56; height: 56
                        Avatar { anchors.fill: parent; name: root.userName || "?"; size: 56; photoId: "me" }
                        Rectangle {
                            anchors.fill: parent; radius: width / 2
                            visible: meAvatarHover.hovered || meAvatar.activeFocus
                            color: Qt.rgba(0, 0, 0, 0.45)
                            FluentIcon { anchors.centerIn: parent; name: "camera-20-filled"; size: 20; color: "white" }
                        }
                        activeFocusOnTab: true
                        HoverHandler { id: meAvatarHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: { menu.visible = false; pictureDialog.open() } }
                        Keys.onPressed: e => { if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) { menu.visible = false; pictureDialog.open(); e.accepted = true } }
                        ToolTip.visible: meAvatarHover.hovered; ToolTip.delay: 500; ToolTip.text: qsTr("Change or add profile picture")
                        Accessible.role: Accessible.MenuItem
                        Accessible.name: qsTr("Change profile photo")
                    }
                            Column {
                                x: 88; anchors.verticalCenter: parent.verticalCenter
                                width: parent.width - 100
                                Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: root.userName; font.family: root.th.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: root.th.text }
                                Text { visible: root.userMail.length > 0; width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: root.userMail; font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.textStrong }
                                // View account ↗ (opens the Microsoft account page in the
                                // browser, as Teams does); a personal account's is "My
                                // Microsoft account" (account.microsoft.com).
                                Row {
                                    spacing: 4
                                    readonly property string label: root.personal ? qsTr("My Microsoft account") : qsTr("View account")
                                    Text { textFormat: Text.PlainText; text: parent.label; font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.textStrong }
                                    FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "open-16"; size: 12; color: root.th.textStrong }
                                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: { menu.visible = false; Backends.core.openExternal(root.personal ? "https://account.microsoft.com/" : "https://myaccount.microsoft.com/") } }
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
                    property string accessibleName: label
                            property color iconColor: root.th.textStrong
                            default property alias lead: frLead.data
                            signal clicked()
                            width: menuCol.width - 8; x: 4; height: 36; radius: root.th.radius
                            color: frh.hovered || active ? root.th.rowHover : "transparent"
                            Item { id: frLead; x: 78; width: 20; height: 20; anchors.verticalCenter: parent.verticalCenter }
                            FluentIcon { visible: !!fr.icon; x: 78; anchors.verticalCenter: parent.verticalCenter; name: fr.icon; size: 20; color: root.th.onFill(fr, fr.iconColor) }
                            Text { x: 108; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: fr.label; font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.onFill(fr, root.th.text) }
                            FluentIcon { visible: fr.chevron; anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter; name: "chevron-right-12"; size: 12; color: root.th.onFill(fr, root.th.textStrong) }
                            HoverHandler { id: frh; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: fr.clicked() }
                            Accessible.role: Accessible.Button
                    Accessible.name: fr.accessibleName
                        }
                        // Your status: the Fluent status menu beside it.
                        FlyoutRow {
                            id: statusRow
                    label: root.selfLabel
                    // (Teams' aria-label: "{{availability}}, change status".)
                    accessibleName: qsTr("%1, change status").arg(root.selfLabel)
                            active: statusMenu.opened
                    PresenceBadge { anchors.centerIn: parent; total: 16; presence: root.presence || "PresenceUnknown"; outOfOffice: !!root.presenceInfo.outOfOffice }
                            onClicked: statusMenu.opened ? statusMenu.close() : statusMenu.open()
                        }
                        // Pause notifications ▸ 10 minutes, 30 minutes, 1 hour, Today,
                        // Custom | Notifications settings (a submenu to the flyout's
                        // left, its top at the row's).
                        FlyoutRow {
                            id: pauseRow
                            visible: !root.paused && !root.personal
                            icon: pauseMenu.opened || pauseRowHover.hovered ? "alert-20-filled" : "alert-20"
                            iconColor: pauseMenu.opened || pauseRowHover.hovered ? root.th.brand : root.th.textStrong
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
                                color: root.th.pick("#F5F5F5", "#2E2E2E", "#000000")
                                HoverHandler { id: pausedHover }
                                readonly property bool actions: pausedHover.hovered || editPause.activeFocus || resumePause.activeFocus || editMenu.opened
                                Text { x: 8; y: 8; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Notifications paused"); font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.th.text }
                                Text { x: 8; y: 36; height: 10; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: qsTr("Until %1").arg(root.statusUntil ? root.untilText(root.statusUntil) : ""); font.family: root.th.font; font.pixelSize: 10; color: root.th.textStrong }
                                Rectangle {
                                    id: editPause
                                    x: 184; y: 17; width: 20; height: 20; radius: 4
                                    opacity: pausedCard.actions ? 1 : 0
                                    color: "transparent"
                                    activeFocusOnTab: true
                                    FluentIcon { anchors.centerIn: parent; name: editHoverP.hovered || editMenu.opened ? "edit-16-filled" : "edit-16"; size: 16; color: editHoverP.hovered || editMenu.opened ? root.th.brand : root.th.textStrong }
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
                                    FluentIcon { anchors.centerIn: parent; name: resumeHover.hovered ? "dismiss-16-filled" : "dismiss-16"; size: 16; color: resumeHover.hovered ? root.th.brand : root.th.textStrong }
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
                // (Not while you're out of office: Teams 26304's me control,
                // `hideSetWorkLocation || presence.availability.outOfOffice
                // .isOutOfOffice`, live on testpc2 2026-12-10.)
                        FlyoutRow {
                            id: workRow
                    visible: !root.personal && !root.presenceInfo.outOfOffice
                    // (Its menu lives in the overlay: it goes with the row.)
                    onVisibleChanged: if (!visible) workMenu.close()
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
                    // Remote from your work plan (ScheduledLocation) is the
                    // regular home in the row's text colour; picked by hand,
                    // the filled one in brand (Teams 26304, testpc2
                    // 2026-12-10, beside winpc 2026-11-10).
                    readonly property bool planned: loc === "Remote" && detail.source === "ScheduledLocation"
                    icon: verified ? "building-checkmark-20" : loc === "Office" ? "building-checkmark-20-filled" : planned ? "home-20" : loc === "Remote" ? "home-20-filled" : "location-add-20"
                    iconColor: (loc === "Office" && !verified) || (loc === "Remote" && !planned) || workMenu.opened ? root.th.brand : root.th.textStrong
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
                                background: FluentSurface { depth: 16; radius: 4; color: root.th.menu }
                                contentItem: Column {
                                    Text { width: parent.width; height: 32; leftPadding: 12; verticalAlignment: Text.AlignVCenter; text: qsTr("For today"); font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.th.textSecondary }
                                    Repeater {
                                        model: [{ key: "Office", label: qsTr("Office"), icon: "building-20" }, { key: "Remote", label: qsTr("Remote"), icon: "home-20" }]
                                        WorkItem { required property var modelData; iconX: 12; labelX: 38; icon: modelData.icon; label: modelData.label; onClicked: { menu.visible = false; root.setWorkLocation(modelData.key) } }
                                    }
                                    Item { visible: !!workRow.loc; width: parent.width; height: 8.6; Rectangle { x: -4; width: 240; height: root.th.tableBorder; anchors.verticalCenter: parent.verticalCenter; color: root.th.divider } }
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
                                    color: wiHover.hovered ? root.th.menuHover : "transparent"
                                    FluentIcon { x: wi.iconX; anchors.verticalCenter: parent.verticalCenter; name: wi.icon; size: 20; color: root.th.onFill(wi, root.th.textStrong) }
                                    Text { x: wi.labelX; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: wi.label; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(wi, root.th.textStrong) }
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
                            onClicked: flyoutBody.showPage("note")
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
                                color: root.th.pick("#F5F5F5", "#2E2E2E", "#000000")
                                Text {
                                    id: noteShown
                                    x: 12; y: 12; width: parent.width - 24 - (noteHover.hovered ? 56 : 0)
                                    wrapMode: Text.Wrap
                                    textFormat: Text.RichText
                                    text: "<style>.mention, .mention-me { color: " + root.th.brandForeground1 + "; }</style>" + (root.statusNoteHtml || root.th.esc(root.statusNote))
                                    lineHeight: 20; lineHeightMode: Text.FixedHeight
                                    font.family: root.th.font; font.pixelSize: 14; color: root.th.text
                                }
                                HoverHandler { id: noteHover }
                                TapHandler { onTapped: flyoutBody.showPage("note") }
                                Row {
                                    visible: noteHover.hovered
                                    anchors.right: parent.right; anchors.rightMargin: 4; y: 4
                                    Rectangle {
                                        id: hcFill3
                                        width: 24; height: 24; radius: 4
                                        color: editHover.hovered ? root.th.menuHover : "transparent"
                                        FluentIcon { anchors.centerIn: parent; name: "edit-20"; size: 16; color: root.th.onFill(hcFill3, root.th.textSecondary) }
                                        HoverHandler { id: editHover; cursorShape: Qt.PointingHandCursor }
                                        TapHandler { onTapped: flyoutBody.showPage("note") }
                                        Accessible.role: Accessible.Button; Accessible.name: qsTr("Set status message")
                                    }
                                    Rectangle {
                                        id: hcFill4
                                        width: 24; height: 24; radius: 4
                                        color: delHover.hovered ? root.th.menuHover : "transparent"
                                        FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 16; color: root.th.onFill(hcFill4, root.th.textSecondary) }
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
                                color: acctHover.hovered ? root.th.pick("#EBEBEB", "#333333", "#1AEBFF") : root.th.pick("#F5F5F5", "#292929", "#000000")
                                Avatar { x: 16; y: 0.6; size: 48; name: acctRow.modelData.name || acctRow.modelData.upn; photoId: acctRow.modelData.objectId || "" }
                                PresenceBadge { x: 52; y: 36.6; total: 12; presence: acctRow.modelData.availability || "Offline" }
                                Column {
                                    x: 76; y: 8.6
                                    width: parent.width - 92
                                    Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: acctRow.modelData.name || acctRow.modelData.upn; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.onFill(acctRow, root.th.text) }
                                    Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: acctRow.modelData.upn; font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.onFill(acctRow, root.th.text) }
                                }
                                HoverHandler { id: acctHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: { menu.visible = false; Backends.core.switchAccount(acctRow.modelData.profile) } }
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
                            color: addHover.hovered ? root.th.pick("#E0E0E0", "#3D3D3D", "#1AEBFF") : root.th.pick("#F0F0F0", "#1F1F1F", "#000000")
                            bottomLeftRadius: 8; bottomRightRadius: 8
                            Rectangle { width: parent.width; height: 1.3; color: root.th.pick("#F5F5F5", "#2E2E2E", "#FFFFFF") }
                            // Teams' 32 px round slot (#E6E6E6) with the glyph.
                            Rectangle {
                                x: 26; y: 1.3 + (65 - 32) / 2; width: 32; height: 32; radius: 16
                                color: root.th.pick("#E6E6E6", "#3D3D3D", "#000000")
                                border.color: root.th.highContrast ? "#FFFFFF" : "transparent"; border.width: 0.67
                                FluentIcon { anchors.centerIn: parent; name: "person-add-20"; size: 16; color: root.th.onFill(addAcct, root.th.textSecondary) }
                            }
                            Text { x: 76; y: 1.3 + (65 - 20) / 2; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Add another account"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(addAcct, root.th.text) }
                            HoverHandler { id: addHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: { menu.visible = false; Backends.core.addAccount() } }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Add another account")
                        }
                    }
                    // The status choices, as Teams' menu: the statuses, Duration, Reset status.
                    MenuPopup {
                        id: statusMenu
                        x: 72; y: statusRow.y + statusRow.height + 2
                        items: root.statuses.map(s => ({ label: s.label, icon: "presence-" + Presence.kind(s.key) + "-16",
                                                           iconColor: root.presenceInk[Presence.kind(s.key)] }))
                            .concat([{ separator: true }, { label: qsTr("Duration"), icon: "clock-20", chevron: true },
                                     { separator: true }, { label: qsTr("Reset status"), icon: "arrow-reset-20" }])
                        onPicked: i => {
                            const n = root.statuses.length
                            if (i < n) { menu.visible = false; root.setStatus(root.statuses[i].key) }
                            else if (i === n + 1) flyoutBody.showPage("duration")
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
                        color: ddTap.pressed ? root.th.pressed : ddHover.hovered ? root.th.menuHover : root.th.inputFilled
                        activeFocusOnTab: true
                        Rectangle {
                            anchors.bottom: parent.bottom; width: parent.width; height: 1; radius: 0
                            color: root.th.brand; visible: dd.activeFocus
                        }
                        FluentIcon { visible: !!dd.leadIcon; x: 12; anchors.verticalCenter: parent.verticalCenter; name: dd.leadIcon; size: 16; color: root.th.onFill(dd, dd.leadColor || root.th.text) }
                        Text {
                            x: dd.leadIcon ? 36 : 12; anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - x - 12 - 20 - 4; elide: Text.ElideRight
                            textFormat: Text.PlainText
                            text: dd.options.length ? dd.options[dd.current].label : ""
                            font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.onFill(dd, root.th.text)
                        }
                        FluentIcon { anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-20"; size: 20; color: root.th.onFill(dd, root.th.text) }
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
                        color: !enabled ? root.th.bgDisabled : pbh.hovered ? root.th.brandHover : root.th.brandFill
                        Text { anchors.centerIn: parent; textFormat: Text.PlainText; text: pb.label; color: root.th.onFill(pb, pb.enabled ? "white" : root.th.disabled); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold }
                        HoverHandler { id: pbh; cursorShape: pb.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor }
                        TapHandler { enabled: pb.enabled; onTapped: pb.clicked() }
                        Accessible.role: Accessible.Button
                        Accessible.name: label
                    }
                    // Duration, laid out as Teams' page (measured in the client, 320 x 273):
                    // "Back"; Status and "Reset status after" (default Today) as Fluent
                    // filled-darker Dropdowns; Done.
            // Custom (Teams 26304, measured on testpc2 2026-12-09): the page
            // grows to 320 x 325 with "Expiration date" (a 170 x 32 filled
            // date picker, "Wed Dec 09 2026") and "Expiration time" (107 x 33,
            // the day's half hours) under the dropdown, Done 52 px lower.
                    Loader {
                        id: durationLoader
                        active: false
                        sourceComponent: Component {
                            Item {
                                id: durationPage
                                visible: menu.page === "duration"
                                Component.onCompleted: root.pr = Object.assign({}, root.pr, { durationPage: durationPage })
                        width: 320; implicitHeight: (custom ? 325 : 273) - 8
                                readonly property var durations: [
                                    { key: "HalfHour", label: qsTr("30 minutes") }, { key: "OneHour", label: qsTr("1 hour") },
                            { key: "TwoHours", label: qsTr("2 hours") }, { key: "Today", label: qsTr("Today") }, { key: "ThisWeek", label: qsTr("This week") },
                            { key: "Custom", label: qsTr("Custom") }
                                ]
                        readonly property bool custom: durations[durationPick.current].key === "Custom"
                        property date until: new Date()
                        function nextSlot(d) { const ms = 30 * 60000; return new Date(Math.ceil(d.getTime() / ms) * ms) }
                        readonly property date today: { const d = new Date(); d.setHours(0, 0, 0, 0); return d }
                        readonly property date yearAhead: { const d = new Date(); d.setFullYear(d.getFullYear() + 1); return d }
                        // The chosen day's half hours, those already past greyed.
                        readonly property var slots: {
                            const day = new Date(until.getFullYear(), until.getMonth(), until.getDate())
                            const now = Date.now()
                            const out = []
                            for (let i = 0; i < 48; i++) {
                                const t = new Date(day.getTime()); t.setMinutes(i * 30)
                                out.push({ label: root.th.time(t), time: t, disabled: t.getTime() <= now })
                            }
                            return out
                        }
                                function start() {
                                    const i = root.statuses.findIndex(s => s.key.toLowerCase() === (root.presence || "Available").toLowerCase())
                                    statusPick.current = Math.max(0, i)
                                    durationPick.current = 3
                            until = nextSlot(new Date())
                                    statusPick.forceActiveFocus()
                                }
                                Rectangle {
                                    id: hcFill5
                                    x: 16; y: 18; width: 57; height: 21; radius: 4
                                    color: durBack.hovered ? root.th.menuHover : "transparent"
                                    FluentIcon { x: 1; y: 1; name: "chevron-left-20"; size: 20; color: root.th.onFill(hcFill5, root.th.textStrong) }
                                    Text { x: 27; y: 1; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Back"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.onFill(hcFill5, root.th.textStrong) }
                                    HoverHandler { id: durBack; cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: menu.page = "main" }
                                    Accessible.role: Accessible.Button
                                    Accessible.name: qsTr("Back")
                                }
                                Rectangle { x: 11; y: 43; width: 298; height: 1; color: root.th.divider }   // Fluent MenuDivider (NeutralStroke2)
                                Text { x: 16; y: 61; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Status"); font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text }
                                FilledDropdown {
                                    id: statusPick
                                    x: 16; y: 85
                                    options: root.statuses.map(s => ({ label: s.label, icon: "presence-" + Presence.kind(s.key) + "-16", color: root.presenceInk[Presence.kind(s.key)] }))
                                    leadIcon: options.length ? options[current].icon : ""
                                    leadColor: options.length ? options[current].color : root.th.text
                                }
                                Text { x: 16; y: 142; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Reset status after"); font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.textStrong }
                                FilledDropdown { id: durationPick; x: 16; y: 166; options: durationPage.durations }
                        DatePickerField {
                            visible: durationPage.custom
                            x: 16; y: 208; width: 170; height: 32
                            filled: true; format: "ddd MMM dd yyyy"; keepInWindow: true
                            date: durationPage.until
                            minDate: durationPage.today; maxDate: durationPage.yearAhead
                            onPicked: d => {
                                const t = new Date(d.getFullYear(), d.getMonth(), d.getDate(), durationPage.until.getHours(), durationPage.until.getMinutes())
                                durationPage.until = t.getTime() <= Date.now() ? durationPage.nextSlot(new Date()) : t
                            }
                            Accessible.name: qsTr("Expiration date")
                        }
                        OutlineDropdown {
                            visible: durationPage.custom
                            x: 196; y: 207; width: 107; height: 33
                            filled: true; labelRight: 30
                            accessibleName: qsTr("Expiration time")
                            options: durationPage.slots
                            current: durationPage.until.getHours() * 2 + Math.floor(durationPage.until.getMinutes() / 30)
                            onPicked: i => durationPage.until = durationPage.slots[i].time
                        }
                                PrimaryButton {
                            x: 208; y: durationPage.custom ? 278 : 226; width: 96
                                    label: qsTr("Done")
                            onClicked: {
                                menu.visible = false
                                const st = root.statuses[statusPick.current].key
                                if (durationPage.custom) root.setStatusAt(st, durationPage.until.toISOString())
                                else root.setStatusUntil(st, durationPage.durations[durationPick.current].key)
                            }
                        }
                    }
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
                        color: root.th.inputFilled; border.color: root.th.transparentStroke
                        activeFocusOnTab: true
                        border.width: 0
                        // Borders drawn per side (the bottom one differs).
                        Rectangle { anchors.fill: parent; radius: 4; color: "transparent"; border.width: 1; visible: fd.engaged || fdTap.pressed || fdHover.hovered
                            border.color: fd.engaged || fdTap.pressed ? root.th.strokePressed : root.th.strokeHover }
                        Rectangle { x: 2; width: parent.width - 4; height: 1; anchors.bottom: parent.bottom; visible: fd.engaged || fdTap.pressed || fdHover.hovered
                            color: fd.engaged || fdTap.pressed ? root.th.strokeAccessiblePressed : root.th.strokeAccessibleHover }
                        // Fluent's ::after: a 4 px bar with rounded bottom corners, of
                        // which only the bottom 2 px show, scaled from the centre.
                        Item {
                            y: parent.height - 2; width: parent.width; height: 2; clip: true
                            transform: Scale { origin.x: fd.width / 2; xScale: fd.engaged ? 1 : 0
                                Behavior on xScale { NumberAnimation { duration: fd.engaged ? 200 : 50; easing.type: fd.engaged ? Easing.OutCubic : Easing.InCubic } } }
                            Rectangle { y: -2; width: parent.width; height: 4; radius: 4; color: root.th.brand }
                        }
                        FluentIcon { visible: !!fd.leadIcon; x: 13; anchors.verticalCenter: parent.verticalCenter; name: fd.leadIcon; size: 16; color: fd.leadColor || root.th.text }
                        Text {
                            x: fd.leadIcon ? 41 : 13; anchors.verticalCenter: parent.verticalCenter
                            width: parent.width - x - 11 - 20 - 4; elide: Text.ElideRight
                            textFormat: Text.PlainText
                            text: fd.options.length ? fd.options[fd.current].label : ""
                            font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text
                        }
                        FluentIcon { anchors.right: parent.right; anchors.rightMargin: 11; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-20"; size: 20; color: root.th.textSecondary }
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
                    Loader {
                        id: noteLoader
                        active: false
                        sourceComponent: Component {
                            Item {
                                id: notePage
                                visible: menu.page === "note"
                                Component.onCompleted: root.pr = Object.assign({}, root.pr, { notePage: notePage, noteText: noteText, notePicker: notePicker, pinBox: pinBox })
                                width: 320; implicitHeight: 522 - 8
                                property bool saving: false
                                readonly property var clearAfter: [
                                    { key: "Never", label: qsTr("Never") }, { key: "Today", label: qsTr("Today") }, { key: "OneHour", label: qsTr("1 hour") },
                                    { key: "FourHours", label: qsTr("4 hours") }, { key: "ThisWeek", label: qsTr("This week") }
                                ]
                                // Teams focuses the editor when the page opens.
                                function start() { saving = false; notePicker.asked = ({}); noteText.text = ""; noteText.insert(0, root.th.esc(root.statusNote)); pinBox.checked = root.statusNotePinned; clearPick.current = 0; noteText.mentionAt = -1; notePicker.close(); noteText.forceActiveFocus() }
                                // A picked person goes in as Teams' editor puts them: one token
                                // per word of their name (sent as one mention), and no space
                                // after it, only a word joiner (TASK-0449: ComposeBox's
                                // afterPick, not counted or sent).
                                function pickMention(p) {
                                    const at = noteText.mentionAt, end = noteText.cursorPosition
                                    if (at < 0) return
                                    noteText.mentionAt = -1; notePicker.close()
                                    const words = String(p.name || "").split(/\s+/).filter(w => w)
                                    const style = 'style="color:' + root.th.brandForeground1 + '; text-decoration:none"'
                                    const html = words.map(w => '<a href="' + root.th.esc('mention:' + p.mri) + '" ' + style + '>' + root.th.esc(w) + '</a>').join("&nbsp;") + "&#x2060;"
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
                                        try { v = JSON.parse(Backends.core.notePeopleJson || "null") } catch (e) {}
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
                                    background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
                                    Text { x: 20; y: 10.7; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Suggestions"); font.family: root.th.font; font.pixelSize: 14; color: root.th.textStrong }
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
                                            color: index === notePicker.current ? root.th.pick("#E6E6E6", "#3D3D3D", "#1AEBFF") : npHover.hovered ? root.th.menuHover : "transparent"
                                            Avatar { x: 19.6; y: 7.6; size: 32; name: np.modelData.name; photoId: np.modelData.mri }
                                            Text { x: 59.7; y: 5.7; height: 20; verticalAlignment: Text.AlignVCenter; width: 220; elide: Text.ElideRight; textFormat: Text.PlainText; text: np.modelData.name; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(np, root.th.text) }
                                            Text { x: 59.7; y: 25.7; height: 16; verticalAlignment: Text.AlignVCenter; width: 220; elide: Text.ElideRight; textFormat: Text.PlainText; text: np.modelData.mail; font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(np, root.th.text) }
                                            HoverHandler { id: npHover; cursorShape: Qt.PointingHandCursor }
                                            TapHandler { onTapped: notePage.pickMention(np.modelData) }
                                            Accessible.role: Accessible.ListItem; Accessible.name: np.modelData.name
                                        }
                                    }
                                }
                                Rectangle {
                                    id: hcFill6
                                    x: 16; y: 16; width: 21; height: 21; radius: 4
                                    color: backHover.hovered ? root.th.menuHover : "transparent"
                                    FluentIcon { x: 1; y: 1; name: "chevron-left-20"; size: 20; color: root.th.onFill(hcFill6, root.th.textStrong) }
                                    HoverHandler { id: backHover; cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: menu.page = "main" }
                                    Accessible.role: Accessible.Button
                                    Accessible.name: qsTr("Back")
                                }
                                Text { x: 53; y: 17; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Set status message"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.text }
                                Text { x: 53; y: 37; height: 16; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: root.userMail; font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.textSecondary }
                                Rectangle {
                                    x: 16; y: 71; width: 288; height: 240; radius: 3
                                    color: root.th.editorFilled; border.color: root.th.transparentStroke
                                    clip: true
                                    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 2; color: root.th.brand; visible: noteText.activeFocus }
                                    TextEdit {
                                        id: noteText
                                        x: 8; y: 8; width: parent.width - 16; height: parent.height - 16 - 20
                                        wrapMode: TextEdit.Wrap
                                        // Rich text: @mentions are tokens, as in Teams' editor.
                                        textFormat: TextEdit.RichText
                                        font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text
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
                                                Backends.core.noteMentionPeople(q)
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
                                        Text { visible: noteText.length === 0; text: qsTr("Type @ to mention someone in your status"); font: parent.font; color: root.th.textSecondary }
                                        Accessible.name: qsTr("Type @ to mention someone in your status")
                                    }
                                    Text {
                                        anchors.right: parent.right; anchors.rightMargin: 8; y: 211; height: 20
                                        verticalAlignment: Text.AlignVCenter
                                        textFormat: Text.PlainText
                                        text: noteText.count + " / 280"
                                        font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.textSecondary
                                    }
                                }
                                Item {
                                    x: 16; y: 341; width: 238; height: 39
                                    // Teams free has no "Show when people message me".
                                    visible: !Backends.core.personalAccount
                                    Rectangle {
                                        id: pinBox
                                        property bool checked: false
                                        x: 2; y: 10; width: 16; height: 16; radius: 2
                                        color: checked ? root.th.checkedFill : "transparent"; border.color: checked ? root.th.checkedFill : root.th.textSecondary; border.width: 1
                                        FluentIcon { anchors.centerIn: parent; visible: pinBox.checked; name: "checkmark-12-filled"; size: 12; color: root.th.onFill(pinBox, "white") }
                                        Accessible.role: Accessible.CheckBox
                                        Accessible.checked: checked
                                        Accessible.name: qsTr("Show when people message me")
                                    }
                                    Text { x: 30; y: 8; text: qsTr("Show when people message me"); font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text }
                                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: pinBox.checked = !pinBox.checked }
                                }
                                Rectangle {
                                    x: 254; y: 349; width: 24; height: 24; radius: 4
                                    visible: !Backends.core.personalAccount
                                    color: "transparent"
                                    FluentIcon { x: 2; y: 2; name: "info-20"; size: 20; color: root.th.textStrong }
                                    HoverHandler { id: infoHover }
                                    ToolTip {
                                        visible: infoHover.hovered; width: 240
                                        background: FluentSurface { depth: 16; radius: 4 }
                                        contentItem: Text { text: qsTr("Your status message will show above the compose message box when someone sends you a message or @mentions you."); wrapMode: Text.Wrap; font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text }
                                    }
                                    Accessible.role: Accessible.Button
                                    Accessible.name: qsTr("Your status message will show above the compose message box when someone sends you a message or @mentions you.")
                                }
                                Text { x: 16; y: 390; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Clear status message after"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.textStrong }
                                Dropdown { id: clearPick; x: 16; y: 424; width: 288; options: notePage.clearAfter }
                                // Teams' "Schedule out of office" link (16, 478) opens
                                // Settings ▸ General ▸ Out of office.
                                Text {
                                    x: 18; y: 480; height: 20; verticalAlignment: Text.AlignVCenter
                                    text: qsTr("Schedule out of office"); font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.brand
                                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                                    TapHandler { onTapped: { menu.visible = false; root.openOutOfOffice() } }
                                    Accessible.role: Accessible.Link
                                    Accessible.name: qsTr("Schedule out of office")
                                }
                                PrimaryButton {
                                    x: 191; y: 474
                                    label: notePage.saving ? qsTr("Saving...") : qsTr("Done")
                                    enabled: !notePage.saving && (noteText.getText(0, noteText.length).trim().length > 0 || root.statusNote.length > 0)
                                    onClicked: { notePage.saving = true; root.setStatusNote(noteText.getText(0, noteText.length).trim().length ? noteText.text : "", pinBox.checked && !Backends.core.personalAccount, notePage.clearAfter[clearPick.current].key) }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    signal setStatusUntil(string status, string duration)
    /// The status until a chosen time (Duration ▸ Custom).
    signal setStatusAt(string status, string untilIso)
    signal setStatusNote(string message, bool pinned, string clearAfter)
    signal openOutOfOffice()
    // A status message save finished: close on success, as Teams does.
    function statusNoteSaved(ok, message, pinned, html) {
        if (root.pr.notePage) root.pr.notePage.saving = false
        if (ok) { root.statusNote = message; root.statusNoteHtml = html || ""; root.statusNotePinned = pinned; menu.visible = false }
    }
}
