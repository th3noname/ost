// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// The test harness's guard in embedded pages (TASK-0841). OST adds this
// script to every page and frame in a harness run only (a test-harness
// build started with a harness flag). The requests OST itself sends pass
// its own check (src/api/harness_guard.rs); a page's go out from Qt
// WebEngine, which that check doesn't see, so this holds a page's calendar
// changes to the same rule as far as a page can tell:
//  - everyone the request's body names (any shape: addresses under any
//    key, a person known only by an MRI or a directory id) must be an OST
//    test account (ost-…@scnetsolutions.com, or OST_HARNESS_ACCOUNTS's),
//    else refused; a person named by id (a user MRI, a directory id under
//    an attendee- or participant-like key) is refused, since a page can't
//    look them up;
//  - a body that can't be read (not JSON, a Blob, FormData) is refused;
//  - a change to an existing event (an Outlook ItemId, a Graph or middle
//    tier event id): the people already on it can't be read from a page,
//    so the guard asks OST (TASK-0844). The request goes, as the page would
//    send it, to the frame's host (app_host.js, in the top page's isolated
//    world), which asks OST's own check (src/api/harness_guard.rs
//    check_page); the answer, for this question only and signed with this
//    run's key, lets that one request through or not. No answer (no host,
//    a closed page, 15 s), a wrong signature or a synchronous request
//    (XMLHttpRequest's, sendBeacon) refuses it;
//  - a new event naming only test accounts goes through (Outlook's hosted
//    New event saves as Teams' does).
// Calendar changes: Outlook's service.svc actions other than reads and
// telemetry, its gateway's GraphQL mutations and other calendar writes,
// Graph's calendar and Teams meeting writes, Teams' middle tier's calendar
// writes. Anything else goes through untouched.
//
// What a page can still do between the question and OST's answer, and what
// holds (TASK-0844, Codex on #926):
//  - fetch: the page's arguments are read once, by the Request constructor
//    the guard kept at start (fetch(input, init) is fetch(new Request(input,
//    init))): that Request is what is decided on, checked and sent, also
//    when it is no calendar change; a Request object, a Headers object or a
//    body the page changes afterwards, or a getter on its arguments, changes
//    nothing. Its body is read as text: one that isn't JSON (a FormData's
//    fields) is refused.
//  - the built-ins: every global the guard names (Request, Headers, URL,
//    URLSearchParams, the encoders, JSON.parse, Object's and Array's
//    functions...) and every Web API method or getter it calls (Request's
//    and Headers' getters and methods, URL's, a form's method and action,
//    an event's fields, XMLHttpRequest's) is kept when the guard starts, so
//    a page replacing one later changes nothing (Codex on #926). What an
//    object is, is told by the kept method or getter (it throws on any
//    other object), never by instanceof, which the page's own
//    Symbol.hasInstance could answer. Values native converts to text (an
//    address, a header) are converted once and that text is what native
//    gets; XMLHttpRequest sends the copy of its body that was checked.
//  - Outlook's body and its x-owa-urlpostdata are each checked: either one
//    not JSON is refused, and neither may name anyone else.
//  - XMLHttpRequest: open() again or abort() drops the request (an abort
//    ends it for the page as one after send() does); the guard keeps
//    each request's state where the page can't reach it;
//    setRequestHeader() and withCredentials throw and drop it; the body's
//    bytes were copied at send(). responseType, overrideMimeType and
//    upload listeners shape only the answer the page gets back; a timeout
//    counts from send(), the wait for OST included.
//  - sendBeacon and synchronous XMLHttpRequest can't wait: a change that
//    would need asking is refused at once.
//  - a form posted to a calendar change (its submit event, form.submit()):
//    form fields can't be checked, refused.
//  - the answer: only a real message (isTrusted) from the top page, for a
//    question asked and not yet answered; signed over the question's id,
//    the verdict and the request itself, so a yes OST gave another
//    request, even under the same id, doesn't verify. OST answers an id
//    asked before with a no. The crypto functions are bound when the guard
//    starts, before the page's scripts.
//  - frames: OST adds the guard to every frame of a page.
// Out of reach of a script in the page's own world, and not seen from
// Outlook's or Teams' pages: requests a Worker or service worker sends
// itself, a frame the page makes without the guard (about:blank written
// by script), and a page replacing methods on the language's own
// prototypes (String's, Array's, RegExp's, Promise's, Function's, typed
// arrays') on purpose before or around the guard's calls. The guard holds a page's own requests to the rule; it is
// not a sandbox against a page written to get round it.
(function () {
    "use strict";
    // ── What the guard calls, taken now (Codex on #926) ──────────────────
    // The guard runs before any of the page's own scripts. Every global it
    // names below is this one (the names are shadowed here), and every Web
    // API method or getter it calls on Request, Headers, URL, the bodies,
    // XMLHttpRequest, forms and events is kept now and called on its
    // object, never looked up on it later: a page that wraps Request,
    // swaps a getter or replaces URL afterwards changes nothing the guard
    // reads or sends. (The language's own prototypes, String's, Array's,
    // RegExp's, Promise's and Function's, are the limit set out above.)
    const G = typeof globalThis === "object" && globalThis ? globalThis : window;
    const apply = G.Reflect.apply;
    const String = G.String, Number = G.Number, TypeError = G.TypeError, Promise = G.Promise, WeakMap = G.WeakMap;
    const keys = G.Object.keys, create = G.Object.create, defineProperty = G.Object.defineProperty, descriptor = G.Object.getOwnPropertyDescriptor;
    const isArray = G.Array.isArray, parse = G.JSON.parse, max = G.Math.max, decodeURIComponent = G.decodeURIComponent;
    const resolved = v => apply(Promise.resolve, Promise, [v]), rejected = e => apply(Promise.reject, Promise, [e]);
    const race = ps => apply(Promise.race, Promise, [ps]);
    // (A value as a string as a Web API argument is converted: once, here,
    // and that string is what native gets too, so an object whose
    // toString changes between two reads can't show the guard one address
    // and native another.)
    const str = v => `${v}`;
    // A getter or a method of a constructor's prototype, kept now.
    const protoOf = G.Object.getPrototypeOf;
    const getterOf = (C, k) => {
        for (let o = typeof C === "function" ? C.prototype : null; o; o = protoOf(o)) {
            const d = descriptor(o, k);
            if (d) return typeof d.get === "function" ? d.get : null;
        }
        return null;
    };
    const methodOf = (C, k) => typeof C === "function" && C.prototype && typeof C.prototype[k] === "function" ? C.prototype[k] : null;
    const Request0 = G.Request, Headers0 = G.Headers, URL0 = G.URL, Params0 = G.URLSearchParams;
    const reqMethod = getterOf(Request0, "method"), reqUrl = getterOf(Request0, "url"), reqHeaders = getterOf(Request0, "headers"), reqSignal = getterOf(Request0, "signal");
    const reqClone = methodOf(Request0, "clone"), reqText = methodOf(Request0, "text");
    const headersGet = methodOf(Headers0, "get");
    const urlHost = getterOf(URL0, "hostname"), urlPath = getterOf(URL0, "pathname"), urlHref = getterOf(URL0, "href"), urlParams = getterOf(URL0, "searchParams");
    const paramsGet = methodOf(Params0, "get"), paramsString = methodOf(Params0, "toString");
    const Decoder0 = G.TextDecoder, decode = methodOf(Decoder0, "decode");
    const Buffer0 = G.ArrayBuffer, bufferSlice = methodOf(Buffer0, "slice");
    // A typed array's and a DataView's buffer, offset and length getters.
    const Typed0 = G.Uint8Array ? protoOf(G.Uint8Array) : null;
    const VIEWS = [Typed0, G.DataView].filter(C => typeof C === "function").map(C => ({
        buffer: getterOf(C, "buffer"), offset: getterOf(C, "byteOffset"), length: getterOf(C, "byteLength") })).filter(v => v.buffer && v.offset && v.length);
    const Event0 = G.Event, Progress0 = G.ProgressEvent, dispatch = methodOf(G.EventTarget, "dispatchEvent");
    // An event's own fields through Event's and MessageEvent's getters, kept
    // now (a plain object, as the tests make, read as it is).
    const Message0 = G.MessageEvent;
    const evTarget = getterOf(Event0, "target"), evPrevent = methodOf(Event0, "preventDefault");
    const msgData = getterOf(Message0, "data"), msgSource = getterOf(Message0, "source");
    // (The kept getter decides whether an object is what it says: it throws
    // on any other, where instanceof could be answered by the page's own
    // Symbol.hasInstance.)
    const own = (o, get, k) => { if (get) { try { return apply(get, o, []); } catch (e) { /* not one */ } } return o[k]; };
    const field = (e, C, get, k) => own(e, get, k);
    const warn = G.console && typeof G.console.warn === "function" ? G.console.warn : null, console0 = G.console;
    // Headers.get on a Headers the guard made (Request's own).
    const headerOf = (h, k) => (h && headersGet ? apply(headersGet, h, [k]) : "") || "";
    const READ_ACTIONS = /^(Get|Find|Subscribe|Unsubscribe|Log|Ping|KeepAlive)/;

    // Whether a GraphQL body only reads (every operation a query).
    function graphqlReads(body) {
        let v;
        try { v = parse(String(body)); } catch (e) { return false; }
        const ops = isArray(v) ? v : [v];
        return ops.length > 0 && ops.every(o => o && typeof o.query === "string" && /^\s*(query\b|\{)/.test(o.query));
    }

    // The test accounts besides the test tenant's (OST fills this in).
    const EXTRA = "__OST_HARNESS_ACCOUNTS__";
    // The key OST signs its answers with (OST fills this in: TASK-0844).
    const KEY = "__OST_HARNESS_KEY__";
    const ADDRESS_KEYS = ["address", "email", "emailaddress", "mail", "upn", "userprincipalname", "organizeraddress", "emailaddressstring"];
    const EVENT_ID_KEYS = ["EventId", "ItemId", "ParentItemId", "CalendarItemId", "AssociatedCalendarItemId"];

    function isTestAccount(a) {
        a = String(a).trim().replace(/^(mailto|smtp):/i, "").toLowerCase();
        if (isArray(EXTRA) && EXTRA.indexOf(a) >= 0) return true;
        const at = a.indexOf("@");
        return at > 4 && a.slice(at + 1) === "scnetsolutions.com" && /^ost-[a-z0-9-]+$/.test(a.slice(0, at));
    }

    function mailLike(s) {
        s = String(s).trim().replace(/^mailto:/i, "");
        const at = s.indexOf("@");
        if (at <= 0 || /\s/.test(s)) return false;
        const local = s.slice(0, at), domain = s.slice(at + 1);
        return local.indexOf(":") < 0 && domain.indexOf(".") >= 0 && !/^(thread|unq)\./.test(domain);
    }

    function hasAddress(o) {
        return keys(o).some(k => ADDRESS_KEYS.indexOf(k.toLowerCase()) >= 0 && typeof o[k] === "string" && o[k].indexOf("@") >= 0);
    }

    // Keys whose value lists or describes people (as the Rust guard's
    // PEOPLE_KEY_PARTS and PEOPLE_KEYS_EXACT).
    const PEOPLE_KEY_PARTS = ["attendee", "participant", "organizer", "invitee", "guest", "recipient", "member", "people", "presenter"];
    const PEOPLE_KEYS_EXACT = ["to", "cc", "bcc", "required", "optional", "resources", "identity", "user", "mailbox"];
    const GUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
    function idKey(k) { return ["id", "objectid", "oid", "userid", "aadobjectid", "tenantuserid"].indexOf(k) >= 0 || /ids$/.test(k); }

    // How many people a value names by id (user MRIs 8:…, directory ids
    // under an id key) inside an attendee- or participant-like value.
    function personIds(v) {
        let n = 0;
        (function walk(x, inPeople, key) {
            if (typeof x === "string") {
                if (inPeople && (/^8:./.test(x.trim()) || (idKey(key) && GUID.test(x.trim())))) n++;
            } else if (isArray(x)) {
                for (const y of x) walk(y, inPeople, key);
            } else if (x && typeof x === "object") {
                for (const k of keys(x)) {
                    const l = k.toLowerCase();
                    walk(x[k], inPeople || PEOPLE_KEYS_EXACT.indexOf(l) >= 0 || PEOPLE_KEY_PARTS.some(p => l.indexOf(p) >= 0), l);
                }
            }
        })(v, false, "");
        return n;
    }

    // How many people a JSON value names who aren't OST test accounts.
    function nonTest(v) {
        let n = 0;
        (function walk(x) {
            if (isArray(x)) {
                for (const y of x) {
                    if (typeof y === "string") { if (mailLike(y) && !isTestAccount(y)) n++; }
                    else walk(y);
                }
            } else if (x && typeof x === "object") {
                if (typeof x.mri === "string" && x.mri.indexOf("8:") === 0 && !hasAddress(x)) n++;
                if (x.identity && typeof x.identity === "object" && x.identity.user && !hasAddress(x)) n++;
                for (const k of keys(x)) {
                    const y = x[k];
                    if (typeof y === "string") {
                        if (ADDRESS_KEYS.indexOf(k.toLowerCase()) >= 0) { if (y.indexOf("@") >= 0 && !isTestAccount(y)) n++; }
                        else if (mailLike(y) && !isTestAccount(y)) n++;
                    } else walk(y);
                }
            }
        })(v);
        return n;
    }

    // Whether an Outlook body names an existing event (an ItemId under
    // an event's field).
    function namesEvent(v) {
        let found = false;
        (function walk(x, key) {
            if (found || !x || typeof x !== "object") return;
            if (!isArray(x) && EVENT_ID_KEYS.indexOf(key) >= 0 && x.__type === "ItemId:#Exchange" && x.Id) { found = true; return; }
            for (const k of keys(x)) walk(x[k], isArray(x) ? key : k);
        })(v, "");
        return found;
    }


    // The address a relative one is resolved against: the document's base
    // URL (a <base href> included), as native fetch and XMLHttpRequest
    // resolve it (Codex on #926), else the page's own address. (Its getter
    // is kept now, before the page's scripts run.)
    const baseGet = getterOf(G.Node, "baseURI");
    function base() {
        try {
            const b = baseGet && typeof document === "object" && document ? apply(baseGet, document, []) : "";
            if (b) return String(b);
        } catch (e) { /* no document here */ }
        return location.href;
    }

    // What a page's request is: null when it isn't a calendar change, else
    // { event }: whether it changes an existing event.
    function calendarChange(method, url, action, body) {
        method = String(method || "GET").toUpperCase();
        if (method === "GET" || method === "HEAD" || method === "OPTIONS") return null;
        let u;
        try { u = new URL0(str(url), base()); } catch (e) { return null; }
        const host = apply(urlHost, u, []).toLowerCase(), path = apply(urlPath, u, []).toLowerCase();
        if (/^outlook\.(office|office365|live)\.com$/.test(host)) {
            if (/\/(startupdata|sessiondata)\.ashx$|\/lang\.owa$|findmeetingtimes$/.test(path)) return null;
            if (path.indexOf("/service.svc") >= 0)
                // (Without URLSearchParams' own get, the action can't be read
                // from the address: a change, fail closed.)
                return paramsGet && urlParams && READ_ACTIONS.test(apply(paramsGet, apply(urlParams, u, []), ["action"]) || action || "") ? null : { event: false };
            if (path.indexOf("graphql") >= 0) return graphqlReads(body) ? null : { event: false };
            // (Its other writes: those of a calendar or its events.)
            return /calendar|event|meeting/.test(path) ? { event: false } : null;
        }
        if (host === "graph.microsoft.com") {
            if (!/\/(events|calendar|calendars|calendarview|calendargroups|onlinemeetings)(\/|$)/.test(path) || /\/(getschedule|findmeetingtimes)$/.test(path)) return null;
            return { event: /\/events\/[^/]+/.test(path) || /\/onlinemeetings\/[^/]+/.test(path) };
        }
        if (/(^|\.)teams\.(microsoft\.com|cloud\.microsoft|live\.com)$/.test(host) && path.indexOf("/api/mt/") >= 0) {
            if (!/\/(calendars|groups)\//.test(path) || /\/(schedules|findmeetingtimes)$/.test(path)) return null;
            return { event: /\/events\/[^/]+/.test(path) || /\/groups\//.test(path) };
        }
        return null;
    }

    // A body that can't be read as text where it's checked (a Blob or
    // FormData given to XMLHttpRequest or sendBeacon): a calendar change
    // with one is refused, since its people can't be checked.
    const UNREADABLE = {};

    // A body as text, at once: a string, URL parameters, bytes; else
    // UNREADABLE ("" for none).
    function bodyText(body) {
        if (body === undefined || body === null) return "";
        if (typeof body === "string") return body;
        // (URL parameters or bytes as the kept methods tell, which throw on
        // anything else.)
        if (paramsString) { try { return apply(paramsString, body, []); } catch (e) { /* not URL parameters */ } }
        if (decode && typeof body === "object") { try { return apply(decode, new Decoder0(), [body]); } catch (e) { /* not bytes */ } }
        return UNREADABLE;
    }

    // What becomes of a page's request (see the top): "pass", "refuse",
    // or "ask" (a change to an existing event whose body names only test
    // accounts: OST reads the people already on it).
    function verdict(method, url, action, body, postData) {
        const change = calendarChange(method, url, action, body === UNREADABLE ? "" : body);
        if (!change) return "pass";
        if (body === UNREADABLE) return "refuse";
        // The body and Outlook's x-owa-urlpostdata, each checked: one that
        // isn't JSON (form fields, text) can't have its people read, fail
        // closed; neither may name anyone outside the test accounts, so a
        // harmless one beside the other can't carry it through.
        const texts = [];
        if (typeof body === "string" && body.trim() !== "") texts[texts.length] = body;
        if (postData) {
            let t;
            try { t = decodeURIComponent(postData); } catch (e) { return "refuse"; }
            if (t.trim() !== "") texts[texts.length] = t;
        }
        let event = change.event;
        for (const t of texts) {
            let json;
            try { json = parse(t); } catch (e) { return "refuse"; }
            if (nonTest(json) > 0 || personIds(json) > 0) return "refuse";
            if (json && typeof json === "object" && namesEvent(json)) event = true;
        }
        return event ? "ask" : "pass";
    }

    // ── Asking OST about a change to an existing event (TASK-0844) ──────
    // What the page could replace later is kept now: the guard runs before
    // any of the page's own scripts.
    const ASK_MS = 15000;
    const ASK_MAX_BODY = 1024 * 1024;
    const top = window.top;
    const subtle = window.crypto && window.crypto.subtle;
    // (Bound now: a page replacing SubtleCrypto's methods later changes
    // nothing here.)
    const importKey = subtle && typeof subtle.importKey === "function" ? subtle.importKey.bind(subtle) : null;
    const hmac = subtle && typeof subtle.sign === "function" ? subtle.sign.bind(subtle) : null;
    const random = window.crypto && typeof window.crypto.getRandomValues === "function" ? window.crypto.getRandomValues.bind(window.crypto) : null;
    const listen = typeof window.addEventListener === "function" ? window.addEventListener.bind(window) : null;
    const setTimer = typeof window.setTimeout === "function" ? window.setTimeout.bind(window) : null;
    const Encoder = typeof G.TextEncoder === "function" ? G.TextEncoder : null, encode = methodOf(Encoder, "encode");
    const Bytes = G.Uint8Array;
    // The questions waiting for an answer, by id (an object with no
    // prototype: nothing a page can hook).
    const asked = create(null);
    let keyed = null;
    const HEX = "0123456789abcdef";

    // `n` bytes as lowercase hex (indexing only, no method a page could
    // replace).
    function hex(bytes, n) {
        const u = new Bytes(bytes);
        let s = "";
        for (let i = 0; i < n; i++) s += HEX[u[i] >> 4] + HEX[u[i] & 15];
        return s;
    }

    // What OST signs for an answer: the question's id, the verdict and the
    // request itself (method, address, action, x-owa-urlpostdata, body,
    // each as its length and text), so a yes is good for that request only
    // (Codex on #926). Rust's page_answer_sig makes the same text.
    function signedText(id, ok, q) {
        let t = "ost-harness-check|" + id + "|" + (ok ? "ok" : "no");
        for (const f of [q.method, q.url, q.action, q.postData, q.body]) t += "|" + f.length + ":" + f;
        return t;
    }

    // Whether `sig` is OST's signature (HMAC-SHA-256 under KEY, lowercase
    // hex) on answer `ok` to question `q`.
    function signed(q, ok, sig) {
        if (typeof KEY !== "string" || !KEY || typeof sig !== "string" || sig.length !== 64) return resolved(false);
        const enc = new Encoder();
        keyed = keyed || importKey("raw", apply(encode, enc, [KEY]), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
        return keyed
            .then(k => hmac("HMAC", k, apply(encode, enc, [signedText(q.id, ok, q)])))
            .then(m => hex(m, 32) === sig, () => false);
    }

    if (listen) listen("message", e => {
        const data = e ? field(e, Message0, msgData, "data") : null;
        const a = data && data.ostHarnessAnswer;
        // (Only the top page's host answers, in a real message, not one a
        // page dispatched; and only a question asked.)
        if (!e.isTrusted || !a || typeof a !== "object" || field(e, Message0, msgSource, "source") !== top || typeof a.id !== "string") return;
        const w = asked[a.id];
        if (!w) return;
        delete asked[a.id];
        const ok = a.ok === true;
        signed(w.q, ok, a.sig).then(good => w.resolve(ok && good));
    });

    // OST's answer to whether this change may go: true or false, never
    // an error.
    function ask(method, url, action, body, postData) {
        if (!top || typeof top.postMessage !== "function" || !importKey || !hmac || !random || !listen || !setTimer || !Encoder || !encode) return resolved(false);
        if (typeof body !== "string" || body.length > ASK_MAX_BODY) return resolved(false);
        let href;
        try { href = apply(urlHref, new URL0(str(url), base()), []); } catch (e) { return resolved(false); }
        const id = hex(random(new Bytes(16)), 16);
        const q = { id: id, method: String(method).toUpperCase(), url: href, action: String(action || ""), postData: String(postData || ""), body: body };
        return new Promise(resolve => {
            asked[id] = { q: q, resolve: resolve };
            setTimer(() => { if (asked[id]) { delete asked[id]; resolve(false); } }, ASK_MS);
            try {
                top.postMessage({ ostHarnessCheck: q }, "*");
            } catch (e) {
                delete asked[id];
                resolve(false);
            }
        });
    }

    function refused(method, url) {
        if (warn) apply(warn, console0, ["OST harness: refused a calendar change from a page: " + String(method).toUpperCase() + " " + String(url).split("?")[0]]);
    }

    // (Kept now, before the page's scripts run: the abort listener the
    // wait for OST adds to a request's signal, and the signal's state.)
    const onSignal = methodOf(G.EventTarget, "addEventListener"), offSignal = methodOf(G.EventTarget, "removeEventListener");
    const sigAborted = getterOf(G.AbortSignal, "aborted"), sigReason = getterOf(G.AbortSignal, "reason");

    const fetch0 = window.fetch;
    if (typeof fetch0 === "function" && Request0 && reqMethod && reqUrl && reqHeaders && reqClone && reqText && headersGet) {
        window.fetch = function (input, init) {
            // The page's arguments read once, by the Request constructor kept
            // at start, as native fetch itself reads them (fetch(input, init)
            // is fetch(new Request(input, init))): the address resolved
            // against the document's base URL, the headers in any form, the
            // body's bytes. That Request is what is decided on, checked
            // and, if it may go, sent; nothing the page does afterwards
            // (changing a Headers or a body, wrapping Request, a getter on
            // its arguments that answers differently the second time)
            // reaches it (Codex on #926). An error making it is native
            // fetch's own, as a rejection.
            let snap;
            try {
                snap = new Request0(input, init);
            } catch (e) {
                return rejected(e);
            }
            const self = this;
            const m = apply(reqMethod, snap, []), u = apply(reqUrl, snap, []);
            const hs = apply(reqHeaders, snap, []);
            const a = headerOf(hs, "action"), pd = headerOf(hs, "x-owa-urlpostdata");
            // Decided first from the method, the address and the action
            // header alone: one that can't be a calendar change goes to
            // native fetch at once. (A GraphQL post can't be told from a
            // read without its body: it counts as a change here and is read.)
            if (!calendarChange(m, u, a, "")) return apply(fetch0, self, [snap]);
            // An abort, before or while the guard reads the body and asks OST,
            // ends the request at once with the signal's reason, as native
            // fetch does; nothing is sent when the answer comes. (Once sent,
            // native fetch has the signal itself.)
            const signal = reqSignal ? apply(reqSignal, snap, []) : null;
            const reason = () => (sigReason ? apply(sigReason, signal, []) : undefined);
            if (signal && sigAborted && apply(sigAborted, signal, [])) return rejected(reason());
            let gone = false, stop = null;
            const aborted = new Promise((_, reject) => {
                if (!signal || !onSignal) return;
                stop = () => { gone = true; reject(reason()); };
                apply(onSignal, signal, ["abort", stop]);
            });
            // (Any body is read as text: one that isn't JSON, a FormData's
            // fields for one, is refused below.)
            const read = apply(reqText, apply(reqClone, snap, []), []).catch(() => UNREADABLE);
            const work = read.then(text => {
                const v = verdict(m, u, a, text, pd);
                return v === "ask" ? ask(m, u, a, text, pd).then(ok => ok ? "pass" : "refuse") : v;
            }).then(v => {
                if (stop && offSignal) apply(offSignal, signal, ["abort", stop]);
                if (gone) return undefined;
                if (v !== "pass") {
                    refused(m, u);
                    throw new TypeError("OST harness: a calendar change from a page is refused");
                }
                return apply(fetch0, self, [snap]);
            });
            // (The page hears of whichever comes first; an abort's rejection
            // of the work, when it lost, is not left unhandled.)
            work.catch(() => undefined);
            aborted.catch(() => undefined);
            return race([work, aborted]);
        };
    }

    const XHR = window.XMLHttpRequest;
    if (typeof XHR === "function") {
        const open0 = XHR.prototype.open, header0 = XHR.prototype.setRequestHeader, send0 = XHR.prototype.send;
        const abort0 = XHR.prototype.abort;
        // Each request's state (address, the action and x-owa-urlpostdata
        // headers as set, asked, dropped) is kept here, where the page
        // can't reach it: what OST is asked about is what native XHR has
        // (Codex on #926).
        const STATE = new WeakMap();
        const wmGet = WeakMap.prototype.get, wmSet = WeakMap.prototype.set, wmDelete = WeakMap.prototype.delete;
        const state = x => apply(wmGet, STATE, [x]), keep = (x, v) => apply(wmSet, STATE, [x, v]);
        // The state a refused request was left in (see failed below): an
        // open() starts afresh.
        const FAILED_STATE = ["readyState", "status", "statusText", "response", "responseText", "responseURL"];
        // (The native timeout, read before the guard's own below replaces it.)
        const tmo = descriptor(XHR.prototype, "timeout");
        XHR.prototype.open = function (method, url, async) {
            // (The method and the address as strings once: what the guard
            // keeps is what native open() gets.)
            const args = [];
            for (let i = 0; i < arguments.length; i++) args[i] = i < 2 ? str(arguments[i]) : arguments[i];
            const was = state(this);
            if (was && was.failed) for (const k of FAILED_STATE) delete this[k];
            // (The page's own timeout back in the native property: a yes
            // in time left what was left of it there.)
            if (was && was.pageTimeout !== undefined && tmo && typeof tmo.set === "function") {
                try { apply(tmo.set, this, [was.pageTimeout]); } catch (e) { /* as it was */ }
            }
            // (The new request's state is in place before native open()
            // runs: it fires readystatechange (OPENED) synchronously, and a
            // page's handler may set headers and send() from there (Codex
            // on #926). If native open() throws, the request it refused
            // never replaced the one before, so neither does its state,
            // unless a handler's own open() has replaced it since.)
            const fresh = { method: args[0], url: args[1], action: "", postData: "", sync: args.length > 2 && !async };
            keep(this, fresh);
            try {
                return apply(open0, this, args);
            } catch (e) {
                if (state(this) === fresh) {
                    if (was) keep(this, was); else apply(wmDelete, STATE, [this]);
                }
                throw e;
            }
        };
        // A refused request ends as a network error does: DONE (readyState
        // 4, status 0), then readystatechange, error and loadend, so a page
        // waiting for readyState 4 hears of it (Codex on #926). One aborted
        // while OST is asked ends as an abort after send() does: DONE,
        // readystatechange, abort, loadend, then UNSENT. Native send()
        // never ran, so the state is the guard's own.
        function ended(xhr, h, how) {
            h.failed = true;
            const done = { readyState: 4, status: 0, statusText: "", response: "", responseText: "", responseURL: "" };
            for (const k of FAILED_STATE) {
                try { defineProperty(xhr, k, { configurable: true, enumerable: false, get: () => done[k] }); } catch (e) { /* kept as it was */ }
            }
            const events = [() => new Event0("readystatechange"), () => new Progress0(how), () => new Progress0("loadend")];
            for (const make of events) {
                const ev = make();
                let done = false;
                if (dispatch) { try { apply(dispatch, xhr, [ev]); done = true; } catch (e) { /* not an EventTarget */ } }
                if (!done) { try { xhr.dispatchEvent(ev); } catch (e) { /* no events here */ } }
            }
            if (how === "abort") done.readyState = 0;
        }
        XHR.prototype.setRequestHeader = function (name, value) {
            // A header added while OST is asked would go unchecked: as a
            // sent request's would, it throws, and the request is dropped
            // (Codex on #926).
            const h = state(this);
            if (h && h.asked) {
                h.dropped = true;
                refused(h.method, h.url);
                throw new TypeError("OST harness: a header added after send() is refused");
            }
            // (Each as a string once, native's call first: a header it
            // refuses isn't kept as set.)
            const n = str(name), v = str(value);
            const r = apply(header0, this, [n, v]);
            const l = n.toLowerCase();
            if (h && l === "action") h.action = v;
            if (h && l === "x-owa-urlpostdata") h.postData = v;
            return r;
        };
        // withCredentials (which cookies go) changed while OST is asked:
        // refused the same way. (What else a page may still set then,
        // responseType, overrideMimeType, upload listeners, only shapes
        // the answer it gets back, not the request; a timeout, below.)
        const creds = descriptor(XHR.prototype, "withCredentials");
        if (creds && typeof creds.set === "function" && creds.configurable) {
            defineProperty(XHR.prototype, "withCredentials", {
                configurable: true, enumerable: creds.enumerable, get: creds.get,
                set: function (v) {
                    const h = state(this);
                    if (h && h.asked) {
                        h.dropped = true;
                        refused(h.method, h.url);
                        throw new TypeError("OST harness: withCredentials changed after send() is refused");
                    }
                    apply(creds.set, this, [v]);
                },
            });
        }
        // The page's timeout counts from its send(), the wait for OST
        // included (Codex on #926): a request whose timeout runs out while
        // OST is asked ends as a timeout does (DONE, readystatechange,
        // timeout, loadend) and isn't sent on a later yes; one answered yes
        // in time goes with what is left of it. A timeout the page sets
        // while OST is asked is read when it is set; the page reads back
        // the value it set.
        const dateNow = G.Date.now, now = () => apply(dateNow, G.Date, []);
        function timeoutOf(xhr, h) {
            let t = h.pageTimeout;
            if (t === undefined) { try { t = Number(xhr.timeout); } catch (e) { t = 0; } }
            return t > 0 ? t : 0;
        }
        function expiry(xhr, h) {
            if (state(xhr) !== h || h.dropped || h.sent || h.failed || !setTimer) return;
            const t = timeoutOf(xhr, h);
            if (!t) return;
            const left = h.since + t - now();
            if (left > 0) { setTimer(() => expiry(xhr, h), left); return; }
            h.dropped = true;
            ended(xhr, h, "timeout");
        }
        if (tmo && typeof tmo.set === "function" && tmo.configurable) {
            defineProperty(XHR.prototype, "timeout", {
                configurable: true, enumerable: tmo.enumerable,
                get: function () { const h = state(this); return h && h.pageTimeout !== undefined ? h.pageTimeout : apply(tmo.get, this, []); },
                set: function (v) {
                    const h = state(this);
                    if (h && h.asked && !h.sent) { h.pageTimeout = Number(v) > 0 ? Number(v) : 0; expiry(this, h); return; }
                    // Set after a yes sent it: one deadline, the page's
                    // send() + the value, though native XHR counts from its
                    // own later send (Codex on #926); one already past is
                    // native's own timeout at once (1 ms, long gone).
                    if (h && h.asked && h.sent) {
                        const t = Number(v) > 0 ? Number(v) : 0;
                        h.pageTimeout = t;
                        apply(tmo.set, this, [t ? max(1, h.since + t - h.nativeAt) : 0]);
                        return;
                    }
                    if (h) h.pageTimeout = undefined;
                    apply(tmo.set, this, [v]);
                },
            });
        }
        // An abort while OST is asked drops the request: nothing is sent
        // when the answer comes.
        if (typeof abort0 === "function") {
            XHR.prototype.abort = function () {
                const h = state(this);
                // (Waiting for OST: native send() never ran, so native
                // abort() would end it silently; the page hears of it as
                // after a send.)
                const waiting = h && h.asked && !h.sent && !h.dropped && !h.failed;
                if (h) h.dropped = true;
                const r = apply(abort0, this, arguments);
                if (waiting) ended(this, h, "abort");
                return r;
            };
        }
        // A copy of a body XMLHttpRequest can send, as it is now: what is
        // checked and, once OST says yes, what is sent (Codex on #926).
        // (Each kind told by the kept method or getter, which throws on
        // anything else; URL parameters copied from their text, not through
        // their own iterator; a view's bytes through the kept getters, not
        // the page's own properties on it.)
        function copyBody(b) {
            if (b === null || typeof b !== "object") return b;
            if (paramsString) { try { return new Params0(apply(paramsString, b, [])); } catch (e) { /* not URL parameters */ } }
            if (bufferSlice) { try { return apply(bufferSlice, b, [0]); } catch (e) { /* not an ArrayBuffer */ } }
            for (const v of VIEWS) {
                try {
                    const buf = apply(v.buffer, b, []), off = apply(v.offset, b, []), len = apply(v.length, b, []);
                    return new Bytes(apply(bufferSlice, buf, [off, off + len]));
                } catch (e) { /* not this kind of view */ }
            }
            return b;
        }
        XHR.prototype.send = function (body) {
            const h = state(this);
            // (Decided first from the method, the address and the action
            // header: one that can't be a calendar change goes to native
            // send() as the page called it.)
            if (!h || !calendarChange(h.method, h.url, h.action, "")) return apply(send0, this, arguments);
            const sent = copyBody(body);
            const text = bodyText(sent);
            const v = verdict(h.method, h.url, h.action, text, h.postData);
            // (A synchronous request can't wait for OST's answer.)
            if (v === "refuse" || (v === "ask" && h.sync)) {
                refused(h.method, h.url);
                throw new TypeError("OST harness: a calendar change from a page is refused");
            }
            // (What was checked is what is sent: the copy.)
            if (v === "pass") return apply(send0, this, [sent]);
            // Sent once OST says it may go; else it fails as a network
            // error does (error, then loadend).
            const xhr = this;
            h.asked = true;
            h.since = now();
            expiry(xhr, h);
            ask(h.method, h.url, h.action, text, h.postData).then(ok => {
                // Only the request OST was asked about: not one the page
                // has opened since, nor one it aborted or that timed out;
                // and its body as checked.
                if (state(xhr) !== h || h.dropped) return undefined;
                if (ok) {
                    // (The native timeout always written: what is left of
                    // the page's, or 0 when it has none, also one it
                    // cleared while OST was asked.)
                    const t = timeoutOf(xhr, h), at = now();
                    const left = t ? h.since + t - at : 0;
                    if (t && left <= 0) { h.dropped = true; ended(xhr, h, "timeout"); return undefined; }
                    h.pageTimeout = t;
                    try { if (tmo && typeof tmo.set === "function") apply(tmo.set, xhr, [left]); } catch (e) { /* as it was */ }
                    h.sent = true;
                    h.nativeAt = at;
                    return apply(send0, xhr, [sent]);
                }
                refused(h.method, h.url);
                ended(xhr, h, "error");
            });
            return undefined;
        };
    }

    // A form posted to a calendar change: its body (form fields) can't be
    // checked, so it is refused, whether sent by its submit event
    // (requestSubmit, a submit button) or by form.submit(), which fires
    // none.
    // (A form's method and action through HTMLFormElement's own getters,
    // kept now: an own property the page puts on a form can't show the
    // guard another address than the one it is posted to.)
    const Form = window.HTMLFormElement;
    const formMethod = getterOf(Form, "method"), formAction = getterOf(Form, "action");
    const formOf = (form, get, k) => own(form, get, k);
    function formChange(form) {
        if (!form || typeof form !== "object") return false;
        const method = String(formOf(form, formMethod, "method") || "get").toUpperCase();
        return method === "POST" && verdict(method, formOf(form, formAction, "action"), "", UNREADABLE, "") !== "pass";
    }
    if (listen) listen("submit", e => {
        const form = e && field(e, Event0, evTarget, "target");
        if (!formChange(form)) return;
        let done = false;
        if (evPrevent) { try { apply(evPrevent, e, []); done = true; } catch (err) { /* not an Event */ } }
        if (!done) e.preventDefault();
        refused("POST", formOf(form, formAction, "action"));
    }, true);
    if (typeof Form === "function" && typeof Form.prototype.submit === "function") {
        const submit0 = Form.prototype.submit;
        Form.prototype.submit = function () {
            if (formChange(this)) {
                refused("POST", formOf(this, formAction, "action"));
                throw new TypeError("OST harness: a calendar change from a page is refused");
            }
            return apply(submit0, this, arguments);
        };
    }

    const nav = window.navigator;
    if (nav && typeof nav.sendBeacon === "function") {
        const beacon0 = nav.sendBeacon;
        nav.sendBeacon = function (url, data) {
            // (The address as a string once: what is checked is what
            // native gets. A beacon can't wait for OST's answer.)
            const u = str(url);
            if (verdict("POST", u, "", bodyText(data), "") !== "pass") {
                refused("POST", u);
                return false;
            }
            const args = [u];
            for (let i = 1; i < arguments.length; i++) args[i] = arguments[i];
            return apply(beacon0, this, args);
        };
    }
})();
