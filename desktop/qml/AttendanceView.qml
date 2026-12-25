// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import com.ost.desktop

// Teams' Attendance view (meeting-attendance-view-wrapper): what its
// Attendance card opens, a meeting chat's Attendance tab or a channel
// meeting's report. Measured on winpc 2026-11-11 (CSS px):
// - a 48 px toolbar (white, a 0.67 #E0E0E0 line under it), 12 in:
//   the meeting picker (#F5F5F5, radius 4, 31.3 tall, the date 14 at 12,
//   the chevron (20, #616161) 10 from the end), then More (96 x 31.3, the
//   filter glyph 20 at 18, "More" 14/600 #424242; brand while hovered or
//   open), and Download at the right (the download glyph 20, "Download"
//   14 5 after it);
// - the report, 20 in: four summary cards in two columns 10 apart (93.3
//   tall, a 0.67 #E0E0E0 border, radius 9, padding 14 24: the value
//   32/600 line 40 with its units 20/600, the label 14 #424242 under it),
//   24 under them "Participants" 16/600 (24 above, 16 below), then the
//   table (a 0.67 #E0E0E0 border, radius 8, 16 above the header): the
//   header row 32 (12/16 #616161: Name, First join, Last leave, In-meeting
//   duration, Role), rows 50 with a line under each, 24 in: the picture
//   (32) and the name 14/20 with the email 12/16 10 after it, the rest
//   14/20; the Name column 276 of 788.7, the others even.
// - the picker's list: white, radius 4, padding 4, the menu shadow; each
//   day a group ("November 11", 12/600 #616161, padding 8 6, 32 tall),
//   its meetings 32 tall (padding 6 8, radius 4: a check (16) on the
//   chosen one, "6:47 AM - 1 attendees" 14 at 32); a line between days.
// - More: a popover (247.9 wide, padding 16, radius 4) with "Number of
//   participants" 12/600, "Show greater than" 14 and a number box (91 x
//   24, #F5F5F5, radius 4, 12 px), then Apply (full width, 31.3); it keeps
//   the meetings with more attendees than that and picks the first.
Rectangle {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    color: root.th.surface
    /// The meeting chat's thread (or the channel), its organizer's object
    /// id and a channel meeting's post id ("" for a meeting chat).
    property string thread
    property string organizer
    property string message
    /// The call to show first (the card's); "" for the newest.
    property string initialCall: ""
    /// Meetings with more attendees than this (More's filter).
    property int minAttendees: 0

    readonly property var att: Backends.calendar.attendanceJson ? JSON.parse(Backends.calendar.attendanceJson) : ({})
    readonly property bool mine: att.key === thread + "|" + message
    readonly property var reports: mine ? (att.reports || []).filter(r => (r.attendeeCount || 0) > minAttendees) : []
    readonly property string callId: mine ? (att.callId || "") : ""
    readonly property var report: mine && att.report ? att.report : null
    readonly property var current: reports.find(r => r.callId === callId) || null

    function load(call) { Backends.calendar.loadAttendance(thread, organizer, message, call || "") }
    Component.onCompleted: if (thread && organizer) load(initialCall)

    function time(iso) { return iso ? root.th.time(new Date(iso)) : "" }
    // "35m 1s", "1h 7m 42s": the parts that aren't zero (seconds when all are).
    function duration(sec) {
        const s = Math.max(0, Math.round(sec || 0))
        const parts = [[Math.floor(s / 3600), "h"], [Math.floor(s / 60) % 60, "m"], [s % 60, "s"]].filter(p => p[0] > 0)
        return parts.length ? parts : [[0, "s"]]
    }
    // Teams' duration parts (its calling_duration_hours/minutes/seconds:
    // "{{count}}h"), with "%1" for the number.
    function unitText(u) {
        return u === "h" ? qsTr("%1h", "messaging:k7gf07fy9") : u === "m" ? qsTr("%1m", "messaging:k2r3m66s9") : qsTr("%1s", "messaging:k8v6yafyl")
    }
    // A row's duration: the report's calling_duration_mf (Teams).
    function durationText(sec) { return Backends.core.durationText("attendance", Math.max(0, Math.round(sec || 0))) }
    // Big numbers with small units, as Teams' summary cards.
    function big(parts) {
        const small = t => t ? "<span style=\"font-size:20px\">" + t + "</span>" : ""
        return parts.map(p => {
            var t = unitText(p[1]), i = t.indexOf("%1")
            return small(t.slice(0, i)) + "<span style=\"font-size:32px\">" + p[0] + "</span>" + small(t.slice(i + 2))
        }).join("<span style=\"font-size:20px\">&nbsp;</span>")
    }
    function bigTime(iso) {
        const t = time(iso), i = t.lastIndexOf(" ")
        return "<span style=\"font-size:32px\">" + t.slice(0, i) + "</span><span style=\"font-size:20px\">&nbsp;" + t.slice(i + 1) + "</span>"
    }
    function pickerLabel(r) {
        if (!r) return ""
        return root.th.longDate(r.startTimeUtc) + " " + root.th.time(r.startTimeUtc) + " - " + time(r.endTimeUtc)
    }
    // The picker's rows: a day header, then that day's meetings.
    readonly property var pickerRows: {
        const rows = []
        let day = ""
        for (const r of reports) {
            const d = root.th.fmtDate(new Date(r.startTimeUtc), "MMMM d")
            if (d !== day) { if (day) rows.push({ kind: "line" }); rows.push({ kind: "day", text: d }); day = d }
            rows.push({ kind: "meeting", report: r, text: time(r.startTimeUtc) + " - " + qsTr("%1 attendees").arg(r.attendeeCount) })
        }
        return rows
    }

    /// No report yet (a meeting that hasn't happened): Teams' no-data page
    /// (attendance-report-no-data, a channel meeting's Attendance tab on
    /// winpc 2026-11-29): its 200 px picture and "Attendance info isn't
    /// available yet. Check again later" (14/20 #242424) right under it,
    /// centred, with no toolbar.
    readonly property bool noData: mine && att.loading === false && !att.error && reports.length === 0 && !report
    Column {
        visible: root.noData
        anchors.centerIn: parent
        Image { anchors.horizontalCenter: parent.horizontalCenter; width: 200; height: 200; sourceSize: Qt.size(400, 400); source: "../assets/illustrations/attendance-no-data.png" }
        Text { anchors.horizontalCenter: parent.horizontalCenter; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Attendance info isn't available yet. Check again later"); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
    }

    // The toolbar.
    Rectangle {
        id: bar
        visible: !root.noData
        width: parent.width; height: 48
        color: root.th.surface
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: Math.max(0.67, 1 / Screen.devicePixelRatio); color: root.th.divider }
        Rectangle {
            id: pickerBtn
            x: 12; y: 8.3
            width: pickLabel.implicitWidth + 12 + 8 + 20 + 10; height: 31.3; radius: 4
            color: root.th.pick("#F5F5F5", "#292929", "#000000")
            Text {
                id: pickLabel
                x: 12; anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.PlainText
                text: root.pickerLabel(root.current)
                font.family: root.th.font; font.pixelSize: 14
                color: root.th.text
            }
            FluentIcon { anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-20"; size: 20; color: root.th.textSecondary }
            Rectangle { visible: picker.opened; anchors.bottom: parent.bottom; x: 0; width: parent.width; height: 2; color: root.th.brand }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: picker.opened ? picker.close() : picker.open() }
            Accessible.role: Accessible.ComboBox
            Accessible.name: pickLabel.text
        }
        Rectangle {
            id: moreBtn
            x: pickerBtn.x + pickerBtn.width; y: 8.3
            width: Math.max(96, moreRow.implicitWidth + 24); height: 31.3; radius: 4
            color: "transparent"
            readonly property bool lit: moreH.hovered || filterPop.opened
            Row {
                id: moreRow
                anchors.centerIn: parent
                spacing: 6
                FluentIcon { name: "filter-20"; size: 20; color: moreBtn.lit ? root.th.brand : root.th.textStrong; anchors.verticalCenter: parent.verticalCenter }
                Text { text: qsTr("More"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: moreBtn.lit ? root.th.brand : root.th.textStrong; anchors.verticalCenter: parent.verticalCenter }
            }
            HoverHandler { id: moreH; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { filterBox.text = String(root.minAttendees); filterPop.open() } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("More")
        }
        Rectangle {
            id: dl
            anchors.right: parent.right; anchors.rightMargin: 12
            y: 14; width: 96; height: 20; radius: 4
            color: "transparent"
            visible: root.current !== null
            Row {
                x: 4; spacing: 0
                FluentIcon { name: "arrow-download-20"; size: 20; color: dlH.hovered ? root.th.brand : root.th.text }
                Text { leftPadding: 5; text: qsTr("Download"); font.family: root.th.font; font.pixelSize: 14; color: dlH.hovered ? root.th.brand : root.th.text; height: 20; verticalAlignment: Text.AlignVCenter }
            }
            HoverHandler { id: dlH; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: Backends.calendar.downloadAttendanceReport(root.thread, root.organizer, root.callId) }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Download")
        }
    }

    // The report.
    Flickable {
        id: flick
        visible: !root.noData
        y: bar.height; width: parent.width; height: parent.height - bar.height
        contentHeight: body.implicitHeight + 20
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        Column {
            id: body
            x: 20; y: 20
            width: flick.width - 40
            spacing: 0
            Text {
                visible: root.mine && !!root.att.error
                text: qsTr("Attendance info isn't available yet. Check again later")
                font.family: root.th.font; font.pixelSize: 14
                color: root.th.textSecondary
            }
            // The summary.
            Grid {
                id: cardGrid
                visible: root.report !== null
                columns: 2; columnSpacing: 10; rowSpacing: 10
                readonly property real cardW: (body.width - 10) / 2
                Repeater {
                    model: root.report ? [
                        { value: "<span style=\"font-size:32px\">" + (Number(root.report.summary.attendeeCount) || 0) + "</span>", label: qsTr("Attended") },
                        { value: root.bigTime(root.report.summary.startTime) + "<span style=\"font-size:32px\">&nbsp;-&nbsp;</span>" + root.bigTime(root.report.summary.endTime), label: qsTr("Start and end time") },
                        { value: root.big(root.duration(root.report.summary.duration)), label: qsTr("Meeting duration") },
                        { value: root.big(root.duration(root.report.summary.averageAttendeeDuration)), label: qsTr("Average attendance time") }
                    ] : []
                    Rectangle {
                        required property var modelData
                        width: cardGrid.cardW; height: 93.3; radius: 9
                        color: root.th.surface
                        border.color: root.th.divider; border.width: 0.67
                        Text {
                            x: 24.7; y: 13.3
                            textFormat: Text.RichText
                            text: parent.modelData.value
                            font.family: root.th.font; font.pixelSize: 32; font.weight: Font.DemiBold
                            color: root.th.text
                        }
                        Text {
                            x: 24.7; y: 54.7
                            textFormat: Text.PlainText
                            text: parent.modelData.label
                            font.family: root.th.font; font.pixelSize: 14
                            color: root.th.textStrong
                        }
                    }
                }
            }
            Item { visible: root.report !== null; width: 1; height: 24 + 24 }
            Text {
                visible: root.report !== null
                text: qsTr("Participants")
                font.family: root.th.font; font.pixelSize: 16; font.weight: Font.DemiBold
                lineHeight: 22; lineHeightMode: Text.FixedHeight
                color: root.th.text
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            Item { visible: root.report !== null; width: 1; height: 16 }
            // The table.
            Rectangle {
                id: table
                visible: root.report !== null
                width: body.width
                // Teams' table box is at least 320 tall.
                height: Math.max(320, 16 + 32 + 0.67 + rows.height + 16)
                radius: 8
                color: root.th.surface
                border.color: root.th.divider; border.width: 0.67
                readonly property real inner: width - 48
                readonly property real nameW: inner * 276 / 788.7
                readonly property real colW: (inner - nameW) / 4
                function colX(i) { return 24 + (i === 0 ? 0 : nameW + (i - 1) * colW) }
                Repeater {
                    model: [qsTr("Name"), qsTr("First join"), qsTr("Last leave"), qsTr("In-meeting duration"), qsTr("Role")]
                    Text {
                        required property string modelData
                        required property int index
                        x: table.colX(index); y: 16 + 8
                        width: (index === 0 ? table.nameW : table.colW) - 16
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: modelData
                        font.family: root.th.font; font.pixelSize: 12
                        lineHeight: 16; lineHeightMode: Text.FixedHeight
                        color: root.th.textSecondary
                    }
                }
                Rectangle { x: 0.67; y: 48; width: parent.width - 1.33; height: root.th.tableBorder; color: root.th.divider }
                Column {
                    id: rows
                    x: 0.67; y: 48.67
                    width: parent.width - 1.33
                    Repeater {
                        model: root.report ? (root.report.participants || []) : []
                        Rectangle {
                            id: prow
                            required property var modelData
                            width: rows.width; height: 50
                            color: rowH.hovered ? root.th.menuHover : "transparent"
                            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: root.th.tableBorder; color: root.th.divider }
                            Avatar {
                                x: table.colX(0) - 0.67; y: 7.7
                                size: 32; name: prow.modelData.displayName || ""
                                photoId: prow.modelData.mri || ""
                            }
                            Column {
                                x: table.colX(0) - 0.67 + 42; y: 5.7
                                width: table.nameW - 16 - 42
                                Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: prow.modelData.displayName || ""; font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.onFill(prow, root.th.text) }
                                Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: prow.modelData.emailAddress || prow.modelData.upn || ""; font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.onFill(prow, root.th.text) }
                            }
                            Repeater {
                                model: [root.time(prow.modelData.joinTime), root.time(prow.modelData.leaveTime), root.durationText(prow.modelData.durationInSeconds), prow.modelData.role || ""]
                                Text {
                                    required property string modelData
                                    required property int index
                                    x: table.colX(index + 1) - 0.67; y: 14.7
                                    width: table.colW - 16; elide: Text.ElideRight
                                    textFormat: Text.PlainText
                                    text: modelData
                                    font.family: root.th.font; font.pixelSize: 14
                                    lineHeight: 20; lineHeightMode: Text.FixedHeight
                                    color: root.th.onFill(prow, root.th.text)
                                }
                            }
                            HoverHandler { id: rowH }
                            Accessible.role: Accessible.Row
                            Accessible.name: (modelData.displayName || "") + ", " + root.time(modelData.joinTime) + ", " + root.time(modelData.leaveTime) + ", " + root.durationText(modelData.durationInSeconds) + ", " + (modelData.role || "")
                        }
                    }
                }
            }
        }
    }

    // The meeting picker's list.
    Popup {
        id: picker
        parent: pickerBtn
        y: pickerBtn.height + 2.4
        width: pickerBtn.width
        height: Math.min(529.3, pickList.contentHeight + 8)
        padding: 4
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        ListView {
            id: pickList
            anchors.fill: parent
            clip: true
            interactive: contentHeight > height
            model: root.pickerRows
            delegate: Item {
                id: prow2
                required property var modelData
                width: ListView.view.width
                height: modelData.kind === "line" ? 2.7 : modelData.kind === "day" ? 34 : 34
                Rectangle { visible: prow2.modelData.kind === "line"; y: 1; width: parent.width; height: root.th.tableBorder; color: root.th.divider }
                Text {
                    visible: prow2.modelData.kind === "day"
                    x: 6; y: 8
                    textFormat: Text.PlainText
                    text: prow2.modelData.text || ""
                    font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold
                    color: root.th.textSecondary
                }
                Rectangle {
                    id: hcFill1
                    visible: prow2.modelData.kind === "meeting"
                    width: parent.width; height: 32; radius: 4
                    color: optH.hovered ? root.th.menuHover : "transparent"
                    readonly property bool chosen: prow2.modelData.report ? prow2.modelData.report.callId === root.callId : false
                    FluentIcon { visible: parent.chosen; x: 6; anchors.verticalCenter: parent.verticalCenter; name: "checkmark-16"; size: 16; color: root.th.onFill(hcFill1, root.th.text) }
                    Text {
                        x: 32; anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.PlainText
                        text: prow2.modelData.text || ""
                        font.family: root.th.font; font.pixelSize: 14
                        color: root.th.onFill(hcFill1, root.th.text)
                    }
                    HoverHandler { id: optH; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { picker.close(); root.load(prow2.modelData.report.callId) } }
                    Accessible.role: Accessible.ListItem
                    Accessible.name: prow2.modelData.text || ""
                }
            }
        }
    }

    // More: the attendee-count filter.
    Popup {
        id: filterPop
        // (No meeting's people: an attendee-count filter; what is typed in it stays when a
        // meeting's masking tightens. TASK-0642.)
        property bool keepOnMasking: true
        parent: moreBtn
        y: moreBtn.height
        x: -16
        width: 247.9
        padding: 16
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        Column {
            width: parent.width
            spacing: 8
            Text { text: qsTr("Number of participants"); font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.th.text }
            Row {
                spacing: 9.9
                height: 24
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Show greater than"); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
                Rectangle {
                    width: 91; height: 24; radius: 4
                    color: root.th.pick("#F5F5F5", "#292929", "#000000")
                    TextInput {
                        id: filterBox
                        x: 8; width: parent.width - 16; height: parent.height
                        verticalAlignment: TextInput.AlignVCenter
                        font.family: root.th.font; font.pixelSize: 12; color: root.th.text
                        validator: IntValidator { bottom: 0; top: 100000 }
                        selectByMouse: true
                        Keys.onUpPressed: text = String(Math.min(100000, (parseInt(text) || 0) + 1))
                        Keys.onDownPressed: text = String(Math.max(0, (parseInt(text) || 0) - 1))
                        Keys.onReturnPressed: root.applyFilter()
                        Accessible.name: qsTr("Show greater than")
                    }
                }
            }
            Rectangle {
                id: hcFill2
                width: parent.width; height: 31.3; radius: 4
                color: applyH.hovered ? root.th.menuHover : root.th.surface
                border.color: root.th.stroke; border.width: 0.67
                Text { anchors.centerIn: parent; text: qsTr("Apply"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill2, root.th.text) }
                HoverHandler { id: applyH; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.applyFilter() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Apply")
            }
        }
    }
    function applyFilter() {
        minAttendees = Math.max(0, parseInt(filterBox.text) || 0)
        filterPop.close()
        // Teams picks the first meeting left.
        if (reports.length && !reports.some(r => r.callId === callId)) load(reports[0].callId)
    }
    function openPickerForTest() { picker.open() }
}
