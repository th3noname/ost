// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

.pragma library
// The calendar's layout rules, as Teams' hosted Outlook calendar applies
// them (read from its bundle, owa.HostedCalendarFunctionalBoot and the
// navigation toolbar chunk, on 2026-11-29, and checked live in Teams on the
// web and desktop as ost-test1; docs/spec/calendar.md). Plain functions, so
// desktop/tests/calendar_layout.test.mjs can run them under Node.

/// A tile's text line height (Outlook's ItemContentLineHeight).
var LINE = 16;

/// The first day Work week shows for `d`: the first work day of the week
/// that holds `d`, weeks starting on `weekStart` (0 Sunday, Outlook's
/// default). So a Sunday opens on the coming Monday and a Saturday stays on
/// the week that is ending (Outlook's getDateRange for WorkWeek).
function workWeekStart(d, weekStart, workDays) {
    var ws = weekStart === undefined ? 0 : weekStart;
    var wd = workDays && workDays.length ? workDays : [1, 2, 3, 4, 5];
    var s = new Date(d.getFullYear(), d.getMonth(), d.getDate());
    s.setDate(s.getDate() - (s.getDay() - ws + 7) % 7);
    for (var i = 0; i < 7; i++) {
        var c = new Date(s.getFullYear(), s.getMonth(), s.getDate() + i);
        if (wd.indexOf(c.getDay()) >= 0) return c;
    }
    return s;
}

/// Midnight of the first day of the week holding `d`, weeks starting on
/// `weekStart` (Outlook's "Show the first day of the week as": 0 Sunday …
/// 6 Saturday).
function weekStartOf(d, weekStart) {
    var ws = weekStart === undefined ? 0 : weekStart;
    return new Date(d.getFullYear(), d.getMonth(), d.getDate() - (d.getDay() - ws + 7) % 7);
}

/// The days Work week shows for `d`: the work days of the week holding it,
/// in the week's order (Outlook's WorkWeek range: work days Sunday, Monday,
/// Wednesday and Friday with weeks from Monday show Mon, Wed, Fri, Sun;
/// Teams on the web, 2026-12-09). No work days: Monday to Friday.
function workWeekDays(d, weekStart, workDays) {
    var wd = workDays && workDays.length ? workDays : [1, 2, 3, 4, 5];
    var s = weekStartOf(d, weekStart), out = [];
    for (var i = 0; i < 7; i++) {
        var c = new Date(s.getFullYear(), s.getMonth(), s.getDate() + i);
        if (wd.indexOf(c.getDay()) >= 0) out.push(c);
    }
    return out;
}

/// The week number Outlook shows beside the mini month and after the range
/// ("(Week 50)") for the week holding `d`. `rule` is Outlook's
/// FirstWeekOfYear: 2 the first week with four days of the new year, 3 the
/// first full week, anything else (0 not set, 1) the week holding January 1,
/// so December's last days are already week 1 (Teams, 2026-12-09: Dec 28,
/// 2026 – Jan 3, 2027 is week 1 with weeks from Monday).
function weekNumber(d, weekStart, rule) {
    var wk = weekStartOf(d, weekStart);
    function first(y) {
        var j = new Date(y, 0, 1), s = weekStartOf(j, weekStart);
        var inYear = 7 - Math.round((j - s) / 86400000);
        if (rule === 2) return inYear >= 4 ? s : new Date(s.getFullYear(), s.getMonth(), s.getDate() + 7);
        if (rule === 3) return inYear === 7 ? s : new Date(s.getFullYear(), s.getMonth(), s.getDate() + 7);
        return s;
    }
    for (var y = wk.getFullYear() + 1; y >= wk.getFullYear() - 1; y--) {
        var f = first(y);
        if (wk >= f) return Math.round((Date.UTC(wk.getFullYear(), wk.getMonth(), wk.getDate()) - Date.UTC(f.getFullYear(), f.getMonth(), f.getDate())) / 604800000) + 1;
    }
    return 1;
}

/// Outlook's category colours by preset ("preset0" … "preset24"): the
/// colour a categorized event's tile is drawn in, as the calendar's own
/// colour is (its shades by the same generator), read from Teams' hosted
/// calendar bundle 2026-12-09 (the category colour enum Cranberry 0,
/// Bronze 1, Peach 2, Marigold 3, LightGreen 4, LightTeal 5, Lime 6,
/// SkyBlue 7, Lavender 8, Pink 9, Silver 10, Steel 11, Beige 12, Mink 13,
/// Charcoal 14, DarkRed 15, DarkOrange 16, DarkBrown 17, Gold 18,
/// DarkGreen 19, DarkTeal 20, Forest 21, DarkBlue 22, DarkPurple 23,
/// Plum 24, and each one's calendarColor). Checked on tiles: Red category
/// (preset0) busy #EEACB2 with a #C50F1F bar, Yellow (preset3) tentative
/// #FCEFD3, Blue (preset7) free #D4F4FD.
var CATEGORY_COLORS = ["#C50F1F", "#A74109", "#FF8C00", "#EAA300", "#13A10E", "#00B7C3", "#73AA24", "#00BCF2",
                       "#7160E8", "#E43BA6", "#859599", "#005B70", "#7A7574", "#5D5A58", "#393939", "#750B1C",
                       "#DA3B01", "#4D291C", "#C19C00", "#0B6A0B", "#006666", "#498205", "#003966", "#401B6C",
                       "#77004D"];

/// A category's colour from its master-list colour ("presetN"); "" for
/// none (Outlook's None, -1).
function categoryColor(preset) {
    var m = /^preset(\d+)$/i.exec(preset || "");
    return m && +m[1] < CATEGORY_COLORS.length ? CATEGORY_COLORS[+m[1]] : "";
}

/// Where a dragged event lands (Outlook's surface drag, Teams on the web
/// 2026-12-09): moved by `dayDelta` days and `dyMinutes` (the drag's
/// height in minutes), its start snapped to the time scale's slots
/// (`slot` minutes) and its length kept. [start, end] as Dates.
function dropTimes(start, end, dayDelta, dyMinutes, slot) {
    var sm = start.getHours() * 60 + start.getMinutes();
    var target = Math.round((sm + dyMinutes) / slot) * slot;
    var len = end - start;
    target = Math.max(0, Math.min(1440 - Math.max(slot, Math.min(1440, len / 60000)), target));
    var s = new Date(start.getFullYear(), start.getMonth(), start.getDate() + dayDelta, 0, target);
    return [s, new Date(s.getTime() + len)];
}

/// A resized event (its top or bottom handle dragged `dyMinutes`): that
/// edge snapped to the slots, at least one slot long. [start, end].
function resizeTimes(start, end, edge, dyMinutes, slot) {
    function snap(d) {
        var m = d.getHours() * 60 + d.getMinutes() + dyMinutes;
        m = Math.round(m / slot) * slot;
        return new Date(d.getFullYear(), d.getMonth(), d.getDate(), 0, m);
    }
    if (edge === "top") {
        var s = snap(start);
        if (end - s < slot * 60000) s = new Date(end.getTime() - slot * 60000);
        return [s, end];
    }
    var e = snap(end);
    if (e - start < slot * 60000) e = new Date(start.getTime() + slot * 60000);
    return [start, e];
}

/// Teams' calendar keys (Outlook's hosted calendar, tried in Teams on the
/// web 2026-12-09) as {act, arg}, or null: Alt+Shift+1/2/3/4 Day, Work
/// week, Week, Month ("view"); Alt+1…7 that many days ("days");
/// Ctrl+Alt+Left/Right the previous / next period, Alt+Up/Down the
/// previous / next week, Alt+PageUp/PageDown the previous / next month
/// ("shift": {unit, by}); Home and Alt+Shift+Y today; Alt+F1 the side pane;
/// F6, Shift+F6 and Ctrl+Shift+Tab the calendar's regions ("region").
/// `key` is "1"…"9", "Up", "Down", "Left", "Right", "PageUp", "PageDown",
/// "Home", "Y", "F1", "F6" or "Tab".
function keyAction(key, alt, ctrl, shift) {
    var views = { "1": "day", "2": "workweek", "3": "week", "4": "month" };
    if (alt && shift && !ctrl && views[key]) return { act: "view", arg: views[key] };
    if (alt && !shift && !ctrl && /^[1-7]$/.test(key)) return { act: "days", arg: +key };
    if (ctrl && alt && !shift && (key === "Left" || key === "Right")) return { act: "shift", arg: { unit: "period", by: key === "Left" ? -1 : 1 } };
    if (alt && !ctrl && !shift && (key === "Up" || key === "Down")) return { act: "shift", arg: { unit: "week", by: key === "Up" ? -1 : 1 } };
    if (alt && !ctrl && !shift && (key === "PageUp" || key === "PageDown")) return { act: "shift", arg: { unit: "month", by: key === "PageUp" ? -1 : 1 } };
    if ((key === "Home" && !alt && !ctrl && !shift) || (key === "Y" && alt && shift && !ctrl)) return { act: "today" };
    if (key === "F1" && alt && !ctrl && !shift) return { act: "pane" };
    if (key === "F6" && !alt && !ctrl) return { act: "region", arg: shift ? -1 : 1 };
    if (key === "Tab" && ctrl && shift && !alt) return { act: "region", arg: -1 };
    // Ctrl+P prints; Ctrl+Alt+F forwards the focused meeting (Teams on the
    // web, 2026-12-09: the event's page with its Forward box; nothing on
    // an appointment).
    if (key === "P" && ctrl && !alt && !shift) return { act: "print" };
    if (key === "F" && ctrl && alt && !shift) return { act: "forward" };
    return null;
}

/// Pixels of text to lines (Outlook: under one line is none).
function linesOf(px) { return px < LINE ? 0 : Math.ceil(px / LINE); }

/// Outlook's line sharing for a tile 40 px or taller: the subject,
/// location and organizer's heights (px) cut to fit `avail` px, taking
/// lines from the organizer, then the location, then the subject (each
/// down to one), then dropping the organizer, then the location. With
/// icons at the bottom and no line to spare, the last field gives one up.
function shareLines(avail, subject, location, organizer, icons) {
    var a = linesOf(subject), r = linesOf(location), o = linesOf(organizer);
    var max = Math.floor(avail / LINE);
    for (var n = a + r + o; n > max; n--) {
        if (o > 1) o -= 1;
        else if (r > 1) r -= 1;
        else if (a > 1) a -= 1;
        else if (o > 0) o = 0;
        else r = 0;
    }
    var last = o > 0 ? "organizer" : r > 0 ? "location" : "subject";
    if (icons && max - (a + r + o) === 0) {
        if (last === "organizer" && o > 1) o -= 1;
        else if (last === "location" && r > 1) r -= 1;
        else if (last === "subject" && a > 1) a -= 1;
    }
    return { subject: a, location: r, organizer: o };
}

/// A tile's lines (Outlook's CalendarSurfaceItem40pxOrMore): `content` is
/// the tile's height less 4 px top and bottom; `natural` the wrapped
/// heights (px) of the subject, location and organizer at the tile's
/// width; `shown` which of location and organizer the tile has. First
/// each field gets a line and the subject the rest; when that leaves the
/// subject several lines beside a location or organizer, the natural
/// heights are shared instead (all of them when they fit, else cut by
/// shareLines). An organizer left without a line follows the location on
/// its line (`organizerInline`).
function tileLines(content, natural, shown, icons) {
    var none = { subject: 0, location: 0, organizer: 0, organizerInline: false };
    if (content <= 0) return none;
    var loc = shown.location ? LINE : 0, org = shown.organizer ? LINE : 0;
    var s = shareLines(content, Math.max(LINE, content - loc - org), loc, org, icons);
    if (!(s.subject > 1 && (s.location > 0 || s.organizer > 0))) {
        s.organizerInline = !!shown.organizer && s.organizer === 0;
        return s;
    }
    var nat = {
        subject: Math.floor(natural.subject / LINE),
        location: shown.location ? Math.floor(natural.location / LINE) : 0,
        organizer: shown.organizer ? Math.floor(natural.organizer / LINE) : 0
    };
    var e = Math.floor(content / LINE), sum = nat.subject + nat.location + nat.organizer;
    var out = sum > e || (sum === e && icons)
        ? shareLines(content, nat.subject * LINE, nat.location * LINE, nat.organizer * LINE, icons)
        : nat;
    out.organizerInline = !!shown.organizer && out.organizer === 0;
    return out;
}

/// Which fields a tile shows (Outlook): the location unless the event has
/// ended (Teams' "Dim past events") and the organizer for a meeting; a
/// canceled or declined event shows neither.
function tileFields(hasLocation, isMeeting, hasOrganizer, past, canceled) {
    return { location: !!hasLocation && !past && !canceled, organizer: !!isMeeting && !!hasOrganizer && !canceled };
}

/// The calendar's toolbar overflow (Fluent's priority overflow, as the
/// navigation toolbar uses it with an overflow padding of 102 px): `items`
/// in toolbar order as {key, w, p}; while they don't fit in `room` (the
/// toolbar's width less the padding), items go into "More options",
/// lowest priority first and, at equal priority, the last first. Once any
/// item is in the menu, the menu's button (`menuW`) takes room too.
/// Returns the keys moved into the menu.
var OVERFLOW_PADDING = 102;
function overflowKeys(room, items, menuW) {
    var total = 0, i;
    for (i = 0; i < items.length; i++) total += items[i].w;
    if (total <= room) return [];
    var order = [];
    for (i = 0; i < items.length; i++) order.push(i);
    order.sort(function (x, y) { return items[x].p - items[y].p || y - x; });
    var hidden = [];
    for (i = 0; i < order.length; i++) {
        hidden.push(items[order[i]].key);
        total -= items[order[i]].w;
        if (total + menuW <= room) break;
    }
    return hidden;
}

/// Outlook's width buckets: the calendar frame's width, less a side pane
/// (Copilot's) when one is open. Labels on Today, Meet now and New show
/// from 1000 px (the toolbar's hide-text rule); below, the buttons are
/// icons.
function toolbarLabels(frameWidth) { return frameWidth >= 1000; }

/// The navigation pane folds away (and opens over the calendar from its
/// toggle) below 1080 px in Month, below 1000 px with four or more day
/// columns and below 692 px with fewer (Outlook's
/// shouldShowLeftNavAsOverlay).
function paneOverlay(frameWidth, month, columns) {
    if (month) return frameWidth < 1080;
    return columns >= 4 ? frameWidth < 1000 : frameWidth < 692;
}

/// The month the date picker shows (TASK-0744): the month view's month,
/// else the month of the view's first day. It takes the view's name, not
/// CalendarView's monthView: in onViewChanged that binding may not have
/// caught up yet, and December 2026's grid starts on Sun Nov 29, so the
/// picker stayed on November.
function pickerMonth(view, focusMonth, start) {
    const d = view === "month" ? focusMonth : start;
    return new Date(d.getFullYear(), d.getMonth(), 1);
}

/// The date picker's frames for `n` days from its cell `at` (a 7-day
/// grid): one per row they cover, {col, cell, days} (TASK-0752; a Day
/// view of several days over a week's end, Codex).
function frameRows(at, n) {
    const rows = [];
    let cell = at, left = n;
    while (left > 0) {
        const col = cell % 7, days = Math.min(7 - col, left);
        rows.push({ col: col, cell: cell, days: days });
        cell += days; left -= days;
    }
    return rows;
}

/// A day's timed pieces ({s, e} in minutes) side by side, as Teams lays
/// them: by start, the longer first when they start together (TASK-0746:
/// 10:00-11:00 before 10:00-10:30), each in the first lane free by its
/// start; every piece of a cluster of overlapping ones gets the cluster's
/// lane count. Sorts the list in place and returns it.
function layLanes(list) {
    list.sort(function (x, y) { return x.s - y.s || y.e - x.e; });
    let cluster = [], laneEnds = [], clusterEnd = -1;
    function close() {
        for (let i = 0; i < cluster.length; i++) cluster[i].lanes = laneEnds.length;
        cluster = []; laneEnds = [];
    }
    for (let i = 0; i < list.length; i++) {
        const p = list[i];
        if (p.s >= clusterEnd) { close(); clusterEnd = -1; }
        let lane = laneEnds.findIndex(function (t) { return t <= p.s; });
        if (lane < 0) { lane = laneEnds.length; laneEnds.push(p.e); } else laneEnds[lane] = p.e;
        p.lane = lane;
        cluster.push(p);
        clusterEnd = Math.max(clusterEnd, p.e);
    }
    close();
    return list;
}

/// Where an opened event's window sits over the calendar area (Teams
/// 26334's event page and New event, TASK-0739): 90 % of the area's width
/// up to 1122 and 95 % of its height, centred (measured from 882 x 529 to
/// 1532 x 804: 1122 x 764 at 205, 20 in Teams desktop's 1532 x 804).
function pageWindow(areaWidth, areaHeight) {
    const w = Math.max(0, Math.min(1122, Math.round(areaWidth * 0.9))), h = Math.max(0, Math.round(areaHeight * 0.95));
    return { x: Math.round((areaWidth - w) / 2), y: Math.round((areaHeight - h) / 2), w: w, h: h };
}

/// Where the week grid scrolls when a +N chip is clicked (TASK-1057): the
/// nearest hidden event CHIP_SCROLL_MARGIN below the grid's top, as Teams
/// 26334 puts it (40 px, half an hour at 80 px an hour, measured at the
/// top chip), kept inside the grid.
var CHIP_SCROLL_MARGIN = 40;
function chipScrollY(nearMinutes, hourHeight, contentHeight, viewHeight) {
    return Math.max(0, Math.min(contentHeight - viewHeight, nearMinutes / 60 * hourHeight - CHIP_SCROLL_MARGIN));
}
