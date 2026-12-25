// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// A series' start in the meeting form (TASK-1015). Teams 26334's time panel
// has one Start date for a series and no separate range start (cal54pre,
// testpc2, 2026-12-23): a series starts on the event's Start date, and moving
// that date moves the series with it. A series read from elsewhere (Outlook,
// Graph) may start its range later than its first event; it keeps that start
// until someone moves the Start date, so opening and saving it changes no date.

/// The local day a time falls on, at midnight.
export function dayOf(d) {
    return new Date(d.getFullYear(), d.getMonth(), d.getDate());
}

function sameDay(a, b) {
    return a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();
}

/// The series' new start and end once the event's start moves from `from` to
/// `to`, or null when the series stays as it is: while the form loads, for one
/// occurrence of a series (its own start isn't the series'), without a
/// previous start, and when only the time changed (a later range start read
/// from elsewhere is kept). Otherwise the series starts on `to`'s day; an
/// end ("Until") that would fall before it moves to that day, as a range may
/// not end before it starts.
export function afterMove({ loading, occurrence, start, end, from, to }) {
    if (loading || occurrence || !start || !from || !to) return null;
    if (Number.isNaN(from.getTime()) || Number.isNaN(to.getTime()) || sameDay(from, to)) return null;
    const s = dayOf(to);
    if (s.getTime() === start.getTime()) return null;
    return { start: s, end: end && end.getTime() < s.getTime() ? new Date(s) : end };
}


/// A series made from a meeting that isn't one yet (Recurring, or the repeat
/// list, in a new form or while editing): weekly on its weekday from its own
/// Start date, until the last such weekday within six months (Outlook's
/// default).
export function defaultSeries(eventStart) {
    const s = dayOf(eventStart), e = new Date(s);
    e.setMonth(e.getMonth() + 6);
    while (e.getDay() !== s.getDay()) e.setDate(e.getDate() - 1);
    return { unit: "week", days: [s.getDay()], start: s, end: e };
}

/// The repeat list's choice `i` (1 Every weekday, 2 Daily, 3 Weekly,
/// 4 Monthly, 5 Yearly, 6 Custom) as Set recurrence opens with it: from the
/// meeting's own Start date, but for Custom on a series, which keeps its own
/// start and end (a series read from elsewhere keeps its dates).
export function preset(i, eventStart, series) {
    const s = dayOf(eventStart), day = [s.getDay()];
    if (i === 6 && series) return { unit: series.unit, interval: series.interval, days: series.days, start: series.start, end: series.end };
    const p = [null, { unit: "week", days: [1, 2, 3, 4, 5] }, { unit: "day", days: day }, { unit: "week", days: day },
               { unit: "month", days: day }, { unit: "year", days: day }, { unit: "week", days: day }][i];
    return p ? { unit: p.unit, interval: 1, days: p.days, start: s, end: null } : null;
}
