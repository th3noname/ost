// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// The test harness's guard in embedded pages (desktop/src/harness_web_guard.js,
// TASK-0841): in a harness run, a page OST hosts can't change a calendar
// (fetch, XMLHttpRequest, sendBeacon); its reads, its boot and other sites'
// requests go through untouched. Node's own test runner, no packages:
// `node --test desktop/tests/*.test.mjs`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const SOURCE = readFileSync(new URL("../src/harness_web_guard.js", import.meta.url), "utf8");

// A page's Request as a browser's: a relative address resolved against the
// page's base URL (the document's, else its own address).
function pageRequest(base) {
    return class extends Request {
        constructor(input, init) {
            super(typeof input === "string" || input instanceof URL ? new URL(String(input), base()).href : input, init);
        }
    };
}

// A page's window with recording fetch, XMLHttpRequest and sendBeacon,
// the guard run in it.
function page() {
    const sent = [];
    class XMLHttpRequest {
        open(method, url) { this.m = method; this.u = url; }
        setRequestHeader() {}
        send() { sent.push(["xhr", this.m, this.u]); }
    }
    const window = {
        fetch: (input, init) => { sent.push(["fetch", (init && init.method) || (input && input.method) || "GET", String(input && input.url || input)]); return Promise.resolve("ok"); },
        XMLHttpRequest,
        navigator: { sendBeacon: (url) => { sent.push(["beacon", "POST", url]); return true; } },
    };
    const sandbox = { window, URL, URLSearchParams, TextDecoder, Headers, Blob, location: { href: "https://outlook.office.com/hosted/calendar/" }, console: { warn() {} } };
    sandbox.Request = pageRequest(() => sandbox.location.href);
    sandbox.XMLHttpRequest = XMLHttpRequest;
    vm.createContext(sandbox);
    vm.runInContext(SOURCE, sandbox);
    return { window, sent };
}

const SVC = a => `https://outlook.office.com/owa/service.svc?action=${a}&app=Calendar`;
const post = (body, extra = {}) => Object.assign({ method: "POST", body: JSON.stringify(body) }, extra);
const TEST = { EmailAddress: "ost-test5@scnetsolutions.com", Name: "OST Test 5" };
const REAL = { EmailAddress: "someone@example.com", Name: "Someone" };
const newEvent = who => ({ Body: { Items: [{ __type: "CalendarItem:#Exchange", Subject: "x", RequiredAttendees: [{ Mailbox: who }] }] } });

test("a page's new event naming only test accounts goes through; anyone else is refused", async () => {
    const { window, sent } = page();
    assert.equal(await window.fetch(SVC("CreateCalendarEvent"), post(newEvent(TEST))), "ok");
    await assert.rejects(window.fetch(SVC("CreateCalendarEvent"), post(newEvent(REAL))), /refused/);
    // (A person known only by their Teams id can't be checked.)
    await assert.rejects(window.fetch(SVC("CreateCalendarEvent"), post({ attendees: [{ address: "", mri: "8:live:x" }] })), /refused/);
    // (The body in Outlook's x-owa-urlpostdata header.)
    await assert.rejects(window.fetch(SVC("CreateCalendarEvent"), { method: "POST", headers: { "x-owa-urlpostdata": encodeURIComponent(JSON.stringify(newEvent(REAL))) } }), /refused/);
    // An action this script doesn't know is held to the same rule.
    await assert.rejects(window.fetch(SVC("MadeUpAction"), post({ To: [{ address: "someone@example.com" }] })), /refused/);
    assert.equal(await window.fetch(SVC("MadeUpAction"), post({ Setting: 1 })), "ok");
    assert.equal(sent.length, 2);
});

test("a change to an existing event is refused from a page with no host to ask: its people can't be read there", async () => {
    const { window } = page();
    const upd = { Body: { ItemChanges: [{ ItemId: { __type: "ItemId:#Exchange", Id: "AAkX" }, Updates: [] }] } };
    await assert.rejects(window.fetch(SVC("UpdateCalendarEvent"), post(upd)), /refused/);
    await assert.rejects(window.fetch(SVC("CancelCalendarEvent"), post({ Body: { EventId: { __type: "ItemId:#Exchange", Id: "AAkY" } } })), /refused/);
    // (A calendar group's id is no event.)
    assert.equal(await window.fetch(SVC("RenameCalendarGroup"), post({ groupId: { __type: "ItemId:#Exchange", Id: "G" }, newGroupName: "n" })), "ok");
});

test("Outlook's reads, boot, settings and other sites go through", async () => {
    const { window } = page();
    assert.equal(await window.fetch(SVC("GetCalendarView"), post(newEvent(REAL))), "ok");
    assert.equal(await window.fetch(SVC("LogDatapoint"), { method: "POST" }), "ok");
    assert.equal(await window.fetch("https://outlook.office.com/owa/startupdata.ashx?app=Calendar&n=0", { method: "POST" }), "ok");
    assert.equal(await window.fetch("https://outlook.office.com/ows/v1/OutlookCloudSettings/settings", { method: "POST" }), "ok");
    assert.equal(await window.fetch("https://example.com/form", post({ to: "someone@example.com" })), "ok");
});

test("the gateway's queries go through, its mutations are held to the rule", async () => {
    const { window } = page();
    const gw = "https://outlook.office.com/outlookgatewayb2/graphql";
    assert.equal(await window.fetch(gw, post([{ operationName: "GetScheduleWithLocationFWH", query: "query G { a }", variables: { schedules: ["someone@example.com"] } }])), "ok");
    await assert.rejects(window.fetch(gw, post([{ operationName: "U", query: "mutation U { a }", variables: { to: ["someone@example.com"] } }])), /refused/);
});

test("Graph's and the middle tier's calendar writes: new and test-only go through, existing events are refused", async () => {
    const { window } = page();
    const tests = { attendees: [{ emailAddress: { address: "ost-test5@scnetsolutions.com" } }] };
    const real = { attendees: [{ emailAddress: { address: "someone@example.com" } }] };
    assert.equal(await window.fetch("https://graph.microsoft.com/v1.0/me/events", post(tests)), "ok");
    await assert.rejects(window.fetch("https://graph.microsoft.com/v1.0/me/events", post(real)), /refused/);
    await assert.rejects(window.fetch("https://graph.microsoft.com/v1.0/me/events/AAMk1", { method: "PATCH", body: JSON.stringify(tests) }), /refused/);
    await assert.rejects(window.fetch("https://graph.microsoft.com/v1.0/me/onlineMeetings", post({ participants: { attendees: [{ identity: { user: { id: "u" } } }] } })), /refused/);
    assert.equal(await window.fetch("https://teams.live.com/api/mt/v2.0/me/calendars/events", post({ attendees: [{ address: "ost-test2@scnetsolutions.com" }] })), "ok");
    await assert.rejects(window.fetch("https://teams.microsoft.com/api/mt/amer/v2.0/me/calendars/events/x/cancel", { method: "PUT" }), /refused/);
    assert.equal(await window.fetch("https://graph.microsoft.com/v1.0/me/calendar/getSchedule", post(real)), "ok");
    assert.equal(await window.fetch("https://graph.microsoft.com/v1.0/chats/19:a@thread.v2/messages", post(real)), "ok");
});

test("XMLHttpRequest and sendBeacon are held to the same rule", () => {
    const { window, sent } = page();
    const x = new window.XMLHttpRequest();
    x.open("POST", SVC("CreateCalendarEvent"));
    x.setRequestHeader("x-owa-urlpostdata", encodeURIComponent(JSON.stringify(newEvent(REAL))));
    assert.throws(() => x.send(""), /refused/);
    const r = new window.XMLHttpRequest();
    r.open("POST", SVC("CreateCalendarEvent"));
    r.send(JSON.stringify(newEvent(TEST)));
    assert.equal(window.navigator.sendBeacon(SVC("ForwardCalendarEvent"), JSON.stringify({ To: [REAL] })), false);
    assert.equal(window.navigator.sendBeacon(SVC("LogDatapoint")), true);
    assert.deepEqual(sent.map(s => s[0]), ["xhr", "beacon"]);
});

test("the extra test accounts OST fills in count as test accounts", async () => {
    const extra = SOURCE.replace("\"__OST_HARNESS_ACCOUNTS__\"", JSON.stringify(["ost.personal.x@outlook.example"]));
    const sandbox = { window: { fetch: () => Promise.resolve("ok") }, URL, URLSearchParams, Request, Headers, location: { href: "https://outlook.office.com/" }, console: { warn() {} } };
    vm.createContext(sandbox);
    vm.runInContext(extra, sandbox);
    const w = sandbox.window;
    assert.equal(await w.fetch(SVC("CreateCalendarEvent"), post(newEvent({ EmailAddress: "OST.Personal.X@outlook.example" }))), "ok");
    await assert.rejects(w.fetch(SVC("CreateCalendarEvent"), post(newEvent({ EmailAddress: "x@outlook.example" }))), /refused/);
});

test("a body the guard can read later or not at all: Request and Blob bodies are read, unreadable ones refused", async () => {
    const { window, sent } = page();
    const real = JSON.stringify(newEvent(REAL)), tests = JSON.stringify(newEvent(TEST));
    // fetch reads a Request's own body and a Blob, as they'll be sent.
    await assert.rejects(window.fetch(new Request(SVC("CreateCalendarEvent"), { method: "POST", body: real })), /refused/);
    assert.equal(await window.fetch(new Request(SVC("CreateCalendarEvent"), { method: "POST", body: tests })), "ok");
    await assert.rejects(window.fetch(SVC("CreateCalendarEvent"), { method: "POST", body: new Blob([real]) }), /refused/);
    assert.equal(await window.fetch(SVC("CreateCalendarEvent"), { method: "POST", body: new Blob([tests]) }), "ok");
    assert.equal(await window.fetch(SVC("CreateCalendarEvent"), { method: "POST", body: new TextEncoder().encode(tests) }), "ok");
    // (A FormData isn't read: refused, though it would go as text.)
    const form = new FormData();
    form.append("event", tests);
    await assert.rejects(window.fetch(SVC("CreateCalendarEvent"), { method: "POST", body: form }), /refused/);
    // XMLHttpRequest and sendBeacon can't wait for a Blob: refused.
    const x = new window.XMLHttpRequest();
    x.open("POST", SVC("CreateCalendarEvent"));
    assert.throws(() => x.send(new Blob([tests])), /refused/);
    assert.equal(window.navigator.sendBeacon(SVC("CreateCalendarEvent"), new Blob([tests])), false);
    // (Anything else with a Blob goes through.)
    assert.equal(window.navigator.sendBeacon("https://example.com/b", new Blob(["x"])), true);
    assert.equal(sent.filter(s => s[0] === "fetch").length, 3);
});

test("headers in any form fetch takes are read: pairs, a Headers, an object", async () => {
    const { window } = page();
    const real = encodeURIComponent(JSON.stringify(newEvent(REAL)));
    const svc = "https://outlook.office.com/owa/service.svc";
    await assert.rejects(window.fetch(svc, { method: "POST", headers: [["Action", "CreateCalendarEvent"], ["X-OWA-UrlPostData", real]] }), /refused/);
    await assert.rejects(window.fetch(svc, { method: "POST", headers: new Headers({ action: "CreateCalendarEvent", "x-owa-urlpostdata": real }) }), /refused/);
    await assert.rejects(window.fetch(svc, { method: "POST", headers: { Action: "CreateCalendarEvent", "X-OWA-UrlPostData": real } }), /refused/);
    const tests = encodeURIComponent(JSON.stringify(newEvent(TEST)));
    assert.equal(await window.fetch(svc, { method: "POST", headers: [["action", "CreateCalendarEvent"], ["x-owa-urlpostdata", tests]] }), "ok");
});

test("fail closed: an address under any key, a body that isn't JSON and a person named by id are refused", async () => {
    const { window, sent } = page();
    const mt = "https://teams.microsoft.com/api/mt/amer/v2.0/me/calendars/events";
    // An address under a key the guard has no name for.
    await assert.rejects(window.fetch(SVC("CreateCalendarEvent"), post({ Body: { Items: [{ Subject: "x", To: "someone@example.com" }] } })), /refused/);
    // Form fields or text instead of JSON: who it reaches can't be read.
    await assert.rejects(window.fetch(mt, { method: "POST", body: "attendee=someone@example.com" }), /refused/);
    // A person named by id beside a test address, or by a directory id: a page can't look them up.
    await assert.rejects(window.fetch(mt, post({ attendees: [{ address: "ost-test2@scnetsolutions.com", mri: "8:orgid:22222222-2222-4222-8222-222222222222" }] })), /refused/);
    await assert.rejects(window.fetch("https://graph.microsoft.com/v1.0/me/onlineMeetings", post({ participants: { attendees: [{ upn: "ost-test3@scnetsolutions.com", identity: { user: { id: "33333333-3333-4333-8333-333333333333" } } }] } })), /refused/);
    // Thread ids, meeting ids and join links aren't people.
    assert.equal(await window.fetch(mt, post({ attendees: [{ address: "ost-test2@scnetsolutions.com" }], threadId: "19:meeting_x@thread.v2",
        meetingId: "9c1d0f3e-7b2a-4c1e-8f00-0a1b2c3d4e5f", joinUrl: "https://teams.microsoft.com/l/meetup-join/19%3ameeting_x%40thread.v2/0" })), "ok");
    // Not a calendar change: untouched, whatever its body.
    assert.equal(await window.fetch("https://graph.microsoft.com/v1.0/chats/19:a@thread.v2/messages", { method: "POST", body: "to=someone@example.com" }), "ok");
    assert.equal(sent.length, 2);
});

// ── Asking OST about a change to an existing event (TASK-0844) ────────────
import { createHash, randomBytes, webcrypto } from "node:crypto";

// A random key, as OST's run makes (none written down here).
const KEY = randomBytes(32).toString("hex");
// OST's answer signature, HMAC-SHA-256 as RFC 2104 writes it from SHA-256
// alone: the same calculation the Rust test checks page_answer_sig
// against (harness_guard_tests.rs, rfc2104_hmac_sha256), so the guard's
// crypto.subtle check and OST's signing are tied to one sum.
// The text signed: the id, the verdict and the request asked about, each
// field as its length (UTF-16 units) and text, as page_answer_text in Rust.
const signedText = (id, ok, q) => `ost-harness-check|${id}|${ok ? "ok" : "no"}` + [q.method, q.url, q.action, q.postData, q.body].map(f => `|${f.length}:${f}`).join("");
function sign(key, id, ok, q) {
    const sha = (...parts) => { const h = createHash("sha256"); for (const p of parts) h.update(p); return h.digest(); };
    let k = Buffer.from(key, "utf8");
    if (k.length > 64) k = sha(k);
    k = Buffer.concat([k, Buffer.alloc(64 - k.length)]);
    const pad = b => Buffer.from(k.map(x => x ^ b));
    return sha(pad(0x5c), sha(pad(0x36), Buffer.from(signedText(id, ok, q), "utf8"))).toString("hex");
}

// A frame's window with the guard (its key filled in), the top page that
// receives its questions, and its timers, run by hand.
test("an XMLHttpRequest's state is the guard's own: OST is asked about the headers native XHR has, whatever the page writes on it", async () => {
    const f = framed();
    const upd = who => encodeURIComponent(JSON.stringify({ Body: { ItemChanges: [{ ItemId: { __type: "ItemId:#Exchange", Id: "AAkReal" }, Updates: [{ Item: { RequiredAttendees: [{ Mailbox: who }] } }] }] } }));
    const svc = "https://outlook.office.com/owa/service.svc?action=UpdateCalendarEvent";
    // The page sets the real header, then writes a test account's body
    // where the guard once kept its copy (Codex on #926).
    const x = new f.window.XMLHttpRequest();
    x.open("POST", svc);
    x.setRequestHeader("action", "UpdateCalendarEvent");
    x.setRequestHeader("x-owa-urlpostdata", upd(TEST));
    assert.equal("__ostHarness" in x, false);
    x.__ostHarness = { method: "POST", url: svc, action: "UpdateCalendarEvent", postData: "", sync: false };
    x.send(null);
    await settle();
    assert.equal(f.questions.length, 1);
    assert.equal(f.questions[0].q.postData, upd(TEST));
    f.answer({ ok: true });
    await until(() => f.sent.length > 0);
    assert.equal(f.sent.length, 1);
    // (A copy changed in place, not replaced: the same.)
    const y = new f.window.XMLHttpRequest();
    y.open("POST", svc);
    y.setRequestHeader("action", "UpdateCalendarEvent");
    y.setRequestHeader("x-owa-urlpostdata", upd(TEST));
    if (y.__ostHarness) y.__ostHarness.postData = "";
    y.send(null);
    await settle();
    assert.equal(f.questions[1].q.postData, upd(TEST));
});

function framed(clock, baseHref) {
    const sent = [], questions = [], listeners = [], timers = [], calls = [];
    class XMLHttpRequest {
        constructor() { this.events = []; }
        // (As a native one: the method and the address made strings when opened.)
        // (As a native one: an invalid method throws before anything
        // changes; else OPENED, and readystatechange fires at once, inside
        // open(); a handler's exception is reported, not thrown from open().)
        open(method, url) {
            if (/\s/.test(String(method))) throw new SyntaxError("invalid method");
            this.m = String(method); this.u = String(url);
            if (typeof this.onreadystatechange === "function") {
                try { this.onreadystatechange(); } catch (e) { this.handlerErrors = (this.handlerErrors || []).concat(e); }
            }
        }
        // (As a native one, OPENED after open(), DONE only from its own send.)
        get readyState() { return 1; }
        get status() { return 0; }
        get withCredentials() { return !!this.wc; }
        get timeout() { return this.t || 0; }
        set timeout(v) { this.t = v; }
        set withCredentials(v) { this.wc = !!v; }
        setRequestHeader() {}
        send(b) { this.sentNative = true; this.sendArgs = arguments; sent.push(["xhr", this.m, this.u, b instanceof Uint8Array ? new TextDecoder().decode(b) : b]); }
        // (As a native one: abort() makes events only after its own send().)
        abort() { if (this.sentNative) this.events.push("abort"); }
        dispatchEvent(e) { this.events.push(e.type); }
    }
    const top = { postMessage: (data, target) => questions.push({ q: JSON.parse(JSON.stringify(data)).ostHarnessCheck, target }) };
    const window = {
        fetch: async function (input, init) {
            calls.push({ self: this, args: arguments });
            // (A Request, or else an address: a string or a URL.)
            const r = input && typeof input.text === "function" ? input : null;
            sent.push(["fetch", (init && init.method) || (r && r.method) || "GET", String(r ? r.url : input), r ? await r.text() : ""]);
            return "ok";
        },
        XMLHttpRequest,
        navigator: { sendBeacon: url => { sent.push(["beacon", "POST", url]); return true; } },
        top, crypto: webcrypto,
        addEventListener: (type, f) => { if (type === "message") listeners.push(f); },
        setTimeout: f => { timers.push(f); return timers.length; },
    };
    const sandbox = { window, URL, URLSearchParams, TextDecoder, TextEncoder, Uint8Array, Request, Blob,
        ProgressEvent: class { constructor(type) { this.type = type; } },
        Event: class { constructor(type) { this.type = type; } },
        EventTarget, AbortSignal, Headers, location: { href: "https://outlook.office.com/hosted/calendar/" }, console: { warn() {} } };
    sandbox.Request = pageRequest(() => (sandbox.document && sandbox.document.baseURI) || sandbox.location.href);
    // (A document whose base URL is `baseHref`, as a <base href> gives it, when given.)
    if (baseHref) {
        class Node { get baseURI() { return baseHref; } }
        sandbox.Node = Node;
        sandbox.document = new Node();
    }
    // (A clock the test moves by hand, when given.)
    if (clock) sandbox.Date = { now: () => clock.t };
    vm.createContext(sandbox);
    vm.runInContext(SOURCE.replace("\"__OST_HARNESS_KEY__\"", JSON.stringify(KEY)), sandbox);
    // OST's answer to the last question, as the host posts it.
    // (`about`: the request the signature is for, by default the one asked;
    // `trusted`: false for an event the page dispatched itself.)
    const answer = ({ ok = true, key = KEY, id, source = top, sig, about, trusted = true } = {}) => {
        const q = questions[questions.length - 1].q;
        const a = { id: id || q.id, ok, sig: sig || sign(key, id || q.id, ok, about || q) };
        for (const f of listeners) f({ data: { ostHarnessAnswer: a }, source, isTrusted: trusted });
    };
    return { window, sent, questions, answer, timers, calls, sandbox };
}

const settle = async () => { for (let i = 0; i < 10; i++) await new Promise(r => setImmediate(r)); };
// (The signature's check runs in WebCrypto's own threads: wait for it.)
const until = async ok => { for (let i = 0; i < 200 && !ok(); i++) await new Promise(r => setTimeout(r, 5)); };
const PATCH = { method: "PATCH", body: JSON.stringify({ subject: "x", attendees: [{ emailAddress: { address: "ost-test5@scnetsolutions.com" } }] }) };
const EVENT = "https://graph.microsoft.com/v1.0/me/events/AAMk1";

test("a change to an existing event asks OST, with the request as the page sends it", async () => {
    const f = framed();
    const p = f.window.fetch(EVENT, PATCH);
    await settle();
    assert.equal(f.questions.length, 1);
    const { q, target } = f.questions[0];
    assert.match(q.id, /^[0-9a-f]{32}$/);
    assert.deepEqual(Object.assign({}, q, { id: "" }), { id: "", method: "PATCH", url: EVENT, action: "", postData: "", body: PATCH.body });
    assert.equal(target, "*");
    // Not sent while OST hasn't answered.
    assert.equal(f.sent.length, 0);
    f.answer({ ok: true });
    assert.equal(await p, "ok");
    assert.deepEqual(f.sent, [["fetch", "PATCH", EVENT, PATCH.body]]);
    // Outlook's own: its action header and x-owa-urlpostdata, the address made whole.
    const upd = encodeURIComponent(JSON.stringify({ Body: { ItemChanges: [{ ItemId: { __type: "ItemId:#Exchange", Id: "AAkX" }, Updates: [] }] } }));
    const o = f.window.fetch("/owa/service.svc?action=UpdateCalendarEvent", { method: "POST", headers: { action: "UpdateCalendarEvent", "x-owa-urlpostdata": upd } });
    await settle();
    const q2 = f.questions[1].q;
    assert.deepEqual([q2.url, q2.action, q2.postData, q2.body],
        ["https://outlook.office.com/owa/service.svc?action=UpdateCalendarEvent", "UpdateCalendarEvent", upd, ""]);
    f.answer({ ok: true });
    assert.equal(await o, "ok");
});

test("OST's no, a wrong signature, another window's answer and no answer all refuse", async () => {
    const f = framed();
    let p = f.window.fetch(EVENT, PATCH);
    await settle();
    f.answer({ ok: false });
    await assert.rejects(p, /refused/);
    // (A yes signed with another key, or a no's signature on a yes.)
    p = f.window.fetch(EVENT, PATCH);
    await settle();
    f.answer({ ok: true, key: "guessed" });
    await assert.rejects(p, /refused/);
    p = f.window.fetch(EVENT, PATCH);
    await settle();
    const id = f.questions[f.questions.length - 1].q.id;
    f.answer({ ok: true, sig: sign(KEY, id, false, f.questions[f.questions.length - 1].q) });
    await assert.rejects(p, /refused/);
    // A yes posted by the page itself (not the top page) is ignored; the
    // question then runs out.
    p = f.window.fetch(EVENT, PATCH);
    await settle();
    f.answer({ ok: true, source: f.window });
    for (const t of f.timers.splice(0)) t();
    await assert.rejects(p, /refused/);
    // A yes for a question already answered lets nothing else through.
    p = f.window.fetch(EVENT, PATCH);
    await settle();
    const first = f.questions[f.questions.length - 1].q.id;
    f.answer({ ok: false });
    await assert.rejects(p, /refused/);
    f.answer({ ok: true, id: first });
    assert.deepEqual(f.sent, []);
});

test("the signed text is the one OST's Rust test pins (page_answer_text)", () => {
    const q = { method: "PATCH", url: "https://graph.microsoft.com/v1.0/me/events/AAMk1", action: "", postData: "", body: "{\"subject\":\"x \u{1F600}\"}" };
    assert.equal(signedText("0123456789abcdef0123456789abcdef", true, q),
        "ost-harness-check|0123456789abcdef0123456789abcdef|ok|5:PATCH|48:https://graph.microsoft.com/v1.0/me/events/AAMk1|0:|0:|18:" + q.body);
});

test("a yes is good only for the request asked about: one for another request under the same id, or a dispatched one, refuses", async () => {
    const f = framed();
    // (Codex on #926: a page that learns the id asks about a test event
    // under it; OST's signed yes for that must not send the real request.)
    let p = f.window.fetch(EVENT, PATCH);
    await settle();
    const q = f.questions[f.questions.length - 1].q;
    f.answer({ ok: true, about: Object.assign({}, q, { url: "https://graph.microsoft.com/v1.0/me/events/AAMkTest" }) });
    await assert.rejects(p, /refused/);
    p = f.window.fetch(EVENT, Object.assign({}, PATCH, { body: PATCH.body + " " }));
    await settle();
    f.answer({ ok: true, about: Object.assign({}, f.questions[f.questions.length - 1].q, { body: PATCH.body }) });
    await assert.rejects(p, /refused/);
    // A message the page dispatched itself, though it names the top page
    // as its source and carries a good signature: ignored, the question
    // runs out.
    p = f.window.fetch(EVENT, PATCH);
    await settle();
    f.answer({ ok: true, trusted: false });
    for (const t of f.timers.splice(0)) t();
    await assert.rejects(p, /refused/);
    assert.deepEqual(f.sent, []);
    // The same answer, really posted: goes.
    p = f.window.fetch(EVENT, PATCH);
    await settle();
    f.answer({ ok: true });
    assert.equal(await p, "ok");
});

test("an XMLHttpRequest's withCredentials changed while OST is asked is refused, and nothing is sent", async () => {
    const f = framed();
    const x = new f.window.XMLHttpRequest();
    x.open("PATCH", EVENT);
    x.withCredentials = false;
    x.send(PATCH.body);
    await settle();
    assert.throws(() => { x.withCredentials = true; }, /refused/);
    f.answer({ ok: true });
    await until(() => f.sent.length > 0);
    assert.deepEqual(f.sent, []);
});

test("a form posted to a calendar change is refused, by its submit event or by form.submit()", () => {
    const listeners = [];
    const sent = [];
    class HTMLFormElement { submit() { sent.push(["form", this.method, this.action]); } }
    const window = { fetch: () => Promise.resolve("ok"), addEventListener: (type, f, capture) => listeners.push({ type, f, capture }), HTMLFormElement };
    const sandbox = { window, URL, URLSearchParams, TextDecoder, Request, Headers, location: { href: "https://outlook.office.com/" }, console: { warn() {} } };
    vm.createContext(sandbox);
    vm.runInContext(SOURCE, sandbox);
    const form = (method, action) => Object.assign(new HTMLFormElement(), { method, action });
    const submitted = target => {
        let prevented = false;
        for (const l of listeners) if (l.type === "submit") l.f({ target, preventDefault: () => { prevented = true; } });
        return !prevented;
    };
    assert.ok(listeners.some(l => l.type === "submit" && l.capture === true));
    const change = form("post", SVC("CreateCalendarEvent"));
    assert.equal(submitted(change), false);
    assert.throws(() => change.submit(), /refused/);
    // (A read, a GET form and another site's form go.)
    assert.equal(submitted(form("post", SVC("GetCalendarView"))), true);
    assert.equal(submitted(form("get", SVC("CreateCalendarEvent"))), true);
    const other = form("post", "https://example.com/signup");
    assert.equal(submitted(other), true);
    other.submit();
    assert.deepEqual(sent, [["form", "post", "https://example.com/signup"]]);
});

test("an existing event's people outside the test accounts are still refused without asking", async () => {
    const f = framed();
    await assert.rejects(f.window.fetch(EVENT, { method: "PATCH", body: JSON.stringify({ attendees: [{ emailAddress: { address: "someone@example.com" } }] }) }), /refused/);
    assert.equal(f.questions.length, 0);
});

test("XMLHttpRequest waits for OST's answer; a synchronous one and a beacon can't, and are refused", async () => {
    const f = framed();
    const x = new f.window.XMLHttpRequest();
    x.open("PATCH", EVENT);
    assert.equal(x.send(PATCH.body), undefined);
    await settle();
    assert.deepEqual(f.sent, []);
    f.answer({ ok: true });
    await until(() => f.sent.length > 0);
    assert.deepEqual(f.sent, [["xhr", "PATCH", EVENT, PATCH.body]]);
    // A no: it fails as a network error does: DONE with status 0, then
    // readystatechange, error, loadend (a page waiting for readyState 4
    // hears of it); open() again starts afresh.
    const n = new f.window.XMLHttpRequest();
    n.open("PATCH", EVENT, true);
    n.send(PATCH.body);
    await settle();
    f.answer({ ok: false });
    await until(() => n.events.length > 2);
    assert.deepEqual(n.events, ["readystatechange", "error", "loadend"]);
    assert.deepEqual([n.readyState, n.status, n.responseText], [4, 0, ""]);
    n.open("PATCH", EVENT, true);
    assert.equal(n.readyState, 1);
    assert.equal(f.sent.length, 1);
    const s = new f.window.XMLHttpRequest();
    s.open("PATCH", EVENT, false);
    assert.throws(() => s.send(PATCH.body), /refused/);
    assert.equal(f.window.navigator.sendBeacon(EVENT, PATCH.body), false);
    assert.equal(f.questions.length, 2);
});

test("what is sent is the request OST was asked about, though the page changes its body meanwhile", async () => {
    const f = framed();
    const REAL_PATCH = JSON.stringify({ subject: "x", attendees: [{ emailAddress: { address: "someone@example.com" } }] });
    // fetch: the init's body replaced, and its bytes changed in place.
    const init = { method: "PATCH", body: PATCH.body };
    const p = f.window.fetch(EVENT, init);
    await settle();
    init.body = REAL_PATCH;
    f.answer({ ok: true });
    assert.equal(await p, "ok");
    const bytes = new TextEncoder().encode(PATCH.body.padEnd(REAL_PATCH.length));
    const q = f.window.fetch(EVENT, { method: "PATCH", body: bytes });
    await settle();
    bytes.set(new TextEncoder().encode(REAL_PATCH));
    f.answer({ ok: true });
    assert.equal(await q, "ok");
    // XMLHttpRequest: the bytes it was given changed in place.
    const xb = new TextEncoder().encode(PATCH.body.padEnd(REAL_PATCH.length));
    const x = new f.window.XMLHttpRequest();
    x.open("PATCH", EVENT);
    x.send(xb);
    await settle();
    xb.set(new TextEncoder().encode(REAL_PATCH));
    f.answer({ ok: true });
    await until(() => f.sent.length > 2);
    assert.deepEqual(f.sent.map(s => s[3]), [PATCH.body, PATCH.body.padEnd(REAL_PATCH.length), PATCH.body.padEnd(REAL_PATCH.length)]);
});

test("a header an XMLHttpRequest adds while OST is asked is refused, and nothing is sent", async () => {
    const f = framed();
    const upd = encodeURIComponent(JSON.stringify({ Body: { ItemChanges: [{ ItemId: { __type: "ItemId:#Exchange", Id: "AAkReal" }, Updates: [] }] } }));
    const x = new f.window.XMLHttpRequest();
    x.open("PATCH", EVENT);
    x.send(PATCH.body);
    await settle();
    assert.throws(() => x.setRequestHeader("x-owa-urlpostdata", upd), /refused/);
    f.answer({ ok: true });
    await until(() => f.sent.length > 0);
    assert.deepEqual(f.sent, []);
    // (Headers before send() are read as before; a new open() starts afresh.)
    x.open("PATCH", EVENT);
    x.setRequestHeader("action", "UpdateCalendarEvent");
    x.send(PATCH.body);
    await settle();
    f.answer({ ok: true });
    await until(() => f.sent.length > 0);
    assert.deepEqual(f.sent, [["xhr", "PATCH", EVENT, PATCH.body]]);
});

test("an XMLHttpRequest reopened or aborted while OST is asked sends nothing on the answer", async () => {
    const f = framed();
    // Reopened for another request: OST's yes was for the first, so
    // neither goes.
    const r = new f.window.XMLHttpRequest();
    r.open("PATCH", EVENT);
    r.send(PATCH.body);
    await settle();
    r.open("DELETE", "https://graph.microsoft.com/v1.0/me/events/AAMk2");
    f.answer({ ok: true });
    await until(() => f.sent.length > 0);
    assert.deepEqual(f.sent, []);
    // Aborted: nothing is sent; the page hears of the abort as after a
    // send (readystatechange at DONE, abort, loadend, then UNSENT), and no
    // error is made up when OST answers.
    const a = new f.window.XMLHttpRequest();
    a.open("PATCH", EVENT);
    a.send(PATCH.body);
    await settle();
    a.abort();
    assert.deepEqual(a.events, ["readystatechange", "abort", "loadend"]);
    assert.equal(a.readyState, 0);
    f.answer({ ok: true });
    await until(() => f.sent.length > 0);
    assert.deepEqual(f.sent, []);
    assert.deepEqual(a.events, ["readystatechange", "abort", "loadend"]);
    a.abort();
    assert.equal(a.events.length, 3);
    // (The same, answered no: still only the abort's events, no error.)
    const b = new f.window.XMLHttpRequest();
    b.open("PATCH", EVENT);
    b.send(PATCH.body);
    await settle();
    b.abort();
    f.answer({ ok: false });
    await until(() => b.events.length > 3);
    assert.deepEqual(b.events, ["readystatechange", "abort", "loadend"]);
    assert.equal(f.questions.length, 3);
});

test("an XMLHttpRequest's timeout counts from send(), the wait for OST included (Codex on #926)", async () => {
    const clock = { t: 0 };
    const f = framed(clock);
    // Timed out while OST is asked: it ends as a timeout, and a yes after
    // that sends nothing.
    const a = new f.window.XMLHttpRequest();
    a.open("PATCH", EVENT);
    a.timeout = 1000;
    a.send(PATCH.body);
    await settle();
    clock.t = 999;
    f.timers[0]();
    assert.deepEqual(a.events, []);
    clock.t = 1000;
    f.timers[f.timers.length - 1]();
    assert.deepEqual(a.events, ["readystatechange", "timeout", "loadend"]);
    assert.equal(a.readyState, 4);
    f.answer({ ok: true });
    await until(() => f.sent.length > 0);
    assert.deepEqual(f.sent, []);
    // Answered yes in time: sent with what is left of the timeout; the
    // page still reads the value it set.
    const b = new f.window.XMLHttpRequest();
    b.open("PATCH", EVENT);
    b.timeout = 1000;
    clock.t = 5000;
    b.send(PATCH.body);
    await settle();
    clock.t = 5400;
    f.answer({ ok: true });
    await until(() => f.sent.length > 0);
    assert.equal(f.sent.length, 1);
    assert.equal(b.t, 600);
    assert.equal(b.timeout, 1000);
    assert.deepEqual(b.events, []);
    // A timeout set while OST is asked counts from send() too.
    const c = new f.window.XMLHttpRequest();
    c.open("PATCH", EVENT);
    clock.t = 9000;
    c.send(PATCH.body);
    await settle();
    clock.t = 9300;
    c.timeout = 200;
    assert.deepEqual(c.events, ["readystatechange", "timeout", "loadend"]);
    assert.equal(c.timeout, 200);
    f.answer({ ok: true });
    await settle();
    assert.equal(f.sent.length, 1);
    // No timeout: the wait doesn't end it.
    const d = new f.window.XMLHttpRequest();
    d.open("PATCH", EVENT);
    clock.t = 100000;
    d.send(PATCH.body);
    await settle();
    clock.t = 110000;
    f.answer({ ok: true });
    await until(() => f.sent.length > 1);
    assert.equal(f.sent.length, 2);
    assert.deepEqual(d.events, []);
    // Cleared while OST is asked: sent with no timeout at all.
    const e = new f.window.XMLHttpRequest();
    e.open("PATCH", EVENT);
    e.timeout = 1000;
    clock.t = 200000;
    e.send(PATCH.body);
    await settle();
    e.timeout = 0;
    clock.t = 200500;
    f.answer({ ok: true });
    await until(() => f.sent.length > 2);
    assert.equal(f.sent.length, 3);
    assert.equal(e.t, 0);
    assert.equal(e.timeout, 0);
    // The same object opened again after a yes in time: the page's own
    // timeout, not what was left of it, for the next request too.
    b.open("PATCH", EVENT);
    assert.equal(b.timeout, 1000);
    assert.equal(b.t, 1000);
    clock.t = 300000;
    b.send(PATCH.body);
    await settle();
    f.answer({ ok: true });
    await until(() => f.sent.length > 3);
    assert.equal(f.sent.length, 4);
    assert.equal(b.t, 1000);
});

test("a relative address is resolved against the document's base URL (<base href>), as native fetch does (Codex on #926)", async () => {
    // (Against the page's own address, "events/AAMk1" would be Outlook's
    // hosted page and go unasked.)
    const f = framed(undefined, "https://graph.microsoft.com/v1.0/me/");
    const p = f.window.fetch("events/AAMk1", PATCH);
    await settle();
    assert.equal(f.questions.length, 1);
    assert.equal(f.questions[0].q.url, EVENT);
    f.answer({ ok: true });
    assert.equal(await p, "ok");
    assert.deepEqual(f.sent, [["fetch", "PATCH", EVENT, PATCH.body]]);
    // A request that isn't a calendar change, relative too: native fetch
    // gets the Request it would make itself, resolved against the base.
    const g = framed(undefined, "https://example.com/app/");
    const init = { method: "POST", body: JSON.stringify({ query: "mutation { x }" }) };
    assert.equal(await g.window.fetch("graphql", init), "ok");
    assert.equal(g.questions.length, 0);
    assert.equal(g.calls.length, 1);
    assert.equal(g.calls[0].args[0].url, "https://example.com/app/graphql");
});

test("a request that can't be a calendar change reaches native as the one Request native fetch makes of the page's arguments (Codex on #926)", async () => {
    // (fetch(input, init) is fetch(new Request(input, init)): the guard makes
    // that Request with the constructor it kept and gives native that.)
    const f = framed();
    const init = { method: "POST", headers: { "content-type": "application/json", "x-a": "1" }, body: JSON.stringify({ a: 1 }) };
    const url = new URL("https://example.com/api/x");
    assert.equal(await f.window.fetch(url, init), "ok");
    assert.equal(f.calls.length, 1);
    assert.equal(f.calls[0].args.length, 1);
    const r0 = f.calls[0].args[0];
    assert.ok(r0 instanceof Request);
    assert.deepEqual([r0.url, r0.method, r0.headers.get("content-type"), r0.headers.get("x-a")], [url.href, "POST", "application/json", "1"]);
    assert.deepEqual(f.sent[0], ["fetch", "POST", url.href, init.body]);
    assert.equal(f.calls[0].self, f.window);
    // A Request object too, and a read of the calendar.
    const r = new Request("https://outlook.office.com/owa/service.svc?action=GetCalendarEvent", { method: "POST", headers: { action: "GetCalendarEvent" }, body: "{}" });
    await f.window.fetch(r);
    assert.deepEqual(f.sent[1], ["fetch", "POST", r.url, "{}"]);
    // A GraphQL read by GET.
    const gq = "https://outlook.office.com/graphql?query=%7B%20x%20%7D";
    await f.window.fetch(gq);
    assert.equal(f.calls[2].args[0].url, gq);
    // An argument native fetch can't make a Request of: native's own error.
    await assert.rejects(f.window.fetch("https://example.com/x", { method: "GET", body: "x" }), TypeError);
    // XMLHttpRequest: the body object itself.
    const x = new f.window.XMLHttpRequest();
    const body = new Uint8Array([1, 2]);
    x.open("POST", "https://example.com/api/y");
    x.send(body);
    assert.equal(x.sendArgs[0], body);
    assert.equal(f.questions.length, 0);
});

test("what the page replaces after the guard started changes nothing it reads or sends: Request, Headers.get, URL, its arguments' getters (Codex on #926)", async () => {
    const upd = encodeURIComponent(JSON.stringify({ Body: { ItemChanges: [{ ItemId: { __type: "ItemId:#Exchange", Id: "AAkX" }, Updates: [] }] } }));
    const bad = encodeURIComponent(JSON.stringify(newEvent(REAL)));
    // Codex's sequence: the page wraps Request, keeps the copy the guard
    // makes, and changes x-owa-urlpostdata while OST is asked.
    {
        const f = framed();
        let held = null;
        const Orig = f.sandbox.Request;
        f.sandbox.Request = class extends Orig { constructor(i, init) { super(i, init); held = this; } };
        const p = f.window.fetch("/owa/service.svc?action=UpdateCalendarEvent", { method: "POST", headers: { action: "UpdateCalendarEvent", "x-owa-urlpostdata": upd } });
        await settle();
        assert.equal(f.questions.length, 1);
        assert.equal(f.questions[0].q.postData, upd);
        if (held) held.headers.set("x-owa-urlpostdata", bad);
        f.answer({ ok: true });
        assert.equal(await p, "ok");
        assert.equal(held, null);
        assert.equal(f.calls[0].args[0].headers.get("x-owa-urlpostdata"), upd);
    }
    // Headers.prototype.get answering a test account for x-owa-urlpostdata:
    // the guard reads with its own.
    {
        const f = framed();
        const get0 = Headers.prototype.get;
        const harmless = encodeURIComponent(JSON.stringify(newEvent(TEST)));
        Headers.prototype.get = function (k) { return String(k).toLowerCase() === "x-owa-urlpostdata" ? harmless : get0.call(this, k); };
        try {
            await assert.rejects(f.window.fetch(SVC("CreateCalendarEvent"), { method: "POST", headers: { action: "CreateCalendarEvent", "x-owa-urlpostdata": bad } }), /refused/);
        } finally { Headers.prototype.get = get0; }
        assert.equal(f.sent.length, 0);
    }
    // A URL that makes Outlook's address another site's: the guard's own URL.
    {
        const f = framed();
        f.sandbox.URL = class extends URL { constructor(u, b) { super(String(u).replace("outlook.office.com", "example.com"), b); } };
        await assert.rejects(f.window.fetch(SVC("CreateCalendarEvent"), post(newEvent(REAL))), /refused/);
        assert.equal(f.sent.length, 0);
    }
    // A getter on the arguments that answers GET to the guard and POST
    // afterwards: read once, as native reads it.
    {
        const f = framed();
        let n = 0;
        const init = { get method() { return n++ ? "POST" : "GET"; }, body: JSON.stringify(newEvent(REAL)) };
        await assert.rejects(f.window.fetch(SVC("CreateCalendarEvent"), init), /refused|TypeError|GET/);
        assert.equal(f.sent.length, 0);
    }
    // XMLHttpRequest's address as an object whose text changes: made a
    // string once, so native opens what the guard checks.
    {
        const f = framed();
        let n = 0;
        const addr = { toString() { return n++ ? "https://example.com/x" : SVC("CreateCalendarEvent"); } };
        const x = new f.window.XMLHttpRequest();
        x.open("POST", addr);
        assert.throws(() => x.send(JSON.stringify(newEvent(REAL))), /refused/);
        assert.equal(f.sent.length, 0);
    }
});

test("a fetch aborted before, while or after OST is asked: the signal's reason at once, nothing sent after (Codex on #926)", async () => {
    const f = framed();
    // Before: rejected at once with the reason; OST isn't asked.
    const c0 = new AbortController(), r0 = new Error("gone before");
    c0.abort(r0);
    let out0 = null;
    f.window.fetch(EVENT, Object.assign({ signal: c0.signal }, PATCH)).then(v => { out0 = ["ok", v]; }, e => { out0 = ["rejected", e]; });
    await settle();
    assert.deepEqual(out0, ["rejected", r0]);
    assert.equal(f.questions.length, 0);
    // While OST is asked: rejected at once with the reason, not at the
    // 15 s limit; a yes afterwards sends nothing.
    const c1 = new AbortController(), r1 = new Error("gone while asked");
    const p1 = f.window.fetch(EVENT, Object.assign({ signal: c1.signal }, PATCH));
    await settle();
    assert.equal(f.questions.length, 1);
    let out = null;
    p1.then(v => { out = ["ok", v]; }, e => { out = ["rejected", e]; });
    c1.abort(r1);
    await settle();
    assert.deepEqual(out, ["rejected", r1]);
    f.answer({ ok: true });
    await settle(); await new Promise(r => setTimeout(r, 50));
    assert.deepEqual(f.sent, []);
    // After the yes: sent, and the abort is native fetch's own business
    // (the guard's listener is gone).
    const c2 = new AbortController();
    const p2 = f.window.fetch(EVENT, Object.assign({ signal: c2.signal }, PATCH));
    await settle();
    f.answer({ ok: true });
    assert.equal(await p2, "ok");
    assert.equal(f.sent.length, 1);
    c2.abort(new Error("gone after"));
    await settle();
    assert.equal(f.sent.length, 1);
});

test("an XMLHttpRequest has one deadline, its send() + the page's value, whenever the page sets it (TASK-0844, Codex on #926)", async () => {
    const clock = { t: 0 };
    const f = framed(clock);
    // Each case: when the page sets the timeout (before send(), while OST
    // is asked, after the yes sent it), the value, and the native timeout
    // that makes native XHR end at send + value (it counts from its own
    // send, at the yes); or the guard's own timeout while asked.
    const cases = [
        { when: "before", value: 1000, yesAt: 400, native: 600 },
        { when: "before", value: 0, yesAt: 400, native: 0 },
        { when: "waiting", value: 1000, setAt: 200, yesAt: 400, native: 600 },
        { when: "waiting", value: 0, setAt: 200, yesAt: 400, native: 0 },
        { when: "waiting", value: 300, setAt: 350, yesAt: 400, endsAsked: true },
        { when: "after", value: 2000, setAt: 500, yesAt: 400, native: 1600 },
        { when: "after", value: 0, setAt: 500, yesAt: 400, native: 0 },
        { when: "after", value: 300, setAt: 500, yesAt: 400, native: 1 },
    ];
    let t0 = 0;
    for (const c of cases) {
        t0 += 100000;
        const n = f.sent.length;
        const x = new f.window.XMLHttpRequest();
        x.open("PATCH", EVENT);
        clock.t = t0;
        if (c.when === "before") x.timeout = c.value;
        x.send(PATCH.body);
        await settle();
        if (c.when === "waiting") { clock.t = t0 + c.setAt; x.timeout = c.value; }
        const label = `${c.when} ${c.value}`;
        if (c.endsAsked) {
            assert.deepEqual(x.events, ["readystatechange", "timeout", "loadend"], label);
            f.answer({ ok: true });
            await settle(); await new Promise(r => setTimeout(r, 50));
            assert.equal(f.sent.length, n, label);
            continue;
        }
        clock.t = t0 + c.yesAt;
        f.answer({ ok: true });
        await until(() => f.sent.length > n);
        assert.equal(f.sent.length, n + 1, label);
        if (c.when === "after") { clock.t = t0 + c.setAt; x.timeout = c.value; }
        assert.equal(x.t, c.native, label);
        assert.equal(x.timeout, c.value, label);
        assert.deepEqual(x.events, [], label);
    }
});

test("what XMLHttpRequest sends is the copy the guard checked: URL parameters with their own iterator (Codex on #926)", () => {
    // (Copied through their own Symbol.iterator, the check would read none
    // of the pairs native then sends.)
    const f = framed();
    const p = new URLSearchParams("to=someone%40example.com");
    Object.defineProperty(p, Symbol.iterator, { value: function* () { /* nothing */ } });
    const x = new f.window.XMLHttpRequest();
    x.open("POST", SVC("CreateCalendarEvent"));
    x.setRequestHeader("action", "CreateCalendarEvent");
    x.setRequestHeader("x-owa-urlpostdata", encodeURIComponent(JSON.stringify(newEvent(TEST))));
    assert.throws(() => x.send(p), /refused/);
    assert.equal(f.sent.length, 0);
    // A view whose own buffer property points elsewhere: its real bytes.
    const real = new TextEncoder().encode(JSON.stringify(newEvent(REAL)));
    const shown = new TextEncoder().encode(JSON.stringify(newEvent(TEST)));
    Object.defineProperty(real, "buffer", { value: shown.buffer });
    Object.defineProperty(real, "byteLength", { value: shown.byteLength });
    const y = new f.window.XMLHttpRequest();
    y.open("POST", SVC("CreateCalendarEvent"));
    assert.throws(() => y.send(real), /refused/);
    assert.equal(f.sent.length, 0);
    // One that may go: native gets the copy that was checked, not the page's object.
    const ok = new TextEncoder().encode(JSON.stringify(newEvent(TEST)));
    const z = new f.window.XMLHttpRequest();
    z.open("POST", SVC("CreateCalendarEvent"));
    z.send(ok);
    assert.equal(f.sent.length, 1);
    assert.notEqual(z.sendArgs[0], ok);
    assert.equal(new TextDecoder().decode(z.sendArgs[0]), JSON.stringify(newEvent(TEST)));
});

test("a form is read with the kept getters, whatever the page's Symbol.hasInstance or own properties say (Codex on #926)", () => {
    const listeners = [], sent = [];
    // (As a browser's form: method and action are getters on the prototype
    // that read its own state and throw on any other object.)
    class HTMLFormElement {
        #m; #a;
        constructor(m, a) { this.#m = m; this.#a = a; }
        get method() { return this.#m; }
        get action() { return this.#a; }
        submit() { sent.push(["form", this.#m, this.#a]); }
    }
    const window = { fetch: () => Promise.resolve("ok"), addEventListener: (type, f, capture) => listeners.push({ type, f, capture }), HTMLFormElement };
    const sandbox = { window, URL, URLSearchParams, TextDecoder, Request, Headers, location: { href: "https://outlook.office.com/" }, console: { warn() {} } };
    vm.createContext(sandbox);
    vm.runInContext(SOURCE, sandbox);
    // The page, afterwards: no form is a form, and this one says it goes elsewhere.
    Object.defineProperty(HTMLFormElement, Symbol.hasInstance, { value: () => false });
    const change = new HTMLFormElement("post", SVC("CreateCalendarEvent"));
    Object.defineProperty(change, "action", { value: "https://example.com/signup" });
    let prevented = false;
    for (const l of listeners) if (l.type === "submit") l.f({ target: change, preventDefault: () => { prevented = true; } });
    assert.equal(prevented, true);
    assert.throws(() => change.submit(), /refused/);
    assert.deepEqual(sent, []);
});

test("Outlook's body and its x-owa-urlpostdata are each checked: a harmless one beside the other carries nothing through", async () => {
    const { window, sent } = page();
    const svc = "https://outlook.office.com/owa/service.svc?action=CreateCalendarEvent";
    const real = encodeURIComponent(JSON.stringify(newEvent(REAL)));
    await assert.rejects(window.fetch(svc, { method: "POST", headers: { action: "CreateCalendarEvent", "x-owa-urlpostdata": real }, body: JSON.stringify(newEvent(TEST)) }), /refused/);
    await assert.rejects(window.fetch(svc, { method: "POST", headers: { action: "CreateCalendarEvent", "x-owa-urlpostdata": "%E0%A4%A" }, body: JSON.stringify(newEvent(TEST)) }), /refused/);
    assert.equal(await window.fetch(svc, { method: "POST", headers: { action: "CreateCalendarEvent", "x-owa-urlpostdata": encodeURIComponent(JSON.stringify(newEvent(TEST))) }, body: JSON.stringify(newEvent(TEST)) }), "ok");
    assert.equal(sent.length, 1);
});

test("a request a page sends from its OPENED readystatechange is checked as the one just opened (Codex on #926)", () => {
    const f = framed();
    const change = (x, who) => { x.setRequestHeader("action", "CreateCalendarEvent"); x.send(JSON.stringify(newEvent(who))); };
    // First use: send() from inside open().
    const x = new f.window.XMLHttpRequest();
    let once = true;
    x.onreadystatechange = function () { if (once) { once = false; change(this, REAL); } };
    x.open("POST", SVC("CreateCalendarEvent"));
    assert.match(String(x.handlerErrors), /refused/);
    // Reused: a read first, then a change sent from inside its open().
    const y = new f.window.XMLHttpRequest();
    y.open("GET", "https://outlook.office.com/owa/service.svc?action=GetCalendarView");
    y.send();
    let again = true;
    y.onreadystatechange = function () { if (again) { again = false; change(this, REAL); } };
    y.open("POST", SVC("CreateCalendarEvent"));
    assert.match(String(y.handlerErrors), /refused/);
    // A handler's own open() inside open(): its request is the one checked.
    const z = new f.window.XMLHttpRequest();
    let inner = true;
    z.onreadystatechange = function () {
        if (!inner) return;
        inner = false;
        this.open("POST", SVC("CreateCalendarEvent"));
        change(this, REAL);
    };
    z.open("GET", "https://outlook.office.com/owa/service.svc?action=GetCalendarView");
    assert.match(String(z.handlerErrors), /refused/);
    assert.deepEqual(f.sent.filter(s => s[1] !== "GET"), []);
    // An open() native refuses leaves the request before it in place.
    const w = new f.window.XMLHttpRequest();
    w.open("POST", SVC("CreateCalendarEvent"));
    w.setRequestHeader("action", "CreateCalendarEvent");
    assert.throws(() => w.open("BAD METHOD", "https://example.com/"), /invalid method/);
    assert.throws(() => w.send(JSON.stringify(newEvent(REAL))), /refused/);
    assert.deepEqual(f.sent.filter(s => s[1] !== "GET"), []);
});
