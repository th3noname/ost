// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// roving.mjs, the arrow-key group behind RovingRow and RovingColumn
// (TASK-0857), on stand-in items; tst_roving.qml runs it on real ones.
import { test } from "node:test";
import assert from "node:assert/strict";
import { stops, stopOf, holds, entered, keyPressed } from "../qml/roving.mjs";

// The Qt names roving.mjs reads (Qt's values).
const Q = (globalThis.Qt = {
    Key_Left: 0x01000012, Key_Up: 0x01000013, Key_Right: 0x01000014, Key_Down: 0x01000015,
    Key_Home: 0x01000010, Key_End: 0x01000011, Key_Return: 0x01000004, Key_Enter: 0x01000005,
    Key_Space: 0x20, Key_Tab: 0x01000001, Key_Backtab: 0x01000002,
    ShiftModifier: 0x02000000, ControlModifier: 0x04000000, AltModifier: 0x08000000, MetaModifier: 0x10000000,
    TabFocusReason: 1, BacktabFocusReason: 2,
});

let focus = null;
function item(name, parent, more = {}) {
    const it = { name, parent, visible: true, enabled: true, ...more };
    it.forceActiveFocus = reason => { focus = it; it.reason = reason; };
    return it;
}
function group(names, more = {}) {
    const g = { parent: null, current: null, lastIndex: -1, wrap: false, ...more };
    g.items = names.map(n => item(n, g));
    return g;
}
const key = (k, modifiers = 0, isAutoRepeat = false) => ({ key: Q[k], modifiers, isAutoRepeat });
const press = [];
const pressAction = it => press.push(it.name);

test("stops: a Repeater stands for its items; hidden and disabled ones (by `enabled` or their own `disabled`) are left out", () => {
    const g = group(["a"]);
    const rep = { itemAt: i => [item("r0", g), item("r1", g, { visible: false }), item("r2", g)][i], count: 3 };
    const off = item("off", g, { enabled: false });
    const greyed = item("greyed", g, { disabled: true });
    assert.deepEqual(stops([g.items[0], rep, off, greyed, null]).map(it => it.name), ["a", "r0", "r2"]);
});

test("stopOf and holds look up to the group only", () => {
    const g = group(["a", "b"]);
    const inner = item("icon", g.items[1]);
    assert.equal(stopOf(g, stops(g.items), inner), g.items[1]);
    assert.equal(stopOf(g, stops(g.items), g), null);
    assert.equal(holds(g, inner), true);
    assert.equal(holds(g, item("loose", null)), false);
    assert.equal(holds(g, null), false);
});

test("Right / Left along a toolbar stop at its ends; Home and End", () => {
    const g = group(["bold", "italic", "more"]);
    focus = g.items[0];
    assert.equal(keyPressed(g, key("Key_Right"), focus, false, false, pressAction), true);
    assert.equal(focus.name, "italic");
    keyPressed(g, key("Key_Right"), focus, false, false, pressAction);
    assert.equal(keyPressed(g, key("Key_Right"), focus, false, false, pressAction), true, "taken at the end");
    assert.equal(focus.name, "more", "no wrap");
    keyPressed(g, key("Key_Home"), focus, false, false, pressAction);
    assert.equal(focus.name, "bold");
    assert.equal(focus.reason, Q.BacktabFocusReason);
    keyPressed(g, key("Key_End"), focus, false, false, pressAction);
    assert.equal(focus.name, "more");
    assert.equal(g.current, g.items[2]);
    assert.equal(g.lastIndex, 2);
    assert.equal(keyPressed(g, key("Key_Down"), focus, false, false, pressAction), false, "Down isn't a toolbar's");
    assert.equal(keyPressed(g, key("Key_Left", Q.ControlModifier), focus, false, false, pressAction), false);
});

test("right to left, Left goes on and Right back", () => {
    const g = group(["a", "b"]);
    focus = g.items[0];
    keyPressed(g, key("Key_Left"), focus, false, true, pressAction);
    assert.equal(focus.name, "b");
});

test("a column goes round with wrap", () => {
    const g = group(["activity", "chat", "more"], { wrap: true });
    focus = g.items[2];
    keyPressed(g, key("Key_Down"), focus, true, false, pressAction);
    assert.equal(focus.name, "activity");
    keyPressed(g, key("Key_Up"), focus, true, false, pressAction);
    assert.equal(focus.name, "more");
    assert.equal(keyPressed(g, key("Key_Left"), focus, true, false, pressAction), false, "Left / Right aren't a column's");
});

test("Enter and Space press the focused item; arrows leave a Tab stop beside the group alone", () => {
    const g = group(["tool"]);
    const send = item("send", g);
    press.length = 0;
    assert.equal(keyPressed(g, key("Key_Return"), g.items[0], false, false, pressAction), true);
    assert.equal(keyPressed(g, key("Key_Space"), send, false, false, pressAction), true);
    assert.deepEqual(press, ["tool", "send"]);
    focus = send;
    assert.equal(keyPressed(g, key("Key_Right"), send, false, false, pressAction), false);
    assert.equal(focus, send);
    let clicked = 0;
    const control = item("link", g, { click: () => clicked++ });
    keyPressed(g, key("Key_Enter"), control, false, false, pressAction);
    assert.equal(clicked, 1, "a Control's button is clicked");
    assert.equal(keyPressed(g, key("Key_Return"), item("elsewhere", null), false, false, pressAction), false);
});

test("a held Enter or Space presses once: its repeats are taken, not pressed; a held arrow still moves", () => {
    const g = group(["bold", "italic", "under"]);
    press.length = 0;
    assert.equal(keyPressed(g, key("Key_Return"), g.items[0], false, false, pressAction), true);
    for (const k of ["Key_Return", "Key_Return", "Key_Enter", "Key_Space"])
        assert.equal(keyPressed(g, key(k, 0, true), g.items[0], false, false, pressAction), true, `${k} repeat taken`);
    assert.deepEqual(press, ["bold"], "pressed once, not on, off, on");
    let clicked = 0;
    const control = item("link", g, { click: () => clicked++ });
    keyPressed(g, key("Key_Space", 0, true), control, false, false, pressAction);
    assert.equal(clicked, 0, "a Control's button isn't clicked by a repeat either");
    focus = g.items[0];
    keyPressed(g, key("Key_Right", 0, true), focus, false, false, pressAction);
    keyPressed(g, key("Key_Right", 0, true), focus, false, false, pressAction);
    assert.equal(focus.name, "under", "arrows repeat");
});

test("entering: the current item, the item in a remade one's place, else the first", () => {
    const g = group(["a", "b", "c"]);
    entered(g);
    assert.equal(focus.name, "a");
    g.current = g.items[2];
    entered(g);
    assert.equal(focus.name, "c");
    g.items[2].visible = false;
    entered(g);
    assert.equal(focus.name, "a", "the current item hidden: the first");
    g.items[2].visible = true;
    g.lastIndex = 1;
    g.current = null;
    entered(g);
    assert.equal(focus.name, "b", "made anew (gone): the item in its place");
    g.current = item("let go", null);
    g.lastIndex = 2;
    entered(g);
    assert.equal(focus.name, "c", "let go by its Repeater: the item in its place");
});

test("Tab or Shift+Tab out from an item makes it current, however it got the focus", () => {
    const g = group(["bold", "italic", "more"]);
    g.current = g.items[0];
    // (A menu gave the focus back to More.)
    assert.equal(keyPressed(g, key("Key_Tab"), g.items[2], false, false, pressAction), false, "Qt moves the focus on");
    assert.equal(g.current, g.items[2]);
    assert.equal(g.lastIndex, 2);
    keyPressed(g, key("Key_Backtab", Q.ShiftModifier), g.items[1], false, false, pressAction);
    assert.equal(g.current, g.items[1]);
    keyPressed(g, key("Key_Tab", Q.ShiftModifier), item("send", g), false, false, pressAction);
    assert.equal(g.current, g.items[1], "not from Send, beside the group");
    keyPressed(g, key("Key_Tab", Q.ControlModifier), g.items[0], false, false, pressAction);
    assert.equal(g.current, g.items[1], "not Ctrl+Tab");
});
