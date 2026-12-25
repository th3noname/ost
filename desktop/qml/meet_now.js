// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
.pragma library

// Calendar > Meet now's two buttons (TASK-0976), as plain functions;
// desktop/tests/meet_now.test.mjs runs them under Node.
//
// Teams' flyout (26334, module 340559) keeps the meeting that "Get a link
// to share" made (useGetInstantMeetingLink: its eventData), and "Start
// meeting" then starts that same meeting (useStartInstantMeetingFromLink:
// the event as existingEvent, named by its subject). Only without a link
// does Start make a meeting (useStartInstantMeeting). Before, OST's Start
// always made a new one, so whoever had the shared link waited in an empty
// meeting.
//
// `panel` is the panel's state: {link, linkSubject, busy, panel, sentIn}
// (`panel` counts its openings; `sentIn` is the opening that sent the
// request on its way). start and getLink return the calendar action to
// send ({op, args}), or {} for none; answer says what an answer does.

/// "Start meeting" with `typed` in the name field.
function start(panel, typed) {
    if (panel.busy) return {};
    if (panel.link)
        return { op: "meetNowStart", args: { joinUrl: panel.link, subject: panel.linkSubject || name(typed) } };
    return { op: "meetNow", args: { subject: name(typed), start: true } };
}

/// "Get a link to share" (or, once there is a link, "Copy link": {copy}).
function getLink(panel, typed) {
    if (panel.link) return { copy: panel.link };
    if (panel.busy) return {};
    return { op: "meetNow", args: { subject: name(typed), start: false } };
}

/// The answer to meetNow or meetNowStart: {link, linkSubject} to show (a
/// link asked for by this opening of the panel), {join: {url, subject}} to
/// start (the meeting made or joined), or {} (an error, or a link for an
/// opening since closed: the panel opened after it starts afresh, as
/// Teams' flyout does). meetNow's answer says whether it started: Present's
/// own Meet now, from the main window, starts too.
function answer(panel, op, r, error) {
    if (error || !r || !r.joinUrl) return {};
    if (op === "meetNow" && r.start === false)
        return panel.sentIn === panel.panel ? { link: r.joinUrl, linkSubject: r.subject || "" } : {};
    return { join: { url: r.joinUrl, subject: r.subject || "" } };
}

/// The meeting's name as sent: what was typed, else "Meeting".
function name(typed) {
    const t = String(typed || "").trim();
    return t || "Meeting";
}
