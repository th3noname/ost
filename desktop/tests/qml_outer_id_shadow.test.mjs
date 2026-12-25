// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

// An id from outside a nested component, named like a property of the object
// that uses it, is never reached: inside a Component, a delegate or a
// sourceComponent the object's own properties are looked up before the outer
// component's ids, so `quickSender: quickSender` binds the property to itself
// (null) and a handler's `quickSender.send()` calls null (Codex on #848,
// Main.qml's ProfileCard). On main, ComposeBox's own `win` (Main's
// window) hid PostThread's `id: win` in its reply edit box (TASK-0972). In
// the same component, or in a file whose components are Bound, the id wins,
// so `pg: pg` there is fine. `node --test desktop/tests/`.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync, existsSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const qmlDir = join(dirname(fileURLToPath(import.meta.url)), "..", "qml");

// Comments and strings blanked, newlines and lengths kept.
function strip(text) {
  return text.replace(/\/\/[^\n]*|\/\*[\s\S]*?\*\/|"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|`[^`]*`/g, (m) =>
    m.replace(/[^\n]/g, " "),
  );
}

// The properties and signals a QML type declares on its root object (its
// own file's; enough to tell a name it shadows).
const declared = new Map();
function declaredProperties(type, dir) {
  const file = join(dir, `${type}.qml`);
  if (!declared.has(file)) {
    const names = new Set();
    if (existsSync(file)) {
      let depth = 0;
      for (const m of strip(readFileSync(file, "utf8")).matchAll(/\{|\}|\b(?:property\s+(?:<[^>]*>\s*)?[\w.<>]+|signal)\s+(\w+)/g)) {
        if (m[0] === "{") depth += 1;
        else if (m[0] === "}") depth -= 1;
        else if (depth === 1) names.add(m[1]);
      }
    }
    declared.set(file, names);
  }
  return declared.get(file);
}

// Where an object starts its own component: a Component's child, a
// delegate, a sourceComponent (and the other component-valued properties),
// a Repeater's or Instantiator's default delegate, an inline component.
const COMPONENT_PROPS = new Set(["delegate", "sourceComponent", "header", "footer", "highlight", "section"]);
const DELEGATE_HOLDERS = new Set(["Repeater", "Instantiator", "ListView", "GridView", "TableView", "PathView"]);

/**
 * The uses, in `text`, of an id from outside the nested component where
 * they're written, by a name the object there declares as a property:
 * [{ line, name, type }].
 */
export function outerIdShadows(text, dir = qmlDir) {
  // A file with `pragma ComponentBehavior: Bound` binds its components to
  // its own context: there its ids win, as in one component (CallWindow's
  // and PreJoin's id: win reached their panes; PostThread, unbound, didn't).
  if (/^\s*pragma\s+ComponentBehavior\s*:\s*Bound\b/m.test(text)) return [];
  const t = strip(text);
  const frames = [{ ctx: 0, type: "", own: new Set() }];
  let contexts = 0;
  const ids = new Map(); // name -> Set of contexts
  const uses = []; // { pos, name, ctx, own, type }
  const token =
    /(?<open>(?:(?<inline>\bcomponent\s+\w+\s*:\s*)|(?<pre>[\w.]+)\s*:\s*)?(?<ty>[A-Z][\w.]*)?\s*\{)|(?<close>\})|(?<=(?:^|[{;\n])[ \t]*)id\s*:\s*(?<id>\w+)|(?<![\w.])(?<word>[a-z_]\w*)\b/g;
  for (const m of t.matchAll(token)) {
    const g = m.groups;
    const top = frames[frames.length - 1];
    if (g.open !== undefined) {
      const ty = g.ty || "";
      let ctx = top.ctx;
      if (ty) {
        const pre = (g.pre || "").split(".").pop();
        const starts =
          !!g.inline ||
          (top.type !== "Component" &&
            (ty === "Component" || COMPONENT_PROPS.has(pre) || (!pre && DELEGATE_HOLDERS.has(top.type))));
        if (starts && ty !== "Component") ctx = ++contexts;
        if (ty === "Component") ctx = ++contexts;
      }
      // A plain block (a function's, a JS object's) is the object it's in.
      frames.push(ty ? { ctx, type: ty.split(".").pop(), own: declaredProperties(ty.split(".").pop(), dir) } : { ...top, block: true });
    } else if (g.close !== undefined) {
      if (frames.length > 1) frames.pop();
    } else if (g.id && !top.block) {
      // (A QML object's id; `{ id: x }` in JavaScript is a key.)
      if (!ids.has(g.id)) ids.set(g.id, new Set());
      ids.get(g.id).add(top.ctx);
    } else if (g.word && top.own.has(g.word)) {
      uses.push({ pos: m.index, name: g.word, ctx: top.ctx, type: top.type });
    }
  }
  const found = [];
  for (const u of uses) {
    const where = ids.get(u.name);
    // (Its own property, the left of a binding: `name:` not followed by more.)
    const after = t.slice(u.pos + u.name.length).match(/^\s*:(?!:)/);
    const before = t.slice(0, u.pos).match(/[{;]\s*$|\n\s*$/);
    if (after && before) continue;
    if (!where || where.has(u.ctx)) continue;
    // (A JavaScript name of the same name, a handler's parameter or a local
    // declared before it in the same statement, is that name: fine.)
    const n = u.name;
    const lead = t.slice(Math.max(0, u.pos - 600), u.pos);
    const rest = t.slice(u.pos).split("\n")[0];
    const statement = lead.slice(lead.search(/\n\s*[\w.]+\s*:[^:]*$/) + 1) + rest;
    // (A JavaScript object's key: `{ teamName: x }`.)
    if (/^\s*:(?!:)/.test(t.slice(u.pos + n.length)) && /[{,]\s*$/.test(lead)) continue;
    const local = new RegExp(
      `(?:^|[^\\w.])${n}\\s*=>|\\([^()]*\\b${n}\\b[^()]*\\)\\s*=>|function\\s*\\w*\\s*\\([^)]*\\b${n}\\b|\\b(?:var|let|const)\\s+${n}\\b|\\bfor\\s*\\(\\s*(?:var|let|const)\\s+${n}\\b`,
    );
    if (local.test(statement)) continue;
    found.push({ line: t.slice(0, u.pos).split("\n").length, name: n, type: u.type });
  }
  return found;
}

const shadowFixture = `
import QtQuick
Item {
    id: mainWindow
    property var paneMessages: []
    Loader {
        sourceComponent: Component {
            Conversation {
                messages: mainWindow.paneMessages
                onSend: text => mainWindow.sendFromPane(text)
            }
        }
    }
}
`;
const sameComponentFixture = `
import QtQuick
Item {
    id: mainWindow
    Conversation {
        messages: mainWindow.paneMessages
        onSend: text => mainWindow.sendFromPane(text)
    }
    Repeater {
        model: 2
        ComposeBox { chatId: callWindow.chatId }
    }
    Item { id: callWindow; property string chatId: "" }
}
`;

test("an outer id a nested component's object shadows is found, in its binding and its handler", () => {
  assert.deepEqual(
    outerIdShadows(shadowFixture).map((f) => [f.line, f.name, f.type]),
    [
      [9, "mainWindow", "Conversation"],
      [10, "mainWindow", "Conversation"],
    ],
  );
});

test("the same id in the same component, or an outer id by another name, is fine", () => {
  assert.deepEqual(outerIdShadows(sameComponentFixture), []);
});

test("in a file whose components are Bound the outer id wins: nothing to find", () => {
  assert.deepEqual(outerIdShadows("pragma ComponentBehavior: Bound\n" + shadowFixture), []);
});

// 0.6.1's case (#848): Main.qml's QuickMessageSender, named in a
// ProfileCard made by a LazyObject's component, where ProfileCard's own
// quickSender property hid it.
const profileCardFixture = `
import QtQuick
Item {
    QuickMessageSender { id: quickSender }
    LazyObject {
        component: Component {
            ProfileCard {
                quickSender: quickSender
                onQuickMessage: (mri, name, text) => quickSender.send(mri, name, text)
            }
        }
    }
}
`;

test("a ProfileCard's quickSender hides Main's QuickMessageSender id in a nested component (#848)", () => {
  assert.deepEqual(
    outerIdShadows(profileCardFixture).map((f) => [f.line, f.name, f.type]),
    [
      [8, "quickSender", "ProfileCard"],
      [9, "quickSender", "ProfileCard"],
    ],
  );
});

test("no QML file uses an outer id its object shadows", () => {
  const found = [];
  for (const f of readdirSync(qmlDir).filter((n) => n.endsWith(".qml"))) {
    for (const s of outerIdShadows(readFileSync(join(qmlDir, f), "utf8"))) found.push(`${f}:${s.line}: ${s.name} (a ${s.type} property)`);
  }
  assert.deepEqual(found, []);
});
