// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// A series' start in the meeting form (desktop/qml/series_start.mjs,
// TASK-1015): one Start date, as in Teams 26334's panel. `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import * as S from "../qml/series_start.mjs";

const at = (y, m, d, h = 0, min = 0) => new Date(y, m - 1, d, h, min);
const move = o => S.afterMove(Object.assign({ loading: false, occurrence: false, end: null }, o));

test("a series moves with the Start date to its day", () => {
    const r = move({ start: at(2027, 1, 11), from: at(2027, 1, 11, 10), to: at(2027, 1, 18, 10) });
    assert.deepEqual(r, { start: at(2027, 1, 18), end: null });
    // At midnight, whatever time the event starts.
    assert.deepEqual(move({ start: at(2027, 1, 11), from: at(2027, 1, 11, 10), to: at(2027, 1, 8, 17, 30) }).start, at(2027, 1, 8));
});

test("its Until stays, unless it would end before the new start", () => {
    const end = at(2027, 1, 15);
    assert.equal(move({ start: at(2027, 1, 11), end, from: at(2027, 1, 11, 10), to: at(2027, 1, 13, 10) }).end, end);
    assert.deepEqual(move({ start: at(2027, 1, 11), end, from: at(2027, 1, 11, 10), to: at(2027, 1, 20, 10) }).end, at(2027, 1, 20));
});

test("a series read from elsewhere that starts later keeps its dates while only the time changes", () => {
    // Graph's range starts a week after the first event: opened, its time moved, saved.
    assert.equal(move({ start: at(2027, 1, 18), from: at(2027, 1, 11, 10), to: at(2027, 1, 11, 11, 30) }), null);
    assert.equal(move({ start: at(2027, 1, 18), from: at(2027, 1, 11, 10), to: at(2027, 1, 11, 10) }), null);
});

test("nothing moves while the form loads, for one occurrence, or without a previous start", () => {
    const o = { start: at(2027, 1, 18), from: at(2027, 1, 11, 10), to: at(2027, 1, 25, 10) };
    assert.equal(move(Object.assign({}, o, { loading: true })), null);
    assert.equal(move(Object.assign({}, o, { occurrence: true })), null);
    assert.equal(move(Object.assign({}, o, { from: null })), null);
    assert.equal(move(Object.assign({}, o, { from: new Date(NaN) })), null);
    assert.equal(move(Object.assign({}, o, { start: null })), null);
});

test("a Start date moved onto the series' own start day changes nothing", () => {
    assert.equal(move({ start: at(2027, 1, 18), from: at(2027, 1, 11, 10), to: at(2027, 1, 18, 9) }), null);
});

test("a meeting made a series while editing starts on its own Start date", () => {
    // Recurring on a one-off meeting on Wednesday Jan 13, 2027 at 10 AM.
    const d = S.defaultSeries(at(2027, 1, 13, 10));
    assert.deepEqual(d, { unit: "week", days: [3], start: at(2027, 1, 13), end: at(2027, 7, 7) });
    // The repeat list on the same meeting: every choice from its own day.
    for (const i of [1, 2, 3, 4, 5, 6]) assert.deepEqual(S.preset(i, at(2027, 1, 13, 10), null).start, at(2027, 1, 13), `choice ${i}`);
    assert.deepEqual(S.preset(1, at(2027, 1, 13, 10), null).days, [1, 2, 3, 4, 5]);
    assert.deepEqual(S.preset(2, at(2027, 1, 13, 10), null), { unit: "day", interval: 1, days: [3], start: at(2027, 1, 13), end: null });
    assert.equal(S.preset(0, at(2027, 1, 13, 10), null), null);
});

test("Custom on a series keeps its own start and end; another choice starts it on the Start date", () => {
    // A series read from elsewhere, its range a week after the event.
    const series = { unit: "week", interval: 2, days: [3, 5], start: at(2027, 1, 20), end: at(2027, 3, 31) };
    assert.deepEqual(S.preset(6, at(2027, 1, 13, 10), series), series);
    assert.deepEqual(S.preset(3, at(2027, 1, 13, 10), series), { unit: "week", interval: 1, days: [3], start: at(2027, 1, 13), end: null });
});

test("a new series starts where Teams 26334's form starts one: on the event's own day", () => {
    // cal54 (testpc2, OST Test 2, 2026-12-23): Teams' CreateCalendarEvent for a daily series on
    // Wed Dec 23, 2026 10:00 sent RecurrenceRange StartDate "2026-12-23", and for a weekly one
    // at 17:00 WeeklyRecurrence DaysOfWeek "Wednesday" with StartDate "2026-12-23"; Graph's
    // masters started on Dec 23. OST's Daily and Weekly choices for the same events agree.
    assert.deepEqual(S.preset(2, at(2026, 12, 23, 10), null), { unit: "day", interval: 1, days: [3], start: at(2026, 12, 23), end: null });
    assert.deepEqual(S.preset(3, at(2026, 12, 23, 17), null), { unit: "week", interval: 1, days: [3], start: at(2026, 12, 23), end: null });
    assert.deepEqual(S.defaultSeries(at(2026, 12, 23, 17)).start, at(2026, 12, 23));
});
