// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// A call's People picker number row and highlight (desktop/qml/people_picker.mjs,
// TASK-0568), as Teams 26304's picker shows them. `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import * as P from "../qml/people_picker.mjs";

const number = { mri: "4:+18055550100", display: "+1 805-555-0100" };
const user = { mri: "8:orgid:9edcc62f-2f4b-4f55-bbf9-02c7cbaadbb5", name: "OST Test 3", detail: "OST-TEST3" };

test("an E.164 number's row waits for the lookup, as Teams' row comes with it", () => {
    assert.equal(P.numberRow(number, null, "8055550100"), null);
    // An answer for other text or another number doesn't count.
    assert.equal(P.numberRow(number, { q: "805555010", mri: number.mri, person: null }, "8055550100"), null);
    assert.equal(P.numberRow(number, { q: "8055550100", mri: "4:+1805", person: null }, "8055550100"), null);
});

test("a number that is no one's is the number row", () => {
    assert.deepEqual(P.numberRow(number, { q: "8055550100", mri: number.mri, person: null }, "8055550100"),
                     { kind: "phone", mri: number.mri, name: "+1 805-555-0100" });
});

test("a Teams user's number shows that person, who is rung", () => {
    assert.deepEqual(P.numberRow(number, { q: "8055550100", mri: number.mri, person: user }, "8055550100"),
                     { kind: "person", mri: user.mri, name: "OST Test 3", detail: "OST-TEST3" });
    // Only a work account takes the number's place.
    assert.equal(P.numberRow(number, { q: "x", mri: number.mri, person: { mri: "8:live:.cid.1", name: "a" } }, "x").kind, "phone");
});

test("text that isn't an E.164 number shows at once, as typed (Teams' pstnUser row)", () => {
    const john = { mri: "4:5646.363", display: "564-6363" };
    assert.deepEqual(P.numberRow(john, null, "john.doe"), { kind: "phone", mri: "4:5646.363", name: "564-6363" });
    const ext = { mri: "4:8055550100;ext=5", display: "(805) 555-0100 ext. 5" };
    assert.equal(P.numberRow(ext, null, "8055550100 ext 5").kind, "phone");
    assert.equal(P.numberRow(null, null, "x"), null);
    assert.equal(P.numberRow({ mri: "" }, null, "x"), null);
});

test("the first option is active but drawn highlighted only after the arrow keys", () => {
    assert.equal(P.highlighted(0, 0, false), false);
    assert.equal(P.highlighted(1, 1, true), true);
    assert.equal(P.highlighted(0, 1, true), false);
    assert.equal(P.e164Mri("4:+167883783"), true);
    assert.equal(P.e164Mri("4:167883783"), false);
    assert.equal(P.e164Mri("4:+1;ext=2"), false);
});
