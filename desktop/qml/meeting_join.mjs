// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

/// A Teams meeting's chat thread from its join link
/// (https://teams.microsoft.com/l/meetup-join/<thread>/<message>?…):
/// "19:…@thread.v2" (or a channel's @thread.tacv2 / @thread.skype), or ""
/// when the link names none. The page beside Activity reads the meeting's
/// tabs (Shared, Recap, Meeting Whiteboard, Q&A, added ones) from it
/// (TASK-0863).
export function joinThread(url) {
    const m = /\/meetup-join\/([^/?#]+)/.exec(String(url || ""));
    if (!m) return "";
    let t;
    try { t = decodeURIComponent(m[1]); } catch (e) { return ""; }
    return /^19:[^\s/@]+@thread\.(v2|tacv2|skype)$/.test(t) ? t : "";
}

/// The organizer a Teams meeting's join link names, "oid@tid" (its
/// `context` {"Tid", "Oid"}), or "" when it names none. The meeting's collab
/// object files its notes under the organizer in their own tenant
/// (TASK-0936: an invitation's Add an agenda).
export function joinOrganizer(url) {
    const m = /[?&]context=([^&#]+)/.exec(String(url || ""));
    if (!m) return "";
    let c;
    try { c = JSON.parse(decodeURIComponent(m[1].replace(/\+/g, " "))); } catch (e) { return ""; }
    const id = v => typeof v === "string" && /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/i.test(v);
    return c && id(c.Oid) && id(c.Tid) ? c.Oid.toLowerCase() + "@" + c.Tid.toLowerCase() : "";
}
