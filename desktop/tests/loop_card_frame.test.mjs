// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import test from "node:test";
import assert from "node:assert/strict";
import * as F from "../qml/loop_card_frame.mjs";

// Loop's margin for a canvas this wide (its view parameters' defaults, with
// the calendar's render options: no medium or narrow spacing given).
const loopMargin = w => w < F.NARROW_CANVAS ? 24 : w < 1024 ? 40 : 45;

test("an invitation's notes card gives Loop a canvas under 600 px, so its margins are Teams' 24 px", () => {
    // MeetingForm's card at full width (Math.min(647.5, ...) - 42), and narrower.
    for (const card of [605.5, 600, 560, 420]) {
        const r = F.frameRect(card, 481, true);
        assert.ok(r.width < F.NARROW_CANVAS, `${card}: ${r.width}`);
        assert.equal(loopMargin(r.width), 24);
    }
    // Teams' frame box at +2,+50, 601.5 x 481, with a 1 px border: the page
    // at +3,+51, 599.5 x 479.
    assert.deepEqual(F.frameRect(605.5, 481, true), { x: 3, y: 51, width: 599, height: 479 });
});

test("other Loop cards keep their frame", () => {
    assert.deepEqual(F.frameRect(616.7, 320, false), { x: 2.67, y: 50.7, width: 616.7 - 5.34, height: 320 });
});
