// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// A series' own rule as read, in the meeting form (TASK-1065). The form shows
// a series read from elsewhere lossily ("the fourth Thursday" as a day of the
// month, "12 times" as no end); `read` marks a repeat as that reading, and
// while its unit and weekdays stay, Rust sends the series' own pattern and
// range kind (recurrenceKept) with what was changed of it: the count
// (`intervalSet`, Repeat every), the end (`rangeSet`, an end date set or
// removed) and the start (`startSet`, a new start in Set recurrence: the
// range starts there, and a monthly or yearly series by date takes the new
// start's day, as the form shows it). A new unit or weekday is a new rule,
// the form's.
// Node's tests: desktop/tests/series_kept.test.mjs.

/// `to`, a repeat made from `from`, keeps `from`'s reading and what was
/// already changed of it; a new start only with `start` (not for this and
/// all following events, whose start is the event's day, not a new rule's:
/// "day 31" from the 30th stays day 31).
export function keepRead(from, to, start = true) {
    if (!from || !from.read) return to;
    to.read = true;
    to.graph = from.graph;
    if (from.rangeSet) to.rangeSet = true;
    if (from.intervalSet) to.intervalSet = true;
    if (start && from.startSet) to.startSet = true;
    return to;
}

const time = d => (d ? d.getTime() : 0);

/// `made`, the repeat the form made from new values, after `was`: still the
/// rule as read while its unit and weekdays are, marked with what changed.
export function marked(was, made) {
    if (was && was.read && made.unit === was.unit
        && String(made.days.slice().sort()) === String(was.days.slice().sort())) {
        keepRead(was, made);
        if (time(made.end) !== time(was.end)) made.rangeSet = true;
        if (made.interval !== was.interval) made.intervalSet = true;
        if (time(made.start) !== time(was.start)) made.startSet = true;
    }
    return made;
}

/// The form's flags for Rust (MeetingForm's recurrenceKept,
/// recurrenceRangeSet, recurrenceIntervalSet): only for a changed repeat.
export function flags(r, edited) {
    const kept = !!(edited && r && r.read);
    return {
        recurrenceKept: kept,
        recurrenceRangeSet: kept && !!r.rangeSet,
        recurrenceIntervalSet: kept && !!r.intervalSet,
        recurrenceStartSet: kept && !!r.startSet,
    };
}

/// What the calendar backend's keptRepeatText takes of a repeat for its
/// words (the series' recurrence as read and the marks a save sends), or
/// null when it isn't the rule as read.
export function keptArgs(r) {
    if (!r || !r.read || !r.graph) return null;
    return { read: r.graph, marks: [!!r.intervalSet, !!r.rangeSet, !!r.startSet] };
}
