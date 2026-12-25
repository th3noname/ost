// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// What a compose box holds is its chat's (TASK-0978): cloud files picked in
// one chat stay with it while another is open (CloudAttach.leave/arrive), one
// still being read as you leave is finished there and never in the next
// chat's box; what's kept (KeptBoxes) goes on sign-out, with another account
// signed in, and with a chat you leave or delete. The fake `filesBackend`
// records each read asked, its answers are emitted here; `fakeChats` and
// `fakeSession` stand in for the chat and account backends. Offscreen
// (tools/ci/qml-tests.sh).
Item {
    // The views read their backends through the Backends registry
    // (TASK-0846): its members are these stand-ins.
    Component.onCompleted: { Backends.files = filesBackend }

    id: root
    width: 800; height: 600

    Ost.Theme { id: theme }
    QtObject {
        id: filesBackend
        signal driveActionDone(string op, string result, string error)
        property var asked: []
        function driveAction(op, args, extra) { asked = asked.concat([op]) }
    }
    QtObject {
        id: fakeChats
        signal chatLeft(string chat)
        signal chatRemoved(string chat)
    }
    QtObject {
        id: fakeSession
        property string userMri: "8:orgid:00000000-0000-0000-0000-0000000000a1"
        property bool signedIn: true
        property string userName: "OST Test 1"
    }
    Ost.CloudAttach { id: attach }
    Ost.KeptBoxes {
        id: kept
        chats: fakeChats
        session: fakeSession
        property var forgot: []
        onForgotten: chat => forgot = forgot.concat([chat])
    }

    readonly property string a: "19:ost-kept-a@thread.v2"
    readonly property string b: "19:ost-kept-b@thread.v2"
    readonly property string url: "https://contoso.sharepoint.com/personal/x/Documents/plan.docx"
    readonly property var box: ({ files: ["/tmp/a.txt"], conflicts: {}, reshared: {}, keptCopies: {} })

    TestCase {
        name: "BoxKeptWithItsChat"
        when: windowShown
        function init() {
            filesBackend.asked = []
            attach.pending = []; attach.kept = ({})
            fakeSession.signedIn = true; fakeSession.userName = "OST Test 1"; fakeSession.userMri = "8:orgid:00000000-0000-0000-0000-0000000000a1"
            kept.boxes = ({}); kept.forgot = []
        }
        // The answer to the read asked last (its op names the card).
        function answer(result, error) {
            const op = filesBackend.asked[filesBackend.asked.length - 1]
            filesBackend.driveActionDone(op, result ? JSON.stringify(result) : "", error || "")
        }
        function read() { return { file: { name: "plan.docx", kind: "docx", object_url: root.url } } }

        function test_cloud_files_stay_with_their_chat() {
            attach.attach([{ web_url: root.url, name: "plan.docx" }])
            answer(read())
            attach.leave(root.a)
            compare(attach.pending, [])
            compare(attach.lines(), [])
            attach.arrive(root.b)
            compare(attach.pending, [])
            attach.leave(root.b)
            attach.arrive(root.a)
            compare(attach.pending.length, 1)
            compare(attach.pending[0].file.name, "plan.docx")
            compare(attach.kept, ({}))
        }
        // Read while you're in B: finished in A's, not B's box.
        function test_a_file_read_after_you_left_is_finished_in_its_chat() {
            attach.attach([{ web_url: root.url, name: "plan.docx" }])
            attach.leave(root.a)
            attach.arrive(root.b)
            answer(read())
            compare(attach.pending, [])
            compare(attach.kept[root.a][0].loading, false)
            compare(attach.kept[root.a][0].file.object_url, root.url)
            attach.leave(root.b)
            attach.arrive(root.a)
            compare(attach.lines().length, 1)
        }
        // The same file picked in B meanwhile: each answer is its own card's.
        function test_the_same_file_in_two_chats_is_told_apart() {
            attach.attach([{ web_url: root.url, name: "plan.docx" }])
            const forA = filesBackend.asked.length - 1
            attach.leave(root.a)
            attach.attach([{ web_url: root.url, name: "plan.docx" }])
            filesBackend.driveActionDone(filesBackend.asked[forA], "", "no access")
            compare(attach.pending.length, 1)
            compare(attach.pending[0].loading, true)
            compare(attach.kept[root.a][0].failed, true)
        }
        // A read that failed while you were elsewhere is said when you're
        // back, as it would have been there.
        function test_a_failed_read_is_said_when_you_are_back() {
            attach.attach([{ web_url: root.url, name: "plan.docx" }])
            attach.leave(root.a)
            answer(null, "not signed in")
            let said = ""
            const f = t => { said = t }
            attach.failed.connect(f)
            attach.arrive(root.a)
            attach.failed.disconnect(f)
            compare(attach.pending, [])
            compare(said, "Couldn't attach the file. Please try again.")
        }

        // Signing out (your name cleared) takes every chat's with it, and
        // nothing is kept while signed out.
        function test_signing_out_forgets_what_was_kept() {
            kept.keep(root.a, root.box)
            kept.keep(root.b + ";messageid=1797900000001", root.box)
            fakeSession.signedIn = false; fakeSession.userName = ""
            compare(kept.take(root.a), null)
            compare(kept.boxes, ({}))
            compare(kept.forgot, [""])
            kept.keep(root.b, root.box)
            compare(kept.boxes, ({}))
            compare(kept.forgot, ["", root.b])
        }
        // A session that ends keeps them for whoever signs in: the same
        // account gets them back, another gets none.
        function test_an_ended_session_keeps_them_until_its_known_who_signs_in() {
            kept.keep(root.a, root.box)
            fakeSession.signedIn = false
            kept.keep(root.b, root.box)
            fakeSession.signedIn = true
            verify(kept.take(root.a) !== null)
            verify(kept.take(root.b) !== null)
            compare(kept.forgot, [])
            kept.keep(root.a, root.box)
            fakeSession.signedIn = false
            fakeSession.userMri = "8:orgid:00000000-0000-0000-0000-0000000000b2"
            compare(kept.take(root.a), null)
        }
        // Another account signed in here: none of the first one's.
        function test_another_account_sees_none_of_the_first_ones() {
            kept.keep(root.a, root.box)
            fakeSession.userMri = "8:orgid:00000000-0000-0000-0000-0000000000a1"
            verify(kept.take(root.a) !== null)
            kept.keep(root.a, root.box)
            fakeSession.userMri = "8:orgid:00000000-0000-0000-0000-0000000000b2"
            compare(kept.take(root.a), null)
            compare(kept.forgot, [""])
        }
        // A chat you leave or delete takes its own and its threads' with it.
        function test_a_chat_left_or_deleted_takes_its_own() {
            const thread = root.a + ";messageid=1797900000001"
            kept.keep(root.a, root.box); kept.keep(thread, root.box); kept.keep(root.b, root.box)
            fakeChats.chatRemoved(root.a)
            compare(Object.keys(kept.boxes), [root.b])
            fakeChats.chatLeft(root.b)
            compare(kept.boxes, ({}))
            compare(kept.forgot, [root.a, root.b])
        }
        // CloudAttach's kept cards go the same way.
        function test_forgotten_cloud_cards_go() {
            attach.attach([{ web_url: root.url, name: "plan.docx" }])
            attach.leave(root.a + ";messageid=1797900000001")
            attach.attach([{ web_url: root.url, name: "plan.docx" }])
            attach.leave(root.b)
            attach.forget(root.a)
            compare(Object.keys(attach.kept), [root.b])
            attach.forget("")
            compare(attach.kept, ({}))
        }

        // Link settings applied in A, the same file picked in B before the
        // answer: the link is A's card's, and B's card isn't touched.
        function test_a_link_answer_is_its_own_cards() {
            const linkFile = { name: "plan.docx", kind: "docx", object_url: root.url, site_url: "https://contoso.sharepoint.com/personal/x", list_id: "l", unique_id: "u" }
            attach.attach([{ web_url: root.url, name: "plan.docx" }])
            answer({ file: linkFile })
            attach.applyLink(root.url, 1, false, "", "")
            const forA = filesBackend.asked.length - 1
            verify(filesBackend.asked[forA].endsWith(":attach_link"))
            attach.leave(root.a)
            attach.attach([{ web_url: root.url, name: "plan.docx" }])
            answer({ file: linkFile })
            filesBackend.driveActionDone(filesBackend.asked[forA], JSON.stringify({ url: "https://contoso.sharepoint.com/:w:/a-link", share_id: "s1", scope: "organization" }), "")
            compare(attach.pending.length, 1)
            compare(!!attach.pending[0].linking, false)
            compare(attach.pending[0].file.share_url || "", "")
            compare(attach.kept[root.a][0].linking, false)
            compare(attach.kept[root.a][0].file.share_url, "https://contoso.sharepoint.com/:w:/a-link")
        }
        // The open chat deleted or left: what its box held isn't kept for it.
        function test_a_deleted_or_left_open_chat_keeps_nothing() {
            let dropped = []
            const f = c => { dropped = dropped.concat([c]) }
            kept.removed.connect(f)
            kept.keep(root.a + ";messageid=1797900000001", root.box)
            fakeChats.chatRemoved(root.a)
            kept.removed.disconnect(f)
            compare(dropped, [root.a])
            compare(kept.boxes, ({}))
            // Left as well.
            kept.removed.connect(f)
            fakeChats.chatLeft(root.b)
            kept.removed.disconnect(f)
            compare(dropped, [root.a, root.b])
            verify(kept.belongs(root.a + ";messageid=1797900000001", root.a))
        }
    }
}
