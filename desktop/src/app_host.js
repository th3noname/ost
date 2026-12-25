// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// OST's TeamsJS host: Teams' host side of the TeamsJS protocol, for the
// app page in this host page's frame (docs/spec/app-host.md).
//
// This runs in an isolated world of the host page, which OST loads with
// Teams' own origin (https://teams.cloud.microsoft), as Teams frames app
// pages: the app sits in an iframe with Teams' attributes, posts TeamsJS
// requests to its parent (or, from frames nested in it, NAA requests to
// the top window), and gets Teams' answers by postMessage, from Teams'
// origin. The page's main world and the app's frames can't see this
// world; native calls (tokens, saving a tab) go to OST over its web
// channel object `ost`. Tokens pass through here and are never logged.
(() => {
    if (window.__ostAppHost) return;
    window.__ostAppHost = true;
    // Teams' runtime answer to initialize (measured from Teams on the web
    // 2026-11-16, apiVersion 4).
    const RUNTIME = {
        apiVersion: 4,
        hostVersionsInfo: { adaptiveCardSchemaVersion: { majorVersion: 1, minorVersion: 5 } },
        canParentManageNAATrustedOrigins: true,
        isDeeplyNestedAuthSupported: true,
        isNAAChannelRecommended: true,
        supports: {
            app: { notifySuccessResponse: {} }, appInstallDialog: {}, appEntity: {}, call: {}, chat: {}, clipboard: {},
            conversations: {}, copilot: {}, dialog: { url: { bot: {}, parentCommunication: {} }, card: { bot: {} }, update: {} },
            externalAppAuthentication: {}, externalAppAuthenticationForCEA: {}, externalAppCardActions: {},
            externalAppCardActionsForCEA: {}, externalAppCardActionsForDA: {}, externalAppCommands: {}, files: {},
            hostEntity: {}, interactive: {}, logs: {}, marketplace: {}, media: {}, meeting: {},
            messageChannels: { telemetry: {}, dataLayer: {} }, monetization: {}, nestedAppAuth: {}, otherAppStateChange: {},
            pages: { appButton: {}, backStack: {}, config: {}, fullTrust: {}, tabs: {}, currentApp: {} }, people: {},
            permissions: {}, remoteCamera: {}, sharing: { history: {} }, stageView: { self: {} }, store: {},
            teamsCore: {}, thirdPartyCloudStorage: {}, webStorage: {}, shortcutRelay: {}
        }
    };
    // What OST adds for full-trust and Microsoft's own apps only (Shifts;
    // the host's `fullTrust` from validDomains): the teams you
    // are in (teams.fullTrust.joinedTeams). Other apps don't get it.
    const FULL_TRUST_SUPPORTS = { teams: { fullTrust: { joinedTeams: {} } } };
    // A frame's print (OST's print hook): at most one per this long, and
    // documents up to this many characters.
    const PRINT_GAP_MS = 3000;
    const PRINT_MAX_CHARS = 32 * 1024 * 1024;
    // Teams' shortcuts as it lists them to apps (shortcutRelay, measured
    // for Storyline).
    const HOST_SHORTCUTS = ["ctrl+.", "alt+/", "ctrl+alt+e", "ctrl+/", "ctrl+shift+/", "ctrl+alt+g", "alt+shift+n", "ctrl+shift+f", "ctrl+shift+,",
        "ctrl+f1", "ctrl+alt+shift+r", "alt+q", "ctrl+\\", "ctrl+shift+1", "ctrl+shift+2", "ctrl+shift+3", "ctrl+shift+4", "ctrl+shift+5",
        "ctrl+shift+6", "ctrl+shift+7", "ctrl+shift+8", "ctrl+shift+9", "alt+shift+l", "alt+shift+m", "ctrl+alt+t", "ctrl+shift+f6", "ctrl+f6",
        "ctrl+alt+f", "shift+esc", "f", "p", "del", "s", "r", "t", "e", "u", "q", "alt+j", "ctrl+alt+r", "alt+p", "alt+c", "alt+r", "alt+1",
        "alt+2", "alt+3", "alt+4", "alt+5", "alt+6", "alt+7", "alt+8", "alt+9", "meta+shift+y", "ctrl+alt+z", "ctrl+alt+u", "ctrl+alt+q",
        "ctrl+alt+b", "ctrl+alt+a", "ctrl+alt+c", "alt+pagedown", "alt+pageup", "ctrl+alt+down", "ctrl+alt+up", "ctrl+shift+a", "ctrl+shift+a",
        "ctrl+shift+a", "ctrl+shift+s", "ctrl+shift+d", "ctrl+shift+d", "ctrl+shift+j", "ctrl+shift+r", "alt+shift+a", "alt+shift+v",
        "ctrl+shift+e", "ctrl+shift+space", "ctrl+shift+m", "ctrl+shift+u", "ctrl+shift+o", "ctrl+shift+y", "ctrl+shift+k", "alt+shift+c",
        "ctrl+shift+l", "ctrl+alt+shift+s", "ctrl+shift+h", "ctrl+space", "alt+shift++", "alt+shift+=", "alt+shift+-", "alt+shift+_",
        "alt+shift+0", "ctrl+alt+shift+1", "shift+esc", "ctrl+alt+k", "ctrl+alt+u", "ctrl+alt+m", "ctrl+alt+c", "alt+t", "alt+l",
        "ctrl+alt+shift+2", "ctrl+alt+shift+8", "ctrl+f", "ctrl+alt+w", "ctrl+alt+q", "ctrl+alt+enter", "ctrl+shift+enter"];
    // Teams' app caching (docs/spec/app-host.md "App caching"): what a
    // hidden app may still call (appCachingRequestAllowedWhenCached), and
    // how many calls a hidden app may make in a window before it counts a
    // violation (appCachingNumberOfRequests, …MonitorRequestIntervalMinutes),
    // at the last of which it is unloaded (appCachingNumberOfViolations).
    // OST passes Teams' settings in the config; these are Teams' defaults.
    const CACHING = {
        allowed: ["appInitialization.appLoaded", "appInitialization.expectedFailure", "appInitialization.failure", "appInitialization.success",
            "readyToUnload", "registerHandler", "initialize", "getConfigSetting", "getContext", "authentication.getAuthToken",
            "authentication.getUser", "settings.getSettings", "teams.refreshSiteUrl", "files.getCloudStorageFolders", "nestedAppAuth.execute",
            "copilot.eligibility.getEligibilityInfo"],
        requests: 10, violations: 2, windowMs: 5 * 60 * 1000, auditMs: 12 * 1000
    };
    // What frames nested in the app may ask the top window (Teams lets
    // them do NAA only).
    const NESTED_FUNCS = new Set(["nestedAppAuth.execute"]);
    // Teams' {placeholder} names that differ from the context's keys.
    const ALIASES = { upn: "userPrincipalName", tenantId: "tid", trackingId: "appSessionId",
        // TeamsJS 2's dotted names (Copilot's address uses them: {user.id},
        // {user.tenant.id}, {app.host.name}…; Teams leaves the ones it has no
        // value for, such as {page.renderingSurface}).
        "user.id": "userObjectId", "user.tenant.id": "tid", "user.tenant.teamsSku": "tenantSKU", "user.loginHint": "loginHint",
        "user.userPrincipalName": "userPrincipalName", "user.licenseType": "userLicenseType", "app.locale": "locale", "app.theme": "theme",
        "app.sessionId": "appSessionId", "app.host.name": "hostName", "app.host.clientType": "hostClientType", "app.host.sessionId": "sessionId",
        "app.host.ringId": "ringId", "page.id": "entityId", "page.subPageId": "subEntityId", "page.frameContext": "frameContext",
        "team.internalId": "teamId", "team.displayName": "teamName", "team.groupId": "groupId", "team.type": "teamType",
        "channel.id": "channelId", "channel.displayName": "channelName", "channel.relativeUrl": "channelRelativeUrl",
        "channel.membershipType": "channelType", "chat.id": "chatId", "meeting.id": "meetingId",
        "sharePointSite.teamSiteUrl": "teamSiteUrl", "sharePointSite.teamSiteDomain": "teamSiteDomain", "sharePointSite.teamSitePath": "teamSitePath",
        "sharePointSite.mySiteDomain": "mySiteDomain", "sharePointSite.mySitePath": "mySitePath" };
    const now = () => performance.timeOrigin + performance.now();
    const origin = u => { try { return new URL(u).origin.toLowerCase() } catch (e) { return "" } };
    // Teams' isValidOriginForApp: https on one of the app's valid domains,
    // `*` standing for one label, without case.
    const onValidDomain = (href, domains) => (Array.isArray(domains) ? domains : []).some(d => {
        d = String(d || "").trim().toLowerCase().replace(/^https:\/\//, "").replace(/\/$/, "");
        if (!d || d.indexOf("/") >= 0 || d.endsWith("*")) return false;
        const esc = s => s.replace(/[.+?^${}()|[\]\\]/g, "\\$&");
        return new RegExp("^https://" + d.split("*").map(esc).join("[^/^.]+") + "((/|\\?).*)?$", "i").test(href);
    });
    // An address the app's frame may load (or a form may post to): https,
    // no user name or password, and on the origin OST framed first or one
    // of the app's valid domains. Anything else (javascript:, data:,
    // another site) is refused; null then.
    const appAddress = (u, firstOrigin, domains) => {
        let p;
        try { p = new URL(String(u || "")) } catch (e) { return null }
        if (p.protocol !== "https:" || p.username || p.password) return null;
        if ((firstOrigin && p.origin.toLowerCase() === firstOrigin) || onValidDomain(p.href, domains)) return p.href;
        return null;
    };

    new QWebChannel(qt.webChannelTransport, async channel => {
        const ost = channel.objects.ost;
        const cfg = JSON.parse(ost.config);
        const ctx = Object.assign({}, cfg.context);
        let frame = null;
        // The origin of the address OST framed first (the app's own).
        let firstOrigin = "";
        // The origin the app's frame is on now, as Teams' iframe bridge
        // keeps it (its getOrigin/setOrigin): the one framed first, then any
        // of the app's valid domains a message comes from. Only messages
        // from it are answered and Teams' events go only to it; a page the
        // frame navigated to elsewhere gets nothing (TASK-0353).
        let current = "";
        let handlers = new Set();
        let unloadWaiter = null;
        // Teams' app caching: "" while the app is shown, "suspending" once
        // Teams has asked it to unload (beforeUnload), "cached" once it
        // answered readyToUnload and is kept hidden.
        let cacheState = "";
        let caching = Object.assign({}, CACHING);
        let cachedRequests = 0, cachedViolations = 0, cachedSince = 0, auditRound = 0;
        const trusted = new Set();
        const pending = new Map();
        let seq = 0;
        // (The address may reach here with its braces percent-encoded.)
        // A placeholder the context has no value for stays as it is (Teams
        // left `{groupId}` and `{channelType}` in OneNote's configuration
        // address in a chat).
        // Before the query the value goes in as it is (Lists'
        // `https://{teamSiteDomain}{teamSitePath}/_layouts/…` became
        // `https://<tenant>.sharepoint.com/sites/OSTTestTeam/_layouts/…` in
        // Teams' load event); in the query it is URI-encoded.
        const fill = url => {
            const s = String(url || "");
            const q = s.indexOf("?");
            return s.replace(/(?:\{|%7B)([\w.]+)(?:\}|%7D)/gi, (m, k, at) => {
                const key = ALIASES[k] || k;
                if (!(key in ctx)) return m;
                const v = ctx[key];
                const text = v === undefined || v === null ? "" : String(v);
                return q >= 0 && at > q ? encodeURIComponent(text) : text;
            });
        };
        // Native calls answer by id.
        ost.reply.connect((id, json) => {
            const f = pending.get(id);
            if (f) { pending.delete(id); f(json); }
        });
        const native = (kind, payload) => new Promise(resolve => {
            const id = cfg.hostId + ":" + (++seq);
            pending.set(id, resolve);
            ost.request(kind, id, JSON.stringify(payload));
        });
        // The context's sites, which Teams fills into an app's valid
        // domains and resources ({teamSiteDomain}, {mySiteDomain}).
        const sites = () => ({ teamSiteDomain: ctx.teamSiteDomain || "", mySiteDomain: ctx.mySiteDomain || "" });
        // A Microsoft-owned launch's own valid domains (Teams' launch input
        // for a task module, as for the workflow suggestion's dialog).
        const launchDomains = cfg.launchMicrosoftOwned && Array.isArray(cfg.launchDomains) ? cfg.launchDomains : [];
        // The app's valid domains, read once (Teams' isValidOriginForApp),
        // and whether it is one of Teams' full-trust apps.
        let domains = null;
        let fullTrust = false;
        const domainsReady = native("validDomains", sites()).then(json => {
            let r;
            try { r = JSON.parse(json) } catch (e) { r = {} }
            const d = Array.isArray(r) ? r : r && Array.isArray(r.domains) ? r.domains : [];
            fullTrust = !!(r && r.fullTrust === true);
            domains = d.concat(launchDomains);
            return domains;
        });
        // Whether a message from the frame's document at `from` is the
        // app's: from the current origin, or from the one framed first or
        // one of the app's valid domains (which becomes the current one).
        const appOrigin = async from => {
            if (from === current) return true;
            await domainsReady;
            if (from !== current && (from === firstOrigin || onValidDomain(from, domains))) current = from;
            return from === current;
        };
        // The same test without making `from` the current origin (for a
        // frame nested in the app's, which isn't the app's frame).
        const isAppOrigin = async from => {
            await domainsReady;
            return from === current || from === firstOrigin || onValidDomain(from, domains);
        };
        // Teams' answer (its sendResponseMessage): the request's id, its
        // uuid, the result and the app's origin.
        const respond = (source, to, d, args) => {
            const uuid = d.uuid !== undefined && d.uuid !== null ? String(d.uuid) : d.uuidAsString;
            try { source.postMessage({ id: d.id, uuidAsString: uuid, args, origin: to, monotonicTimestamp: now() }, to) } catch (e) {}
        };
        // Teams' requests to the app (events): func and args.
        const send = (func, args) => {
            if (!frame || !frame.contentWindow) return;
            if (cfg.video && /^meeting\./.test(func)) ost.log("event " + func + (handlers.has(func) ? "" : " (not listened to)"));
            const msg = { func, monotonicTimestamp: now() };
            if (args !== undefined) msg.args = args;
            // To the app's current origin only, as Teams posts them.
            if (!current) return;
            try { frame.contentWindow.postMessage(msg, current) } catch (e) {}
        };
        // The context in Teams' own key order (its getContext answers,
        // captured for a channel tab and Copilot's side panel); others after.
        const ORDER = ["locale", "appSessionId", "appLaunchId", "appId", "theme", "appIconPosition", "osLocaleInfo", "parentMessageId",
            "userClickTime", "userClickTimeV2", "userFileOpenPreference", "manifestVersion", "hostName", "hostFeatures", "hostClientType",
            "sessionId", "ringId", "hostAncestors", "entityId", "frameContext", "renderingSurface", "subEntityId", "isFullScreen",
            "isMultiWindow", "isBackgroundLoad", "sourceOrigin", "userObjectId", "userLicenseType", "loginHint", "userPrincipalName", "upn",
            "userDisplayName", "tid", "tenantSKU", "channelId", "channelName", "channelRelativeUrl", "channelType", "defaultOneNoteSectionId",
            "chatId", "meetingId", "teamId", "teamName", "teamType", "groupId", "isTeamArchived", "userTeamRole", "teamSiteId", "teamSiteUrl",
            "teamSiteDomain", "teamSitePath", "mySiteDomain", "mySitePath"];
        const context = () => {
            const c = Object.assign({}, ctx, { frameContext: cfg.frameContext });
            const out = {};
            for (const k of ORDER) if (k in c) out[k] = c[k];
            for (const k of Object.keys(c)) if (!(k in out)) out[k] = c[k];
            return out;
        };

        // A video app (Teams' video extensibility: Avatars), on the path
        // Teams desktop gives it, WebView2's texture streams: Teams starts a
        // stream for the app, whose frames carry a header and the app's
        // audio inference result in rows above the picture
        // (metadataInTexture); the app's frames come back on the stream it
        // registers. Here the app frame's chrome.webview (video_app_frame.js)
        // makes and reads those streams, and OST asks for and takes the
        // frames over its socket (src/avatars.rs).
        const video = cfg.video ? (() => {
            const streamId = "ost-video-" + cfg.hostId;
            // TeamsJS' one-texture layout: rows 0–1 the header, rows 2–3
            // the streams (audio inference result), the picture below.
            const LAYOUT_ID = 1869900081, AUDIO_INFERENCE_RESULT = 828664161, HEADER_ROWS = 4;
            let ws = null, started = false, inFlight = 0;
            const seqs = new Map();
            const connect = () => {
                ws = new WebSocket(cfg.video.socket);
                ws.binaryType = "arraybuffer";
                ws.onmessage = ev => {
                    const b = ev.data;
                    if (!(b instanceof ArrayBuffer) || b.byteLength < 24) return;
                    const v = new DataView(b);
                    if (v.getUint32(0, true) !== 1 || !frame || !frame.contentWindow) return;
                    // The host keeps the app fed (its stream queues them), up to three.
                    if (inFlight >= 3) return;
                    const w = v.getUint32(4, true), h = v.getUint32(8, true), seq = Number(v.getBigUint64(12, true));
                    const n = v.getUint32(20, true);
                    const visemes = new Uint8Array(b, 24, Math.min(n, b.byteLength - 24));
                    const codedH = h + HEADER_ROWS;
                    // The header rows only: the app's frame lays them over a
                    // blank picture it keeps (the camera-less frames are
                    // otherwise all alike), so no frame-sized buffer crosses
                    // between the two pages.
                    const header = new ArrayBuffer(4 * w);
                    const head = new DataView(header, 0, 32);
                    [LAYOUT_ID, 1, HEADER_ROWS, 0, w, h, 2, visemes.length ? 1 : 0].forEach((x, i) => head.setUint32(i * 4, x, true));
                    if (visemes.length) {
                        const meta = new DataView(header, 2 * w, 12);
                        meta.setUint32(0, AUDIO_INFERENCE_RESULT, true);
                        meta.setUint32(4, 12, true);
                        meta.setUint32(8, visemes.length, true);
                        new Uint8Array(header).set(visemes.subarray(0, 2 * w - 12), 2 * w + 12);
                    }
                    const timestamp = Math.round(seq * 1e6 / 15);
                    seqs.set(timestamp, seq);
                    if (seqs.size > 16) seqs.delete(seqs.keys().next().value);
                    inFlight++;
                    setTimeout(() => { if (seqs.has(timestamp)) { seqs.delete(timestamp); inFlight = Math.max(0, inFlight - 1) } }, 2000);
                    frame.contentWindow.postMessage({ ostTexture: "in", streamId, width: w, height: codedH, timestamp, header }, cfg.video.appOrigin, [header]);
                };
                ws.onclose = () => setTimeout(connect, 500);
            };
            return {
                // The app asked for frames (video.mediaStream.registerForVideoFrame).
                register(config) {
                    const model = config && config.audioInferenceModel;
                    ost.event("videoRegistered", JSON.stringify({ format: String((config && config.format) || ""), requireCameraStream: !!(config && config.requireCameraStream),
                        model: model && model.byteLength ? model.byteLength : 0 }));
                    if (!ws) connect();
                    const sendModel = () => {
                        if (ws.readyState !== WebSocket.OPEN) { setTimeout(sendModel, 100); return; }
                        const bytes = model && model.byteLength ? new Uint8Array(model) : new Uint8Array(0);
                        const msg = new Uint8Array(4 + bytes.length);
                        new DataView(msg.buffer).setUint32(0, 2, true);
                        msg.set(bytes, 4);
                        ws.send(msg.buffer);
                    };
                    sendModel();
                    if (!started) { started = true; send("video.startVideoExtensibilityVideoStream", [{ streamId, metadataInTexture: true }]) }
                },
                // A frame the app drew, from its frame's stream.
                drawn(d) {
                    if (!ws || ws.readyState !== WebSocket.OPEN || !(d.data instanceof ArrayBuffer)) return;
                    const seq = seqs.get(d.timestamp);
                    if (seq === undefined) return;
                    seqs.delete(d.timestamp);
                    inFlight = Math.max(0, inFlight - 1);
                    // The frame leaves room for this message's 20-byte head.
                    const v = new DataView(d.data, 0, 20);
                    v.setUint32(0, 1, true); v.setUint32(4, d.width, true); v.setUint32(8, d.height, true); v.setBigUint64(12, BigInt(seq), true);
                    ws.send(d.data);
                }
            };
        })() : null;

        // Load another address in the frame as Teams does for its cached
        // app frames: beforeUnload, then (after readyToUnload) load with
        // the new entity and address; an app that handles neither is
        // simply navigated.
        const relaunch = async (entityId, template) => {
            // Only one of the app's own addresses (TASK-0311/0312): the
            // address can come from the app (settings.setSettings).
            await domainsReady;
            // Filled in with the new entity, then kept only if it's valid.
            const before = ctx.entityId;
            ctx.entityId = entityId || ctx.entityId;
            const contentUrl = appAddress(fill(template || cfg.url), firstOrigin, domains);
            if (!contentUrl) { ctx.entityId = before; ost.log("relaunch refused: not one of the app's addresses"); return; }
            cfg.url = template || cfg.url;
            const go = () => {
                if (handlers.has("load")) send("load", [{ entityId: ctx.entityId, contentUrl }]);
                else frame.src = contentUrl;
            };
            if (handlers.has("beforeUnload")) {
                unloadWaiter = go;
                send("beforeUnload");
                setTimeout(() => { if (unloadWaiter === go) { unloadWaiter = null; go() } }, 5000);
            } else go();
        };
        ost.relaunchRequested.connect((entityId, template) => relaunch(entityId, template));
        // Teams' Save in the tab configuration dialog: `settings.save` with
        // `[{}]`; the page answers settings.save.success (or .failure)
        // after setting its settings (TeamsJS answers for a page that
        // registered no save handler).
        ost.saveRequested.connect(() => send("settings.save", [{}]));
        // A dialog this app opened (tasks.startTask) closed: Teams answers
        // the request with [error, result].
        const tasks = new Map();
        ost.taskFinished.connect((callId, json) => {
            const t = tasks.get(callId);
            if (!t) return;
            tasks.delete(callId);
            let r = {};
            try { r = JSON.parse(json) } catch (e) {}
            respond(t.source, t.from, t.d, [r.error === undefined ? null : r.error, r.result]);
        });
        // A message for the app's frame from Teams (messageForChild,
        // messageForParent between a dialog and its opener).
        ost.frameMessage.connect((func, json) => { let a = []; try { a = JSON.parse(json) } catch (e) {} send(func, a) });
        ost.themeChanged.connect(() => { ctx.theme = ost.theme; if (handlers.has("themeChange")) send("themeChange", [ost.theme]) });
        // The app was hidden (Teams' unloadCachedApp): an app that opted in
        // to caching (load and beforeUnload handlers) is asked to unload,
        // and is kept once it answers readyToUnload ("cached"); OST unloads
        // any other ("notCacheable"), as Teams removes it.
        // (With Teams' current limits from its settings, as JSON.)
        ost.suspendRequested.connect(json => {
            try { const c = JSON.parse(json || "null"); if (c) caching = Object.assign({}, CACHING, c) } catch (e) {}
            if (!handlers.has("load") || !handlers.has("beforeUnload")) { ost.event("notCacheable", "{}"); return; }
            cacheState = "suspending";
            cachedRequests = 0; cachedViolations = 0; cachedSince = 0;
            send("beforeUnload");
        });
        // Teams' audit of its kept apps, at each of its monitor's rounds
        // (appCachingMonitorIntervalMinutes; isAppCachedRequestsUnderCap):
        // a round that finds the app made the allowed number of calls or
        // more counts a violation and starts the count again; the last
        // violation unloads the app. A count older than the window starts
        // again too.
        const audit = round => {
            if (cacheState !== "cached" || round !== auditRound) return;
            if (cachedRequests >= caching.requests) {
                if (cachedViolations >= caching.violations - 1) { cacheState = ""; ost.event("cacheEvict", JSON.stringify({ reason: "requests" })); return; }
                cachedViolations++; cachedRequests = 0; cachedSince = 0;
            } else if (cachedSince && now() - cachedSince >= caching.windowMs) { cachedRequests = 0; cachedSince = 0; }
            setTimeout(() => audit(round), caching.auditMs);
        };
        // The kept app is shown again: Teams posts load with the page's
        // entity and address (the app's own), to the frame's current origin
        // (the app may have moved to another of its valid domains).
        ost.resumeRequested.connect(async () => {
            cacheState = "";
            await domainsReady;
            const contentUrl = appAddress(fill(cfg.url), firstOrigin, domains);
            if (!contentUrl) { ost.event("notCacheable", "{}"); return; }
            send("load", [{ entityId: ctx.entityId, contentUrl }]);
        });
        // A call from the hidden app: only the ones Teams allows then; while
        // it is kept, each one counts (checkAndTrackRequestWhenAppIsCached).
        const hiddenCallAllowed = func => {
            if (cacheState === "cached") {
                if (!cachedSince) cachedSince = now();
                cachedRequests++;
            }
            return caching.allowed.indexOf(func) >= 0;
        };

        const handle = async (d, source, from, nested) => {
            const f = d.func;
            const args = Array.isArray(d.args) ? d.args : [];
            switch (f) {
            case "initialize":
                // A new document in the frame: its handlers start afresh.
                handlers = new Set();
                // (Whether the app is a full-trust one, read with its domains.)
                await domainsReady;
                // Teams offers deeply nested NAA to some apps only (Notes,
                // Storyline: yes; meeting Q&A and Whiteboard: no).
                // Some apps get more capabilities (Copilot: copilot.eligibility
                // and appPerformanceMetrics, measured); full-trust apps get
                // teams.fullTrust.
                respond(source, from, d, [cfg.frameContext, cfg.hostClientType, "2.0.0", JSON.stringify(Object.assign({}, RUNTIME,
                    { canParentManageNAATrustedOrigins: cfg.deepNaa === true, isDeeplyNestedAuthSupported: cfg.deepNaa === true,
                      supports: Object.assign({}, RUNTIME.supports, fullTrust ? FULL_TRUST_SUPPORTS : {}, cfg.supports || {}) }))]);
                ost.event("initialize", JSON.stringify({ version: String(args[0] || "") }));
                return;
            case "getContext":
                respond(source, from, d, [context()]);
                return;
            case "authentication.getUser":
                respond(source, from, d, [true, { loginHint: ctx.loginHint, oid: ctx.userObjectId, tid: ctx.tid, upn: ctx.userPrincipalName, dataResidency: "public" }]);
                return;
            case "registerHandler":
                if (typeof args[0] === "string") {
                    // Meeting and video events a video app listens to (its
                    // name only).
                    if (cfg.video && !handlers.has(args[0]) && /^(meeting|video)\./.test(args[0])) ost.log("listens to " + args[0].slice(0, 80));
                    handlers.add(args[0]);
                    // Whether the app opted in to Teams' app caching.
                    if (args[0] === "load" || args[0] === "beforeUnload")
                        ost.event("caching", JSON.stringify({ load: handlers.has("load"), beforeUnload: handlers.has("beforeUnload") }));
                }
                return;
            case "readyToUnload":
                if (unloadWaiter) { const g = unloadWaiter; unloadWaiter = null; g(); }
                if (cacheState === "suspending") { cacheState = "cached"; ost.event("cached", "{}"); const r = ++auditRound; setTimeout(() => audit(r), caching.auditMs); }
                return;
            case "appInitialization.appLoaded":
                ost.event("appLoaded", "{}");
                return;
            case "appInitialization.success":
                respond(source, from, d, [null]);
                ost.event("success", "{}");
                return;
            case "appInitialization.failure":
            case "appInitialization.expectedFailure":
                respond(source, from, d, [null]);
                ost.event("failure", JSON.stringify({ reason: String((args[0] && args[0].reason) || args[0] || "") }));
                return;
            case "nestedAppAuth.execute": {
                const r = await native("naa", Object.assign({ request: typeof d.data === "string" ? d.data : "", origin: from, requestedTrust: trusted.has(from), nested,
                                                launchDomains }, sites()));
                respond(source, from, d, [null, r]);
                return;
            }
            case "nestedAppAuth.manageNAATrustedOrigins": {
                const req = args[0] || {};
                const list = Array.isArray(req.appOrigins) ? req.appOrigins : [];
                const action = String(req.action || "").trim().toUpperCase();
                // Only an app Teams offers deeply nested NAA to may manage
                // trusted origins (canParentManageNAATrustedOrigins), and
                // only from its own pages. (OST checks the app again.)
                if (cfg.deepNaa !== true || !(await isAppOrigin(from))) {
                    ost.log("manageNAATrustedOrigins refused: " + (cfg.deepNaa !== true ? "not offered to this app" : "not one of the app's pages"));
                    respond(source, from, d, [{ status: "limited", deleted: [] }]);
                    return;
                }
                if (action === "ADD") {
                    let n = 0;
                    for (const o of list) { const x = origin(o); if (x) { trusted.add(x); n++ } }
                    respond(source, from, d, [{ status: n === list.length && n > 0 ? "success" : "limited" }]);
                } else if (action === "DELETE") {
                    const deleted = list.filter(o => trusted.delete(origin(o)));
                    respond(source, from, d, [{ status: deleted.length === list.length ? "success" : "limited", deleted }]);
                }
                return;
            }
            case "authentication.getAuthToken": {
                const opts = args[0] && typeof args[0] === "object" && !Array.isArray(args[0]) ? args[0] : { resources: args[0], claims: args[1], silent: args[2] };
                // The asking page's origin: OST mints only for the app's own
                // pages (TASK-0353).
                const r = JSON.parse(await native("sso", Object.assign({ resources: opts.resources || [], claims: opts.claims || [], silent: !!opts.silent,
                                                                         origin: from, launchDomains }, sites())));
                respond(source, from, d, r.token ? [true, r.token] : [false, r.error || "FailedToGetToken"]);
                return;
            }
            case "settings.setSettings": {
                const s = args[0] || {};
                // The tab's address must be one of the app's own, whether
                // a content page saves it or a configuration page sets up
                // a new tab with it (OST checks it again when it saves).
                await domainsReady;
                if (!appAddress(fill(s.contentUrl), firstOrigin, domains)) {
                    ost.log("setSettings refused: the address is not one of the app's");
                    respond(source, from, d, [false, { errorCode: 4000, message: "Url is invalid" }]);
                    return;
                }
                if (cfg.frameContext === "content") {
                    // A content page setting its tab up (the Notes page once
                    // it has made the channel's section): Teams saves the
                    // tab, answers, then loads the new address.
                    const r = JSON.parse(await native("saveTab", Object.assign({ settings: s }, sites())));
                    respond(source, from, d, r.ok ? [true] : [false, { errorCode: 500, message: r.error || "" }]);
                    if (r.ok) { ost.event("tabSaved", JSON.stringify({ entityId: String(s.entityId || "") })); relaunch(s.entityId, s.contentUrl); }
                } else {
                    cfg.settings = s;
                    respond(source, from, d, [true]);
                    ost.event("settings", JSON.stringify(s));
                }
                return;
            }
            case "settings.getSettings":
                respond(source, from, d, [cfg.settings || cfg.tabSettings || { entityId: ctx.entityId, contentUrl: fill(cfg.url) }]);
                return;
            case "settings.setValidityState":
                ost.event("validity", JSON.stringify({ valid: !!args[0] }));
                return;
            case "executeDeepLink":
                respond(source, from, d, [true]);
                ost.event("openLink", JSON.stringify({ url: String(args[0] || "") }));
                return;
            case "conversations.closeConversation":
                return;
            case "navigateCrossDomain": {
                // pages.navigateCrossDomain: Teams loads the address in the
                // frame when it is on one of the app's valid domains, else
                // answers "Url is invalid" (measured in Teams' code).
                await domainsReady;
                const url = appAddress(fill(String(args[0] || "")), "", domains);
                if (!url) { respond(source, from, d, [false, "Url is invalid"]); return; }
                respond(source, from, d, [true]);
                frame.src = url;
                return;
            }
            case "navigateBack":
                // The page's own back or Close (an Office file's Close):
                // Teams answers, then unloads the page and goes back.
                respond(source, from, d, [true]);
                if (handlers.has("beforeUnload")) send("beforeUnload");
                ost.event("navigateBack", "{}");
                return;
            case "getChatMembers": {
                // In a chat: its members' sign-in names (measured
                // `[{members: [{upn}, …]}]`).
                if (!ctx.chatId) return;
                // (OST answers the app's own pages only: it checks the
                // asking origin.)
                const r = JSON.parse(await native("chatMembers", Object.assign({ origin: from, launchDomains }, sites())));
                respond(source, from, d, [{ members: (r.upns || []).map(u => ({ upn: u })) }]);
                return;
            }
            case "getUserJoinedTeams": {
                // teams.fullTrust.joinedTeams (Shifts): your teams, for
                // full-trust and Microsoft's own apps only (OST checks it
                // again).
                await domainsReady;
                if (!fullTrust) {
                    ost.log("getUserJoinedTeams refused: not a full-trust app");
                    respond(source, from, d, [{ userJoinedTeams: [] }]);
                    return;
                }
                const r = JSON.parse(await native("joinedTeams", Object.assign({ origin: from, launchDomains }, sites())));
                respond(source, from, d, [r]);
                return;
            }
            case "stageView.open":
                // A page opening itself in a stage view, as a pop-out
                // window (Outlook's event form's Open in new window):
                // {appId, contentUrl, threadId, title, websiteUrl, openMode}.
                ost.event("stageViewOpen", JSON.stringify(args[0] || {}));
                respond(source, from, d, [null]);
                return;
            case "stageView.self.close":
                // A stage view page closing itself (Outlook's event form
                // after Save or Discard): the host closes it.
                ost.event("stageViewClose", "{}");
                respond(source, from, d, [null]);
                return;
            case "getConfigSetting":
                // teams.fullTrust.getConfigSetting (Outlook's hosted
                // calendar): Teams answers its full-trust apps' feature
                // flag of that name, or "" when it has none.
                ost.log("getConfigSetting " + String((d.args || [])[0]).slice(0, 80));
                respond(source, from, d, [""]);
                return;
            case "copilot.eligibility.getEligibilityInfo":
                // Teams' answer for the signed-in user (measured for the
                // Workflows dialog).
                respond(source, from, d, [{ cohort: "bcais", ageGroup: null, isCopilotEnabledRegion: true, isCopilotEligible: ctx.userLicenseType === "Copilot",
                    isOptedOutByAdmin: false, userClassification: { persona: "other" }, featureSet: { uxFeatures: [], serverFeatures: [] },
                    settings: { conversationSettings: { isOptionalConnectedExperiencesEnabled: null } } }]);
                return;
            case "settings.save.success":
                ost.event("saveSuccess", JSON.stringify(cfg.settings || {}));
                return;
            case "settings.save.failure":
                ost.event("saveFailure", JSON.stringify({ reason: String(args[0] || "") }));
                return;
            case "tasks.startTask": {
                // A dialog (dialog.url.open / tasks.startTask): Teams shows
                // it and answers when it closes.
                const info = args[0] && typeof args[0] === "object" ? args[0] : {};
                // A page dialog's address must be on the app's valid
                // domains, as Teams requires ("The URL's domain must be in
                // the app's validDomains array"; the tab's own origin
                // doesn't count, Q25): the dialog's page is answered as the
                // app.
                if (info.url !== undefined && info.url !== null && info.url !== "") {
                    await domainsReady;
                    if (!appAddress(fill(info.url), "", domains)) {
                        ost.log("startTask refused: the dialog's address is not one of the app's");
                        respond(source, from, d, [{ errorCode: 4000, message: "Url is invalid" }, null]);
                        return;
                    }
                }
                const callId = cfg.hostId + ":task:" + (++seq);
                tasks.set(callId, { source, from, d });
                ost.event("startTask", JSON.stringify({ callId, taskInfo: info }));
                return;
            }
            case "tasks.completeTask":
                // From a dialog's own page: its result (dialog.url.submit).
                ost.event("completeTask", JSON.stringify({ result: args[0] === undefined ? null : args[0] }));
                return;
            case "tasks.updateTask":
                ost.event("updateTask", JSON.stringify({ taskInfo: args[0] || {} }));
                return;
            case "messageForParent":
                ost.event("messageForParent", JSON.stringify({ message: args[0] === undefined ? null : args[0] }));
                return;
            case "messageForChild":
                ost.event("messageForChild", JSON.stringify({ message: args[0] === undefined ? null : args[0] }));
                return;
            case "loadingCallback":
                // Meeting Whiteboard: whether the board loaded (Teams logs
                // it and answers).
                respond(source, from, d, []);
                ost.event("loading", JSON.stringify({ success: args[0] === true, error: typeof args[1] === "string" ? args[1].slice(0, 200) : "" }));
                return;
            case "changeWhiteboardUrl": {
                // Meeting Whiteboard reports the meeting's board: Teams
                // keeps it for the meeting (without the board's proof
                // token) and answers.
                respond(source, from, d, []);
                const url = typeof args[0] === "string" ? args[0] : "";
                // A shared board (Teams' whiteboard renderer): the call
                // window sends it to the session (its address may hold a
                // proof token: never logged).
                if (url) ost.event("whiteboardUrl", JSON.stringify({ url, passThrough: args[1] === undefined ? null : args[1] }));
                if (cfg.meetingBoard && url) {
                    const r = JSON.parse(await native("saveBoard", { url, organizer: cfg.meetingBoard.organizer || "", message: cfg.meetingBoard.message || "" }));
                    ost.event("boardSaved", JSON.stringify({ ok: !!r.ok }));
                }
                return;
            }
            // The device store's checkout (Teams' Client Store app):
            // TeamsJS marketplace on the store's local cart. Teams answers
            // [error, cart] (sendAndHandleSdkError); changes go back to the
            // Store, which keeps the cart.
            case "marketplace.getCart":
                if (!cfg.cart) { respond(source, from, d, [{ errorCode: 100 }]); return; }
                respond(source, from, d, [null, cfg.cart]);
                return;
            case "marketplace.addOrUpdateCartItems":
            case "marketplace.removeCartItems":
            case "marketplace.updateCartStatus": {
                if (!cfg.cart) { respond(source, from, d, [{ errorCode: 100 }]); return; }
                const q = args[0] || {};
                const items = cfg.cart.cartItems || [];
                if (f === "marketplace.addOrUpdateCartItems") {
                    for (const it of (q.cartItems || [])) {
                        const i = items.findIndex(x => x.id === it.id);
                        if (i >= 0) items[i] = Object.assign({}, items[i], it); else items.push(it);
                    }
                } else if (f === "marketplace.removeCartItems") {
                    cfg.cart.cartItems = items.filter(x => (q.cartItemIds || []).indexOf(x.id) < 0);
                } else {
                    cfg.cart.cartInfo.status = String(q.cartStatus || cfg.cart.cartInfo.status);
                }
                if (f !== "marketplace.removeCartItems") cfg.cart.cartItems = items;
                cfg.cart.cartInfo.updatedAt = new Date().toISOString();
                respond(source, from, d, [null, cfg.cart]);
                ost.event("cart", JSON.stringify(cfg.cart));
                return;
            }
            case "getExtensibleAppContext":
                // Excel Live: Teams answers with the session's
                // extensibleAppContext (and a correlation id) as JSON.
                respond(source, from, d, [cfg.extensibleAppContext || "{}"]);
                return;
            case "startClickThroughMode":
            case "stopClickThroughMode":
                // Annotate: Whiteboard's toolbar alone keeps the pointer
                // (Teams' window shrinks to it), or the whole board again.
                respond(source, from, d, []);
                ost.event(f, JSON.stringify({ toolbar: args[0] && typeof args[0] === "object" ? args[0] : null }));
                return;
            case "saveAnnotation":
                // Teams answers with a still of the shared screen; OST has
                // none to give (Whiteboard then saves the ink alone).
                respond(source, from, d, []);
                ost.event("saveAnnotation", "{}");
                return;
            case "readyForUrl":
                // Meeting Whiteboard's custom message: Teams answers, then
                // passes the meeting's board content (none yet).
                respond(source, from, d, []);
                if (handlers.has("updateBoardContentFromTeams")) send("updateBoardContentFromTeams", ["[]", ""]);
                ost.event("readyForUrl", "{}");
                return;
            case "webStorage.isWebStorageClearedOnUserLogOut":
                // Whether signing out clears the app's web storage. Teams
                // answers true on desktop (its sdkHostType "Desktop"; false
                // on the web), and OST clears a profile's web storage at
                // sign-out too. The Loop app waits for this answer before
                // it draws anything (TASK-0551): TeamsJS never times out.
                respond(source, from, d, [true]);
                return;
            case "shortcutRelay.getHostShortcuts":
                // Teams' own keyboard shortcuts, which the app passes up.
                respond(source, from, d, [{ shortcuts: Array.isArray(cfg.shortcuts) ? cfg.shortcuts : HOST_SHORTCUTS, overridableShortcuts: [] }]);
                return;
            case "ChatReady":
            case "appLoadedFromCache":
                // The Microsoft 365 Copilot app is ready for its context
                // (Teams' bizChat custom message service answers with
                // nothing, then posts contextualChatChanged and
                // updateCapabilities: the page does, on this event).
                respond(source, from, d, []);
                ost.event("ChatReady", "{}");
                return;
            case "video.mediaStream.registerForVideoFrame":
                if (video) video.register(args[0]);
                return;
            case "video.registerForVideoEffect":
                ost.event("videoEffectRegistered", "{}");
                return;
            case "video.personalizedEffectsChanged":
                // The app's own effects (Avatars: your avatars and their
                // backgrounds), as Teams lists them.
                ost.event("personalizedEffects", JSON.stringify(Array.isArray(args[0]) ? args[0] : []));
                return;
            case "video.videoEffectChanged":
                // The effect chosen in the app's own page (Avatars' side
                // panel): [changeType, effectId, effectParameter].
                ost.event("videoEffectChanged", JSON.stringify(args));
                return;
            case "video.videoEffectReadiness":
                ost.event("videoEffectReadiness", JSON.stringify(args.map(a => typeof a === "string" ? a.slice(0, 200) : a)));
                return;
            case "video.notifyError":
                ost.log("video app error " + String(args[1] || "") + ": " + String(args[0] || "").slice(0, 200));
                return;
            case "video.setFrameProcessTimeLimit":
            case "video.performance.performanceDataGenerated":
            case "video.performance.firstFrameProcessed":
            case "video.performance.textureStreamAcquired":
                if (f === "video.performance.firstFrameProcessed") ost.event("firstFrameProcessed", "{}");
                return;
            default:
                // Not answered, as Teams leaves what it doesn't handle; the
                // name only, never the arguments.
                ost.log("unhandled " + String(f).slice(0, 80));
            }
        };

        // When the app's frame last printed (OST's print hook).
        let lastPrint = -Infinity;
        addEventListener("message", e => {
            const d = e.data;
            // A frame a video app drew (from its frame's texture stream),
            // or its log line: from the app's frame, on the app's own origin
            // (the one its "in" frames go to), never a page it navigated to.
            const fromVideoApp = video && frame && e.source === frame.contentWindow && e.origin === cfg.video.appOrigin;
            if (fromVideoApp && d && d.ostTexture === "out") { video.drawn(d); return; }
            if (fromVideoApp && d && d.ostTexture === "log") { ost.log("app: " + String(d.text || "").slice(0, 300)); return; }            if (!d || typeof d !== "object" || !frame) return;
            const fromFrame = e.source === frame.contentWindow;
            // The test harness's page guard asks about a change to an
            // existing event (harness_web_guard.js, TASK-0844): from the
            // app's frame or a frame in it only, passed to OST's check, and
            // its signed answer posted back to the asking frame. Nothing
            // else is done with it. Only when OST says the guard is on (a
            // test-harness build's harness run); otherwise the message is
            // an unknown one, unanswered.
            if (cfg.harnessGuard === true && d.ostHarnessCheck && typeof d.ostHarnessCheck === "object") {
                let inApp = fromFrame;
                if (!inApp) { try { inApp = !!e.source && e.source !== window && e.source.top === window } catch (x) { inApp = false } }
                const q = d.ostHarnessCheck, src = e.source;
                if (!inApp || typeof q.id !== "string" || !/^[0-9a-f]{32}$/.test(q.id)) return;
                const str = v => typeof v === "string" ? v : "";
                native("harnessCheck", { id: q.id, method: str(q.method), url: str(q.url), action: str(q.action), postData: str(q.postData), body: str(q.body) }).then(json => {
                    let a = {};
                    try { a = JSON.parse(json) } catch (x) {}
                    if (a.id !== q.id) return;
                    try { src.postMessage({ ostHarnessAnswer: { id: a.id, ok: a.ok === true, sig: String(a.sig || "") } }, "*") } catch (x) {}
                });
                return;
            }
            // A print from the app's frame or a frame in it (OST's print
            // hook): its document, for the host to print. Only from a page
            // of the app's own (its origin or valid domains), a few seconds
            // apart, and under the sending page's own origin: the printed
            // document's address can't be another site's.
            if (typeof d.ostPrint === "string") {
                let inApp = fromFrame;
                if (!inApp) { try { inApp = !!e.source && e.source !== window && e.source.top === window } catch (x) { inApp = false } }
                const from = origin(e.origin);
                if (!inApp || !from.startsWith("https://") || d.ostPrint.length > PRINT_MAX_CHARS) return;
                const html = d.ostPrint, asked = String(d.base || "");
                isAppOrigin(from).then(ok => {
                    if (!ok) { ost.log("print refused: from a page outside the app's domains"); return; }
                    const t = now();
                    if (t - lastPrint < PRINT_GAP_MS) { ost.log("print refused: too soon after the last one"); return; }
                    lastPrint = t;
                    const base = asked.startsWith("https://") && origin(asked) === from ? asked : from + "/";
                    ost.event("printHtml", JSON.stringify({ html, base }));
                });
                return;
            }
            if (typeof d.func !== "string") return;
            let nested = false;
            if (!fromFrame) { try { nested = !!e.source && e.source !== window && e.source.top === window } catch (x) { nested = false } }
            if (!fromFrame && !nested) return;
            if (nested && (cfg.deepNaa !== true || !NESTED_FUNCS.has(d.func))) return;
            const from = origin(e.origin);
            if (!from.startsWith("https://")) return;
            // Frames nested in the app may only do NAA, whose broker checks
            // their origin itself; the frame's own document must be the
            // app's (Teams' onMessageReceived), or it gets no answer.
            // (While the app is hidden, only what Teams allows then.)
            const deliver = (source, isNested) => {
                if (cacheState && !hiddenCallAllowed(d.func)) { ost.log("ignored " + String(d.func).slice(0, 80) + " while the app is hidden"); return; }
                handle(d, source, from, isNested);
            };
            if (nested) { deliver(e.source, true); return; }
            const source = e.source;
            appOrigin(from).then(ok => {
                if (ok) deliver(source, false);
                else ost.log("ignored " + String(d.func).slice(0, 80) + " from a page outside the app's domains");
            });
        });

        // The app's frame, as Teams' hwc-iframe.
        frame = document.createElement("iframe");
        frame.id = "cacheable-iframe:" + cfg.appId;
        frame.setAttribute("data-tid", "hwc-iframe");
        frame.name = "embedded-page-container";
        frame.title = cfg.title || "";
        frame.setAttribute("sandbox", "allow-storage-access-by-user-activation allow-scripts allow-same-origin allow-top-navigation-to-custom-protocols allow-forms allow-popups allow-popups-to-escape-sandbox allow-pointer-lock allow-modals allow-downloads");
        frame.setAttribute("allow", cfg.allow || "clipboard-write *; media-playback-while-not-visible 'none'; local-network-access *; camera *; microphone *; encrypted-media *; speaker-selection *;");
        frame.setAttribute("allowfullscreen", "true");
        frame.setAttribute("data-appid", cfg.appId);
        frame.setAttribute("data-sessionid", ctx.appSessionId || "");
        frame.style.cssText = "border: 0px; width: 100%; height: 100%; visibility: visible;";
        // The address OST hands the host (the app's definition), https only.
        const first = appAddress(fill(cfg.url), origin(fill(cfg.url)), []);
        if (!first) { ost.event("failure", JSON.stringify({ reason: "address" })); return; }
        firstOrigin = origin(first);
        current = firstOrigin;
        // A dialog's page (a bot's or a message extension's task module, or
        // one a tab opened) loads only from the app's valid domains, or a
        // Microsoft-owned launch's own, as Teams requires (Q25, TASK-0572).
        // So does a tab's or a stage view's page (`validFirst`): Teams frames
        // an app's address only once it is valid for the app
        // (tryFormatAndGetValidUrl: the definition's validDomains and its
        // tabs' hosts), else "Url is invalid" and no frame (TASK-0574).
        if (cfg.frameContext === "task" || cfg.validFirst === true) {
            await domainsReady;
            if (!appAddress(first, "", domains)) {
                ost.log((cfg.frameContext === "task" ? "dialog" : "page") + " refused: its address is not on the app's valid domains");
                firstOrigin = current = "";
                ost.event("failure", JSON.stringify({ reason: "address" }));
                return;
            }
        }
        if (!cfg.ssr) {
            frame.src = first;
            document.body.appendChild(frame);
            ost.event("framed", JSON.stringify({ origin: origin(frame.src) }));
            return;
        }
        // A server-rendered app (Copilot, measured 2026-11-16): Teams names
        // the frame, then posts a form into it with the app's token, its
        // host context and a correlation id (Teams' submitSSRForm).
        const uuid = () => "xxxxxxxx-xxxx-4xxx-yxxx-xxxxxxxxxxxx".replace(/[xy]/g, c => { const r = Math.random() * 16 | 0; return (c === "x" ? r : (r & 3 | 8)).toString(16) });
        frame.name = "embedded-page-container_" + uuid();
        document.body.appendChild(frame);
        const action = first;
        native("ssrToken", Object.assign({ origin: origin(action) }, sites())).then(json => {
            let r = {};
            try { r = JSON.parse(json) } catch (e) {}
            if (!r.token) { ost.event("failure", JSON.stringify({ reason: "ssrToken" })); return; }
            const form = document.createElement("form");
            form.setAttribute("method", "post");
            form.setAttribute("target", frame.name);
            form.setAttribute("style", "display: none");
            const field = (name, value) => { if (!value) return; const i = document.createElement("input"); i.type = "hidden"; i.name = name; i.value = value; form.appendChild(i); };
            field("cv-id", uuid());
            field("Authorization", r.token);
            field("hostContext", JSON.stringify({ clientPlatform: cfg.hostClientType, hostName: ctx.hostName || "TeamsModern", locale: ctx.locale, theme: ctx.theme,
                appSessionId: ctx.appSessionId, userClickTime: ctx.userClickTime, hostSessionId: ctx.sessionId, subPageId: ctx.subEntityId }));
            document.body.appendChild(form);
            form.action = action;
            form.submit();
            form.remove();
            ost.event("framed", JSON.stringify({ origin: origin(action), ssr: true }));
        });
    });
})();
