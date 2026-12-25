// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// The call window's chat pane shows chatBackend's current chat, so every way
// of opening it must select the call's own chat (CallWindow's openChat():
// Main.qml selects the meeting thread, or the 1:1 chat with the person in
// the call). TASK-0781: a chat bubble opened the pane without it, showing
// whatever chat the main window had (or "Select a chat to start
// messaging") instead of the meeting chat. `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const CALL = readFileSync(new URL("../qml/CallWindow.qml", import.meta.url), "utf8");
const MAIN = readFileSync(new URL("../qml/Main.qml", import.meta.url), "utf8");
const BUBBLE = readFileSync(new URL("../qml/ChatBubble.qml", import.meta.url), "utf8");

// The lines (comments aside) that open CallWindow's chat pane.
const opening = CALL.split("\n")
    .map((line, i) => ({ line: line.replace(/\/\/.*$/, ""), n: i + 1 }))
    .filter(({ line }) => /\bside\s*=\s*(?:"chat"|side\s*===\s*"chat"\s*\?\s*""\s*:\s*"chat")/.test(line));

test("the call window opens its chat pane in more than one place", () => {
    // The bar's Chat button, the lobby's Chat, and a chat bubble at least.
    assert.ok(opening.length >= 3, `found ${opening.length}`);
});

test("every way of opening the chat pane selects the call's chat", () => {
    for (const { line, n } of opening)
        assert.match(line, /\bopenChat\(\)/, `CallWindow.qml:${n} opens the chat pane without openChat(): ${line.trim()}`);
});

test("a chat bubble opens the meeting chat's Everyone tab", () => {
    assert.match(BUBBLE, /signal openChat\(\)/);
    const handler = CALL.match(/ChatBubble\s*\{[\s\S]*?onOpenChat:\s*([^\n]+)/);
    assert.ok(handler, "ChatBubble's onOpenChat");
    assert.match(handler[1], /chatTab\s*=\s*"everyone"/);
    assert.match(handler[1], /\bopenChat\(\)/);
});

test("the thread id arriving with the pane open selects the chat then", () => {
    assert.match(CALL, /onThreadIdChanged:\s*if \(side === "chat" && meeting && threadId\) openChat\(\)/);
});

test("Main.qml's openChat selects the meeting thread, and the pane follows the chat backend's current chat", () => {
    assert.match(MAIN, /onOpenChat:\s*\{\s*\n\s*if \(callBackend\.callMeeting\) \{ chatBackend\.selectChat\(callBackend\.callThreadId, callBackend\.callPeer\); return \}/);
    const pane = CALL.match(/id: chatPaneLoader[\s\S]*?Conversation \{[\s\S]*?chatId: ([^\n]+)/);
    assert.ok(pane, "the chat pane's Conversation");
    assert.equal(pane[1].trim(), "Backends.chat.currentChatId");
});
