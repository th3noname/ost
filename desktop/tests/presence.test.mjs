// Presence kinds and statuses, the tables Presence.qml uses for every view
// (TASK-0590). `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { KINDS, kind, status, activity } from "../qml/presence.mjs";

test("badge kinds, as Teams draws them, in any case", () => {
    const want = {
        Available: "available", AvailableIdle: "available",
        Away: "away", BeRightBack: "away",
        Busy: "busy", BusyIdle: "busy", InACall: "busy", InAMeeting: "busy", InAConferenceCall: "busy",
        DoNotDisturb: "dnd", Presenting: "dnd", Focusing: "dnd", UrgentInterruptionsOnly: "dnd",
        OutOfOffice: "oof", Offline: "offline", blocked: "blocked",
        PresenceUnknown: "unknown", OffWork: "unknown", "": "unknown", Whatever: "unknown",
    };
    for (const [p, k] of Object.entries(want)) {
        assert.equal(kind(p), k, p);
        assert.equal(kind(p.toUpperCase()), k, p.toUpperCase());
        assert.equal(KINDS[p.toLowerCase()] || "unknown", k, `KINDS[${p.toLowerCase()}]`);
    }
    assert.equal(kind(null), "unknown");
    assert.equal(kind(undefined), "unknown");
});

test("a table never answers with an inherited property", () => {
    for (const p of ["constructor", "toString", "__proto__", "hasOwnProperty"]) {
        assert.equal(kind(p), "unknown", p);
        assert.equal(KINDS[p], undefined, p);
        assert.equal(status(p), "", p);
        assert.equal(activity(p), "", p);
    }
    assert.ok(Object.isFrozen(KINDS));
});

test("statuses: idle is the status, a call or meeting is Busy, off work or unknown is Offline", () => {
    const want = {
        Available: "Available", AvailableIdle: "Available", Away: "Away", BeRightBack: "BeRightBack",
        Busy: "Busy", BusyIdle: "Busy", InACall: "Busy", InAMeeting: "Busy", DoNotDisturb: "DoNotDisturb",
        Offline: "Offline", OffWork: "Offline", PresenceUnknown: "Offline",
        // (No status of their own: the view decides.)
        Presenting: "", OutOfOffice: "", Focusing: "", "": "",
    };
    for (const [p, s] of Object.entries(want)) assert.equal(status(p), s, p);
    assert.equal(status("berightback"), "BeRightBack");
});

test("call activities Teams names on their own", () => {
    assert.equal(activity("InACall"), "InACall");
    assert.equal(activity("InAConferenceCall"), "InAConferenceCall");
    assert.equal(activity("InAMeeting"), "InAMeeting");
    assert.equal(activity("Presenting"), "Presenting");
    assert.equal(activity("Available"), "");
    assert.equal(activity(""), "");
});
