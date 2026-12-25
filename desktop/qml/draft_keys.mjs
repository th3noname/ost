// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// Drafts' keys (TASK-1014): a chat's draft is kept under its chat's id, a
// channel post's reply under "{channel};messageid={post}" (Teams' reply
// chain, as a thread view keeps it). A posts channel's reply boxes keep no
// drafts of their own: one opening empty takes its post's kept draft (a
// reply that couldn't go, or another device's), which stays kept until the
// box is empty again (sent, or emptied), so a box closed by accident gives
// it back the next time. desktop/tests/draft_keys.test.mjs runs it under
// Node.

const REPLY = ";messageid=";

/// A reply's draft key as {channel, post}; null for any other.
export function replyOf(id) {
    const at = String(id).indexOf(REPLY)
    if (at <= 0) return null
    const post = String(id).slice(at + REPLY.length)
    return post ? { channel: String(id).slice(0, at), post: post } : null
}

/// Whether a draft belongs under Drafts' Channels (a channel's own, or a
/// reply in one), not Chats.
export function inChannel(id) {
    const r = replyOf(id)
    return (r ? r.channel : String(id)).endsWith("@thread.tacv2")
}

/// Into `box` (a reply box, empty) the kept draft of `key` (a reply's),
/// from `backend` (chatBackend). Returns whether it took one.
export function takeKept(backend, box, key) {
    if (!replyOf(key) || !box.empty) return false
    let d
    try { d = JSON.parse(backend.draftJson(key) || "null") } catch (e) { return false }
    if (!d) return false
    box.setDraftState(d)
    // Its quote, delivery option and schedule too: a reply box sends with
    // its own (sendAsReply), so a reply that couldn't be scheduled went at
    // once, unquoted and unflagged (Codex on #901).
    box.quote = d.quote || null
    box.importance = d.importance || ""
    box.scheduleAt = d.scheduleAt > 0 ? d.scheduleAt : 0
    box.keptDraftKey = key
    return true
}

/// `box`'s kept draft (takeKept's) gone once the box is empty again: its
/// reply sent, or emptied by the person.
export function boxEmptied(backend, box) {
    if (!box.empty || !box.keptDraftKey) return
    backend.setDraft(box.keptDraftKey, "")
    box.keptDraftKey = ""
}

/// The Teams link (openTeamsLink's JSON) that opens a reply's draft where
/// it is kept: its post in its channel, its thread open (a threads
/// channel's thread view has the text in its box). "" for a chat's draft,
/// which opens as its chat.
export function openLink(id) {
    const r = replyOf(id)
    return r ? JSON.stringify({ kind: "message", thread: r.channel, message: r.post, parent: r.post }) : ""
}
