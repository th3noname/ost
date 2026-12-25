// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// Calendar > Meet now's buttons (desktop/qml/meet_now.js, TASK-0976), with
// Node's own test runner: `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const SOURCE = readFileSync(new URL("../qml/meet_now.js", import.meta.url), "utf8")
    .replace(/^\.pragma library\s*$/m, "");
const lib = {};
vm.runInNewContext(SOURCE + "\nObject.assign(out, { start, getLink, answer, name });", { out: lib });
const { start, getLink, answer, name } = lib;
const qml = rel => readFileSync(new URL(rel, import.meta.url), "utf8");

const LINK = "https://teams.microsoft.com/l/meetup-join/19%3ameeting_a%40thread.v2/0?context=x";
const plain = v => JSON.parse(JSON.stringify(v));

test("Start after Get a link to share joins that meeting, by the name it was made with", () => {
    const panel = { link: LINK, linkSubject: "Weekly sync", busy: false };
    assert.deepEqual(plain(start(panel, "Weekly sync")), { op: "meetNowStart", args: { joinUrl: LINK, subject: "Weekly sync" } });
    // (Teams starts the event it made, named by its subject: a name typed
    // after the link doesn't make another meeting or rename it.)
    assert.deepEqual(plain(start(panel, "Renamed")), { op: "meetNowStart", args: { joinUrl: LINK, subject: "Weekly sync" } });
});

test("Start without a link makes one meeting, and nothing while a request is on its way", () => {
    const panel = { link: "", linkSubject: "", busy: false };
    assert.deepEqual(plain(start(panel, "  Standup ")), { op: "meetNow", args: { subject: "Standup", start: true } });
    assert.deepEqual(plain(start({ ...panel, busy: true }, "Standup")), {});
    assert.deepEqual(plain(start(panel, "   ")), { op: "meetNow", args: { subject: "Meeting", start: true } });
});

test("Get a link to share makes a link once; then it copies that link", () => {
    const panel = { link: "", linkSubject: "", busy: false };
    assert.deepEqual(plain(getLink(panel, "Sync")), { op: "meetNow", args: { subject: "Sync", start: false } });
    assert.deepEqual(plain(getLink({ ...panel, busy: true }, "Sync")), {});
    assert.deepEqual(plain(getLink({ link: LINK, linkSubject: "Sync", busy: true }, "Sync")), { copy: LINK });
    assert.equal(name(undefined), "Meeting");
});

test("An answer shows the link asked for by this opening, and starts any other", () => {
    const panel = { link: "", linkSubject: "", busy: true, panel: 3, sentIn: 3 };
    assert.deepEqual(plain(answer(panel, "meetNow", { joinUrl: LINK, subject: "Sync", start: false }, "")), { link: LINK, linkSubject: "Sync" });
    // Asked for by an opening since closed: the open panel stays fresh.
    assert.deepEqual(plain(answer({ ...panel, panel: 4 }, "meetNow", { joinUrl: LINK, subject: "Sync", start: false }, "")), {});
    assert.deepEqual(plain(answer(panel, "meetNowStart", { joinUrl: LINK, subject: "Sync", start: true }, "")), { join: { url: LINK, subject: "Sync" } });
    // Present's own Meet now (start: true) starts, whatever the panel.
    assert.deepEqual(plain(answer({ ...panel, sentIn: -1 }, "meetNow", { joinUrl: LINK, subject: "", start: true }, "")), { join: { url: LINK, subject: "" } });
    assert.deepEqual(plain(answer(panel, "meetNowStart", {}, "HTTP 500")), {});
});

// The panel as CalendarView.qml keeps it: one opening, Get a link, its
// answer, then Start. Every request it sends is recorded.
function panelModel() {
    const p = { link: "", linkSubject: "", busy: false, panel: 0, sentIn: -1, sent: [], joined: [] };
    p.openFresh = () => { p.panel++; p.link = ""; p.linkSubject = ""; };
    p.send = a => { if (!a.op) return false; p.busy = true; p.sentIn = p.panel; p.sent.push(plain(a)); return true; };
    p.answer = (op, r, error) => {
        const a = answer(p, op, r, error || "");
        p.busy = false;
        if (a.link) { p.link = a.link; p.linkSubject = a.linkSubject; } else if (a.join) p.joined.push(plain(a.join));
    };
    return p;
}

test("Get a link, then Start: one meeting made, and Start joins it", () => {
    const p = panelModel();
    p.openFresh();
    p.send(getLink(p, "Sync"));
    assert.equal(p.send(start(p, "Sync")), false, "nothing more while the link is on its way");
    p.answer("meetNow", { joinUrl: LINK, subject: "Sync", start: false });
    p.send(start(p, "Sync, renamed"));
    p.answer("meetNowStart", { joinUrl: LINK, subject: "Sync", start: true });
    assert.deepEqual(p.sent, [
        { op: "meetNow", args: { subject: "Sync", start: false } },
        { op: "meetNowStart", args: { joinUrl: LINK, subject: "Sync" } },
    ]);
    assert.equal(p.sent.filter(a => a.op === "meetNow").length, 1, "one meeting made");
    assert.deepEqual(p.joined, [{ url: LINK, subject: "Sync" }]);
});

test("Closed while the link was made: the next opening starts afresh and makes its own meeting", () => {
    const p = panelModel();
    p.openFresh();
    p.send(getLink(p, "First"));
    p.openFresh();
    p.answer("meetNow", { joinUrl: LINK, subject: "First", start: false });
    assert.equal(p.link, "");
    p.send(start(p, "Second"));
    assert.deepEqual(p.sent.at(-1), { op: "meetNow", args: { subject: "Second", start: true } });
});

test("CalendarView's buttons and the harness's commands go through these functions", () => {
    const view = qml("../qml/CalendarView.qml");
    const timers = qml("../qml/HarnessTimers.qml");
    assert.match(view, /import "meet_now\.js" as MeetNow/);
    assert.match(view, /function pressStart\(\) \{ return send\(MeetNow\.start\(meetNowDialog,/);
    assert.match(view, /const a = MeetNow\.getLink\(meetNowDialog,/);
    assert.match(view, /label: qsTr\("Start meeting"\);[^\n]*onClicked: meetNowDialog\.pressStart\(\)/);
    assert.match(view, /qsTr\("Get a link to share"\)[\s\S]{0,200}onClicked: meetNowDialog\.pressGetLink\(\)/);
    assert.match(view, /const a = MeetNow\.answer\(meetNowDialog, op, r, error\)/);
    assert.doesNotMatch(view, /calendarAction\("meetNow", JSON\.stringify\(\{[^}]*start: true/, "no Start that always makes a meeting");
    assert.match(timers, /cmd === "meetnowpanel"[^\n]*d\.pressGetLink\(\)/);
    assert.match(timers, /cmd === "meetnowstart"[^\n]*d\.pressStart\(\)/);
});
