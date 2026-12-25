// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic

// Fluent's DatePicker as Teams uses it (Pause notifications until, measured
// on winpc 2026-11-09):
// - the field: an outline input, 32 tall, radius 4, the date as M/d/yy
//   (14 px, 12 in) and calendar-ltr (20, #616161) 10 from the right;
// - its popup, left-aligned under the field: white, radius 4, shadow16,
//   440 x 241: the day picker (the month 14/28 semibold at 22, 16.7;
//   previous / next month 28 x 28 at 152 and 180; weekday letters 12/20 in
//   28 x 24 cells from 12, 44; days 24 x 24 from 14, 70 every 28; today a
//   20 px brand circle with white semibold digits; the chosen day #DCE0FA
//   with a brand 0.67 border, radius 4; other months' days #707070; days
//   outside min / max #BDBDBD and inert), a divider, and the month picker
//   (the year 14 semibold in a 140 x 28 button at 232.7, 12 that switches
//   to the years; previous / next year at 372.7 and 400.7; months 40 x 40
//   from 232.7, 44 every 52 across and 56 down; "Go to today" 12 px at
//   353.6, 211, greyed while today's month is shown).
Item {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    property date date: new Date()
    property date minDate: new Date(1900, 0, 1)
    property date maxDate: new Date(2999, 11, 31)
    signal picked(date date)
    /// How the field writes the date, and Fluent's filled-darker look
    /// (Schedule message: #F5F5F5, the underline only).
    property string format: root.th.shortYearPattern
    property bool filled: false
    /// No date chosen yet: the placeholder shows (Find in chat's From).
    property bool empty: false
    property string placeholder: ""
    /// The calendar icon's size and its gap from the right.
    property int iconSize: 20
    property real iconRight: 10
    /// No field of its own: the owner draws it and calls openPicker()
    /// (OneDrive's share dialog's expiration date).
    property bool bare: false
    /// The month picker beside the days (Teams' custom reminder has none).
    property bool monthPicker: true
    /// The calendar stays inside the window (Duration ▸ Custom, at the
    /// window's right edge).
    property bool keepInWindow: false
    function openPicker() { popup.open() }
    implicitWidth: 277.3; implicitHeight: 32

    function dayStart(d) { return new Date(d.getFullYear(), d.getMonth(), d.getDate()) }
    function sameDay(a, b) { return a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate() }
    function inRange(d) { return dayStart(d) >= dayStart(minDate) && dayStart(d) <= dayStart(maxDate) }
    function monthInRange(y, m) { return new Date(y, m + 1, 0) >= dayStart(minDate) && new Date(y, m, 1) <= dayStart(maxDate) }
    readonly property var monthNames: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11].map(m => Qt.locale().standaloneMonthName(m, Locale.LongFormat))
    readonly property var shortMonthNames: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11].map(m => Qt.locale().standaloneMonthName(m, Locale.ShortFormat))

    Rectangle {
        id: field
        visible: !root.bare
        anchors.fill: parent; radius: 4
        color: root.filled ? root.th.pick("#F5F5F5", "#141414", "#000000") : root.th.surface
        border.color: root.filled ? "transparent" : fieldHover.hovered ? root.th.strokeHover : root.th.stroke; border.width: 0.67
        Rectangle { anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: popup.opened ? 2 : root.th.tableBorder; color: popup.opened ? root.th.brand : root.th.textSecondary }
        Text {
            x: 12; anchors.verticalCenter: parent.verticalCenter
            textFormat: Text.PlainText
            text: root.empty ? root.placeholder : root.th.fmtDate(root.date, root.format)
            font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(field, root.empty ? root.th.textSecondary : root.th.text)
        }
        FluentIcon { anchors.right: parent.right; anchors.rightMargin: root.iconRight; anchors.verticalCenter: parent.verticalCenter; name: "calendar-ltr-20"; size: root.iconSize; color: root.th.onFill(field, root.th.textSecondary) }
        HoverHandler { id: fieldHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: popup.opened ? popup.close() : popup.open() }
        Accessible.role: Accessible.ComboBox
        Accessible.name: root.empty ? root.placeholder : qsTr("Date, %1").arg(root.th.fmtDate(root.date, root.format))
    }

    Popup {
        id: popup
        y: root.height + 0.67
        // (Shifted to stay in the window when asked: a field near its edge.)
        margins: root.keepInWindow ? 8 : -1
        padding: 0
        width: root.monthPicker ? 441.3 : 221.3; height: 242.3
        // What the pickers show (not the chosen date until a day is picked).
        property int year: root.date.getFullYear()
        property int month: root.date.getMonth()
        property bool years: false
        onAboutToShow: { year = root.date.getFullYear(); month = root.date.getMonth(); years = false }
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }

        // The pickers are made while the popup shows (TASK-0484: ~200 of
        // these fields, each with a month of day cells, slowed start-up).
        Loader {
            anchors.fill: parent
            active: popup.visible
            sourceComponent: Item {
                // Day picker.
                Item {
                    x: 0.67; y: 0.67; width: 220; height: 241
                    Text { x: 22; y: 16.7; height: 18.7; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: root.monthNames[popup.month] + " " + popup.year; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text }
                    NavButton { x: 152; y: 12; icon: "arrow-up-16"; enabled: root.monthInRange(popup.month === 0 ? popup.year - 1 : popup.year, (popup.month + 11) % 12); label: qsTr("Go to previous month")
                        onClicked: { if (popup.month === 0) { popup.month = 11; popup.year-- } else popup.month-- } }
                    NavButton { x: 180; y: 12; icon: "arrow-down-16"; enabled: root.monthInRange(popup.month === 11 ? popup.year + 1 : popup.year, (popup.month + 1) % 12); label: qsTr("Go to next month")
                        onClicked: { if (popup.month === 11) { popup.month = 0; popup.year++ } else popup.month++ } }
                    Repeater {
                        model: [0, 1, 2, 3, 4, 5, 6].map(d => Qt.locale().standaloneDayName(d, Locale.NarrowFormat))
                        Text { required property string modelData; required property int index; x: 12 + 28 * index; y: 44; width: 28; height: 24; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: modelData; font.family: root.th.font; font.pixelSize: 12; color: root.th.text }
                    }
                    Repeater {
                        // The weeks that hold this month's days, from Sunday.
                        model: {
                            const first = new Date(popup.year, popup.month, 1)
                            const start = new Date(popup.year, popup.month, 1 - first.getDay())
                            const days = new Date(popup.year, popup.month + 1, 0).getDate()
                            const weeks = Math.ceil((first.getDay() + days) / 7)
                            const out = []
                            for (let i = 0; i < weeks * 7; i++) out.push(new Date(start.getFullYear(), start.getMonth(), start.getDate() + i))
                            return out
                        }
                        Rectangle {
                            id: day
                            required property var modelData
                            required property int index
                            readonly property bool usable: root.inRange(modelData)
                            readonly property bool today: root.sameDay(modelData, new Date())
                            readonly property bool chosen: root.sameDay(modelData, root.date)
                            x: 14 + 28 * (index % 7); y: 70 + 28 * Math.floor(index / 7); width: 24; height: 24; radius: 4
                            color: chosen ? root.th.pick("#DCE0FA", "#2F2F4A", "#000000") : dayHover.hovered && usable ? root.th.menuHover : "transparent"
                            border.color: chosen ? root.th.brand : "transparent"; border.width: chosen ? 0.67 : 0
                            Rectangle { id: hcFill1; visible: day.today; anchors.centerIn: parent; width: 20; height: 20; radius: 10; color: root.th.brand }
                            Text {
                                anchors.centerIn: parent
                                textFormat: Text.PlainText
                                text: day.modelData.getDate()
                                font.family: root.th.font; font.pixelSize: 12; font.weight: day.today ? Font.DemiBold : Font.Normal
                                color: root.th.onFill([hcFill1, day], day.today ? "white" : !day.usable ? root.th.disabled : day.modelData.getMonth() !== popup.month ? root.th.pick("#707070", "#ADADAD", "#FFFFFF") : root.th.text)
                            }
                            HoverHandler { id: dayHover; cursorShape: day.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
                            TapHandler { enabled: day.usable; onTapped: { root.picked(day.modelData); popup.close() } }
                            Accessible.role: Accessible.Button
                            Accessible.name: day.modelData.getDate() + ", " + root.monthNames[day.modelData.getMonth()] + ", " + day.modelData.getFullYear()
                        }
                    }
                }
                Rectangle { visible: root.monthPicker; x: 220.67; y: 0.67; width: 1; height: 241; color: root.th.dividerSoft }

                // Month picker (or the years).
                Item {
                    visible: root.monthPicker
                    x: 0.67; y: 0.67; width: 440; height: 241
                    Rectangle {
                        id: hcFill2
                        x: 232.7; y: 12; width: 140; height: 28; radius: 4
                        color: yearHover.hovered && !popup.years ? root.th.menuHover : "transparent"
                        Text { x: 10; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: popup.years ? (popup.year - popup.year % 10) + " - " + (popup.year - popup.year % 10 + 9) : popup.year; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill2, root.th.text) }
                        HoverHandler { id: yearHover; cursorShape: popup.years ? Qt.ArrowCursor : Qt.PointingHandCursor }
                        TapHandler { enabled: !popup.years; onTapped: popup.years = true }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("%1, change year").arg(popup.year)
                    }
                    NavButton { x: 372.7; y: 12; icon: "arrow-up-16"; label: popup.years ? qsTr("Previous decade") : qsTr("Go to previous year")
                        enabled: popup.years ? popup.year - popup.year % 10 - 1 >= root.minDate.getFullYear() : popup.year - 1 >= root.minDate.getFullYear()
                        onClicked: popup.year -= popup.years ? 10 : 1 }
                    NavButton { x: 400.7; y: 12; icon: "arrow-down-16"; label: popup.years ? qsTr("Next decade") : qsTr("Go to next year")
                        enabled: popup.years ? popup.year - popup.year % 10 + 10 <= root.maxDate.getFullYear() : popup.year + 1 <= root.maxDate.getFullYear()
                        onClicked: popup.year += popup.years ? 10 : 1 }
                    Repeater {
                        model: 12
                        Rectangle {
                            id: cell
                            required property int index
                            readonly property int yearShown: popup.year - popup.year % 10 + index
                            readonly property bool usable: popup.years ? yearShown >= root.minDate.getFullYear() && yearShown <= root.maxDate.getFullYear() : root.monthInRange(popup.year, index)
                            visible: !popup.years || index < 10
                            x: 232.7 + 52 * (index % 4); y: 44 + 56 * Math.floor(index / 4); width: 40; height: 40; radius: 4
                            color: cellHover.hovered && usable ? root.th.menuHover : "transparent"
                            Text {
                                anchors.centerIn: parent
                                textFormat: Text.PlainText
                                text: popup.years ? cell.yearShown : root.shortMonthNames[cell.index]
                                font.family: root.th.font; font.pixelSize: 12
                                color: root.th.onFill(cell, cell.usable ? root.th.textStrong : root.th.disabled)
                            }
                            HoverHandler { id: cellHover; cursorShape: cell.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
                            TapHandler { enabled: cell.usable; onTapped: { if (popup.years) { popup.year = cell.yearShown; popup.years = false } else popup.month = cell.index } }
                            Accessible.role: Accessible.Button
                            Accessible.name: popup.years ? String(cell.yearShown) : root.monthNames[cell.index]
                        }
                    }
                    Text {
                        id: goToday
                        readonly property bool usable: !(popup.year === new Date().getFullYear() && popup.month === new Date().getMonth()) || popup.years
                        x: 353.6; y: 211; height: 30; verticalAlignment: Text.AlignVCenter
                        text: qsTr("Go to today")
                        font.family: root.th.font; font.pixelSize: 12
                        color: usable ? root.th.text : root.th.disabled
                        HoverHandler { cursorShape: goToday.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
                        TapHandler { enabled: goToday.usable; onTapped: { const t = new Date(); popup.year = t.getFullYear(); popup.month = t.getMonth(); popup.years = false } }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Go to today")
                    }
                }
            }
        }
    }
    function openForTest() { popup.open() }

    component NavButton: Rectangle {
        id: nb
        property string icon
        property string label
        signal clicked()
        width: 28; height: 28; radius: 4
        color: nbHover.hovered && enabled ? root.th.menuHover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: nb.icon; size: 16; color: root.th.onFill(nb, nb.enabled ? root.th.textSecondary : root.th.disabled) }
        HoverHandler { id: nbHover; cursorShape: nb.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor }
        TapHandler { enabled: nb.enabled; onTapped: nb.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: label
    }
}
