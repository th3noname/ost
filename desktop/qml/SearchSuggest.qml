pragma ComponentBehavior: Bound
// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls.Basic
import com.ost.desktop

// The title bar search's suggestions under the box, as Teams desktop draws
// them (measured on winpc 2026-11-27, Teams 26304, from its DOM at 1x):
// a white flyout (radius 4, Fluent shadow 16) as wide as the box, at most
// 70% of the window tall. On top the scope pills (Messages, Files,
// Channels, Group chats, Meetings, Images: 24 tall, radius 32, #E8EBFA,
// 12/14 text 10.7 in, 8 apart, at 17.7, 12.7); then the groups, which
// scroll: nothing typed, "People" (a row of 80-wide cells, 88 apart: the
// 32 px picture over the first name and the rest, 12 px) and
// "Suggestions"; typing, the top hits (no heading), "Recent messages" (5
// and "See more messages for …"), People, Files, Channels, Teams, Group
// Chats, Meetings and Recent images. Headings are 12/17 #616161 in a 37 px
// band; rows put a 32 px picture at 17.7 and the text (14/20, the typed
// words bold; second lines 11/16 #424242) at 59.7. At the bottom, over a
// 0.67 #F0F0F0 line: "Tip: Go right to a chat or channel (Ctrl+G)" (44)
// with nothing typed, else "Press Enter to view all results" (32, brand
// semibold, Enter in a key box); then "Send feedback" with the thumbs
// (12/20 #616161, 21.3 px buttons, 32 tall).
//
// A scope pill (TASK-0371, Teams 26304 on winpc 2026-11-27) puts
// "is:<Domain>" in the box: the flyout shows the chosen pill (filled, ×),
// that domain's nested filter pills (Files from:, in:, filetype:; Messages
// from:, in:, @Mentions, Has attachments; ECS autosuggest.
// nestedFiltersConfig) and the domain's suggestions ("Suggested files" and
// so on with nothing typed). A from:/in:/filetype: pill opens Teams' picker
// in place of the pills (people; chats, channels, teams and people; "Select
// a file type"), the first row picked; a picked filter becomes a filled
// pill. Typing a person's name offers a from:<person> pill first. Rows
// show Teams' secondary actions on hover or the keyboard's pick (32 px
// buttons 4 apart, 12 from the right): people Open in new window, Show
// Contact Card, All results from; group chats Open in new window; channels
// Copy link, Open in new window; files Copy link; meetings Chat with
// participants, then Join (on now or within 15 minutes) or Meeting Recap
// (over). Go-to mode (Ctrl+G) lists chats, channels and people, no pills
// and no footer.
FluentSurface {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// What's typed (without an "is:" scope or filters; a picker's words).
    property string query: ""
    /// The chosen scope pill's key ("" for none).
    property string scope: ""
    /// "plain" (Teams' powerbar), "scoped" (a scope pill or filter),
    /// "picker" (from:, in:, filetype:) or "goto".
    property string mode: "plain"
    /// What the answer must be for (its `query`).
    property string key: query
    /// The pills to show (TitleBar's: {kind, label, chosen, …}); empty for
    /// the plain mode's own.
    property var pillList: []
    /// Groups worked out here (the file types, go-to's own list), or null.
    property var local: null
    /// Shown until the service answers what's typed (your top people that
    /// match), or null.
    property var interim: null
    /// The service's answer: {query, groups: [{id, title, items}]}.
    property var reply: ({})
    /// The chat list, for chats the service names only by thread.
    property var chats: []
    /// Ask Copilot about the query (a licensed user, two words or more).
    property bool copilot: false
    property real maxHeight: 476
    /// The keyboard's pick (an index into `options`), -1 for none.
    property int current: -1
    signal activate(var item)
    signal pickScope(string key)
    signal pickPill(var pill)
    /// A row's secondary action ("popout", "card", "pcs", "copylink",
    /// "meetingchat", "join", "recap").
    signal action(var item, string act)
    signal feedback(string kind)

    depth: 16; radius: 4; color: root.th.menu
    readonly property bool showPills: mode === "plain" || mode === "scoped"
    readonly property real listTop: showPills ? 51.3 : 4
    height: Math.min(maxHeight, listTop + groupCol.height + 2 + footer.height + 4)

    // Teams' domainPillsOrder (ECS autosuggest), outside an app.
    readonly property var pills: [
        { key: "messages", label: qsTr("Messages") }, { key: "files", label: qsTr("Files") },
        { key: "channels", label: qsTr("Channels") }, { key: "groupchats", label: qsTr("Group chats") },
        { key: "meetings", label: qsTr("Meetings") }, { key: "images", label: qsTr("Images") }
    ]
    readonly property bool typed: query.trim().length > 0
    // The zero-query People row is a row of cells.
    readonly property bool cells: mode === "plain" && !typed
    // The service's groups for what's in the box now (an older answer
    // waits for the new one).
    readonly property var groups: {
        const r = root.reply || {}
        const stale = !root.local && String(r.query || "").trim() !== root.key.trim()
        if (stale && !root.interim) return []
        const gs = (root.local || (stale ? root.interim : r.groups) || []).map(g => ({ id: g.id, title: g.title, items: g.items.slice() }))
        if (root.mode === "plain" && root.copilot && root.typed && root.query.trim().split(/\s+/).length > 1) {
            const ask = { kind: "copilot", title: root.query.trim() }
            const top = gs.find(g => g.id === "TOPHITS")
            if (top) top.items.push(ask); else gs.unshift({ id: "TOPHITS", title: "", items: [ask] })
        }
        // The People row shows as many as fit.
        const row = gs.find(g => g.id === "PEOPLE" && root.cells)
        if (row) row.items = row.items.slice(0, Math.max(1, Math.floor((root.width - 32) / 88)))
        // Each item's place among the options (the arrows' order).
        let i = 0
        for (const g of gs) g.items = g.items.map(it => Object.assign({}, it, { _i: i++ }))
        return gs
    }
    // Everything the arrows move through, in order.
    readonly property var options: {
        const out = []
        for (const g of groups) for (const it of g.items) out.push(it)
        return out
    }
    function picked(item) { return root.current >= 0 && !!item && item._i === root.current }
    function move(step) {
        if (!options.length) return
        current = current < 0 ? (step > 0 ? 0 : options.length - 1) : (current + step + options.length) % options.length
    }
    // Keep the keyboard's pick in view.
    onCurrentChanged: if (current >= 0) Qt.callLater(root.showCurrent)
    function findRow(item) {
        for (const c of item.children) {
            if (c.item && c.item.it && c.item.it._i === root.current) return c
            const f = findRow(c)
            if (f) return f
        }
        return null
    }
    function showCurrent() {
        const row = findRow(groupCol)
        if (!row) return
        const y = row.mapToItem(groupCol, 0, 0).y
        if (y < flick.contentY) flick.contentY = y
        else if (y + row.height > flick.contentY + flick.height) flick.contentY = Math.min(y + row.height - flick.height, Math.max(0, flick.contentHeight - flick.height))
    }
    // A new query drops the pick; the same query's later answer (pictures,
    // communities added) keeps it.
    property string answered: ""
    // (A picker and go-to mode pick their first row, as Teams.)
    readonly property bool pickFirst: mode === "picker" || mode === "goto" || mode === "slash" || mode === "slashperson"
    onKeyChanged: current = pickFirst ? 0 : -1
    onModeChanged: current = pickFirst ? 0 : -1
    onReplyChanged: {
        const q = String((reply || {}).query || "")
        if (q !== answered) current = pickFirst ? 0 : -1
        // (options isn't there yet as the reply is set at creation)
        else if (current >= (options || []).length) current = (options || []).length - 1
        answered = q
    }

    // Bold the typed words where a word starts with them (Teams marks
    // "release" in "Software_release": "_" separates words too).
    function bold(t) {
        const words = root.query.trim().split(/\s+/).filter(w => !!w).map(w => w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"))
        if (!words.length) return root.th.esc(t || "")
        return root.th.escMarked(t || "", new RegExp("(^|[^A-Za-z0-9])(" + words.join("|") + ")", "gi"), "$1<b>$2</b>")
    }
    function chatName(item) {
        if (item.title) return item.title
        const c = root.chats.find(c => c.id === item.thread)
        return c ? c.name : ""
    }
    function fileIcon(ext) {
        const t = String(ext || "").toLowerCase()
        const kind = t === "doc" || t === "docx" ? "docx" : t === "xls" || t === "xlsx" ? "xlsx" : t === "ppt" || t === "pptx" ? "pptx"
                   : t === "pdf" ? "pdf" : t === "one" || t === "onetoc2" ? "one" : t === "loop" || t === "fluid" ? "loop"
                   : t === "txt" ? "txt" : ["png", "jpg", "jpeg", "gif", "bmp", "webp"].indexOf(t) >= 0 ? "photo"
                   : ["mp4", "mov", "wmv", "avi", "mkv", "webm", "m4v"].indexOf(t) >= 0 ? "video" : "genericfile"
        return "ft-" + kind + "-32"
    }
    // A meeting's time line: "Now" or "in N minutes" (brand) for one on or
    // starting within 15 minutes, else "Friday 10:00 AM - 10:30 AM".
    function eventTime(e) {
        const s = new Date(e.start), en = new Date(e.end), now = new Date()
        if (isNaN(s) || isNaN(en)) return ""
        if (s <= now && en >= now) return "<font color=\"" + root.th.brand + "\">" + qsTr("Now") + "</font>"
        const mins = Math.floor((s - now) / 60000)
        if (s > now && mins <= 15)
            return "<font color=\"" + root.th.brand + "\">" + (mins > 1 ? qsTr("in %1 minutes").arg(mins) : qsTr("in %1 minute").arg(mins)) + "</font>"
        return root.th.esc(qsTr("%1 %2 - %3").arg(root.th.fmtDate(s, "dddd")).arg(root.th.time(s)).arg(root.th.time(en)))
    }
    // A message's date: the time today, else the day (and year before this one).
    function messageDate(iso) {
        const d = new Date(iso), now = new Date()
        if (isNaN(d)) return ""
        if (d.toDateString() === now.toDateString()) return root.th.time(d)
        return d.getFullYear() === now.getFullYear() ? root.th.dateNoYear(d) : root.th.date(d)
    }
    readonly property var metaIcons: ({ attach: "attach-20", image: "image-20", link: "link-16", important: "important-20", mention: "mention-16", urgent: "important-20-filled" })

    // Scope pills; with one chosen, it (filled, with ×), its filters and
    // the from:<person> pill (TitleBar's pillList).
    Item {
        id: pillBand
        visible: root.showPills
        x: 1.7; y: 4.7; width: parent.width - 3.4; height: 44
        // Pills that don't fit scroll sideways (wheel, drag or the arrows
        // on the focused pill).
        Flickable {
            id: pillFlick
            anchors.fill: parent
            clip: true
            contentWidth: pillRow.width + 32; contentHeight: height
            flickableDirection: Flickable.HorizontalFlick
            boundsBehavior: Flickable.StopAtBounds
            WheelHandler { onWheel: e => pillFlick.contentX = Math.max(0, Math.min(pillFlick.contentWidth - pillFlick.width, pillFlick.contentX - (e.angleDelta.y || e.angleDelta.x) / 2)) }
        Row {
            id: pillRow
            x: 16; y: 8; spacing: 8
            Repeater {
                model: root.pillList.length ? root.pillList : root.scope ? root.pills.filter(p => p.key === root.scope).map(p => Object.assign({ kind: "scope", chosen: true }, p)) : root.pills.map(p => Object.assign({ kind: "scope" }, p))
                Rectangle {
                    id: pill
                    required property var modelData
                    readonly property bool chosen: !!modelData.chosen
                    readonly property bool pic: !!modelData.photo || !!modelData.icon
                    height: 24; radius: 12
                    width: pillText.implicitWidth + (pic ? 24 : 0) + (chosen ? 38 : 21.3)
                    color: chosen ? root.th.brandFill : pillHover.hovered ? root.th.pick("#DCE0FA", "#3D3E66", "#1AEBFF") : root.th.pick("#E8EBFA", "#2B2B40", "#000000")
                    border.width: root.th.highContrast ? 1 : 0; border.color: root.th.text
                    // A person's picture, a place's or a file type's icon.
                    Avatar {
                        visible: !!pill.modelData.photo
                        x: 2; anchors.verticalCenter: parent.verticalCenter; size: 20
                        name: pill.modelData.name || ""; photoId: pill.modelData.photo || ""
                        square: !!pill.modelData.square; squareRadius: 2
                    }
                    FluentIcon { visible: !pill.modelData.photo && !!pill.modelData.icon; x: 4; anchors.verticalCenter: parent.verticalCenter; name: pill.modelData.icon || ""; size: 16 }
                    Text {
                        id: pillText
                        x: pill.pic ? 26 : 10.7; anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.PlainText
                        text: pill.modelData.label
                        font.family: root.th.font; font.pixelSize: 12; font.weight: pill.chosen ? Font.DemiBold : Font.Normal
                        color: pill.chosen ? root.th.textOnBrand : root.th.onFill(pill, root.th.text)
                    }
                    FluentIcon { visible: pill.chosen; x: parent.width - 24; anchors.verticalCenter: parent.verticalCenter; name: "dismiss-12"; size: 12; color: root.th.textOnBrand }
                    HoverHandler { id: pillHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler {
                        onTapped: {
                            if (root.pillList.length) root.pickPill(pill.modelData)
                            else root.pickScope(pill.chosen ? "" : pill.modelData.key)
                        }
                    }
                    Accessible.role: Accessible.Button
                    Accessible.name: modelData.label
                }
            }
        }
        }
    }
    // The pills' labels and where each sits in the popup, and whether it
    // shows whole (TASK-0687).
    function pillsForTest() {
        const out = []
        for (let i = 0; i < pillRow.children.length; i++) {
            const c = pillRow.children[i]
            if (!c.visible || c.width <= 0 || !c.modelData) continue
            const x = pillRow.x + c.x - pillFlick.contentX
            out.push({ t: String(c.modelData.label || ""), x: x, w: c.width, whole: x >= 0 && x + c.width <= pillFlick.width })
        }
        return out
    }
    function scrollPills(step) { pillFlick.contentX = Math.max(0, Math.min(pillFlick.contentWidth - pillFlick.width, pillFlick.contentX + step * 88)) }
    Rectangle { visible: root.showPills; x: 1.7; y: 50.6; width: parent.width - 3.4; height: root.th.tableBorder; color: root.th.pick("#F0F0F0", "#3D3D3D", "#FFFFFF") }

    Flickable {
        id: flick
        x: 1.7; y: root.listTop; width: parent.width - 3.4
        height: root.height - y - footer.height - 4
        contentHeight: groupCol.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: flick.contentHeight > flick.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff }
        Column {
            id: groupCol
            width: flick.width
            Repeater {
                model: root.groups
                Column {
                    id: grp
                    required property var modelData
                    width: groupCol.width
                    Item {
                        visible: !!grp.modelData.title
                        width: parent.width; height: visible ? 37.1 : 0
                        Text { x: 16; y: 12; textFormat: Text.PlainText; text: grp.modelData.title || ""; font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
                    }
                    // The People row (nothing typed) and Recent images are rows
                    // of cells; images that don't fit wrap to the next line.
                    Flow {
                        readonly property bool images: grp.modelData.id === "IMAGES"
                        visible: (grp.modelData.id === "PEOPLE" && root.cells) || images
                        x: 16; width: groupCol.width - 32
                        spacing: images ? 11.3 : 8
                        topPadding: images ? 8 : 0; bottomPadding: images ? 8 : 0
                        height: visible ? implicitHeight : 0
                        Repeater {
                            model: parent.visible ? grp.modelData.items : []
                            Loader {
                                required property var modelData
                                sourceComponent: modelData.kind === "image" ? imageCell : personCell
                                onLoaded: item.it = modelData
                            }
                        }
                    }
                    Repeater {
                        model: (grp.modelData.id === "PEOPLE" && root.cells) || grp.modelData.id === "IMAGES" ? [] : grp.modelData.items
                        Loader {
                            required property var modelData
                            width: groupCol.width
                            sourceComponent: ({ message: messageRow, event: eventRow, copilot: copilotRow, slash: slashRow })[modelData.kind === "moreapps" ? "slash" : modelData.kind] || plainRow
                            onLoaded: item.it = modelData
                        }
                    }
                }
            }
        }
    }

    // A row's hover and keyboard fill (go-to mode's pick has Teams' focus
    // ring).
    component RowFill: Rectangle {
        id: rf
        property var it
        anchors.fill: parent
        readonly property bool on: rowHover.hovered || root.picked(rf.it)
        readonly property bool ringed: ["goto", "slash", "slashperson"].indexOf(root.mode) >= 0 && root.picked(rf.it)
        radius: ringed ? 4 : 0
        color: on ? root.th.menuHover : "transparent"
        border.width: ringed ? 2 : 0; border.color: root.th.text
        HoverHandler { id: rowHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.activate(rf.it) }
    }
    // Teams' secondary actions for a row (see the top).
    function eventState(e) {
        const s = new Date(e.start), en = new Date(e.end), now = new Date()
        if (isNaN(s) || isNaN(en)) return ""
        if (en < now) return "past"
        if (s <= now) return "now"
        return s - now <= 15 * 60000 ? "soon" : "future"
    }
    function actionsFor(it) {
        if (!it || root.mode === "picker" || root.mode === "goto" || root.mode === "slash" || root.mode === "slashperson" || it.kql) return []
        const pop = { act: "popout", icon: "open-window-20", label: qsTr("Open in new window") }
        const link = { act: "copylink", icon: "link-20", label: qsTr("Copy link") }
        switch (it.kind) {
        case "person":
            return [pop, { act: "card", icon: "contact-card-20", label: qsTr("Show Contact Card") },
                    { act: "pcs", icon: "search-20", label: qsTr("All results from %1").arg(it.plain_name || it.name || "") }]
        case "chat": return [pop]
        case "channel": return [link, pop]
        case "file": return it.url ? [link] : []
        case "event": {
            if (!it.thread) return []
            const out = [{ act: "meetingchat", icon: "chat-20", label: qsTr("Chat with participants") }]
            const st = root.eventState(it)
            if (it.join && (st === "now" || st === "soon")) out.push({ act: "join", icon: "video-20", label: qsTr("Join Meeting") })
            else if (st === "past") out.push({ act: "recap", icon: "sparkle-20", label: qsTr("Meeting Recap") })
            return out
        }
        }
        return []
    }
    component RowActions: Row {
        id: ra
        property var it
        property bool on
        readonly property var acts: root.actionsFor(it)
        anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
        spacing: 4
        visible: on && acts.length > 0
        Repeater {
            model: ra.acts
            Rectangle {
                id: ab
                required property var modelData
                width: 32; height: 32; radius: 4
                color: abh.hovered ? root.th.pick("#E0E0E0", "#3D3D3D", "#1AEBFF") : "transparent"
                FluentIcon { anchors.centerIn: parent; name: ab.modelData.icon; size: 20; color: abh.hovered ? root.th.brand : root.th.onFill(ab, root.th.textStrong) }
                HoverHandler { id: abh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.action(ra.it, ab.modelData.act) }
                ToolTip.visible: abh.hovered; ToolTip.delay: 500; ToolTip.text: ab.modelData.label
                Accessible.role: Accessible.Button
                Accessible.name: ab.modelData.label
            }
        }
    }
    // A 32 px #F0F0F0 circle with a 16 px glyph.
    component GlyphCircle: Rectangle {
        property string icon
        width: 32; height: 32; radius: 16
        color: root.th.pick("#F0F0F0", "#333333", "#000000")
        border.width: root.th.highContrast ? 0.67 : 0; border.color: "#FFFFFF"
        FluentIcon { anchors.centerIn: parent; name: parent.icon; size: 16; color: root.th.onFill(parent, root.th.textStrong) }
    }

    // Chats, teams, channels, people, files, texts, "See more messages".
    Component {
        id: plainRow
        Item {
            id: pr
            property var it: ({})
            readonly property string kind: it.kind || ""
            readonly property bool glyph: kind === "text" || kind === "pcs" || kind === "seemore"
            // A picker's row: one line, "from:"/"in:" before the name.
            readonly property string kql: it.kql ? it.kql + ":" : ""
            readonly property string sub: kql || kind === "filetype" ? "" : (it.sub || "")
            width: parent ? parent.width : 0
            height: glyph ? 44 : kind === "person" || kind === "channel" || kind === "team" ? 48 : 50
            RowFill { id: prf; it: pr.it }
            RowActions { id: pra; it: pr.it; on: prf.on }
            Avatar {
                visible: !pr.glyph && pr.kind !== "file" && pr.kind !== "filetype" && !(pr.kind === "community" && !!pr.it.avatar)
                x: 16; anchors.verticalCenter: parent.verticalCenter; size: 32
                colorful: pr.kind === "community"; squareRadius: 4
                name: pr.kind === "chat" ? root.chatName(pr.it) : pr.kind === "channel" ? (pr.it.sub || pr.it.title || "") : (pr.it.plain_name || pr.it.title || pr.it.name || "")
                photoId: pr.kind === "person" ? (pr.it.mri || "") : pr.kind === "chat" && !pr.it.meeting ? "chat:" + pr.it.thread : (pr.kind === "team" || pr.kind === "channel") && pr.it.group ? "team:" + pr.it.group : ""
                square: pr.kind === "team" || pr.kind === "channel" || pr.kind === "community"
                group: pr.kind === "chat" && !pr.it.meeting
                meeting: pr.kind === "chat" && !!pr.it.meeting
            }
            FluentIcon { visible: pr.kind === "file" || pr.kind === "filetype"; x: 16; anchors.verticalCenter: parent.verticalCenter; size: 32; name: root.fileIcon(pr.it.ext) }
            Image {
                visible: pr.kind === "community" && !!pr.it.avatar
                x: 16; anchors.verticalCenter: parent.verticalCenter; width: 32; height: 32
                source: { Backends.core.emoticonsVersion; const a = pr.it.avatar; return pr.kind === "community" && a ? Backends.core.cardImage(a.replace("{width}", "64").replace("{height}", "64")) : "" }
                fillMode: Image.PreserveAspectCrop
                RoundedCorners { anchors.fill: parent; radius: 4; background: root.th.menu }
            }
            GlyphCircle {
                visible: pr.glyph
                x: 16; anchors.verticalCenter: parent.verticalCenter
                icon: pr.kind === "text" && pr.it.history ? "history-16" : "search-16"
            }
            Column {
                x: 58; width: parent.width - 74 - (pra.visible ? pra.width + 8 : 0); anchors.verticalCenter: parent.verticalCenter
                Text {
                    width: parent.width; elide: Text.ElideRight; textFormat: Text.StyledText
                    lineHeight: 20; lineHeightMode: Text.FixedHeight
                    text: pr.kind === "pcs" ? qsTr("%1 in all results").arg("<b>" + root.th.esc(pr.it.title) + "</b>")
                        : pr.kind === "seemore" && pr.it.from ? (pr.it.query ? qsTr("See more messages for %1 from %2").arg("<b>" + root.th.esc(pr.it.query) + "</b>").arg("<b>" + root.th.esc(pr.it.from) + "</b>")
                                                                          : qsTr("See more messages from %1").arg("<b>" + root.th.esc(pr.it.from) + "</b>"))
                        : pr.kind === "seemore" ? root.th.esc(qsTr("See more messages for")) + " <b>" + root.th.esc(pr.it.query) + "</b>"
                        : pr.kind === "chat" ? root.th.esc(pr.kql) + root.bold(root.chatName(pr.it))
                        : root.th.esc(pr.kql) + root.bold(pr.it.plain_name && pr.kql ? pr.it.plain_name : (pr.it.name || pr.it.title || ""))
                    font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(prf, root.th.text)
                }
                Text {
                    visible: !pr.glyph && pr.sub.length > 0
                    width: parent.width; elide: Text.ElideRight; textFormat: Text.StyledText
                    lineHeight: 16; lineHeightMode: Text.FixedHeight
                    text: pr.kind === "person" || (pr.kind === "chat" && root.mode === "goto") ? root.bold(pr.sub) : root.th.esc(pr.sub)
                    font.family: root.th.font; font.pixelSize: pr.kind === "person" ? 12 : 11
                    color: root.th.onFill(prf, pr.kind === "person" ? root.th.text : root.th.textStrong)
                }
            }
            Accessible.role: Accessible.ListItem
            Accessible.name: pr.kind === "pcs" ? qsTr("%1 in all results").arg(pr.it.title) : pr.kind === "seemore" ? qsTr("See more messages for") + " " + pr.it.query : (pr.kind === "chat" ? root.chatName(pr.it) : (pr.it.name || pr.it.title || "")) + (pr.sub ? ", " + pr.sub : "")
        }
    }
    // A slash command (Teams' powerbar, measured on testpc2 2026-12-09):
    // 32 tall, "/goto" at 16 (14 px), its description at the row's end 16
    // in (12 px, an app suggestion's in italics); More apps with the apps
    // glyph.
    Component {
        id: slashRow
        Item {
            id: sr
            property var it: ({})
            readonly property Theme th: root.th
            width: parent ? parent.width : 0; height: 32
            RowFill { id: srf; it: sr.it }
            FluentIcon { visible: sr.it.kind === "moreapps"; x: 16; anchors.verticalCenter: parent.verticalCenter; name: "apps-20"; size: 16; color: sr.th.onFill(srf, sr.th.textStrong) }
            Text {
                id: srName
                x: sr.it.kind === "moreapps" ? 40 : 16; anchors.verticalCenter: parent.verticalCenter
                width: Math.min(implicitWidth, parent.width / 2 - 16); elide: Text.ElideRight
                textFormat: Text.PlainText
                text: sr.it.kind === "moreapps" ? sr.it.title : "/" + sr.it.name
                font.family: sr.th.font; font.pixelSize: 14; font.italic: !!sr.it.suggested
                color: sr.th.onFill(srf, sr.th.text)
            }
            Text {
                visible: sr.it.kind !== "moreapps"
                anchors.right: parent.right; anchors.rightMargin: 16; anchors.verticalCenter: parent.verticalCenter
                width: Math.min(implicitWidth, parent.width - srName.width - 48); elide: Text.ElideRight
                horizontalAlignment: Text.AlignRight
                textFormat: Text.PlainText
                text: String(sr.it.desc || "").replace(/<[^>]*>/g, "")
                font.family: sr.th.font; font.pixelSize: 12; font.italic: !!sr.it.suggested || /<i>/.test(String(sr.it.desc || ""))
                color: sr.th.onFill(srf, sr.th.textStrong)
            }
            Accessible.role: Accessible.ListItem
            Accessible.name: sr.it.kind === "moreapps" ? sr.it.title : "/" + sr.it.name + ", " + root.th.plain(sr.it.desc)
        }
    }
    // A meeting: its date box, subject, time line | who invited whom.
    Component {
        id: eventRow
        Item {
            id: er
            property var it: ({})
            width: parent ? parent.width : 0; height: 50
            RowFill { id: erf; it: er.it }
            RowActions { id: era; it: er.it; on: erf.on }
            Rectangle {
                x: 16; anchors.verticalCenter: parent.verticalCenter
                width: 32; height: 32; radius: 4; color: "transparent"
                border.width: 0.67; border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF")
                Column {
                    anchors.centerIn: parent
                    Text { anchors.horizontalCenter: parent.horizontalCenter; height: 14; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: new Date(er.it.start).getDate(); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text }
                    Text { anchors.horizontalCenter: parent.horizontalCenter; height: 14; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: root.th.fmtDate(new Date(er.it.start), "MMM"); font.family: root.th.font; font.pixelSize: 10; color: root.th.text }
                }
            }
            Column {
                x: 58; width: parent.width - 74 - (era.visible ? era.width + 8 : 0); anchors.verticalCenter: parent.verticalCenter
                clip: true
                Row {
                    spacing: 4
                    Text { textFormat: Text.StyledText; text: root.bold(er.it.title); lineHeight: 20; lineHeightMode: Text.FixedHeight; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(erf, root.th.text) }
                    FluentIcon { visible: !!er.it.recurring; anchors.verticalCenter: parent.verticalCenter; name: "arrow-repeat-all-16"; size: 16; color: root.th.textStrong }
                }
                Row {
                    spacing: 6
                    Text { textFormat: Text.StyledText; text: root.eventTime(er.it); lineHeight: 17; lineHeightMode: Text.FixedHeight; font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(erf, root.th.text) }
                    Rectangle { visible: !!er.it.who; anchors.verticalCenter: parent.verticalCenter; width: root.th.tableBorder; height: 14; color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF") }
                    Text { textFormat: Text.PlainText; text: er.it.who || ""; lineHeight: 17; lineHeightMode: Text.FixedHeight; font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(erf, root.th.text) }
                }
            }
            Accessible.role: Accessible.ListItem
            Accessible.name: er.it.title + " " + er.it.who
        }
    }
    // A message: the sender's picture; "Name: text" (two lines at most);
    // where (a chat's picture, topic and members; a channel's team
    // picture and "Team > Channel"); the date and its icons on the right.
    Component {
        id: messageRow
        Item {
            id: mr
            property var it: ({})
            width: parent ? parent.width : 0
            height: Math.max(56, mtext.height + 5 + 15.7 + 14)
            RowFill { id: mrf; it: mr.it }
            Avatar { x: 16; y: 7; size: 32; name: mr.it.sender || ""; photoId: mr.it.sender_mri || "" }
            Text {
                id: mtext
                x: 58; y: 7; width: parent.width - 58 - 60
                wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
                textFormat: Text.StyledText; lineHeight: 20; lineHeightMode: Text.FixedHeight
                text: root.th.esc(mr.it.prefix) + root.bold(String(mr.it.title || "").replace(/\s+/g, " ").trim())
                font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(mrf, root.th.text)
            }
            Row {
                x: 58; y: mtext.y + mtext.height + 5; spacing: 4
                readonly property var chat: root.chats.find(c => c.id === mr.it.thread)
                // A named group chat's people as Teams names the chat after
                // them (its member line: "Release planning | OST and OST
                // Test 3"); a one-on-one's other person; else the message's.
                readonly property string place: !mr.it.channel && !mr.it.one_on_one && mr.it.topic && chat && chat.memberTitle ? chat.memberTitle : (mr.it.place || "")
                Avatar {
                    visible: !mr.it.one_on_one && (!!mr.it.topic || !!mr.it.channel)
                    anchors.verticalCenter: parent.verticalCenter; size: 18
                    name: mr.it.channel ? String(mr.it.place || "").split(" > ")[0] : (mr.it.topic || "")
                    photoId: mr.it.channel ? (mr.it.group ? "team:" + mr.it.group : "") : "chat:" + mr.it.thread
                    square: !!mr.it.channel; squareRadius: 2
                    group: !mr.it.channel
                }
                Text { visible: !!mr.it.topic; textFormat: Text.StyledText; text: root.bold(mr.it.topic || ""); font.family: root.th.font; font.pixelSize: 11; color: root.th.textSecondary }
                Rectangle { visible: !!mr.it.topic && !!parent.place; anchors.verticalCenter: parent.verticalCenter; width: root.th.tableBorder; height: 12; color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF") }
                Text { textFormat: Text.StyledText; text: root.bold(parent.place); font.family: root.th.font; font.pixelSize: 11; color: root.th.textSecondary }
            }
            Column {
                anchors.right: parent.right; anchors.rightMargin: 12; y: 7
                spacing: 6
                Text { anchors.right: parent.right; height: 20; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: root.messageDate(mr.it.time); font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
                Row {
                    anchors.right: parent.right; spacing: 8
                    Repeater {
                        model: mr.it.icons || []
                        FluentIcon { required property string modelData; name: root.metaIcons[modelData] || ""; size: 16; color: root.th.textSecondary }
                    }
                }
            }
            Accessible.role: Accessible.ListItem
            Accessible.name: qsTr("Message") + " " + mr.it.prefix + mr.it.title
        }
    }
    // Teams' "Ask Copilot about <query>" (measured on winpc 2026-11-20).
    Component {
        id: copilotRow
        Item {
            id: cr
            property var it: ({})
            width: parent ? parent.width : 0; height: 50
            RowFill { id: crf; it: cr.it }
            Rectangle {
                x: 16; anchors.verticalCenter: parent.verticalCenter
                width: 32; height: 32; radius: 16
                color: root.th.pick("#F0F0F0", "#333333", "#000000")
                border.color: root.th.hc("transparent", "#FFFFFF"); border.width: root.th.highContrast ? 0.67 : 0
                FluentIcon { anchors.centerIn: parent; name: "mo-copilot"; size: 16; color: root.th.onFill(parent, root.th.textStrong) }
            }
            Text {
                x: 58; width: parent.width - 74; anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.StyledText; elide: Text.ElideRight
                text: qsTr("Ask Copilot about") + " <b>" + root.th.esc(cr.it.title) + "</b>"
                font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(crf, root.th.text)
            }
            Accessible.role: Accessible.ListItem
            Accessible.name: qsTr("Ask Copilot about") + " " + cr.it.title
        }
    }
    // A person in the People row: picture over the name in two lines.
    Component {
        id: personCell
        Item {
            id: pc
            property var it: ({})
            readonly property string nm: it.plain_name || it.name || ""
            readonly property string first: nm.split(" ")[0]
            readonly property string rest: (nm.indexOf(" ") > 0 ? nm.slice(nm.indexOf(" ") + 1) : "") + (it.you ? (nm.indexOf(" ") > 0 ? " " : "") + qsTr("(You)", "autosuggest:k9m83y7y2") : "")
            width: 80; height: 84
            Rectangle {
                anchors.fill: parent; radius: 4
                color: pch.hovered || root.picked(pc.it) ? root.th.menuHover : "transparent"
            }
            Avatar { x: 24; y: 4; size: 32; name: pc.nm; photoId: pc.it.mri || "" }
            Text { x: 0; y: 41; width: 80; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; textFormat: Text.PlainText; text: pc.first; font.family: root.th.font; font.pixelSize: 12; color: root.th.text }
            Text { x: 0; y: 58; width: 80; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; textFormat: Text.PlainText; text: pc.rest; font.family: root.th.font; font.pixelSize: 12; color: root.th.text }
            HoverHandler { id: pch; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.activate(pc.it) }
            Accessible.role: Accessible.ListItem
            Accessible.name: qsTr("Person") + " " + nm
        }
    }
    // A recent image: a 101.3 px tile (radius 8, 0.67 #E0E0E0).
    Component {
        id: imageCell
        Rectangle {
            id: ic
            property var it: ({})
            width: 101.3; height: 101.3; radius: 8
            color: root.th.pick("#FAFAFA", "#1F1F1F", "#000000")
            border.width: 0.67; border.color: ich.hovered ? root.th.brand : root.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF")
            Image {
                anchors.fill: parent; anchors.margins: 0.67
                fillMode: Image.PreserveAspectCrop
                source: ic.it.src || ""
                asynchronous: true
                RoundedCorners { anchors.fill: parent; radius: 8; background: root.th.menu }
            }
            HoverHandler { id: ich; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.activate(ic.it) }
            Accessible.role: Accessible.ListItem
            Accessible.name: qsTr("Image")
        }
    }

    /// Scoped: "Press Enter to view all …" shows (words, or a person,
    /// place or type picked).
    property bool enterShown: false
    readonly property bool showEnter: mode === "plain" ? typed : mode === "scoped" ? enterShown : mode === "goto" ? typed && !options.length : false
    readonly property string enterLabel: mode !== "scoped" || !scope ? qsTr("Press %1 to view all results")
        : ({ files: qsTr("Press %1 to view all files"), messages: qsTr("Press %1 to view all messages"), channels: qsTr("Press %1 to view all channels"),
             groupchats: qsTr("Press %1 to view all group chats"), meetings: qsTr("Press %1 to view all meetings"), images: qsTr("Press %1 to view all images") })[scope] || qsTr("Press %1 to view all results")
    // The bottom: the tip or "Press Enter", then Send feedback (neither in
    // a picker or go-to mode).
    Column {
        id: footer
        x: 1.7; y: root.height - height - 4; width: parent.width - 3.4
        Rectangle { visible: root.showPills || root.showEnter; width: parent.width; height: root.th.tableBorder; color: root.th.pick("#F0F0F0", "#3D3D3D", "#FFFFFF") }
        Item {
            id: tip
            visible: root.mode === "plain" && !root.typed
            width: parent.width; height: visible ? 44 : 0
            RowFill { it: ({ kind: "tip" }) }
            GlyphCircle { x: 16; anchors.verticalCenter: parent.verticalCenter; icon: "lightbulb-20" }
            Text {
                x: 58; anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.PlainText
                text: qsTr("Tip: Go right to a chat or channel (%1)").arg("Ctrl+G")
                font.family: root.th.font; font.pixelSize: 14; color: root.th.text
            }
            Accessible.role: Accessible.ListItem
            Accessible.name: qsTr("Tip: Go right to a chat or channel (%1)").arg("Ctrl+G")
        }
        Item {
            visible: root.showEnter
            width: parent.width; height: visible ? 32 : 0
            Rectangle { anchors.fill: parent; color: enterHover.hovered ? root.th.menuHover : "transparent" }
            Row {
                anchors.centerIn: parent; spacing: 4
                readonly property var parts: root.enterLabel.split("%1")
                Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: parent.parts[0].trim(); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.brand }
                Rectangle {
                    anchors.verticalCenter: parent.verticalCenter
                    width: keyText.implicitWidth + 17.3; height: 20; radius: 2; color: "transparent"
                    border.width: 0.67; border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF")
                    Text { id: keyText; anchors.centerIn: parent; text: qsTr("Enter"); font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.th.textSecondary }
                }
                Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: (parent.parts[1] || "").trim(); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.brand }
            }
            HoverHandler { id: enterHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.activate({ kind: "enter" }) }
            Accessible.role: Accessible.Button
            Accessible.name: root.enterLabel.arg(qsTr("Enter"))
        }
        Item {
            visible: root.showPills
            width: parent.width; height: visible ? 32 : 0
            Row {
                anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
                spacing: 2
                Text { height: 21.3; verticalAlignment: Text.AlignVCenter; rightPadding: 6; text: qsTr("Send feedback"); font.family: root.th.font; font.pixelSize: 12; color: root.th.textSecondary }
                Repeater {
                    model: [{ icon: "thumb-like-16", name: qsTr("This was helpful"), kind: "compliment" }, { icon: "thumb-dislike-16", name: qsTr("Didn't help"), kind: "problem" }]
                    Rectangle {
                        required property var modelData
                        width: 21.3; height: 21.3; radius: 4
                        color: thh.hovered ? root.th.menuHover : "transparent"
                        FluentIcon { anchors.centerIn: parent; size: 16; name: parent.modelData.icon; color: thh.hovered ? root.th.brand : root.th.textStrong }
                        HoverHandler { id: thh; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.feedback(parent.modelData.kind) }
                        Accessible.role: Accessible.Button
                        Accessible.name: modelData.name
                    }
                }
            }
        }
    }
}
