// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import * as O from "../qml/online_default.mjs";

test("a new event with nobody invited has no Teams meeting; with someone, it has one", () => {
    for (const byDefault of [true, null]) {
        assert.equal(O.atOpen({ byDefault, invited: 0 }), false, String(byDefault));
        assert.equal(O.atOpen({ byDefault, invited: 2 }), true, String(byDefault));
    }
    // ("Add online meeting to all meetings" off: never on by itself.)
    assert.equal(O.atOpen({ byDefault: false, invited: 2 }), false);
});

test("the switch follows the people invited until it is changed by hand", () => {
    const s = { byDefault: true, explicit: false, joinUrl: "" };
    let online = O.atOpen({ byDefault: true, invited: 0 });
    online = O.afterInvites(Object.assign({}, s, { invited: 1, online }));
    assert.equal(online, true, "one added");
    online = O.afterInvites(Object.assign({}, s, { invited: 0, online }));
    assert.equal(online, false, "removed again");
    // Changed by hand: it stays as set.
    assert.equal(O.afterInvites(Object.assign({}, s, { explicit: true, invited: 1, online: false })), false);
    assert.equal(O.afterInvites(Object.assign({}, s, { explicit: true, invited: 0, online: true })), true);
    // An event that has its meeting keeps it when the last person goes.
    assert.equal(O.afterInvites(Object.assign({}, s, { joinUrl: "https://teams.microsoft.com/l/meetup-join/x", invited: 0, online: true })), true);
    // Setting off: as it was.
    assert.equal(O.afterInvites({ byDefault: false, explicit: false, invited: 3, joinUrl: "", online: false }), false);
});

test("the form opens a new event with the rule, not always on", () => {
    // (Red drill: before TASK-1016 reset() and openNew() left online true
    // for every new event.)
    const qml = readFileSync(new URL("../qml/MeetingForm.qml", import.meta.url), "utf8");
    const open = qml.slice(qml.indexOf("    function openNew("), qml.indexOf("    function openVirtualAppointment("));
    assert.match(open, /OnlineDefault\.atOpen\(/);
    assert.match(qml, /onlineExplicit = true/);
    // The people invited, the channel and Outlook's setting all go through
    // follow, with the form as it is.
    assert.match(qml, /onInvitedCountChanged: followOnline\("invites"\)/);
    assert.match(qml, /onChannelChanged: followOnline\("channel"\)/);
    assert.match(qml, /onOnlineByDefaultChanged: followOnline\("byDefault"\)/);
    assert.match(qml, /OnlineDefault\.follow\(\{ loading: loading, mode: mode, channel: channel, personal: root\.personalAccount, virtualAppointment: virtualAppointment,/);
    assert.match(qml, /readonly property bool personalAccount: backend\.personalAccount\n/);
});

// A new event's form, open, as openNew leaves it.
const form = o => Object.assign({ loading: false, mode: "new", channel: null, personal: false, virtualAppointment: false,
    byDefault: null, explicit: false, invited: 0, joinUrl: "", online: false }, o);

test("taking the channel off puts the switch as at opening", () => {
    // Opened with a channel: on. The channel taken off with nobody invited:
    // off, so the event gets no join link (Codex/coordinator on TASK-1016).
    assert.equal(O.follow(form({ online: true }), "channel"), false);
    assert.equal(O.follow(form({ online: true, invited: 2 }), "channel"), true);
    assert.equal(O.follow(form({ online: true, byDefault: false, invited: 2 }), "channel"), false);
    // Changed by hand: as set.
    assert.equal(O.follow(form({ online: true, explicit: true }), "channel"), true);
    // While the channel is still there (one picked): as it was.
    assert.equal(O.follow(form({ online: true, channel: { channelId: "c" } }), "channel"), true);
});

test("Outlook's setting read after the form opened puts the switch as at opening", () => {
    // Schedule meeting from a chat: people in, the setting still unknown,
    // so on; then it reads off.
    assert.equal(O.follow(form({ online: true, invited: 2, byDefault: false }), "byDefault"), false);
    assert.equal(O.follow(form({ online: false, invited: 2, byDefault: true }), "byDefault"), true);
    assert.equal(O.follow(form({ online: true, invited: 2, byDefault: false, explicit: true }), "byDefault"), true);
});

test("only an open new event's own form follows", () => {
    for (const o of [{ loading: true }, { mode: "edit" }, { channel: { channelId: "c" } }, { personal: true }, { virtualAppointment: true }])
        for (const what of ["invites", "channel", "byDefault"]) {
            assert.equal(O.follow(form(Object.assign({ online: true }, o)), what), true, JSON.stringify(o) + " " + what);
            assert.equal(O.follow(form(Object.assign({ online: false, invited: 3, byDefault: true }, o)), what), false, JSON.stringify(o) + " " + what);
        }
    // The people invited: as afterInvites.
    assert.equal(O.follow(form({ invited: 1 }), "invites"), true);
    assert.equal(O.follow(form({ online: true, invited: 0 }), "invites"), false);
});
