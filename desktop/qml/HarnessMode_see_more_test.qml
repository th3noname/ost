// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: always
// always: shotTimer takes a plain run's picture (ost-desktop <file>.png,
//   no flag) after 15 s.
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

    // --see-more-test --open-chat=<chat or channel id> (or
    // --see-more-name=<team>/<channel>, `~` for spaces): Teams' "see more"
    // cut of long messages (SeeMoreRules): SEEMORE state (each cut message:
    // its limit, full height, open), see-more.png; then the newest cut
    // message (or --see-more-id=<id>) opened as a click would (SEEMORE
    // opened, see-more-open.png) and closed again (see-more-closed.png).
    Timer {
        running: Qt.application.arguments.indexOf("--see-more-test") >= 0 && backend.signedIn
        interval: 2500; repeat: true
        property int step: 0
        property int waits: 0
        property string target: ""
        property var conv: null
        onTriggered: {
            const log = (...a) => console.warn("SEEMORE", ...a.map(x => typeof x === "string" ? x : JSON.stringify(x)))
            const id = (Qt.application.arguments.find(a => a.startsWith("--open-chat=")) || "").slice(12)
            const want = (Qt.application.arguments.find(a => a.startsWith("--see-more-id=")) || "").slice(14)
            const cap = tag => window.contentItem.grabToImage(r => { r.saveToFile(window.shotPath.replace(".png", "-" + tag + ".png")); log("shot", tag) })
            if (step === 0) {
                const teams = chatBackend.teamsJson ? JSON.parse(chatBackend.teamsJson) : []
                // By id, or by name (`--see-more-name=<team>/<channel>` or a
                // chat's name; `~` for spaces).
                const named = (Qt.application.arguments.find(a => a.startsWith("--see-more-name=")) || "").slice(16).replace(/~/g, " ")
                const parts = named.split("/")
                const chans = teams.reduce((a, t) => a.concat(t.channels.map(c => Object.assign({ team: t.name }, c))), [])
                const ch = chans.find(c => (id && c.id === id) || (parts.length === 2 && c.team === parts[0] && c.name === parts[1]))
                const c = ch || chatList.chats.find(c => (id && c.id === id) || (named && parts.length === 1 && c.name === named))
                if (!c) { if (waits++ > 20) Qt.quit(); return }
                waits = 0
                log("open", c.name, c.id); chatBackend.selectChat(c.id, c.name)
            } else if (step === 3) {
                const st = conversation.seeMoreForTest()
                const cut = st.items.filter(i => i.cut)
                if (!cut.length && waits++ < 8) return
                log("state", st)
                // Posts' pictures: where each sits (the image-aware cut).
                if (conversation.postsLayout) log("images", conversation.postImagesForTest())
                // Bots' suggested actions as parsed (ODSL statements too).
                log("bots", (conversation.messages || []).filter(m => String(m.sender_mri || "").indexOf("28:") === 0 && (m.suggested || []).length)
                    .map(m => ({ id: m.id, sender: m.sender, kind: m.bot_kind || "", suggested: m.suggested })))
                // --see-more-thread=<root id>: the thread pane instead.
                const thread = (Qt.application.arguments.find(a => a.startsWith("--see-more-thread=")) || "").slice(18)
                if (thread) { conversation.openThread(thread); return void (step = 30) }
                target = want || (cut.length ? cut[cut.length - 1].id : "")
                conversation.seeMoreShowForTest(target)
            } else if (step === 32) {
                conv = threadsPane.threadForTest()
                const st = conv.seeMoreForTest()
                log("thread state", st)
                const cut = st.items.filter(i => i.cut)
                target = want || (cut.length ? cut[cut.length - 1].id : "")
                if (target) conv.seeMoreShowForTest(target)
                step = 3
            } else if (step === 4) cap("see-more")
            else if (step === 5) { if (target) (conv || conversation).seeMoreToggleForTest(target) }
            else if (step === 6) { log("opened", (conv || conversation).seeMoreForTest().items.filter(i => i.id === target)); cap("see-more-open") }
            else if (step === 7) { if (target) (conv || conversation).seeMoreToggleForTest(target) }
            else if (step === 8) { log("closed", (conv || conversation).seeMoreForTest().items.filter(i => i.id === target)); cap("see-more-closed") }
            else if (step === 9) {
                // An agent's reasoning, opened as a click on its header would.
                const c = conv || conversation
                const m = (c.messages || []).filter(x => (x.suggested || []).some(a => (a.statements || []).some(s => !!s.reasoning))).pop()
                log("reasoning", m ? m.id : "none")
                if (m) { c.reasoningOpenForTest = m.id; c.seeMoreShowForTest(m.id) }
            } else if (step === 10) cap("reasoning")
            else if (step === 11) {
                // The cut message's first picture opened as a click would
                // (Teams' viewer).
                const c = conv || conversation
                const m = (c.messages || []).find(x => x.id === target)
                const list = m ? (m.images || []).filter(x => !!x.local_path) : []
                log("viewer", m ? m.id : "none", list.length)
                if (!list.length) { Qt.quit(); return }
                c.openImageViewer(list, 0, m)
            } else if (step === 12) { log("viewer shown", imageLightbox.visible, imageLightbox.width, imageLightbox.height); cap("viewer") }
            else if (step === 13) { imageLightbox.close(); Qt.quit() }
            step++
        }
    },

    Timer {
        id: shotTimer
        interval: 15000
        running: window.shotPath.length > 0 && Qt.application.arguments.indexOf("--cal-test") < 0 && Qt.application.arguments.indexOf("--see-more-test") < 0 && Qt.application.arguments.indexOf("--feedback-test") < 0 && Qt.application.arguments.indexOf("--sign-out-test") < 0 && Qt.application.arguments.indexOf("--draft-format-test") < 0 && !harness.callTest && !harness.typingTest && !harness.reactTest && !harness.editTest && !harness.newChatTest && !Qt.application.arguments.some(a => a.startsWith("--search-test")) && !Qt.application.arguments.some(a => a.startsWith("--search-page-test")) && !Qt.application.arguments.some(a => a.startsWith("--search-steps=")) && Qt.application.arguments.indexOf("--channel-test") < 0 && Qt.application.arguments.indexOf("--emoji-test") < 0 && Qt.application.arguments.indexOf("--format-test") < 0 && Qt.application.arguments.indexOf("--table-test") < 0 && Qt.application.arguments.indexOf("--hovercard-test") < 0 && Qt.application.arguments.indexOf("--chat-shot") < 0 && Qt.application.arguments.indexOf("--header-test") < 0 && Qt.application.arguments.indexOf("--status-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--pause-test")) && Qt.application.arguments.indexOf("--settings-test") < 0 && Qt.application.arguments.indexOf("--settings-search-test") < 0 && Qt.application.arguments.indexOf("--activity-newest-test") < 0 && Qt.application.arguments.indexOf("--activity-post-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--thread-reply-send=")) && Qt.application.arguments.indexOf("--settings-pages-test") < 0 && Qt.application.arguments.indexOf("--setf-test") < 0 && Qt.application.arguments.indexOf("--calendar-test") < 0 && Qt.application.arguments.indexOf("--group-test") < 0 && Qt.application.arguments.indexOf("--keys-test") < 0 && Qt.application.arguments.indexOf("--mentions-test") < 0 && Qt.application.arguments.indexOf("--join-test") < 0 && Qt.application.arguments.indexOf("--event-card-test") < 0 && Qt.application.arguments.indexOf("--group-call-test") < 0 && Qt.application.arguments.indexOf("--meet-now-test") < 0 && Qt.application.arguments.indexOf("--mute-test") < 0 && Qt.application.arguments.indexOf("--video-call-test") < 0 && Qt.application.arguments.indexOf("--meeting-chat-test") < 0 && Qt.application.arguments.indexOf("--breakpoints-test") < 0 && Qt.application.arguments.indexOf("--fun-picker-test") < 0 && Qt.application.arguments.indexOf("--attach-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--personal-files-test=")) && Qt.application.arguments.indexOf("--copilot-test") < 0 && Qt.application.arguments.indexOf("--attach-link-test") < 0 && Qt.application.arguments.indexOf("--loop-compose-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--open-chat-named=")) && Qt.application.arguments.indexOf("--compose-apps-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--delete-test-messages=")) && Qt.application.arguments.indexOf("--thread-attach-test") < 0 && Qt.application.arguments.indexOf("--picker-bar-test") < 0 && Qt.application.arguments.indexOf("--filecard-test") < 0 && Qt.application.arguments.indexOf("--post-files-test") < 0 && Qt.application.arguments.indexOf("--videoclip-test") < 0 && Qt.application.arguments.indexOf("--recorder-test") < 0 && Qt.application.arguments.indexOf("--recorder-edit-test") < 0 && Qt.application.arguments.indexOf("--recorder-effects-test") < 0 && Qt.application.arguments.indexOf("--teleprompter-test") < 0 && Qt.application.arguments.indexOf("--video-effects-test") < 0 && Qt.application.arguments.indexOf("--video-filters-test") < 0 && Qt.application.arguments.indexOf("--style-my-room-test") < 0 && Qt.application.arguments.indexOf("--style-my-room-live") < 0 && Qt.application.arguments.indexOf("--green-screen-test") < 0 && Qt.application.arguments.indexOf("--leave-confirm-test") < 0 && Qt.application.arguments.indexOf("--shortcut-profile-test") < 0 && Qt.application.arguments.indexOf("--new-chat-window-test") < 0 && Qt.application.arguments.indexOf("--chatlist-keys-test") < 0 && Qt.application.arguments.indexOf("--translation-test") < 0 && Qt.application.arguments.indexOf("--regional-test") < 0 && Qt.application.arguments.indexOf("--editor-test") < 0 && Qt.application.arguments.indexOf("--appearance-test") < 0 && Qt.application.arguments.indexOf("--collab-test") < 0 && Qt.application.arguments.indexOf("--notif-test") < 0 && Qt.application.arguments.indexOf("--accounts-test") < 0 && Qt.application.arguments.indexOf("--privacy-test") < 0 && Qt.application.arguments.indexOf("--calls-test") < 0 && Qt.application.arguments.indexOf("--calls-app-test") < 0 && Qt.application.arguments.indexOf("--calls-history-test") < 0 && Qt.application.arguments.indexOf("--calls-pstn-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--calls-quick-test=")) && !Qt.application.arguments.some(a => a.startsWith("--cards-test")) && !Qt.application.arguments.some(a => a.startsWith("--recognition-test=")) && Qt.application.arguments.indexOf("--recognition-states") < 0 && Qt.application.arguments.indexOf("--about-test") < 0 && Qt.application.arguments.indexOf("--room-audio-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--link-preview-test")) && Qt.application.arguments.indexOf("--fileviewer-test") < 0 && Qt.application.arguments.indexOf("--poll-test") < 0 && Qt.application.arguments.indexOf("--media-order-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--custom-emoji")) && Qt.application.arguments.indexOf("--onedrive-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--onedrive-rows-test")) && !Qt.application.arguments.some(a => a.startsWith("--version-history-test")) && !Qt.application.arguments.some(a => a.startsWith("--details-test")) && Qt.application.arguments.indexOf("--preview-test") < 0 && Qt.application.arguments.indexOf("--sortview-test") < 0 && Qt.application.arguments.indexOf("--zip-test") < 0 && Qt.application.arguments.indexOf("--files-links-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--picker-test")) && Qt.application.arguments.indexOf("--folder-bar-test") < 0 && Qt.application.arguments.indexOf("--quick-access-test") < 0 && Qt.application.arguments.indexOf("--picker-views-test") < 0 && Qt.application.arguments.indexOf("--comments-test") < 0 && Qt.application.arguments.indexOf("--bell-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--folder-extras-test")) && Qt.application.arguments.indexOf("--apps-test") < 0 && Qt.application.arguments.indexOf("--channel-files-test") < 0 && Qt.application.arguments.indexOf("--create-files-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--files-cleanup=")) && Qt.application.arguments.indexOf("--store-test") < 0 && Qt.application.arguments.indexOf("--webapp-test") < 0 && Qt.application.arguments.indexOf("--loop-test") < 0 && Qt.application.arguments.indexOf("--tab-menu-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--tab-drag-test=")) && Qt.application.arguments.indexOf("--delete-undo-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--open-chat=")) && harness.appDetailsTest.length === 0 && Qt.application.arguments.indexOf("--chatlist-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--share-test")) && !Qt.application.arguments.some(a => a.startsWith("--file-actions-test")) && Qt.application.arguments.indexOf("--open-file-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--sharefile-test")) && !Qt.application.arguments.some(a => a.startsWith("--search-grid-test")) && !Qt.application.arguments.some(a => a.startsWith("--search-communities-test")) && Qt.application.arguments.indexOf("--meeting-details-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--attendance-test=")) && !Qt.application.arguments.some(a => a.startsWith("--remove-history-")) && !Qt.application.arguments.some(a => a.startsWith("--embedded-apps-test")) && Qt.application.arguments.indexOf("--test-call-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--call-bar-test")) && !Qt.application.arguments.some(a => a.startsWith("--events-test")) && Qt.application.arguments.indexOf("--call-notes-test") < 0 && Qt.application.arguments.indexOf("--recaps-test") < 0 && Qt.application.arguments.indexOf("--phone-audio-test") < 0 && Qt.application.arguments.indexOf("--preheat-test") < 0 && Qt.application.arguments.indexOf("--prejoin-camera-test") < 0 && Qt.application.arguments.indexOf("--camera-blocked-test") < 0 && Qt.application.arguments.indexOf("--camera-privacy-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--e2ee-setting-test")) && !Qt.application.arguments.some(a => /^--(voicemail-greeting|camera-controls|spatial-audio|tty)-test/.test(a)) && Qt.application.arguments.indexOf("--avatar-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--content-camera-test")) && !Qt.application.arguments.some(a => a.startsWith("--group-call-nmc=")) && Qt.application.arguments.indexOf("--va-test") < 0 && Qt.application.arguments.indexOf("--cast-test") < 0 && Qt.application.arguments.indexOf("--room-remote-test") < 0 && !Qt.application.arguments.some(a => /^--(vm-transfer|kb-dialog|ddv|sign-language|voice-isolation|rename-suggest|column-settings|preview-bar|playlist|picker-person)-test/.test(a)) && !Qt.application.arguments.some(a => a.startsWith("--reorder-test=")) && !Qt.application.arguments.some(a => /^--(app-bar|onedrive-narrow|onedrive-fold|calendar-window|fold-hold|profile-org|channel-share|app-window|tab-settings|store-devices|store-filter|quick-start|manage-apps|recap-window|paste-picture|card-action|compose-height|attach-media|loop-access|chat-copilot|edit-copilot|edit-tools|post-copilot|post-edit|meeting-post|meetnow-parity|prejoin-audio|meeting-chat-parity|meeting-window|other-device|companion|handoff|popout-width|post-view)-test/.test(a)) && Qt.application.arguments.indexOf("--personal-meet-test") < 0 && Qt.application.arguments.indexOf("--personal-meet2-test") < 0 && Qt.application.arguments.indexOf("--personal-calls-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--personal-event-test=")) && !Qt.application.arguments.some(a => a.startsWith("--personal-reshare-test=")) && Qt.application.arguments.indexOf("--personal-invitee-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--personal-rsvp-test=")) && !Qt.application.arguments.some(a => a.startsWith("--shared-tab-test=")) && !Qt.application.arguments.some(a => a.startsWith("--link-access-test=")) && !Qt.application.arguments.some(a => a.startsWith("--channel-apps-test=")) && !Qt.application.arguments.some(a => a.startsWith("--prejoin-review=")) && Qt.application.arguments.indexOf("--webauthn-dialog-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--webauthn-live-test=")) && !Qt.application.arguments.some(a => a.startsWith("--webauthn-key-test=")) && !Qt.application.arguments.some(a => a.startsWith("--webauthn-page-test=")) && Qt.application.arguments.indexOf("--device-signin-test") < 0 && Qt.application.arguments.indexOf("--device-signin-live") < 0 && Qt.application.arguments.indexOf("--compose-format-test") < 0 && Qt.application.arguments.indexOf("--collab-code-test") < 0 && !Qt.application.arguments.some(a => a.startsWith("--chat-details-test")) && !Qt.application.arguments.some(a => /^--(search-box|hide-bots|slash-run)-test/.test(a))
        // The plain run's end (TASK-1046). A run with a --*-test flag that
        // gets here was cut short by this timer, not ended by its mode (the
        // mode is missing from `running:` above, and its run looked like a
        // hang: TASK-0632's 18:35 UTC slot): said in the log, and exit 3.
        // (The flags only, never what follows their =.)
        function endRun() {
            var tests = Qt.application.arguments.filter(function (a) { return /^--[a-z0-9-]+-test(=|$)/.test(a) })
            if (tests.length > 0) {
                console.warn("HARNESS-SHOT-TIMER: the picture timer ended this run, not its mode (" + tests.map(function (a) { return a.split("=")[0] }).join(" ") + "); exit 3")
                Qt.exit(3)
            } else {
                Qt.quit()
            }
        }
        onTriggered: {
            if (!backend.hasCredentials) {
                if (!backend.signInPage) {
                    if (!backend.busy) backend.beginSignIn()
                } else if (!harness.signInShot) {
                    harness.signInShot = true
                    console.warn("SIGNIN-PAGE", backend.signInPage.length > 0)
                    window.contentItem.grabToImage(r => r.saveToFile(window.shotPath.replace(".png", "-signin.png")))
                }
                interval = 2000
                restart()
                return
            }
            if (!backend.signedIn) { interval = 2000; restart(); return }
            interval = 15000
            const chats = chatBackend.chatsJson ? JSON.parse(chatBackend.chatsJson) : []
            // Push test: wait (unselected) for a chat to turn unread, capture
            // it, then open it and capture once the awaited text is shown.
            const waitText = window.positional.length > 2 ? window.positional[2] : ""
            if (waitText) {
                interval = 1000
                if (!chatBackend.currentChatId) {
                    const hit = chats.find(c => c.unread)
                    if (hit) {
                        console.warn("PUSH-UNREAD", hit.name)
                        window.contentItem.grabToImage(r => {
                            r.saveToFile(window.shotPath.replace(".png", "-unread.png"))
                            chatBackend.selectChat(hit.id, hit.name)
                        })
                    }
                    restart()
                    return
                }
                if (chatBackend.messagesJson.indexOf(waitText) < 0) { restart(); return }
                console.warn("PUSH-SHOWN")
                window.contentItem.grabToImage(r => { r.saveToFile(window.shotPath); endRun() })
                return
            }
            if (chats.length > 0 && !chatBackend.currentChatId) {
                // --open-chat=<id> picks the chat to capture; else the first.
                const want = Qt.application.arguments.find(a => a.startsWith("--open-chat="))
                // Channels are picked by id too (named "General" etc.).
                const id = want ? want.slice(12) : ""
                const teams = chatBackend.teamsJson ? JSON.parse(chatBackend.teamsJson) : []
                const ch = id.endsWith("@thread.tacv2") ? teams.reduce((a, t) => a.concat(t.channels), []).find(c => c.id === id) : null
                const pick = ch ? ch : want ? (chats.find(c => c.id === id) || chats[0]) : chats[0]
                chatBackend.selectChat(pick.id, pick.name)
                restart()
                return
            }
            const sendText = window.positional.length > 1 ? window.positional[1] : ""
            if (sendText && !harness.sentTest) {
                harness.sentTest = true
                chatBackend.sendMessage(sendText)
                restart()
                return
            }
            // --reply-test takes over once the channel is open.
            if (Qt.application.arguments.indexOf("--reply-test") >= 0) return
            // --tab=<name>: open that tab of the chat or channel first, and
            // give a web tab time to load.
            const wantTab = (Qt.application.arguments.find(a => a.startsWith("--tab=")) || "").slice(6)
            if (wantTab && conversation.tab !== wantTab) {
                if (conversation.tabNames.indexOf(wantTab) < 0) { restart(); return }
                conversation.tab = wantTab
                interval = 12000; restart(); return
            }
            // --jump=<text>: bring the newest message containing <text> into
            // view first.
            const jump = (Qt.application.arguments.find(a => a.startsWith("--jump=")) || "").slice(7)
            if (jump && !harness.jumped) {
                const m = (chatBackend.messagesJson ? JSON.parse(chatBackend.messagesJson) : []).filter(m => JSON.stringify(m).indexOf(jump) >= 0).pop()
                if (m) { harness.jumped = true; conversation.jumpToMessage(m.id); restart(); return }
            }
            console.warn("shot: signedIn", backend.signedIn, "chats", chatBackend.chatsJson.length, "status", backend.statusText, "tabs", JSON.stringify(conversation.tabNames))
            window.contentItem.grabToImage(r => { r.saveToFile(window.shotPath); endRun() })
        }
    }
    ]
}
