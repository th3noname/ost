// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT
// harness-flags: always
// always: OST_ACCOUNTS_CMD=<file> runs it without --accounts-cmd (a plain
//   launch, as the account switcher needs; docs/desktop.md).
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
    id: root
    /// The window's theme, typed: read it as root.th.<token> (TASK-0666).
    readonly property Theme th: theme
    property list<QtObject> timers: [

    // --accounts-cmd=<file> --shots=<dir> (TASK-0290, test-harness builds;
    // needs QML_XHR_ALLOW_FILE_READ=1; shots go next to the file without
    // --shots): runs the commands appended to
    // <file>, one per line, so a live check can drive the accounts UI:
    // flyout | close | settings | chat | shot <name> | title | switch <profile>
    // | add | signout | refused-open | refused-cancel | hub | hub-hide |
    // hub-pick | hub-state | pin | unpin. ACCT lines in the log.
    Timer {
        id: accountsCmd
        // (or OST_ACCOUNTS_CMD=<file>, which keeps the launch plain)
        readonly property string file: (Qt.application.arguments.find(a => a.startsWith("--accounts-cmd=")) || "").slice(15) || backend.accountsCmdFile()
        running: file.length > 0 && backend.testHarness()
        interval: 1000; repeat: true
        property int done: 0
        onTriggered: {
            const x = new XMLHttpRequest()
            x.open("GET", "file://" + file, false)
            try { x.send() } catch (e) { return }
            const lines = (x.responseText || "").split("\n").filter(l => l.trim().length > 0)
            const dir = (Qt.application.arguments.find(a => a.startsWith("--shots=")) || ("--shots=" + file.replace(/\/[^/]*$/, ""))).slice(8) + "/"
            while (done < lines.length) {
                const parts = lines[done++].trim().split(/\s+/)
                const c = parts[0], arg = parts.slice(1).join(" ")
                console.warn("ACCT run", c, arg)
                if (c === "flyout") { titleBar.refreshAccounts(); titleBar.pauseForTest("flyout") }
                else if (c === "close") titleBar.closeProfileForTest()
                else if (c === "settings") { titleBar.closeProfileForTest(); rail.current = "settings"; needSettings().pageForTest("accounts") }
                else if (c === "chat") rail.current = "chat"
                else if (c === "shot") window.contentItem.grabToImage(r => { r.saveToFile(dir + arg + ".png"); console.warn("ACCT shot", arg) })
                else if (c === "title") console.warn("ACCT title", JSON.stringify(window.title), "signedIn", backend.signedIn, "personal", backend.personalAccount, "accounts", backend.otherAccountsJson())
                else if (c === "switch") backend.switchAccount(arg)
                else if (c === "add") backend.addAccount()
                else if (c === "signout") backend.signOut()
                else if (c === "refused-open") backend.dismissPersonalRefused(true)
                else if (c === "refused-cancel") backend.dismissPersonalRefused(false)
                else if (c === "hub") mtmaHub.show()
                else if (c === "hub-hide") mtmaHub.hide()
                else if (c === "hub-pick") console.warn("ACCT hub picked", mtmaHub.pickFirstChatForTest())
                else if (c === "hub-state") console.warn("ACCT hub", JSON.stringify(mtmaHub.pinStateForTest()))
                else if (c === "pin") console.warn("ACCT pinned", mtmaHub.pinFirstForTest())
                else if (c === "unpin") mtmaHub.unpinAllForTest()
                // (TASK-0389) Teams free's requests, pictures, link pre-join
                // and refused new chats: size <w> <h> | requests | request
                // <name> | back | select <name> | list (RQ lines) | people
                // <all|active> | link <url> | prejoin-shot <name> | change |
                // change-close | prejoin-cancel | send <text> | newchat
                // <query> | newchat-pick | newchat-send <text> | refused (RQ
                // line) | refused-show <mri> <name> | accept.
                else if (c === "size") { const wh = arg.split(" "); window.width = Number(wh[0]); window.height = Number(wh[1] || window.height) }
                else if (c === "requests") { rail.current = "chat"; chatList.openRequests() }
                else if (c === "request") { const r = chatList.requests.find(x => (x.inviterName || x.name) === arg); if (r) requestsView.openRequest(r.id, r.name || "") }
                else if (c === "back") requestsView.back()
                else if (c === "select") { const ch = chatList.chats.find(x => x.name === arg); if (ch) chatList.chatSelected(ch.id, ch.name) }
                else if (c === "list") console.warn("RQ list", JSON.stringify(chatList.chats.filter(x => x.request || x.requestListed).map(x => ({ name: x.name, request: x.request, listed: !!x.requestListed, shown: chatList.chatShown(x) }))), "requests", chatList.requests.length, "inPlace", window.requestsInPlace)
                else if (c === "people") { rail.current = "people"; Qt.callLater(() => { if (personalPeople.item) personalPeople.item.view = arg || "all" }) }
                else if (c === "link") conversation.openLink(arg)
                else if (c === "prejoin-shot") needPreJoin().contentItem.grabToImage(r => { r.saveToFile(dir + arg + ".png"); console.warn("ACCT shot", arg) })
                else if (c === "change") needPreJoin().changeAccountForTest(true)
                else if (c === "change-close") needPreJoin().changeAccountForTest(false)
                else if (c === "prejoin-cancel") needPreJoin().cancel()
                else if (c === "send") conversation.adoptAndSend({ text: arg, html: "<p>" + root.th.esc(arg).replace(/(https:\/\/[^\s<]+)/g, "<a href=\"$1\">$1</a>") + "</p>", media: [], importance: "", files: [], cloud: [], clip: null })
                else if (c === "people-empty") { if (personalPeople.item) personalPeople.item.data_ = { personal: true, contacts: [], blocked: [] } }
                else if (c === "newchat") { rail.current = "chat"; window.startNewChat(); Qt.callLater(() => needNewChat().setFieldForTest(arg)) }
                else if (c === "newchat-pick") needNewChat().pickFirstForTest()
                else if (c === "newchat-send") { needNewChat().setMessage(arg); needNewChat().submit() }
                else if (c === "refused") console.warn("RQ refused", JSON.stringify(needNewChat().refused), "composing", window.composing, "status", backend.statusText)
                // (The form as chatBackend.newChatRefused leaves it, for a look
                // without the service's 403: refused-show <mri> <name>.)
                else if (c === "refused-show") { const sp = arg.indexOf(" "); newChatMessages.ask(arg.slice(0, sp), [{ id: arg.slice(0, sp), name: arg.slice(sp + 1), mail: "" }], "", JSON.stringify({ text: "OST TEST 389 refused look" })); chatBackend.newChatRefused(); chatBackend.newChatAnswered(arg.slice(0, sp), "", "refused") }
                else if (c === "accept") chatBackend.answerChatRequest(conversation.chatId, (conversation.chatEntry || {}).inviter || "", "accept")
            }
        }
    }
    ]
}
