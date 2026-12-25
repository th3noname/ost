// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// A new meeting's Options pane values and its "not set" notice
// (desktop/qml/new_meeting_options.mjs, TASK-1091). `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import * as O from "../qml/new_meeting_options.mjs";

const tr = { lobby: "Who can bypass the lobby?", record: "Record and transcribe automatically" };

test("each lobby pick is the option's value", () => {
    assert.equal(O.lobbyValue("Only organizers and co-organizers"), "OrganizerOnly");
    assert.equal(O.lobbyValue("People who were invited"), "InvitedUsers");
    assert.equal(O.lobbyValue("People in my org"), "EveryoneInCompanyExcludingGuests");
    assert.equal(O.lobbyValue("People in my org and guests"), "EveryoneInCompany");
    assert.equal(O.lobbyValue("Everyone"), "Everyone");
    assert.equal(O.lobbyValue("nope"), "");
});

test("record on and off, and the organization's default sends nothing", () => {
    assert.equal(O.recordValue("On"), "AutoRecordingAndTranscription");
    assert.equal(O.recordValue("Off"), "Off");
    assert.equal(O.recordValue(O.ORG_DEFAULT), "");
    assert.equal(O.lobbyValue(O.ORG_DEFAULT), "");
});

test("the options not set, by the pane's names", () => {
    assert.equal(O.notSet({ meetingOptions: { failed: ["AutoAdmittedUsers", "AutoRecordAndTranscribeMode"] } }, tr),
        "\u201cWho can bypass the lobby?\u201d, \u201cRecord and transcribe automatically\u201d");
    assert.equal(O.notSet({ meetingOptions: { failed: [] } }, tr), "");
    assert.equal(O.notSet({}, tr), "");
    assert.equal(O.notSet(null, tr), "");
});
