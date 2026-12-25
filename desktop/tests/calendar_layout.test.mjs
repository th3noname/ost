// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// The calendar's layout rules (desktop/qml/calendar_layout.js, TASK-0407),
// with Node's own test runner: `node --test desktop/tests/`. The cases are
// what Teams showed for ost-test1's calendar on 2026-11-29 (Teams on the
// web and desktop, read over CDP).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const SOURCE = readFileSync(new URL("../qml/calendar_layout.js", import.meta.url), "utf8")
    .replace(/^\.pragma library\s*$/m, "");
const lib = {};
vm.runInNewContext(SOURCE + "\nObject.assign(out, { dropTimes, resizeTimes, keyAction, workWeekStart, weekStartOf, workWeekDays, weekNumber, categoryColor, linesOf, shareLines, tileLines, tileFields, overflowKeys, toolbarLabels, paneOverlay, pickerMonth, layLanes, frameRows, OVERFLOW_PADDING, pageWindow, chipScrollY, CHIP_SCROLL_MARGIN });", { out: lib, Date });
// Arrays and objects from the script's own realm, as plain ones here.
const plain = v => v instanceof Date || typeof v !== "object" ? v : JSON.parse(JSON.stringify(v));
const L = Object.fromEntries(Object.entries(lib).map(([k, f]) => [k, typeof f === "function" ? (...a) => plain(f(...a)) : f]));

const day = d => [d.getFullYear(), d.getMonth() + 1, d.getDate()].join("-");

test("Work week on a Sunday opens on the coming week", () => {
    assert.equal(day(L.workWeekStart(new Date(2026, 10, 29))), "2026-11-30");
});

test("Work week on a Saturday stays on the week that is ending", () => {
    // Teams: picking Saturday 11/28 shows November 23–27.
    assert.equal(day(L.workWeekStart(new Date(2026, 10, 28))), "2026-11-23");
});

test("Work week on a weekday shows its own week", () => {
    assert.equal(day(L.workWeekStart(new Date(2026, 11, 2, 15, 30))), "2026-11-30");
    assert.equal(day(L.workWeekStart(new Date(2026, 10, 30))), "2026-11-30");
    assert.equal(day(L.workWeekStart(new Date(2026, 11, 4))), "2026-11-30");
});

test("Work week across a month and a year", () => {
    assert.equal(day(L.workWeekStart(new Date(2027, 0, 3))), "2027-1-4");
    assert.equal(day(L.workWeekStart(new Date(2027, 0, 1))), "2026-12-28");
});

test("Work week follows the week's first day and the work days", () => {
    // A Monday-first week: Sunday belongs to the week that is ending.
    assert.equal(day(L.workWeekStart(new Date(2026, 10, 29), 1)), "2026-11-23");
    // Tuesday to Saturday work days.
    assert.equal(day(L.workWeekStart(new Date(2026, 10, 29), 0, [2, 3, 4, 5, 6])), "2026-12-1");
});

test("Week starts on the first day of the week from your settings", () => {
    // Monday first: a Sunday is the end of its week.
    assert.equal(day(L.weekStartOf(new Date(2026, 11, 13, 15), 1)), "2026-12-7");
    assert.equal(day(L.weekStartOf(new Date(2026, 11, 7), 1)), "2026-12-7");
    // Sunday first (Outlook's default), and Saturday first.
    assert.equal(day(L.weekStartOf(new Date(2026, 11, 9))), "2026-12-6");
    assert.equal(day(L.weekStartOf(new Date(2026, 11, 9), 6)), "2026-12-5");
});

test("Work week shows only the work days, in the week's order", () => {
    // OST Test 2 in Teams on 2026-12-09: Monday first, work days Sunday,
    // Monday, Wednesday and Friday → "December 7–13", Mon 7, Wed 9, Fri 11, Sun 13.
    const days = Array.from(lib.workWeekDays(new Date(2026, 11, 8), 1, [0, 1, 3, 5]), day);
    assert.deepEqual(days, ["2026-12-7", "2026-12-9", "2026-12-11", "2026-12-13"]);
    // Tuesday to Saturday with weeks from Monday: December 8–12.
    assert.deepEqual(Array.from(lib.workWeekDays(new Date(2026, 11, 13), 1, [2, 3, 4, 5, 6]), day),
        ["2026-12-8", "2026-12-9", "2026-12-10", "2026-12-11", "2026-12-12"]);
    // The default week.
    assert.equal(lib.workWeekDays(new Date(2026, 11, 8)).length, 5);
    assert.equal(day(lib.workWeekDays(new Date(2026, 11, 8), 0, [])[0]), "2026-12-7");
});

test("Week numbers as Outlook counts them", () => {
    // Teams with weeks from Monday (FirstWeekOfYear 0): Nov 30 is week 49,
    // Dec 7–13 week 50, Dec 28 – Jan 3 already week 1.
    assert.equal(L.weekNumber(new Date(2026, 10, 30), 1, 0), 49);
    assert.equal(L.weekNumber(new Date(2026, 11, 9), 1, 0), 50);
    assert.equal(L.weekNumber(new Date(2026, 11, 28), 1, 0), 1);
    assert.equal(L.weekNumber(new Date(2027, 0, 3), 1, 0), 1);
    assert.equal(L.weekNumber(new Date(2027, 0, 4), 1, 0), 2);
    // First four-day week (ISO with Monday): Jan 1, 2027 is a Friday, so
    // Dec 28 – Jan 3 is still 2026's week 53.
    assert.equal(L.weekNumber(new Date(2027, 0, 1), 1, 2), 53);
    assert.equal(L.weekNumber(new Date(2027, 0, 4), 1, 2), 1);
    // First full week, from Sunday: 2027's starts on Sunday Jan 3.
    assert.equal(L.weekNumber(new Date(2027, 0, 2), 0, 3), 52);
    assert.equal(L.weekNumber(new Date(2027, 0, 3), 0, 3), 1);
});

const hm = d => d.getHours() + ":" + String(d.getMinutes()).padStart(2, "0");

test("A dragged event lands on the slots, its length kept", () => {
    // Teams: OST cal drag C (10:00–10:30 Wed) dragged a day right and an
    // hour down (80 px at 80 px an hour) lands Thu 11:00–11:30.
    const [s, e] = [...lib.dropTimes(new Date(2026, 11, 9, 10, 0), new Date(2026, 11, 9, 10, 30), 1, 60, 30)];
    assert.equal(day(s) + " " + hm(s), "2026-12-10 11:00");
    assert.equal(hm(e), "11:30");
    // A drag of 40 minutes snaps to the nearest 30-minute slot; 14 to none.
    assert.equal(hm(lib.dropTimes(new Date(2026, 11, 9, 10, 0), new Date(2026, 11, 9, 11, 0), 0, 40, 30)[0]), "10:30");
    assert.equal(hm(lib.dropTimes(new Date(2026, 11, 9, 10, 0), new Date(2026, 11, 9, 11, 0), 0, 14, 30)[0]), "10:00");
    // Off-slot starts snap too (a 10:22 meeting dropped at 15-minute slots).
    assert.equal(hm(lib.dropTimes(new Date(2026, 11, 9, 10, 22), new Date(2026, 11, 9, 11, 52), 0, 0, 15)[0]), "10:15");
    // Never off the day's top or past its end.
    assert.equal(hm(lib.dropTimes(new Date(2026, 11, 9, 0, 30), new Date(2026, 11, 9, 1, 30), 0, -120, 30)[0]), "0:00");
    const late = lib.dropTimes(new Date(2026, 11, 9, 22, 0), new Date(2026, 11, 9, 23, 0), 0, 180, 30);
    assert.equal(hm(late[0]) + "-" + hm(late[1]), "23:00-0:00");
});

test("A resized event keeps at least one slot", () => {
    const s = new Date(2026, 11, 9, 10, 0), e = new Date(2026, 11, 9, 10, 30);
    assert.equal(hm(lib.resizeTimes(s, e, "bottom", 50, 30)[1]), "11:30");
    assert.equal(hm(lib.resizeTimes(s, e, "bottom", -80, 30)[1]), "10:30");
    assert.equal(hm(lib.resizeTimes(s, e, "top", -35, 30)[0]), "9:30");
    assert.equal(hm(lib.resizeTimes(s, e, "top", 90, 30)[0]), "10:00");
});

test("Teams' calendar keys", () => {
    assert.deepEqual(L.keyAction("1", true, false, true), { act: "view", arg: "day" });
    assert.deepEqual(L.keyAction("2", true, false, true), { act: "view", arg: "workweek" });
    assert.deepEqual(L.keyAction("3", true, false, true), { act: "view", arg: "week" });
    assert.deepEqual(L.keyAction("4", true, false, true), { act: "view", arg: "month" });
    assert.deepEqual(L.keyAction("3", true, false, false), { act: "days", arg: 3 });
    assert.equal(L.keyAction("8", true, false, false), null);
    assert.deepEqual(L.keyAction("Left", true, true, false), { act: "shift", arg: { unit: "period", by: -1 } });
    assert.deepEqual(L.keyAction("Down", true, false, false), { act: "shift", arg: { unit: "week", by: 1 } });
    assert.deepEqual(L.keyAction("PageUp", true, false, false), { act: "shift", arg: { unit: "month", by: -1 } });
    assert.deepEqual(L.keyAction("Home", false, false, false), { act: "today" });
    assert.deepEqual(L.keyAction("Y", true, false, true), { act: "today" });
    assert.deepEqual(L.keyAction("F1", true, false, false), { act: "pane" });
    assert.deepEqual(L.keyAction("F6", false, false, true), { act: "region", arg: -1 });
    assert.deepEqual(L.keyAction("Tab", false, true, true), { act: "region", arg: -1 });
    assert.deepEqual(L.keyAction("P", false, true, false), { act: "print" });
    assert.deepEqual(L.keyAction("F", true, true, false), { act: "forward" });
    // Plain arrows and Tab are the grid's own.
    assert.equal(L.keyAction("Down", false, false, false), null);
    assert.equal(L.keyAction("Tab", false, false, false), null);
    // Not bound in Teams 26304 (Teams on the web, 2026-12-09): Alt+Shift+5
    // (Month's agenda pane is off), Ctrl+Alt+1–4, Alt+Q.
    assert.equal(L.keyAction("5", true, false, true), null);
    assert.equal(L.keyAction("1", true, true, false), null);
    assert.equal(L.keyAction("Q", true, false, false), null);
    assert.equal(L.keyAction("F", false, true, false), null);
});

test("Category colours by preset", () => {
    assert.equal(L.categoryColor("preset0"), "#C50F1F");
    assert.equal(L.categoryColor("preset3"), "#EAA300");
    assert.equal(L.categoryColor("preset7"), "#00BCF2");
    assert.equal(L.categoryColor("Preset24"), "#77004D");
    assert.equal(L.categoryColor("none"), "");
    assert.equal(L.categoryColor("preset25"), "");
});

test("lines: under one line is none, part of a line is a line", () => {
    assert.equal(L.linesOf(0), 0);
    assert.equal(L.linesOf(15), 0);
    assert.equal(L.linesOf(16), 1);
    assert.equal(L.linesOf(17), 2);
});

const pick = r => [r.subject, r.location, r.organizer, r.organizerInline];

test("an hour-long meeting 163 wide: subject, location, organizer", () => {
    // "Release go/no-go": 75 tall, each field one line.
    assert.deepEqual(pick(L.tileLines(67, { subject: 16, location: 16, organizer: 16 }, { location: true, organizer: true }, false)), [1, 1, 1, false]);
});

test("an hour-long meeting 80 wide: the subject wraps, location and organizer get a line each", () => {
    // "Design review": "Design / review", "Microsoft T", "OST Test 1".
    assert.deepEqual(pick(L.tileLines(67, { subject: 32, location: 48, organizer: 16 }, { location: true, organizer: true }, false)), [2, 1, 1, false]);
});

test("an hour-long appointment 80 wide: the location keeps two lines", () => {
    // "Release prep" (not a meeting): "Release / prep", "Microsoft / Teams".
    assert.deepEqual(pick(L.tileLines(67, { subject: 32, location: 48, organizer: 0 }, { location: true, organizer: false }, false)), [2, 2, 0, false]);
});

test("a 45-minute meeting: the organizer follows the location on its line", () => {
    // "Roadmap planning": 55 tall, "Microsoft Teams Meeting OST Test 1".
    assert.deepEqual(pick(L.tileLines(47, { subject: 16, location: 16, organizer: 16 }, { location: true, organizer: true }, false)), [1, 1, 0, true]);
});

test("a tall event with only a subject gives it every line", () => {
    assert.deepEqual(pick(L.tileLines(147, { subject: 16, location: 0, organizer: 0 }, { location: false, organizer: false }, false)), [9, 0, 0, false]);
});

test("a long event shows each field whole when it fits", () => {
    assert.deepEqual(pick(L.tileLines(147, { subject: 32, location: 48, organizer: 16 }, { location: true, organizer: true }, false)), [2, 3, 1, false]);
});

test("icons at the bottom take the last spare line", () => {
    // Natural lines fill the tile exactly: with the series icon the
    // organizer, the last field, can't give one up (one line), so it stays.
    assert.deepEqual(pick(L.tileLines(67, { subject: 32, location: 16, organizer: 16 }, { location: true, organizer: true }, true)), [2, 1, 1, false]);
    // A two-line location gives one up for the icon.
    assert.deepEqual(pick(L.tileLines(67, { subject: 32, location: 32, organizer: 0 }, { location: true, organizer: false }, true)), [2, 1, 0, false]);
});

test("shareLines takes from the organizer, the location, the subject, then drops them", () => {
    assert.deepEqual(L.shareLines(32, 48, 48, 48, false), { subject: 1, location: 1, organizer: 0 });
    assert.deepEqual(L.shareLines(16, 48, 48, 48, false), { subject: 1, location: 0, organizer: 0 });
    assert.deepEqual(L.shareLines(80, 48, 48, 48, false), { subject: 3, location: 1, organizer: 1 });
});

test("tile fields: past events lose the location, canceled ones both", () => {
    assert.deepEqual(L.tileFields(true, true, true, false, false), { location: true, organizer: true });
    assert.deepEqual(L.tileFields(true, true, true, true, false), { location: false, organizer: true });
    assert.deepEqual(L.tileFields(true, true, true, false, true), { location: false, organizer: false });
    assert.deepEqual(L.tileFields(true, false, true, false, false), { location: true, organizer: false });
});

// Teams' toolbar items at 1280 (CSS px, ost-test1, "Filter applied").
const items = (range, labels) => [
    { key: "toggle", w: 32, p: 3 }, { key: "div1", w: 16, p: 9 },
    { key: "today", w: labels ? 78 : 32, p: 1 }, { key: "nav", w: 64, p: 1 },
    { key: "range", w: range, p: 1 }, { key: "sync", w: 36, p: 3 },
    { key: "view", w: 139, p: 1 }, { key: "filter", w: 151, p: 1 },
    { key: "div2", w: 16, p: 9 }, { key: "meet", w: labels ? 140 : 56, p: 3 }, { key: "new", w: labels ? 120 : 56, p: 3 }];
const room = container => container - L.OVERFLOW_PADDING;

test("toolbar overflow as Teams at 1600, 1400, 1300 and 1200", () => {
    // The toolbar is the frame less the 235 pane and 18 px.
    assert.deepEqual(L.overflowKeys(room(1279), items(266, true), 32), []);
    assert.deepEqual(L.overflowKeys(room(1079), items(266, true), 32), ["filter"]);
    assert.deepEqual(L.overflowKeys(room(979), items(266, true), 32), ["filter", "view"]);
    assert.deepEqual(L.overflowKeys(room(879), items(266, true), 32), ["filter", "view", "range"]);
    // A shorter range ("November 23–27, 2026") still fits at 1200.
    assert.deepEqual(L.overflowKeys(room(879), items(197, true), 32), ["filter", "view"]);
});

test("toolbar overflow at a 1000 px window: the view button stays clear of the range", () => {
    // The pane folds (the toolbar spans 913) and the labels go.
    assert.deepEqual(L.overflowKeys(room(913), items(266, false), 32), ["filter"]);
    // 900: the view menu goes too.
    assert.deepEqual(L.overflowKeys(room(813), items(266, false), 32), ["filter", "view"]);
});

test("toolbar overflow thresholds match Teams' to the pixel", () => {
    // Filter shows from a 1160 px toolbar, Work week from 1041.
    assert.deepEqual(L.overflowKeys(room(1160), items(266, true), 32), []);
    assert.deepEqual(L.overflowKeys(room(1159), items(266, true), 32), ["filter"]);
    assert.deepEqual(L.overflowKeys(room(1041), items(266, true), 32), ["filter"]);
    assert.deepEqual(L.overflowKeys(room(1040), items(266, true), 32), ["filter", "view"]);
});

test("toolbar overflow with Copilot's pane open", () => {
    // 1920 wide: Copilot's pane leaves a 1021 px toolbar; only Filter goes.
    assert.deepEqual(L.overflowKeys(room(1021), items(197, true), 32), ["filter"]);
    // Narrow: everything of priority 1, then New; the pane toggle and Meet
    // now stay (as measured on winpc).
    assert.deepEqual(L.overflowKeys(room(380), items(197, true), 32), ["filter", "view", "range", "nav", "today", "new"]);
});

test("labels and the folded pane follow the frame's width", () => {
    assert.equal(L.toolbarLabels(1000), true);
    assert.equal(L.toolbarLabels(999), false);
    assert.equal(L.paneOverlay(932, false, 5), true);
    assert.equal(L.paneOverlay(1000, false, 5), false);
    assert.equal(L.paneOverlay(932, false, 1), false);
    assert.equal(L.paneOverlay(691, false, 1), true);
    assert.equal(L.paneOverlay(1079, true, 7), true);
    assert.equal(L.paneOverlay(1080, true, 7), false);
});

test("The date picker shows the month view's month when its grid starts in the month before", () => {
    // December 2026's grid starts on Sun Nov 29; Teams' picker shows December (TASK-0744).
    assert.equal(day(L.pickerMonth("month", new Date(2026, 11, 1), new Date(2026, 10, 29))), "2026-12-1");
});

test("The date picker shows the month of the week's first day outside the month view", () => {
    assert.equal(day(L.pickerMonth("week", new Date(2026, 11, 1), new Date(2026, 10, 29))), "2026-11-1");
    assert.equal(day(L.pickerMonth("workweek", new Date(2026, 10, 1), new Date(2026, 11, 14))), "2026-12-1");
});

test("Events that start together are laid out longer first, as Teams 26334", () => {
    // Wed Dec 16 2026: overlap A 10:00-11:00, recurring 10:00-10:30, overlap B 10:30-11:30.
    // Teams: A in the first lane, recurring in the second with B under it.
    const laid = L.layLanes([
        { id: "recurring", s: 600, e: 630 }, { id: "A", s: 600, e: 660 }, { id: "B", s: 630, e: 690 }]);
    assert.deepEqual(laid.map(p => [p.id, p.lane, p.lanes]), [["A", 0, 2], ["recurring", 1, 2], ["B", 1, 2]]);
});

test("Events apart get a lane of their own", () => {
    const laid = L.layLanes([{ id: "x", s: 540, e: 600 }, { id: "y", s: 660, e: 690 }]);
    assert.deepEqual(laid.map(p => [p.id, p.lane, p.lanes]), [["x", 0, 1], ["y", 0, 1]]);
});

test("The date picker frames each row a range of days covers", () => {
    // A week: one row. Three days from a Saturday (cell 6): Saturday, then Sunday and Monday on the next row.
    assert.deepEqual(L.frameRows(7, 7), [{ col: 0, cell: 7, days: 7 }]);
    assert.deepEqual(L.frameRows(6, 3), [{ col: 6, cell: 6, days: 1 }, { col: 0, cell: 7, days: 2 }]);
    assert.deepEqual(L.frameRows(10, 1), [{ col: 3, cell: 10, days: 1 }]);
});

test("An opened event's window sits where Teams 26334 puts it", () => {
    // Teams desktop at 1600 x 852: the calendar area 1532 x 804, the window 1122 x 764 at 205, 20.
    assert.deepEqual(L.pageWindow(1532, 804), { x: 205, y: 20, w: 1122, h: 764 });
    // Teams on the web, its calendar 1532 x 742 down to 882 x 529 (2026-12-12).
    assert.deepEqual(L.pageWindow(1532, 742), { x: 205, y: 19, w: 1122, h: 705 });
    assert.deepEqual(L.pageWindow(1182, 742), { x: 59, y: 19, w: 1064, h: 705 });
    assert.deepEqual(L.pageWindow(1082, 629), { x: 54, y: 16, w: 974, h: 598 });
    assert.deepEqual(L.pageWindow(882, 529), { x: 44, y: 13, w: 794, h: 503 });
});

test("a +N chip scrolls its nearest hidden event 40 px below the grid's top", () => {
    // Teams 26334 (cal59): a 02:00 event at 80 px an hour lands 40 px down
    // (scrollTop 120).
    assert.equal(L.CHIP_SCROLL_MARGIN, 40);
    assert.equal(L.chipScrollY(120, 80, 1920, 600), 120);
    // A late event (from the foot's chip) the same way, unless the grid ends first.
    assert.equal(L.chipScrollY(12 * 60, 80, 1920, 600), 920);
    assert.equal(L.chipScrollY(23 * 60, 80, 1920, 600), 1320);
    // Midnight: the grid's top.
    assert.equal(L.chipScrollY(0, 80, 1920, 600), 0);
    // Another scale: still 40 px.
    assert.equal(L.chipScrollY(120, 120, 2880, 600), 200);
});
