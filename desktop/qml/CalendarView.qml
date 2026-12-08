import QtQuick
import QtQuick.Controls.Basic
import QtCore
import "calendar_layout.js" as CalLayout
import "local_date.mjs" as LocalDate

// The Calendar app, laid out as Teams' calendar (its Outlook-hosted
// calendar, measured in Teams on the web as ost-test1, 2026-11-17, at 1x;
// docs/spec/calendar.md):
// - a 235 px side pane with the month and your calendars;
// - a 61 px toolbar: Today, previous/next, the range ▾ | the view ▾, Meet
//   now ▾ (Join with an ID), New ▾ (Event, Channel meeting);
// - Day, Work week and Week: 54 px day headers, the all-day strip (18 px
//   bars 21 apart, titles centred 10/600), the grid at 80 px an hour.
//   Overlapping events share their day side by side (2.6 in, 12 free on the
//   right, 4 between); an event crossing midnight is drawn in each day. In
//   the week that holds today, today takes 30 % of the width and past days
//   11 %; the other days share the rest (a day gets at least what its
//   overlapping events need). Past days and hours outside 8–17 are #FAFAFA (dark #242424, calOff),
//   a day under an all-day busy event the calendar colour at 10 % over it;
// - Month: 28 px day names, 163 px cells, events 24 tall 26 apart from 31.6
//   down (time 12/400, title 12/600; all-day ones centred), "+N" when the
//   cell is full; multi-day events span the week's cells;
// - the peek card (392 wide) with Join ▾ / Chat, the time, location, who
//   invited you and your answer (Email organizer, a message, Accept /
//   Decline / Tentative, for a series This event / All events in the
//   series), and the expand button for the event page (MeetingForm).
Item {
    id: root
    property var events: []
    /// The first day shown (local midnight).
    property date start: CalLayout.workWeekStart(new Date(), 0)
    /// "workweek" (Mon-Fri), "week" (Sun-Sat), "day" or "month".
    property string view: "workweek"
    property bool paneShown: true
    property bool showCalendar: true
    /// For the scheduling form: the teams list, people search results and you.
    property var teams: []
    property var people: []
    property var me: ({})

    // ── Teams' calendar settings (docs/spec/calendar.md, "Filter, Time
    // scale, Saved views, Split view") ──────────────────────────────────
    /// Time scale in minutes: 60, 30, 15, 10, 6 or 5 (Outlook options'
    /// CalendarSurfaceOptions.timeScaleSetting).
    property int timeScale: 30
    /// The Day view's day count, 1 to 7 (numDaysInDayRange).
    property int numDays: 1
    /// The Filter menu's unchecked values, {filterType: [values]} (Teams'
    /// calendar_filters roaming setting): "Filter applied" while any.
    property var filterMap: ({})
    readonly property bool filterApplied: Object.keys(filterMap).length > 0
    property var savedViews: []
    /// The saved view shown (its id) until the view or a filter changes.
    property string currentViewId: ""
    property var categories: []
    property string calendarId: ""
    property bool prefsLoaded: false
    property bool splitView: false
    /// Split view needs two calendars shown, and Month has none (Teams:
    /// disabled with fewer than two selected).
    readonly property int selectedCalendars: (showCalendar ? 1 : 0) + otherSelected.length
    /// Your calendars (Graph: your own and your groups'), Teams' pane's My
    /// calendars and Groups; the ones ticked besides Calendar, and their
    /// events for the range shown.
    property var calendarList: []
    property var otherSelected: []
    property var extraEvents: []
    property bool showAllCalendars: false
    readonly property var otherCalendars: calendarList.filter(c => !c.is_default)
    function calendarById(id) { return calendarList.find(c => c.id === id) || { id: id, name: "", color: "" } }
    function toggleCalendar(id) {
        const l = otherSelected.slice(), i = l.indexOf(id)
        if (i >= 0) l.splice(i, 1); else l.push(id)
        otherSelected = l
        calendarLocal.selectedCalendars = JSON.stringify(l)
        loadExtraEvents()
    }
    property string rangeStartIso: ""
    property string rangeEndIso: ""
    function loadExtraEvents() {
        if (!otherSelected.length) { extraEvents = []; return }
        if (rangeStartIso) calendarAction("calendarEvents", JSON.stringify({ calendars: otherSelected, start: rangeStartIso, end: rangeEndIso }))
    }
    /// The calendars Split view shows, in the pane's order: yours first.
    readonly property var splitCalendars: (showCalendar ? [{ id: "", name: qsTr("Calendar"), color: "" }] : []).concat(otherCalendars.filter(c => otherSelected.indexOf(c.id) >= 0))
    readonly property bool splitActive: splitView && canSplit
    readonly property bool canSplit: selectedCalendars >= 2 && !monthView
    // Teams' device-local marker (localStorage UnselectedReservationFilter):
    // the first time a device opens the calendar, Reservations ▸ Desk is
    // unchecked and saved.
    Settings { id: calendarLocal; location: StandardPaths.writableLocation(StandardPaths.AppConfigLocation) + "/calendar.ini"; category: "calendar"; property string unselectedReservationFilter: ""; property string selectedCalendars: "[]" }
    function applyPrefs(r) {
        // (new working hours move the grid, as Outlook's hook follows them)
        if (JSON.stringify(r.workingHours || {}) !== JSON.stringify(workingHours)) { workingHours = r.workingHours || {}; Qt.callLater(scrollToWorkingHours) }
        miniMonths = r.miniMonths === 2 ? 2 : 1
        timeScale = [60, 30, 15, 10, 6, 5].indexOf(r.timeScale) >= 0 ? r.timeScale : 30
        numDays = Math.max(1, Math.min(7, r.numDays || 1))
        categories = r.categories || []
        savedViews = r.savedViews || []
        calendarId = r.calendarId || ""
        objectId = r.objectId || ""
        copilotEntries = !!r.copilot
        tenantId = r.tenantId || ""
        const m = {}
        for (const e of r.filters || []) if (e && e.length === 2 && Array.isArray(e[1]) && e[1].length) m[e[0]] = e[1]
        // A category filter's mailbox, as Teams wrote it.
        for (const v of m.Category || []) { try { const o = JSON.parse(v); if (o.mailboxInfo) { catMailboxInfo = o.mailboxInfo; break } } catch (err) {} }
        filterMap = m
        if (calendarLocal.unselectedReservationFilter !== "Desk") {
            calendarLocal.unselectedReservationFilter = "Desk"
            if ((m.Reservations || []).indexOf("Desk") < 0) {
                const n = Object.assign({}, m); n.Reservations = (m.Reservations || []).concat(["Desk"])
                filterMap = n
                saveFilters()
            }
        }
        prefsLoaded = true
    }
    readonly property var meetingValues: ["Organizer", "Drafts", "Accepted", "DeclinedEvents", "Followed", "Maybe", "Canceled", "NotResponded"]
    function filterValues(type) {
        switch (type) {
        case "Meetings": return meetingValues
        case "PollHolds": return ["SeeAll", "VotedYes", "VotedNo", "NotVoted"]
        case "Reservations": return ["Desk"]
        case "ShowAs": return ["Free", "WorkingElsewhere", "Tentative", "Busy", "OOF"]
        case "Recurrence": return ["Single", "Series"]
        case "InPerson": return ["Required", "NotRequired"]
        case "Category": return ["Uncategorized"].concat(categories.map(c => c.name)).map(n => catValue(n))
        }
        return []
    }
    // A category's filter value, as Teams keeps it: {mailboxInfo, categoryName}.
    property var catMailboxInfo: null
    function catValue(name) {
        return JSON.stringify({ mailboxInfo: catMailboxInfo || { type: "UserMailbox", userIdentity: me.mail || "", mailboxSmtpAddress: me.mail || "" }, categoryName: name })
    }
    function catName(v) { try { return JSON.parse(v).categoryName || "" } catch (e) { return "" } }
    function isExcluded(type, v) {
        const list = filterMap[type] || []
        return type === "Category" ? list.some(x => catName(x) === catName(v)) : list.indexOf(v) >= 0
    }
    /// A filter group's checkbox: 2 all shown, 1 some, 0 none.
    function groupState(type) {
        const n = (filterMap[type] || []).length
        return !n ? 2 : n >= filterValues(type).length ? 0 : 1
    }
    function setFilters(m) { filterMap = m; currentViewId = ""; saveFilters() }
    function saveFilters() {
        calendarAction("setFilters", JSON.stringify({ filters: Object.keys(filterMap).map(k => [k, filterMap[k]]) }))
    }
    function toggleFilter(type, v) {
        const m = Object.assign({}, filterMap), list = (m[type] || []).slice()
        const i = type === "Category" ? list.findIndex(x => catName(x) === catName(v)) : list.indexOf(v)
        if (i >= 0) list.splice(i, 1); else list.push(v)
        if (list.length) m[type] = list; else delete m[type]
        setFilters(m)
    }
    function filterAct(a) {
        if (!a) return
        const m = Object.assign({}, filterMap)
        if (a[0] === "clear") setFilters({})
        else if (a[0] === "toggle") toggleFilter(a[1], a[2])
        else if (a[0] === "all") { delete m[a[1]]; setFilters(m) }
        else if (a[0] === "none") { m[a[1]] = filterValues(a[1]).slice(); setFilters(m) }
    }
    // Teams' rules for what each unchecked value hides (its calendar's
    // filter, V2): an event shows only when every unchecked value lets it.
    // Outlook's IsMeeting when its calendar view gave it, else from Graph.
    function evIsMeeting(e) { return e.is_meeting !== undefined && e.is_meeting !== null ? !!e.is_meeting : e.is_organizer === false || (e.attendees || []).length > 0 }
    function pollVoted(e, vote) { return (e.poll_vote || "").toLowerCase() === vote.toLowerCase() }
    function evRecurring(e) { return ["occurrence", "exception", "seriesMaster"].indexOf(e.event_type) >= 0 }
    function passesFilter(e, type, v) {
        const meeting = evIsMeeting(e), attendee = meeting && !e.is_organizer
        switch (type) {
        case "General": return v !== "Appointments" || meeting || !!e.poll_hold
        case "Meetings":
            switch (v) {
            case "Drafts": return !e.is_draft
            case "Organizer": return !meeting || !e.is_organizer || !!e.is_draft
            case "Accepted": return e.response !== "accepted"
            case "Maybe": return !(attendee && e.response === "tentativelyAccepted")
            case "Followed": return !(attendee && e.response === "following")
            case "DeclinedEvents": return e.response !== "declined"
            case "Canceled": return !e.is_cancelled
            case "NotResponded": return e.response !== "notResponded"
            }
            return true
        case "ShowAs": return (e.show_as || "").toLowerCase() !== v.toLowerCase()
        case "Recurrence": return v === "Single" ? evRecurring(e) : !evRecurring(e)
        // From Outlook's view of the event: the hybrid RSVP's requested
        // attendance, desk bookings and scheduling polls' holds.
        case "InPerson": return v === "Required" ? e.attendance_mode !== "InPersonRequired" : e.attendance_mode === "InPersonRequired"
        case "Reservations": return !e.is_desk_booking
        case "PollHolds":
            switch (v) {
            case "SeeAll": return e.poll_hold !== "OrganizerHold"
            case "VotedYes": return !(e.poll_hold === "AttendeeHold" && pollVoted(e, "Yes"))
            case "VotedNo": return !(e.poll_hold === "AttendeeHold" && pollVoted(e, "No"))
            case "NotVoted": return !(e.poll_hold === "AttendeeHold" && pollVoted(e, "HasNotVoted"))
            }
            return true
        }
        return true
    }
    function passesFilters(e) {
        for (const type in filterMap) {
            const vals = filterMap[type]
            if (type === "Category") {
                const off = vals.map(catName), cats = e.categories || []
                for (const n of off) {
                    const ok = n === "Uncategorized" ? cats.length > 0 : (!cats.length || cats.some(c => off.indexOf(c) < 0))
                    if (!ok) return false
                }
                continue
            }
            for (const v of vals) if (!passesFilter(e, type, v)) return false
        }
        return true
    }
    // The Filter menu (Teams' FilterMenu): Clear filters; Appointments,
    // Meetings ▸, Poll holds ▸, Reservations ▸; Categories ▸, Show as ▸,
    // Recurrence ▸, In-person ▸. Checkboxes keep the menu open.
    /// An event's title on its tile and card; someone's calendar seen
    /// through their free/busy shows how the time is shown (as Outlook's
    /// availability items are titled).
    function evTitle(e) {
        if (e && e.free_busy && !e.subject)
            return ({ free: qsTr("Free"), tentative: qsTr("Tentative"), oof: qsTr("Away"), workingElsewhere: qsTr("Working elsewhere") })[e.show_as] || qsTr("Busy")
        return (e && e.subject) || qsTr("(No title)")
    }
    function cbIcon(st) { return st === 2 ? "checkbox-checked-20-filled" : st === 1 ? "checkbox-indeterminate-20" : "checkbox-unchecked-20" }
    function fLeaf(type, v, label) { return { label: label, icon: cbIcon(isExcluded(type, v) ? 0 : 2), iconColor: theme.brand, persist: true, act: ["toggle", type, v] } }
    function fUnselect(type) { return { label: qsTr("Unselect all"), persist: true, enabled: groupState(type) !== 0, act: ["none", type] } }
    function fGroup(type, label, sub) {
        const st = groupState(type)
        return { label: label, icon: cbIcon(st), iconColor: theme.brand, persist: true, split: true, splitLabel: qsTr("More %1 options").arg(label), act: [st === 2 ? "none" : "all", type], submenu: sub }
    }
    // Outlook's category colour presets (light theme): [fill, outline].
    readonly property var categoryPresets: [["#F6D1D5", "#C50F1F"], ["#F1D9CC", "#A74109"], ["#FFDDB3", "#8F4E00"], ["#FCEFD3", "#835B00"], ["#CEF0CD", "#0E7A0B"],
        ["#A6E9ED", "#00666D"], ["#E5F1D3", "#405F14"], ["#D4F4FD", "#006A88"], ["#E7E4FB", "#6656D1"], ["#FBDDF0", "#AD2D7E"], ["#D8DFE0", "#657174"],
        ["#94C8D4", "#005B70"], ["#EAE8E8", "#6E6968"], ["#CECCCB", "#474443"], ["#C4C4C4", "#333333"], ["#E9C7CD", "#750B1C"], ["#F9DCD1", "#C43501"],
        ["#CAADA3", "#4D291C"], ["#F5EECE", "#6C5700"], ["#9AD29A", "#085108"], ["#92D1D1", "#003939"], ["#BDD99B", "#294903"], ["#C2D6E7", "#003966"],
        ["#B9A3D3", "#512B7E"], ["#D696C0", "#87105D"]]
    function categoryTag(color) {
        const i = /^preset(\d+)$/.exec(color || "")
        const c = categoryPresets[i ? Number(i[1]) : 13] || categoryPresets[13]
        return { fill: c[0], stroke: c[1] }
    }
    readonly property var filterMenuItems: {
        const m = filterMap
        const meet = [fUnselect("Meetings"), { separator: true }, { group: qsTr("I'm the organizer") }, fLeaf("Meetings", "Organizer", qsTr("Sent")), fLeaf("Meetings", "Drafts", qsTr("Draft")),
            { separator: true }, { group: qsTr("I'm an attendee") }, fLeaf("Meetings", "Accepted", qsTr("Accepted")), fLeaf("Meetings", "DeclinedEvents", qsTr("Declined")),
            fLeaf("Meetings", "Followed", qsTr("Followed")), fLeaf("Meetings", "Maybe", qsTr("Tentative")), fLeaf("Meetings", "Canceled", qsTr("Canceled")), fLeaf("Meetings", "NotResponded", qsTr("Not responded"))]
        const polls = [{ label: qsTr("Organizer holds"), enabled: false }, fLeaf("PollHolds", "SeeAll", qsTr("See all")), { separator: true },
            { label: qsTr("Attendee holds"), enabled: false }, fLeaf("PollHolds", "VotedYes", qsTr("Voted: yes")), fLeaf("PollHolds", "VotedNo", qsTr("Voted: no")), fLeaf("PollHolds", "NotVoted", qsTr("Not voted"))]
        const cats = [fUnselect("Category"), { separator: true }, fLeaf("Category", catValue("Uncategorized"), qsTr("Uncategorized")), { separator: true }]
            .concat(categories.map(c => Object.assign(fLeaf("Category", catValue(c.name), c.name), { tag: categoryTag(c.color) })))
        const showAs = [fUnselect("ShowAs"), { separator: true }, fLeaf("ShowAs", "Free", qsTr("Free")), fLeaf("ShowAs", "WorkingElsewhere", qsTr("Working elsewhere")),
            fLeaf("ShowAs", "Tentative", qsTr("Tentative")), fLeaf("ShowAs", "Busy", qsTr("Busy")), fLeaf("ShowAs", "OOF", qsTr("Out of office"))]
        return [{ label: qsTr("Clear filters"), icon: "dismiss-20", persist: true, enabled: filterApplied, act: ["clear"] }, { separator: true },
            fLeaf("General", "Appointments", qsTr("Appointments")), fGroup("Meetings", qsTr("Meetings"), meet), fGroup("PollHolds", qsTr("Poll holds"), polls),
            fGroup("Reservations", qsTr("Reservations"), [fLeaf("Reservations", "Desk", qsTr("Desk"))]), { separator: true },
            fGroup("Category", qsTr("Categories"), cats), fGroup("ShowAs", qsTr("Show as"), showAs),
            fGroup("Recurrence", qsTr("Recurrence"), [fLeaf("Recurrence", "Single", qsTr("Single")), fLeaf("Recurrence", "Series", qsTr("Series"))]),
            fGroup("InPerson", qsTr("In-person"), [fLeaf("InPerson", "Required", qsTr("Requested")), fLeaf("InPerson", "NotRequired", qsTr("Not requested"))])]
    }
    // The view menu (Teams' CalendarViewTypes): Day ▸ (1 to 7 days), Work
    // week, Week, Month; Split view; Time scale ▸; Saved views ▸.
    function scaleLabel(m) { return m === 60 ? qsTr("60 minutes - Least space for details") : m === 5 ? qsTr("5 minutes - Most space for details") : qsTr("%n minutes", "", m) }
    // Saved views' icons ("charms"): the picker's 36 in its order, and the
    // glyph each shows in the menu (no icon, Pill, Exam and Goal: a dot).
    readonly property var charms: [[0, "No icon", "", qsTr("No icon")], [3, "Plane", "airplane-20", qsTr("Plane")], [4, "Note", "notepad-20", qsTr("Note")], [5, "First aid", "briefcase-medical-20", qsTr("First aid")], [6, "Trophy", "trophy-20", qsTr("Trophy")],
        [7, "Home", "home-20", qsTr("Home")], [8, "Pill", "pill-20", qsTr("Pill")], [9, "Luggage", "luggage-20", qsTr("Luggage")], [11, "Group", "people-20", qsTr("Group")], [12, "Timer", "timer-20", qsTr("Timer")], [13, "Music", "music-note-2-20", qsTr("Music")],
        [15, "Car", "vehicle-car-20", qsTr("Car")], [16, "Star", "star-20", qsTr("Star")], [18, "Person", "person-20", qsTr("Person")], [19, "Balloon", "balloon-20", qsTr("Balloon")], [20, "Fork knife", "food-20", qsTr("Fork knife")], [21, "Heart", "heart-20", qsTr("Heart")],
        [22, "Soccer", "sport-soccer-20", qsTr("Soccer")], [23, "Movie", "movies-and-tv-20", qsTr("Movie")], [25, "Books", "book-open-20", qsTr("Books")], [26, "Cake", "food-cake-20", qsTr("Cake")], [27, "TV", "tv-20", qsTr("TV")],
        [29, "Package delivery", "vehicle-truck-profile-20", qsTr("Package delivery")], [31, "Event", "ticket-diagonal-20", qsTr("Event")], [33, "Credit card", "payment-20", qsTr("Credit card")], [34, "Bike", "vehicle-bicycle-20", qsTr("Bike")],
        [38, "Bus", "vehicle-bus-20", qsTr("Bus")], [42, "Class", "hat-graduation-20", qsTr("Class")], [46, "Gym", "dumbbell-20", qsTr("Gym")], [47, "Island", "beach-20", qsTr("Island")], [50, "Professional", "city-20", qsTr("Professional")],
        [51, "Repair", "wrench-20", qsTr("Repair")], [53, "Sprint", "run-20", qsTr("Sprint")], [55, "Todo", "checkmark-20", qsTr("Todo")], [57, "Exam", "note-edit-20", qsTr("Exam")], [58, "Goal", "target-arrow-20", qsTr("Goal")]]
    function charmMenuIcon(id) {
        const n = Number(id) || 0
        if ([0, 8, 57, 58].indexOf(n) >= 0) return "circle-20-filled"
        const c = charms.find(x => x[0] === n)
        return c ? c[2] : "circle-20-filled"
    }
    readonly property var viewMenuItems: {
        const days = [1, 2, 3, 4, 5, 6, 7].map(n => ({ label: qsTr("%n days", "", n), checked: view === "day" && numDays === n, act: ["days", n] }))
        const scales = [60, 30, 15, 10, 6, 5].map(m => ({ label: scaleLabel(m), checked: timeScale === m, persist: true, act: ["scale", m] }))
        const views = savedViews.map(v => ({ label: v.viewName || "", icon: charmMenuIcon(v.viewIcon), checked: currentViewId === v.id, split: true,
            splitLabel: qsTr("More %1 options").arg(v.viewName || ""), act: ["openView", v.id],
            submenu: [{ label: qsTr("Open"), icon: "open-20", act: ["openView", v.id] }, { label: qsTr("Edit"), icon: "edit-20", act: ["editView", v.id] }, { label: qsTr("Delete"), icon: "delete-20", act: ["deleteView", v.id] }] }))
        if (views.length) views.push({ separator: true })
        views.push({ label: qsTr("Save current view"), indent: true, enabled: savedViews.length < 10, act: ["saveView"] })
        return [{ label: qsTr("Day"), icon: "calendar-day-20", checked: view === "day", split: true, splitLabel: qsTr("Expand to see more Day options"), act: ["view", "day"], submenu: days },
            { label: qsTr("Work week"), icon: "calendar-work-week-20", checked: view === "workweek", act: ["view", "workweek"] },
            { label: qsTr("Week"), icon: "calendar-week-numbers-20", checked: view === "week", act: ["view", "week"] },
            { label: qsTr("Month"), icon: "calendar-month-20", checked: view === "month", act: ["view", "month"] },
            { separator: true },
            { label: qsTr("Split view"), icon: "square-multiple-20", checked: splitView && canSplit, enabled: canSplit, act: ["split"] },
            { separator: true },
            { label: qsTr("Time scale"), icon: "arrow-autofit-height-20", secondary: qsTr("%n minutes", "", timeScale), chevron: false, enabled: !monthView, submenu: scales },
            { label: qsTr("Saved views"), icon: "save-20", checked: !!currentViewId, submenu: views }]
    }
    readonly property var rangeTypes: ({ day: 1, week: 2, workweek: 3, month: 4 })
    function viewAct(a) {
        if (!a) return
        switch (a[0]) {
        case "view": currentViewId = ""; view = a[1]; break
        case "days":
            currentViewId = ""
            if (numDays !== a[1]) { numDays = a[1]; calendarAction("setSurface", JSON.stringify({ numDaysInDayRange: a[1] })) }
            if (view !== "day") view = "day"; else emitRange()
            break
        case "split": splitView = !splitView; currentViewId = ""; break
        case "scale":
            if (timeScale !== a[1]) { timeScale = a[1]; calendarAction("setSurface", JSON.stringify({ timeScaleSetting: a[1] })) }
            break
        case "openView": applySavedView(a[1]); break
        case "editView": saveViewDialog.openFor(savedViews.find(v => v.id === a[1]) || null); break
        case "deleteView": {
            const v = savedViews.find(x => x.id === a[1])
            if (v) { deleteViewDialog.view = v; deleteViewDialog.open() }
            break
        }
        case "saveView": saveViewDialog.openFor(null); break
        }
    }
    function applySavedView(id) {
        const v = savedViews.find(x => x.id === id)
        if (!v) return
        if (v.numDaysInDayRange) numDays = Math.max(1, Math.min(7, v.numDaysInDayRange))
        if (v.filterState) {
            try {
                const ent = typeof v.filterState === "string" ? JSON.parse(v.filterState) : v.filterState, m = {}
                for (const e of ent) if (e && e.length === 2) m[e[0]] = e[1]
                filterMap = m
            } catch (err) {}
        }
        splitView = !!v.splitView
        const t = ({ 1: "day", 2: "week", 3: "workweek", 4: "month" })[v.dateRangeType] || "workweek"
        if (view !== t) view = t; else emitRange()
        currentViewId = id
    }
    function saveView(existing, name, icon) {
        const v = existing ? Object.assign({}, existing, { viewName: name, viewIcon: String(icon) })
            : { selectedCalendarIds: calendarId ? [calendarId] : [], dateRangeType: rangeTypes[view] || 3, splitView: false, viewName: name, chosenHotkey: null,
                numDaysInDayRange: numDays, viewIcon: String(icon), filterState: JSON.stringify(Object.keys(filterMap).map(k => [k, filterMap[k]])) }
        calendarAction("saveView", JSON.stringify({ view: v }))
    }
    // ── the toolbar at narrow widths (Outlook's hosted calendar, read from
    // Teams' bundle and swept in Teams on the web, 2026-11-29) ───────────
    /// The width Outlook buckets: the calendar's, less Copilot's pane.
    readonly property real frameWidth: width - copilotWidth
    /// Today, Meet now and New keep their labels from 1000 px; below they
    /// are icons.
    readonly property bool toolbarLabels: CalLayout.toolbarLabels(frameWidth)
    readonly property int dayColumns: monthView ? 7 : days * (splitActive ? splitCalendars.length : 1)
    /// Narrow (under 1000 px with four or more day columns, 692 with
    /// fewer, 1080 in Month) the navigation pane folds away; its toggle
    /// then opens it over the calendar.
    readonly property bool paneOverlay: CalLayout.paneOverlay(frameWidth, monthView, dayColumns)
    property bool paneOverlayOpen: false
    onPaneOverlayChanged: paneOverlayOpen = false
    readonly property bool paneInline: paneShown && !paneOverlay
    function togglePane() { if (paneOverlay) paneOverlayOpen = !paneOverlayOpen; else paneShown = !paneShown }
    function showPane() { if (paneOverlay) paneOverlayOpen = true; else paneShown = true }
    /// Teams' toolbar overflow (Fluent's priority overflow with a 102 px
    /// padding): the toolbar's items at their widths, in order, with their
    /// priorities; what doesn't fit goes into "More options" (Filter, then
    /// the view, the range, the arrows, Today, then New, Meet now). The
    /// toolbar is 18 px narrower than the calendar right of the pane (1
    /// more with the pane folded, and Copilot's pane less 2 when open, as
    /// measured at 1920); the divider items are 16, the arrows 64 and the
    /// sync indicator's slot 36, as Teams'.
    readonly property var toolbarItems: [
        { key: "toggle", w: 32, p: 3 }, { key: "div1", w: 16, p: 9 },
        { key: "today", w: todayBtn.naturalWidth, p: 1 }, { key: "nav", w: 64, p: 1 },
        { key: "range", w: rangeBtn.naturalWidth, p: 1 }, { key: "sync", w: 36, p: 3 },
        { key: "view", w: viewButton.naturalWidth, p: 1 }, { key: "filter", w: filterBtn.naturalWidth, p: 1 },
        { key: "div2", w: 16, p: 9 }]
        .concat(backend.personalAccount ? [{ key: "personal", w: personalRow.naturalWidth, p: 3 }]
                : [{ key: "meet", w: meetRow.naturalWidth, p: 3 }, { key: "new", w: newRow.naturalWidth, p: 3 }])
    readonly property var toolbarHidden: CalLayout.overflowKeys(bar.width - 18 - (paneInline ? 0 : 1) - (copilotOpen ? copilotWidth - 2 : 0) - CalLayout.OVERFLOW_PADDING, toolbarItems, 32)
    function toolbarShows(key) { return toolbarHidden.indexOf(key) < 0 }
    /// Today's icon, on the button and in "…" (Outlook's toolbar, read from
    /// Teams' bundle 2026-11-29): CalendarToday while today is shown; an
    /// arrow toward it otherwise (left / right, up / down in Month). In
    /// Work week on a day off it stays CalendarToday.
    readonly property string todayIcon: {
        const t = midnight(now)
        const a = monthView ? new Date(focusMonth.getFullYear(), focusMonth.getMonth(), 1) : start
        const b = monthView ? new Date(focusMonth.getFullYear(), focusMonth.getMonth() + 1, 1) : dayAt(days)
        const workDay = view !== "workweek" || [1, 2, 3, 4, 5].indexOf(t.getDay()) >= 0
        if (monthView) return t < a ? "arrow-up-20" : t >= b ? "arrow-down-20" : "calendar-today-20"
        if (!workDay) return "calendar-today-20"
        return t < a ? "arrow-left-20" : t >= b ? "arrow-right-20" : "calendar-today-20"
    }
    readonly property bool filterInline: toolbarShows("filter")
    /// Copilot's pane in the calendar (Teams' "Chat with Copilot").
    property bool copilotOpen: false
    readonly property real copilotWidth: copilotOpen ? 580 : 0
    signal rangeChanged(string startUtc, string endUtc)
    signal joinMeeting(string joinUrl, string subject)
    /// Meet now's Start meeting: its pre-join (Teams' Meet now pre-join,
    /// the title to edit).
    signal startMeetNow(string joinUrl, string subject)
    signal createEvent(string subject, string startUtc, string endUtc, string attendees, bool teamsMeeting)
    signal openMeetingChat(string joinUrl, string subject)
    signal deleteEvent(string id)
    signal updateEvent(string id, string subject, string startUtc, string endUtc)
    /// backend.calendarAction(op, argsJson).
    signal calendarAction(string op, string argsJson)
    /// A channel meeting's "+" (Add a tab): its tabs' home
    /// ("<channel>;messageid=<post>") and its team.
    signal addMeetingTab(string home, string teamId)
    /// An added tab's Settings on a channel meeting's page.
    signal updateMeetingTab(var tab, string home, string teamThread)
    /// The channel meeting page's added tabs read again (after Settings).
    function reloadMeetingTabs() { if (formLayer.visible && form) form.loadAddedTabs() }
    signal searchPeople(string query)
    /// Join with an ID: the meeting ID and passcode.
    signal joinWithId(string meetingId, string passcode)
    /// A personal account's Upgrade (Meeting options' Microsoft 365 offer).
    signal upgradeRequested()

    /// An hour's height for the time scale (Teams: 40 px slots at 60 and
    /// 30 minutes, else 30 px slots).
    readonly property real hourHeight: ({ 60: 40, 30: 80, 15: 120, 10: 180, 6: 300, 5: 360 })[timeScale] || 80
    readonly property real slotHeight: hourHeight * timeScale / 60
    readonly property int gutter: 48
    readonly property int days: view === "day" ? numDays : view === "week" ? 7 : view === "month" ? 7 * monthWeeks : 5
    readonly property bool monthView: view === "month"
    /// Month view: the weeks shown (the month's, Sunday first).
    readonly property int monthWeeks: {
        const f = new Date(focusMonth.getFullYear(), focusMonth.getMonth(), 1)
        const last = new Date(f.getFullYear(), f.getMonth() + 1, 0)
        return Math.ceil((f.getDay() + last.getDate()) / 7)
    }
    property date focusMonth: new Date()
    property date now: new Date()
    Timer { interval: 30000; running: true; repeat: true; onTriggered: root.now = new Date() }

    // ── harness ─────────────────────────────────────────────────────────
    function eventBySubject(subject) { return root.events.find(e => e.subject === subject) }
    function cardForTest(subject) {
        const e = eventBySubject(subject)
        if (!e) return false
        details.show(e, null)
        return true
    }
    function editForTest(newTitle) { openPage(details.ev); details.close(); needForm().typeTitleForTest(newTitle) }
    function saveForTest() { needForm().submitForTest() }
    function deleteForTest() { details.confirming = true }
    /// Where each visible text, glyph and line sits (x y w h, from base's
    /// top left): the card's (details.background) or the page's rows, to
    /// set against Teams' measurements.
    function layoutForTest(item, base) {
        const out = []
        function walk(it) {
            for (const c of it.children) {
                if (!c.visible || c.opacity === 0) continue
                const p = c.mapToItem(base, 0, 0)
                const g = [Math.round(p.x * 10) / 10, Math.round(p.y * 10) / 10, Math.round(c.width * 10) / 10, Math.round(c.height * 10) / 10].join(" ")
                if (typeof c.text === "string" && c.text) out.push("text " + JSON.stringify(c.text.slice(0, 50)) + " " + g + (c.font ? " " + c.font.pixelSize + "/" + c.font.weight : ""))
                else if (typeof c.name === "string" && c.name && c.size !== undefined) out.push("icon " + c.name + " " + g)
                else if (c.height <= 1.5 && c.width > 20 && c.color !== undefined) out.push("line " + g)
                else if (c.border && c.border.width > 0 && c.width > 20 && c.height > 20) out.push("box " + g)
                else if (c.depth !== undefined && c.radius !== undefined && c.width > 20 && c.height > 20) out.push("card " + g)
                walk(c)
            }
        }
        walk(item)
        return out
    }
    function cardLayoutForTest() { return layoutForTest(details.contentItem, details.background) }
    function cancelMenuForTest() { cancelScopeMenu.openFor(cancelBtn) }
    property alias cancelScopeMenuForTest: cancelScopeMenu
    function confirmDeleteForTest() { root.deleteEvent(details.ev.id); details.close() }
    // ("<subject>#channel": the channel meeting of that title.)
    function pageForTest(subject, scope) {
        const ch = subject.endsWith("#channel"), t = ch ? subject.slice(0, -8) : subject
        const e = ch ? root.events.find(x => x.subject === t && !!x.channel_id) : eventBySubject(t)
        if (e) openPage(e, scope || "")
        return !!e
    }
    function respondForTest(response, series, note) { details.respond(response, series, note) }
    function monthDebug() { return { events: root.events.length, shown: root.shown.length, start: root.iso(root.start), days: root.days, weeks: root.monthWeeks, laid: monthArea.weeksLaid.map(w => w.bars.length), cellH: monthArea.cellH, rows: monthArea.rowsPerCell } }
    readonly property alias formForTest: formLoader.item
    property alias formLayerForTest: formLayer
    property alias detailsForTest: details
    property alias joinIdForTest: joinId
    property alias meetNowForTest: meetNowDialog
    property alias filterMenuForTest: filterMenu
    property alias moreMenuForTest: moreMenu
    property alias viewMenuForTest: viewMenu
    property alias dabChipsForTest: dabChips
    property alias saveViewForTest: saveViewDialog
    property alias charmPickerForTest: charmPicker
    property alias composeForTest: composeHost
    property alias copilotForTest: copilotHost
    /// --cal-narrow: the toolbar, the pane, the week shown and the tiles'
    /// lines, as Teams lays them out at this width (TASK-0407).
    function narrowStateForTest() {
        const r = it => { if (!it || !it.visible) return null; const p = it.mapToItem(root, 0, 0); return [Math.round(p.x), Math.round(it.width)] }
        const range = r(rangeBtn), viewB = r(viewButton)
        const tiles = [], bars = []
        for (let i = 0; i < eventRepeater.count; i++) {
            const t = eventRepeater.itemAt(i)
            if (t) tiles.push({ s: t.ev.subject, w: Math.round(t.width), h: Math.round(t.height), place: t.place, by: t.by, lines: t.lines ? [t.lines.subject, t.lines.location, t.lines.organizer, t.lines.organizerInline] : "one line" })
        }
        for (let i = 0; i < stripRepeater.count; i++) { const b = stripRepeater.itemAt(i); if (b) bars.push({ s: b.ev.subject, details: b.details }) }
        return JSON.stringify({ width: width, frameWidth: frameWidth, labels: toolbarLabels, paneOverlay: paneOverlay, paneInline: paneInline, overlayOpen: paneOverlayOpen,
            hidden: toolbarHidden, today: r(todayBtn), range: range, view: viewB, overlap: !!(range && viewB && range[0] + range[1] > viewB[0]),
            rows: [Math.round(leftRow.mapToItem(root, 0, 0).x + leftRow.width), Math.round(rightRow.mapToItem(root, 0, 0).x)],
            start: theme.fmtDate(start, "yyyy-MM-dd ddd"), weekRow: theme.fmtDate(sundayOf(start), "yyyy-MM-dd"), rangeLabel: rangeLabel,
            more: moreMenuItems.filter(x => !x.separator).map(x => x.label + (x.icon ? " [" + x.icon + "]" : "")), todayIcon: todayIcon, tiles: tiles, bars: bars })
    }
    function filterStateForTest() { return JSON.stringify({ inline: filterInline, applied: filterApplied, map: filterMap, shown: shown.length, events: events.length, timeScale: timeScale, hourHeight: hourHeight, numDays: numDays, days: days, views: savedViews.map(v => v.viewName + ":" + v.id), current: currentViewId, categories: categories.length, bar: bar.width }) }

    /// Alt+N: schedule a meeting.
    function newMeeting() { openForm(null, [], null) }
    /// The form with people (comma-separated mails) and times filled in (a
    /// suggested reply's meeting: the chat's members, the proposed times).
    function newMeetingWith(attendees, startIso, endIso) {
        const s = startIso ? new Date(startIso) : null
        const people = (attendees || "").split(/[,;]/).map(a => a.trim()).filter(a => a.indexOf("@") > 0).map(a => ({ address: a, name: a }))
        openForm(s && !isNaN(s) ? s : null, people, null)
        const e = endIso ? new Date(endIso) : null
        if (s && e && !isNaN(e) && e > s) form.setTimesForTest(s, e)
    }
    /// Schedule a meeting from a channel's header: the form with the channel.
    function newChannelMeeting(teamId, teamName, channelId, channelName) {
        openForm(null, [], { teamId: teamId, teamName: teamName, channelId: channelId, channelName: channelName })
    }
    /// An agent's meeting opened in the form (Teams' Edit on a Channel
    /// Agent's meeting: the scheduling form with its title, time, details
    /// and channel).
    function newAgentMeeting(channel, subject, startIso, minutes, body) {
        const s = startIso ? new Date(startIso) : null
        openForm(s && !isNaN(s) ? s : null, [], channel)
        if (s && !isNaN(s)) form.setTimesForTest(s, new Date(s.getTime() + (minutes || 30) * 60000))
        form.prefill(subject, body)
    }
    function openForm(at, people, channel) {
        needForm()
        formLayer.visible = true
        form.detail = ({})
        form.openNew(at, people, channel)
    }
    /// New ▸ Virtual appointment: the meeting form with Teams' Virtual
    /// appointment template (external guests, its options).
    function openVirtualAppointment() {
        needForm()
        formLayer.visible = true
        form.detail = ({})
        form.openVirtualAppointment(null)
    }
    function openNewMenuForTest() { newMenu.open() }
    function closeNewMenuForTest() { newMenu.close() }
    function liveEventDialogForTest() { return liveEventsRetiring }
    function newLiveEventForTest() { return newLiveEvent }
    /// The event page: yours to edit, or an invitation to answer.
    /// The event page; for your series' event, which events it edits
    /// ("occurrence", "following", "series"; the card's Edit menu).
    /// An event's card: Teams for personal use's own small card for a
    /// personal account.
    function peek(e, item) { if (backend.personalAccount && !e.free_busy) personalPeek.show(e, item); else details.show(e, item) }
    function openPage(e, scope) {
        // (someone's free/busy has no event to open)
        if (!e || e.free_busy || !e.id) return
        // A personal account's event page (Teams for personal use's).
        if (backend.personalAccount) {
            personalPage.detail = ({})
            personalPage.event = e
            personalLayer.visible = true
            calendarAction("detail", JSON.stringify({ id: e.id, calendar: e.calendar_id || "" }))
            return
        }
        const ev = withTeam(e)
        needForm()
        formLayer.visible = true
        form.detail = ({})
        form.openEvent(ev, !!ev.is_organizer, scope || "")
        calendarAction("detail", JSON.stringify({ id: ev.id, calendar: ev.calendar_id || "" }))
        // Outlook's form reads the rest from Outlook (GetCalendarEvent) and
        // a Teams meeting's options (Facilitator).
        if (ev.is_organizer && !ev.channel_id) {
            calendarAction("outlookEvent", JSON.stringify({ id: ev.id }))
            if (ev.join_url) calendarAction("eventOptions", JSON.stringify({ id: ev.id, joinUrl: ev.join_url }))
        }
    }
    /// A channel meeting's team and channel names, from the teams list.
    function withTeam(e) {
        if (!e || !e.channel_id) return e
        const ev = Object.assign({}, e)
        for (const t of root.teams || []) {
            const c = (t.channels || []).find(c => c.id === e.channel_id)
            if (c) { ev.team_id = t.id; ev.team_name = t.name; ev.channel_name = c.name; break }
        }
        return ev
    }
    /// backend.calendarActionDone.
    property string mtTimeZone: ""
    function actionDone(op, result, error) {
        const r = result ? JSON.parse(result) : {}
        if (op === "detail" && !error && personalLayer.visible && personalPage && personalPage.event && r.id === personalPage.event.id) personalPage.detail = r
        // (A personal account's answer, saved: the open page's RSVP names it;
        // a failed one leaves the page as it was.)
        if (op === "respond" && root.personalAnswer) {
            const a = root.personalAnswer
            root.personalAnswer = null
            if (!error && a.response && personalLayer.visible && personalPage && personalPage.event && personalPage.event.id === a.id && !personalPage.editing)
                personalPage.event = Object.assign({}, personalPage.event, { response: a.response })
            // (and the card, still open on Accept and Tentative)
            if (!error && a.response && personalPeek.visible && personalPeek.ev.id === a.id)
                personalPeek.ev = Object.assign({}, personalPeek.ev, { response: a.response })
        }
        if (op === "detail" && !error && formLayer.visible && form && form.event && r.id === form.event.id) {
            // A team calendar's meeting invites the team itself: Teams'
            // page tracks the people.
            const team = String(form.event.group_address || "").toLowerCase()
            if (team) r.attendees = (r.attendees || []).filter(a => String(a.address || "").toLowerCase() !== team)
            form.detail = r
            // (A team calendar's meeting is listed without its all-day flag:
            // an all-day one becomes one, on its own dates.)
            if (form.mode === "edit" && r.is_all_day && !form.event.is_all_day) {
                const floating = t => String(t || "").replace(/(\.\d+)?Z$/, "")
                form.markAllDay(floating(form.event.start_utc), floating(form.event.end_utc))
            }
            // (A team calendar's meeting is listed without its Show as:
            // the event's, as Teams' page shows it, e.g. "Show as: Free".)
            if (form.teamCalendarEvent && r.show_as && !form.dirty) form.takeShowAs(r.show_as)
            // (Your channel meeting from its team's calendar opened without
            // its people: the detail's, so Send update keeps them.)
            if (!(form.event.attendees || []).length) form.takeAttendees(r.attendees)
        }
        else if (op === "outlookEvent") { if (!error && form && form.event && r.id === form.event.id) form.outlookInfo = r }
        else if (personalLayer.visible && personalPage && (op === "personalMeetingOptions" || op === "setPersonalMeetingOptions")) personalPage.actionDone(op, r, error)
        else if (["findTimes", "attachFile", "deleteAttachment", "attachmentFile", "eventOptions", "setEventOptions", "eventFacilitator",
                  "personalMeetingOptions", "setPersonalMeetingOptions",
                  "uploadShare", "shareLink", "graphics", "graphicsThemes", "graphicsFile", "emailReminders", "newCategory",
                  "driveFolders", "createFolder", "editorOptions", "setEditorOptions"].indexOf(op) >= 0) {
            if (form) form.actionDone(op, r, error)
            if (op === "newCategory" && !error) loadPrefs()
        }
        else if (op === "prefs" && !error) applyPrefs(r)
        else if (op === "calendars" && !error) {
            calendarList = r.calendars || []
            let sel = otherSelected.filter(id => calendarList.some(c => c.id === id))
            // Calendars just added in Outlook's Add calendar come in ticked.
            if (addingCalendar) {
                addingCalendar = false
                sel = sel.concat(calendarList.filter(c => !c.is_default && calendarIdsBefore.indexOf(c.id) < 0).map(c => c.id))
                calendarLocal.selectedCalendars = JSON.stringify(sel)
            }
            otherSelected = sel
            loadExtraEvents()
        }
        else if (op === "calendars") addingCalendar = false
        else if (op === "calendarEvents" && !error) { if (r.start === rangeStartIso) extraEvents = r.events || [] }
        else if (op === "saveView" && !error && r.view) {
            const v = r.view, list = savedViews.filter(x => x.id !== v.id)
            const i = savedViews.findIndex(x => x.id === v.id)
            if (i >= 0) list.splice(i, 0, v); else list.push(v)
            savedViews = list
            currentViewId = v.id
        }
        else if (op === "deleteView" && !error) { savedViews = savedViews.filter(x => x.id !== r.id); if (currentViewId === r.id) currentViewId = "" }
        else if (op === "propose" && !error) details.close()
        else if (op === "meetingTabs" && !error) { if (form && r.home === form.tabHome) form.addedTabs = r.tabs || [] }
        else if (op === "availability" && !error) { if (form) form.freeBusy = r.freeBusy || {}; if (r.timeZone) mtTimeZone = r.timeZone }
        else if ((op === "schedule" || op === "update" || op === "cancel" || op === "addToMyCalendar") && !error) formLayer.visible = false
        else if (op === "joinById" && !error && r.joinUrl) root.joinMeeting(r.joinUrl, r.subject || qsTr("Meeting"))
        else if (op === "meetNow" && !error && r.joinUrl) {
            if (meetNowDialog.linkOnly) { meetNowDialog.link = r.joinUrl } else { meetNowDialog.close(); root.startMeetNow(r.joinUrl, r.subject || qsTr("Meeting")) }
        }
    }

    // ── dates ───────────────────────────────────────────────────────────
    function sundayOf(d) {
        const m = new Date(d.getFullYear(), d.getMonth(), d.getDate())
        m.setDate(m.getDate() - m.getDay())
        return m
    }
    function startFor(d) {
        const day = new Date(d.getFullYear(), d.getMonth(), d.getDate())
        if (view === "month") { focusMonth = new Date(day.getFullYear(), day.getMonth(), 1); return sundayOf(focusMonth) }
        // Work week: the work days of the Sunday-first week holding the
        // day, so a Sunday opens on the coming week (Outlook's WorkWeek
        // range; Teams, 2026-11-29).
        return view === "day" ? day : view === "week" ? sundayOf(day) : CalLayout.workWeekStart(day, 0)
    }
    function dayAt(i) { const d = new Date(start); d.setDate(d.getDate() + i); return d }
    function shift(n) {
        if (view === "month") { const m = new Date(focusMonth.getFullYear(), focusMonth.getMonth() + n, 1); start = startFor(m); return }
        const d = new Date(start); d.setDate(d.getDate() + n * (view === "day" ? numDays : 7)); start = d
    }
    function sameDay(a, b) { return a.toDateString() === b.toDateString() }
    function midnight(d) { return new Date(d.getFullYear(), d.getMonth(), d.getDate()) }
    /// The first of the month the view is on (Month's own month, not the
    /// week before it its grid starts on).
    function viewMonth() { const d = monthView ? focusMonth : start; return new Date(d.getFullYear(), d.getMonth(), 1) }
    function iso(d) { return d.toISOString().replace(/\.\d+Z$/, "Z") }
    /// Local time with its offset, as Teams' form sends times.
    function isoLocal(d) {
        const p = n => (n < 10 ? "0" : "") + n
        const off = -d.getTimezoneOffset(), sign = off >= 0 ? "+" : "-", a = Math.abs(off)
        return d.getFullYear() + "-" + p(d.getMonth() + 1) + "-" + p(d.getDate()) + "T" + p(d.getHours()) + ":" + p(d.getMinutes()) + ":00" + sign + p(Math.floor(a / 60)) + ":" + p(a % 60)
    }
    // The range shown, from the view itself: a handler can run before the
    // `days` binding catches up with a view change (Month asked for one
    // day after Day). Coalesced, so a view and date change ask once.
    function spanDays() {
        if (view === "day") return numDays
        if (view === "week") return 7
        if (view !== "month") return 5
        const f = new Date(focusMonth.getFullYear(), focusMonth.getMonth(), 1)
        return 7 * Math.ceil((f.getDay() + new Date(f.getFullYear(), f.getMonth() + 1, 0).getDate()) / 7)
    }
    function emitRange() { Qt.callLater(emitRangeNow) }
    function emitRangeNow() {
        const end = new Date(start); end.setDate(end.getDate() + spanDays())
        rangeStartIso = iso(start); rangeEndIso = iso(end)
        rangeChanged(iso(start), iso(end))
        loadExtraEvents()
    }
    onStartChanged: { emitRange(); scrollToWorkingHours() }
    // ── where the grid opens (Outlook's useScrollToWorkingHours, read from
    // Teams' hosted calendar 2026-11-27) ─────────────────────────────────
    /// Your working hours (Graph mailboxSettings.workingHours: days, and
    /// the start and end as "HH:MM:SS").
    property var workingHours: ({})
    /// The minute of the day the grid opens at: now when today is shown,
    /// else the start of the first shown day's working hours, else 9 AM
    /// (Outlook's default).
    function scrollMinutes() {
        const n = new Date()
        for (let i = 0; i < spanDays(); i++) if (sameDay(dayAt(i), n)) return n.getHours() * 60 + n.getMinutes()
        const names = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"]
        const wh = workingHours || {}
        const at = (wh.start || "").split(":").map(Number)
        if ((wh.days || []).length && at.length >= 2 && !isNaN(at[0]))
            for (let i = 0; i < spanDays(); i++) if (wh.days.indexOf(names[dayAt(i).getDay()]) >= 0) return at[0] * 60 + at[1]
        return 540
    }
    /// Teams scrolls the grid there, 10 minutes up (scrollTopAdjustment),
    /// whenever the calendar opens, the dates change or Today is pressed.
    property bool scrolledOnce: false
    function scrollToWorkingHours() {
        if (monthView || !grid || grid.height <= 0) return
        const y = Math.floor((scrollMinutes() - 10) / 1440 * grid.contentHeight)
        grid.contentY = Math.max(0, Math.min(grid.contentHeight - grid.height, y))
        scrolledOnce = true
    }
    onVisibleChanged: if (visible) Qt.callLater(scrollToWorkingHours)
    function gridScrollForTest() { return { contentY: grid.contentY, hourHeight: hourHeight, minutes: scrollMinutes(), height: grid.height } }
    // Leaving Month: the week of today when it's in the month shown, else
    // of the month's first day.
    property string prevView: view
    onViewChanged: {
        const fromMonth = prevView === "month"
        prevView = view
        const n = new Date()
        const anchor = view === "month" ? start
            : fromMonth ? (n.getMonth() === focusMonth.getMonth() && n.getFullYear() === focusMonth.getFullYear() ? n : focusMonth)
            : view === "day" && todayIndex >= 0 ? n : start
        start = startFor(anchor)
        emitRange()
        Qt.callLater(scrollToWorkingHours)
    }
    onNumDaysChanged: Qt.callLater(scrollToWorkingHours)
    Component.onCompleted: { emitRange(); loadPrefs() }
    function loadPrefs() {
        calendarAction("prefs", "{}"); calendarAction("calendars", "{}")
        try { otherSelected = JSON.parse(calendarLocal.selectedCalendars || "[]") } catch (e) { otherSelected = [] }
    }
    readonly property string rangeLabel: {
        if (monthView) return theme.fmtDate(focusMonth, "MMMM yyyy")
        const a = start, b = dayAt(days - 1)
        if (days === 1) return theme.fmtDate(a, "MMMM d, yyyy")
        if (a.getMonth() === b.getMonth()) return theme.fmtDate(a, "MMMM d") + "–" + b.getDate() + ", " + b.getFullYear()
        if (a.getFullYear() === b.getFullYear()) return theme.fmtDate(a, "MMMM d") + " – " + theme.fmtDate(b, "MMMM d, yyyy")
        return theme.fmtDate(a, "MMMM d, yyyy") + " – " + theme.fmtDate(b, "MMMM d, yyyy")
    }

    // ── events laid out ─────────────────────────────────────────────────
    // (An all-day event's dates are its own days, whatever offset they
    // carry; local_date.mjs.)
    function evStart(e) { return e.is_all_day ? LocalDate.allDayDate(e.start_utc) : new Date(e.start_utc) }
    function evEnd(e) { return e.is_all_day ? LocalDate.allDayDate(e.end_utc) : new Date(e.end_utc) }
    /// Teams' rule for the all-day strip: all-day events, and events over
    /// several days that run a full day or start or end at midnight.
    function inStrip(e) {
        if (e.is_all_day) return true
        const s = evStart(e), en = evEnd(e)
        if (sameDay(s, new Date(en - 1))) return false
        return LocalDate.fullDayOrMore(s, en) || (s.getHours() === 0 && s.getMinutes() === 0) || (en.getHours() === 0 && en.getMinutes() === 0)
    }
    readonly property var shown: (showCalendar ? events : []).concat(extraEvents.filter(e => otherSelected.indexOf(e.calendar_id) >= 0))
        .filter(e => (!e.is_cancelled || e.is_organizer === false) && passesFilters(e))
    // One day's timed pieces in side-by-side lanes (Teams: earlier first,
    // then shorter).
    function layDay(list0, d0, d1) {
        const list = []
        for (const e of list0) {
            if (inStrip(e)) continue
            const s = evStart(e), en = evEnd(e)
            if (en <= d0 || s >= d1) continue
            // (By the wall clock: 10:00 is 600 on a DST day too.)
            const span = LocalDate.spanOfDay(s, en, d0), a = span[0], b = span[1]
            list.push({ ev: e, s: a, e: Math.max(b, a + 15), lane: 0, lanes: 1 })
        }
        list.sort((x, y) => x.s - y.s || x.e - y.e)
        let cluster = [], laneEnds = [], clusterEnd = -1
        const close = () => { for (const p of cluster) p.lanes = laneEnds.length; cluster = []; laneEnds = [] }
        for (const p of list) {
            if (p.s >= clusterEnd) { close(); clusterEnd = -1 }
            let lane = laneEnds.findIndex(t => t <= p.s)
            if (lane < 0) { lane = laneEnds.length; laneEnds.push(p.e) } else laneEnds[lane] = p.e
            p.lane = lane
            cluster.push(p)
            clusterEnd = Math.max(clusterEnd, p.e)
        }
        close()
        return list
    }
    /// Split view: per calendar, per day, its pieces.
    readonly property var splitPieces: {
        const out = []
        if (!splitActive) return out
        for (let k = 0; k < splitCalendars.length; k++) {
            const id = splitCalendars[k].id
            const mine = shown.filter(e => (e.calendar_id || "") === id)
            for (let i = 0; i < days; i++) for (const p of layDay(mine, dayAt(i), dayAt(i + 1))) out.push(Object.assign({ col: k * days + i }, p))
        }
        return out
    }
    /// Timed pieces per day column: [{ev, s, e (minutes), lane, lanes}].
    readonly property var dayPieces: {
        const out = []
        if (monthView) return out
        for (let i = 0; i < days; i++) out.push(layDay(shown, dayAt(i), dayAt(i + 1)))
        return out
    }
    /// The all-day strip's bars: [{ev, c0, c1, row}].
    readonly property var stripBars: {
        const bars = []
        if (monthView) return bars
        const rows = []
        const list = shown.filter(inStrip).sort((a, b) => evStart(a) - evStart(b) || evEnd(b) - evEnd(a))
        for (const e of list) {
            const s = evStart(e), en = evEnd(e)
            // (Calendar days, not 24-hour ones: a DST week has a 23- or
            // 25-hour day.)
            const c0 = Math.max(0, LocalDate.dayIndex(start, s))
            const c1 = Math.min(days - 1, LocalDate.dayIndex(start, new Date(en - 1)))
            if (c1 < 0 || c0 > days - 1) continue
            let row = rows.findIndex(r => r < c0)
            if (row < 0) { row = rows.length; rows.push(c1) } else rows[row] = c1
            bars.push({ ev: e, c0: c0, c1: c1, row: row })
        }
        return bars
    }
    readonly property int stripRows: stripBars.reduce((m, b) => Math.max(m, b.row + 1), 0)
    readonly property real stripHeight: Math.max(42, stripRows * 21 + 4)
    /// A day under an all-day event that keeps you busy.
    function busyDay(i) { return stripBars.some(b => b.c0 <= i && b.c1 >= i && (b.ev.show_as === "busy" || b.ev.show_as === "oof")) }
    function pastDay(i) { return midnight(dayAt(i)) < midnight(now) && todayIndex >= 0 }
    readonly property int todayIndex: { for (let i = 0; i < days; i++) if (sameDay(dayAt(i), now)) return i; return -1 }
    /// Teams' calendar lays out wide above 1550 px (its hosted calendar's
    /// width): full day names and the week focused on today.
    readonly property bool wideLayout: root.width > 1550
    /// Column widths, as Teams: equal, except in the wide layout for the week
    /// holding today, where today takes 1.5 and tomorrow 1.3 of an equal
    /// share and the other days split the rest, a past day getting two
    /// thirds of a later one. Side-by-side events never widen a day.
    readonly property var colWidths: {
        const W = Math.max(0, gridArea.width - gutter), n = days
        if (monthView) return []
        // Split view: each calendar's block of days, a day at least 100 px,
        // scrolling sideways when they don't fit.
        if (splitActive) return Array(nCols).fill(Math.max(100, W / nCols))
        if (n === 1 || todayIndex < 0 || !wideLayout) return Array(n).fill(W / n)
        const u = W / n, w = Array(n).fill(0), t = todayIndex, tm = t + 1 < n ? t + 1 : -1
        w[t] = 1.5 * u
        let left = W - w[t], weights = 0
        if (tm >= 0) { w[tm] = 1.3 * u; left -= w[tm] }
        const weight = i => i < t ? 2 : 3
        for (let i = 0; i < n; i++) if (i !== t && i !== tm) weights += weight(i)
        for (let i = 0; i < n; i++) if (i !== t && i !== tm) w[i] = weights > 0 ? Math.max(0, left) * weight(i) / weights : 0
        return w
    }
    /// Columns: the days, or in Split view each calendar's days in turn.
    readonly property int nCols: splitActive ? splitCalendars.length * days : days
    function dayOfCol(c) { return splitActive ? c % days : c }
    readonly property real splitHead: splitActive ? 56.67 : 0
    readonly property real gridWidth: gutter + colWidths.reduce((a, b) => a + b, 0)
    readonly property var splitStripBars: splitActive
        ? stripBars.map(b => { const k = Math.max(0, splitCalendars.findIndex(c => c.id === (b.ev.calendar_id || ""))); return Object.assign({}, b, { c0: b.c0 + k * days, c1: b.c1 + k * days }) })
        : stripBars
    function colX(i) { let x = gutter; for (let k = 0; k < i; k++) x += colWidths[k] || 0; return x }
    function colW(i) { return colWidths[i] || 0 }

    // The hosted calendar's palette, light and dark (Teams' Outlook calendar
    // frame, measured on winpc 2026-11-23 with Teams in Light and Dark):
    // the toolbar, days and month cells on neutralPrimarySurface, past days
    // and the hours outside the working day on neutralLighterAlt, the side
    // pane #FFFFFF/#0F0F0F, hour, header and month lines neutralTertiaryAlt,
    // the time scale's dashed lines #EBEBEB/#141414, the mini month's
    // shown range colorBrandBackground2Hover. High contrast (measured
    // 2026-11-23) is Teams' "contrast" palette for the frame: days and
    // past days #000000, lines #5C5C5C, dashes #141414; the mini month
    // keeps dark's range #383966 and a #4F52B2 today.
    readonly property color calDay: theme.pick("#FFFFFF", "#292929", "#000000")
    readonly property color calOff: theme.pick("#FAFAFA", "#242424", "#000000")
    readonly property color calLine: theme.pick("#D1D1D1", "#5C5C5C", "#5C5C5C")
    readonly property color calDash: theme.pick("#EBEBEB", "#141414", "#141414")
    // A dashed line's tile: 3 px of the colour, then 3 px gap.
    function dashTile(c) {
        return "data:image/svg+xml;utf8," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="6" height="1"><rect width="3" height="1" fill="' + c.toString() + '"/></svg>')
    }
    readonly property color calPane: theme.pick("#FFFFFF", "#0F0F0F", "#000000")
    readonly property color calRange: theme.pick("#DCE0FA", "#383966", "#383966")
    /// The peek card's lines and edge (neutralLight; #5C5C5C in high
    /// contrast) and outlined buttons' edges.
    readonly property color cardLine: theme.pick("#F0F0F0", "#141414", "#5C5C5C")
    readonly property color cardEdge: theme.pick("#D1D1D1", "#666666", "#FFFFFF")
    readonly property color calLink: theme.pick("#4F52B2", "#7F85F5", "#7F85F5")
    /// A day under an all-day busy event: the calendar colour at 10 % over
    /// the day, its hours outside the working day and its header (measured
    /// 2026-11-23: light #EEEFF9 and #EAEBF5, dark #32323E and #2D2D39,
    /// high contrast #1A1800).
    function dayFill(busy, under) { return busy ? tint(calPrimary, under) : under }

    // ── Event colours, as Outlook's hosted calendar works them out (its
    // bundle: the calendar's colour scheme, the tile fill, edge and text,
    // and the show-as bar). The default calendar's colour is the theme's
    // themePrimary (#5B5FC7, dark #7F85F5); its shades come from Fluent's
    // shade generator, which in dark darkens where light lightens. Measured
    // on winpc 2026-11-23: light busy #C7C9EE, past busy #E1E1F6 with
    // #555555 text and a #C7C9EE bar; dark past busy #26284A with #A5A5A5
    // text and a #4C5093 bar; canceled #FFFFFF/#292929 at 75 %. High
    // contrast works the same way as dark with Teams' contrast themePrimary
    // #FFF200 on #000000 days (measured 2026-11-23: busy #999100 and free,
    // tentative and ended #4D4900 at 90 %, text #000000 / #E6E6E6, Month
    // #FFFFFF, ended #BEBEBE; bars #FFF200 at 90 %).
    readonly property color calPrimary: theme.pick("#5B5FC7", "#7F85F5", "#FFF200")
    /// Away (show as Out of office): the palette's freeBusyAwayColor.
    readonly property color awayColor: theme.pick("#B4009E", "#F500D8", "#F500D8")
    /// [calLighterAlt, calLighter, calLight, calTertiary, calSecondary].
    readonly property var calShades: [1, 2, 3, 4, 5].map(k => shadeOf(calPrimary, k, theme.dark))
    function shadeOf(base, k, dark) {
        const S = [.96, .84, .7, .4, .12], U = [.1, .24, .44]
        const L = [.88, .77, .66, .55, .44, .33, .22, .11], D = [.11, .22, .33, .44, .55, .66, .77, .88]
        const c = Qt.color(base), i = k - 1, l = c.hslLightness
        let h = Math.max(0, c.hsvHue), sat = c.hsvSaturation, v = c.hsvValue
        const lighten = t => { sat = sat - sat * t; v = v + (1 - v) * t }
        const darken = t => { v = v - v * t }
        const up = dark ? darken : lighten, down = dark ? lighten : darken
        if (l > .94) down(D[i])
        else if (l < .2) up(L[i])
        else if (i < S.length) up(S[i])
        else down(U[i - S.length])
        return Qt.hsva(h, Math.max(0, Math.min(1, sat)), Math.max(0, Math.min(1, v)), 1)
    }
    function shade(name) { return calShades[["lighterAlt", "lighter", "light", "tertiary", "secondary"].indexOf(name)] }
    function alpha(c, a) { const q = Qt.color(c); return Qt.rgba(q.r, q.g, q.b, a) }
    /// `top` at 10 % opacity over the opaque `under`, as the hosted
    /// calendar's layer composites it (alpha 26/255, rounded).
    function tint(top, under) {
        const t = Qt.color(top), u = Qt.color(under), a = 26 / 255, f = (x, y) => Math.round(255 * (y + a * (x - y))) / 255
        return Qt.rgba(f(t.r, u.r), f(t.g, u.g), f(t.b, u.b), 1)
    }
    /// `top` at `a` over the opaque `under`, as the bundle composites (floored).
    function over(top, a, under) {
        const t = Qt.color(top), u = Qt.color(under), f = (x, y) => Math.floor(a * x * 255 + (1 - a) * y * 255) / 255
        return Qt.rgba(f(t.r, u.r), f(t.g, u.g), f(t.b, u.b), 1)
    }
    function luminance(c) {
        const f = x => x <= 0.03928 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4)
        return 0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b)
    }
    function contrast(a, b) { const x = luminance(a), y = luminance(b); return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05) }
    /// Text on a tile: the grey nearest the fill (in steps of 5 from black
    /// or white) that keeps `target` contrast.
    function greyOn(bg, target) {
        const b = Qt.color(bg), grey = n => Qt.rgba(n / 255, n / 255, n / 255, 1)
        const darkText = contrast(b, grey(255)) < contrast(b, grey(0))
        let n = darkText ? 0 : 255
        for (let d = 0; d < 51; d++) {
            const e = darkText ? n + 5 : n - 5
            if (contrast(grey(e), b) < target) break
            n = e
        }
        return grey(n)
    }

    // How an event's left bar and fill look for its show-as and your answer.
    function isTentative(e) { return e.show_as === "tentative" || (!e.is_organizer && (e.response === "notResponded" || e.response === "none" || e.response === "tentativelyAccepted")) }
    /// Teams dims events that have ended (the calendar's "dim past events").
    function isPast(e) { return !!e.end_utc && evEnd(e) <= now }
    function isCanceled(e) { return !!e.is_cancelled || e.response === "declined" }
    function fillOf(e) {
        if (!e) return "transparent"
        if (isCanceled(e)) return alpha(calDay, .75)
        const past = isPast(e), d = theme.dark
        const light = isTentative(e) || e.show_as === "free" || e.show_as === "tentative" || e.show_as === "workingElsewhere"
        return alpha(light ? shade(d ? (past ? "lighter" : "light") : (past ? "lighterAlt" : "lighter"))
                           : shade(d ? (past ? "light" : "tertiary") : (past ? "lighter" : "light")), .9)
    }
    /// The tile text: grey with 8:1 contrast on the fill (11:1 in Month),
    /// 5.5:1 once past, 6:1 when canceled.
    function textOf(e, month) {
        if (!e) return theme.text
        const f = Qt.color(fillOf(e))
        return greyOn(over(f, f.a, calDay), isPast(e) ? 5.5 : isCanceled(e) ? 6 : month ? 11 : 8)
    }
    /// A canceled event's tile edge (top, right and bottom).
    function edgeOf(e) {
        if (!e) return "transparent"
        const d = theme.dark
        return alpha(isPast(e) ? shade(d ? "tertiary" : "light") : shade(d ? "secondary" : "tertiary"), .9)
    }
    /// The show-as bar: the calendar colour, dimmed once past; a free
    /// event's edge calLight once past, a canceled one's its tile edge.
    function barOf(e) {
        if (!e) return calPrimary
        if (isCanceled(e)) return edgeOf(e)
        if (e.show_as === "oof") { const a = awayColor; return alpha(isPast(e) ? shadeOf(a, theme.dark ? 4 : 3, theme.dark) : a, .9) }
        if (e.show_as === "free") return alpha(isPast(e) ? shade("light") : calPrimary, .9)
        return alpha(isPast(e) ? shade(theme.dark ? "tertiary" : "light") : calPrimary, .9)
    }
    function joinable(e) { return !!e.join_url && now >= new Date(evStart(e) - 5 * 60000) && now < evEnd(e) }
    /// Meetings whose call is going on (the join bar's list, and yours).
    readonly property var liveThreads: (backend.liveMeetingsJson ? JSON.parse(backend.liveMeetingsJson) : []).map(m => (m.threadId || "").toLowerCase())
        .concat(backend.callState !== "" && backend.callThreadId ? [backend.callThreadId.toLowerCase()] : [])
    function isLive(e) {
        if (!e.join_url || !liveThreads.length) return false
        let u = e.join_url
        try { u = decodeURIComponent(u) } catch (err) {}
        u = u.toLowerCase()
        return liveThreads.some(t => t && u.indexOf(t) >= 0)
    }

    Rectangle { anchors.fill: parent; color: root.calDay }

    // ── side pane: title, month, calendars ──────────────────────────────
    // Teams' calendar pane (its hosted calendar's left pane, measured in
    // Teams desktop on winpc and Teams web as ost-test1 2026-11-27, at 1x;
    // desktop's pane is 234 wide with no scrollbar gutter): it all
    // scrolls; the mini month (header 75 down: the Date selector chevron
    // 16 in, the month 14/600 at 54, previous/next arrows at 164 and 192;
    // day names at 107, 28 px days from 24 in at 127), and under it a
    // chevron between two lines that shows one or two months
    // (calendar_minimonthcount); Add calendar (36 tall, its icon 16 in,
    // the text at 52, themeDark); then
    // each group (36 px header: its chevron 17 in, a group checkbox at 37,
    // the name at 63 in 14/600) with its calendars (36 px rows 37 apart:
    // the checkbox in the calendar's colour at 41, the name at 69), 12
    // more between groups; Show all / Show selected (its text at 48).
    // Outlook's Teams palette for the pane: neutralDark text, neutralPrimary
    // and neutralSecondary lines, themeDark links.
    readonly property color paneText: theme.pick("#424242", "#D6D6D6", "#FFFFFF")
    readonly property color paneLine: theme.pick("#616161", "#ADADAD", "#FFFFFF")
    readonly property color paneLineSoft: theme.pick("#8A8A8A", "#8A8A8A", "#FFFFFF")
    readonly property color paneLink: theme.pick("#444791", "#AAB1FA", "#1AEBFF")
    /// The mini month: open (the Date selector chevron) and how many months.
    property bool monthOpen: true
    property int miniMonths: 1
    function setMiniMonths(n) {
        miniMonths = n
        calendarAction("setMiniMonths", JSON.stringify({ count: n }))
    }
    /// The pane's groups in Outlook's order, each with its calendars (yours
    /// first: Calendar is the default one).
    readonly property var paneGroups: {
        const out = [], byId = {}
        const add = (key, kind, name) => { if (!byId[key]) { byId[key] = { key: key, kind: kind, name: name, calendars: [] }; out.push(byId[key]) } return byId[key] }
        add("mine", "mine", "")
        // (Calendar is there before the list has loaded.)
        if (!calendarList.some(c => c.is_default)) byId.mine.calendars.push({ id: "", name: "", is_default: true })
        for (const c of calendarList) {
            const kind = c.section_kind || (c.section === "Groups" ? "groups" : "mine")
            const g = kind === "mine" ? byId.mine : add(c.group_id || kind, kind, c.section || "")
            g.calendars.push(c)
        }
        return out
    }
    function groupLabel(g) {
        return g.kind === "mine" ? qsTr("My calendars") : g.kind === "other" ? qsTr("Other calendars")
            : g.kind === "people" ? qsTr("People's calendars") : g.kind === "groups" ? qsTr("Groups") : g.name
    }
    /// A calendar's tick: the default one is Calendar (showCalendar).
    function calendarOn(c) { return c.is_default ? showCalendar : otherSelected.indexOf(c.id) >= 0 }
    function toggleOne(c) { if (c.is_default) showCalendar = !showCalendar; else toggleCalendar(c.id) }
    /// A group's checkbox: 2 all ticked, 1 some, 0 none.
    function paneGroupState(g) {
        const n = g.calendars.filter(c => calendarOn(c)).length
        return n === 0 ? 0 : n === g.calendars.length ? 2 : 1
    }
    /// Teams' group checkbox: all ticked unticks them, otherwise ticks all.
    function togglePaneGroup(g) {
        const on = paneGroupState(g) !== 2
        const l = otherSelected.slice()
        for (const c of g.calendars) {
            if (c.is_default) { showCalendar = on; continue }
            const i = l.indexOf(c.id)
            if (on && i < 0) l.push(c.id)
            else if (!on && i >= 0) l.splice(i, 1)
        }
        otherSelected = l
        calendarLocal.selectedCalendars = JSON.stringify(l)
        loadExtraEvents()
    }
    property var closedGroups: ({})
    function toggleGroupOpen(key) { const m = Object.assign({}, closedGroups); m[key] = !m[key]; closedGroups = m }
    // Narrow, the pane opens over the calendar (Outlook's left nav overlay,
    // a Fabric panel): 256 wide under the toolbar, its shadow, and the rest
    // under a 40 % black scrim that closes it.
    Rectangle {
        id: paneScrim
        visible: root.paneOverlay && root.paneOverlayOpen
        anchors.fill: parent
        z: 9
        color: theme.hc("#66000000", "#99000000")
        MouseArea { anchors.fill: parent; onClicked: root.paneOverlayOpen = false }
        // Esc closes it too (Fabric's panel).
        Shortcut { sequence: "Escape"; enabled: paneScrim.visible; onActivated: root.paneOverlayOpen = false }
    }
    FluentSurface {
        visible: paneScrim.visible
        x: 0; y: pane.y; width: pane.width; height: pane.height
        z: 9
        depth: 64; radius: 0
        color: root.calPane
    }
    Rectangle {
        id: pane
        visible: root.paneInline || paneScrim.visible
        y: paneScrim.visible ? bar.height - 1 : 0
        z: paneScrim.visible ? 10 : 0
        width: !visible ? 0 : paneScrim.visible ? 256 : 235; height: parent.height - y
        color: root.calPane
        Rectangle { anchors.right: parent.right; width: 1; height: parent.height; color: root.calLine; z: 2 }
        Flickable {
            id: paneFlick
            anchors.fill: parent; anchors.rightMargin: 1
            contentHeight: paneCol.y + paneCol.height + 16
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            Text { x: 16; y: 19; text: qsTr("Calendar"); font.family: theme.font; font.pixelSize: 18; font.weight: Font.Bold; color: theme.text }
            Item {
                id: month
                x: 0; y: 63; width: 234
                height: !root.monthOpen ? 44 : toggleRow.y + toggleRow.height
                // The month the view is on; its arrows page on from there, and
                // the calendar's own moves bring it back (an assignment ends a
                // binding, so it follows the view by these handlers).
                property date shown: root.viewMonth()
                Connections {
                    target: root
                    function onStartChanged() { month.shown = root.viewMonth() }
                    function onFocusMonthChanged() { month.shown = root.viewMonth() }
                }
                readonly property date second: new Date(shown.getFullYear(), shown.getMonth() + 1, 1)
                // Date selector: the month's chevron (collapses the grid).
                PaneButton {
                    id: dateSelector
                    x: 16; y: 12; width: 32; height: 28
                    icon: root.monthOpen ? "chevron-down-16" : "chevron-right-16"; iconSize: 14
                    onClicked: root.monthOpen = !root.monthOpen
                    Accessible.name: qsTr("Date selector")
                    Accessible.description: root.monthOpen ? qsTr("Expanded") : qsTr("Collapsed")
                }
                Text {
                    x: 54; y: 12; height: 28; verticalAlignment: Text.AlignVCenter
                    textFormat: Text.PlainText
                    text: theme.fmtDate(month.shown, "MMMM yyyy")
                    font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold; color: root.paneText
                    Accessible.role: Accessible.StaticText
                    Accessible.name: qsTr("%1, select to change the month").arg(text)
                }
                PaneButton {
                    x: 164; y: 12; width: 28; height: 28
                    icon: "arrow-up-12"; iconSize: 12
                    onClicked: { const d = new Date(month.shown); d.setMonth(d.getMonth() - 1); month.shown = d }
                    Accessible.name: qsTr("Go to previous month %1").arg(theme.fmtDate(new Date(month.shown.getFullYear(), month.shown.getMonth() - 1, 1), "MMMM"))
                }
                PaneButton {
                    x: 192; y: 12; width: 28; height: 28
                    icon: "arrow-down-12"; iconSize: 12
                    onClicked: { const d = new Date(month.shown); d.setMonth(d.getMonth() + 1); month.shown = d }
                    Accessible.name: qsTr("Go to next month %1").arg(theme.fmtDate(new Date(month.shown.getFullYear(), month.shown.getMonth() + 1, 1), "MMMM"))
                }
                // Collapsed: a neutralSecondary line under the header.
                Rectangle { visible: !root.monthOpen; x: 16; y: 43; width: 202; height: 1; color: root.paneLineSoft }
                MonthGrid {
                    id: firstMonth
                    visible: root.monthOpen
                    y: 44; monthStart: month.shown
                    // Two months: the first ends with its own last day.
                    trailing: root.miniMonths === 1
                }
                Text {
                    id: secondTitle
                    visible: root.monthOpen && root.miniMonths === 2
                    x: 34; y: firstMonth.y + firstMonth.height + 4; height: 28; verticalAlignment: Text.AlignVCenter
                    textFormat: Text.PlainText
                    text: theme.fmtDate(month.second, "MMMM yyyy")
                    font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold; color: root.paneText
                }
                MonthGrid {
                    id: secondMonth
                    visible: secondTitle.visible
                    y: secondTitle.y + 32; monthStart: month.second
                    leading: false
                }
                // One or two months: a chevron between two neutralPrimary lines.
                Item {
                    id: toggleRow
                    visible: root.monthOpen
                    y: (secondMonth.visible ? secondMonth.y + secondMonth.height : firstMonth.y + firstMonth.height) + 6
                    width: 234; height: 20
                    Rectangle { y: 10; width: 101; height: 1; color: root.paneLine }
                    Rectangle { x: 133; y: 10; width: 101; height: 1; color: root.paneLine }
                    PaneButton {
                        x: 101; width: 32; height: 20
                        icon: root.miniMonths === 2 ? "chevron-up-16" : "chevron-down-16"; iconSize: 14
                        iconColor: root.paneLine
                        onClicked: root.setMiniMonths(root.miniMonths === 2 ? 1 : 2)
                        Accessible.name: root.miniMonths === 2 ? qsTr("Collapse mini-month Calendar") : qsTr("Expand mini-month Calendar")
                    }
                }
            }
            Column {
                id: paneCol
                x: 0; y: month.y + month.height
                width: 234
                // Add calendar: Outlook's own Add calendar page, as Teams opens it.
                PaneRow {
                    icon: "calendar-add-20"; iconX: 16; labelX: 52
                    label: qsTr("Add calendar"); textColor: root.paneLink; iconColor: root.paneLink
                    onClicked: root.openAddCalendar()
                }
                Repeater {
                    // (My calendars always shows, with Calendar, so the
                    // default calendar can be ticked again)
                    model: root.paneGroups.filter(g => g.kind === "mine" || g.calendars.some(c => root.showAllCalendars || root.calendarOn(c)))
                    Column {
                        id: grp
                        required property var modelData
                        width: 234
                        topPadding: 13
                        readonly property bool open: !root.closedGroups[modelData.key]
                        Item {
                            width: 234; height: 36
                            Rectangle { anchors.fill: parent; radius: 2; color: gh.hovered ? theme.rowHover : "transparent" }
                            FluentIcon { x: 17; y: 11; size: 14; name: grp.open ? "chevron-down-16" : "chevron-right-16"; color: root.paneText }
                            TapHandler { onTapped: root.toggleGroupOpen(grp.modelData.key) }
                            HoverHandler { id: gh; cursorShape: Qt.PointingHandCursor }
                            // The group's own checkbox (all, some, none).
                            Item {
                                x: 37; y: 8; width: 20; height: 20
                                readonly property int st: root.paneGroupState(grp.modelData)
                                FluentIcon {
                                    anchors.fill: parent; size: 20
                                    name: parent.st === 2 ? "checkbox-checked-20-filled" : parent.st === 1 ? "checkbox-indeterminate-20" : "checkbox-unchecked-20"
                                    color: root.calPrimary
                                }
                                TapHandler { onTapped: root.togglePaneGroup(grp.modelData) }
                                Accessible.role: Accessible.CheckBox
                                Accessible.name: qsTr("Select all calendars")
                                Accessible.checked: st === 2
                            }
                            Text {
                                x: 63; width: 234 - 63 - 19; anchors.verticalCenter: parent.verticalCenter
                                textFormat: Text.PlainText
                                text: root.groupLabel(grp.modelData); elide: Text.ElideRight
                                font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold; color: root.paneText
                            }
                            Accessible.role: Accessible.Button
                            Accessible.name: root.groupLabel(grp.modelData)
                            Accessible.description: grp.open ? qsTr("Expanded") : qsTr("Collapsed")
                        }
                        Repeater {
                            model: grp.open ? grp.modelData.calendars.filter(c => root.showAllCalendars || c.is_default || root.calendarOn(c)) : []
                            CalRow {
                                required property var modelData
                                topPadding: 1
                                label: modelData.is_default ? qsTr("Calendar") : modelData.name
                                on: root.calendarOn(modelData)
                                tick: modelData.is_default ? root.calPrimary : (modelData.color || root.calPrimary)
                                onToggled: root.toggleOne(modelData)
                            }
                        }
                    }
                }
                Item { width: 1; height: 12 }
                PaneRow {
                    visible: root.otherCalendars.length > 0
                    labelX: 48
                    label: root.showAllCalendars ? qsTr("Show selected") : qsTr("Show all")
                    textColor: root.paneLink
                    onClicked: root.showAllCalendars = !root.showAllCalendars
                    Accessible.role: Accessible.Link
                }
            }
        }
    }
    function paneLayoutForTest() { return layoutForTest(paneFlick.contentItem, paneFlick.contentItem) }

    // One month of the mini month: day names (12 px, 28 wide from 24 in),
    // then 28 px days (today in a 22 px brand circle, the range shown on
    // colorBrandBackground2Hover). `leading`/`trailing`: the other months'
    // days before the 1st and after the last (two months show neither
    // between them).
    component MonthGrid: Item {
        id: mg
        property date monthStart: new Date()
        property bool leading: true
        property bool trailing: true
        readonly property date first: { const d = new Date(monthStart); d.setDate(1 - d.getDay()); return d }
        readonly property int weeks: LocalDate.monthWeeks(monthStart, 0)
        width: 234; height: 20 + weeks * 28
        Row {
            x: 24
            Repeater {
                model: [0, 1, 2, 3, 4, 5, 6].map(i => Qt.locale().dayName(i, Locale.NarrowFormat))
                Text { required property string modelData; width: 28; height: 20; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: modelData; font.family: theme.font; font.pixelSize: theme.small; color: theme.text }
            }
        }
        Grid {
            x: 24; y: 20
            columns: 7
            Repeater {
                model: mg.weeks * 7
                Item {
                    required property int index
                    readonly property date day: { const d = new Date(mg.first); d.setDate(d.getDate() + index); return d }
                    readonly property bool other: day.getMonth() !== mg.monthStart.getMonth()
                    readonly property bool shown_: !other || (day < mg.monthStart ? mg.leading : mg.trailing)
                    readonly property bool today: root.sameDay(day, root.now)
                    readonly property bool inRange: root.monthView ? false : root.view === "day" ? root.sameDay(day, root.start)
                        : day >= root.sundayOf(root.start) && day < root.dayAt(root.days + (root.view === "workweek" ? 1 : 0))
                    width: 28; height: 28
                    Rectangle { id: rFill; visible: parent.shown_ && parent.inRange; anchors.fill: parent; color: root.calRange }
                    Rectangle { id: tFill; visible: parent.shown_ && parent.today; anchors.centerIn: parent; width: 22; height: 22; radius: 11; color: theme.hc(theme.brandFill, "#4F52B2") }
                    Text {
                        visible: parent.shown_
                        anchors.centerIn: parent
                        textFormat: Text.PlainText
                        text: parent.day.getDate()
                        font.family: theme.font; font.pixelSize: theme.small
                        font.weight: parent.today ? Font.DemiBold : Font.Normal
                        // Every date in the text colour, the next month's too (Teams).
                        color: theme.onFill([tFill, rFill], parent.today ? "white" : theme.text)
                    }
                    HoverHandler { enabled: parent.shown_; cursorShape: Qt.PointingHandCursor }
                    TapHandler { enabled: parent.shown_; onTapped: root.start = root.startFor(parent.day) }
                    Accessible.role: Accessible.Button
                    Accessible.name: theme.longDateNoYear(day)
                }
            }
        }
    }
    // A pane button: an icon on the hover fill (neutralLight, radius 2).
    component PaneButton: Rectangle {
        id: pb
        property string icon
        property int iconSize: 14
        property color iconColor: root.paneText
        signal clicked()
        radius: 2
        color: pbh.hovered ? theme.rowHover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: pb.icon; size: pb.iconSize; color: theme.onFill(pb, pb.iconColor) }
        HoverHandler { id: pbh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: pb.clicked() }
        Accessible.role: Accessible.Button
    }
    // A 36 px pane row: an optional icon and its label (Add calendar,
    // Show all).
    component PaneRow: Item {
        id: prow
        property string icon
        property string label
        property real iconX: 16
        property real labelX: 52
        property color textColor: root.paneText
        property color iconColor: root.paneText
        signal clicked()
        width: 234; height: 36
        Rectangle { id: prFill; anchors.fill: parent; radius: 2; color: prh.hovered ? theme.rowHover : "transparent" }
        FluentIcon { visible: !!prow.icon; x: prow.iconX; y: 8; size: 20; name: prow.icon; color: theme.onFill(prFill, prow.iconColor) }
        Text { x: prow.labelX; width: parent.width - x - 19; anchors.verticalCenter: parent.verticalCenter; elide: Text.ElideRight; textFormat: Text.PlainText; text: prow.label; font.family: theme.font; font.pixelSize: theme.base; color: theme.onFill(prFill, prow.textColor) }
        HoverHandler { id: prh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: prow.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: label
    }
    // A calendar's row in the pane: its checkbox in the calendar's colour
    // (unticked: neutralDark), then its name.
    component CalRow: Item {
        id: cr
        property string label
        property bool on: false
        property color tick: root.calPrimary
        property real topPadding: 0
        signal toggled()
        width: 234; height: 36 + topPadding
        Rectangle { id: crFill; y: cr.topPadding; width: parent.width; height: 36; radius: 2; color: crh.hovered ? theme.rowHover : "transparent" }
        FluentIcon {
            x: 41; y: cr.topPadding + 9.5; size: 20
            name: cr.on ? "checkbox-checked-20-filled" : "checkbox-unchecked-20"
            color: theme.onFill(crFill, cr.on ? cr.tick : root.paneText)
        }
        Text { x: 69; y: cr.topPadding; height: 36; width: parent.width - 69 - 19; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight; textFormat: Text.PlainText; text: cr.label; font.family: theme.font; font.pixelSize: theme.base; color: theme.onFill(crFill, root.paneText) }
        TapHandler { onTapped: cr.toggled() }
        HoverHandler { id: crh; cursorShape: Qt.PointingHandCursor }
        Accessible.role: Accessible.CheckBox
        Accessible.name: cr.label
        Accessible.checked: cr.on
    }
    component NavButton: Rectangle {
        id: nb
        property alias icon: nbIcon.name
        property string tip
        property int iconSize: 20
        signal clicked()
        width: 32; height: 32; radius: theme.radius
        color: nbHover.hovered ? theme.rowHover : "transparent"
        FluentIcon { id: nbIcon; anchors.centerIn: parent; size: nb.iconSize; color: theme.onFill(nb, theme.textStrong) }
        HoverHandler { id: nbHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: nb.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: tip
    }
    // An event tile's field: its lines (16 px each), clipped. One line
    // breaks anywhere, more between words (Outlook's wordBreakAll /
    // wordBreakNormal); nothing is elided.
    component TileText: Text {
        property int lines
        visible: lines > 0 && !!text
        width: parent ? parent.width : 0; height: lines * 16
        clip: true
        maximumLineCount: Math.max(1, lines)
        wrapMode: lines > 1 && /\s/.test(text) ? Text.WordWrap : Text.WrapAnywhere
        font.family: theme.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; textFormat: Text.PlainText
    }
    // A field's natural wrapped height at the tile's width (not drawn).
    component TileMeasure: Text {
        opacity: 0
        wrapMode: /\s/.test(text) ? Text.WordWrap : Text.WrapAnywhere
        font.family: theme.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; textFormat: Text.PlainText
        Accessible.ignored: true
    }
    component BarButton2: Rectangle {
        id: bb
        property string icon
        property string label
        property bool chevron: false
        property bool primary: false
        /// Teams' "Filter applied": a 0.67 #BDBDBD edge.
        property bool outlined: false
        signal clicked()
        anchors.verticalCenter: parent ? parent.verticalCenter : undefined
        border.width: outlined ? 0.67 : 0
        border.color: theme.pick("#BDBDBD", "#666666", "#FFFFFF")
        /// Just the icon (Teams' narrow toolbar): a 32 px button, 20 px icon.
        readonly property bool iconOnly: !!icon && !label && !chevron
        width: iconOnly ? 32 : bbRow.implicitWidth + 20; height: 32; radius: theme.radius
        /// The width it takes when shown (the toolbar's overflow counts it
        /// while it is hidden too).
        readonly property real naturalWidth: {
            if (iconOnly) return 32
            const parts = [icon ? 16 : 0, label ? bbMetrics.advanceWidth : 0, chevron ? 12 : 0].filter(x => x > 0)
            return parts.reduce((a, b) => a + b, 0) + 6 * Math.max(0, parts.length - 1) + 20
        }
        TextMetrics { id: bbMetrics; font.family: theme.font; font.pixelSize: theme.base; font.weight: bb.primary ? Font.DemiBold : Font.Normal; text: bb.label }
        color: primary ? (bbh.hovered ? theme.brandHover : theme.brandFill) : bbh.hovered ? theme.rowHover : "transparent"
        Row {
            id: bbRow
            anchors.centerIn: parent; spacing: 6
            FluentIcon { visible: !!bb.icon; anchors.verticalCenter: parent.verticalCenter; name: bb.icon; size: bb.iconOnly ? 20 : 16; color: theme.onFill(bb, bb.primary ? "white" : theme.textStrong) }
            Text { visible: !!bb.label; textFormat: Text.PlainText; text: bb.label; font.family: theme.font; font.pixelSize: theme.base; font.weight: bb.primary ? Font.DemiBold : Font.Normal; color: theme.onFill(bb, bb.primary ? "white" : theme.text) }
            FluentIcon { visible: bb.chevron; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 12; color: theme.onFill(bb, bb.primary ? "white" : theme.textStrong) }
        }
        HoverHandler { id: bbh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: bb.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: label
    }

    // ── toolbar ─────────────────────────────────────────────────────────
    Item {
        id: bar
        // (Teams' folded pane keeps 1 px.)
        anchors { left: root.paneInline ? pane.right : parent.left; leftMargin: root.paneInline ? 0 : 1; right: parent.right }
        height: 61
        z: 2
        /// Copilot's button: 10 from the edge, or 8.67 left of its pane.
        readonly property real dabX: !root.copilotEntries ? bar.width + 12 - 12 : root.copilotOpen ? bar.width - root.copilotWidth - 8.67 - 44 : bar.width - 10 - 44
        // Teams' "Chat with Copilot" (the calendar's Copilot button): a 44
        // px round button, white with the depth-16 shadow and Copilot's 24
        // px logo; hovering it lists Copilot's suggestions (12/20 chips,
        // padding 9 12, radius 12, 8 apart, right-aligned under it); it
        // opens Copilot's pane in the calendar.
        Item {
            id: dab
            visible: root.copilotEntries
            x: bar.dabX; y: 6.33; width: 44; height: 44
            FluentSurface { anchors.fill: parent; depth: 16; radius: 22; color: dabHover.hovered ? theme.hc("#F5F5F5", "#000000") : theme.surface }
            Image { anchors.centerIn: parent; width: 24; height: 24; sourceSize: Qt.size(48, 48); source: "../assets/icons/copilot-color-48.svg" }
            HoverHandler { id: dabHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { root.copilotOpen = !root.copilotOpen; dabChips.visible = false } }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Chat with Copilot")
            Timer { interval: 400; running: dabHover.hovered && !root.copilotOpen; onTriggered: dabChips.visible = true }
        }
        Column {
            id: dabChips
            visible: false
            z: 5
            spacing: 8
            x: dab.x + dab.width - width; y: 57.33
            readonly property bool inside: chipsHover.hovered || dabHover.hovered
            onInsideChanged: if (!inside) chipsHide.restart(); else chipsHide.stop()
            Timer { id: chipsHide; interval: 300; onTriggered: dabChips.visible = false }
            HoverHandler { id: chipsHover }
            Repeater {
                model: [{ k: "Find my next one-on-one with", t: qsTr("Find my next one-on-one with") }, { k: "Show me meetings I haven't responded to next week", t: qsTr("Show me meetings I haven't responded to next week") },
                    { k: "What are the top three things I should focus on right now?", t: qsTr("What are the top 3 things I should focus on right now?") }, { k: "Schedule 1 hour of focus time", t: qsTr("Schedule 1 hour of focus time") }]
                Item {
                    id: chip
                    required property var modelData
                    anchors.right: parent ? parent.right : undefined
                    width: chipText.implicitWidth + 24; height: 39.33
                    FluentSurface { anchors.fill: parent; depth: 16; radius: 12; color: chipHover.hovered ? theme.hc("#F5F5F5", "#000000") : theme.surface }
                    Text { id: chipText; x: 12; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: chip.modelData.t; font.family: theme.font; font.pixelSize: 12; color: theme.text }
                    HoverHandler { id: chipHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { dabChips.visible = false; root.openCopilotWith(chip.modelData.k, true) } }
                    Accessible.role: Accessible.Button
                    Accessible.name: chip.modelData.t
                }
            }
        }
        Row {
            id: leftRow
            x: 9; anchors.verticalCenter: parent.verticalCenter
            spacing: 0
            // The divider goes with the items after it (all in "…": only
            // the pane toggle stays, as with Copilot's pane open on winpc).
            readonly property bool narrow: !root.toolbarShows("today") && !root.toolbarShows("nav") && !root.toolbarShows("range")
            // (Teams' PanelContract / PanelExpand: the pane shown or not.)
            readonly property bool paneOpen: root.paneOverlay ? root.paneOverlayOpen : root.paneShown
            NavButton { visible: root.toolbarShows("toggle"); icon: leftRow.paneOpen ? "panel-left-contract-20" : "panel-left-expand-20"; tip: leftRow.paneOpen ? qsTr("Hide navigation pane") : qsTr("Show navigation pane"); onClicked: root.togglePane() }
            // (A 16 px divider; the toolbar's items sit edge to edge, as Teams': the
            // toggle at 9, Today at 57, the arrows at 89 and 121, the range at
            // 153 in its 946 wide Calendar window, 2026-12-01.)
            Item { visible: !leftRow.narrow; width: 16; height: 20; anchors.verticalCenter: parent.verticalCenter; Rectangle { x: 7.5; width: 1; height: 20; color: theme.dividerSoft } }
            // Under 1000 px Today is its icon (Teams' hide-text rule).
            BarButton2 { id: todayBtn; visible: root.toolbarShows("today"); icon: root.todayIcon; label: root.toolbarLabels ? qsTr("Today") : ""; onClicked: { root.start = root.startFor(new Date()); root.scrollToWorkingHours() } Accessible.name: qsTr("Go to today") }
            NavButton { visible: root.toolbarShows("nav"); icon: root.monthView ? "chevron-up-20" : "chevron-left-20"; iconSize: 16; onClicked: root.shift(-1); tip: root.monthView ? qsTr("Go to previous month") : root.view === "day" ? qsTr("Go to previous day") : qsTr("Go to previous week") }
            NavButton { visible: root.toolbarShows("nav"); icon: root.monthView ? "chevron-down-20" : "chevron-right-20"; iconSize: 16; onClicked: root.shift(1); tip: root.monthView ? qsTr("Go to next month") : root.view === "day" ? qsTr("Go to next day") : qsTr("Go to next week") }
            BarButton2 {
                id: rangeBtn
                visible: root.toolbarShows("range")
                label: root.rangeLabel; chevron: true
                onClicked: { month.shown = root.viewMonth(); root.showPane() }
                Accessible.name: qsTr("%1, Jump to a specific date or date range.").arg(root.rangeLabel)
            }
        }
        Row {
            id: rightRow
            anchors.right: parent.right; anchors.rightMargin: bar.width - bar.dabX + 12
            anchors.verticalCenter: parent.verticalCenter
            spacing: 4
            BarButton2 {
                id: viewButton
                visible: root.toolbarShows("view")
                icon: ({ day: "calendar-day-20", workweek: "calendar-work-week-20", week: "calendar-week-numbers-20", month: "calendar-month-20" })[root.view]
                label: ({ day: qsTr("Day"), workweek: qsTr("Work week"), week: qsTr("Week"), month: qsTr("Month") })[root.view]
                chevron: true
                onClicked: viewMenu.open()
                Accessible.role: Accessible.ComboBox
                MenuPopup {
                    id: viewMenu
                    radioColumn: true
                    minRowWidth: 216.43
                    y: parent.height + 4
                    items: root.viewMenuItems
                    onPicked: i => root.viewAct(items[i].act)
                    onSubPicked: (i, j) => root.viewAct(items[i].submenu[j].act)
                    onSubSubPicked: (i, j, k) => root.viewAct(items[i].submenu[j].submenu[k].act)
                }
            }
            // Filter: "Filter applied" (outlined) while anything is
            // unchecked; in "More options" when the toolbar is short.
            BarButton2 {
                id: filterBtn
                visible: root.filterInline
                icon: "filter-20"; label: root.filterApplied ? qsTr("Filter applied") : qsTr("Filter"); chevron: true
                outlined: root.filterApplied
                onClicked: filterMenu.open()
                Accessible.name: qsTr("Apply or remove calendar event filters.")
                MenuPopup {
                    id: filterMenu
                    submenuMinWidth: 0
                    y: parent.height + 4
                    items: root.filterMenuItems
                    onPicked: i => root.filterAct(items[i].act)
                    onSubPicked: (i, j) => root.filterAct(items[i].submenu[j].act)
                }
            }
            NavButton {
                id: moreBtn
                icon: "more-horizontal-20"; tip: qsTr("More options")
                onClicked: moreMenu.open()
                MenuPopup {
                    id: moreMenu
                    submenuMinWidth: 0
                    perItemIcons: true
                    y: parent.height + 4
                    items: root.moreMenuItems
                    onPicked: i => root.moreAct(items[i].act)
                    onSubPicked: (i, j) => { if (items[i].act === "filter") root.filterAct(items[i].submenu[j].act); else root.moreAct(items[i].submenu[j].act) }
                    onSubSubPicked: (i, j, k) => root.filterAct(items[i].submenu[j].submenu[k].act)
                }
            }
            // (A 16 px divider with the row's 4 either side.)
            Item { width: 8; height: 20; anchors.verticalCenter: parent.verticalCenter; Rectangle { x: 3.5; width: 1; height: 20; color: theme.dividerSoft } }
            // Teams for personal use's calendar (teams.live.com, measured
            // 2026-11-28): Join with an ID, Meet now and New meeting.
            Row {
                id: personalRow
                visible: backend.personalAccount && !root.copilotOpen && root.toolbarShows("personal")
                anchors.verticalCenter: parent.verticalCenter
                spacing: 8
                readonly property real naturalWidth: pJoin.naturalWidth + pMeet.naturalWidth + pNew.naturalWidth + 2 * spacing
                BarButton2 { id: pJoin; icon: "number-symbol-20"; label: qsTr("Join with an ID"); onClicked: joinId.openFresh() }
                BarButton2 { id: pMeet; icon: "video-20"; label: qsTr("Meet now"); onClicked: meetNowDialog.openFresh(); Accessible.name: qsTr("Start an instant Teams meeting.") }
                BarButton2 { id: pNew; primary: true; icon: "add-20"; label: qsTr("New meeting"); onClicked: root.openForm(null, [], null) }
            }
            // Meet now ▾: Start a meeting now; the chevron: Join with an ID.
            // Under 1000 px Meet now is its icon.
            Row {
                id: meetRow
                visible: !backend.personalAccount && root.toolbarShows("meet")
                anchors.verticalCenter: parent.verticalCenter
                readonly property real naturalWidth: meetMain.naturalWidth + 28
                BarButton2 { id: meetMain; icon: "video-20"; label: root.toolbarLabels ? qsTr("Meet now") : ""; onClicked: meetNowDialog.openFresh(); Accessible.name: qsTr("Start an instant Teams meeting.") }
                BarButton2 {
                    chevron: true; width: 28
                    onClicked: meetMenu.open()
                    Accessible.name: qsTr("More meet now options")
                    MenuPopup {
                        id: meetMenu
                        x: -120; y: parent.height + 4; width: 141
                        perItemIcons: true
                        items: [{ label: qsTr("Join with an ID"), icon: "number-symbol-20" }]
                        onPicked: joinId.openFresh()
                    }
                }
            }
            // New ▾ (measured in Teams desktop 2026-11-18, 174 wide): Event,
            // Channel meeting, then "Organization templates" (12/600
            // #616161): Webinar and Town hall open the Events app's form
            // with that template.
            Row {
                id: newRow
                visible: !backend.personalAccount && root.toolbarShows("new")
                anchors.verticalCenter: parent.verticalCenter
                spacing: 1
                readonly property real naturalWidth: newMain.naturalWidth + 1 + 24
                BarButton2 { id: newMain; primary: true; icon: "calendar-add-20"; label: root.toolbarLabels ? qsTr("New") : ""; onClicked: root.openForm(null, [], null); Accessible.name: qsTr("Create a new event.") }
                BarButton2 {
                    primary: true; chevron: true; width: 24
                    onClicked: newMenu.open()
                    Accessible.name: qsTr("More new options")
                    MenuPopup {
                        id: newMenu
                        x: -150; y: parent.height + 4; width: 174
                        perItemIcons: true
                        items: [{ label: qsTr("Event"), icon: "calendar-ltr-20" }, { label: qsTr("Channel meeting"), icon: "channel-20" }, { separator: true },
                                { heading: true, label: qsTr("Organization templates") },
                                { label: qsTr("Webinar"), icon: "board-person-20" }, { label: qsTr("Town hall"), icon: "megaphone-loud-20" },
                                { label: qsTr("Virtual appointment"), icon: "desktop-20" }, { label: qsTr("Live Event"), icon: "live-20" }]
                        onPicked: i => { if (i === 0) root.openEventForm(); else if (i === 1) root.openForm(null, [], null)
                                         else if (i === 4) root.newEventTemplate("webinar"); else if (i === 5) root.newEventTemplate("townhall")
                                         else if (i === 6) root.openVirtualAppointment(); else if (i === 7) liveEventsRetiring.open() }
                    }
                }
            }
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: theme.dividerSoft }
    }

    // ── Day / Work week / Week ──────────────────────────────────────────
    Item {
        id: gridArea
        visible: !root.monthView
        anchors { top: bar.bottom; bottom: parent.bottom; left: bar.left; right: parent.right; rightMargin: root.copilotWidth }
        // Day headers (54) and the all-day strip.
        clip: true
        Item {
            id: heads
            x: -grid.contentX
            width: Math.max(parent.width, root.gridWidth); height: root.splitHead + 54 + root.stripHeight
            // Split view: each calendar's name over its days, and its close.
            Repeater {
                model: root.splitActive ? root.splitCalendars : []
                Rectangle {
                    id: blk
                    required property var modelData
                    required property int index
                    x: root.colX(index * root.days); width: root.colX((index + 1) * root.days) - x; height: root.splitHead
                    color: root.calDay
                    Rectangle { width: 1; height: parent.height; color: root.calLine }
                    Text {
                        x: 13; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 13 - 40; elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: blk.modelData.name; font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold
                        color: blk.modelData.color || theme.brand
                    }
                    NavButton {
                        anchors.right: parent.right; anchors.rightMargin: 4; anchors.verticalCenter: parent.verticalCenter
                        icon: "dismiss-20"; tip: qsTr("Close %1").arg(blk.modelData.name)
                        onClicked: { if (blk.modelData.id === "") root.showCalendar = false; else root.toggleCalendar(blk.modelData.id) }
                    }
                    Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: root.calLine }
                }
            }
            Repeater {
                model: root.nCols
                Rectangle {
                    required property int index
                    readonly property int dayIndex: root.dayOfCol(index)
                    readonly property date day: root.dayAt(dayIndex)
                    readonly property bool today: dayIndex === root.todayIndex
                    x: root.colX(index); width: root.colW(index); y: root.splitHead; height: heads.height - y
                    color: root.dayFill(root.busyDay(dayIndex), root.pastDay(dayIndex) ? root.calOff : root.calDay)
                    Rectangle { visible: parent.today; width: parent.width; height: 3; color: root.calPrimary }
                    Text { x: 13; y: 8; textFormat: Text.PlainText; text: parent.day.getDate(); font.family: theme.font; font.pixelSize: 20; color: root.calPrimary }
                    Text { x: 13; y: 33; textFormat: Text.PlainText; text: theme.fmtDate(parent.day, root.wideLayout ? "dddd" : "ddd"); font.family: theme.font; font.pixelSize: theme.small; color: parent.today ? root.calPrimary : theme.textSecondary }
                    Rectangle { width: 1; height: parent.height; color: root.calLine }
                    Rectangle { y: 54; width: parent.width; height: 1; color: root.calLine }
                }
            }
            Repeater {
                id: stripRepeater
                model: root.splitStripBars
                Rectangle {
                    id: sb
                    required property var modelData
                    readonly property var ev: modelData.ev
                    x: root.colX(modelData.c0) + 2.6
                    width: root.colX(modelData.c1) + root.colW(modelData.c1) - 12 - x
                    y: root.splitHead + 56 + modelData.row * 21; height: 18
                    radius: 4
                    color: root.fillOf(ev)
                    ShowAsBar { ev: sb.ev; height: parent.height }
                    // Outlook's all-day item: the subject (10/600), then the
                    // location (not once ended) and a meeting's organizer
                    // (10/400), 4 apart, centred; a canceled or declined
                    // event only its subject.
                    readonly property var fields: CalLayout.tileFields(!!ev.location, root.evIsMeeting(ev), !!ev.organizer, root.isPast(ev), root.isCanceled(ev))
                    readonly property string details: [fields.location ? ev.location : "", fields.organizer ? ev.organizer : ""].filter(x => x).join(" ")
                    Row {
                        id: sbRow
                        readonly property real room: sb.width - 18
                        anchors.centerIn: parent
                        spacing: 4
                        Text {
                            id: sbSubject
                            width: Math.min(implicitWidth, sbRow.room)
                            text: root.evTitle(sb.ev); elide: Text.ElideRight; textFormat: Text.PlainText
                            font.family: theme.font; font.pixelSize: 10; font.weight: Font.DemiBold; color: root.textOf(sb.ev)
                        }
                        Text {
                            visible: !!text && sbRow.room - sbSubject.width - 4 > 0
                            width: Math.min(implicitWidth, sbRow.room - sbSubject.width - 4)
                            clip: true
                            text: sb.details; textFormat: Text.PlainText
                            font.family: theme.font; font.pixelSize: 10; color: root.textOf(sb.ev)
                        }
                    }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.peek(sb.ev, sb) }
                    TapHandler { acceptedButtons: Qt.RightButton; onTapped: ep => tileMenu.openFor(sb.ev, sb, ep.position.x, ep.position.y) }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("%1, all day event").arg(ev.subject || qsTr("Event"))
                }
            }
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: root.calLine }
        }

        Flickable {
            id: grid
            anchors { top: heads.bottom; bottom: parent.bottom; left: parent.left; right: parent.right }
            contentHeight: 24 * root.hourHeight
            contentWidth: Math.max(width, root.gridWidth)
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            ScrollBar.horizontal: ScrollBar { policy: ScrollBar.AsNeeded }
            Component.onCompleted: root.scrollToWorkingHours()
            onHeightChanged: if (!root.scrolledOnce) root.scrollToWorkingHours()
            Connections {
                target: root
                function onTimeScaleChanged() { root.scrollToWorkingHours() }
            }
            // Day backgrounds: past days, hours outside 8–17 and busy days.
            Repeater {
                model: root.nCols
                Item {
                    required property int index
                    readonly property int d: root.dayOfCol(index)
                    readonly property bool weekend: [0, 6].indexOf(root.dayAt(d).getDay()) >= 0
                    x: root.colX(index); width: root.colW(index); height: grid.contentHeight
                    readonly property bool busy: root.busyDay(d)
                    Rectangle { anchors.fill: parent; color: root.dayFill(parent.busy, root.pastDay(parent.d) || parent.weekend ? root.calOff : root.calDay) }
                    Rectangle { visible: !root.pastDay(parent.d) && !parent.weekend; width: parent.width; height: 8 * root.hourHeight; color: root.dayFill(parent.busy, root.calOff) }
                    Rectangle { visible: !root.pastDay(parent.d) && !parent.weekend; y: 17 * root.hourHeight; width: parent.width; height: 7 * root.hourHeight; color: root.dayFill(parent.busy, root.calOff) }
                    Rectangle { width: 1; height: parent.height; color: root.calLine }
                }
            }
            Repeater {
                model: 24
                Item {
                    required property int index
                    y: index * root.hourHeight; width: grid.contentWidth; height: root.hourHeight
                    Text {
                        visible: index > 0 && grid.contentX <= 0
                        x: 10; y: 8
                        textFormat: Text.PlainText
                        text: index < 12 ? qsTr("%1 AM").arg(index % 12 === 0 ? 12 : index % 12) : qsTr("%1 PM").arg(index % 12 === 0 ? 12 : index % 12)
                        font.family: theme.font; font.pixelSize: 11; color: theme.textSecondary
                    }
                    Rectangle { x: root.gutter; width: parent.width - root.gutter; height: 1; color: root.calLine }
                    // The time scale's slots: a dashed line at each, the hour solid
                    // (one tiled picture per line: a Rectangle per dash was 5k-60k
                    // items, rebuilt on every resize; TASK-0484).
                    Repeater {
                        model: Math.max(0, Math.round(60 / root.timeScale) - 1)
                        Image {
                            required property int index
                            x: root.gutter; y: (index + 1) * root.slotHeight
                            width: Math.ceil((grid.contentWidth - root.gutter) / 6) * 6 - 3; height: 1
                            fillMode: Image.TileHorizontally; horizontalAlignment: Image.AlignLeft
                            smooth: false
                            source: root.dashTile(root.calDash)
                        }
                    }
                }
            }
            // Click an empty slot to schedule there.
            MouseArea {
                x: root.gutter; width: grid.contentWidth - root.gutter; height: grid.contentHeight
                onClicked: m => {
                    let col = 0
                    while (col < root.nCols - 1 && root.gutter + m.x >= root.colX(col + 1)) col++
                    const slot = Math.floor(m.y / root.slotHeight)
                    const d = root.dayAt(root.dayOfCol(col)); d.setHours(0, slot * root.timeScale, 0, 0)
                    root.openForm(d, [], null)
                }
            }
            Repeater {
                id: eventRepeater
                model: {
                    if (root.splitActive) return root.splitPieces
                    const all = []
                    root.dayPieces.forEach((list, i) => list.forEach(p => all.push(Object.assign({ col: i }, p))))
                    return all
                }
                Rectangle {
                    id: evTile
                    required property var modelData
                    readonly property var ev: modelData.ev
                    readonly property real laneW: (root.colW(modelData.col) - 14.6 - 4 * (modelData.lanes - 1)) / modelData.lanes
                    readonly property bool shortOne: height < 40
                    x: root.colX(modelData.col) + 2.6 + modelData.lane * (laneW + 4)
                    width: laneW
                    y: modelData.s / 60 * root.hourHeight + 2
                    height: Math.max(17, (modelData.e - modelData.s) / 60 * root.hourHeight - 5)
                    radius: 4
                    color: root.fillOf(ev)
                    TileEdge { ev: evTile.ev; selected: details.visible && details.ev.id === evTile.ev.id }
                    ShowAsBar { ev: evTile.ev; height: parent.height }
                    // What the tile says (Outlook's surface item, read from
                    // Teams' bundle 2026-11-29): the subject, the location
                    // (not once the event has ended) and, for a meeting,
                    // the organizer (you too); a canceled or declined event
                    // only its subject. Text is clipped, never elided.
                    readonly property var fields: CalLayout.tileFields(!!ev.location, root.evIsMeeting(ev), !!ev.organizer, root.isPast(ev), root.isCanceled(ev))
                    readonly property string place: fields.location ? ev.location : ""
                    readonly property string by: fields.organizer ? ev.organizer : ""
                    // Under 40 px: one line, the subject then the location
                    // and organizer.
                    Item {
                        visible: evTile.shortOne
                        x: 12; y: 4; width: parent.width - 16 - (joinTile.visible ? joinTile.width + 6 : 0) - (seriesIcon.visible ? 20 : 0); height: 16
                        clip: true
                        Row {
                            Text { text: root.evTitle(evTile.ev); font.family: theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; lineHeight: 16; lineHeightMode: Text.FixedHeight; textFormat: Text.PlainText; color: root.textOf(evTile.ev) }
                            Text {
                                visible: !!text
                                leftPadding: 4
                                text: [evTile.place, evTile.by].filter(x => x).join(" ")
                                font.family: theme.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; textFormat: Text.PlainText; color: root.textOf(evTile.ev)
                            }
                        }
                    }
                    // 40 px or more: each field on as many lines as Outlook
                    // gives it (calendar_layout.js tileLines), from the
                    // fields' wrapped heights at the tile's width.
                    readonly property var lines: shortOne ? null
                        : CalLayout.tileLines(height - 8, { subject: natSubject.lineCount * 16, location: natPlace.lineCount * 16, organizer: natBy.lineCount * 16 },
                                              { location: !!place, organizer: !!by }, seriesIcon.visible)
                    TileMeasure { id: natSubject; width: evTile.width - 16; text: root.evTitle(evTile.ev); font.weight: Font.DemiBold }
                    TileMeasure { id: natPlace; width: evTile.width - 16; text: evTile.place }
                    TileMeasure { id: natBy; width: evTile.width - 16; text: evTile.by }
                    Column {
                        visible: !evTile.shortOne
                        x: 12; y: 4; width: parent.width - 16
                        TileText { lines: evTile.lines ? evTile.lines.subject : 0; text: root.evTitle(evTile.ev); font.weight: Font.DemiBold; color: root.textOf(evTile.ev) }
                        TileText { lines: evTile.lines ? evTile.lines.location : 0; text: evTile.place + (evTile.lines && evTile.lines.organizerInline ? " " + evTile.by : ""); color: root.textOf(evTile.ev) }
                        TileText { lines: evTile.lines ? evTile.lines.organizer : 0; text: evTile.by; color: root.textOf(evTile.ev) }
                    }
                    FluentIcon {
                        id: seriesIcon
                        visible: evTile.ev.event_type === "occurrence" || evTile.ev.event_type === "exception"
                        anchors.right: parent.right; anchors.rightMargin: 4; anchors.bottom: parent.bottom; anchors.bottomMargin: 4
                        name: evTile.ev.event_type === "exception" ? "arrow-repeat-all-off-16" : "arrow-repeat-all-16"; size: 16; color: root.textOf(evTile.ev)
                    }
                    // Join on the tile from five minutes before the start, as
                    // Teams: brand while its call is going on, else outlined;
                    // beside other events only the 20 x 20 Video glyph.
                    Rectangle {
                        id: joinTile
                        visible: root.joinable(evTile.ev)
                        readonly property bool live: root.isLive(evTile.ev)
                        readonly property bool iconOnly: evTile.modelData.lanes > 1
                        anchors.right: parent.right; anchors.rightMargin: 4.4; y: 5.8
                        width: iconOnly ? 20 : jt.implicitWidth + 16; height: iconOnly ? 20 : 22; radius: 4
                        color: live ? (jth.hovered ? theme.brandHover : theme.brandFill) : jth.hovered ? theme.rowHover : theme.surface
                        border.width: live ? 0 : 0.67
                        border.color: theme.pick("#BDBDBD", "#666666", "#FFFFFF")
                        FluentIcon { visible: joinTile.iconOnly; anchors.centerIn: parent; name: "video-16"; size: 16; color: theme.onFill(joinTile, joinTile.live ? "white" : theme.textSecondary) }
                        Text { id: jt; visible: !joinTile.iconOnly; anchors.centerIn: parent; text: qsTr("Join"); font.family: theme.font; font.pixelSize: 12; color: theme.onFill(joinTile, joinTile.live ? "white" : theme.textSecondary) }
                        HoverHandler { id: jth; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.joinMeeting(evTile.ev.join_url, evTile.ev.subject || qsTr("Meeting")) }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Join Teams meeting")
                    }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.peek(evTile.ev, evTile) }
                    TapHandler { acceptedButtons: Qt.RightButton; onTapped: ep => tileMenu.openFor(evTile.ev, evTile, ep.position.x, ep.position.y) }
                    Accessible.role: Accessible.Button
                    Accessible.name: (ev.subject || qsTr("Event")) + ", " + theme.time(root.evStart(ev)) + " to " + theme.time(root.evEnd(ev))
                }
            }
            // Scrolled sideways (Split view): the hours stay at the left.
            Rectangle {
                visible: grid.contentX > 0
                x: grid.contentX; width: root.gutter; height: grid.contentHeight
                color: theme.surface; z: 3
                Repeater {
                    model: 23
                    Text {
                        required property int index
                        x: 10; y: (index + 1) * root.hourHeight + 8
                        textFormat: Text.PlainText
                        text: index + 1 < 12 ? qsTr("%1 AM").arg((index + 1) % 12 === 0 ? 12 : (index + 1) % 12) : qsTr("%1 PM").arg((index + 1) % 12 === 0 ? 12 : (index + 1) % 12)
                        font.family: theme.font; font.pixelSize: 11; color: theme.textSecondary
                    }
                }
            }
            // Now: a line across today, dashed before it, with a dot.
            Item {
                id: nowLine
                readonly property int col: root.todayIndex
                visible: col >= 0
                y: (root.now.getHours() + root.now.getMinutes() / 60) * root.hourHeight
                Image {
                    x: root.gutter; height: 1
                    width: Math.max(0, Math.ceil((root.colX(Math.max(0, nowLine.col)) - root.gutter) / 6) * 6 - 3)
                    fillMode: Image.TileHorizontally; horizontalAlignment: Image.AlignLeft
                    smooth: false
                    source: root.dashTile(root.calPrimary)
                }
                Rectangle { x: root.colX(Math.max(0, nowLine.col)); width: root.colW(Math.max(0, nowLine.col)); height: 2; y: -0.5; color: root.calPrimary }
                Rectangle { x: root.colX(Math.max(0, nowLine.col)) - 5; y: -5; width: 10; height: 10; radius: 5; color: root.calPrimary }
            }
        }
    }

    // How busy an event keeps you: a 4 px bar in the calendar colour (busy
    // solid; tentative and unanswered hatched with the day's colour; free
    // and canceled the day's colour with a calendar-colour edge). As the
    // hosted calendar draws them (its show-as styles, measured 2026-11-23):
    // Working elsewhere is open with calendar-colour dots (three in every
    // 4 x 4 px), Away is the away colour crossed both ways with the day's
    // colour at 80 % every 6 px.
    component ShowAsBar: Item {
        id: sab
        property var ev
        readonly property bool open: !!ev && (ev.show_as === "free" || root.isCanceled(ev))
        readonly property string pattern: !ev || open ? "" : ev.show_as === "oof" ? "away" : ev.show_as === "workingElsewhere" ? "elsewhere" : root.isTentative(ev) ? "tentative" : ""
        readonly property color barColor: root.barOf(ev)
        width: 4
        Rectangle {
            anchors.fill: parent; radius: 4
            visible: sab.pattern === ""
            color: sab.open ? root.calDay : sab.barColor
            border.width: sab.open ? 1 : 0; border.color: sab.barColor
        }
        Canvas {
            id: hatch
            anchors.fill: parent
            visible: sab.pattern !== ""
            onPaint: {
                const c = getContext("2d")
                c.clearRect(0, 0, width, height)
                c.fillStyle = sab.barColor; c.fillRect(0, 0, width, height)
                if (sab.pattern === "tentative") {
                    c.strokeStyle = root.calDay; c.lineWidth = 1.5
                    for (let y = -4; y < height + 4; y += 4) { c.beginPath(); c.moveTo(0, y + 4); c.lineTo(width, y); c.stroke() }
                } else if (sab.pattern === "away") {
                    c.strokeStyle = root.calDay; c.globalAlpha = 0.8; c.lineWidth = 1
                    for (let y = -6; y < height + 6; y += 6) {
                        c.beginPath(); c.moveTo(0, y); c.lineTo(width, y + width); c.stroke()
                        c.beginPath(); c.moveTo(0, y + width); c.lineTo(width, y); c.stroke()
                    }
                    c.globalAlpha = 1
                } else if (sab.pattern === "elsewhere") {
                    // The day's colour inside a 1 px edge, then the dots.
                    c.fillStyle = root.calDay; c.fillRect(1, 0, width - 2, height)
                    c.fillStyle = sab.barColor
                    for (let v = 0; v < height; v++) for (let u = 0; u < width - 2; u++) {
                        const a = u % 4, b = v % 4
                        if (a % 2 === 0 && b % 2 === 0 && !(a === 0 && b === 2)) c.fillRect(1 + u, v, 1, 1)
                    }
                }
            }
            onHeightChanged: requestPaint()
            onVisibleChanged: if (visible) requestPaint()
            Connections { target: sab; function onBarColorChanged() { hatch.requestPaint() } function onPatternChanged() { hatch.requestPaint() } }
            Connections { target: root; function onCalDayChanged() { hatch.requestPaint() } }
        }
    }
    // A tile's edge: a canceled event's 1 px edge (top, right, bottom), and
    // the selected event's 2 px inset ring (neutralDark: #242424, dark
    // #D6D6D6).
    component TileEdge: Item {
        id: te
        property var ev
        property bool selected: false
        anchors.fill: parent
        readonly property bool canceled: !!ev && root.isCanceled(ev)
        Rectangle { visible: te.canceled; x: 4; width: parent.width - 4; height: 1; color: root.edgeOf(te.ev) }
        Rectangle { visible: te.canceled; x: 4; anchors.bottom: parent.bottom; width: parent.width - 4; height: 1; color: root.edgeOf(te.ev) }
        Rectangle { visible: te.canceled; anchors.right: parent.right; width: 1; height: parent.height; color: root.edgeOf(te.ev) }
        Rectangle {
            visible: te.selected
            anchors.fill: parent; radius: 4; z: 2
            color: "transparent"; border.width: 2; border.color: theme.pick("#242424", "#D6D6D6", "#FFFFFF")
        }
    }

    // ── Month ───────────────────────────────────────────────────────────
    Item {
        id: monthArea
        visible: root.monthView
        anchors { top: bar.bottom; bottom: parent.bottom; left: bar.left; right: parent.right }
        readonly property real cellW: width / 7
        readonly property real cellH: (height - 28) / root.monthWeeks
        readonly property int rowsPerCell: Math.max(1, Math.floor((cellH - 32 - 4) / 26))
        Repeater {
            model: [qsTr("Sunday"), qsTr("Monday"), qsTr("Tuesday"), qsTr("Wednesday"), qsTr("Thursday"), qsTr("Friday"), qsTr("Saturday")]
            Text { required property int index; required property string modelData; x: index * monthArea.cellW + 8; y: 8; textFormat: Text.PlainText; text: modelData; font.family: theme.font; font.pixelSize: 12; color: theme.textSecondary }
        }
        Rectangle { y: 28; width: parent.width; height: 1; color: root.calLine }
        /// Per week row: bars [{ev, c0, c1, row, multi}] and, per cell, how many didn't fit.
        readonly property var weeksLaid: {
            const out = []
            if (!root.monthView) return out
            for (let w = 0; w < root.monthWeeks; w++) {
                const d0 = root.dayAt(w * 7), d7 = root.dayAt(w * 7 + 7)
                const items = []
                for (const e of root.shown) {
                    const s = root.evStart(e), en = root.evEnd(e)
                    if (en <= d0 || s >= d7) continue
                    const c0 = Math.max(0, LocalDate.dayIndex(d0, s))
                    const c1 = Math.min(6, LocalDate.dayIndex(d0, new Date(en - 1)))
                    items.push({ ev: e, c0: c0, c1: Math.max(c0, c1), multi: c1 > c0 || root.inStrip(e) })
                }
                // Multi-day first, then by start.
                items.sort((a, b) => (b.multi - a.multi) || (root.evStart(a.ev) - root.evStart(b.ev)) || (b.c1 - b.c0) - (a.c1 - a.c0))
                const used = Array(7).fill(0).map(() => [])
                const bars = [], hidden = Array(7).fill(0)
                for (const it of items) {
                    let row = 0
                    while (true) { let ok = true; for (let c = it.c0; c <= it.c1; c++) if (used[c][row]) ok = false; if (ok) break; row++ }
                    for (let c = it.c0; c <= it.c1; c++) used[c][row] = true
                    it.row = row
                    bars.push(it)
                }
                // A cell shows rowsPerCell rows; when it has more, the last is "+N".
                const R = monthArea.rowsPerCell
                for (let c = 0; c < 7; c++) {
                    const n = used[c].filter(x => x).length
                    const lastRow = used[c].length - 1
                    if (lastRow >= R) hidden[c] = bars.filter(b => b.c0 <= c && b.c1 >= c && b.row >= R - 1).length
                }
                out.push({ bars: bars.filter(b => { for (let c = b.c0; c <= b.c1; c++) if (hidden[c] > 0 ? b.row >= R - 1 : b.row >= R) return false; return true }), hidden: hidden })
            }
            return out
        }
        Repeater {
            model: root.monthView ? root.monthWeeks * 7 : 0
            Rectangle {
                id: cell
                required property int index
                readonly property date day: root.dayAt(index)
                readonly property bool today: root.sameDay(day, root.now)
                readonly property bool inMonth: day.getMonth() === root.focusMonth.getMonth()
                x: (index % 7) * monthArea.cellW; y: 29 + Math.floor(index / 7) * monthArea.cellH
                width: monthArea.cellW; height: monthArea.cellH
                // Days before today on neutralLighterAlt, as the week's.
                color: root.midnight(day) < root.midnight(root.now) ? root.calOff : root.calDay
                border.width: today ? 1 : 0; border.color: root.calPrimary
                Rectangle { visible: !cell.today; anchors.right: parent.right; width: 1; height: parent.height; color: root.calLine }
                Rectangle { visible: !cell.today; anchors.bottom: parent.bottom; width: parent.width; height: 1; color: root.calLine }
                // Today: a calendar-colour circle (#5B5FC7, dark #7F85F5).
                Rectangle { id: todayDot; visible: cell.today; x: 4; y: 6; width: 22; height: 22; radius: 11; color: root.calPrimary }
                Text {
                    x: cell.today ? 4 : 8; y: 6; width: cell.today ? 22 : implicitWidth; height: cell.today ? 22 : 19
                    horizontalAlignment: cell.today ? Text.AlignHCenter : Text.AlignLeft; verticalAlignment: Text.AlignVCenter
                    textFormat: Text.PlainText
                    text: cell.day.getDate() === 1 ? theme.fmtDate(cell.day, "MMM d") : cell.day.getDate()
                    font.family: theme.font; font.pixelSize: 14; font.weight: cell.today ? Font.DemiBold : Font.Normal
                    color: theme.onFill(todayDot, cell.today ? theme.pick("#FFFFFF", "#242424", "#000000") : theme.textSecondary)
                }
                MouseArea {
                    anchors.fill: parent; z: -1
                    onClicked: { const d = new Date(cell.day); d.setHours(8, 0, 0, 0); root.openForm(d, [], null) }
                }
                // "+N": the rest of the day (opens it).
                Rectangle {
                    readonly property int n: monthArea.weeksLaid[Math.floor(cell.index / 7)] ? monthArea.weeksLaid[Math.floor(cell.index / 7)].hidden[cell.index % 7] : 0
                    visible: n > 0
                    x: 0; y: 31.6 + (monthArea.rowsPerCell - 1) * 26
                    width: parent.width - 8; height: 24; radius: 4
                    color: moreH.hovered ? theme.pick("#EBEBEB", "#5C5C5C", "#1AEBFF") : theme.pick("#F0F0F0", "#141414", "#000000")
                    Text { anchors.centerIn: parent; textFormat: Text.PlainText; text: "+" + parent.n; font.family: theme.font; font.pixelSize: 12; color: theme.textSecondary }
                    HoverHandler { id: moreH; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { root.view = "day"; root.start = root.startFor(cell.day) } }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("%1 more events from %2").arg(n).arg(theme.longDate(cell.day))
                }
            }
        }
        Repeater {
            model: {
                const all = []
                monthArea.weeksLaid.forEach((w, i) => w.bars.forEach(b => all.push(Object.assign({ week: i }, b))))
                return all
            }
            Rectangle {
                id: mb
                required property var modelData
                readonly property var ev: modelData.ev
                readonly property bool allDay: root.inStrip(ev)
                x: modelData.c0 * monthArea.cellW
                width: (modelData.c1 - modelData.c0 + 1) * monthArea.cellW - 8.3
                y: 29 + modelData.week * monthArea.cellH + 31.6 + modelData.row * 26
                height: 24; radius: 4
                color: root.fillOf(ev)
                TileEdge { ev: mb.ev; selected: details.visible && details.ev.id === mb.ev.id }
                ShowAsBar { ev: mb.ev; height: parent.height }
                Text {
                    x: mb.allDay ? Math.max(11, (parent.width - implicitWidth) / 2) : 11
                    anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(implicitWidth, parent.width - 11 - (mbSeries.visible ? 26 : 9))
                    elide: Text.ElideRight; textFormat: Text.StyledText
                    text: (mb.allDay ? "" : theme.time(root.evStart(mb.ev)).replace(":00", "") + " ") + "<b>" + theme.esc(root.evTitle(mb.ev)) + "</b>"
                    font.family: theme.font; font.pixelSize: 12; color: root.textOf(mb.ev, true)
                }
                FluentIcon {
                    id: mbSeries
                    visible: mb.ev.event_type === "occurrence" || mb.ev.event_type === "exception"
                    anchors.right: parent.right; anchors.rightMargin: 4; anchors.verticalCenter: parent.verticalCenter
                    name: mb.ev.event_type === "exception" ? "arrow-repeat-all-off-16" : "arrow-repeat-all-16"; size: 16; color: root.textOf(mb.ev, true)
                }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.peek(mb.ev, mb) }
                Accessible.role: Accessible.Button
                Accessible.name: (ev.subject || qsTr("Event")) + ", " + theme.dateTime(ev.start_utc)
            }
        }
    }

    // ── the peek card ───────────────────────────────────────────────────
    /// An event's card closed: the keyboard goes back to its event (or to
    /// the calendar), not to where it was before the card.
    function cardClosed(tile) {
        if (!root.visible) return
        if (tile && tile.visible) tile.forceActiveFocus()
        else root.forceActiveFocus()
    }
    property var pendingMeeting: null
    /// Show a meeting's card (from its chat's Meeting details): its week,
    /// then its card (with `page`, its event page: a channel meeting's
    /// calendar card). False when the calendar doesn't have it.
    /// Test hook (--meetings-pane-test): the event page's event.
    function addToCalendarForTest() { needForm().addToCalendar() }
    function openPageForTest() { const form = needForm(); return { open: formLayer.visible, subject: form.event.subject || "", calendar: form.event.calendar_id || "", readOnly: form.readOnly, mode: form.mode, team: form.teamCalendarEvent,
                                          organizer: form.event.organizer || "", forwardable: form.forwardable, required: form.required.map(p => p.name), optional: form.optional.map(p => p.name), body: (form.detail.body_html || "").length } }
    function pageFormForTest() { return needForm() }
    /// A meeting from a channel's Meetings pane (the team's group
    /// calendar's): its page from the team's calendar, as Teams opens it
    /// there even when the meeting is in your calendar too (winpc as its
    /// organizer and testpc2 as an invitee, 2026-11-29: Teams reads the
    /// team's event, `GET {mt}/v2.0/groups/smtp:<team>/calendars/events/<id>`).
    function showChannelMeeting(groupId, m) { showGroupMeeting(groupId, m) }
    /// A channel meeting that isn't in your calendar (the Meetings pane's
    /// meetings are the team's group calendar's): its page from the team's
    /// calendar, as Teams opens a channel event (calendarType Channel), with
    /// Add to calendar in place of the answers.
    function showGroupMeeting(groupId, m) {
        if (!groupId || !m || !m.id) return
        const s = new Date(m.start)
        if (!isNaN(s)) root.start = root.startFor(s)
        const j = /meetup-join\/([^/?]+)(?:\/([0-9]+))?/.exec(m.join_url || "")
        openPage({
            id: m.id, subject: m.subject || "", start_utc: m.start, end_utc: m.end, is_all_day: false,
            location: m.location || "", organizer: m.organizer_name || "", organizer_address: m.organizer_address || "",
            is_online_meeting: !!m.join_url, join_url: m.join_url || null, show_as: "busy", preview: "",
            // (You set it up: its editable page, as Teams opens yours.)
            is_organizer: !!m.organizer_mri && String(m.organizer_mri).toLowerCase() === String(backend.userMri || "").toLowerCase(),
            ical_uid: m.ical_uid || "", event_type: m.event_type || "singleInstance", series_master_id: m.series_master_id || "",
            response: "none", response_requested: false, attendees: [], is_cancelled: !!m.cancelled,
            categories: [], sensitivity: "normal", channel_id: j ? decodeURIComponent(j[1]) : "",
            channel_message_id: j && j[2] ? j[2] : "", calendar_id: "group:" + groupId,
            group_address: m.group_address || ""
        }, "")
    }
    function showMeeting(joinUrl, icalUid, startIso, page) {
        const e = root.events.find(x => (joinUrl && x.join_url === joinUrl) || (icalUid && x.ical_uid === icalUid))
        if (e) {
            const d = root.evStart(e)
            if (!isNaN(d)) root.start = root.startFor(d)
            pendingMeeting = null
            if (page) openPage(e, ""); else details.show(e, null)
            return true
        }
        const d = new Date(startIso || "")
        if (isNaN(d)) return false
        pendingMeeting = { joinUrl: joinUrl, icalUid: icalUid, page: !!page }
        root.start = root.startFor(d)
        return true
    }
    onEventsChanged: {
        if (pendingMeeting) {
            const p = pendingMeeting
            const e = root.events.find(x => (p.joinUrl && x.join_url === p.joinUrl) || (p.icalUid && x.ical_uid === p.icalUid))
            if (e) { pendingMeeting = null; if (p.page) openPage(e, ""); else details.show(e, null) }
        }
        // Keep an open card on the event's new state (after an answer).
        if (details.visible && details.ev.id) {
            const e = root.events.find(x => x.id === details.ev.id)
            if (e) details.ev = e
        }
        // (And a personal account's open event page: its RSVP names the
        // answer once the calendar has it.)
        if (personalLayer.visible && personalPage && personalPage.event && personalPage.event.id && !personalPage.editing) {
            const e = root.events.find(x => x.id === personalPage.event.id)
            if (e && e.response !== personalPage.event.response) personalPage.event = Object.assign({}, personalPage.event, { response: e.response })
        }
        if (personalPeek.visible && personalPeek.ev.id) {
            const e = root.events.find(x => x.id === personalPeek.ev.id)
            if (e && e.response !== personalPeek.ev.response) personalPeek.ev = Object.assign({}, personalPeek.ev, { response: e.response })
        }
    }
    /// Your meeting's attendee tracking line on the card, as Outlook's
    /// peek writes it (its AttendeeTrackingDetails): one or two attendees
    /// by name ("OST Test 2 didn't respond.", "A and B accepted.", two
    /// different answers side by side), more as counts in Outlook's order
    /// ("Accepted 1, Didn't respond 2"). The organizer and rooms don't count.
    function trackingLine(e) {
        const org = (e.organizer_address || "").toLowerCase()
        const meMail = (root.me.mail || "").toLowerCase()
        const people = (e.attendees || []).filter(a => a.kind !== "resource" && (a.address || "").toLowerCase() !== org)
        const answer = a => ({ accepted: "a", tentativelyAccepted: "t", declined: "d", following: "f" })[a.response] || "n"
        const nameOf = a => (a.address || "").toLowerCase() === meMail ? qsTr("You") : a.name || a.address
        const named = people.filter(a => !!a.name)
        // You first, as Outlook lists them.
        named.sort((a, b) => ((b.address || "").toLowerCase() === meMail) - ((a.address || "").toLowerCase() === meMail))
        const one = a => ({ a: qsTr("%1 accepted."), t: qsTr("%1 tentatively accepted."), d: qsTr("%1 declined."), f: qsTr("%1 is following.") })[answer(a)] || qsTr("%1 didn't respond.")
        if (named.length === 1) return one(named[0]).arg(nameOf(named[0]))
        if (named.length === 2) {
            const [a, b] = named
            if (answer(a) !== answer(b)) return one(a).arg(nameOf(a)) + " " + one(b).arg(nameOf(b))
            const two = ({ a: qsTr("%1 and %2 accepted."), t: qsTr("%1 and %2 tentatively accepted."), d: qsTr("%1 and %2 declined."), f: qsTr("%1 and %2 are following.") })[answer(a)] || qsTr("%1 and %2 didn't respond.")
            return two.arg(nameOf(a)).arg(nameOf(b))
        }
        const n = { a: 0, f: 0, t: 0, d: 0, n: 0 }
        for (const a of people) n[answer(a)]++
        const parts = []
        if (n.a) parts.push(qsTr("Accepted %1").arg(n.a))
        if (n.f) parts.push(qsTr("Following %1").arg(n.f))
        if (n.t) parts.push(qsTr("Tentative %1").arg(n.t))
        if (n.d) parts.push(qsTr("Declined %1").arg(n.d))
        if (n.n) parts.push(qsTr("Didn't respond %1").arg(n.n))
        return parts.length ? parts.reduce((x, y) => qsTr("%1, %2").arg(x).arg(y)) : ""
    }
    function responseLine(r) {
        return ({ accepted: qsTr("You accepted"), tentativelyAccepted: qsTr("You tentatively accepted"), declined: qsTr("You declined"), following: qsTr("You are following") })[r] || qsTr("You didn't respond")
    }
    Popup {
        id: details
        property var ev: ({})
        property bool confirming: false
        /// Cancelling your meeting: "single", or for a series "occurrence",
        /// "following" or "series" (the card's Cancel ▾).
        property string cancelScope: ""
        /// Cancel (a meeting: attendees or a channel) rather than Delete.
        readonly property bool cancels: !!(ev.attendees && ev.attendees.length) || !!ev.channel_id
        property bool changing: false
        property bool emailOrganizer: true
        readonly property bool invite: !!ev.id && ev.is_organizer === false && ev.response_requested !== false
        readonly property bool answered: ["accepted", "tentativelyAccepted", "declined", "following"].indexOf(ev.response) >= 0
        readonly property bool series: ev.event_type === "occurrence" || ev.event_type === "exception"
        readonly property bool live: !!ev.start_utc && root.now >= new Date(root.evStart(ev) - 5 * 60000) && root.now < root.evEnd(ev)
        // Teams' card takes the keyboard (an invitation's in its message
        // box, as Teams' card puts it there); Esc closes it and the focus
        // goes back to its event (Teams on the web, 2026-11-29).
        focus: true
        property Item tile: null
        onOpened: if (note.visible && note.enabled) note.forceActiveFocus()
        onClosed: { root.cardClosed(tile); tile = null }
        function show(e, item) {
            ev = e; confirming = false; cancelScope = ""; cancelNote.text = ""; changing = false; emailOrganizer = true; note.text = ""
            tile = item || null
            if (!item) { x = (root.width - width) / 2; y = 80; open(); return }
            const p = item.mapToItem(root, 0, 0)
            x = p.x - width - 8 >= 0 ? p.x - width - 8 : Math.min(root.width - width - 8, p.x + item.width + 8)
            y = Math.max(8, Math.min(root.height - implicitHeight - 8, p.y - 8))
            open()
        }
        /// The cancel message in place of Edit and Cancel; the card keeps
        /// its bottom edge, as Teams' does.
        function beginCancel(scope) {
            const bottom = y + height
            cancelNote.text = ""; cancelScope = scope
            // (A series' choice puts the cursor in the message; an event
            // that doesn't repeat doesn't.)
            Qt.callLater(() => { y = Math.max(8, bottom - implicitHeight); if (scope !== "single") cancelNote.forceActiveFocus() })
        }
        function endCancel() {
            const bottom = y + height
            cancelScope = ""
            Qt.callLater(() => { y = Math.max(8, Math.min(root.height - implicitHeight - 8, bottom - implicitHeight)) })
        }
        /// Send: Outlook's CancelCalendarEvent with the scope and message.
        function sendCancel() {
            const e = root.withTeam(ev)
            root.calendarAction("cancel", JSON.stringify({ event: e, teamId: e.team_id || "", note: cancelNote.text.trim(), scope: cancelScope === "single" ? "" : cancelScope }))
            close()
        }
        /// Answer (Teams: RespondToCalendarEvent); a series answer goes to its series.
        function respond(response, wholeSeries, msg) {
            const id = wholeSeries && ev.series_master_id ? ev.series_master_id : ev.id
            root.calendarAction("respond", JSON.stringify({ id: id, event: { id: ev.id, ical_uid: ev.ical_uid, event_type: ev.event_type, start_utc: ev.start_utc, series_master_id: ev.series_master_id }, series: !!wholeSeries, response: response, send: emailOrganizer, note: msg !== undefined ? msg : note.text }))
            close()
        }
        width: 392; padding: 0
        background: Rectangle {
            radius: 4; color: theme.menu; border.color: theme.pick(theme.dividerSoft, "#141414", "#5C5C5C")
            Rectangle { width: parent.width; height: 4; radius: 2; color: root.calPrimary }
        }
        contentItem: Column {
            topPadding: 17; bottomPadding: 16; leftPadding: 17; rightPadding: 17
            spacing: 0
            Item {
                width: 358; height: Math.max(36, titleText.height)
                // The event's charm before the title (24 px, brand; the
                // title then 40 further in), as Teams' card shows it.
                readonly property var charm: { const n = root.charmOf(details.ev); return n ? root.charms.find(x => x[0] === n) : null }
                FluentIcon { visible: !!parent.charm; x: -1; y: 4; size: 24; name: parent.charm ? parent.charm[2] : ""; color: theme.pick("#5B5FC7", "#7F85F5", "#FFFFFF") }
                Text {
                    id: titleText
                    x: parent.charm ? 39 : 0
                    width: parent.width - 32 - x; wrapMode: Text.Wrap
                    textFormat: Text.PlainText
                    text: root.evTitle(details.ev)
                    font.family: theme.font; font.pixelSize: 21; font.weight: Font.DemiBold; color: theme.pick(theme.text, "#ADADAD", "#FFFFFF")
                }
                NavButton {
                    visible: !details.ev.free_busy
                    anchors.right: parent.right; y: 2; width: 24; height: 24; iconSize: 16
                    icon: "open-20"; tip: qsTr("View event")
                    onClicked: { const e = details.ev; details.close(); root.openPage(e) }
                }
            }
            // "Now" for a meeting that's on.
            Row {
                visible: details.live
                height: 24; spacing: 4
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "clock-20"; size: 12; color: theme.brand }
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Now"); font.family: theme.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: theme.brand }
            }
            Item { width: 1; height: 16 }
            Row {
                visible: !!details.ev.join_url
                spacing: 5
                // Join ▾ (a split button: Join 77 wide, then a 24 px ▾ part
                // 1 after it with Join Teams meeting and Copy join link).
                Row {
                    spacing: 1
                    CardButton {
                        primary: true; icon: "video-20"; label: qsTr("Join"); minWidth: 77
                        onClicked: { root.joinMeeting(details.ev.join_url, details.ev.subject || qsTr("Meeting")); details.close() }
                    }
                    Rectangle {
                        id: joinMore
                        width: 24; height: 32; radius: 4
                        color: jmh.hovered ? theme.brandHover : theme.brandFill
                        FluentIcon { anchors.centerIn: parent; name: "chevron-down-12"; size: 12; color: theme.onFill(joinMore, "white") }
                        HoverHandler { id: jmh; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: joinMenu.openFor(joinMore) }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("More join options")
                    }
                }
                CardButton {
                    icon: "chat-20"; label: qsTr("Chat"); minWidth: 96
                    onClicked: { root.openMeetingChat(details.ev.join_url, details.ev.subject || qsTr("Meeting")); details.close() }
                    Accessible.name: qsTr("Chat with participants")
                }
            }
            Item { visible: !!details.ev.join_url; width: 1; height: 16 }
            Rectangle { width: 358; height: 1; color: root.cardLine }
            // The rows as Outlook's card lays them out (Teams desktop, winpc
            // 2026-11-23): each under a line from 51 (the first under the
            // title's): the time 17 under it and 7 above the next line, the
            // location 9 and 9 (no place: "Add a room with Copilot" in its
            // place), who organised or invited you, "Prepare for this
            // meeting", then the description 13 under its line and 11 above
            // the next.
            DetailRow {
                line: false; textTop: 17; bottomGap: 7
                icon: "clock-20"
                text: {
                    const e = details.ev
                    if (!e.start_utc) return ""
                    const s = root.evStart(e), en = root.evEnd(e)
                    const d = theme.fmtDate(s, "ddd") + " " + theme.fmtDate(s, "M/d/yyyy")
                    let t = e.is_all_day ? d + " " + qsTr("All day") : root.sameDay(s, new Date(en - 1)) ? d + " " + theme.time(s) + " - " + theme.time(en)
                        : d + " " + theme.time(s) + " - " + theme.fmtDate(en, "ddd") + " " + theme.fmtDate(en, "M/d/yyyy") + " " + theme.time(en)
                    return t
                }
                suffix: details.series ? qsTr("Series") : ""
            }
            // Your meeting: each proposed time under the time, as Teams'
            // card shows it: "{name} proposed new time" (12 px brand),
            // then the time (12 px #616161) and Accept (14/600 brand).
            Repeater {
                model: details.ev.is_organizer ? (details.ev.attendees || []).filter(a => !!a.proposed_start) : []
                Column {
                    id: proposal
                    required property var modelData
                    x: 35; topPadding: -8; bottomPadding: 8; spacing: 4
                    Text {
                        textFormat: Text.PlainText
                        text: qsTr("%1 proposed new time").arg(proposal.modelData.name || proposal.modelData.address)
                        font.family: theme.font; font.pixelSize: 12; color: theme.brand
                        HoverHandler { cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: { const e = details.ev; details.close(); root.openPage(e) } }
                        Accessible.role: Accessible.Button; Accessible.name: text
                    }
                    Row {
                        spacing: 8
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            textFormat: Text.PlainText
                            text: theme.fmtDate(new Date(proposal.modelData.proposed_start), "ddd M/d/yyyy") + " " + theme.time(new Date(proposal.modelData.proposed_start)) + " - " + theme.time(new Date(proposal.modelData.proposed_end))
                            font.family: theme.font; font.pixelSize: 12; color: theme.textSecondary
                        }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            text: qsTr("Accept")
                            font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.brand
                            HoverHandler { cursorShape: Qt.PointingHandCursor }
                            // Accepting moves the meeting to the proposed time.
                            TapHandler { onTapped: { root.updateEvent(details.ev.id, details.ev.subject || "", proposal.modelData.proposed_start, proposal.modelData.proposed_end); details.close() } }
                            Accessible.role: Accessible.Button; Accessible.name: qsTr("Accept the proposed time")
                        }
                    }
                }
            }
            // The place; with no place, Copilot's "Add a room with Copilot"
            // in its stead (14/20 #4F52B2) for a meeting. A Teams meeting
            // (its place "Microsoft Teams Meeting") says "No location
            // added" with the link under it (winpc, 2026-11-23).
            DetailRow {
                readonly property bool teamsPlace: !!details.ev.is_online_meeting && details.ev.location === "Microsoft Teams Meeting"
                readonly property bool noPlace: !details.ev.location || teamsPlace
                readonly property bool copilotRoom: noPlace && root.copilotEntries && (root.evIsMeeting(details.ev) || !!details.ev.is_online_meeting)
                icon: "location-20"
                link: copilotRoom && !teamsPlace
                linkBelow: copilotRoom && teamsPlace ? qsTr("Add a room with Copilot") : ""
                text: link ? qsTr("Add a room with Copilot") : noPlace ? qsTr("No location added") : details.ev.location
                onClicked: root.askCopilot("Add a room")
            }
            // Who invited you (or the channel), and your answer.
            Item {
                visible: !!details.ev.id && !details.ev.is_organizer
                width: 358; height: visible ? 52 : 0
                Rectangle { y: 0; x: 34; width: 324; height: 1; color: root.cardLine }
                Avatar { x: 0; y: 14; size: 24; name: (details.ev.channel_id ? (root.withTeam(details.ev).team_name || details.ev.organizer) : details.ev.organizer) || ""; photoId: details.ev.channel_id ? (root.withTeam(details.ev).team_id ? "team:" + root.withTeam(details.ev).team_id : "") : details.ev.organizer_address ? "mail:" + details.ev.organizer_address : "" }
                Text {
                    x: 36; y: 14; width: 322; elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: details.ev.channel_id ? qsTr("%1 in the channel %2").arg(root.withTeam(details.ev).team_name || details.ev.organizer).arg(root.withTeam(details.ev).channel_name || "") : qsTr("%1 invited you.").arg(details.ev.organizer || qsTr("Someone"))
                    font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary
                }
                Text { x: 36; y: 38; textFormat: Text.PlainText; text: root.responseLine(details.ev.response); font.family: theme.font; font.pixelSize: 12; color: theme.textSecondary }
            }
            // Your meeting: "You're the organizer." with your picture, and
            // who answered under it (Outlook's PeekEventOrganizerRow, for a
            // meeting that isn't a draft; the tracking while it asks for
            // answers and isn't canceled). Measured on winpc 2026-11-23:
            // 13 under the line, the 24 px picture and 14 px text in a 24
            // row, the tracking 12/16 under it, 12 above the next line.
            Item {
                id: orgRow
                readonly property string tracking: details.ev.response_requested !== false && !details.ev.is_cancelled ? root.trackingLine(details.ev) : ""
                visible: !!details.ev.id && details.ev.is_organizer === true && root.evIsMeeting(details.ev) && !details.ev.is_draft
                width: 358; height: visible ? (tracking ? 67 : 50) : 0
                Rectangle { y: 0; x: 34; width: 324; height: 1; color: root.cardLine }
                Avatar { x: 0; y: 14; size: 24; name: root.me.name || ""; photoId: "me" }
                Text {
                    x: 36; y: 14; width: 322; height: 24; elide: Text.ElideRight
                    text: qsTr("You're the organizer.")
                    font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary
                }
                Text {
                    visible: !!orgRow.tracking
                    x: 36; y: 38; width: 322; height: 16; elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: orgRow.tracking
                    font.family: theme.font; font.pixelSize: 12; color: theme.textSecondary
                    Accessible.name: qsTr("Attendee tracking") + ": " + text
                }
            }
            // Copilot: "Prepare for this meeting" (a 32 px outlined button,
            // padding 0 20, #BDBDBD edge, 14/600 #616161) after who
            // organised or invited you: 10 under its line, the glyph 14, 9
            // above the next line.
            Item {
                visible: root.copilotEntries && (root.evIsMeeting(details.ev) || !!details.ev.is_online_meeting)
                width: 358; height: visible ? 51 : 0
                Rectangle { x: 34; width: 324; height: 1; color: root.cardLine }
                FluentIcon { x: 2; y: 14; name: "calendar-sparkle-20"; size: 20; color: theme.textSecondary }
                Rectangle {
                    id: prepBtn
                    x: 35; y: 10; width: prepText.implicitWidth + 40; height: 32; radius: 4
                    color: prepHover.hovered ? theme.rowHover : theme.surface
                    border.width: 0.67; border.color: theme.pick("#BDBDBD", "#666666", "#FFFFFF")
                    Text { id: prepText; anchors.centerIn: parent; text: qsTr("Prepare for this meeting"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.onFill(prepBtn, theme.textSecondary) }
                    HoverHandler { id: prepHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.askCopilot("Prepare for this meeting") }
                    Accessible.role: Accessible.Button; Accessible.name: prepText.text
                }
            }
            // The description, after Prepare for this meeting.
            DetailRow {
                // (A Teams meeting's join details, from the line of
                // underscores on, aren't shown: Teams' card leaves them out.)
                readonly property string own: (details.ev.preview || "").replace(/_{4,}[\s\S]*$/, "").replace(/\s+/g, " ").trim()
                visible: !!own
                textTop: 13; iconTop: 14; bottomGap: 11
                icon: "text-description-20"
                text: own
                lines: 5
            }
            // Your answer, as Teams' card asks for it.
            Column {
                visible: details.invite && !details.ev.is_cancelled && (!details.answered || details.changing)
                topPadding: 12; spacing: 8
                Row {
                    spacing: 12
                    FluentIcon { name: "calendar-person-20"; size: 17; color: theme.textSecondary }
                    Rectangle {
                        id: emailBox
                        width: 20; height: 20; radius: 2
                        color: details.emailOrganizer ? theme.brandFill : "transparent"
                        border.color: details.emailOrganizer ? theme.brandFill : theme.textSecondary
                        FluentIcon { visible: details.emailOrganizer; anchors.centerIn: parent; name: "checkmark-12"; size: 14; color: theme.onFill(emailBox, "white") }
                        TapHandler { onTapped: details.emailOrganizer = !details.emailOrganizer }
                        Accessible.role: Accessible.CheckBox
                        Accessible.name: qsTr("Email organizer")
                        Accessible.checked: details.emailOrganizer
                    }
                    Text { text: qsTr("Email organizer"); font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary }
                }
                Rectangle {
                    x: 37; width: 309; height: 31
                    color: theme.menu; border.color: note.activeFocus ? theme.brand : root.cardLine
                    TextInput {
                        id: note
                        x: 8; width: parent.width - 16; anchors.verticalCenter: parent.verticalCenter
                        enabled: details.emailOrganizer
                        font.family: theme.font; font.pixelSize: 14; color: theme.text; clip: true
                        Text { visible: !note.text; text: qsTr("Add a message (optional)"); color: theme.textSecondary; font: note.font }
                    }
                    Accessible.role: Accessible.EditableText
                    Accessible.name: qsTr("Add a message (optional)")
                }
                Row {
                    x: 37; spacing: 6
                    Repeater {
                        model: [{ r: "Accept", t: qsTr("Accept"), icon: "checkmark-20", c: "#498205" }, { r: "Decline", t: qsTr("Decline"), icon: "dismiss-20", c: "#E81123" }, { r: "Tentative", t: qsTr("Tentative"), icon: "question-20", c: "#881798" }]
                        Rectangle {
                            id: rb
                            required property var modelData
                            width: rbRow.implicitWidth + 18; height: 32; radius: 2
                            color: rbh.hovered ? theme.rowHover : modelData.r === "Accept" ? theme.pick("#FAFAFA", "#1F1F1F", "#000000") : theme.menu
                            border.color: theme.pick("#BDBDBD", "#666666", "#FFFFFF")
                            Row {
                                id: rbRow
                                anchors.centerIn: parent; spacing: 8
                                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: rb.modelData.icon; size: 16; color: theme.hc(rb.modelData.c, "#FFFFFF") }
                                Text { visible: !details.series || rb.modelData.r !== "Tentative"; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: rb.modelData.t; font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary }
                                FluentIcon { visible: details.series; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 12; color: theme.textSecondary }
                            }
                            HoverHandler { id: rbh; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: details.series ? scopeMenu.openFor(rb.modelData.r, rb) : details.respond(rb.modelData.r, false) }
                            Accessible.role: Accessible.Button
                            Accessible.name: modelData.t
                        }
                    }
                }
            }
            // Answered: the answer and Change.
            Row {
                visible: details.invite && details.answered && !details.changing
                topPadding: 12; spacing: 12
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "calendar-person-20"; size: 17; color: theme.textSecondary }
                FluentIcon {
                    anchors.verticalCenter: parent.verticalCenter; size: 16
                    name: ({ accepted: "checkmark-20", declined: "dismiss-20", tentativelyAccepted: "question-20" })[details.ev.response] || "star-20"
                    color: theme.hc(({ accepted: "#498205", declined: "#E81123", tentativelyAccepted: "#881798" })[details.ev.response] || "#5B5FC7", "#FFFFFF")
                }
                Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: ({ accepted: qsTr("Accepted"), declined: qsTr("Declined"), tentativelyAccepted: qsTr("Tentative"), following: qsTr("Following") })[details.ev.response] || ""; font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary }
                Text {
                    anchors.verticalCenter: parent.verticalCenter; text: qsTr("Change"); font.family: theme.font; font.pixelSize: 14; color: theme.brand
                    TapHandler { onTapped: details.changing = true }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Change")
                }
            }
            // Your event: Edit (for a series ▾ This event / This and all
            // following events / All events in the series) and Cancel (for
            // a series ▾ with the same three), 20 under a line and 30 above
            // the card's edge.
            Item {
                visible: details.ev.is_organizer === true && !details.confirming && !details.cancelScope
                width: 358; height: visible ? 66 : 0
                Rectangle { x: 34; width: 324; height: 1; color: root.cardLine }
                Row {
                    x: 34; y: 20; spacing: 6
                    CardButton {
                        id: editBtn
                        icon: "edit-20"; iconColor: theme.pick("#5B5FC7", theme.textStrong, "#0F6ABA"); label: qsTr("Edit")
                        chevron: details.series
                        onClicked: { if (details.series) editScopeMenu.openFor(editBtn); else { const e = details.ev; details.close(); root.openPage(e) } }
                    }
                    CardButton {
                        id: cancelBtn
                        icon: "calendar-cancel-20"; iconColor: theme.pick("#E81123", "#C50F1F", "#E81123")
                        label: details.cancels ? qsTr("Cancel") : qsTr("Delete")
                        chevron: details.cancels && details.series
                        onClicked: {
                            if (!details.cancels) details.confirming = true
                            else if (details.series) cancelScopeMenu.openFor(cancelBtn)
                            else details.beginCancel("single")
                        }
                    }
                }
            }
            // Cancel (Teams desktop, winpc 2026-11-23): the Edit and Cancel
            // row turns into "Cancel … and notify attendees" (14/600
            // #616161, its glyph 17 px #A4262C) 16 under the line, the
            // message box 8 under it (320 x 72 at 39, a 0.67 #616161 edge,
            // padding 12), then Send and Discard 12 under the box; the card
            // keeps its bottom edge and grows upwards.
            Item {
                id: cancelCompose
                visible: !!details.cancelScope
                width: 358; height: visible ? cancelButtons.y + 32 : 0
                Rectangle { x: 34; width: 324; height: 1; color: root.cardLine }
                FluentIcon { x: -1; y: cancelHead.y + (cancelHead.height - 17) / 2; name: "calendar-cancel-20"; size: 17; color: theme.hc("#A4262C", "#FFFFFF") }
                Text {
                    id: cancelHead
                    x: 24; y: 16; width: 342; wrapMode: Text.Wrap
                    text: details.cancelScope === "following" ? qsTr("Cancel this and all following events and notify attendees")
                        : details.cancelScope === "series" ? qsTr("Cancel all events in the series and notify attendees")
                        : details.cancelScope === "occurrence" ? qsTr("Cancel this event and notify attendees")
                        : qsTr("Cancel event and notify attendees")
                    font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; lineHeight: 17; lineHeightMode: Text.FixedHeight
                    color: theme.textSecondary
                }
                Rectangle {
                    id: cancelBox
                    x: 22; y: cancelHead.y + cancelHead.lineCount * 17 + 8; width: 320; height: 72
                    // (#616161 while typing, else #D1D1D1.)
                    color: theme.menu; border.width: 0.67; border.color: cancelNote.activeFocus ? theme.textSecondary : theme.stroke
                    Flickable {
                        id: cancelFlick
                        x: 12; y: 12; width: parent.width - 24; height: parent.height - 24
                        contentHeight: cancelNote.implicitHeight; clip: true
                        boundsBehavior: Flickable.StopAtBounds
                        TextEdit {
                            id: cancelNote
                            width: cancelFlick.width; wrapMode: TextEdit.Wrap
                            font.family: theme.font; font.pixelSize: 14; color: theme.text; selectByMouse: true
                            onCursorRectangleChanged: if (cursorRectangle.y + cursorRectangle.height > cancelFlick.contentY + cancelFlick.height) cancelFlick.contentY = cursorRectangle.y + cursorRectangle.height - cancelFlick.height
                            Accessible.role: Accessible.EditableText
                            Accessible.name: cancelHead.text + ", " + qsTr("Add an optional message.")
                            Text { visible: !cancelNote.text; text: qsTr("Add a message (optional)"); color: theme.textSecondary; font: cancelNote.font }
                        }
                    }
                }
                Row {
                    id: cancelButtons
                    x: 22; y: cancelBox.y + cancelBox.height + 12; spacing: 12
                    ComposeButton { primary: true; icon: "send-20"; label: qsTr("Send"); onClicked: details.sendCancel() }
                    ComposeButton { icon: "delete-20"; label: qsTr("Discard"); onClicked: details.endCancel() }
                }
            }
            // Delete an appointment (no attendees).
            Column {
                visible: details.confirming
                topPadding: 14; spacing: 10
                Text {
                    width: 358; wrapMode: Text.Wrap
                    text: qsTr("Delete this event?")
                    font.family: theme.font; font.pixelSize: theme.base; font.weight: Font.DemiBold; color: theme.text
                }
                Row {
                    spacing: 8
                    CardButton { danger: true; label: qsTr("Delete"); onClicked: { root.deleteEvent(details.ev.id); details.close() } }
                    CardButton { label: qsTr("Keep it"); onClicked: details.confirming = false }
                }
            }
        }
    }
    // A series answer: this event or the whole series.
    // Copilot's prompts under a meeting's card (a separate surface 4 below
    // it: Copilot's glyph at 12, chips 25.33 tall 8 apart at 40, padding 2
    // 8, radius 8, a #D1D1D1 edge, 14/20).
    Popup {
        id: cardPrompts
        visible: details.visible && root.copilotEntries && (root.evIsMeeting(details.ev) || !!details.ev.is_online_meeting)
        x: details.x; y: details.y + details.height + 4
        width: details.width; padding: 0
        closePolicy: Popup.NoAutoClose
        height: promptCol.implicitHeight + 16.5
        background: FluentSurface { depth: 16; radius: 4 }
        contentItem: Item {
            FluentIcon { x: 12; y: 12.5; name: "mo-copilot"; size: 16; color: theme.textSecondary }
            Column {
                id: promptCol
                x: 40; y: 8.5; spacing: 8
                Repeater {
                    // (Not "What are key talking points?" once the meeting
                    // is on, as Teams' card.)
                    model: (details.live ? [] : [{ k: "What are key talking points?", t: qsTr("What are key talking points?") }]).concat([{ k: "What are the anticipated outcomes?", t: qsTr("What are the anticipated outcomes?") }, { k: "What will this meeting cover?", t: qsTr("What will this meeting cover?") }])
                    Rectangle {
                        id: chipP
                        required property var modelData
                        width: chipPText.implicitWidth + 16; height: 25.33; radius: 8
                        color: chipPHover.hovered ? theme.rowHover : theme.surface
                        border.width: 0.67; border.color: theme.stroke
                        Text { id: chipPText; anchors.centerIn: parent; textFormat: Text.PlainText; text: chipP.modelData.t; font.family: theme.font; font.pixelSize: 14; color: theme.onFill(chipP, theme.text) }
                        HoverHandler { id: chipPHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.askCopilot(chipP.modelData.k) }
                        Accessible.role: Accessible.Button; Accessible.name: chipP.modelData.t
                    }
                }
            }
        }
    }
    /// Copilot's entry points show for a Copilot licence (Teams' calendar:
    /// the Copilot button, the card's room, prepare and prompt rows).
    property bool copilotEntries: false
    function askCopilot(prompt) { details.close(); openCopilotWith(prompt, true) }
    // A suggestion or prompt goes to Copilot as Teams' calendar hands it
    // over: the pane's host sends updatePromptInputData {promptText,
    // correlationId, promptTimestamp, isDraft (not to be sent yet)} once the
    // pane is ready.
    property bool copilotReady: false
    property var copilotPending: null
    // The prompt each suggestion sends (Outlook's calendar strings).
    readonly property var copilotPrompts: ({
        "Find my next one-on-one with": ["When is my next one-on-one with /", false],
        "Show me meetings I haven't responded to next week": ["Show me meetings I haven't responded to next week? Don't offer to respond on my behalf", true],
        "What are the top three things I should focus on right now?": ["Look through all my emails, chats and meetings and let me know what are the top 3 things I need to get done in the future.", true],
        "Schedule 1 hour of focus time": ["Schedule 1 hour of focus time for me in the next week", true],
        "What are the anticipated outcomes?": ["For this meeting, search across all enterprise data (agenda, documents, chats, emails), gather only relevant information, and infer anticipated end-of-meeting outcomes to propose.", true]
    })
    function openCopilotWith(label, execute) {
        const p = copilotPrompts[label]
        copilotPending = { promptText: p ? p[0] : label, isDraft: p ? !p[1] : !execute }
        copilotOpen = true
        if (copilotReady) sendCopilotPrompt()
    }
    function sendCopilotPrompt() {
        if (!copilotPending || !copilotHost.item) return
        const d = Object.assign({ correlationId: guid(), promptTimestamp: new Date().toISOString(), queryAnnotations: [], rawEntityData: [], focusOnLoadTarget: "Compose" }, copilotPending)
        copilotPending = null
        copilotHost.item.sendFrameMessage("updatePromptInputData", [d])
    }
    // Propose new time where Outlook's own form can't be hosted (no
    // browser sign-in): its "Propose new time:" with the time, the answer
    // (Tentative or Decline), an optional message, Send.
    Dialog600 {
        id: proposeDialog
        property var ev: ({})
        property string response: "Tentative"
        property date day: new Date()
        property int startMin: 0
        property int minutes: 30
        function openFor(e, r) {
            ev = e; response = r
            const s = new Date(e.start_utc), en = new Date(e.end_utc)
            day = root.midnight(s); startMin = s.getHours() * 60 + s.getMinutes()
            minutes = Math.max(15, Math.round((en - s) / 60000))
            proposeNote.text = ""
            open()
        }
        readonly property date startAt: { const d = new Date(day); d.setHours(0, startMin, 0, 0); return d }
        readonly property date endAt: new Date(startAt.getTime() + minutes * 60000)
        function send() {
            root.calendarAction("propose", JSON.stringify({ event: { id: ev.id, ical_uid: ev.ical_uid, event_type: ev.event_type, start_utc: ev.start_utc },
                response: response, start: root.isoLocal(startAt), end: root.isoLocal(endAt), send: true, note: proposeNote.text }))
        }
        readonly property var times: { const out = []; for (let m = 0; m < 1440; m += 30) { const d = new Date(2000, 0, 1, 0, m); out.push([String(m), theme.time(d)]) } return out }
        contentItem: Column {
            spacing: 16
            Text { text: qsTr("Propose new time"); font.family: theme.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: theme.text; Accessible.role: Accessible.Heading; Accessible.name: text }
            Text { width: 550; elide: Text.ElideRight; textFormat: Text.PlainText; text: proposeDialog.ev.subject || ""; font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary }
            Row {
                spacing: 8
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Propose new time:"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.text }
                DatePickerField { width: 150; date: proposeDialog.day; onPicked: d => proposeDialog.day = root.midnight(d) }
                Dropdown { width: 120; label: theme.time(proposeDialog.startAt); options: proposeDialog.times; accessibleName: qsTr("Start time"); onPicked: c => proposeDialog.startMin = parseInt(c) }
                Dropdown { width: 120; label: theme.time(proposeDialog.endAt); accessibleName: qsTr("End time")
                    options: proposeDialog.times.filter(t => parseInt(t[0]) > proposeDialog.startMin); onPicked: c => proposeDialog.minutes = parseInt(c) - proposeDialog.startMin }
            }
            Dropdown {
                width: 180; label: proposeDialog.response === "Decline" ? qsTr("Decline") : qsTr("Tentative"); accessibleName: qsTr("Response")
                options: [["Tentative", qsTr("Tentative")], ["Decline", qsTr("Decline")]]
                onPicked: c => proposeDialog.response = c
            }
            Field600 { id: proposeNote; hint: qsTr("Add a message (optional)") }
            Row {
                anchors.right: parent.right; spacing: 8
                CardButton { label: qsTr("Cancel"); onClicked: proposeDialog.close() }
                CardButton { primary: true; icon: "send-20"; label: qsTr("Send"); onClicked: proposeDialog.send() }
            }
        }
    }
    // An event's right-click menu, as Teams' calendar (Outlook's
    // CalendarItemContextMenu): the Teams meeting's Join, Chat with
    // participants and Copy meeting link; Print; your answer (Accept,
    // Decline, Tentative, Propose new time) and Forward when invited;
    // Charm, Show as, Categorize and Private; Duplicate event, Save as
    // .ics and Delete. Print, Propose new time, Forward, Duplicate and
    // Save as .ics open Outlook's own forms, as Teams does.
    MenuPopup {
        id: tileMenu
        property var ev: ({})
        function openFor(e, item, px, py) {
            // (someone's free/busy has nothing to act on)
            if (e && e.free_busy) return
            ev = e; parent = item; x = px; y = py
            items = build(e)
            open()
        }
        perItemIcons: true
        submenuMinWidth: 0
        function build(e) {
            const invited = e.is_organizer === false
            const r = e.response || ""
            const out = []
            if (e.join_url) out.push({ label: qsTr("Join Teams meeting"), icon: "video-20", act: "join" }, { label: qsTr("Chat with participants"), icon: "chat-20", act: "chat" }, { label: qsTr("Copy meeting link"), icon: "link-20", act: "copy" }, { separator: true })
            out.push({ label: qsTr("Print"), icon: "print-20", act: "owa:Print" }, { separator: true })
            if (invited) {
                out.push({ label: qsTr("Accept"), icon: "checkmark-20", checked: r === "accepted", act: "rsvp:Accept" },
                         { label: qsTr("Decline"), icon: "dismiss-20", checked: r === "declined", act: "rsvp:Decline" },
                         { label: qsTr("Tentative"), icon: "question-20", checked: r === "tentativelyAccepted", act: "rsvp:Tentative" })
                if (e.allow_new_time_proposals !== false) out.push({ label: qsTr("Propose new time"), icon: "calendar-arrow-right-20", act: "owa:Propose new time" })
                out.push({ label: qsTr("Forward"), icon: "arrow-forward-20", act: "owa:Forward" }, { separator: true })
            }
            const shows = [["free", qsTr("Free")], ["workingElsewhere", qsTr("Working elsewhere")], ["tentative", qsTr("Tentative")], ["busy", qsTr("Busy")], ["oof", qsTr("Away")]]
            // Charm › opens the charm picker beside it (Outlook's CharmPicker).
            out.push({ label: qsTr("Charm"), icon: root.charmOf(e) ? root.charmMenuIcon(root.charmOf(e)) : "emoji-20", chevron: true, flyout: true },
                     { label: qsTr("Show as"), icon: "status-20", submenu: shows.map(x => ({ label: x[1], checked: e.show_as === x[0], act: "showAs:" + x[0] })) },
                     { label: qsTr("Categorize"), icon: "tag-20", submenu: root.categories.map(c => ({ label: c.name, tag: root.categoryTag(c.color), checked: (e.categories || []).indexOf(c.name) >= 0, act: "cat:" + c.name })) },
                     { label: qsTr("Private"), icon: "lock-closed-20", checked: e.sensitivity === "private", act: "private" })
            // Instructions › (Copilot's calendar instructions, for a Copilot
            // user): Create instruction (not on your own meetings) hands
            // Copilot "Always {accept|follow|decline} meeting from {organizer}"
            // to finish; Manage instructions opens Outlook's Calendar
            // settings at Calendar instructions.
            if (copilotEntries && !e.is_draft) {
                const sub = []
                if (invited) sub.push({ label: qsTr("Create instruction"), act: "instr:create" })
                sub.push({ label: qsTr("Manage instructions"), act: "instr:manage" })
                out.push({ label: qsTr("Instructions"), icon: "calendar-sparkle-20", submenu: sub })
            }
            out.push({ separator: true },
                     { label: qsTr("Duplicate event"), icon: "copy-20", act: "owa:Duplicate" },
                     { label: qsTr("Save as .ics"), icon: "arrow-download-20", act: "owa:Save as .ics" },
                     { label: qsTr("Delete"), icon: "delete-20", act: "delete" })
            return out
        }
        onPicked: i => root.tileAct(ev, items[i].act)
        onSubPicked: (i, j) => root.tileAct(ev, items[i].submenu[j].act)
        onFlyoutRequested: (i, row) => {
            if (i < 0 || !row) { tileCharms.close(); return }
            const p = row.mapToItem(root, row.width + 8, 0)
            tileCharms.x = p.x + tileCharms.width > root.width - 8 ? row.mapToItem(root, 0, 0).x - tileCharms.width - 8 : p.x
            tileCharms.y = Math.max(8, Math.min(root.height - tileCharms.height - 8, p.y))
            tileCharms.open()
        }
        onClosed: tileCharms.close()
    }
    // An event's charm: Outlook names it ("Plane"); the picker's ids.
    function charmOf(e) {
        const c = (e && e.charm) || ""
        if (!c) return 0
        if (/^[0-9]+$/.test(c)) return parseInt(c)
        const k = c.toLowerCase(), hit = charms.find(x => x[1].replace(/[^A-Za-z]/g, "").toLowerCase() === k)
        return hit ? hit[0] : 0
    }
    Popup {
        id: tileCharms
        parent: root
        padding: 4; width: 454; height: 112
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        background: FluentSurface { depth: 16; radius: 4 }
        contentItem: Grid {
            columns: 12; spacing: 4
            Repeater {
                model: root.charms
                Rectangle {
                    id: tcCell
                    required property var modelData
                    width: 32; height: 32; radius: 2
                    color: root.charmOf(tileMenu.ev) === modelData[0] ? theme.pick("#DCDFFA", "#2F2F4A", "#1AEBFF") : tcHover.hovered ? theme.rowHover : "transparent"
                    FluentIcon { anchors.centerIn: parent; name: tcCell.modelData[2] || "prohibited-20"; size: 17; color: theme.onFill(tcCell, theme.textSecondary) }
                    HoverHandler { id: tcHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { const e = tileMenu.ev; tileCharms.close(); tileMenu.close(); root.tileAct(e, "charm:" + tcCell.modelData[0]) } }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("%1 icon").arg(tcCell.modelData[3])
                }
            }
        }
    }
    function tileCharmsForTest() { return tileCharms }
    function tileAct(e, a) {
        if (!a) return
        const id = e.id
        if (a === "join") root.joinMeeting(e.join_url, e.subject || qsTr("Meeting"))
        else if (a === "chat") root.openMeetingChat(e.join_url, e.subject || qsTr("Meeting"))
        else if (a === "copy") backend.copyText(e.join_url)
        else if (a === "owa:Propose new time" && !objectId) proposeDialog.openFor(e, "Tentative")
        else if (a.startsWith("owa:")) openOwaItem(e, a.slice(4))
        else if (a.startsWith("rsvp:")) calendarAction("respond", JSON.stringify({ id: id, event: { id: id, ical_uid: e.ical_uid, event_type: e.event_type, start_utc: e.start_utc, series_master_id: e.series_master_id }, series: false, response: a.slice(5), send: true, note: "" }))
        else if (a.startsWith("charm:")) calendarAction("charm", JSON.stringify({ id: id, charm: parseInt(a.slice(6)) }))
        else if (a.startsWith("showAs:")) calendarAction("patchEvent", JSON.stringify({ id: id, patch: { showAs: a.slice(7) } }))
        else if (a.startsWith("cat:")) {
            const c = (e.categories || []).slice(), n = a.slice(4), k = c.indexOf(n)
            if (k >= 0) c.splice(k, 1); else c.push(n)
            calendarAction("patchEvent", JSON.stringify({ id: id, patch: { categories: c } }))
        }
        else if (a === "private") calendarAction("patchEvent", JSON.stringify({ id: id, patch: { sensitivity: e.sensitivity === "private" ? "normal" : "private" } }))
        else if (a === "delete") { details.show(e, null); if (details.cancels && e.is_organizer) details.beginCancel(details.series ? "occurrence" : "single"); else details.confirming = true }
        else if (a === "instr:manage") openOutlookCommand(["Calendar settings", "Calendar instructions"])
        else if (a === "instr:create") {
            const verb = e.response === "tentativelyAccepted" ? "follow" : e.response === "declined" ? "decline" : "accept"
            if (e.is_cancelled) openCopilotWith("Automatically delete canceled meetings", false)
            else if (e.organizer) openCopilotWith("Always " + verb + " meeting from " + e.organizer, false)
            else openCopilotWith("Help me create calendar instructions", true)
        }
    }
    // The toolbar's "…" (Outlook's CalendarSurfaceToolbar overflow): what
    // doesn't fit (toolbarHidden), Share (a submenu of your calendars when
    // more than one can be shared), Print, Calendar settings.
    readonly property var shareable: calendarList.filter(c => c.can_share)
    readonly property var moreMenuItems: {
        const out = []
        // The toolbar's items that don't fit, in its order (with Copilot's
        // pane open, measured on winpc: Go to today, previous, next, the
        // range, the view, Filter, a divider, New (split)), then Share,
        // Print, Calendar settings.
        const hidden = k => !toolbarShows(k)
        if (hidden("today")) out.push({ label: qsTr("Go to today"), icon: todayIcon, act: "today" })
        if (hidden("nav")) out.push(
            { label: monthView ? qsTr("Go to previous month") : view === "day" ? qsTr("Go to previous day") : qsTr("Go to previous week"), icon: "chevron-left-20", act: "prev" },
            { label: monthView ? qsTr("Go to next month") : view === "day" ? qsTr("Go to next day") : qsTr("Go to next week"), icon: "chevron-right-20", act: "next" })
        if (hidden("range")) out.push({ label: rangeLabel, icon: "calendar-month-20", act: "range" })
        if (hidden("view")) out.push({ label: ({ day: qsTr("Day"), workweek: qsTr("Work week"), week: qsTr("Week"), month: qsTr("Month") })[view], icon: "calendar-work-week-20", submenu: viewMenuItems.filter(x => !x.separator && !x.heading && x.act), act: "view" })
        if (hidden("filter")) out.push({ label: filterApplied ? qsTr("Filter applied") : qsTr("Filter"), icon: "filter-20", outlined: filterApplied, submenu: filterMenuItems, act: "filter" }, { separator: true })
        // Meet now keeps its ▾ (Join with an ID) as a split row, as Teams'
        // overflowed split button does; Teams for personal use's group
        // goes in as its three actions.
        if (hidden("meet")) out.push({ label: qsTr("Meet now"), icon: "video-20", split: true, act: "meetNow", submenu: [{ label: qsTr("Join with an ID"), icon: "number-symbol-20", act: "joinId" }] })
        if (hidden("personal")) out.push({ label: qsTr("Join with an ID"), icon: "number-symbol-20", act: "joinId" },
                                         { label: qsTr("Meet now"), icon: "video-20", act: "meetNow" },
                                         { label: qsTr("New meeting"), icon: "add-20", act: "new" })
        if (hidden("new")) out.push({ label: qsTr("New"), icon: "calendar-add-20", split: true, act: "new", submenu: [{ label: qsTr("Event"), icon: "calendar-ltr-20", act: "newEvent" }, { label: qsTr("Channel meeting"), icon: "channel-20", act: "new" }] })
        out.push(shareable.length > 1
            ? { label: qsTr("Share"), icon: "share-20", submenu: shareable.map(c => ({ label: c.name, icon: "calendar-ltr-20", act: "share:" + c.name })), act: "share" }
            : { label: qsTr("Share"), icon: "share-20", act: "share" },
            { label: qsTr("Print"), icon: "print-20", act: "print" },
            { label: qsTr("Calendar settings"), icon: "settings-20", act: "settings" })
        return out
    }
    function moreAct(a) {
        if (!a) return
        if (Array.isArray(a)) { viewAct(a); return }
        if (a === "share") openOutlookCommand(["Share"])
        else if (a.startsWith("share:")) openOutlookCommand(["Share", a.slice(6)])
        else if (a === "print") openOutlookCommand(["Print"])
        else if (a === "settings") openOutlookCommand(["Calendar settings"])
        else if (a === "today") start = startFor(new Date())
        else if (a === "prev") shift(-1)
        else if (a === "next") shift(1)
        else if (a === "range") { month.shown = viewMonth(); showPane() }
        else if (a === "meetNow") meetNowDialog.openFresh()
        else if (a === "joinId") joinId.openFresh()
        else if (a === "newEvent") openEventForm()
        else if (a === "new") openForm(null, [], null)
    }
    function tileMenuForTest(e) { tileMenu.openFor(e, root, 400, 200); return tileMenu }

    // Outlook's event page, hosted as Teams hosts it (its reading form,
    // hosted/calendar/item/<id>), opening one of its own commands when it
    // is up: Propose new time (Outlook's propose form with its scheduling
    // grid), Print, Forward, Duplicate, Save as .ics.
    function owaItemPath(e) {
        let id = (e.id || "").replace(/-/g, "/").replace(/_/g, "+")
        while (id.length % 4) id += "="
        return "/hosted/calendar/item/" + encodeURIComponent(id)
    }
    function openOwaItem(e, command) {
        openOutlook(surfaceUrl(), owaItemPath(e), command ? [command] : [], false)
    }
    /// Outlook's calendar surface, hosted as Teams hosts it, for its own
    /// "…" commands' dialogs (Share, Print, Calendar settings); the layer
    /// closes with the dialog.
    function surfaceUrl() { return "https://outlook.office.com/hosted/calendar/'OID:" + objectId + "@" + tenantId + "'" }
    function openOutlookCommand(steps) { openOutlook(surfaceUrl(), "", ["More options"].concat(steps), true) }
    /// The pane's Add calendar: Outlook's own Add calendar page over the
    /// calendar (Teams' hosted calendar routes to hosted/calendar/addcalendar:
    /// Recommended, Edit my calendars, Create blank calendar, Add from
    /// directory, Subscribe from web, Upload from file, Holidays,
    /// Birthdays). It closes when Outlook leaves the page; the pane then
    /// reads the calendars again and ticks the new ones, as Outlook does.
    property bool addingCalendar: false
    property var calendarIdsBefore: []
    function openAddCalendar() {
        addingCalendar = true
        calendarIdsBefore = calendarList.map(c => c.id)
        openOutlook(surfaceUrl(), "/hosted/calendar/addcalendar", [], false)
    }
    function openOutlook(url, route, steps, autoClose) {
        details.close()
        owaItemLayer.url = url; owaItemLayer.route = route; owaItemLayer.steps = steps; owaItemLayer.autoClose = autoClose
        owaItemHost.active = false; owaItemLayer.visible = true; owaItemHost.active = true
    }
    // Drives Outlook's own page as a click would. `route`: the page to show
    // first (Outlook's router: the event page, which a fresh load sends back
    // to the calendar view); then each step names a button or menu item by
    // its text or label, clicked in turn (one kept in the answer button's
    // or More's menu is found by opening those once each). The page asks
    // its host to close (stageView.self.close) when Outlook leaves the
    // event page (Send, Cancel, Close) or, with autoClose, once the dialog
    // the steps opened has gone.
    function owaCommandScript(route, steps, autoClose) {
        return "(() => { if (location.host !== 'outlook.office.com' || !location.pathname.startsWith('/hosted/calendar')) return;"
            + " const route = " + JSON.stringify(route) + ", steps = " + JSON.stringify(steps) + ", autoClose = " + (autoClose ? "true" : "false") + ";"
            + " if (!route && !steps.length) return;"
            // innerText: what shows (Fluent tabs keep a hidden copy of their label).
            + " const txt = el => (el.innerText || el.textContent || '').replace(/[^\\x20-\\x7e]/g, ' ').replace(/\\s+/g, ' ').trim();"
            + " const lab = el => (el.getAttribute('aria-label') || txt(el)).trim();"
            + " let n = 0, k = 0, routed = !route, onRoute = false, opened = new Set(), shown = 0, gone = 0;"
            + " const close = () => window.parent.postMessage({ id: 990001, func: 'stageView.self.close', args: [], timestamp: Date.now() }, '*');"
            + " const t = setInterval(() => { n++;"
            + "  const all = [...document.querySelectorAll('button,[role=button],[role=menuitem],[role=menuitemcheckbox],[role=menuitemradio],[role=tab],[role=treeitem],[role=link],a')].filter(b => b.offsetParent);"
            + "  if (!routed) { if (all.length < 5) return; routed = true; history.pushState({}, '', route); dispatchEvent(new PopStateEvent('popstate', { state: {} })); n = 0; return; }"
            + "  if (route) { const here = location.pathname.startsWith('/hosted/calendar/item/') || location.pathname.startsWith('/hosted/calendar/deeplink/') || location.pathname.startsWith('/hosted/calendar/addcalendar');"
            + "   if (here) onRoute = true; else if (onRoute) { clearInterval(t); close(); return; } }"
            + "  if (k >= steps.length) { if (!autoClose) return;"
            + "   const d = document.querySelector('[role=dialog],[role=alertdialog]');"
            + "   if (d) { shown = 1; gone = 0 } else if (shown && ++gone > 4) { clearInterval(t); close() } else if (!shown && n > 200) { clearInterval(t); close() }"
            + "   return; }"
            + "  if (n > 200) { k = steps.length; if (autoClose) { clearInterval(t); close() } return; }"
            + "  const want = steps[k];"
            + "  const hit = all.find(b => txt(b) === want || lab(b) === want);"
            + "  if (hit) { hit.click(); k++; n = 0; return; }"
            + "  if (n % 3) return;"
            + "  const menu = all.find(b => b.getAttribute('aria-haspopup') && b.getAttribute('aria-expanded') !== 'true' && !opened.has(lab(b))"
            + "   && /^(Accept|Accepted|Tentative|Tentatively accepted|Decline|Declined|Respond|RSVP|More actions|More options|More)/.test(lab(b)));"
            + "  if (menu) { opened.add(lab(menu)); menu.click(); }"
            + " }, 250); })()"
    }
    Rectangle {
        id: owaItemLayer
        visible: false
        anchors.fill: parent
        color: root.calOff
        z: 11
        property string url: ""
        property string route: ""
        property var steps: []
        property bool autoClose: false
        Loader {
            id: owaItemHost
            active: false
            anchors.fill: parent
            sourceComponent: WebApp {
                showHeader: false; teamsHost: true; deepNaa: true
                appName: "Calendar"; appId: "ef56c0de-36fc-4ef8-b417-3d82ba9d073c"
                homeTemplate: owaItemLayer.url
                hostContext: ({ entityId: "calendar" })
                frameScript: root.owaCommandScript(owaItemLayer.route, owaItemLayer.steps, owaItemLayer.autoClose)
                printQuietly: root.printQuietlyForTest
                onPagePrinted: (path, ok) => console.warn("CALTEST printed", path, ok)
                onHostEvent: (name, json) => {
                    console.warn("CALITEM host", name, (json || "").slice(0, 300))
                    if (name === "stageViewClose") root.closeOwaItem()
                    // The form's own Open in new window.
                    else if (name === "stageViewOpen") { root.closeOwaItem(); root.popOutCompose(JSON.parse(json || "{}")) }
                }
            }
        }
    }
    property bool printQuietlyForTest: false
    function closeOwaItem() {
        owaItemLayer.visible = false; owaItemHost.active = false; emitRange()
        if (addingCalendar) calendarAction("calendars", "{}")
    }
    function owaItemForTest() { return owaItemHost.item }
    function proposeForTest(e, response, start, minutes, note) {
        details.close(); proposeDialog.openFor(e, response)
        proposeDialog.day = midnight(start); proposeDialog.startMin = start.getHours() * 60 + start.getMinutes(); proposeDialog.minutes = minutes
        proposeNote.text = note || ""
    }
    function sendProposalForTest() { proposeDialog.send() }
    MenuPopup {
        id: scopeMenu
        property string response
        function openFor(r, item) { response = r; parent = item; x = 0; y = item.height + 2; open() }
        width: 180
        items: [{ label: qsTr("This event") }, { label: qsTr("All events in the series") }]
        onPicked: i => details.respond(scopeMenu.response, i === 1)
    }
    // Your series' Edit ▾ on the card (Teams desktop, winpc 2026-11-23):
    // the event page for this event, this and all following events, or
    // the series.
    MenuPopup {
        id: editScopeMenu
        // (Outlook's ContextualMenu: 194.33 wide, 36 px rows, labels 8 in,
        // right under the button.)
        function openFor(item) { parent = item; x = 0; y = item.height; open() }
        fabric: true; fabricWidth: 194.33; labelInset: 8
        // (A channel meeting's: this event or the series, as Teams' team
        // events offer.)
        readonly property var scopes: details.ev && details.ev.channel_id ? ["occurrence", "series"] : ["occurrence", "following", "series"]
        items: scopes.map(k => ({ label: ({ occurrence: qsTr("This event"), following: qsTr("This and all following events"), series: qsTr("All events in the series") })[k] }))
        onPicked: i => { const e = details.ev; details.close(); root.openPage(e, scopes[i]) }
    }
    function editScopeItemsForTest() { return editScopeMenu.items.map(x => x.label) }
    // The card's Join ▾ (Teams desktop, winpc 2026-11-23).
    MenuPopup {
        id: joinMenu
        function openFor(item) { parent = item; x = -78; y = item.height + 2; open() }
        items: [{ label: qsTr("Join Teams meeting"), icon: "video-20" }, { label: qsTr("Copy join link"), icon: "link-20" }]
        onPicked: i => { const e = details.ev; if (i === 0) { details.close(); root.joinMeeting(e.join_url, e.subject || qsTr("Meeting")) } else backend.copyText(e.join_url) }
    }
    // Your series' Cancel ▾ on the card: the same three (Teams desktop,
    // winpc 2026-11-23), then the cancel message.
    MenuPopup {
        id: cancelScopeMenu
        // (Outlook's ContextualMenu: 194.33 wide, 36 px rows, labels 8 in,
        // right under the button.)
        function openFor(item) { parent = item; x = 0; y = item.height; open() }
        fabric: true; fabricWidth: 194.33; labelInset: 8
        // (A channel meeting's: this event or the series, as Teams' team
        // events offer.)
        readonly property var scopes: details.ev && details.ev.channel_id ? ["occurrence", "series"] : ["occurrence", "following", "series"]
        items: scopes.map(k => ({ label: ({ occurrence: qsTr("This event"), following: qsTr("This and all following events"), series: qsTr("All events in the series") })[k] }))
        onPicked: i => details.beginCancel(scopes[i])
    }
    function cancelScopeItemsForTest() { return cancelScopeMenu.items.map(x => x.label) }
    function cancelForTest(scope, msg) { details.beginCancel(scope); Qt.callLater(() => { cancelNote.text = msg || "" }) }
    function sendCancelForTest() { details.sendCancel() }

    component DetailRow: Item {
        id: dr
        property alias icon: drIcon.name
        property alias text: drText.text
        property string suffix: ""
        property int lines: 2
        /// Its line on top (the first row has the title's), the text's y
        /// under it, the glyph's, and the space above the next line.
        property bool line: true
        property real textTop: 9
        property real iconTop: textTop
        property real bottomGap: 9
        /// A link (Outlook's 14/20 #4F52B2 button) instead of text.
        property bool link: false
        /// A link under the text, 2 below it (a Teams meeting's "Add a
        /// room with Copilot" under "No location added").
        property string linkBelow: ""
        signal clicked()
        width: 358; height: visible ? textTop + drText.height + (linkBelow ? 22 : 0) + bottomGap : 0
        Rectangle { visible: dr.line; x: 34; width: 324; height: 1; color: root.cardLine }
        FluentIcon { id: drIcon; x: 2; y: dr.iconTop; size: 20; color: theme.textSecondary }
        Text {
            id: drText
            // An event's place and preview come from whoever sent it.
            textFormat: Text.PlainText
            x: 35; y: dr.textTop; width: dr.suffix || dr.link ? Math.min(implicitWidth, dr.link ? 314 : 250) : 314; wrapMode: Text.Wrap; maximumLineCount: dr.lines; elide: Text.ElideRight
            lineHeight: dr.line ? 20 : 1; lineHeightMode: dr.line ? Text.FixedHeight : Text.ProportionalHeight
            font.family: theme.font; font.pixelSize: 14; color: dr.link ? root.calLink : theme.textSecondary
            HoverHandler { enabled: dr.link; cursorShape: Qt.PointingHandCursor }
            TapHandler { enabled: dr.link; onTapped: dr.clicked() }
            Accessible.role: dr.link ? Accessible.Button : Accessible.StaticText
            Accessible.name: text
        }
        Text {
            visible: !!dr.linkBelow
            x: 35; y: dr.textTop + drText.height + 2; height: 20; verticalAlignment: Text.AlignVCenter
            textFormat: Text.PlainText
            text: dr.linkBelow
            font.family: theme.font; font.pixelSize: 14; color: root.calLink
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: dr.clicked() }
            Accessible.role: Accessible.Button
            Accessible.name: text
        }
        Row {
            visible: !!dr.suffix
            x: drText.x + drText.width + 10; y: dr.textTop + 2; spacing: 4
            Text { textFormat: Text.PlainText; text: dr.suffix; font.family: theme.font; font.pixelSize: 12; color: theme.textSecondary }
            FluentIcon { name: "arrow-repeat-all-16"; size: 14; color: theme.textSecondary }
        }
    }
    // The cancel message's Send and Discard (Outlook's buttons: 32 tall,
    // padding 0 12, a 20 px glyph 4 in, the label 14/600 8 after it; Send
    // brand, Discard white with a #BDBDBD edge).
    component ComposeButton: Rectangle {
        id: kb
        property string icon
        property string label
        property bool primary: false
        signal clicked()
        width: kbRow.implicitWidth + 33.33; height: 32; radius: 4
        color: primary ? (kbh.hovered ? theme.brandHover : theme.brandFill) : (kbh.hovered ? theme.rowHover : theme.menu)
        border.width: 0.67; border.color: primary ? theme.brandFill : theme.pick("#BDBDBD", "#666666", "#FFFFFF")
        Row {
            id: kbRow
            anchors.centerIn: parent; spacing: 8
            FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: kb.icon; size: 20; color: theme.onFill(kb, kb.primary ? "white" : theme.textSecondary) }
            Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: kb.label; font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.onFill(kb, kb.primary ? "white" : theme.textSecondary) }
        }
        HoverHandler { id: kbh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: kb.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: kb.label
    }
    component CardButton: Rectangle {
        id: cb
        property string icon
        property string label
        property bool primary: false
        property bool danger: false
        /// A ▾ after the label (a series' Edit).
        property bool chevron: false
        property color iconColor: primary || danger ? "white" : theme.textStrong
        /// Fluent's buttons are at least 96 wide (Chat); Join's part of
        /// its split button is 77.
        property real minWidth: 0
        signal clicked()
        width: Math.max(minWidth, cbRow.implicitWidth + 24); height: 32; radius: 4
        color: primary ? (cbh.hovered ? theme.brandHover : theme.brandFill)
            : danger ? (cbh.hovered ? theme.hc("#BC2F32", "#1AEBFF") : theme.hc("#D13438", "#000000"))
            : (cbh.hovered ? theme.rowHover : theme.menu)
        border.color: primary || danger ? "transparent" : root.cardEdge
        Row {
            id: cbRow
            anchors.centerIn: parent; spacing: 6
            FluentIcon { visible: !!cb.icon; anchors.verticalCenter: parent.verticalCenter; name: cb.icon; size: 18; color: theme.onFill(cb, cb.iconColor) }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.PlainText
                text: cb.label
                font.family: theme.font; font.pixelSize: theme.base; font.weight: cb.primary || cb.danger || cb.label === qsTr("Chat") ? Font.DemiBold : Font.Normal
                color: theme.onFill(cb, cb.primary || cb.danger ? "white" : theme.text)
            }
            FluentIcon { visible: cb.chevron; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-12"; size: 12; color: theme.onFill(cb, theme.textSecondary) }
        }
        HoverHandler { id: cbh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: cb.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: cb.label
    }

    // ── New ▸ Live Event (measured in Teams desktop 2026-11-19): Teams'
    // retirement notice, a 340 x 209 dialog (radius 2, title 20/400 #242424,
    // text 14/400 #616161 in 292, "Create town hall" (primary, 145 x 32)
    // and "Continue" (99 x 32), radius 2). Create town hall opens the town
    // hall form; Continue opens Teams' "New live event" page saying live
    // events are retiring.
    Popup {
        id: liveEventsRetiring
        anchors.centerIn: Overlay.overlay
        modal: true; padding: 0
        width: 340; height: lerCol.implicitHeight + 23.3
        background: Rectangle { radius: 2; color: theme.menu; border.color: theme.hc("transparent", "#FFFFFF") }
        Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }
        contentItem: Item {
            Column {
                id: lerCol
                width: 340
                Text {
                    leftPadding: 24; topPadding: 16; rightPadding: 46; bottomPadding: 20; width: 340; wrapMode: Text.Wrap
                    text: qsTr("Teams Live Events is Retiring"); font.family: theme.font; font.pixelSize: 20; color: theme.text
                }
                Text {
                    x: 24; width: 292; wrapMode: Text.Wrap; textFormat: Text.StyledText
                    text: qsTr("Teams Live Events is retiring. Please transition to Teams town hall to get the improved experience for large digital and hybrid events at scale. For more information, ") + "<a href=\"https://go.microsoft.com/fwlink/?linkid=2347480\">" + qsTr("Learn more") + "</a>."
                    linkColor: theme.brand; onLinkActivated: l => backend.openExternal(l)
                    font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary
                }
                Item { width: 1; height: 16.7 }
                Row {
                    x: 340 - 24 - width; spacing: 8
                    Repeater {
                        model: [[qsTr("Create town hall"), true], [qsTr("Continue"), false]]
                        Rectangle {
                            id: lerBtn
                            required property var modelData
                            width: lerText.implicitWidth + 41.3; height: 32; radius: 2
                            color: lerBtn.modelData[1] ? (lerHover.hovered ? theme.brandHover : theme.brand) : (lerHover.hovered ? theme.hover : theme.surface)
                            border.width: lerBtn.modelData[1] ? 0 : 1; border.color: theme.hc("#8A8886", "#FFFFFF")
                            Text { id: lerText; anchors.centerIn: parent; textFormat: Text.PlainText; text: lerBtn.modelData[0]; font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold
                                   color: lerBtn.modelData[1] ? "white" : theme.textSecondary }
                            HoverHandler { id: lerHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: { liveEventsRetiring.close(); if (lerBtn.modelData[1]) root.newEventTemplate("townhall"); else newLiveEvent.show() } }
                            Accessible.role: Accessible.Button; Accessible.name: lerBtn.modelData[0]
                        }
                    }
                }
            }
        }
    }
    // Continue: Teams' "New live event" window (946 x 713): the heading
    // (21/700 #616161 at 30, 49), the Prohibited glyph (80, #616161)
    // centred, "Teams live events is retiring, please use Teams town halls
    // for your large digital and hybrid events" (14/700, the link 14/400
    // brand), and Close (96 x 32, 600, a #D1D1D1 edge) at the bottom left.
    Window {
        id: newLiveEvent
        title: qsTr("Microsoft Teams")
        width: 946; height: 681
        color: theme.surface
        modality: Qt.NonModal
        Rectangle { anchors.fill: parent; color: theme.surface }
        Text { x: 30; y: 17.4; text: qsTr("New live event"); font.family: theme.font; font.pixelSize: 21; font.weight: Font.Bold; color: theme.textSecondary }
        FluentIcon { x: (parent.width - 80) / 2; y: 278.4; name: "prohibited-20-regular"; size: 80; color: theme.textSecondary }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter; y: 366.4
            textFormat: Text.StyledText; linkColor: theme.brand; onLinkActivated: l => backend.openExternal(l)
            text: qsTr("Teams live events is retiring, please use ") + "<a href=\"https://adoption.microsoft.com/en-us/microsoft-teams/meetings-webinars-and-town-halls/town-halls/\"><span style=\"font-weight:400\">" + qsTr("Teams town halls") + "</span></a>" + qsTr(" for your large digital and hybrid events")
            font.family: theme.font; font.pixelSize: 14; font.weight: Font.Bold; color: theme.text
        }
        Rectangle {
            x: 30; y: parent.height - 61.3; width: 96; height: 32; radius: 4
            color: nleClose.hovered ? theme.hover : theme.surface; border.width: 1; border.color: theme.pick("#D1D1D1", "#666666", "#FFFFFF")
            Text { anchors.centerIn: parent; text: qsTr("Close"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.text }
            HoverHandler { id: nleClose; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: newLiveEvent.close() }
            Accessible.role: Accessible.Button; Accessible.name: qsTr("Close")
        }
    }

    // ── Meet now: "Start a meeting now" ─────────────────────────────────
    component Dialog600: Popup {
        anchors.centerIn: Overlay.overlay
        modal: true; padding: 24
        width: 600
        background: Rectangle { radius: 8; color: theme.menu; border.color: theme.hc("transparent", "#FFFFFF") }
        Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }
    }
    component Field600: Rectangle {
        id: f6
        property alias text: f6in.text
        property alias input: f6in
        property string hint
        width: 550; height: 32; radius: 4
        color: theme.surface; border.color: f6in.activeFocus ? theme.brand : theme.pick("#D1D1D1", "#666666", "#FFFFFF")
        TextInput {
            id: f6in
            x: 12; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter
            font.family: theme.font; font.pixelSize: 14; color: theme.text; clip: true; selectByMouse: true
            Text { visible: !f6in.text; textFormat: Text.PlainText; text: f6.hint; color: theme.textSecondary; font: f6in.font }
        }
        Accessible.role: Accessible.EditableText
        Accessible.name: hint
    }
    Dialog600 {
        id: meetNowDialog
        property bool linkOnly: false
        property string link: ""
        function openFresh() { linkOnly = false; link = ""; meetName.text = qsTr("Meeting with %1").arg(root.me.name || ""); open() }
        contentItem: Column {
            spacing: 0
            Item {
                width: 550; height: 32
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Start a meeting now"); font.family: theme.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: theme.text }
                NavButton { anchors.right: parent.right; icon: "dismiss-20"; tip: qsTr("Close"); onClicked: meetNowDialog.close() }
            }
            Item { width: 1; height: 16 }
            Text { text: qsTr("Meeting name"); font.family: theme.font; font.pixelSize: 14; color: theme.text }
            Item { width: 1; height: 8 }
            Field600 { id: meetName; hint: qsTr("Meeting name") }
            Item { width: 1; height: 20 }
            Text {
                visible: !!meetNowDialog.link
                width: 550; wrapMode: Text.WrapAnywhere; textFormat: Text.PlainText; text: meetNowDialog.link
                font.family: theme.font; font.pixelSize: 12; color: theme.brand
            }
            Item { visible: !!meetNowDialog.link; width: 1; height: 12 }
            Row {
                anchors.right: parent.right; spacing: 8
                CardButton { primary: true; icon: "video-20"; label: qsTr("Start meeting"); onClicked: { meetNowDialog.linkOnly = false; root.calendarAction("meetNow", JSON.stringify({ subject: meetName.text.trim() || "Meeting", start: true })) } }
                CardButton {
                    icon: "link-20"; label: meetNowDialog.link ? qsTr("Copy link") : qsTr("Get a link to share")
                    onClicked: {
                        if (meetNowDialog.link) { textCopy.text = meetNowDialog.link; textCopy.selectAll(); textCopy.copy(); return }
                        meetNowDialog.linkOnly = true
                        root.calendarAction("meetNow", JSON.stringify({ subject: meetName.text.trim() || "Meeting", start: false }))
                    }
                }
            }
        }
    }
    TextEdit { id: textCopy; visible: false }

    // ── Join with an ID ─────────────────────────────────────────────────
    Dialog600 {
        id: joinId
        function openFresh() { idField.text = ""; passField.text = ""; open(); idField.input.forceActiveFocus() }
        readonly property bool ready: idField.text.replace(/\s/g, "").length > 0 && passField.text.length > 0
        contentItem: Column {
            spacing: 0
            Item {
                width: 550; height: 32
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Join a meeting with an ID"); font.family: theme.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: theme.text }
                NavButton { anchors.right: parent.right; icon: "dismiss-20"; tip: qsTr("Close"); onClicked: joinId.close() }
            }
            Item { width: 1; height: 16 }
            Row {
                spacing: 2
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Meeting ID"); font.family: theme.font; font.pixelSize: 14; color: theme.text }
                NavButton {
                    icon: "info-16"; iconSize: 12; tip: qsTr("You'll find the meeting ID with the other join info near the bottom of the meeting invite.")
                    ToolTip.visible: hovered2.hovered; ToolTip.text: tip
                    HoverHandler { id: hovered2 }
                }
            }
            Item { width: 1; height: 4 }
            Field600 { id: idField; hint: qsTr("Type a meeting ID") }
            Item { width: 1; height: 18 }
            Text { text: qsTr("Meeting passcode"); font.family: theme.font; font.pixelSize: 14; color: theme.text }
            Item { width: 1; height: 12 }
            Field600 { id: passField; hint: qsTr("Type a meeting passcode") }
            Item { width: 1; height: 16 }
            Rectangle {
                id: joinIdButton
                anchors.right: parent.right
                width: jidRow.implicitWidth + 24; height: 32; radius: 4
                color: !joinId.ready ? theme.hc("#F0F0F0", "#000000") : jidh.hovered ? theme.brandHover : theme.brandFill
                Row {
                    id: jidRow
                    anchors.centerIn: parent; spacing: 6
                    FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "video-20"; size: 16; color: joinId.ready ? theme.onFill(joinIdButton, "white") : theme.pick("#BDBDBD", "#666666", "#3FF23F") }
                    Text { text: qsTr("Join Meeting"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: joinId.ready ? theme.onFill(joinIdButton, "white") : theme.pick("#BDBDBD", "#666666", "#3FF23F") }
                }
                HoverHandler { id: jidh; cursorShape: joinId.ready ? Qt.PointingHandCursor : Qt.ArrowCursor }
                TapHandler { enabled: joinId.ready; onTapped: { root.joinWithId(idField.text.replace(/\s/g, ""), passField.text.trim()); joinId.close() } }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Join Meeting")
            }
        }
    }


    // ── Saved views: "Save current view" / "Edit view" (Teams' dialog,
    // measured on winpc 2026-11-18: 340 wide, radius 4, the title 16/600,
    // "Name this view" 14/600 #616161, the charm button 28 px, the name
    // field 232 x 32 with a 0.67 #8A8A8A edge, Save and Cancel 32 tall) ──
    Popup {
        id: saveViewDialog
        property var existing: null
        property int charm: 0
        function openFor(v) {
            existing = v
            charm = v && v.viewIcon !== undefined ? Number(v.viewIcon) || 0 : 0
            viewName.text = v ? (v.viewName || "") : ""
            open()
            viewName.forceActiveFocus()
        }
        anchors.centerIn: Overlay.overlay
        modal: true; padding: 0
        width: 340; height: 208.67
        Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }
        background: Rectangle { radius: 4; color: theme.menu; border.color: theme.hc("transparent", "#FFFFFF") }
        contentItem: Item {
            Text {
                x: 27; y: 18; width: 220; elide: Text.ElideRight
                text: saveViewDialog.existing ? qsTr("Edit view") : qsTr("Save current view")
                font.family: theme.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: theme.text
                Accessible.role: Accessible.Heading; Accessible.name: text
            }
            Rectangle {
                id: svClose
                x: 293; y: 15; width: 32; height: 32; radius: 2
                color: svCloseHover.hovered ? theme.rowHover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "dismiss-16"; size: 16; color: theme.onFill(svClose, theme.textSecondary) }
                HoverHandler { id: svCloseHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: saveViewDialog.close() }
                Accessible.role: Accessible.Button; Accessible.name: qsTr("Close")
            }
            Text { x: 51; y: 61; text: qsTr("Name this view"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.textSecondary }
            Rectangle {
                id: charmBtn
                x: 14; y: 92.67; width: 28; height: 28; radius: 2
                color: charmPicker.visible ? theme.pick("#DCDFFA", "#2F2F4A", "#1AEBFF") : charmHover.hovered ? theme.rowHover : "transparent"
                FluentIcon {
                    anchors.centerIn: parent
                    name: saveViewDialog.charm > 0 ? (root.charms.find(c => c[0] === saveViewDialog.charm) || [0, "", "symbols-20"])[2] : "symbols-20"
                    size: saveViewDialog.charm > 0 ? 17 : 14; color: theme.onFill(charmBtn, theme.brand)
                }
                HoverHandler { id: charmHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: charmPicker.visible ? charmPicker.close() : charmPicker.open() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Select an event charm button, %1 selected").arg(saveViewDialog.charm > 0 ? qsTr("%1 icon").arg((root.charms.find(c => c[0] === saveViewDialog.charm) || [0, "", "", qsTr("No")])[3]) : qsTr("No icon"))
                // The charms (Teams' CharmDefaultSet): 12 a row, 32 px each,
                // 4 apart, the chosen one #DCDFFA, glyphs 17 px #616161.
                Popup {
                    id: charmPicker
                    y: parent.height + 4; padding: 4
                    width: 454; height: 112
                    background: FluentSurface { depth: 16; radius: 4 }
                    contentItem: Grid {
                        columns: 12; spacing: 4
                        Repeater {
                            model: root.charms
                            Rectangle {
                                id: charmCell
                                required property var modelData
                                width: 32; height: 32; radius: 2
                                color: saveViewDialog.charm === modelData[0] ? theme.pick("#DCDFFA", "#2F2F4A", "#1AEBFF") : cellHover.hovered ? theme.rowHover : "transparent"
                                FluentIcon { visible: !!charmCell.modelData[2]; anchors.centerIn: parent; name: charmCell.modelData[2]; size: 17; color: theme.onFill(charmCell, theme.textSecondary) }
                                HoverHandler { id: cellHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: { saveViewDialog.charm = charmCell.modelData[0]; charmPicker.close() } }
                                Accessible.role: Accessible.Button
                                Accessible.name: qsTr("%1 icon").arg(charmCell.modelData[3])
                            }
                        }
                    }
                }
            }
            Rectangle {
                x: 51; y: 89.67; width: 232; height: 32; radius: 2
                color: theme.surface
                border.width: 0.67; border.color: viewName.activeFocus ? theme.brand : theme.hc("#8A8A8A", "#FFFFFF")
                TextInput {
                    id: viewName
                    x: 8; width: parent.width - 16; anchors.verticalCenter: parent.verticalCenter
                    font.family: theme.font; font.pixelSize: 14; color: theme.text; clip: true; selectByMouse: true
                    onAccepted: if (text.trim().length) svSave.clicked()
                }
                Accessible.role: Accessible.EditableText; Accessible.name: qsTr("Name this view")
            }
            Rectangle {
                id: svSave
                readonly property bool on: viewName.text.trim().length > 0
                signal clicked()
                onClicked: { root.saveView(saveViewDialog.existing, viewName.text.trim(), saveViewDialog.charm); saveViewDialog.close() }
                x: 144.81; y: 152.67; width: 80; height: 32; radius: 2
                color: !on ? theme.hc("#F5F5F5", "#000000") : svSaveHover.hovered ? theme.brandHover : theme.brandFill
                border.width: 0.67; border.color: on ? "transparent" : theme.hc("#F5F5F5", "#3FF23F")
                Text { anchors.centerIn: parent; text: qsTr("Save"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: svSave.on ? theme.onFill(svSave, "white") : theme.disabled }
                HoverHandler { id: svSaveHover; cursorShape: svSave.on ? Qt.PointingHandCursor : Qt.ArrowCursor }
                TapHandler { enabled: svSave.on; onTapped: svSave.clicked() }
                Accessible.role: Accessible.Button; Accessible.name: qsTr("Save")
            }
            Rectangle {
                id: svCancel
                x: 232.81; y: 152.67; width: 83.19; height: 32; radius: 2
                color: svCancelHover.hovered ? theme.rowHover : theme.surface
                border.width: 0.67; border.color: theme.pick("#BDBDBD", "#666666", "#FFFFFF")
                Text { anchors.centerIn: parent; text: qsTr("Cancel"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.onFill(svCancel, theme.textSecondary) }
                HoverHandler { id: svCancelHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: saveViewDialog.close() }
                Accessible.role: Accessible.Button; Accessible.name: qsTr("Cancel")
            }
        }
    }
    // Saved views ▸ … ▸ Delete: Teams' confirmation ("Delete view").
    ConfirmDialog {
        id: deleteViewDialog
        property var view: null
        title: qsTr("Delete view")
        body: view ? qsTr("Do you want to delete the view \"%1\"?").arg(view.viewName || "") : ""
        confirmText: qsTr("Delete")
        onConfirmed: if (view) root.calendarAction("deleteView", JSON.stringify({ id: view.id }))
    }

    // ── Copilot's pane in the calendar (Teams' "Chat with Copilot", 580
    // wide on the right: "Copilot" 16/600, Collapse and Close 32 px, then
    // Outlook's Copilot (hosted/semanticoverview, its calendar scenario)
    // on #FAFAFA, as the hosted calendar frames it) ──────────────────────
    property string copilotPrompt: ""
    Rectangle {
        id: copilotPane
        visible: root.copilotOpen
        z: formLayer.visible ? 12 : 3
        anchors { top: parent.top; bottom: parent.bottom; right: parent.right }
        width: root.copilotWidth
        color: theme.surface
        FluentSurface { anchors.fill: parent; depth: 4; radius: 0; z: -1 }
        Text { x: 16.67; y: 21.67; text: qsTr("Copilot"); font.family: theme.font; font.pixelSize: 16; font.weight: Font.DemiBold; color: theme.text }
        NavButton { x: parent.width - 80; y: 20; icon: "panel-right-contract-20"; tip: qsTr("Collapse Copilot Chat"); onClicked: root.copilotOpen = false }
        NavButton { x: parent.width - 48; y: 20; icon: "dismiss-20"; tip: qsTr("Close Copilot Chat"); onClicked: root.copilotOpen = false }
        Rectangle {
            anchors { top: parent.top; topMargin: 59.33; left: parent.left; right: parent.right; bottom: parent.bottom }
            color: root.calOff
            Loader {
                id: copilotHost
                anchors.fill: parent
                active: root.copilotOpen
                sourceComponent: WebApp {
                    showHeader: false; teamsHost: true; deepNaa: true
                    appName: "Copilot"; appId: "b5abf2ae-c16b-4310-8f8a-d3bcdb52f162"
                    frameContext: "sidePanel"
                    homeTemplate: root.copilotUrl()
                    onHostEvent: (name, json) => { if (name === "success" || name === "ChatReady") { root.copilotReady = true; root.sendCopilotPrompt() } }
                }
                onActiveChanged: if (!active) root.copilotReady = false
            }
        }
    }
    property string objectId: ""
    property string tenantId: ""
    function guid() { return "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".replace(/[xy]/g, c => { const r = Math.random() * 16 | 0; return (c === "x" ? r : (r & 3 | 8)).toString(16) }) }
    function copilotUrl() {
        const q = ["hostApp=hub", "isanonymous=true", "culture=en-us", "mysite={mySiteDomain}", "hostName=TeamsModern", "hostClientType=desktop",
                   "sessionId=" + root.guid(), "renderingSurface=copilotSidePanel", "theme=" + (theme.dark ? "dark" : "default"), "includeAgents=true",
                   "M365ChatFeatures=disableFPSLoggingForStreaming,enableGptWrapperInChat,enablePrefetchAnnotationContext", "overrideScenario=CalendarSidepane",
                   "rootHub=TeamsModern", "topOrigin=https%3A%2F%2Fteams.microsoft.com", "isDeeplyNAASupported=true", "hostRing=" + backend.clientRing()]
        return "https://outlook.office.com/hosted/semanticoverview/Users('OID:" + root.objectId + "@" + root.tenantId + "')?" + q.join("&")
    }

    // ── New ▾ Event: Teams' event form, Outlook's (the hosted calendar's
    // compose page, as Teams' calendar opens it: hosted/calendar/deeplink/
    // compose with subEntityId {"type":"compose"}), under Teams' 48 px
    // "New event" bar (14/400 #616161, 16 in, a 0.67 #D1D1D1 edge) ──────
    /// New ▸ Webinar / Town hall ("webinar", "townhall").
    signal newEventTemplate(string key)
    function openEventForm() { composeLayer.visible = true; composeHost.active = true }
    Rectangle {
        id: composeLayer
        visible: false
        anchors.fill: parent
        color: root.calOff
        z: 11
        onVisibleChanged: if (!visible) { composeHost.active = false; root.refreshAfterCompose() }
        Rectangle {
            id: composeBar
            width: parent.width; height: 48
            color: theme.surface
            Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 0.67; color: root.calLine }
            Text { x: 16; anchors.verticalCenter: parent.verticalCenter; text: qsTr("New event"); font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary }
            // Open in new window (Teams' stage view pop-out of the same page).
            Rectangle {
                id: composePop
                anchors.right: composeClose.left; width: 48; height: 48
                color: cpHover.hovered ? theme.rowHover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "open-20"; size: 20; color: theme.onFill(composePop, theme.text) }
                HoverHandler { id: cpHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.popOutCompose({}) }
                Accessible.role: Accessible.Button; Accessible.name: qsTr("Open in new window")
            }
            Rectangle {
                id: composeClose
                anchors.right: parent.right; width: 48; height: 48
                color: ccHover.hovered ? theme.rowHover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: theme.onFill(composeClose, theme.text) }
                HoverHandler { id: ccHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: composeLayer.visible = false }
                Accessible.role: Accessible.Button; Accessible.name: qsTr("Close")
            }
        }
        Loader {
            id: composeHost
            anchors { top: composeBar.bottom; left: parent.left; right: parent.right; bottom: parent.bottom }
            active: false
            sourceComponent: WebApp {
                showHeader: false; teamsHost: true; deepNaa: true
                appName: "Calendar"; appId: "ef56c0de-36fc-4ef8-b417-3d82ba9d073c"
                homeTemplate: "https://outlook.office.com/hosted/calendar/deeplink/compose"
                hostContext: ({ entityId: "calendar", subEntityId: JSON.stringify({ type: "compose" }) })
                onHostEvent: (name, json) => {
                    console.warn("CALCOMPOSE host", name, (json || "").slice(0, 300))
                    if (name === "stageViewClose") composeLayer.visible = false
                    // The form's own Open in new window: the same page in a
                    // window of its own (Teams' stage view pop-out).
                    else if (name === "stageViewOpen") root.popOutCompose(JSON.parse(json || "{}"))
                }
            }
        }
    }
    Component {
        id: composeWindow
        Window {
            id: cw
            property string url: ""
            title: qsTr("New event | Calendar")
            width: root.Window.window ? root.Window.window.width : 1280
            height: root.Window.window ? root.Window.window.height : 680
            color: root.calOff
            onClosing: Qt.callLater(() => cw.destroy())
            WebApp {
                anchors.fill: parent
                showHeader: false; teamsHost: true; deepNaa: true
                appName: "Calendar"; appId: "ef56c0de-36fc-4ef8-b417-3d82ba9d073c"
                homeTemplate: cw.url || "https://outlook.office.com/hosted/calendar/deeplink/compose"
                hostContext: ({ entityId: "calendar", subEntityId: JSON.stringify({ type: "compose" }) })
                frameContext: "content"
                // (The stage view's address comes from the page that opened
                // it: it must be the app's own, TASK-0574.)
                validFirst: true
                onHostEvent: (name, json) => { if (name === "stageViewClose") { cw.close(); root.refreshAfterCompose() } }
            }
        }
    }
    signal composeClosed()
    function popOutCompose(p) {
        composeLayer.visible = false; composeHost.active = false
        const w = composeWindow.createObject(null, { url: p.contentUrl || "", title: p.title || qsTr("New event | Calendar") })
        w.show()
        popoutForTest = w
        return w
    }
    property var popoutForTest: null
    function refreshAfterCompose() { root.composeClosed(); emitRange() }

    // ── a personal account's event page and card (Teams for personal use) ──
    function personalPageForTest() { return personalLayer.visible ? personalPage : null }
    /// A personal account's event page (null for a work account).
    readonly property var personalPage: personalLoader.item
    function personalPeekForTest() { return personalPeek }
    Rectangle {
        id: personalLayer
        visible: false
        anchors.fill: parent
        color: theme.surface
        z: 10
        // A personal account's (made only for one, TASK-0492).
        Loader {
            id: personalLoader
            anchors.fill: parent
            active: backend.personalAccount
            sourceComponent: Component {
            PersonalEventPage {
                id: personalPage
                anchors.fill: parent
                people: root.people
                me: root.me
                onBack: personalLayer.visible = false
                onJoin: root.joinMeeting(personalPage.event.join_url, personalPage.event.subject || qsTr("Meeting"))
                onSearchPeople: q => root.searchPeople(q)
                onCancelMeeting: {
                    root.calendarAction("cancel", JSON.stringify({ event: personalPage.event, teamId: "", note: "", scope: "" }))
                    personalLayer.visible = false
                }
                onCalendarCall: (op, args) => root.calendarAction(op, JSON.stringify(Object.assign({ id: personalPage.event.id || "" }, args || {})))
                onUpgradeRequested: root.upgradeRequested()
                // An invitee's RSVP, Remove from calendar and Open meeting chat.
                // (Decline takes the event off the calendar: Teams free's page
                // goes back to the calendar at once.)
                onRespond: response => { const e = personalPage.event; if (response === "Decline") personalLayer.visible = false; root.personalRespond(e, response) }
                onRemoveFromCalendar: { root.personalRemove(personalPage.event); personalLayer.visible = false }
                onOpenChat: root.openMeetingChat(personalPage.event.join_url, personalPage.event.subject || qsTr("Meeting"))
                // Save goes back to the calendar, as Teams' does.
                onSave: f => {
                    const e = personalPage.event
                    const out = {
                        subject: f.subject || "", start: root.isoLocal(f.start), end: root.isoLocal(f.end), allDay: !!f.allDay,
                        attendees: f.attendees || [], location: f.location || "", bodyHtml: f.bodyHtml || "", online: true,
                        channel: null, showAs: f.showAs || "Busy", editingId: f.editingId || "", sendPersonalInvites: false, timeZone: root.mtTimeZone,
                        templateId: "", guests: [], bodyChanged: !!f.bodyChanged, recurrenceChanged: false, targetAudience: 0, scope: "", outlook: {}
                    }
                    root.calendarAction("update", JSON.stringify({ id: out.editingId, form: out, joinUrl: e.join_url || "", eventType: e.event_type || "",
                                                                  icalUid: "", startUtc: e.start_utc || "", seriesMasterId: e.series_master_id || "", calendar: e.calendar_id || "" }))
                    personalLayer.visible = false
                }
            }
            }
        }
    }
    /// A personal account's answer to an invitation (Teams free's RSVP:
    /// the middle tier's respond, by iCalUID, the organizer told).
    // The answer on its way (the open page names it once it is saved).
    property var personalAnswer: null
    function personalRespond(e, response) {
        root.personalAnswer = { id: e.id, response: ({ Accept: "accepted", Tentative: "tentativelyAccepted", Decline: "declined" })[response] || "" }
        root.calendarAction("respond", JSON.stringify({ id: e.id, event: { id: e.id, ical_uid: e.ical_uid, event_type: e.event_type, start_utc: e.start_utc, series_master_id: e.series_master_id }, series: false, response: response, send: true, note: "" }))
    }
    /// Remove from calendar (an invitee's cancelled meeting): the page's by
    /// iCalUID (and Teams' toast), the card's by objectId.
    function personalRemove(e, card) { root.calendarAction("personalRemove", JSON.stringify({ id: e.id || "", icalUid: e.ical_uid || "", card: !!card })) }
    // Teams for personal use's event card (teams.live.com, 2026-11-29): 290
    // wide, radius 8: "My calendar" (14, #616161) with Expand (open the
    // page) at the right, the title 20/28 semibold, the day and times (14,
    // #616161), Join (brand) and Edit (outline), 96 x 32, 8 apart, then a
    // divider and the location (its pin).
    // An invitee's card (an invitation from OST Personal 1 seen as OST
    // Personal 2, 2026-11-29, TASK-0394): Join, then RSVP ▾ (Accept,
    // Tentative, Decline; the answer's name once given) or, cancelled, no
    // Join and Remove from calendar (outline, 20 in); under them Open
    // meeting chat (brand, the chat icon), a divider and the organizer
    // (the person icon, the name 14 over "Organizer" 10).
    Popup {
        id: personalPeek
        property var ev: ({})
        readonly property bool cancelled: !!ev.is_cancelled
        readonly property bool invitee: !!ev.id && !ev.is_organizer
        readonly property bool inviteeLocation: invitee && !!ev.location
        readonly property bool inviteeLink: invitee && !!ev.join_url && !cancelled
        readonly property bool inviteeRows: inviteeLocation || inviteeLink
        function pickForTest(i) { ppRsvp.pickForTest(i) }
        function removeForTest() { const e = ev; close(); root.personalRemove(e, true) }
        function stateForTest() { return { open: visible, subject: ev.subject || "", rsvp: ppRsvp.visible && personalPage ? personalPage.rsvpLabel(ppRsvp.answer) : "",
                                           rsvpIcon: ppRsvp.visible && personalPage ? personalPage.rsvpIcon(ppRsvp.answer) : "", remove: ppRemove.visible,
                                           location: inviteeLocation ? ev.location : "", link: inviteeLink } }
        // (The keyboard as in the work card.)
        focus: true
        property Item tile: null
        onClosed: { root.cardClosed(tile); tile = null }
        function show(e, item) {
            ev = e
            tile = item || null
            if (!item) { x = (root.width - width) / 2; y = 80; open(); return }
            const p = item.mapToItem(root, 0, 0)
            x = Math.max(8, Math.min(root.width - width - 8, p.x))
            y = p.y - implicitHeight - 10 >= 8 ? p.y - implicitHeight - 10 : Math.min(root.height - implicitHeight - 8, p.y + item.height + 10)
            open()
        }
        width: 290; padding: 0
        background: FluentSurface { depth: 16; radius: 8; color: theme.surface }
        contentItem: Column {
            topPadding: 16; bottomPadding: 16; leftPadding: 16; rightPadding: 16
            spacing: 0
            Item {
                width: 258; height: 28
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("My calendar"); font.family: theme.font; font.pixelSize: 14; color: theme.textSecondary }
                NavButton { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; width: 32; height: 32; iconSize: 20
                    icon: "arrow-maximize-20"; tip: qsTr("Expand"); onClicked: { const e = personalPeek.ev; personalPeek.close(); root.openPage(e) } }
            }
            Item { width: 1; height: 12 }
            // (A cancelled meeting's title is struck through, 18/24 bold:
            // an invitee's cancelled meeting, 2026-11-29.)
            Text { width: 258; wrapMode: Text.Wrap; textFormat: Text.PlainText; text: personalPeek.ev.subject || ""; font.family: theme.font
                font.pixelSize: personalPeek.cancelled ? 18 : 20; font.weight: personalPeek.cancelled ? Font.Bold : Font.DemiBold; font.strikeout: personalPeek.cancelled
                lineHeight: personalPeek.cancelled ? 24 : 28; lineHeightMode: Text.FixedHeight; color: theme.text }
            Item { width: 1; height: 8 }
            Text {
                width: 258; wrapMode: Text.Wrap; font.family: theme.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: theme.textSecondary
                textFormat: Text.PlainText
                text: {
                    const s = root.evStart(personalPeek.ev), e = root.evEnd(personalPeek.ev)
                    if (isNaN(s)) return ""
                    const day = s.toLocaleDateString(Qt.locale(), "dddd, MMMM d")
                    return personalPeek.ev.is_all_day ? day : day + " " + theme.time(s) + " \u2013 " + theme.time(e)
                }
            }
            Item { width: 1; height: 16 }
            Row {
                spacing: 8
                Rectangle {
                    id: ppJoin
                    visible: !!personalPeek.ev.join_url && !personalPeek.cancelled
                    width: 96; height: 32; radius: 4
                    color: ppJoinHover.hovered ? theme.brandHover : theme.brandFill
                    Text { anchors.centerIn: parent; text: qsTr("Join"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.onFill(ppJoin, theme.textOnBrand) }
                    HoverHandler { id: ppJoinHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { const e = personalPeek.ev; personalPeek.close(); root.joinMeeting(e.join_url, e.subject || qsTr("Meeting")) } }
                    Accessible.role: Accessible.Button; Accessible.name: qsTr("Join")
                }
                Rectangle {
                    visible: !!personalPeek.ev.is_organizer && !personalPeek.cancelled
                    width: 96; height: 32; radius: 4
                    color: ppEditHover.hovered ? theme.menuHover : theme.surface
                    border.color: theme.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 1
                    Text { anchors.centerIn: parent; text: qsTr("Edit"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.text }
                    HoverHandler { id: ppEditHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { const e = personalPeek.ev; personalPeek.close(); root.openPage(e); if (root.personalPage) root.personalPage.startEdit() } }
                    Accessible.role: Accessible.Button; Accessible.name: qsTr("Edit")
                }
                Rectangle {
                    id: ppRsvp
                    visible: personalPeek.invitee && !personalPeek.cancelled && personalPeek.ev.response_requested !== false
                    readonly property string answer: personalPeek.ev.response || ""
                    width: ppRsvpRow.implicitWidth + 24; height: 32; radius: 4
                    color: ppRsvpHover.hovered ? theme.menuHover : theme.surface
                    border.color: theme.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 1
                    Row {
                        id: ppRsvpRow
                        anchors.centerIn: parent; spacing: 6
                        FluentIcon { visible: !!root.personalPage && !!root.personalPage.rsvpIcon(ppRsvp.answer); anchors.verticalCenter: parent.verticalCenter; size: 20; name: root.personalPage ? root.personalPage.rsvpIcon(ppRsvp.answer) : ""; color: theme.text }
                        Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: root.personalPage ? root.personalPage.rsvpLabel(ppRsvp.answer) : ""; font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.text }
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 16; name: "chevron-down-20"; color: theme.text }
                    }
                    HoverHandler { id: ppRsvpHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { ppRsvpMenu.x = 0; ppRsvpMenu.y = ppRsvp.height + 4; ppRsvpMenu.open() } }
                    Accessible.role: Accessible.Button; Accessible.name: root.personalPage ? root.personalPage.rsvpLabel(ppRsvp.answer) : ""
                    function pickForTest(i) { ppRsvpMenu.picked(i) }
                    MenuPopup {
                        id: ppRsvpMenu
                        items: [{ label: qsTr("Accept"), icon: "checkmark-20" }, { label: qsTr("Tentative"), icon: "question-20" }, { label: qsTr("Decline"), icon: "dismiss-20" }]
                        // (Teams free's card stays open on Accept and
                        // Tentative and names the answer once it is saved;
                        // Decline takes the event off the calendar.)
                        onPicked: i => { const e = personalPeek.ev, r = ["Accept", "Tentative", "Decline"][i]; if (r === "Decline") personalPeek.close(); root.personalRespond(e, r) }
                    }
                }
                Rectangle {
                    id: ppRemove
                    visible: personalPeek.invitee && personalPeek.cancelled
                    width: ppRemoveText.implicitWidth + 42; height: 32; radius: 4
                    color: ppRemoveHover.hovered ? theme.menuHover : theme.surface
                    border.color: theme.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 1
                    Text { id: ppRemoveText; anchors.centerIn: parent; text: qsTr("Remove from calendar"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: theme.text }
                    HoverHandler { id: ppRemoveHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { const e = personalPeek.ev; personalPeek.close(); root.personalRemove(e, true) } }
                    Accessible.role: Accessible.Button; Accessible.name: qsTr("Remove from calendar")
                }
            }
            // An invitee's: the location and the meeting link (each under a
            // divider; a Teams meeting invitation from OST Test 3 seen as
            // OST Personal 2, 2026-11-29, TASK-0397), Open meeting chat, a
            // divider and the organizer.
            Item { visible: personalPeek.inviteeRows; width: 1; height: 16 }
            Rectangle { visible: personalPeek.inviteeLocation; width: 258; height: 1; color: theme.divider }
            Item {
                visible: personalPeek.inviteeLocation
                width: 258; height: 46
                FluentIcon { x: 6; anchors.verticalCenter: parent.verticalCenter; size: 16; name: "location-20"; color: theme.text }
                Text { x: 32; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 32; elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: personalPeek.ev.location || ""; font.family: theme.font; font.pixelSize: 14; font.weight: Font.Light; color: theme.text }
            }
            Rectangle { visible: personalPeek.inviteeLink; width: 258; height: 1; color: theme.divider }
            Item { visible: personalPeek.inviteeLink; width: 1; height: 10 }
            Item {
                id: ppLink
                visible: personalPeek.inviteeLink
                width: 258; height: 32
                property bool copied: false
                Rectangle {
                    width: 200; height: 32; radius: 4
                    color: ppLinkHover.hovered ? theme.menuHover : "transparent"
                    FluentIcon { x: 8; anchors.verticalCenter: parent.verticalCenter; size: 16; name: "link-20"; color: theme.brandForeground1 }
                    Text { x: 34; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 42; elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: personalPeek.ev.join_url || ""; font.family: theme.font; font.pixelSize: 14; font.weight: Font.Light; color: theme.brandForeground1 }
                    HoverHandler { id: ppLinkHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { const e = personalPeek.ev; personalPeek.close(); root.joinMeeting(e.join_url, e.subject || qsTr("Meeting")) } }
                    Accessible.role: Accessible.Link; Accessible.name: personalPeek.ev.join_url || ""
                }
                // Copy link: the copy icon turns into a checkmark.
                Rectangle {
                    x: 206; width: 32; height: 32; radius: 4
                    color: ppCopyHover.hovered ? theme.menuHover : "transparent"
                    FluentIcon { anchors.centerIn: parent; size: 16; name: ppLink.copied ? "checkmark-20" : "copy-20"; color: theme.brandForeground1 }
                    HoverHandler { id: ppCopyHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { backend.copyText(personalPeek.ev.join_url || ""); ppLink.copied = true } }
                    Accessible.role: Accessible.Button; Accessible.name: qsTr("Copy link")
                }
                Connections { target: personalPeek; function onEvChanged() { ppLink.copied = false } }
            }
            Item { visible: personalPeek.inviteeLink; width: 1; height: 10 }
            Rectangle { visible: personalPeek.inviteeRows; width: 258; height: 1; color: theme.divider }
            Item { visible: personalPeek.invitee; width: 1; height: 10 }
            Item {
                visible: personalPeek.invitee && !!personalPeek.ev.join_url
                width: 258; height: 32
                Row {
                    x: 8; anchors.verticalCenter: parent.verticalCenter; spacing: 10
                    FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 16; name: "chat-20"; color: theme.brandForeground1 }
                    Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Open meeting chat"); font.family: theme.font; font.pixelSize: 14; font.weight: Font.Light; color: theme.brandForeground1 }
                }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { const e = personalPeek.ev; personalPeek.close(); root.openMeetingChat(e.join_url, e.subject || qsTr("Meeting")) } }
                Accessible.role: Accessible.Link; Accessible.name: qsTr("Open meeting chat")
            }
            Item { visible: !personalPeek.invitee; width: 1; height: 16 }
            Rectangle { width: 258; height: 1; color: theme.divider }
            Item {
                visible: personalPeek.invitee
                width: 258; height: 46
                FluentIcon { x: 6; y: 18; size: 16; name: "person-20"; color: theme.text }
                Column {
                    x: 32; y: 10; width: parent.width - 32
                    Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: personalPeek.ev.organizer || ""; font.family: theme.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: theme.text }
                    Text { text: qsTr("Organizer"); font.family: theme.font; font.pixelSize: 10; lineHeight: 12; lineHeightMode: Text.FixedHeight; color: theme.text }
                }
            }
            Item {
                visible: !personalPeek.invitee
                width: 258; height: 46
                FluentIcon { x: 6; anchors.verticalCenter: parent.verticalCenter; size: 20; name: "location-20"; color: theme.text }
                Text { x: 32; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 32; elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: personalPeek.ev.location || qsTr("Microsoft Teams Meeting"); font.family: theme.font; font.pixelSize: 14; color: theme.text }
            }
        }
    }

    // ── the scheduling form and event page (Teams' own, MeetingForm) ────
    Rectangle {
        id: formLayer
        visible: false
        anchors.fill: parent
        color: theme.surface
        z: 10
        anchors.rightMargin: root.copilotWidth
        // Made the first time an event page or the scheduling form opens
        // (TASK-0492): it is over half of the calendar's objects, and the
        // calendar is made ahead of use at idle.
        Loader {
            id: formLoader
            anchors.fill: parent
            active: false
            sourceComponent: Component {
                MeetingForm {
                    id: form
                    anchors.fill: parent
                    onUpgradeRequested: root.upgradeRequested()
                    teams: root.teams
                    people: root.people
                    me: root.me
                    charms: root.charms
                    charm: root.charmOf(event)
                    copilot: root.copilotEntries
                    categories: root.categories
                    categoryTagOf: c => root.categoryTag(c)
                    onCommand: act => root.formAct(act)
                    onCalendarCall: (op, args) => root.calendarAction(op, JSON.stringify(Object.assign({ id: form.event.id || "" }, args || {})))
                    onCopilotPrompt: label => { if (label) root.openCopilotWith(label, true); else root.copilotOpen = !root.copilotOpen }
                    onSearchPeople: q => root.searchPeople(q)
                    onClosed: formLayer.visible = false
                    // "+" on a channel meeting's page: Teams' Add a tab picker.
                    onAddTabRequested: home => root.addMeetingTab(home, form.channel ? form.channel.teamId || "" : "")
                    onUpdateTabRequested: (t, home) => root.updateMeetingTab(t, home, form.teamThread)
                    onAvailabilityWanted: mails => {
                        const s = form.startAt, e = form.endAt
                        root.calendarAction("availability", JSON.stringify({ people: mails.map(m => [m, m]), start: root.isoLocal(s), end: root.isoLocal(e) }))
                    }
                    onSubmit: f => {
                        const out = {
                            subject: f.subject || "", start: root.isoLocal(f.start), end: root.isoLocal(f.end), allDay: !!f.allDay,
                            attendees: f.attendees || [], location: f.location || "", bodyHtml: f.bodyHtml || "", online: !!f.online,
                            channel: f.channel && f.channel.channelId ? f.channel : null, showAs: f.showAs || "Busy",
                            editingId: f.editingId || "", sendPersonalInvites: !!f.sendPersonalInvites, timeZone: root.mtTimeZone,
                            templateId: f.templateId || "", guests: f.guests || [], bodyChanged: !!f.bodyChanged,
                            recurrenceChanged: !!f.recurrenceChanged, targetAudience: f.targetAudience || 0, scope: f.scope || "",
                            outlook: f.outlook || {}, schedulingEvent: f.schedulingEvent || null
                        }
                        // (A channel meeting's page sends its place chips and the
                        // rooms it keeps.)
                        if (f.locations) { out.locations = f.locations; if (f.rooms) out.rooms = f.rooms }
                        if (f.recurrence) {
                            const r = f.recurrence, pattern = { patternType: r.patternType }
                            for (const k of ["daily", "weekly", "monthly", "yearly"]) if (r[k]) pattern[k] = r[k]
                            const range = { startDate: root.isoLocal(root.midnight(r.range && r.range.startDate ? r.range.startDate : f.start)) }
                            if (r.range && r.range.endDate) range.endDate = root.isoLocal(root.midnight(r.range.endDate))
                            out.recurrence = { pattern: pattern, range: range }
                        }
                        // (A channel meeting's update goes to its team's calendar by
                        // its iCalUId and start, as Teams' form sends a team event's.)
                        if (out.editingId) root.calendarAction("update", JSON.stringify({ id: out.editingId, form: out, joinUrl: form.event.join_url || "", eventType: form.event.event_type || "",
                                                                                          icalUid: out.channel ? form.event.ical_uid || "" : "", startUtc: form.event.start_utc || "", seriesMasterId: form.event.series_master_id || "", calendar: form.event.calendar_id || "" }))
                        else root.calendarAction("schedule", JSON.stringify({ form: out }))
                    }
                    onCancelMeeting: (note, scope) => {
                        const e = root.withTeam(form.event)
                        root.calendarAction("cancel", JSON.stringify({ event: e, teamId: e.team_id || "", note: note, scope: scope }))
                    }
                    onRespond: (response, send, msg, series) => {
                        const e = form.event
                        const id = series && e.series_master_id ? e.series_master_id : e.id
                        root.calendarAction("respond", JSON.stringify({ id: id, event: { id: e.id, ical_uid: e.ical_uid, event_type: e.event_type, start_utc: e.start_utc, series_master_id: e.series_master_id }, series: !!series, response: response, send: send, note: msg }))
                        formLayer.visible = false
                    }
                    onJoin: root.joinMeeting(form.event.join_url, form.event.subject || qsTr("Meeting"))
                    onOpenChat: root.openMeetingChat(form.event.join_url, form.event.subject || qsTr("Meeting"))
                    onCopyLink: { textCopy.text = form.event.join_url || ""; textCopy.selectAll(); textCopy.copy() }
                    // Forward: a team calendar's event by its id there, your
                    // invitation by yours.
                    onForwardMeeting: (people, note) => {
                        const team = String(form.event.calendar_id || "").startsWith("group:") ? String(form.event.calendar_id).replace(/^group:/, "") : ""
                        root.calendarAction("forward", JSON.stringify({ team: team, id: form.event.id || "", people: people, note: note }))
                    }
                    onAddToCalendar: root.calendarAction("addToMyCalendar", JSON.stringify({ group: String(form.event.calendar_id || "").replace(/^group:/, ""), id: form.event.id }))
                }
            }
        }
    }
    /// The scheduling form and event page, once made (null before).
    readonly property var form: formLoader.item
    /// The form, made now if it isn't yet.
    function needForm() {
        formLoader.active = true
        return formLoader.item
    }
    /// A command of the event page (Outlook's event form, MeetingForm's
    /// command bar and fields) for its event.
    function formAct(a) {
        const e = form ? form.event : null
        if (!a || !e || !e.id) return
        if (a === "popout") { popOutForm(); return }
        if (a.startsWith("reminder:")) {
            const m = parseInt(a.slice(9))
            calendarAction("patchEvent", JSON.stringify({ id: e.id, patch: m < 0 ? { isReminderOn: false } : { isReminderOn: true, reminderMinutesBeforeStart: m } }))
        } else if (a.startsWith("cat:")) calendarAction("patchEvent", JSON.stringify({ id: e.id, patch: { categories: form.eventCategories } }))
        else if (a === "private") calendarAction("patchEvent", JSON.stringify({ id: e.id, patch: { sensitivity: form.sensitivity } }))
        else if (a.startsWith("patch:")) calendarAction("patchEvent", JSON.stringify({ id: e.id, patch: JSON.parse(a.slice(6)) }))
        else if (a.startsWith("csv:")) calendarAction("saveCsv", JSON.stringify({ name: (e.subject || "Tracking") + ".csv", rows: JSON.parse(a.slice(4)) }))
        else if (a === "delete") { formLayer.visible = false; tileAct(e, "delete") }
        else if (a === "apps") openOwaItem(e, "")
        else tileAct(e, a)
    }
    /// The event page in a window of its own (Outlook's form's Open in new
    /// window): the form moves into the window and back when it closes.
    function popOutForm() {
        const w = formWindow.createObject(null, { title: (form.event.subject || qsTr("(No title)")) + " | " + qsTr("Calendar") })
        form.parent = w.contentItem
        form.poppedOut = true
        formLayer.visible = false
        w.show()
        popoutForTest = w
    }
    Component {
        id: formWindow
        Window {
            id: fw
            width: root.Window.window ? root.Window.window.width : 1280
            height: root.Window.window ? root.Window.window.height : 680
            color: root.calOff
            onClosing: {
                form.parent = formLoader
                form.poppedOut = false
                Qt.callLater(() => fw.destroy())
            }
            Connections { target: form; function onClosed() { if (form.poppedOut) fw.close() } }
        }
    }
    // Make sure the form never covers a calendar it didn't start from.
    property alias formOpen: formLayer.visible
}
