// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// Drafts' keys (desktop/qml/draft_keys.mjs, TASK-1014): a channel reply's
// draft is listed under Channels and opens its post in its channel.
// `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { replyOf, inChannel, openLink, takeKept, boxEmptied } from "../qml/draft_keys.mjs";

const CHANNEL = "19:ch@thread.tacv2";
const REPLY = CHANNEL + ";messageid=1797900000001";

test("a reply's draft key is its channel and post; others aren't", () => {
    assert.deepEqual(replyOf(REPLY), { channel: CHANNEL, post: "1797900000001" });
    assert.equal(replyOf(CHANNEL), null);
    assert.equal(replyOf("19:a_b@unq.gbl.spaces"), null);
    assert.equal(replyOf(";messageid=1"), null);
    assert.equal(replyOf(CHANNEL + ";messageid="), null);
});

test("Drafts lists a reply's draft under Channels", () => {
    assert.equal(inChannel(REPLY), true);
    assert.equal(inChannel(CHANNEL), true);
    assert.equal(inChannel("19:a_b@unq.gbl.spaces"), false);
    assert.equal(inChannel("19:meeting_x@thread.v2"), false);
});

test("a reply's draft opens its post in its channel, a chat's as its chat", () => {
    assert.deepEqual(JSON.parse(openLink(REPLY)), { kind: "message", thread: CHANNEL, message: "1797900000001", parent: "1797900000001" });
    assert.equal(openLink(CHANNEL), "");
    assert.equal(openLink("19:a_b@unq.gbl.spaces"), "");
});

test("Drafts and Main go by them", () => {
    const drafts = readFileSync(new URL("../qml/DraftsView.qml", import.meta.url), "utf8");
    assert.ok(drafts.indexOf('(chip === "channels") === DraftKeys.inChannel(d.id)') > 0);
    const main = readFileSync(new URL("../qml/Main.qml", import.meta.url), "utf8");
    const open = main.slice(main.indexOf("onOpenDraft: (id, name) => {"));
    assert.ok(open.indexOf("const link = DraftKeys.openLink(id)") > 0);
    assert.ok(open.indexOf("if (link) window.openTeamsLink(link)") > 0);
    assert.ok(open.indexOf("else Backends.chat.selectChat(id, name)") > 0);
    // The link opens the thread where its box keeps the reply's draft.
    const jump = main.slice(main.indexOf("function onMessagesJsonChanged()"));
    assert.ok(jump.indexOf("threadsPane.openThread(j.parent)") > 0);
});

// A reply box as takeKept and boxEmptied see it, and chatBackend's drafts.
function fakes(drafts, text) {
    const backend = {
        drafts: Object.assign({}, drafts),
        draftJson(k) { return this.drafts[k] ? JSON.stringify(this.drafts[k]) : "" },
        setDraft(k, t) { if (t) this.drafts[k] = { text: t }; else delete this.drafts[k] },
    };
    const box = {
        text: text || "", keptDraftKey: "",
        get empty() { return !this.text },
        setDraftState(d) { this.text = d ? d.text || "" : "" },
    };
    return { backend, box };
}

test("a posts channel's reply box opening empty takes its post's kept draft, kept until it's empty again", () => {
    const { backend, box } = fakes({ [REPLY]: { text: "the reply that didn't go" } });
    assert.equal(takeKept(backend, box, REPLY), true);
    assert.equal(box.text, "the reply that didn't go");
    // Still kept while the box holds it: closed by accident, the next box
    // takes it again.
    assert.ok(backend.drafts[REPLY]);
    boxEmptied(backend, box);
    assert.ok(backend.drafts[REPLY]);
    const again = fakes(backend.drafts);
    assert.equal(takeKept(again.backend, again.box, REPLY), true);
    // Sent (the box cleared) or emptied by the person: gone.
    box.text = "";
    boxEmptied(backend, box);
    assert.equal(backend.drafts[REPLY], undefined);
    assert.equal(box.keptDraftKey, "");
});

test("a kept reply comes back with its quote, delivery option and schedule", () => {
    const quote = { message_id: "1797900000001", sender_mri: "8:orgid:a", sender_name: "Ay", preview: "quoted" };
    const { backend, box } = fakes({ [REPLY]: { text: "a reply Teams didn't schedule", quote: quote, importance: "urgent", scheduleAt: 1798561020000 } });
    Object.assign(box, { quote: null, importance: "", scheduleAt: 0 });
    assert.equal(takeKept(backend, box, REPLY), true);
    assert.deepEqual(box.quote, quote);
    assert.equal(box.importance, "urgent");
    assert.equal(box.scheduleAt, 1798561020000);
    // A plain one brings none, and the box keeps none from before.
    const plain = fakes({ [REPLY]: { text: "plain" } });
    Object.assign(plain.box, { quote: quote, importance: "high", scheduleAt: 5 });
    assert.equal(takeKept(plain.backend, plain.box, REPLY), true);
    assert.deepEqual([plain.box.quote, plain.box.importance, plain.box.scheduleAt], [null, "", 0]);
});

test("a box with text keeps it; a chat's key or no draft takes nothing", () => {
    const typed = fakes({ [REPLY]: { text: "kept" } }, "typed since");
    assert.equal(takeKept(typed.backend, typed.box, REPLY), false);
    assert.equal(typed.box.text, "typed since");
    assert.ok(typed.backend.drafts[REPLY]);
    const chat = fakes({ "19:a_b@unq.gbl.spaces": { text: "a chat's" } });
    assert.equal(takeKept(chat.backend, chat.box, "19:a_b@unq.gbl.spaces"), false);
    const none = fakes({});
    assert.equal(takeKept(none.backend, none.box, REPLY), false);
    // A box that took nothing clears nothing when it empties.
    const other = fakes({ [REPLY]: { text: "kept" } }, "x");
    other.box.text = "";
    boxEmptied(other.backend, other.box);
    assert.ok(other.backend.drafts[REPLY]);
});

test("ChannelPosts' and PostThread's reply boxes take it; ComposeBox clears it once empty", () => {
    const posts = readFileSync(new URL("../qml/ChannelPosts.qml", import.meta.url), "utf8");
    const open = posts.slice(posts.indexOf("function openReply(id) {"), posts.indexOf("function closeReply(id) {"));
    assert.ok(open.indexOf('DraftKeys.takeKept(root.chatApi, box, root.channelId + ";messageid=" + id)') > 0);
    const post = readFileSync(new URL("../qml/PostThread.qml", import.meta.url), "utf8");
    const reopen = post.slice(post.indexOf("function reopen() {"));
    assert.ok(reopen.indexOf("if (openedKey && !win.chatThread) DraftKeys.takeKept(Backends.chat, compose, openedKey)") > 0);
    // Another post in the view: the last one's draft stays kept.
    const reset = post.slice(post.indexOf("function resetCompose() {"));
    const forget = reset.indexOf('compose.keptDraftKey = ""');
    assert.ok(forget > 0 && forget < reset.indexOf("compose.clear()"));
    const box = readFileSync(new URL("../qml/ComposeBox.qml", import.meta.url), "utf8");
    assert.ok(box.indexOf("onEmptyChanged: DraftKeys.boxEmptied(Backends.chat, root)") > 0);
});

// A function's body from QML source, by its declaration line.
function body(src, decl) {
    const at = src.indexOf(decl);
    assert.ok(at >= 0, decl);
    return src.slice(at, src.indexOf("\n    }", at) + 6);
}

test("another post in a view that keeps its reply box gets it empty of all a reply sends", () => {
    const box = readFileSync(new URL("../qml/ComposeBox.qml", import.meta.url), "utf8");
    const post = readFileSync(new URL("../qml/PostThread.qml", import.meta.url), "utf8");
    const send = body(box, "    function sendAsReply(channel, rootId, files, alsoChannel) {");
    // (The box's clear, with main's emptyBox it calls for the editor.)
    const clear = body(box, "    function clear() {") +
        (box.includes("    function emptyBox() {") ? body(box, "    function emptyBox() {") : "");
    const empty = body(post, "    function emptyReply() {");
    // What emptyReply (or the box's clear, which it calls) sets back for
    // each thing of the box's sendAsReply reads; its own calls that hold
    // nothing of the reply's.
    const resets = {
        quote: [empty, "compose.quote = null"],
        importance: [empty, 'compose.importance = ""'],
        scheduleAt: [empty, "compose.scheduleAt = 0"],
        videoClip: [empty, "compose.videoClip = null"],
        clipForCheck: [empty, "compose.videoClip = null"],
        plainText: [clear, "input.clear()"],
        formattedText: [clear, "input.clear()"],
        mediaInUse: [clear, "media = []"],
        loop: [clear, "loop = null"],
        loopForSend: [clear, "loop = null"],
        previewForSend: [clear, "urlPreview = null"],
        appCard: [clear, "appCard = null"],
        appCardForSend: [clear, "appCard = null"],
    };
    const calls = ["clear", "sendRefusal", "showBanner", "loopSent", "formatting"];
    const reads = new Set(send.match(/root\.[A-Za-z_]+/g).map(r => r.slice(5)));
    for (const r of reads) {
        if (calls.includes(r)) continue;
        assert.ok(resets[r], `sendAsReply reads root.${r}: does emptyReply set it back?`);
        assert.ok(resets[r][0].includes(resets[r][1]), `${r}: ${resets[r][1]}`);
    }
    assert.ok(empty.includes("compose.clear()") && clear.includes("previewUrl = \"\""));
    // Its files and cloud files (the view's, given to sendAsReply).
    assert.ok(empty.includes("win.pendingFiles = []") && empty.includes("cloudAttach.clear()"));
    assert.ok(empty.includes("if (compose.videoClip) win.clipDropRequested(compose)"));

    // Run: everything set, then another post.
    const fn = new Function("compose", "win", "cloudAttach", empty.slice(empty.indexOf("{") + 1, -1));
    const dropped = [];
    const compose = { quote: { preview: "q" }, importance: "urgent", scheduleAt: 1798561020000, videoClip: { id: "c" },
        text: "typed", clear() { this.text = "" } };
    const cloud = { n: 2, clear() { this.n = 0 } };
    const win = { pendingFiles: ["/tmp/a.txt"], clipDropRequested(b) { dropped.push(b) } };
    fn(compose, win, cloud);
    assert.deepEqual([compose.quote, compose.importance, compose.scheduleAt, compose.videoClip, compose.text, win.pendingFiles, cloud.n],
        [null, "", 0, null, "", [], 0]);
    assert.deepEqual(dropped, [compose]);

    // Discard and another post use it; another post keeps the last one's
    // kept draft kept, then takes its own (takeKept, after).
    assert.ok(post.includes("onCancelled: win.emptyReply()"));
    const reset = body(post, "    function resetCompose() {");
    assert.ok(reset.indexOf('compose.keptDraftKey = ""') < reset.indexOf("emptyReply()"));
    assert.ok(post.includes("onThreadKeyChanged: { resetCompose(); reopenLater.restart() }"));
    assert.ok(body(post, "    function reopen() {").includes("DraftKeys.takeKept(Backends.chat, compose, openedKey)"));
});

