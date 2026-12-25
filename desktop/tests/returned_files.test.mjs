// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// A message's files that couldn't go, back in its box
// (desktop/qml/returned_files.mjs, TASK-1014). `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { merge, lineFor, only } from "../qml/returned_files.mjs";

const empty = () => ({ files: [], uploaded: {}, reshared: {}, cloud: [] });
const counter = () => { let n = 0; return () => ++n };
const RECORD = { fileName: "report.docx", objectUrl: "https://contoso-my.sharepoint.com/personal/a/Documents/Microsoft Teams Chat Files/report.docx" };
const CLOUD = { name: "plan.xlsx", kind: "xlsx", object_url: "https://contoso.sharepoint.com/sites/x/plan.xlsx", item_id: "01AB" };

test("each kind of line comes back as the box holds it", () => {
    const lines = [
        "/home/u/notes.txt",
        "uploaded:" + JSON.stringify({ path: "/home/u/report.docx", record: RECORD, size: 120, mtime: "1797900000123456789" }),
        "reshare:" + JSON.stringify({ id: "older-1", path: "/home/u/photo.png" }),
        "cloud:" + JSON.stringify(CLOUD),
    ];
    const m = merge(empty(), lines, counter());
    assert.deepEqual(m.files, ["/home/u/notes.txt", "/home/u/report.docx", "/home/u/photo.png"]);
    assert.deepEqual(m.uploaded, { "/home/u/report.docx": { record: RECORD, size: 120, mtime: "1797900000123456789" } });
    assert.deepEqual(m.reshared, { "/home/u/photo.png": { id: "older-1", name: "photo.png" } });
    assert.equal(m.cloud.length, 1);
    assert.equal(m.cloud[0].key, CLOUD.object_url);
    assert.deepEqual(m.cloud[0].file, CLOUD);
    assert.equal(m.cloud[0].seq, 1);
});

test("the next Send sends an uploaded file's record with its size and time (no second upload)", () => {
    const up = { path: "/home/u/report.docx", record: RECORD, size: 120, mtime: "1797900000123456789" };
    const m = merge(empty(), ["uploaded:" + JSON.stringify(up)], counter());
    const line = lineFor("/home/u/report.docx", m.uploaded, m.reshared);
    assert.ok(line.startsWith("uploaded:"), line);
    // (The backend sends the record only if the file is still that size
    // and time: backend_chat_files_back_tests.rs.)
    assert.deepEqual(JSON.parse(line.slice("uploaded:".length)), up);
    // (A file never uploaded goes as its path, a reshared one as before.)
    assert.equal(lineFor("/home/u/new.txt", m.uploaded, m.reshared), "/home/u/new.txt");
    assert.equal(lineFor("/a.png", {}, { "/a.png": { id: "o", name: "a.png" } }), 'reshare:{"id":"o","path":"/a.png"}');
});

// The backend's line, as Rust writes it: a time in ns is above 2^53, so
// it's a string (as a number JSON.parse makes 1797900000123456789 into
// 1797900000123456800, which never matches the file, and every retry
// would upload it again).
const NS = "1797900000123456789";
const RUST_LINE = 'uploaded:{"path":"/home/u/report.docx","record":{"fileName":"report.docx"},"size":120,"mtime":"' + NS + '"}';

test("an upload's time in ns comes back exactly: merge, lineFor, leave and arrive", () => {
    // From composeReturned's draft JSON (and takeReturnedFiles' list).
    const d = JSON.parse(JSON.stringify({ text: "x", files: [RUST_LINE] }));
    const m = merge(empty(), d.files, counter());
    assert.equal(m.uploaded["/home/u/report.docx"].mtime, NS);
    const line = lineFor("/home/u/report.docx", m.uploaded, m.reshared);
    assert.ok(line.indexOf('"mtime":"' + NS + '"') > 0, line);
    // Left for another chat and back (KeptBoxes: leaveBox keeps `uploaded`,
    // arriveBox takes it), even through JSON on the way.
    const kept = JSON.parse(JSON.stringify({ files: m.files, uploaded: m.uploaded }));
    const again = lineFor("/home/u/report.docx", kept.uploaded, {});
    assert.equal(again, line);
    assert.equal(JSON.parse(again.slice("uploaded:".length)).mtime, NS);
    // Merged again into a box that has it (a second failure): still exact.
    const twice = merge({ files: kept.files, uploaded: kept.uploaded, reshared: {}, cloud: [] }, [again], counter());
    assert.equal(twice.uploaded["/home/u/report.docx"].mtime, NS);
});

test("a time that came as a number (rounded) is never sent as the file's", () => {
    const numeric = RUST_LINE.replace('"' + NS + '"', NS);
    assert.equal(JSON.parse(numeric.slice("uploaded:".length)).mtime, 1797900000123456800);
    const m = merge(empty(), [numeric], counter());
    // Not the rounded number: no time, so the backend uploads it again.
    assert.equal(m.uploaded["/home/u/report.docx"].mtime, "");
    assert.equal(JSON.parse(lineFor("/home/u/report.docx", m.uploaded, {}).slice("uploaded:".length)).mtime, "");
});

test("files come back after what the box holds now, none twice", () => {
    const box = { files: ["/home/u/typed-since.txt", "/home/u/notes.txt"], uploaded: {}, reshared: {}, cloud: [{ key: CLOUD.object_url }] };
    const m = merge(box, ["/home/u/notes.txt", "/home/u/other.txt", "cloud:" + JSON.stringify(CLOUD)], counter());
    assert.deepEqual(m.files, ["/home/u/typed-since.txt", "/home/u/notes.txt", "/home/u/other.txt"]);
    assert.equal(m.cloud.length, 0);
    // (The box's own state isn't changed in place.)
    assert.deepEqual(box.files, ["/home/u/typed-since.txt", "/home/u/notes.txt"]);
});

test("a broken line is left out, nothing else", () => {
    const m = merge(empty(), ["uploaded:{", "uploaded:" + JSON.stringify({ path: "/x" }), "reshare:[]", "cloud:{}", "/ok.txt"], counter());
    assert.deepEqual(m.files, ["/ok.txt"]);
    assert.deepEqual(m.uploaded, {});
    assert.deepEqual(m.cloud, []);
});

test("Conversation takes the files back, once, from either way they come", () => {
    const conv = readFileSync(new URL("../qml/Conversation.qml", import.meta.url), "utf8");
    // In the box showing the chat, after the box claimed the message.
    const handler = conv.slice(conv.indexOf("function onComposeReturned("), conv.indexOf("function onChatsJsonChanged("));
    assert.ok(handler.indexOf("if (!root.chats.takeReturned(chatId, clipBack)) return") >= 0);
    assert.ok(handler.indexOf("if (!root.chats.takeReturned(") < handler.indexOf("root.returnToBox(d)"));
    assert.ok(handler.indexOf("root.addReturnedFiles(d.files)") > 0);
    // Kept for the chat when no box showed it: taken as a box arrives.
    const arrive = conv.slice(conv.indexOf("function arriveBox("), conv.indexOf("function addReturnedFiles("));
    assert.ok(arrive.indexOf("root.chats.takeReturnedFiles(chat)") > 0);
    // What the box sends goes through lineFor (uploaded files as records).
    assert.ok(conv.indexOf("pendingFiles.map(p => ReturnedFiles.lineFor(p, root.uploaded, root.reshared))") > 0);
});

test("a file taken out of the box takes its upload with it: added again, it's uploaded again", () => {
    const m = merge(empty(), ["uploaded:" + JSON.stringify({ path: "/home/u/report.docx", record: RECORD, size: 1, mtime: "2" })], counter());
    // Removed (onPendingFilesChanged keeps only the box's files' entries).
    const after = only(m.uploaded, []);
    assert.deepEqual(after, {});
    // Added again: its path, uploaded at Send.
    assert.equal(lineFor("/home/u/report.docx", after, {}), "/home/u/report.docx");
    // Another chat's box: the record stays with the chat it was kept for
    // (KeptBoxes: leaveBox keeps `uploaded` with that chat's files; the box
    // left empty keeps none).
    const conv = readFileSync(new URL("../qml/Conversation.qml", import.meta.url), "utf8");
    assert.ok(conv.indexOf("keptCopies: root.keptCopies, uploaded: root.uploaded }") > 0);
    assert.ok(conv.indexOf("uploaded = ReturnedFiles.only(uploaded, pendingFiles)") > 0);
    assert.ok(conv.indexOf("root.uploaded = k.uploaded || ({})") > 0);
});


// (Main, the 0.6.4 merge-back: a work account's files upload as they're
// attached, TASK-0618.) A returned file that was uploaded already isn't
// uploaded again: not as it comes back (no attach upload starts for it),
// and not at Send (it goes as its record).
test("a returned file uploaded already starts no second upload, as it comes back or at Send", () => {
    const conv = readFileSync(new URL("../qml/Conversation.qml", import.meta.url), "utf8");
    // The only upload on attach is addFiles', for files the person adds.
    const starts = conv.split("startAttachUpload(").length - 1;
    assert.equal(starts, 1, "startAttachUpload calls");
    const add = conv.slice(conv.indexOf("function addFiles(urls) {"), conv.indexOf("\n    }", conv.indexOf("function addFiles(urls) {")));
    assert.ok(add.indexOf("startAttachUpload(") > 0);
    // Returned files go straight into the box, not through addFiles.
    const back = conv.slice(conv.indexOf("function addReturnedFiles(lines) {"), conv.indexOf("\n    }", conv.indexOf("function addReturnedFiles(lines) {")));
    assert.ok(back.length > 0 && back.indexOf("addFiles(") < 0 && back.indexOf("startAttachUpload") < 0);
    // At Send it's its record (lineFor), which the backend sends as is.
    const m = merge(empty(), [RUST_LINE], counter());
    assert.ok(lineFor("/home/u/report.docx", m.uploaded, m.reshared).startsWith("uploaded:"));
    const rs = readFileSync(new URL("../src/backend_chat.rs", import.meta.url), "utf8");
    const send = rs.slice(rs.indexOf("Uploaded(serde_json::Value),"), rs.indexOf("\"message with files not sent\""));
    // Only a local path is looked up among the attach uploads or uploaded.
    assert.ok(/Part::Local\(p\) => \{\s*take_attach_record\(/.test(send));
    assert.ok(/Part::Local\(p\) => match uploaded\.iter\(\)\.find\(\|\(q, _\)\| q == p\) \{\s*Some\(\(_, record\)\) => record\.clone\(\),\s*None => api::files::upload_for_chat\(/.test(send));
    assert.ok(send.indexOf("Part::Uploaded(r) => r.clone(),") > 0);
    assert.equal(send.split("upload_for_chat(").length - 1, 1, "uploads in the send");
});
