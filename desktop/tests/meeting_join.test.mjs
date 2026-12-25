// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import { test } from "node:test";
import assert from "node:assert/strict";
import { joinThread, joinOrganizer } from "../qml/meeting_join.mjs";

test("a meeting's join link names its chat thread", () => {
    assert.equal(joinThread("https://teams.microsoft.com/l/meetup-join/19%3ameeting_MmRmOWRm%40thread.v2/0?context=%7b%22Tid%22%3a%22x%22%7d"),
        "19:meeting_MmRmOWRm@thread.v2");
    // A channel meeting's: its channel.
    assert.equal(joinThread("https://teams.microsoft.com/l/meetup-join/19%3aabc%40thread.tacv2/1700000000123?context=%7b%7d"), "19:abc@thread.tacv2");
});

test("anything else names no thread", () => {
    assert.equal(joinThread(""), "");
    assert.equal(joinThread(undefined), "");
    assert.equal(joinThread("https://teams.microsoft.com/meet/247095079127960?p=x"), "");
    assert.equal(joinThread("https://teams.microsoft.com/l/meetup-join/%E0%A4%A/0"), "");
    assert.equal(joinThread("https://teams.microsoft.com/l/meetup-join/8%3aorgid%3ax/0"), "");
    assert.equal(joinThread("https://teams.microsoft.com/l/meetup-join/19%3ax%2fy%40thread.v2/0"), "");
});

test("a join link's organizer is its context's Oid and Tid", () => {
    const ctx = encodeURIComponent(JSON.stringify({ Tid: "2716D134-5614-4856-A48D-2002EDD9A570", Oid: "01c4860d-5776-4b16-8736-6a739fcc8b34" }));
    assert.equal(joinOrganizer("https://teams.microsoft.com/l/meetup-join/19%3ameeting_x%40thread.v2/0?context=" + ctx),
        "01c4860d-5776-4b16-8736-6a739fcc8b34@2716d134-5614-4856-a48d-2002edd9a570");
    // (A link without one, one that isn't JSON, and ids that aren't ids.)
    assert.equal(joinOrganizer("https://teams.microsoft.com/meet/226657571070123?p=abc"), "");
    assert.equal(joinOrganizer("https://teams.microsoft.com/l/meetup-join/x/0?context=%7bnot"), "");
    assert.equal(joinOrganizer("https://x/l/meetup-join/x/0?context=" + encodeURIComponent('{"Tid":"t","Oid":"../o"}')), "");
    assert.equal(joinOrganizer(undefined), "");
});
