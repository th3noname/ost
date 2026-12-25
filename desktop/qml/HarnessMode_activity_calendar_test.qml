// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: --activity-calendar-test
//
// A test-harness mode (TASK-0866), moved out of HarnessTimers.qml. Only
// test-harness builds have it (desktop/build.rs). HarnessTimers.qml makes
// it when the run has one of the flags above ("always": in every harness
// run), in its own context: harness.<name>, HarnessTimers.qml's ids and
// Main.qml's (window, backend, ...) are in scope here as they were there.
// tools/harness/harness_modes.py check keeps that line in step with the
// blocks' own running conditions.

import QtQuick
// The names this file reads unqualified are HarnessTimers.qml's and
// Main.qml's (its context), which the linter can't see from here:
// qmllint disable unqualified
QtObject {
    property list<QtObject> timers: [

    // --activity-calendar-test=<dir>: Activity's menu, filter and a missed
    // call, then the calendar's scroll, pane (collapsed, two months, Show
    // all) and a peek card (--peek=<subject>); --add-calendar opens
    // Outlook's Add calendar and keeps it. Captures in <dir>, state on the
    // log as T367.
    Timer {
        id: t367
        readonly property var args: Qt.application.arguments
        readonly property string dir: (args.find(a => a.startsWith("--activity-calendar-test=")) || "").slice(25)
        // (TASK-0936: run in the notes' Loop page, as teams_loopframe_dump.js
        // in Teams' calendar card: colour tokens, backgrounds, where "Agenda"
        // is and in what font, the fonts the page has; no other text.)
        readonly property string loopFrameDump: "(() => {\nconst want = /^--(colorNeutralBackground[0-9]|colorNeutralBackground1Hover|colorNeutralForeground[0-9]|colorBrandForeground1|backgroundCanvas|colorSubtleBackground|colorTransparentBackground|ms-themeColor(BodyBackground|BodyText|BodySubtext|HeadingText|DisabledBackground|PaletteWhite|PaletteNeutralPrimary|Link|InputPlaceholderText))$/;\nconst out = { frames: [] };\nconst walk = (doc, ox, oy, depth) => {\n  if (!doc || !doc.documentElement || depth > 4) return;\n  const f = { depth, page: (doc.location.pathname.split('/').pop() || doc.location.protocol).slice(0, 40) };\n  const root = getComputedStyle(doc.documentElement);\n  f.htmlBg = root.backgroundColor; f.bodyBg = doc.body ? getComputedStyle(doc.body).backgroundColor : '';\n  const vars = {};\n  const take = n => { if (want.test(n) && !(n in vars)) vars[n] = root.getPropertyValue(n).trim() };\n  for (const el of [doc.documentElement, doc.body]) if (el) for (let i = 0; i < el.style.length; i++) take(el.style[i]);\n  try { for (const sh of doc.styleSheets) for (const r of sh.cssRules || []) if (r.style) for (let i = 0; i < r.style.length; i++) take(r.style[i]) } catch (e) {}\n  f.vars = vars;\n  const tw = doc.createTreeWalker(doc.body || doc.documentElement, NodeFilter.SHOW_TEXT); let n;\n  while ((n = tw.nextNode())) if (n.nodeValue.trim() === 'Agenda') {\n    const el = n.parentElement, r = el.getBoundingClientRect(), s = getComputedStyle(el);\n    f.agenda = { rect: [ox + r.x, oy + r.y, r.width, r.height].map(v => Math.round(v * 10) / 10), font: s.fontFamily.slice(0, 160) + ' | ' + s.fontSize + ' ' + s.fontWeight + ' ' + s.lineHeight, color: s.color };\n    const bgs = [];\n    for (let a = el; a && bgs.length < 14; a = a.parentElement) {\n      const c = getComputedStyle(a), b = a.getBoundingClientRect();\n      if (c.backgroundColor !== 'rgba(0, 0, 0, 0)' || c.paddingLeft !== '0px' || c.paddingTop !== '0px' || c.marginLeft !== '0px')\n        bgs.push([a.tagName.toLowerCase(), c.backgroundColor, Math.round(ox + b.x), Math.round(oy + b.y), Math.round(b.width), 'p ' + c.paddingLeft + ' ' + c.paddingTop, 'm ' + c.marginLeft + ' ' + c.marginTop, 't ' + ['--colorNeutralBackground1', '--colorNeutralBackground2', '--colorNeutralBackground3', '--backgroundCanvas', '--scriptor-canvasLeftMargin'].map(n => c.getPropertyValue(n).trim()).join('/'), 'c ' + String(typeof a.className === 'string' ? a.className : '').slice(0, 80)].join(' '));\n    }\n    f.chain = bgs; break;\n  }\n  // (Fixed strings in 14px \"Segoe UI\": Latin, Chinese, Arabic, emoji;\n  // their widths, for the web font's before and after, TASK-0975.)\n  if (doc.body) { f.widths = ['Agenda and follow-up tasks for the meeting', '\\u4f1a\\u8bae\\u8bae\\u7a0b\\u548c\\u540e\\u7eed\\u4efb\\u52a1', '\\u062c\\u062f\\u0648\\u0644 \\u0627\\u0644\\u0623\\u0639\\u0645\\u0627\\u0644', '\\ud83d\\ude00\\ud83d\\udc4d\\ud83c\\udf89'].map(t => { const s = doc.createElement('span'); s.style.cssText = 'position:absolute;visibility:hidden;white-space:nowrap;font:400 14px \"Segoe UI\"'; s.textContent = t; doc.body.appendChild(s); const w = Math.round(s.getBoundingClientRect().width * 10) / 10; s.remove(); return w }) }\n  f.fonts = []; try { doc.fonts.forEach(ff => { if (f.fonts.length < 24) f.fonts.push(ff.family + ' ' + ff.weight + ' ' + ff.status) }) } catch (e) {}\n  const faces = []; try { for (const sh of doc.styleSheets) for (const r of sh.cssRules || []) if (r.type === 5 && faces.length < 24) faces.push(r.style.getPropertyValue('font-family') + ' ' + (r.style.getPropertyValue('font-weight') || '') + ' ' + (r.style.getPropertyValue('src') || '').slice(0, 100)) } catch (e) {}\n  f.fontFaces = faces;\n  out.frames.push(f);\n  for (const fr of doc.querySelectorAll('iframe')) { let c = null; try { c = fr.contentDocument } catch (e) {} const r = fr.getBoundingClientRect(); walk(c, ox + r.x, oy + r.y, depth + 1) }\n};\nwalk(document, 0, 0, 0);\nreturn JSON.stringify(out);\n})()"
        // (TASK-0975: fixed Latin, Chinese, Arabic and emoji strings shown
        // in the notes' page in 14px "Segoe UI" for a picture; run again,
        // removed.)
        readonly property string glyphsShow: "(() => {\n  // TASK-0975: the same strings shown at the page's top left, for a picture\n  // (Latin, Chinese, Arabic, emoji in 14px \"Segoe UI\"); removed after.\n  const old = document.getElementById('ost-glyphs'); if (old) { old.remove(); return 'removed' }\n  const d = document.createElement('div'); d.id = 'ost-glyphs';\n  d.style.cssText = 'position:fixed;left:8px;top:8px;z-index:2147483647;background:#fff;color:#000;font:400 14px \"Segoe UI\";line-height:22px;padding:4px 8px;border:1px solid #000';\n  for (const t of ['Agenda and follow-up tasks for the meeting', '\\u4f1a\\u8bae\\u8bae\\u7a0b\\u548c\\u540e\\u7eed\\u4efb\\u52a1', '\\u062c\\u062f\\u0648\\u0644 \\u0627\\u0644\\u0623\\u0639\\u0645\\u0627\\u0644', '\\ud83d\\ude00\\ud83d\\udc4d\\ud83c\\udf89']) { const r = document.createElement('div'); r.textContent = t; d.appendChild(r) }\n  document.body.appendChild(d);\n  return 'shown ' + JSON.stringify(d.getBoundingClientRect())\n})()\n"
        running: dir.length > 0 && backend.signedIn && chatBackend.activityJson.length > 2
        interval: 2500
        repeat: true
        property int step: 0
        property int waited: 0
        function shot(name) { window.contentItem.grabToImage(g => g.saveToFile(dir + "/" + name + ".png")) }
        function arg(n) { const a = args.find(x => x.startsWith("--" + n + "=")); return a ? a.slice(n.length + 3) : "" }
        onTriggered: {
            const items = JSON.parse(chatBackend.activityJson)
            const missed = items.find(i => i.kind === "missedCall")
            const only = arg("t367-only")
            if (only === "calendar" && step < 10) step = 10
            // (a capture lands a frame later: each state gets a step of its own)
            if (step === 0) { rail.current = "activity"; activityView.selectedId = ""; activityView.selectedKind = "" }
            else if (step === 1) { activityView.menuForTest().open(); console.warn("T367 menu", JSON.stringify(activityView.menuForTest().items)) }
            else if (step === 2) shot("act-menu")
            else if (step === 3) { activityView.menuForTest().close(); activityView.toggleFilter() }
            else if (step === 4) shot("act-filter-empty")
            else if (step === 5) activityView.filterFieldForTest().text = arg("filter") || "test 3"
            else if (step === 6) { shot("act-filter"); console.warn("T367 filter", activityView.nameFilter, "shown", activityView.shown.length, "of", items.length) }
            else if (step === 7) { activityView.toggleFilter(); if (missed) activityView.openItem(missed); console.warn("T367 missed", !!missed, missed ? missed.title : "") }
            else if (step === 8) { console.warn("T367 calls", window.activityCalls, needCalls().visible, needCalls().filter, needCalls().inActivity, "conversation", conversation.visible); shot("act-missed") }
            else if (step === 9) { if (needCalls().calls.length === 0 && waited++ < 12) return; console.warn("T367 calls rows", needCalls().calls.length, needCalls().shown.length); shot("act-missed-later") }
            else if (step === 10) { rail.current = "calendar" }
            else if (step === 11) { console.warn("T367 scroll", JSON.stringify(needCalendar().gridScrollForTest()), new Date().toTimeString()); shot("cal-open") }
            else if (step === 12) needCalendar().monthOpen = false
            else if (step === 13) shot("cal-collapsed")
            else if (step === 14) { needCalendar().monthOpen = true; needCalendar().miniMonths = 2 }
            else if (step === 15) shot("cal-two")
            else if (step === 16) { needCalendar().miniMonths = 1; needCalendar().showAllCalendars = true }
            else if (step === 17) { shot("cal-all"); console.warn("T367 groups", JSON.stringify(needCalendar().paneGroups.map(g => [g.kind, g.name, g.calendars.map(c => c.name)]))) }
            else if (step === 18) needCalendar().shift(1)
            else if (step === 19) { console.warn("T367 next week scroll", JSON.stringify(needCalendar().gridScrollForTest())); shot("cal-next") }
            else if (step === 20) needCalendar().shift(-1)
            else if (step === 21) { const p = arg("peek"); console.warn("T367 peek", p, needCalendar().cardForTest(p)) }
            else if (step === 22) shot("cal-peek")
            else if (step === 23) { needCalendar().detailsForTest.close(); if (args.indexOf("--add-calendar") >= 0) needCalendar().openAddCalendar() }
            else if (step === 30) { shot("cal-add"); if (args.indexOf("--add-calendar") < 0) Qt.quit() }
            else if (step > 30 && args.indexOf("--add-calendar") >= 0) { if (step % 4 === 0) { console.warn("T367 calendars", JSON.stringify(needCalendar().calendarList.map(c => c.name + "|" + c.section_kind))); shot("cal-add-" + step) } }
            step++
        }
    },

    // --activity-calendar-test with --shots=<dir>: a Calendar item opens
    // its meeting's page beside the feed, as Teams shows it (TASK-0635).
    // The newest Calendar item (ACTCAL open: the pane shown, the page in
    // it, its subject; actcal-pane png; an invitation's RSVP popover,
    // ACTCAL rsvp, actcal-rsvp png; with --activity-calendar-answer=<answer>
    // that answer pressed, ACTCAL rsvp answered; an invitation's details,
    // Hide meeting info then Show meeting info, ACTCAL meeting info,
    // actcal-folded png; with --activity-calendar-notes, Add an agenda
    // pressed and the notes followed until committed, or with
    // --activity-calendar-notes-view the notes it has, then their card
    // pictured, ACTCAL notes, actcal-notes and actcal-notes2 png, then
    // with the keyboard in its page and out again, actcal-notes-focus and
    // actcal-notes-unfocus png; --activity-calendar-notes-hold=<s> then
    // holds the card in view, TASK-0936), the next one, a chat's item (the
    // page leaves), the first again, then the page's Close (Escape's path:
    // the page leaves, the feed stays). Items it opened that were unread
    // are made unread again; nothing else changes.
    Connections {
        enabled: Qt.application.arguments.indexOf("--activity-calendar-test") >= 0
        target: backend
        function onCallNotesReply(id, json) { if (id.indexOf("actcalclean") === 0) console.warn("ACTCAL notes cleanup", id, json) }
    },
    Timer {
        running: Qt.application.arguments.indexOf("--activity-calendar-test") >= 0 && backend.signedIn && chatBackend.activityJson.length > 2
        interval: 2500; repeat: true
        property int step: 0
        property var cal: []
        property var unread: []
        property int notesWait: 0
        property real notesT0: 0
        property int notesHalf: 0
        property string notesSeen: ""
        property bool notesViewArg: Qt.application.arguments.indexOf("--activity-calendar-notes-view") >= 0
        property bool notesArg: Qt.application.arguments.indexOf("--activity-calendar-notes") >= 0
        // --activity-calendar-notes-hold=<s>: after the notes' pictures, the
        // card back in view and held there for <s> seconds (at most 900)
        // before the run goes on, so a debugger on the page can read it.
        readonly property int notesHold: Math.min(900, Number((Qt.application.arguments.find(a => a.startsWith("--activity-calendar-notes-hold=")) || "").slice(31)) || 0)
        property real notesHoldEnd: 0
        // --activity-calendar-notes-cleanup=<"OST TEST …">: only the
        // cleanup of the notes pages a test made (yours, in your Meetings
        // folder, by name), then the same again as the read-back.
        readonly property string notesCleanup: (Qt.application.arguments.find(a => a.startsWith("--activity-calendar-notes-cleanup=")) || "").slice(34)
        onTriggered: {
            const st = step++
            if (notesCleanup) {
                if (st === 0) backend.callNotesRequest("cleanup", "actcalclean1", JSON.stringify({ prefix: notesCleanup }))
                else if (st === 4) backend.callNotesRequest("cleanup", "actcalclean2", JSON.stringify({ prefix: notesCleanup }))
                else if (st === 8) { console.warn("ACTCAL done"); Qt.quit() }
                return
            }
            const dir = ((Qt.application.arguments.find(a => a.startsWith("--shots=")) || "--shots=/tmp/shell").slice(8)) + "/"
            const shot = n => window.contentItem.grabToImage(r => r.saveToFile(dir + "actcal-" + n + ".png"))
            const log = (...a) => console.warn("ACTCAL", ...a.map(x => typeof x === "string" ? x : JSON.stringify(x)))
            const pane = () => {
                var c = window.calendarView, f = c ? c.form : null
                return { shown: activityMeetingPane.visible, hosting: activityMeetingPane.hosting, missing: c ? c.hostedMissing : false,
                         subject: f && activityMeetingPane.hosting ? f.event.subject || "" : "", formVisible: !!f && f.visible,
                         banner: !!f && activityMeetingPane.hosting && f.timeChanged, agenda: !!f && activityMeetingPane.hosting ? f.agendaForTest : "",
                         feed: activityView.visible, conversation: conversation.visible, paneX: activityMeetingPane.x, feedRight: activityView.x + activityView.width,
                         calendarWeek: c ? c.iso(c.start) : "", calendarFormOpen: c ? c.formOpen : false }
            }
            const open = it => { if (!it) return; if (it.unread && unread.indexOf(it.id) < 0) unread.push(it.id); activityView.openItem(it) }
            if (st === 0) { rail.current = "activity"; return }
            if (st === 1) {
                cal = activityView.items.filter(i => !!window.activityMeetingOf(i))
                log("calendar items", cal.length, cal.slice(0, 4).map(i => [i.title, i.preview, window.activityMeetingOf(i)]))
                // (What the service sent with each: an update's old time,
                // TASK-0863's banner.)
                cal.slice(0, 4).forEach(i => log("calendar item data", i.activity_subtype || "", i.template_params || null, i.location || null))
                // (The whole activityContext, and the link's query keys.)
                cal.slice(0, 2).forEach(i => log("calendar item context", i.activity_subtype || "", i.activity_context || null,
                    String(i.link || "").replace(/^[^?]*\??/, "").split("&").map(kv => kv.split("=")[0]).filter(k => k)))
                // (An update's link: its orderBy and context values, decoded.)
                cal.filter(i => i.activity_subtype === "privateMeetingUpdated").slice(0, 2).forEach(i => {
                    var q = {}
                    String(i.link || "").replace(/^[^?]*\??/, "").split("&").forEach(kv => {
                        var k = kv.split("=")[0], v = kv.slice(k.length + 1)
                        if (k === "context" || k === "orderBy") { try { q[k] = decodeURIComponent(v.replace(/\+/g, " ")) } catch (e) { q[k] = v } }
                    })
                    log("calendar update link", i.preview || "", q)
                })
                if (cal.length) {
                    const l = /^https:\/\/([^/?#]+)(\/[^?#]*)/.exec(cal[0].link || "")
                    log("link", l ? l[1] + l[2] : "", "eventId", /[?&]eventId=/.test(cal[0].link || ""))
                }
                log("auto", activityView.selectedId === (activityView.shown[0] || {}).id, pane())
                // (Being added to a private channel: its thread's type and place.)
                activityView.items.filter(i => i.kind === "addedToTeam").slice(0, 3).forEach(i => log("added", i.title, i.thread_type, i.thread_id.slice(-24), i.context, i.channel))
                if (!cal.length) { log("done"); Qt.quit(); return }
                open(cal[0])
                return
            }
            if (st === 4) {
                log("open", cal[0].preview, pane()); shot("pane")
                // (An invitation: Teams' RSVP ▾ and its popover.)
                const f = window.calendarView ? window.calendarView.form : null
                if (f && activityMeetingPane.hosting) log("rsvp", f.rsvpForTest(true))
                return
            }
            if (st === 5) { if (activityMeetingPane.hosting) shot("rsvp"); return }
            if (st === 6) {
                const f = window.calendarView ? window.calendarView.form : null
                // (--activity-calendar-answer=Accept|Tentative|Decline: the
                // popover's button pressed instead, TASK-0899's live check.)
                const answer = (Qt.application.arguments.find(a => a.startsWith("--activity-calendar-answer=")) || "").slice(27)
                if (f && activityMeetingPane.hosting && answer) log("rsvp answered", answer, f.rsvpAnswerForTest(answer))
                else if (f && activityMeetingPane.hosting) log("rsvp closed", f.rsvpForTest(false))
                // (An invitation's details: Hide meeting info pressed,
                // TASK-0913.)
                if (f && activityMeetingPane.hosting) { log("meeting info", f.meetingInfoForTest(true)); log("meeting info hidden", f.meetingInfoForTest(false)); shot("folded") }
                return
            }
            if (st === 7) {
                const f = window.calendarView ? window.calendarView.form : null
                // (--activity-calendar-notes: Add an agenda pressed and the
                // notes followed until committed; --activity-calendar-notes-view:
                // the notes the meeting has, until shown. Then the card in
                // view and pictured, its page's state logged with the time at
                // each change, and pictured again once the page is ready, or
                // at 60 s with what its cover still waits for: TASK-0936.)
                if ((notesArg || notesViewArg) && f && activityMeetingPane.hosting) {
                    if (notesArg && notesWait === 0 && notesT0 === 0) log("notes pressed", f.addNotesForTest())
                    const n = f.notesForTest()
                    if (notesT0 === 0) {
                        const shown = notesArg ? (n.committed || n.state === "error") : (n.state === "ready" || n.state === "error")
                        if (!shown && notesWait < 24) { if (notesWait % 4 === 0) log("notes", n); notesWait++; step = 7; return }
                        log("notes shown", n, "scrolled", f.showNotesForTest()); shot("notes"); f.grabNotesForTest(dir + "actcal-notes-card.png")
                        notesT0 = Date.now(); notesSeen = ""; step = 7; return
                    }
                    const pg = n.page || {}
                    const key = (pg.state || "") + "|" + (pg.events || []).join(",")
                    const ms = Date.now() - notesT0
                    if (key !== notesSeen) { notesSeen = key; log("notes page", ms, new Date().toISOString(), pg) }
                    if (notesHalf === 0 && (pg.state === "ready" || ms >= 60000)) {
                        log(pg.state === "ready" ? "notes ready" : "notes never ready", ms, n, f.notesClipForTest())
                        shot("notes2"); f.grabNotesForTest(dir + "actcal-notes2-card.png")
                        // (What Loop's page holds as text: drawn or not, the
                        // page's own words, Agenda and the rest.)
                        f.notesTextForTest(t => log("notes text", JSON.stringify(String(t).slice(0, 400))))
                        // (Its colour tokens, backgrounds, where "Agenda" is and in
                        // what font, and the fonts it has, as for Teams' card.)
                        f.notesRunForTest(t367.loopFrameDump, (r, at) => log("notes frame", JSON.stringify(at), String(r || "").slice(0, 6000)))
                        // (TASK-0936: the keyboard in the card, its glow.)
                        log("notes focus", f.notesFocusForTest(), String(window.activeFocusItem || "").slice(0, 80))
                        // (Whether Qt thinks Segoe UI is installed, as Theme.font asks.)
                        log("fonts", Qt.fontFamilies().indexOf("Segoe UI") >= 0 ? "Segoe UI installed" : "no Segoe UI", Qt.fontFamilies().indexOf("OST Sans") >= 0)
                        f.notesRunForTest(t367.glyphsShow, r => log("glyphs", r))
                        notesHalf = 5; step = 7; return
                    }
                    // (The strings pictured, then taken away.)
                    if (notesHalf === 5) {
                        shot("notes-glyphs"); f.grabNotesForTest(dir + "actcal-notes-glyphs-card.png")
                        notesHalf = 6; step = 7; return
                    }
                    if (notesHalf === 6) { f.notesRunForTest(t367.glyphsShow, r => log("glyphs", r)); notesHalf = 7; step = 7; return }
                    // (TASK-0936: the keyboard into the card's page, as a
                    // click in Agenda puts it; the glow pictured, then the
                    // keyboard out again and the card at rest.)
                    if (notesHalf === 7) { f.focusNotesForTest(true, ok => log("notes focus in", ok)); notesHalf = 8; step = 7; return }
                    if (notesHalf === 8) {
                        log("notes focus", f.notesFocusForTest(), String(window.activeFocusItem || "").slice(0, 80))
                        shot("notes-focus"); f.grabNotesForTest(dir + "actcal-notes-focus-card.png")
                        notesHalf = 9; step = 7; return
                    }
                    if (notesHalf === 9) { f.focusNotesForTest(false, ok => log("notes focus out", ok)); notesHalf = 10; step = 7; return }
                    if (notesHalf === 10) {
                        log("notes focus", f.notesFocusForTest(), String(window.activeFocusItem || "").slice(0, 80))
                        shot("notes-unfocus"); f.grabNotesForTest(dir + "actcal-notes-unfocus-card.png")
                        notesHalf = 1; step = 7; return
                    }
                    // (Then about half the card below the window's edge, as
                    // people may open the page: pictured a moment later, with
                    // its place against the window and every clipping item.)
                    if (notesHalf === 1) { log("notes half", f.halfNotesForTest()); notesHalf = 2; step = 7; return }
                    if (notesHalf === 2) {
                        log("notes half drawn", f.notesClipForTest(), f.notesForTest().page)
                        shot("notes-half"); f.grabNotesForTest(dir + "actcal-notes-half-card.png")
                        if (notesHold > 0) { log("notes hold", notesHold, "scrolled", f.showNotesForTest()); notesHoldEnd = Date.now() + notesHold * 1000; notesHalf = 11; step = 7; return }
                        notesArg = false; notesViewArg = false; step = 7; return
                    }
                    if (notesHalf === 11) {
                        if (Date.now() < notesHoldEnd) { step = 7; return }
                        log("notes hold over"); notesArg = false; notesViewArg = false; step = 7; return
                    }
                    step = 7; return
                }
                if (f && activityMeetingPane.hosting) log("meeting info shown", f.meetingInfoForTest(true))
                if (cal.length > 1) open(cal[1])
                return
            }
            if (st === 9) { log("second", cal.length > 1 ? cal[1].preview : "", pane()); shot("second"); return }
            if (st === 10) {
                const other = activityView.items.find(i => i.thread_id && !i.reply_chain && !window.activityMeetingOf(i) && ["app", "missedCall", "voicemail"].indexOf(i.kind) < 0)
                log("other item", other ? other.kind + " " + other.title : "none")
                open(other)
                return
            }
            if (st === 12) { log("other", pane()); return }
            if (st === 13) { open(cal[0]); return }
            if (st === 16) { log("reopen", pane()); if (window.calendarView && window.calendarView.form) window.calendarView.form.requestClose(); return }
            if (st === 17) {
                const c = window.calendarView
                log("closed", pane(), "page home", !!c && !c.formHost && c.form.parent !== activityMeetingPane)
                shot("closed")
                return
            }
            if (st === 18) {
                for (const id of unread) chatBackend.setActivityItemUnread(id, true)
                log("unread again", unread.length)
                return
            }
            if (st === 20) { log("done"); Qt.quit() }
        }
    }
    ]
}
