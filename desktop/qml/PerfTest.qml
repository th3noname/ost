import QtQuick

// --perf-test (TASK-0458, TASK-0476): times what using OST feels like, for
// the benchmarks in docs/perf/benchmarks.md (tools/perf/ runs it).
// --perf-t0=<epoch ms> is when the launch began (else when this loaded).
// Each measurement waits for its content and then for one presented frame
// (frameSwapped). Logs PERF lines on stderr:
//   PERF qml_ready <ms since t0>                 Main.qml created (no sign-in needed)
//   PERF first_frame <ms since t0>               the first frame presented
//   PERF chatlist <ms since t0> chats <n>        the chat list first shown
//   PERF interactive <ms since t0>               … and the chat open at start shows its messages
//   PERF chat <i> "<name>" open <ms> since_t0 <ms>   a chat's messages shown
//   PERF channel "<team>/<channel>" open <ms> since_t0 <ms>
//   PERF <metric> <value> [details]              the --perf-suite steps below
//   PERF done
// --perf-suite=<step,step…> picks the steps (default "chats,channel", the
// TASK-0458 set). Steps:
//   chats     open --perf-chats=<name>|<name>|… (~ for spaces; default the
//             first three in the list other than the one open at start)
//   channel   open --perf-channel=<team>/<channel> (default the first
//             team's first channel)
//   scroll    the chat list scrolled top to bottom and back, 5 times, at 4000 px/s:
//             chatlist_scroll_p50 / _p90 (frame interval ms), _jank (% of
//             frames over 25 ms)
//   older     in the first --perf-chats chat, scroll to the top until the
//             200th message behind the newest is loaded and shown:
//             scrollback_200 (scrollback_all: the oldest of a shorter chat)
//   send      --perf-send-runs (5) messages "OST perf <nonce>" to the first
//             --perf-chats chat: send_delivered (sent to the server's id);
//             each is deleted again
//   receive   for --perf-receive-secs (120), in --perf-receive-chat=<name>:
//             receive_latency for each "OST perf ping <epoch ms>" that
//             arrives (tools/perf/ping.sh sends them), to the frame that
//             shows it ("model": to the timeline that has it)
//   teams     switch_teams: in the unified Chat and Teams view, a team
//             (--perf-switch-team, default --perf-channel's team) chosen
//             to its channels shown, --perf-switch-runs (5) times; in the
//             separate layout, the Teams app picked to its team list
//   thread    in the --perf-channel channel, the post with most replies:
//             open_thread
//   search    --perf-search ("ost te") typed in the search box:
//             search_people (people suggestions shown); then
//             --perf-search-messages ("perf") and Enter: search_messages
//             (the results page's first hits)
//   calendar  calendar_week
//   onedrive  My files: onedrive_root; the "OST perf 300" folder's
//             first page shown: onedrive_folder300
//   seedchats make the --perf-seed-chats (2) group chats "OST perf chat <n>"
//             with --perf-seed-oids, each with a message (chats20's set)
//   seed300 / unseed300   make / delete (and purge) the "OST perf 300"
//             folder with 300 folders in it
//   meeting   schedule "OST perf meeting" (--perf-meeting-subject), a Teams
//             meeting starting in 5 min, unless this week has one; logs
//             meeting_url <join link> for --perf-meeting and Teams' runs
//   unmeeting delete this week's "OST perf meeting" (the join step's
//             meeting) from the calendar
//   join      --perf-meeting=<join url>: pre-join, then Join now to
//             connected: join_meeting; leaves after 5 s
//   call      Teams' echo-bot test call: call_connect; call_cpu_start /
//             call_cpu_end mark 15 s of the call for CPU sampling
//   chats20   open 20 chats 1.5 s apart (--perf-chats20=<id>|…, else the
//             first 20), then chats20_done (RAM sampling)
//   gifs      in the first --perf-chats chat, each GIF and sticker played
//             through once: gif_each per picture, then gif_kept_mb (the
//             memory playing them kept, MB), gifs, decoded_mb (all their
//             frames decoded) and looped (how many started over)
//   idle      idle_start, --perf-idle-secs (600) later idle_sample, 60 s
//             later idle_end (RAM and CPU sampling)
// --perf-startup: only qml_ready and first_frame (or "first_frame timeout"
// at --perf-startup-deadline), then quit (CI guard; no
// sign-in needed). Quits at the end unless --perf-stay. Nothing is changed
// except by send (deleted again) and seed300/unseed300.
Item {
    id: perf
    property var win
    visible: false

    function arg(name, dflt) {
        const a = Qt.application.arguments.find(x => x.startsWith(name + "="))
        return a ? a.slice(name.length + 1).replace(/~/g, " ") : (dflt === undefined ? "" : dflt)
    }
    function has(flag) { return Qt.application.arguments.indexOf(flag) >= 0 }
    readonly property real t0: Number(arg("--perf-t0")) || Date.now()
    function since() { return Math.round(Date.now() - t0) }
    function log(...a) { console.warn("PERF", ...a) }

    // ---- Waiting: conditions polled every 10 ms, then one frame ----
    property var waits: []
    property var frameWaits: []
    function waitFor(cond, timeoutMs, cb) {
        waits = waits.concat([{ cond: cond, until: Date.now() + timeoutMs, cb: cb }])
    }
    function afterFrame(cb) {
        frameWaits = frameWaits.concat([cb])
        if (win) win.requestUpdate()
        frameFallback.restart()
    }
    // A window that isn't exposed (another desktop, minimized) presents no
    // frame: the waits go on after 250 ms rather than never.
    Timer {
        id: frameFallback
        interval: 250
        onTriggered: {
            const cbs = perf.frameWaits
            perf.frameWaits = []
            if (cbs.length) perf.log("noframe", cbs.length)
            for (const cb of cbs) cb(false)
        }
    }
    // cond, then a presented frame: cb(ms since start, true), or (…, false)
    // on a timeout or when no frame was presented (an unexposed window:
    // nothing was measured, and the steps log no number).
    function timed(start, cond, timeoutMs, cb) {
        waitFor(cond, timeoutMs, ok => {
            if (!ok) { cb(Math.round(Date.now() - start), false); return }
            afterFrame(presented => cb(Math.round(Date.now() - start), presented))
        })
    }
    // A pause: a one-shot timer of its own, not the 10 ms poll above (which
    // woke the app 100 times a second for the whole idle measurement and
    // was most of the CPU it measured; TASK-0492).
    Component { id: pauseTimer; Timer { property var cb; running: true; onTriggered: { const f = cb; destroy(); f() } } }
    function later(ms, cb) { pauseTimer.createObject(perf, { interval: Math.max(1, ms), cb: cb }) }
    Timer {
        interval: 10; repeat: true; running: perf.waits.length > 0
        onTriggered: {
            const now = Date.now(), keep = [], fire = []
            for (const w of perf.waits) {
                let ok = false
                try { ok = !!w.cond() } catch (e) {}
                if (ok) fire.push([w, true])
                else if (now > w.until) fire.push([w, false])
                else keep.push(w)
            }
            perf.waits = keep
            for (const f of fire) f[0].cb(f[1])
        }
    }
    property real lastFrame: 0
    property var frameLog: null
    Connections {
        target: perf.win
        function onFrameSwapped() {
            const now = Date.now()
            if (perf.frameLog && perf.lastFrame > 0) perf.frameLog.push(now - perf.lastFrame)
            perf.lastFrame = now
            if (perf.firstFrame < 0) { perf.firstFrame = perf.since(); perf.log("first_frame", perf.firstFrame) }
            if (perf.frameWaits.length) {
                const cbs = perf.frameWaits
                perf.frameWaits = []
                for (const cb of cbs) cb(true)
            }
        }
    }
    property int firstFrame: -1

    // ---- Helpers ----
    readonly property var be: win ? win.kBackend : null
    function messages() { try { return JSON.parse(be.messagesJson || "[]") } catch (e) { return [] } }
    function chats() { return win.kChatList.chats }
    function findChat(n) {
        const cs = chats()
        return cs.find(c => c.name === n) || cs.find(c => (c.name || "").indexOf(n) >= 0) || null
    }
    function wantedChats() {
        return arg("--perf-chats").split("|").filter(s => s.length > 0)
    }
    function pickChats() {
        const want = wantedChats()
        // (Named chats keep their places: a missing one is null, so chat i
        // is always the i-th --perf-chats name.)
        if (want.length > 0) return want.map(findChat)
        const open = be.currentChatId
        return chats().filter(c => c.id !== open && !c.id.startsWith("48:")).slice(0, 3)
    }
    function pickChannel() {
        let teams = []
        try { teams = JSON.parse(be.teamsJson || "[]") } catch (e) {}
        const spec = arg("--perf-channel").split("/")
        const team = spec.length === 2 ? teams.find(t => t.name === spec[0]) : teams.find(t => (t.channels || []).length > 0)
        if (!team) return null
        const ch = spec.length === 2 ? (team.channels || []).find(c => c.name === spec[1]) : team.channels[0]
        return ch ? { id: ch.id, name: team.name + "/" + ch.name } : null
    }
    function shownFor(id) { return () => be.currentChatId === id && (be.messagesJson || "[]").length > 2 }
    // Open a chat or channel: cb(ms, ok) once its messages are shown.
    function openTimed(id, name, cb) {
        if (win.kRail.current !== "chat") win.kRail.pickNow("chat")
        const start = Date.now()
        be.selectChat(id, name)
        timed(start, shownFor(id), 60000, cb)
    }
    // Leave the open chat, so the next open isn't a no-op.
    function neutral(cb) {
        if (win.kRail.current !== "chat") win.kRail.pickNow("chat")
        later(1500, cb)
    }
    // The flickables under an item (depth first).
    function flickables(item, out) {
        for (const c of item.children) {
            if (c.contentHeight !== undefined && c.flick !== undefined && c.visible) out.push(c)
            flickables(c, out)
        }
        return out
    }
    function quantile(xs, q) {
        if (!xs.length) return -1
        const s = xs.slice().sort((a, b) => a - b)
        return s[Math.min(s.length - 1, Math.max(0, Math.ceil(q * s.length) - 1))]
    }

    // ---- Steps ----
    property var steps: []
    property int stepIndex: 0
    function next() {
        if (stepIndex >= steps.length) { finish(); return }
        const s = steps[stepIndex++]
        const f = perf["step_" + s]
        if (!f) { log("unknown_step", s); next(); return }
        neutral(() => f(() => perf.next()))
    }

    function step_chats(done) {
        const targets = pickChats()
        log("chats", JSON.stringify(targets.map(c => c ? c.name : null)), JSON.stringify(targets.map(c => c ? c.id : null)))
        let i = 0
        const one = () => {
            if (i >= targets.length) { done(); return }
            const c = targets[i]
            if (!c) { log("chat", i, "missing"); i++; one(); return }
            // A chat open already is first left for another one.
            if (be.currentChatId === c.id) {
                const other = chats().find(x => targets.indexOf(x) < 0 && !x.id.startsWith("48:"))
                if (other) { be.selectChat(other.id, other.name); later(3000, one); return }
            }
            openTimed(c.id, c.name, (ms, ok) => {
                log("chat", i, JSON.stringify(c.name), ok ? "open" : "timeout", ms, "since_t0", since())
                i++
                later(1500, one)
            })
        }
        one()
    }

    function step_channel(done) {
        waitFor(() => !!pickChannel(), 30000, ok => {
            const ch = pickChannel()
            if (!ch) { log("channel none"); done(); return }
            openTimed(ch.id, ch.name, (ms, ok2) => {
                log("channel", JSON.stringify(ch.name), ok2 ? "open" : "timeout", ms, "since_t0", since())
                done()
            })
        })
    }

    function step_scroll(done) {
        const fl = flickables(win.kChatList, []).sort((a, b) => b.contentHeight - a.contentHeight)[0]
        if (!fl || fl.contentHeight <= fl.height) { log("chatlist_scroll none"); done(); return }
        const top = fl.originY, bottom = fl.originY + fl.contentHeight - fl.height
        const speed = 4.0  // px per ms
        let dir = 1, passes = 0, last = Date.now()
        fl.contentY = top
        frameLog = []
        lastFrame = 0
        const tick = () => {
            const now = Date.now(), dt = now - last
            last = now
            let y = fl.contentY + dir * speed * dt
            if (y >= bottom) { y = bottom; dir = -1; passes++ }
            else if (y <= top) { y = top; dir = 1; passes++ }
            fl.contentY = y
            if (passes >= 10) {
                const f = frameLog
                frameLog = null
                // No frames (an unexposed window): nothing was measured.
                if (f.length < 2) {
                    log("chatlist_scroll_p50 noframes")
                } else {
                    log("chatlist_scroll_p50", quantile(f, 0.5), "frames", f.length, "px", Math.round(bottom - top))
                    log("chatlist_scroll_p90", quantile(f, 0.9))
                    log("chatlist_scroll_jank", Math.round(1000 * f.filter(x => x > 25).length / f.length) / 10)
                }
                fl.contentY = top
                done()
                return
            }
            afterFrame(tick)
        }
        afterFrame(tick)
    }

    // Chat switches (TASK-0515): --perf-switches (default 50) opens, one
    // after another, the --perf-chats chats in turn, each time timed from
    // the switch to its messages shown. RUST_LOG=ost_perf=debug logs the
    // rows' delegate cost of each switch ("delegates made for the rows").
    function step_switches(done) {
        const targets = pickChats().filter(c => !!c)
        const n = Number(arg("--perf-switches", "50"))
        if (targets.length < 2) { log("switch none"); done(); return }
        const times = []
        let i = 0
        const one = () => {
            if (i >= n) {
                log("switch_p50", quantile(times, 0.5), "p90", quantile(times, 0.9), "n", times.length)
                done()
                return
            }
            const c = targets[i % targets.length]
            openTimed(c.id, c.name, (ms, ok) => {
                if (ok) times.push(ms)
                log("switch", JSON.stringify(c.name), ok ? "open" : "timeout", ms, "i", i)
                i++
                later(600, one)
            })
        }
        one()
    }

    // Scrolling a long chat (TASK-0515): the first --perf-chats chat with
    // all its older messages loaded, scrolled oldest to newest and back 10
    // times at 4 px/ms, as step_scroll does the chat list; frame intervals.
    function step_convscroll(done) {
        const c = pickChats()[0]
        if (!c) { log("convscroll none"); done(); return }
        openTimed(c.id, c.name, (openMs, opened) => {
            if (!opened) { log("convscroll timeout"); done(); return }
            later(1500, () => {
                const list = flickables(win.kConversation, []).filter(l => l.positionViewAtEnd !== undefined)
                    .sort((a, b) => b.count - a.count)[0]
                if (!list) { log("convscroll nolist"); done(); return }
                const start = Date.now()
                const loadAll = () => {
                    if (!be.messagesHasOlder && !be.messagesLoadingOlder) { later(1500, scroll); return }
                    if (Date.now() - start > 120000) { log("convscroll older_timeout"); scroll(); return }
                    if (!be.messagesLoadingOlder) list.positionViewAtEnd()
                    later(100, loadAll)
                }
                const scroll = () => {
                    const speed = 4.0
                    let dir = -1, passes = 0, last = Date.now()
                    list.positionViewAtBeginning()
                    frameLog = []
                    lastFrame = 0
                    const tick = () => {
                        const now = Date.now(), dt = now - last
                        last = now
                        const top = list.originY, bottom = list.originY + list.contentHeight - list.height
                        let y = list.contentY + dir * speed * dt
                        if (y >= bottom) { y = bottom; dir = -1; passes++ }
                        else if (y <= top) { y = top; dir = 1; passes++ }
                        list.contentY = y
                        if (passes >= 10) {
                            const f = frameLog
                            frameLog = null
                            if (f.length < 2) log("convscroll_p50 noframes")
                            else {
                                log("convscroll_p50", quantile(f, 0.5), "frames", f.length, "rows", list.count, "px", Math.round(list.contentHeight))
                                log("convscroll_p90", quantile(f, 0.9), "p99", quantile(f, 0.99), "max", quantile(f, 1))
                                log("convscroll_jank", Math.round(1000 * f.filter(x => x > 25).length / f.length) / 10)
                            }
                            list.positionViewAtBeginning()
                            done()
                            return
                        }
                        afterFrame(tick)
                    }
                    afterFrame(tick)
                }
                loadAll()
            })
        })
    }

    function step_older(done) {
        const c = pickChats()[0]
        if (!c) { log("scrollback_200 none"); done(); return }
        openTimed(c.id, c.name, (openMs, opened) => {
            // A chat whose messages never loaded has nothing to scroll back.
            if (!opened) { log("scrollback_200 timeout", "open failed"); done(); return }
            later(1500, () => {
                const lists = flickables(win.kConversation, []).filter(l => l.positionViewAtEnd !== undefined)
                    .sort((a, b) => b.count - a.count)
                const list = lists[0]
                if (!list) { log("scrollback_200 nolist"); done(); return }
                const n0 = messages().length
                const start = Date.now()
                const push = () => list.positionViewAtEnd()
                push()
                const poll = () => {
                    const n = messages().length
                    // The 200th message behind the newest loaded, and the
                    // view at the top (OST's first page may hold them all).
                    if (n > 200 || (!be.messagesHasOlder && !be.messagesLoadingOlder)) {
                        afterFrame(presented => {
                            // A chat with 200 or fewer messages: the time to
                            // its oldest one (Teams' side: scrollback_all).
                            log(n > 200 ? "scrollback_200" : "scrollback_all", presented ? Math.round(Date.now() - start) : "noframe", "at_open", n0, "loaded", n - n0, "has_older", be.messagesHasOlder)
                            done()
                        })
                        return
                    }
                    if (Date.now() - start > 120000) { log("scrollback_200 timeout", "at_open", n0, "loaded", n - n0); done(); return }
                    if (!be.messagesLoadingOlder) push()
                    later(30, poll)
                }
                later(30, poll)
            })
        })
    }

    function step_send(done) {
        const c = pickChats()[0]
        if (!c) { log("send_delivered none"); done(); return }
        const runs = Number(arg("--perf-send-runs", "5"))
        let i = 0
        // Every test message is deleted, a late one (the outbox retries a
        // send for minutes) once it arrives: up to 5 minutes after the runs.
        let pending = []
        const sentOf = nonce => messages().find(m => (m.text || "").indexOf(nonce) >= 0 && m.mine && !m.send_state && /^\d+$/.test(m.id))
        const sweep = () => {
            pending = pending.filter(nonce => {
                const m = sentOf(nonce)
                if (m) be.deleteMessage(m.id)
                return !m
            })
        }
        const cleanup = () => {
            const until = Date.now() + 300000
            const poll = () => {
                sweep()
                if (!pending.length) { done(); return }
                if (Date.now() > until) { log("send_cleanup_left", pending.length, "nonces", pending.join(",")); done(); return }
                later(2000, poll)
            }
            poll()
        }
        openTimed(c.id, c.name, () => {
            const one = () => {
                if (i >= runs) { cleanup(); return }
                const nonce = Math.random().toString(36).slice(2, 10)
                const text = "OST perf " + nonce
                pending.push(nonce)
                const start = Date.now()
                be.sendMessage(text)
                timed(start, () => !!sentOf(nonce), 30000, (ms, ok) => {
                    log("send_delivered", ok ? ms : "timeout", "run", i)
                    later(2000, () => {
                        sweep()
                        i++
                        later(3000, one)
                    })
                })
            }
            later(1500, one)
        })
    }

    function step_receive(done) {
        const c = findChat(arg("--perf-receive-chat", "OST group test"))
        if (!c) { log("receive_latency nochat"); done(); return }
        const seen = {}, pings = []
        const secs = Number(arg("--perf-receive-secs", "120"))
        openTimed(c.id, c.name, () => {
            log("receive_chat", JSON.stringify(c.id))
            const end = Date.now() + secs * 1000
            // Each new "OST perf ping <epoch ms>" from someone else, timed
            // when the timeline that has it is set (one parse a change,
            // not a poll), to the frame that shows it, as Teams' side is
            // timed (teams_cdp.mjs receive).
            const check = () => {
                if (be.currentChatId !== c.id) return
                if ((be.messagesJson || "").indexOf("OST perf ping ") < 0) return
                const inModel = Date.now()
                for (const m of messages()) {
                    const g = /OST perf ping (\d{13})/.exec(m.text || "")
                    if (!g || seen[m.id] || m.mine) continue
                    seen[m.id] = true
                    pings.push(m.id)
                    const sentAt = Number(g[1]), id = m.id
                    // (No frame presented, an unexposed window: no number,
                    // as the other frame-timed steps.)
                    afterFrame(presented => presented
                        ? log("receive_latency", Math.round(Date.now() - sentAt), "id", id, "model", Math.round(inModel - sentAt))
                        : log("receive_latency", "noframe", "id", id, "model", Math.round(inModel - sentAt)))
                }
            }
            // The pings already there aren't measured.
            for (const m of messages()) seen[m.id] = true
            receiveWatch.check = check
            const stop = () => {
                if (Date.now() < end) { later(1000, stop); return }
                receiveWatch.check = null
                log("receive_ids", pings.join(","))
                done()
            }
            stop()
        })
    }
    Connections {
        id: receiveWatch
        property var check: null
        target: receiveWatch.check ? perf.be : null
        function onMessagesJsonChanged() { if (receiveWatch.check) receiveWatch.check() }
    }

    // switch_teams in the unified Chat and Teams view (Teams' simple
    // collaboration layout, which both clients show in this tenant):
    // choosing a team (its header in Teams and channels, collapsed) to its
    // channels shown, --perf-switch-runs (5) times. In the separate
    // layout: the Teams app picked to its team list.
    function step_teams(done) {
        if (win.kRail.split) {
            const start = Date.now()
            win.kRail.pickNow("teams")
            timed(start, () => win.collabPane === "teams" && (be.teamsJson || "[]").length > 2, 30000, (ms, ok) => {
                log("switch_teams", ok ? ms : "timeout", "split")
                win.kRail.pickNow("chat")
                done()
            })
            return
        }
        const name = arg("--perf-switch-team", (arg("--perf-channel") || "/").split("/")[0])
        const runs = Number(arg("--perf-switch-runs", "5"))
        let teams = []
        try { teams = JSON.parse(be.teamsJson || "[]") } catch (e) {}
        const team = teams.find(t => t.name === name) || teams.find(t => (t.channels || []).length > 0)
        const header = team ? win.kChatList.rowsForTest["team:" + team.id] : null
        const rows = header ? header.parent : null
        if (!rows || !(team.channels || []).length) { log("switch_teams noteam", JSON.stringify(name)); done(); return }
        const wasOpen = rows.userOpen
        // Its channel rows laid out (the header is the column's first child).
        const shown = () => rows.open && rows.children.some(ch => ch !== header && ch.visible && ch.height > 0)
        let i = 0
        const one = () => {
            if (i++ >= runs) { rows.userOpen = wasOpen; done(); return }
            rows.userOpen = false
            later(1500, () => {
                const start = Date.now()
                rows.userOpen = true
                timed(start, shown, 30000, (ms, ok) => {
                    log("switch_teams", ok ? ms : "timeout", "unified", JSON.stringify(team.name), "channels", team.channels.length)
                    later(1500, one)
                })
            })
        }
        one()
    }

    function step_thread(done) {
        const ch = pickChannel()
        if (!ch) { log("open_thread none"); done(); return }
        openTimed(ch.id, ch.name, () => {
            later(1500, () => {
                const ms = messages(), counts = {}
                for (const m of ms) if (m.root_id && m.root_id !== m.id) counts[m.root_id] = (counts[m.root_id] || 0) + 1
                const root = Object.keys(counts).sort((a, b) => counts[b] - counts[a])[0]
                if (!root) { log("open_thread noreplies"); done(); return }
                const has = () => {
                    let all = {}
                    try { all = JSON.parse(be.threadWindowsJson || "{}") } catch (e) {}
                    const k = Object.keys(all).find(k => k.endsWith("messageid=" + root))
                    return k && all[k].length > 1
                }
                const start = Date.now()
                win.kConversation.openPostView(root)
                timed(start, has, 30000, (t, ok) => {
                    log("open_thread", ok ? t : "timeout", "replies", counts[root])
                    win.kConversation.postViewRoot = ""
                    done()
                })
            })
        })
    }

    function step_search(done) {
        const tb = win.kTitleBar
        const q = arg("--perf-search", "ost te")
        tb.searchStepForTest("esc")
        tb.searchStepForTest("focus")
        later(1500, () => {
            const people = () => {
                const s = JSON.parse(tb.searchStateForTest())
                return s.text === q && s.groups.some(g => g[2].some(r => /person|people|contact/.test(r)))
            }
            const start = Date.now()
            tb.searchStepForTest("type:" + q)
            timed(start, people, 30000, (ms, ok) => {
                log("search_people", ok ? ms : "timeout")
                const before = be.searchPageJson
                const hits = () => {
                    if (be.searchPageJson === before) return false
                    return /"hits":\s*\[\s*\{/.test(be.searchPageJson)
                }
                tb.searchStepForTest("esc")
                tb.searchStepForTest("focus")
                tb.searchStepForTest("type:" + arg("--perf-search-messages", "perf"))
                const s2 = Date.now()
                tb.searchStepForTest("enter")
                timed(s2, hits, 30000, (ms2, ok2) => {
                    log("search_messages", ok2 ? ms2 : "timeout")
                    tb.searchStepForTest("esc")
                    win.kRail.pickNow("chat")
                    done()
                })
            })
        })
    }

    function step_calendar(done) {
        // The week's events, loaded now or (preloaded) already there.
        const preloaded = (be.calendarJson || "").length > 2
        const start = Date.now()
        win.kRail.pickNow("calendar")
        timed(start, () => win.kCalendar.visible && (be.calendarJson || "").length > 2, 30000, (ms, ok) => {
            log("calendar_week", ok ? ms : "timeout", "preloaded", preloaded ? 1 : 0)
            win.kRail.pickNow("chat")
            done()
        })
    }

    function driveItems() { return ((win.kOneDrive || {}).driveData || {}).items || [] }
    function step_onedrive(done) {
        const start = Date.now()
        win.kRail.pickNow("onedrive")
        // (OneDrive is made when first opened: its making is timed too.)
        const od = win.kOneDrive
        od.open("myfiles")
        timed(start, () => !be.driveBusy && driveItems().length > 0, 30000, (ms, ok) => {
            log("onedrive_root", ok ? ms : "timeout", "items", driveItems().length)
            const f = driveItems().find(i => i.name === "OST perf 300")
            if (!f) { log("onedrive_folder300 nofolder"); win.kRail.pickNow("chat"); done(); return }
            later(1500, () => {
                const s2 = Date.now()
                od.openFolder(f.name, f.drive_id, f.id)
                // Its first screen (OST lists 200 a page, Teams fewer).
                timed(s2, () => !be.driveBusy && driveItems().some(i => (i.name || "").startsWith("perf-")), 60000, (ms2, ok2) => {
                    log("onedrive_folder300", ok2 ? ms2 : "timeout", "items", driveItems().length)
                    win.kRail.pickNow("chat")
                    done()
                })
            })
        })
    }

    // seedchats: ost-test1 has the --perf-seed-chats (2) group chats
    // "OST perf chat <n>" with --perf-seed-oids (object ids, comma-separated:
    // OST Test 2 and OST Test 3, test accounts only), each with a message,
    // for chats20's 20 chats with messages; the ones there already are kept.
    function step_seedchats(done) {
        const n = Number(arg("--perf-seed-chats", "2"))
        const oids = arg("--perf-seed-oids")
        if (!oids) { log("seedchats nooids"); done(); return }
        let k = 1, made = 0
        const one = () => {
            while (k <= n && chats().some(c => c.name === "OST perf chat " + k)) k++
            if (k > n) { log("seedchats_done", "made", made); done(); return }
            const topic = "OST perf chat " + k
            be.createGroupChat(oids, topic, topic + ": one of the chats the RAM after 20 chats benchmark opens")
            k++
            waitFor(() => chats().some(c => c.name === topic), 60000, ok => {
                if (ok) made++
                else log("seedchats_failed", JSON.stringify(topic))
                later(1500, one)
            })
        }
        one()
    }

    function step_seed300(done) {
        win.kRail.pickNow("onedrive")
        const od = win.kOneDrive
        od.open("myfiles")
        waitFor(() => !be.driveBusy && driveItems().length > 0, 30000, () => {
            const make = () => {
                const f = driveItems().find(i => i.name === "OST perf 300")
                if (!f) { od.newFolderForTest("OST perf 300"); waitFor(() => driveItems().some(i => i.name === "OST perf 300"), 30000, make); return }
                od.openFolder(f.name, f.drive_id, f.id)
                waitFor(() => !be.driveBusy, 30000, () => {
                    // One at a time: each create (drive_busy until the
                    // folder's reload, or its error in the status text)
                    // finishes before the next, and failures are counted.
                    let n = 1, made = 0, failed = 0
                    const one = () => {
                        const have = driveItems().map(i => i.name)
                        while (n <= 300 && have.indexOf("perf-" + ("00" + n).slice(-3)) >= 0) n++
                        if (n > 300) {
                            log(failed ? "seed300_failed" : "seed300_done", "made", made, "failed", failed)
                            done()
                            return
                        }
                        const status = be.statusText
                        od.newFolderForTest("perf-" + ("00" + n).slice(-3))
                        n++
                        waitFor(() => be.driveBusy, 2000, () => waitFor(() => !be.driveBusy, 60000, ok => {
                            if (ok && be.statusText === status) made++
                            else failed++
                            later(200, one)
                        }))
                    }
                    one()
                })
            }
            make()
        })
    }

    function step_unseed300(done) {
        win.kRail.pickNow("onedrive")
        const od = win.kOneDrive
        od.open("myfiles")
        waitFor(() => !be.driveBusy && driveItems().length > 0, 30000, () => {
            log("unseed300_deleted", od.deleteForTest("OST perf 300"))
            later(5000, () => {
                od.open("recycle")
                waitFor(() => !be.driveBusy && !!(od.driveData || {}).deleted, 30000, () => {
                    const ids = ((od.driveData || {}).deleted || []).filter(d => d.name === "OST perf 300").map(d => d.id)
                    if (ids.length) od.purge(ids.join(","))
                    log("unseed300_purged", ids.length)
                    later(5000, () => { win.kRail.pickNow("chat"); done() })
                })
            })
        })
    }

    // Schedule the benchmark's meeting (no invitees) unless this week's
    // calendar has it, and log its join link.
    function step_meeting(done) {
        const subject = arg("--perf-meeting-subject", "OST perf meeting")
        const find = () => {
            let evs = []
            try { evs = JSON.parse(be.calendarJson || "[]") } catch (e) {}
            return evs.find(e => e.subject === subject && e.join_url) || null
        }
        const finish = ev => { log("meeting_url", ev ? ev.join_url : "none"); later(2000, () => { win.kRail.pickNow("chat"); done() }) }
        win.kRail.pickNow("calendar")
        waitFor(() => (be.calendarJson || "").length > 2, 30000, () => {
            if (find()) { finish(find()); return }
            const start = new Date(Date.now() + 5 * 60000)
            be.createEvent(subject, start.toISOString(), new Date(start.getTime() + 3600000).toISOString(), "", true)
            // (The calendar reloads once it's scheduled.)
            waitFor(() => !!find(), 60000, () => finish(find()))
        })
    }

    // Delete the benchmark's meeting (subject --perf-meeting-subject, "OST
    // perf meeting") from this week's calendar, once no run needs it.
    function step_unmeeting(done) {
        const subject = arg("--perf-meeting-subject", "OST perf meeting")
        win.kRail.pickNow("calendar")
        waitFor(() => (be.calendarJson || "").length > 2, 30000, () => {
            let evs = []
            try { evs = JSON.parse(be.calendarJson) } catch (e) {}
            const mine = evs.filter(e => e.subject === subject)
            for (const e of mine) be.deleteEvent(e.id)
            log("unmeeting_deleted", mine.length)
            later(5000, () => { win.kRail.pickNow("chat"); done() })
        })
    }

    function endCall(done) {
        if (be.callState !== "" && be.callState !== "ended") be.hangUp()
        waitFor(() => be.callState === "" || be.callState === "ended", 30000, () => later(3000, () => {
            // The test call's report stays up until it's closed, and the
            // call isn't over until then (a join would be refused): close
            // it as its Close button does.
            if (be.callState === "ended" && be.callTest) { be.callTest = false; be.callState = "" }
            done()
        }))
    }

    function step_join(done) {
        const url = arg("--perf-meeting")
        if (!url) { log("join_meeting nourl"); done(); return }
        win.needPreJoin().openFor(url, "OST perf meeting", "", "")
        // On the pre-join screen as a user would be (it preheats there).
        later(8000, () => {
            win.needPreJoin().cameraOn = false
            const start = Date.now()
            win.needPreJoin().joinNow()
            timed(start, () => be.callState === "connected", 60000, (ms, ok) => {
                log("join_meeting", ok ? ms : "timeout", "state", be.callState)
                later(5000, () => endCall(done))
            })
        })
    }

    function step_call(done) {
        const start = Date.now()
        be.makeTestCall()
        timed(start, () => be.callState === "connected", 60000, (ms, ok) => {
            log("call_connect", ok ? ms : "timeout")
            // (The call window is made on first use, TASK-0505: it shows.)
            log("call_window", win.kCallWindow ? (win.kCallWindow.visible ? "shown" : "hidden") : "none")
            if (!ok) { endCall(done); return }
            later(2000, () => {
                log("call_cpu_start")
                // (3 s for the runner to read the end counters before
                // hanging up changes them.)
                later(15000, () => { log("call_cpu_end"); later(3000, () => endCall(done)) })
            })
        })
    }

    function step_chats20(done) {
        const open = be.currentChatId
        // --perf-chats20=<id>|<id>|…: the chats Teams' side opens too
        // (targets.json chats20); else the first 20 in the list.
        const ids = arg("--perf-chats20").split("|").filter(s => s.length > 0)
        const list = ids.length > 0
            ? ids.map(id => chats().find(c => c.id === id) || { id: id, name: "" })
            : chats().filter(c => c.id !== open && !c.id.startsWith("48:")).slice(0, 20)
        // RAM is sampled (chats20_done) only after 20 chats all showed their
        // messages; otherwise chats20_incomplete, and no sample.
        let i = 0, opened = 0
        const one = () => {
            if (i >= list.length) {
                if (opened === 20) log("chats20_done", opened)
                else log("chats20_incomplete", "opened", opened, "of", list.length)
                later(5000, done)
                return
            }
            const c = list[i++]
            openTimed(c.id, c.name, (ms, ok) => { if (ok) opened++; later(1500, one) })
        }
        one()
    }

    // The GIFs and stickers in the first --perf-chats chat (the message
    // list walked top to bottom), each played until it shows its first
    // frame again or for 30 s: what that kept in memory (the allocator's
    // memory in use after, less before, while it is still on screen),
    // against what all its frames decoded take, and whether it looped
    // (TASK-0575).
    function step_gifs(done) {
        const c = pickChats()[0]
        if (!c) { log("gifs none"); done(); return }
        openTimed(c.id, c.name, (openMs, opened) => {
            if (!opened) { log("gifs timeout"); done(); return }
            later(1500, () => {
                const list = flickables(win.kConversation, []).filter(l => l.positionViewAtEnd !== undefined)
                    .sort((a, b) => b.count - a.count)[0]
                if (!list) { log("gifs nolist"); done(); return }
                const seen = new Set()
                let n = 0, looped = 0, kept = 0, decoded = 0
                // The fun pictures' AnimatedImages built under an item.
                const anims = (item, out) => {
                    for (const ch of item.children) {
                        if (ch.frameCount !== undefined && ch.currentFrame !== undefined && ch.paused !== undefined
                                && ch.parent && ch.parent.fun === true && ch.visible)
                            out.push(ch)
                        anims(ch, out)
                    }
                    return out
                }
                const playOne = (img, cb) => {
                    seen.add(img)
                    gc()
                    const before = be.heapInUseMb()
                    const start = Date.now()
                    let last = img.currentFrame, wrapped = false, frames = 0
                    img.parent.playing = true
                    waitFor(() => {
                        const f = img.currentFrame
                        if (f !== last) { frames++; if (f < last) wrapped = true; last = f }
                        return wrapped
                    }, 30000, () => {
                        const after = be.heapInUseMb()
                        const s = img.sourceSize
                        const all = img.frameCount * s.width * s.height * 4 / 1048576
                        img.parent.playing = false
                        n++; if (wrapped) looped++
                        kept += after - before; decoded += all
                        log("gif_each", "frames", img.frameCount, "shown", frames, "size", s.width + "x" + s.height,
                            "decoded_mb", all.toFixed(1), "kept_mb", (after - before).toFixed(1), "looped", wrapped ? 1 : 0)
                        cb()
                    })
                }
                // Each stop: wait for its pictures to load, play the new ones.
                const stop = () => {
                    waitFor(() => anims(list.contentItem, []).every(a => a.status !== AnimatedImage.Loading && a.status !== AnimatedImage.Null), 15000, () => {
                        const todo = anims(list.contentItem, []).filter(a => !seen.has(a) && a.status === AnimatedImage.Ready)
                        const each = () => {
                            if (todo.length) { playOne(todo.shift(), each); return }
                            const bottom = list.originY + list.contentHeight - list.height
                            if (list.contentY >= bottom - 1) {
                                log("gif_kept_mb", kept.toFixed(1), "gifs", n, "decoded_mb", decoded.toFixed(1), "looped", looped)
                                done()
                                return
                            }
                            list.contentY = Math.min(bottom, list.contentY + list.height / 2)
                            later(500, stop)
                        }
                        each()
                    })
                }
                // Every message loaded (as convscroll), then from the top.
                const start = Date.now()
                const top = () => { list.contentY = list.originY; later(1500, stop) }
                const loadAll = () => {
                    if (!be.messagesHasOlder && !be.messagesLoadingOlder) { later(1500, top); return }
                    if (Date.now() - start > 120000) { log("gifs older_timeout"); top(); return }
                    if (!be.messagesLoadingOlder) list.positionViewAtEnd()
                    later(100, loadAll)
                }
                loadAll()
            })
        })
    }

    function step_idle(done) {
        log("idle_start")
        later(Number(arg("--perf-idle-secs", "600")) * 1000, () => {
            log("idle_sample")
            // (3 s for the runner to read the end counters before the app
            // and its helpers quit.)
            later(60000, () => { log("idle_end"); later(3000, done) })
        })
    }

    // ---- Start: the chat list, then interactive, then the steps ----
    Component.onCompleted: log("qml_ready", since())
    property bool started: false
    Timer {
        interval: 20; repeat: true
        running: !!perf.win && !perf.started && !perf.has("--perf-startup")
        onTriggered: {
            const w = perf.win
            // (Its rows on screen: the list kept from the last run counts, as
            // Teams' cached list does, before the sign-in's check is back.)
            if (w.kChatList.chats.length === 0 || !w.kChatList.visible) return
            perf.started = true
            perf.afterFrame(presented => {
                perf.log("chatlist", presented ? perf.since() : "noframe", "chats", w.kChatList.chats.length)
                // (Which of the views made on first use exist by now: none.)
                if (w.lazyViewsMade) perf.log("lazy_made", JSON.stringify(w.lazyViewsMade()))
                const open = w.kBackend.currentChatId
                perf.timed(perf.t0, () => !open || w.kBackend.currentChatId !== open || (w.kBackend.messagesJson || "[]").length > 2, 60000, (ms, ok) => {
                    perf.log("interactive", ok ? perf.since() : "timeout", "open_at_start", open ? 1 : 0)
                    // (The steps pick their chats from the service's list, not
                    // the one kept from the last run: once signed in.)
                    perf.waitFor(() => w.kBackend.signedIn, 120000, () => {
                        perf.steps = perf.arg("--perf-suite", "chats,channel").split(",").filter(s => s.length > 0)
                        perf.next()
                    })
                })
            })
        }
    }
    // --perf-startup (the CI guard): quit once the first frame is in, or
    // at --perf-startup-deadline ms after t0 (default 180000, past the
    // guard's limits) with "first_frame timeout", which fails the guard.
    Timer {
        interval: 50; repeat: true
        running: !!perf.win && perf.has("--perf-startup")
        onTriggered: {
            if (perf.firstFrame < 0 && perf.since() <= Number(perf.arg("--perf-startup-deadline", "180000"))) return
            if (perf.firstFrame < 0) perf.log("first_frame timeout")
            perf.log("done")
            Qt.quit()
        }
    }

    function finish() {
        log("done")
        if (!has("--perf-stay")) Qt.quit()
    }
}
