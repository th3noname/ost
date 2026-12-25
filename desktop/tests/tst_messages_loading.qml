// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The open chat's messages loading with nothing shown yet, also while the
// read waits out the chat service's hold: the pane shows a spinner, not an
// empty pane (TASK-1029). After 300 ms (a quick load doesn't flash it);
// not over messages shown (a kept timeline), not with the load's error,
// not on another tab, gone at once when it has loaded.
// Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 1000
    height: 700

    // The pane reads its theme from Main.qml's context and its backends
    // through the Backends registry; the chat backend is the generated
    // stand-in (its messagesLoading is the Rust property's).
    Ost.Theme { id: theme }
    Backend { id: backend }
    ChatBackend { id: chatBackend; currentChatId: "19:group@thread.v2" }
    SettingsBackend { id: settingsBackend }
    Component.onCompleted: {
        Backends.core = backend
        Backends.chat = chatBackend
        Backends.settings = settingsBackend
    }
    Ost.Conversation { id: pane; anchors.fill: parent; chatId: "19:group@thread.v2"; loadSource: chatBackend }

    TestCase {
        name: "MessagesLoading"
        when: windowShown

        function find(item, name) {
            if (item.objectName === name) return item
            for (let i = 0; i < item.children.length; ++i) {
                const f = find(item.children[i], name)
                if (f) return f
            }
            return null
        }
        function findWhere(item, pred) {
            if (pred(item)) return item
            for (let i = 0; i < item.children.length; ++i) {
                const f = findWhere(item.children[i], pred)
                if (f) return f
            }
            return null
        }
        function cleanup() {
            chatBackend.messagesLoading = false
            chatBackend.messagesError = ""
            pane.messages = []
            pane.tab = ""
            pane.isChannel = false
        }

        // It shows only after a moment (a quick load doesn't flash it).
        function shownAfterTheDelay(spin, why) {
            verify(!spin.visible, why + ": not at once")
            // (Judged only when the wait really was short: on a loaded
            // runner it can outlast the delay.)
            const t = Date.now()
            wait(150)
            if (Date.now() - t < 250)
                verify(!spin.visible, why + ": not within 150 ms")
            tryVerify(() => spin.visible, 1000, why + ": after the delay")
        }

        function test_a_load_with_nothing_shown_shows_the_spinner() {
            const spin = find(pane, "messagesLoading")
            verify(spin, "the spinner")
            verify(!spin.visible, "nothing loading")
            chatBackend.messagesLoading = true
            shownAfterTheDelay(spin, "loading, nothing shown")
            compare(spin.Accessible.name, "Loading messages")
            // Its error (the hold's answer was an error): the error view
            // says it instead, at once.
            chatBackend.messagesError = "The service is busy (too many requests)"
            verify(!spin.visible, "the error, not the spinner")
            chatBackend.messagesError = ""
            shownAfterTheDelay(spin, "loading again")
            // Another tab of the chat.
            pane.tab = "files"
            verify(!spin.visible, "not on another tab")
            pane.tab = ""
            shownAfterTheDelay(spin, "back on Chat")
            // Loaded: gone at once.
            chatBackend.messagesLoading = false
            verify(!spin.visible, "loaded")
        }

        function test_a_quick_load_shows_no_spinner() {
            const spin = find(pane, "messagesLoading")
            chatBackend.messagesLoading = true
            wait(100)
            chatBackend.messagesLoading = false
            wait(500)
            verify(!spin.visible, "a load done within the delay")
        }

        function test_messages_shown_while_they_load_again_show_no_spinner() {
            const spin = find(pane, "messagesLoading")
            pane.messages = [{ id: "1", kind: "message", sender: "Ann", sender_mri: "8:orgid:a", html: "<p>hi</p>", content: "hi", time: "2026-12-24T10:00:00Z" }]
            chatBackend.messagesLoading = true
            wait(600)
            verify(!spin.visible, "a kept timeline shows, no spinner over it")
        }

        // A Posts-layout channel shows its kept posts in ChannelPosts (its
        // message list, hidden, has no rows): no spinner over them either,
        // and one while it has none.
        function test_a_posts_channels_kept_posts_show_no_spinner() {
            const spin = find(pane, "messagesLoading")
            pane.isChannel = true
            verify(pane.postsLayout)
            pane.messages = [{ id: "1", kind: "message", sender: "Ann", sender_mri: "8:orgid:a", html: "<p>hi</p>", content: "hi", time: "2026-12-24T10:00:00Z" }]
            chatBackend.messagesLoading = true
            wait(600)
            verify(!spin.visible, "kept posts show, no spinner over them")
            // A kept member change makes no post: ChannelPosts shows its
            // welcome, so no spinner over that either.
            pane.messages = [{ id: "2", kind: "event", event: { kind: "MemberJoined" }, sender: "", sender_mri: "", html: "", content: "", time: "2026-12-24T10:00:00Z" }]
            wait(600)
            verify(!spin.visible, "the welcome shows, no spinner over it")
            pane.messages = []
            shownAfterTheDelay(spin, "a posts channel with nothing shown")
            // In the middle of the posts the person sees (the list is
            // hidden there).
            const posts = findWhere(pane, it => it.notPosts !== undefined && it.welcome !== undefined)
            verify(posts && posts.visible && posts.height > 100, "the posts pane is shown")
            const c = spin.mapToItem(posts, spin.width / 2, spin.height / 2)
            fuzzyCompare(c.x, posts.width / 2, 1, "centred across the posts")
            fuzzyCompare(c.y, posts.height / 2, 1, "centred down the posts")
        }
    }
}
