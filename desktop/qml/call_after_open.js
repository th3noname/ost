// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
.pragma library

// "Open someone's chat, then call them" (Call back on a toast or a missed
// call, Call on a person, Activity's Call back, a profile or hover card's
// Call, the Calls app's Call, the harness's rc call: TASK-0946), as plain
// functions; desktop/tests/call_after_open.test.mjs runs them under Node.
// Teams places the call whatever chat is open.
//
// The call is bound to the chat it was asked for: placed at once when that
// chat is already the open one, else right after the (synchronous) switch
// to it, and never when the switch doesn't happen. A chat that doesn't
// exist yet (a Teams free contact's or a personal account's, made on the
// call) is bound to the person: ChatBackend's new_chat_answered names the
// person it was asked for, and the call is placed only when that answer
// says their chat was made and it's the open one. The chat list isn't used:
// it reloads after the answer. (Before, a window-wide flag waited for the
// next chat switch: on the chat already open no call was placed, and the
// next chat the user opened, with anyone, got the call.)

/// How long a call waits for a chat still to be made.
var MAX_NEW_MS = 30000;

/// A call asked for in the chat `chatId` while `currentChatId` is open, at
/// `now` (ms): {now: true} places it at once (the chat is already open);
/// else {pending: {chat, at}} opens that chat first; {} for no chat (not
/// signed in).
function request(chatId, currentChatId, now) {
    if (!chatId) return {};
    if (chatId === currentChatId) return { now: true };
    return { pending: { chat: chatId, at: now } };
}

/// After asking to open `pending.chat`: true when it's the open chat now.
function opened(pending, currentChatId) {
    return !!pending && !!pending.chat && currentChatId === pending.chat;
}

/// A call asked for in a chat with `mri` that is still to be made: waits for
/// the answer for that person. {} for no person.
function requestNew(mri, now) {
    return mri ? { pending: { mri: mri, at: now } } : {};
}

/// ChatBackend's new_chat_answered(`asked`, `id`, `outcome`) at `now`, with
/// `currentChatId` open, while `pending` waits: "" when it's not this call's
/// answer (another person's, or nothing waits); else "place" (their chat was
/// made and is open), "refused" (Teams refused the chat) or "fail" (no
/// chat, the user had moved to another chat, or too late): the call is used
/// up either way, and only "place" places it.
function answered(pending, asked, id, outcome, currentChatId, now) {
    if (!pending || !pending.mri || asked !== pending.mri) return "";
    if (outcome === "refused") return "refused";
    if (outcome !== "made" || !id || id !== currentChatId) return "fail";
    return now - pending.at <= MAX_NEW_MS ? "place" : "fail";
}
