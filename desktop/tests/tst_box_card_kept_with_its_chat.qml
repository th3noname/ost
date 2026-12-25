// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost
import "../qml/box_card.mjs" as BoxCard

// An app's card in the compose box is its chat's (TASK-0956), as its files
// are (TASK-0978): a poll picked in one chat leaves with the box when
// another chat opens (Conversation's leaveBox: BoxCard.leave into
// KeptBoxes), so the next chat's Send has no card to send, and is back
// when you return (arriveBox); it goes with what's kept on sign-out and
// with a chat you leave or delete. A link's preview and card go too. An
// app added from "+" opens only in the chat it was added from. A real
// ComposeBox; fake chat, session and app backends. Offscreen
// (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 800; height: 600

    Ost.Theme { id: theme }
    Component.onCompleted: { Backends.chat = chatBackend; Backends.appHost = appHostBackend }
    QtObject {
        id: chatBackend
        property string currentChatId: ""
        function fetchLinkPreview() {}
        function editorClose() {}
    }
    QtObject {
        id: appHostBackend
        signal composeAppReply(string id, string json)
        property var asked: []
        function composeAppRequest(kind, id, json) { asked = asked.concat([kind]) }
    }
    QtObject {
        id: fakeChats
        signal chatLeft(string chat)
        signal chatRemoved(string chat)
    }
    QtObject {
        id: fakeSession
        property string userMri: "8:orgid:00000000-0000-0000-0000-0000000000a1"
        property string userName: "OST Test 1"
    }
    Ost.ComposeBox {
        id: box
        width: 600
    }
    Ost.KeptBoxes {
        id: kept
        chats: fakeChats
        session: fakeSession
    }

    readonly property string a: "19:ost-card-a@thread.v2"
    readonly property string b: "19:ost-card-b@thread.v2"
    readonly property var poll: ({ url: "", app_id: "polls", app_name: "Polls", app_icon: "", content_type: "application/vnd.microsoft.card.adaptive",
                                   content: { type: "AdaptiveCard", body: [{ type: "TextBlock", text: "Lunch?" }] }, anonymous: false, fromApp: true })

    // Conversation's leaveBox and arriveBox, as far as the card goes.
    function leaveBox(chat) {
        const k = { files: [], card: BoxCard.leave(box) }
        if (k.card) kept.keep(chat, k); else kept.take(chat)
    }
    function arriveBox(chat) {
        const k = kept.take(chat)
        if (k) BoxCard.arrive(box, k.card)
    }

    TestCase {
        name: "BoxCardKeptWithItsChat"
        when: windowShown
        function init() {
            box.clear(); box.appCard = null; box.urlPreview = null; box.previewUrl = ""
            box.chatId = root.a
            fakeSession.userName = "OST Test 1"
            kept.boxes = ({})
            appHostBackend.asked = []
            box.addingApp = ""; box.pendingOpen = ""; box.composeAppsLoading = false
        }

        function test_a_poll_stays_with_its_chat() {
            box.appCard = root.poll
            verify(box.appCardForSend() !== "", "the poll goes with a Send in its chat")
            root.leaveBox(root.a); box.chatId = root.b; root.arriveBox(root.b)
            compare(box.appCard, null)
            compare(box.appCardForSend(), "", "not with the next chat's Send")
            root.leaveBox(root.b); box.chatId = root.a; root.arriveBox(root.a)
            compare(box.appCard.app_id, "polls")
            verify(box.appCardForSend() !== "")
            compare(kept.boxes, ({}))
        }

        function test_a_kept_poll_goes_on_sign_out_and_with_its_chat() {
            box.appCard = root.poll
            root.leaveBox(root.a); box.chatId = root.b; root.arriveBox(root.b)
            fakeSession.userName = ""
            root.leaveBox(root.b); box.chatId = root.a; root.arriveBox(root.a)
            compare(box.appCard, null, "gone on sign-out")
            fakeSession.userName = "OST Test 1"
            box.appCard = root.poll
            root.leaveBox(root.a); box.chatId = root.b; root.arriveBox(root.b)
            fakeChats.chatRemoved(root.a)
            root.leaveBox(root.b); box.chatId = root.a; root.arriveBox(root.a)
            compare(box.appCard, null, "gone with its chat")
        }

        function test_a_links_preview_and_card_go_with_the_box() {
            box.previewUrl = "https://example.com/x"
            box.urlPreview = { url: "https://example.com/x", title: "X" }
            box.appCard = { url: "https://example.com/x", app_id: "links" }
            root.leaveBox(root.a); box.chatId = root.b; root.arriveBox(root.b)
            compare([box.urlPreview, box.appCard, box.previewUrl], [null, null, ""])
            compare(kept.boxes, ({}), "a link's card isn't kept")
        }

        function test_an_added_app_opens_only_in_the_chat_it_was_added_from() {
            box.addSuggestedApp({ id: "polls" }, null)
            box.chatId = root.b
            appHostBackend.composeAppReply("compose-apps-add", "{}")
            appHostBackend.composeAppReply("compose-apps", JSON.stringify({ apps: [{ id: "polls", commands: [] }] }))
            verify(appHostBackend.asked.indexOf("usage") < 0, JSON.stringify(appHostBackend.asked))
            // From the same chat: it opens.
            box.chatId = root.a
            appHostBackend.asked = []
            box.addSuggestedApp({ id: "polls" }, null)
            appHostBackend.composeAppReply("compose-apps-add", "{}")
            appHostBackend.composeAppReply("compose-apps", JSON.stringify({ apps: [{ id: "polls", commands: [] }] }))
            verify(appHostBackend.asked.indexOf("usage") >= 0, JSON.stringify(appHostBackend.asked))
        }
    }
}
