// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import "../qml" as Ost

// An invitation's notes (InviteNotes.qml, TASK-0936): the two race rules
// Codex found on #843, held without a live run.
// - A reply to an earlier event's request (its id's generation), an error
//   included, which carries no calendar id, changes nothing once the form
//   has moved to another event.
// - The event's details arriving (read()) while Add an agenda's notes are
//   being made don't reset them.
// - A read that Add an agenda overtook can't undo what the reservation found.
// - Another window's form (the same invitation, the same generation) doesn't
//   take this one's replies.
Item {
    id: root

    // The backend's notes requests and replies, recorded.
    QtObject {
        id: fakeBackend
        signal callNotesReply(string id, string json)
        property var sent: []
        function callNotesRequest(kind, id, payload) { sent = sent.concat([{ kind: kind, id: id, payload: JSON.parse(payload) }]) }
    }

    Ost.InviteNotes {
        id: notes
        backend: fakeBackend
        possible: true
        active: true
    }
    SignalSpy { id: wanted; target: notes; signalName: "pageWanted" }
    SignalSpy { id: cleared; target: notes; signalName: "pageCleared" }
    // The same invitation in another window's form.
    Ost.InviteNotes {
        id: other
        backend: fakeBackend
        possible: true
        active: true
    }
    SignalSpy { id: otherWanted; target: other; signalName: "pageWanted" }

    TestCase {
        name: "InviteNotes"

        function meeting(uid) {
            return { threadId: "19:meeting_" + uid + "@thread.v2", organizer: "o@t", title: "OST TEST " + uid, joinUrl: "", iCalUid: uid }
        }
        function init() {
            fakeBackend.sent = []
            notes.meeting = meeting("A"); other.meeting = meeting("A")
            notes.reset(); other.reset()
            while (other.gen < notes.gen) other.reset()
            while (notes.gen < other.gen) notes.reset()
            wanted.clear(); cleared.clear(); otherWanted.clear()
        }

        function test_an_earlier_events_late_answer_changes_nothing() {
            // Meeting A's notes asked for; the form moves to meeting B, whose
            // notes are then shown.
            notes.read()
            compare(fakeBackend.sent.length, 1)
            const askedA = fakeBackend.sent[0].id
            compare(fakeBackend.sent[0].kind, "meetingNotes")
            compare(fakeBackend.sent[0].payload.iCalUid, "A")
            notes.meeting = meeting("B")
            notes.reset()
            compare(cleared.count, 1)
            notes.read()
            const askedB = fakeBackend.sent[1].id
            verify(askedA !== askedB)
            fakeBackend.callNotesReply(askedB, JSON.stringify({ url: "https://x/:fl:/b", source: "collab", iCalUid: "B" }))
            compare(notes.phase, "ready")
            compare(notes.url, "https://x/:fl:/b")
            // A's late failure (no calendar id in an error) and a late answer
            // naming A's notes: B stays as it is.
            fakeBackend.callNotesReply(askedA, JSON.stringify({ error: "The collab object service answered 503" }))
            compare(notes.phase, "ready")
            fakeBackend.callNotesReply(askedA, JSON.stringify({ url: "https://x/:fl:/a", source: "collab" }))
            compare(notes.url, "https://x/:fl:/b")
            compare(wanted.count, 1)
            // (The current event's own error still counts.)
            notes.reset(); notes.add()
            fakeBackend.callNotesReply(fakeBackend.sent[fakeBackend.sent.length - 1].id, JSON.stringify({ error: "x" }))
            compare(notes.phase, "error")
        }

        function test_details_arriving_while_notes_are_made_dont_reset_them() {
            // Add an agenda pressed before the event's details are in.
            notes.add()
            compare(notes.phase, "reserving")
            compare(fakeBackend.sent[0].payload.make, "1")
            fakeBackend.callNotesReply(fakeBackend.sent[0].id, JSON.stringify({ create: true, title: "OST TEST A", iCalUid: "A" }))
            compare(notes.phase, "creating")
            compare(wanted.count, 1)
            // The details arrive: nothing is asked again, nothing reset.
            notes.read()
            compare(notes.phase, "creating")
            compare(fakeBackend.sent.length, 1)
            compare(cleared.count, 0)
            // The page made is committed as before.
            notes.created("https://x/:fl:/made", { driveId: "d", itemId: "i" })
            compare(fakeBackend.sent[1].kind, "meetingNotesMade")
            compare(fakeBackend.sent[1].payload.itemId, "i")
            fakeBackend.callNotesReply(fakeBackend.sent[1].id, JSON.stringify({ url: "https://x/:fl:/made?nav=1", source: "made", iCalUid: "A" }))
            verify(notes.committed)
            compare(notes.phase, "creating")
            notes.read()
            compare(fakeBackend.sent.length, 2)
        }

        function test_a_failed_commit_keeps_the_page_and_tries_it_again() {
            notes.add()
            fakeBackend.callNotesReply(fakeBackend.sent[0].id, JSON.stringify({ create: true, title: "OST TEST A", iCalUid: "A" }))
            notes.created("https://x/:fl:/made", { driveId: "d", itemId: "i" })
            fakeBackend.callNotesReply(fakeBackend.sent[1].id, JSON.stringify({ error: "The collab object service answered 500" }))
            verify(notes.commitFailed)
            compare(notes.phase, "creating")
            notes.retryCommit()
            compare(fakeBackend.sent[2].kind, "meetingNotesMade")
            compare(fakeBackend.sent[2].payload.componentUrl, "https://x/:fl:/made")
            verify(!notes.commitFailed)
        }

        function test_a_read_add_an_agenda_overtook_cant_undo_its_notes() {
            // The details are in (a read asked), then Add an agenda before it
            // answers: the reservation finds notes made already.
            notes.read()
            const read = fakeBackend.sent[0].id
            notes.add()
            compare(notes.phase, "reserving")
            const reserve = fakeBackend.sent[1].id
            fakeBackend.callNotesReply(reserve, JSON.stringify({ url: "https://x/:fl:/n", source: "collab", iCalUid: "A" }))
            compare(notes.phase, "ready")
            // The read's late failure, then a late "none": the notes stay.
            fakeBackend.callNotesReply(read, JSON.stringify({ error: "The collab object service answered 503" }))
            compare(notes.phase, "ready")
            fakeBackend.callNotesReply(read, JSON.stringify({ url: "", source: "collab", iCalUid: "A" }))
            compare(notes.phase, "ready")
            compare(notes.url, "https://x/:fl:/n")
        }

        function test_another_windows_form_takes_none_of_this_ones_replies() {
            compare(other.gen, notes.gen)
            notes.add()
            compare(fakeBackend.sent.length, 1)
            fakeBackend.callNotesReply(fakeBackend.sent[0].id, JSON.stringify({ create: true, title: "OST TEST A", iCalUid: "A" }))
            compare(notes.phase, "creating")
            compare(wanted.count, 1)
            // The other form made no request: no page, no second notes file.
            compare(other.phase, "")
            compare(otherWanted.count, 0)
        }

        function test_a_page_that_fails_to_be_made_brings_add_an_agenda_back() {
            notes.add()
            fakeBackend.callNotesReply(fakeBackend.sent[0].id, JSON.stringify({ create: true, title: "OST TEST A", iCalUid: "A" }))
            compare(notes.phase, "creating")
            // Loop's host fails before the page exists: Add an agenda again.
            notes.pageFailed("The page couldn't be made")
            compare(notes.phase, "error")
            verify(!notes.create)
            notes.add()
            compare(notes.phase, "reserving")
            compare(fakeBackend.sent[1].payload.make, "1")
            // (A page already made isn't dropped: its commit is what's tried again.)
            fakeBackend.callNotesReply(fakeBackend.sent[1].id, JSON.stringify({ create: true, title: "OST TEST A", iCalUid: "A" }))
            notes.created("https://x/:fl:/made", { driveId: "d", itemId: "i" })
            notes.pageFailed("late")
            compare(notes.phase, "creating")
        }

        function test_another_events_notes_dont_keep_the_last_title() {
            notes.add()
            fakeBackend.callNotesReply(fakeBackend.sent[0].id, JSON.stringify({ create: true, title: "OST TEST A", iCalUid: "A" }))
            compare(notes.title, "OST TEST A")
            notes.meeting = meeting("B"); notes.reset()
            compare(notes.title, "")
        }
    }
}
