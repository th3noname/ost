// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic
import QtCore
import "calendar_layout.js" as Layout

// A channel's Channel calendar tab (Microsoft's calendar-tab app,
// 44263ed4-f1ac-4e96-93aa-d24dd50459ea, which Teams draws itself: its tab
// has no content address). Measured in Teams on the web as OST Test 2,
// OST Test Team ▸ OST test channel 2, 2026-12-09:
// - the bar (40): the calendar-today icon and "Today" (14 #616161), ‹ ›,
//   the month "December 2026" (14/700 #242424) with a chevron; at the
//   right "+ Add new event" and the view ("Work week ▾", 14 #616161);
// - the day headers (60, a #D1D1D1 line on their left): the date "08"
//   (24, 600 #616161; today 700 in brand) and the day "Tuesday" (12,
//   today 600 in brand), 10 in;
// - the hours: 81 a row, the half hour dashed (#E5E5E5) and the hour solid
//   (#E0E0E0), "4 PM" (12 #616161) in a 51 gutter; off hours #F5F5F5,
//   working hours #FAFAFA (today's white); a red now line;
// - the days follow the mailbox's work week (Outlook's options).
// The events are the team's group calendar narrowed to the channel
// (api::channel_meetings, as the channel's Meetings pane).
Rectangle {
    id: tab
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    property string teamId: ""
    property string channelId: ""
    signal openMeeting(var meeting)
    signal joinMeeting(var meeting)
    signal addEvent()
    color: tab.th.pick("#F5F5F5", "#1F1F1F", "#000000")

    readonly property int hourHeight: 81
    readonly property int gutter: 51
    readonly property int headerHeight: 60
    readonly property string instanceKey: Math.random().toString(36).slice(2)
    // The week as Calendar last read it from Outlook's options.
    Settings { id: weekCache; location: StandardPaths.writableLocation(StandardPaths.AppConfigLocation) + "/calendar.ini"; category: "calendar"; property string weekPrefs: "" }
    readonly property var week: { try { return JSON.parse(weekCache.weekPrefs || "{}") } catch (e) { return {} } }
    readonly property int weekStart: week.weekStart >= 0 ? week.weekStart : 0
    readonly property var workDays: (week.workDays || []).length ? week.workDays : [1, 2, 3, 4, 5]
    readonly property int workStartMin: week.workStart >= 0 ? week.workStart : 480
    readonly property int workEndMin: week.workEnd > workStartMin ? week.workEnd : 1020

    property string view: "workweek"      // day | workweek | week
    property date anchor: new Date()
    property date now: new Date()
    Timer { interval: 30000; running: tab.visible; repeat: true; onTriggered: tab.now = new Date() }

    function dayStart(d) { return new Date(d.getFullYear(), d.getMonth(), d.getDate()) }
    function addDays(d, n) { return new Date(d.getFullYear(), d.getMonth(), d.getDate() + n) }
    function sameDay(a, b) { return a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate() }
    readonly property var days: {
        if (view === "day") return [dayStart(anchor)]
        if (view === "week") return Array.from({ length: 7 }, (_, i) => addDays(Layout.weekStartOf(anchor, weekStart), i))
        return Layout.workWeekDays(anchor, weekStart, workDays)
    }
    function shift(dir) { anchor = addDays(anchor, dir * (view === "day" ? 1 : 7)) }

    property var meetings: []
    property int generation: 0
    property bool failed: false
    property bool loading: false
    function load() {
        if (!teamId || !channelId || !days.length) return
        generation++; loading = true
        const from = days[0], to = addDays(days[days.length - 1], 1)
        Backends.chat.channelAction("channel-meetings", teamId, channelId, JSON.stringify({ organizer: "", gen: generation, pane: instanceKey, from: from.getTime(), to: to.getTime() }))
    }
    onDaysChanged: if (visible) load()
    onVisibleChanged: if (visible) { load(); scrollToWork() }
    onChannelIdChanged: { meetings = []; if (visible) load() }
    Connections {
        target: Backends.chat
        function onChannelActionResultChanged() {
            let r = {}
            try { r = JSON.parse(Backends.chat.channelActionResult || "{}") } catch (e) { return }
            if (r.op !== "channel-meetings" || r.channel !== tab.channelId) return
            if (r.ok && r.data && (r.data.gen !== tab.generation || r.data.pane !== tab.instanceKey)) return
            if (!r.ok && !tab.loading) return
            tab.loading = false
            tab.failed = !r.ok
            tab.meetings = r.ok && r.data ? (r.data.meetings || []) : []
        }
    }
    // Each day's meetings, laid out side by side where they overlap.
    function dayEvents(d) {
        const s = d.getTime(), e = addDays(d, 1).getTime()
        const evs = meetings.filter(m => !m.cancelled && new Date(m.end).getTime() > s && new Date(m.start).getTime() < e)
            .map(m => ({ m: m, start: Math.max(0, (new Date(m.start).getTime() - s) / 60000), end: Math.min(1440, (new Date(m.end).getTime() - s) / 60000) }))
            .sort((a, b) => a.start - b.start || b.end - a.end)
        // Columns: each event takes the first free one of its cluster.
        const out = []; let cluster = [], clusterEnd = -1
        const flush = () => { var n = cluster.reduce((a, c) => Math.max(a, c.col + 1), 1); for (var c of cluster) { c.cols = n; out.push(c) } cluster = [] }
        for (const ev of evs) {
            if (ev.start >= clusterEnd) { flush(); clusterEnd = -1 }
            const used = cluster.filter(c => c.end > ev.start).map(c => c.col)
            let col = 0; while (used.indexOf(col) >= 0) col++
            ev.col = col; cluster.push(ev); clusterEnd = Math.max(clusterEnd, ev.end)
        }
        flush()
        return out
    }
    // Teams scrolls to an hour before now when today is shown (as far as
    // the hours go), else to the working day's start.
    function scrollToWork() {
        const today = days.some(d => sameDay(d, now))
        const min = today ? (now.getHours() * 60 + now.getMinutes()) - 60 : workStartMin
        grid.contentY = Math.max(0, Math.min(grid.contentHeight - grid.height, min / 60 * hourHeight))
    }
    Component.onCompleted: Qt.callLater(scrollToWork)

    readonly property color secondary: tab.th.pick("#616161", "#ADADAD", "#FFFFFF")
    readonly property color lineSolid: tab.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF")
    readonly property color lineDash: tab.th.pick("#E5E5E5", "#383838", "#FFFFFF")

    // The bar.
    component BarItem: Rectangle {
        id: bi
        property string icon: ""
        property string label: ""
        property bool strong: false
        property bool chevron: false
        property string tip: ""
        signal clicked()
        height: 32; radius: 4
        width: biRow.implicitWidth + 16
        color: biH.hovered ? tab.th.rowHover : "transparent"
        Row {
            id: biRow
            anchors.centerIn: parent; spacing: 6
            FluentIcon { visible: bi.icon !== ""; anchors.verticalCenter: parent.verticalCenter; name: bi.icon; size: 20; color: bi.strong ? tab.th.text : tab.secondary }
            Text { visible: bi.label !== ""; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: bi.label; font.family: tab.th.font; font.pixelSize: 14; font.weight: bi.strong ? Font.Bold : Font.Normal; color: bi.strong ? tab.th.text : tab.secondary }
            FluentIcon { visible: bi.chevron; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-20"; size: 16; color: bi.strong ? tab.th.text : tab.secondary }
        }
        HoverHandler { id: biH; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: bi.clicked() }
        ToolTip.visible: bi.tip !== "" && biH.hovered; ToolTip.delay: 500; ToolTip.text: bi.tip
        Accessible.role: Accessible.Button; Accessible.name: bi.tip || bi.label
        activeFocusOnTab: true
        Keys.onReturnPressed: clicked(); Keys.onSpacePressed: clicked()
    }
    Rectangle {
        id: bar
        width: parent.width; height: 40
        color: tab.th.pick("#FFFFFF", "#292929", "#000000")
        Row {
            x: 20; anchors.verticalCenter: parent.verticalCenter; spacing: 4
            BarItem { icon: "calendar-today-20"; label: qsTr("Today"); onClicked: tab.anchor = new Date() }
            BarItem { icon: "chevron-left-20"; tip: tab.view === "day" ? qsTr("Previous day") : qsTr("Previous week"); onClicked: tab.shift(-1) }
            BarItem { icon: "chevron-right-20"; tip: tab.view === "day" ? qsTr("Next day") : qsTr("Next week"); onClicked: tab.shift(1) }
            BarItem {
                id: monthBtn
                label: tab.th.fmtDate(tab.days.length ? tab.days[0] : tab.anchor, "MMMM yyyy"); strong: true; chevron: true
                onClicked: monthMenu.openFor(monthBtn)
            }
        }
        Row {
            anchors { right: parent.right; rightMargin: 20; verticalCenter: parent.verticalCenter }
            spacing: 8
            BarItem { icon: "add-20"; label: qsTr("Add new event"); onClicked: tab.addEvent() }
            BarItem {
                id: viewBtn
                icon: "calendar-work-week-20"; chevron: true
                label: tab.view === "day" ? qsTr("Day") : tab.view === "week" ? qsTr("Week") : qsTr("Work week")
                onClicked: viewMenu.openFor(viewBtn)
            }
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: tab.lineSolid }
    }
    MenuPopup {
        id: viewMenu
        function openFor(item) { parent = item; x = item.width - width; y = item.height + 2; open() }
        items: [{ label: qsTr("Day") }, { label: qsTr("Work week") }, { label: qsTr("Week") }]
        onPicked: i => tab.view = ["day", "workweek", "week"][i]
    }
    // The month ▾: the months around this one.
    MenuPopup {
        id: monthMenu
        function openFor(item) { parent = item; x = 0; y = item.height + 2; open() }
        readonly property var months: Array.from({ length: 7 }, (_, i) => new Date(tab.anchor.getFullYear(), tab.anchor.getMonth() + i - 3, 1))
        items: months.map(m => ({ label: tab.th.fmtDate(m, "MMMM yyyy") }))
        onPicked: i => tab.anchor = months[i]
    }

    readonly property real colWidth: (width - gutter) / Math.max(1, days.length)
    // The day headers.
    Row {
        id: heads
        x: tab.gutter; y: bar.height
        Repeater {
            model: tab.days
            Rectangle {
                id: dayCell
                required property var modelData
                readonly property bool today: tab.sameDay(modelData, tab.now)
                width: tab.colWidth; height: tab.headerHeight
                color: today ? tab.th.pick("#FFFFFF", "#292929", "#000000") : "transparent"
                Rectangle { width: 1; height: parent.height; color: tab.th.pick("#D1D1D1", "#525252", "#FFFFFF") }
                Text {
                    x: 10; y: 4
                    textFormat: Text.PlainText; text: tab.th.fmtDate(dayCell.modelData, "dd")
                    font.family: tab.th.font; font.pixelSize: 24; font.weight: parent.today ? Font.Bold : Font.DemiBold
                    color: parent.today ? tab.th.brand : tab.secondary
                }
                Text {
                    x: 10; y: 38
                    textFormat: Text.PlainText; text: tab.th.fmtDate(dayCell.modelData, "dddd")
                    font.family: tab.th.font; font.pixelSize: 12; font.weight: parent.today ? Font.DemiBold : Font.Normal
                    color: parent.today ? tab.th.brand : tab.secondary
                }
                Accessible.role: Accessible.ColumnHeader
                Accessible.name: tab.th.fmtDate(modelData, "dddd, MMMM d")
            }
        }
    }
    Rectangle { y: bar.height + tab.headerHeight - 1; width: parent.width; height: 1; color: tab.lineSolid }

    Flickable {
        id: grid
        anchors { top: heads.bottom; left: parent.left; right: parent.right; bottom: parent.bottom }
        clip: true
        contentWidth: width; contentHeight: 24 * tab.hourHeight
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { }
        Repeater {
            model: 24
            Text {
                required property int index
                width: tab.gutter; y: index * tab.hourHeight + 8
                horizontalAlignment: Text.AlignHCenter
                textFormat: Text.PlainText; text: index === 0 ? "" : tab.th.fmtTime(new Date(2000, 0, 1, index), /ap/i.test(tab.th.regional.shortTime || "") ? "h AP" : "H:mm")
                font.family: tab.th.font; font.pixelSize: 12; color: tab.secondary
            }
        }
        Repeater {
            model: tab.days
            Item {
                id: col
                required property var modelData
                required property int index
                readonly property bool today: tab.sameDay(modelData, tab.now)
                readonly property bool workDay: tab.workDays.indexOf(modelData.getDay()) >= 0
                x: tab.gutter + index * tab.colWidth; width: tab.colWidth; height: grid.contentHeight
                Repeater {
                    model: 48
                    Rectangle {
                        id: slotCell
                        required property int index
                        readonly property int min: index * 30
                        y: index * tab.hourHeight / 2; width: col.width; height: tab.hourHeight / 2
                        color: col.workDay && min >= tab.workStartMin && min < tab.workEndMin
                               ? (col.today ? tab.th.pick("#FFFFFF", "#292929", "#000000") : tab.th.pick("#FAFAFA", "#242424", "#000000"))
                               : tab.th.pick("#F5F5F5", "#1F1F1F", "#000000")
                        // The hour's line solid (the half hour's: below).
                        Rectangle { visible: slotCell.index % 2 === 1; anchors.bottom: parent.bottom; width: parent.width; height: 1; color: tab.lineSolid }
                    }
                }
                // The half hours' dashed lines: one tiled picture each (a
                // Rectangle per dash would be thousands, made again on every
                // resize, as the calendar found: TASK-0484).
                Repeater {
                    model: 24
                    Image {
                        required property int index
                        y: index * tab.hourHeight + tab.hourHeight / 2 - 1
                        width: col.width; height: 1
                        fillMode: Image.TileHorizontally; horizontalAlignment: Image.AlignLeft
                        smooth: false
                        source: "data:image/svg+xml;utf8," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="6" height="1"><rect width="3" height="1" fill="' + tab.lineDash.toString() + '"/></svg>')
                    }
                }
                Rectangle { width: 1; height: parent.height; color: tab.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF") }
                // Double click an empty time: the new event form (Teams'
                // Add new event).
                TapHandler { onDoubleTapped: tab.addEvent() }
                Repeater {
                    model: tab.dayEvents(col.modelData)
                    // A meeting (Teams on the web, 2026-12-09): 2 in from
                    // the slot, 16 short of the column's edge; a 4 px brand
                    // bar, then #DCDFFA (radius 0 4 4 0) with the subject
                    // (12/600) and "<place>  <organizer>" (12, #3D3E78)
                    // 18 apart from 10 in; a Join button (24 tall, brand,
                    // 14/600) 8 from the right while it can be joined.
                    Item {
                        id: tile
                        required property var modelData
                        readonly property var m: modelData.m
                        readonly property bool joinable: !!m.join_url && tab.now.getTime() >= new Date(m.start).getTime() - 5 * 60000 && tab.now.getTime() < new Date(m.end).getTime()
                        x: 2 + modelData.col * (col.width - 16) / modelData.cols
                        width: (col.width - 16) / modelData.cols - 2
                        y: modelData.start / 60 * tab.hourHeight + 2
                        height: Math.max(20, (modelData.end - modelData.start) / 60 * tab.hourHeight - 4)
                        clip: true
                        readonly property color ink: tab.th.pick("#3D3E78", "#DCDFFA", "#FFFFFF")
                        Rectangle { width: 4; height: parent.height; color: tab.th.brand }
                        Rectangle {
                            x: 4; width: parent.width - 4; height: parent.height
                            topRightRadius: 4; bottomRightRadius: 4
                            color: tileH.hovered ? tab.th.pick("#C5CBFA", "#444791", "#000000") : tab.th.pick("#DCDFFA", "#2F2F4A", "#000000")
                            border.width: tab.th.highContrast ? 1 : 0; border.color: "#FFFFFF"
                        }
                        Column {
                            x: 10; y: 2; width: parent.width - 14 - (joinBtn.visible ? joinBtn.width + 8 : 0)
                            Text { width: parent.width; height: 18; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight; textFormat: Text.PlainText; text: tile.m.subject || qsTr("(No title)"); font.family: tab.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: tile.ink }
                            Text {
                                width: parent.width; height: 18; verticalAlignment: Text.AlignVCenter; visible: tile.height >= 36; elide: Text.ElideRight
                                textFormat: Text.PlainText
                                text: [tile.m.location || "", tile.m.organizer_name || ""].filter(x => x).join("  ")
                                font.family: tab.th.font; font.pixelSize: 12; color: tile.ink
                            }
                        }
                        HoverHandler { id: tileH; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: tab.openMeeting(tile.m) }
                        Rectangle {
                            id: joinBtn
                            visible: tile.joinable && tile.width > 120
                            anchors.right: parent.right; anchors.rightMargin: 8; y: Math.min(8, (parent.height - height) / 2)
                            width: joinText.implicitWidth + 16; height: 24; radius: 4
                            color: joinH.hovered ? tab.th.brandHover : tab.th.brandFill
                            Text { id: joinText; anchors.centerIn: parent; text: qsTr("Join"); font.family: tab.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: tab.th.onFill(joinBtn, tab.th.textOnBrand) }
                            HoverHandler { id: joinH; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: tab.joinMeeting(tile.m) }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Join")
                        }
                        activeFocusOnTab: true
                        Keys.onReturnPressed: tab.openMeeting(tile.m)
                        Accessible.role: Accessible.Button
                        Accessible.name: (tile.m.subject || qsTr("(No title)")) + ", " + tab.th.time(new Date(tile.m.start)) + " - " + tab.th.time(new Date(tile.m.end))
                        Rectangle { anchors.fill: parent; radius: 4; color: "transparent"; visible: tile.activeFocus; border.width: 2; border.color: tab.th.text }
                    }
                }
                // Now.
                Rectangle {
                    visible: col.today
                    readonly property real min: (tab.now.getTime() - col.modelData.getTime()) / 60000
                    y: min / 60 * tab.hourHeight - 1; width: col.width; height: 2
                    color: tab.th.pick("#C4314B", "#E37D80", "#1AEBFF")
                    Rectangle { x: -4; y: -3; width: 8; height: 8; radius: 4; color: parent.color }
                }
            }
        }
    }
    Text {
        visible: tab.failed
        anchors.centerIn: grid
        text: qsTr("Couldn't load the channel's events.")
        font.family: tab.th.font; font.pixelSize: 14; color: tab.secondary
    }
    function meetingsForTest() { return meetings }
}
