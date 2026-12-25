// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// The New event form's Teams meeting switch, as Teams' own New event form
// (Outlook's hosted compose in Teams 26334's calendar) sets it (TASK-1016).
// cal53 (2026-12-23, test2): with nobody invited it is off and the event is
// saved without a Teams meeting; the switch says it turns on once someone
// is invited. The hosted calendar's code: on a change of the required or
// optional people (not rooms), while Outlook's "Add online meeting to all
// meetings" is on (the onlinemeetings_enabledbydefault cloud setting) and
// the switch was never changed by hand, it turns on when someone is
// invited and off when no one is, unless the event already has its
// meeting (a join link). `byDefault` is that setting: true, false, or null
// when it couldn't be read or was never set (not measured yet: the form
// keeps turning it on for people invited, as before).
// desktop/tests/online_default.test.mjs runs it under Node.

function follows(byDefault) {
    return byDefault !== false;
}

/// The switch when the form opens for a new event, with `invited` people
/// (required and optional) already in it.
export function atOpen({ byDefault, invited }) {
    return follows(byDefault) && invited > 0;
}

/// The switch after the people invited change: `online` as it was,
/// `explicit` once the switch was changed by hand, `joinUrl` the event's
/// meeting if it has one.
export function afterInvites({ byDefault, explicit, invited, joinUrl, online }) {
    if (!follows(byDefault) || explicit) return online;
    if (invited > 0) return true;
    return joinUrl ? online : false;
}

/// The switch after something it follows changes, for the form `f`:
/// `what` is "invites" (the people invited), "channel" (the channel taken
/// off) or "byDefault" (Outlook's setting read after the form opened, as
/// when Schedule meeting from a chat opens the calendar the first time).
/// Only a new event's form that is open follows: not a channel's, a
/// personal account's or a virtual appointment's, and not while loading.
/// The people invited follow afterInvites; the other two put the switch
/// as at opening (atOpen) unless it was changed by hand.
export function follow(f, what) {
    if (f.loading || f.mode !== "new" || f.channel || f.personal || f.virtualAppointment) return f.online;
    if (what === "invites") return afterInvites(f);
    return f.explicit ? f.online : atOpen(f);
}
