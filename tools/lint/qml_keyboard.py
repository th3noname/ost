#!/usr/bin/env python3
# SPDX-FileCopyrightText: Copyright the OST contributors
# SPDX-License-Identifier: MIT
"""Pointer-only buttons in the QML: each must also work by keyboard (TASK-0857).

An Item made into a button with a TapHandler (onTapped / onSingleTapped) or a
MouseArea (onClicked / onPressed / onReleased), instead of a Control, gets
none of what a Control gives for free: Tab doesn't reach it, Enter and Space
do nothing, and a screen reader doesn't know it's a button. For each such
item (the handler's parent, or the MouseArea itself) this checks that it, or
the component it is an instance of, has:

- focus:  `activeFocusOnTab:` (not literally false), or `focusPolicy:`;
- keys:   Enter/Return and Space handled (`Keys.onReturnPressed` or
          `Keys.onEnterPressed`, and `Keys.onSpacePressed`, or a
          `Keys.onPressed` / `Keys.onReleased` handler naming the keys);
- role:   `Accessible.role:`;
- name:   `Accessible.name:` (on the item, its component's root, or on
          every instance of its component).

Not every button is a Tab stop: Teams and Fluent move focus with the arrow
keys inside a group (a toolbar, a menu, a tab list, a list or a grid), with
one Tab stop for the group. An item inside such a group (a RovingRow or a
RovingColumn, or an enclosing object that takes focus and handles the arrow
keys or the keys for its items) has its focus and keys from it, and still
needs its role and name.

Not checked: Controls (Button, ItemDelegate, MenuItem…: they handle the keys
themselves), handlers turned off with a literal `enabled: false`, and
handlers that don't take the left button (a right-click menu). A decorative
or pointer-only item is exempt with a comment on the handler's line, the line
above it, or in the item itself:

    // keyboard: <why it needs no keyboard access>

An exemption without a reason is a finding of its own.

The count per file may only shrink: tools/lint/qml-keyboard-baseline.json
holds each file's count, and a file above it fails. A file below it only
gets a notice (the baseline can drop; `--update` lowers it): the merge loop
merges PRs whose CI ran against an older baseline, and a PR that removes a
pointer-only button must not turn main's Lint red for the next one. The
fix batches lower the baseline on purpose.

Usage: tools/lint/qml_keyboard.py            check against the baseline
       tools/lint/qml_keyboard.py --report   every finding, and the count by file
       tools/lint/qml_keyboard.py --update   write the baseline from the tree
"""

import argparse
import functools
import json
import os
import re
import sys

ROOT = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
QML = os.path.join(ROOT, "desktop", "qml")
BASELINE = os.path.join(ROOT, "tools", "lint", "qml-keyboard-baseline.json")

# Qt Quick Controls that handle focus and keys themselves (or aren't buttons).
CONTROLS = {
    "AbstractButton",
    "Button",
    "CheckBox",
    "CheckDelegate",
    "ComboBox",
    "DelayButton",
    "ItemDelegate",
    "MenuBarItem",
    "MenuItem",
    "RadioButton",
    "RadioDelegate",
    "RoundButton",
    "Slider",
    "SpinBox",
    "Switch",
    "SwitchDelegate",
    "SwipeDelegate",
    "TabButton",
    "TextArea",
    "TextEdit",
    "TextField",
    "TextInput",
    "ToolButton",
}

EXEMPT = re.compile(r"//\s*keyboard:(.*)$", re.M)

# Attached properties that can be written as a group (`Keys { onPressed: … }`).
GROUPED = {"Accessible", "Keys", "KeyNavigation"}

# KeyNavigation's properties that lead the focus somewhere (not `priority`).
KEYNAV = r"(?:^|[;{\s])KeyNavigation\.(?:left|right|up|down|tab|backtab)\s*:"


def scan(src):
    """The QML objects in `src`: [{type, start, end, parent, children, inline}]
    in source order. An object is `Type {` (a capitalised, possibly dotted name
    before the brace); `component Name: Type {` records Name in `inline`.
    Strings, template literals, comments and regular expressions are skipped,
    and JavaScript braces are not objects."""
    n, i, stack, objs = len(src), 0, [], []
    while i < n:
        c = src[i]
        if src.startswith("//", i):
            j = src.find("\n", i)
            i = n if j < 0 else j
            continue
        if src.startswith("/*", i):
            j = src.find("*/", i + 2)
            i = n if j < 0 else j + 2
            continue
        if c == "/":
            k = i - 1
            while k >= 0 and src[k] in " \t":
                k -= 1
            if k < 0 or src[k] in "(,=:[!&|?{};\n+-*%<>~^" or src[max(0, k - 5) : k + 1].endswith("return"):
                j, cls = i + 1, False
                while j < n and src[j] != "\n":
                    if src[j] == "\\":
                        j += 2
                        continue
                    if src[j] == "[":
                        cls = True
                    elif src[j] == "]":
                        cls = False
                    elif src[j] == "/" and not cls:
                        break
                    j += 1
                i = j + 1
                continue
        if c in "\"'`":
            i += 1
            while i < n and src[i] != c:
                if src[i] == "\\":
                    i += 1
                i += 1
            i += 1
            continue
        if c == "{":
            # (A comment between the type and its brace is whitespace.)
            pre = strip_comments(src[max(0, i - 400) : i])
            m = re.search(r"(?:^|[\s;:{(,\[])([A-Z]\w*(?:\.[A-Z]\w*)*)\s*$", pre)
            obj = bool(m) and not re.search(r"(=>|\)|=)\s*$", pre)
            inline = None
            if obj:
                ic = re.search(r"\bcomponent\s+(\w+)\s*:\s*" + re.escape(m.group(1)) + r"\s*$", pre)
                inline = ic.group(1) if ic else None
            stack.append((i, obj, m.group(1) if obj else None, inline))
        elif c == "}" and stack:
            start, obj, typ, inline = stack.pop()
            if obj:
                objs.append({"type": typ, "start": start, "end": i, "inline": inline})
        i += 1
    objs.sort(key=lambda o: o["start"])
    for k, o in enumerate(objs):
        o["parent"] = None
        o["children"] = []
        for j in range(k - 1, -1, -1):
            if objs[j]["start"] < o["start"] and o["end"] < objs[j]["end"]:
                o["parent"] = j
                objs[j]["children"].append(k)
                break
    for o in objs:
        own, pos = [], o["start"] + 1
        for ch in o["children"]:
            own.append(src[pos : objs[ch]["start"]])
            pos = objs[ch]["end"] + 1
        own.append(src[pos : o["end"]])
        o["raw"] = "".join(own)
        o["text"] = strip_comments(o["raw"])
    for o in objs:
        # A grouped attached property (`Accessible { role: …; name: … }`) is the
        # parent's own `Accessible.role: …; Accessible.name: …`.
        if o["type"] in GROUPED and o["parent"] is not None:
            flat = re.sub(r"(^|[;{\n])(\s*)(\w+)(\s*:)", r"\1\2" + o["type"] + r".\3\4", o["text"])
            objs[o["parent"]]["text"] += "\n" + flat
    return objs


def skip_string(text, i):
    """The index just past the string literal that starts at text[i]."""
    q, i = text[i], i + 1
    while i < len(text) and text[i] != q:
        i += 2 if text[i] == "\\" else 1
    return i + 1


def strip_comments(text, strings=True):
    """`text` without // and /* */ comments; strings (with a "//" in a URL,
    say) are kept as they are, or with `strings` False left out too."""
    out, i, n = [], 0, len(text)
    while i < n:
        c = text[i]
        if c in "\"'`":
            j = skip_string(text, i)
            out.append(text[i:j] if strings else '""')
            i = j
        elif text.startswith("//", i):
            j = text.find("\n", i)
            i = n if j < 0 else j
        elif text.startswith("/*", i):
            j = text.find("*/", i + 2)
            i = n if j < 0 else j + 2
        else:
            out.append(c)
            i += 1
    return "".join(out)


def braced(rest):
    """`rest` up to the brace that closes its first `{`, skipping braces in
    strings."""
    depth, i, n = 0, 0, len(rest)
    while i < n:
        c = rest[i]
        if c in "\"'`":
            i = skip_string(rest, i)
            continue
        depth += c == "{"
        depth -= c == "}"
        i += 1
        if c == "}" and depth == 0:
            break
    return rest[:i]


# (Asked of the same objects again and again as the walks go up to their
# groups: kept, the check of the tree takes a fifth of the time.)
@functools.cache
def binding(text, name):
    """The text of `name: …` in an object's own text (to the end of the line,
    or of the braced block it opens), or None."""
    m = re.search(r"(?:^|[;{\s])" + re.escape(name) + r"\s*:", text)
    if not m:
        return None
    rest = text[m.end() :].lstrip(" \t")
    if rest.startswith("\n"):
        # (The expression starts on the next line.)
        rest = rest.lstrip()
    line, _, after = rest.partition("\n")
    if "{" in line:
        return braced(rest)
    nxt = after.lstrip()
    if line.rstrip().endswith(("=>", ")")) and nxt.startswith("{"):
        # (`e =>` or `function (e)` with its body's brace on the next line.)
        return line + "\n" + braced(nxt)
    return line


def keys_setting(text):
    """True / False for an explicit `Keys.enabled: true|false`, else None."""
    v = binding(text, "Keys.enabled")
    v = v.strip().split(";")[0].strip() if v is not None else None
    return {"true": True, "false": False}.get(v)


def parts(text, keys_on=None):
    """Which of focus, keys, role and name an object's own text provides.
    `keys_on` is Keys.enabled as decided further out (an instance's own
    setting wins over its component's); None: the text's own."""
    got = set()
    focus = binding(text, "activeFocusOnTab")
    policy = binding(text, "focusPolicy")
    if (
        (focus is not None and focus.strip().split(";")[0].strip() != "false")
        # (A focus policy counts when it lets Tab in: not NoFocus, ClickFocus or WheelFocus.)
        or (policy is not None and re.search(r"\bQt\.(TabFocus|StrongFocus)\b", policy))
        or re.search(KEYNAV, text)
    ):
        got.add("focus")
    handlers = " ".join(filter(None, (binding(text, "Keys.onPressed"), binding(text, "Keys.onReleased"))))
    enter = (
        binding(text, "Keys.onReturnPressed") is not None
        or binding(text, "Keys.onEnterPressed") is not None
        or re.search(r"Key_(Return|Enter)\b", handlers)
    )
    space = binding(text, "Keys.onSpacePressed") is not None or re.search(r"Key_Space\b", handlers)
    if keys_on if keys_on is not None else not keys_off(text):
        # (Enter and Space may come from a component and its instance apart.)
        got |= {"enter"} if enter else set()
        got |= {"space"} if space else set()
        if enter and space:
            got.add("keys")
    if binding(text, "Accessible.role") is not None:
        got.add("role")
    if binding(text, "Accessible.name") is not None:
        got.add("name")
    return got


def keys_off(text):
    """Whether an object turns its key handlers off (`Keys.enabled: false`)."""
    v = binding(text, "Keys.enabled")
    return v is not None and v.strip().split(";")[0].strip() == "false"


def focus_off(text):
    """Whether an object turns Tab focus off itself (`activeFocusOnTab: false`, or
    `focusPolicy: Qt.NoFocus`) without another way in (KeyNavigation)."""
    focus = binding(text, "activeFocusOnTab")
    policy = binding(text, "focusPolicy")
    # (A policy that doesn't let Tab in, NoFocus, ClickFocus or WheelFocus, turns it off.)
    off = (focus is not None and focus.strip().split(";")[0].strip() == "false") or (
        policy is not None and not re.search(r"\bQt\.(TabFocus|StrongFocus)\b", policy)
    )
    return off and not re.search(KEYNAV, text)


ACTIONS = {"TapHandler": ("onTapped", "onSingleTapped"), "MouseArea": ("onClicked", "onPressed", "onReleased")}


def is_button_handler(o, base=None, text=None):
    """A TapHandler or MouseArea (or a local component made from one: `base`)
    that acts on a left click. The action must be the object's own binding;
    `text` (its own and its components' bindings, its own first) decides
    `enabled` and `acceptedButtons`."""
    base = base or o["type"]
    if base not in ACTIONS or not any(binding(o["text"], h) is not None for h in ACTIONS[base]):
        return False
    t = o["text"] if text is None else text
    enabled = binding(t, "enabled")
    if enabled is not None and enabled.strip().split(";")[0].strip() == "false":
        return False
    buttons = binding(t, "acceptedButtons")
    if buttons is not None:
        mask = buttons.split(";")[0].strip()
        # (A mask continued on the next line, `| Qt.LeftButton`, isn't read whole: no exemption.)
        rest = t[t.find(buttons) + len(buttons) :] if buttons else ""
        continued = re.match(r"\s*\n\s*\|", rest) is not None
        literal = not continued and re.fullmatch(r"Qt\.\w+Button(\s*\|\s*Qt\.\w+Button)*", mask)
        # (Only a mask of Qt's button constants that leaves the left button
        # out exempts it; a binding to a property might hold the left button.)
        if literal and "LeftButton" not in mask and "AllButtons" not in mask:
            return False
    return True


# Groups with roving focus: one Tab stop for the group, arrow keys within it
# (Fluent's toolbars, menus, tab lists, lists and grids, as Teams does).
ROVING = {"RovingRow", "RovingColumn"}
ARROW_KEYS = re.compile(r"Key_(Left|Right|Up|Down)\b")
# An object that keeps the keyboard for its items in a way the check can't
# read (a key handler that calls a function, as MenuPopup's does) says so:
GROUP_MARKER = re.compile(r"//\s*keyboard-group:\s*\S")


# Where a Component made once (`Component { id: toolDelegate … }`) is used:
# a view's delegate, a Loader's sourceComponent.
COMPONENT_USES = ("delegate", "sourceComponent")


def component_uses(objs, comp, code):
    """The objects that make the Component `comp` by its id (`delegate: X`,
    `sourceComponent: X`), its own objects' uses left out (a tree's row
    delegate repeating itself for the row's children); None when it has no
    id, isn't used so, or its id is used any other way as well (createObject,
    a property), when where its objects live can't be told."""
    m = re.search(r"(?:^|[;{\s])id\s*:\s*(\w+)", comp["text"])
    if not m:
        return None
    name, at = m.group(1), objs.index(comp)
    uses = 0
    outside = []
    for u in objs:
        for b in COMPONENT_USES:
            v = binding(u["text"], b)
            if v is not None and v.strip().split(";")[0].strip() == name:
                uses += 1
                i = u["parent"]
                while i is not None and i != at:
                    i = objs[i]["parent"]
                if i is None:
                    outside.append(u)
    # (The id's own declaration is one of the references.)
    refs = len(re.findall(r"\b" + re.escape(name) + r"\b", code))
    return outside if outside and refs == uses + 1 else None


def owner(objs, o, tree=None, path=None, seen=()):
    """An enclosing object (same file) that keeps the keyboard for its
    items, so they need no Tab stop of their own: a RovingRow or a
    RovingColumn; an object that takes focus (activeFocusOnTab,
    `focus: true`, or a FocusScope) and moves it with the arrow keys
    (Keys.on<Arrow>Pressed, or a Keys.onPressed / onReleased handler naming
    them); or one marked `// keyboard-group: <how>` whose handler the check
    can't read (MenuPopup: the arrows move, Enter and Space activate the
    row). Any other key handler (a shortcut, Escape) isn't enough. The walk
    stops at an inline component's root: what encloses its declaration isn't
    where its instances live (their own groups count, see
    Tree.instances_all_give). So it does at a Component made once and used
    by its id as views' delegates (or Loaders' sourceComponent): its objects
    live where it is used, so they are in a group when every use is."""
    if o["inline"]:
        return None
    i = o["parent"]
    while i is not None:
        a = objs[i]
        if a["type"] == "Component" and tree is not None and path in tree.files:
            key = (path, i)
            if key in seen:
                return None  # (Two Components making each other's objects.)
            if key not in tree.uses:
                tree.uses[key] = component_uses(objs, a, tree.code(path))
            uses = tree.uses[key]
            if uses is not None:
                groups = [owner(objs, u, tree, path, (*seen, key)) for u in uses]
                return groups[0] if all(g is not None for g in groups) else None
        # (A group made into a component, `Toolbar {}`, is a group through its definition.)
        base, t, raw = (a["type"], a["text"], a["raw"]) if tree is None else tree.group_view(path, a)
        if a["type"] in ROVING or base in ROVING:
            return a
        if GROUP_MARKER.search(raw):
            return a
        handlers = " ".join(filter(None, (binding(t, "Keys.onPressed"), binding(t, "Keys.onReleased"))))
        arrows = ARROW_KEYS.search(handlers) or any(
            binding(t, f"Keys.on{k}Pressed") is not None for k in ("Left", "Right", "Up", "Down")
        )
        focus = (
            "FocusScope" in (a["type"], base)
            or "focus" in parts(t)
            or (binding(t, "focus") or "").strip().startswith("true")
        )
        if arrows and focus and not keys_off(t):
            return a
        if a["inline"]:
            break
        i = a["parent"]
    return None


def line_of(src, pos):
    return src.count("\n", 0, pos) + 1


class Tree:
    """Every QML file's objects, and its components' roots (a file's root is
    component <file name>; `component X: …` is X in that file)."""

    def __init__(self, files):
        self.files = {}
        self.components = {}  # name -> (path, object) for file components
        self.inline = {}  # (path, name) -> object
        self.uses = {}  # (path, Component's index) -> component_uses(), as found
        self.by_root = None  # id(component root) -> its instances (Tree.instances)
        self.stripped = {}  # path -> its code (Tree.code)
        for path, src in files.items():
            objs = scan(src)
            self.files[path] = (src, objs)
            roots = [o for o in objs if o["parent"] is None]
            if roots:
                self.components[os.path.splitext(os.path.basename(path))[0]] = (path, roots[0])
            for o in objs:
                if o["inline"]:
                    self.inline[(path, o["inline"])] = o

    def definition(self, path, typ):
        """The root object of the component `typ` names in `path` (inline
        first, then a file of the same folder), or None."""
        if (path, typ) in self.inline:
            return path, self.inline[(path, typ)]
        if "." in typ:
            # `SettingsParts.Button`: an inline component of another file.
            qual, name = typ.rsplit(".", 1)
            owner = self.components.get(qual.rsplit(".", 1)[-1])
            if owner and (owner[0], name) in self.inline:
                return owner[0], self.inline[(owner[0], name)]
            return None
        return self.components.get(typ)

    def base(self, path, o):
        """(the Qt type a local component comes down to, the bindings of the
        object and of the components it is made from, the object's first)."""
        typ, texts, p, seen = o["type"], [o["text"]], path, set()
        d = self.definition(p, typ)
        while d and id(d[1]) not in seen and d[1] is not o:
            seen.add(id(d[1]))
            texts.append(d[1]["text"])
            p, typ = d[0], d[1]["type"]
            d = self.definition(p, typ)
        if "." in typ and typ.rsplit(".", 1)[-1] in ACTIONS:
            typ = typ.rsplit(".", 1)[-1]  # (`QQ.TapHandler` through `import QtQuick as QQ`)
        return typ, "\n".join(texts)

    def group_view(self, path, o):
        """(base type, bindings, raw text with comments) of an object and the
        components it is made from, the object's first."""
        base, text = self.base(path, o)
        raws, p, typ, seen = [o["raw"]], path, o["type"], set()
        d = self.definition(p, typ)
        while d and id(d[1]) not in seen and d[1] is not o:
            seen.add(id(d[1]))
            raws.append(d[1]["raw"])
            p, typ = d[0], d[1]["type"]
            d = self.definition(p, typ)
        return base, text, "\n".join(raws)

    def tap_component(self, path, o):
        """Whether `o` is an instance of a reusable TapHandler (a file or inline
        component whose root is a TapHandler that acts): its button is the item
        the instance sits in, so it is checked there, not at the definition."""
        d = self.definition(path, o["type"])
        if not d or not (d[1]["parent"] is None or d[1]["inline"]):
            return False
        dbase, dtext = self.base(d[0], d[1])
        if dbase != "TapHandler" or not is_button_handler(d[1], dbase, dtext):
            return False
        # The action comes from the component; the instance's own `enabled` and
        # `acceptedButtons` win (a use site can turn it off or right-click only).
        text = o["text"] + "\n" + dtext
        acting = dict(
            o, text=o["text"] + "\n" + "\n".join(f"{h}: x" for h in ACTIONS["TapHandler"] if binding(dtext, h))
        )
        return is_button_handler(acting, "TapHandler", text)

    def enables_inherited(self, path, o, base, text):
        """Whether `o` is an instance whose own `enabled` / `acceptedButtons`
        turns on the left-click action its component declares but leaves off
        (`enabled: false` there): then it is a button of its own."""
        if base not in ACTIONS or o["type"] == base:
            return False
        if binding(o["text"], "enabled") is None and binding(o["text"], "acceptedButtons") is None:
            return False
        d = self.definition(path, o["type"])
        if not d:
            return False
        dbase, dtext = self.base(d[0], d[1])
        if is_button_handler(d[1], dbase, dtext):
            return False  # (the component is a button already, reported there)
        # The action comes from the component; this object's own bindings decide the rest.
        acting = dict(o, text=o["text"] + "\n" + "\n".join(f"{h}: x" for h in ACTIONS[base] if binding(text, h)))
        return is_button_handler(acting, base, text)

    def provided(self, path, o, seen=None, keys_on=None):
        """What an object, with the components it is an instance of, provides;
        and whether it is (or derives from) a Control. `keys_on`: Keys.enabled
        as set further out (the nearest explicit setting wins)."""
        seen = seen or set()
        own = keys_setting(o["text"])
        keys_on = keys_on if keys_on is not None else own
        d = self.definition(path, o["type"])
        # A local component (`component Button: Rectangle`) shadows the Control
        # of the same name; then its own base decides.
        # (`QQC2.Button` through an import's qualifier is the Control too.)
        got, control = parts(o["text"], keys_on), o["type"].rsplit(".", 1)[-1] in CONTROLS and not d
        if d and id(d[1]) not in seen and d[1] is not o:
            seen.add(id(d[1]))
            more, ctl = self.provided(d[0], d[1], seen, keys_on)
            # The instance's own bindings win: one that turns Tab focus off
            # keeps it off whatever its component sets. (Key handlers add up:
            # QML runs both the component's and the instance's.)
            if focus_off(o["text"]):
                more = more - {"focus"}
            if keys_on is False:
                more = more - {"keys", "enter", "space"}
            got |= more
            if {"enter", "space"} <= got:
                got.add("keys")
            control = control or ctl
        return got, control

    def instances_all_give(self, path, root, part):
        """Whether `root` is a component root whose every instance (at least
        one) provides `part` itself (an Accessible.name per instance, say).
        Instances are found by what their type resolves to, so `Parts.Chip`
        in another file counts as well as `Chip` in its own; one inside a
        keyboard group gives the focus and keys through its group."""
        found = 0
        for p, objs, o in self.instances(root):
            # (An instance inside a keyboard group has its focus and keys from it.)
            grouped = part in ("focus", "keys") and owner(objs, o, self, p) is not None
            if part not in parts(o["text"]) and not grouped:
                return False
            found += 1
        return found > 0

    def instances(self, root):
        """[(path, objects, instance)] for each object whose type resolves to
        the component root `root` (found once for the whole tree)."""
        if self.by_root is None:
            self.by_root = {}
            for p, (_src, objs) in self.files.items():
                for o in objs:
                    d = self.definition(p, o["type"])
                    if d and d[1] is not o:
                        self.by_root.setdefault(id(d[1]), []).append((p, objs, o))
        return self.by_root.get(id(root), [])

    def code(self, path):
        """`path`'s source without its comments and strings."""
        if path not in self.stripped:
            self.stripped[path] = strip_comments(self.files[path][0], strings=False)
        return self.stripped[path]


def findings(tree):
    """[(path, line, kind, detail)]: one per item acting as a button."""
    out, buttons = [], []
    for path, (src, objs) in sorted(tree.files.items()):
        done = set()
        for h in objs:
            base, text = tree.base(path, h)
            if h["inline"] and base == "TapHandler":
                # (An inline TapHandler's definition makes no handler where it is
                # declared; its instances are checked in their items. An inline
                # MouseArea is itself the item, so it is checked as defined.)
                continue
            if (
                not is_button_handler(h, base, text)
                and not tree.enables_inherited(path, h, base, text)
                and not tree.tap_component(path, h)
            ):
                continue
            item_index = h["parent"] if base == "TapHandler" else objs.index(h)
            if item_index is None:
                continue
            item = objs[item_index]
            parent = objs[h["parent"]] if h["parent"] is not None else None
            hline = line_of(src, h["start"])
            line_start = src.rfind("\n", 0, h["start"]) + 1
            line_end = src.find("\n", h["start"])
            near = src[line_start : line_end if line_end >= 0 else len(src)]
            # (The line above counts only as a comment of its own, not one
            # trailing another button.)
            prev_start = src.rfind("\n", 0, max(0, line_start - 1)) + 1
            prev = src[prev_start : max(prev_start, line_start - 1)]
            if prev.strip().startswith("//"):
                near = prev + "\n" + near
            exempt = EXEMPT.search(near) or EXEMPT.search(item["raw"]) or EXEMPT.search(h["raw"])
            key = item_index
            if key in done:
                continue
            if exempt:
                done.add(key)
                if len(exempt.group(1).strip()) < 3:
                    out.append((path, hline, "exemption", "a `// keyboard:` exemption without a reason"))
                continue
            got, control = tree.provided(path, item)
            if control:
                done.add(key)
                continue
            if base == "MouseArea" and parent is not None and item is h:
                pgot, pctl = tree.provided(path, parent)
                if pctl:
                    done.add(key)
                    continue
                # Keys reach the focused item and then its ancestors, not its
                # children: the MouseArea's own key handlers count only when
                # it takes the focus itself; the parent's count either way.
                # (Or the parent forwards its keys to it: `Keys.forwardTo: [hit]`.)
                mid = re.search(r"(?:^|[;{\s])id\s*:\s*(\w+)", item["text"])
                fwd = binding(parent["text"], "Keys.forwardTo") or ""
                forwarded = bool(mid) and re.search(r"\b" + re.escape(mid.group(1)) + r"\b", fwd) is not None
                keys = "keys" in pgot or ("keys" in got and ("focus" in got or forwarded))
                got = (got | pgot) - {"keys"} | ({"keys"} if keys else set())
            if item["parent"] is None or item["inline"]:
                for part in ("focus", "keys", "role", "name"):
                    if part not in got and tree.instances_all_give(path, item, part):
                        got.add(part)
            if not {"focus", "keys"} <= got and owner(objs, item, tree, path):
                got |= {"focus", "keys"}
            missing = [p for p in ("focus", "keys", "role", "name") if p not in got]
            if item["parent"] is None or item["inline"]:
                buttons.append((path, item, set(got) & {"focus", "keys"}, h["type"]))
            done.add(key)
            if missing:
                what = f"{item['type']}{' (component ' + item['inline'] + ')' if item['inline'] else ''}"
                out.append(
                    (path, line_of(src, item["start"]), "button", f"{what} with a {h['type']}: no {', '.join(missing)}")
                )
    # A button component's instance that turns off what the component gives it
    # (`activeFocusOnTab: false`, `Keys.enabled: false`) without a group around it.
    for _path, root, gave, handler in buttons:
        for p, objs, o in tree.instances(root):
            if owner(objs, o, tree, p):
                continue
            lost = [x for x in ("focus", "keys") if x in gave and (focus_off if x == "focus" else keys_off)(o["text"])]
            if lost:
                src = tree.files[p][0]
                out.append(
                    (p, line_of(src, o["start"]), "button", f"{o['type']} (its {handler}): no {', '.join(lost)}")
                )
    return sorted(out)


def load_tree(folder=QML):
    files = {}
    for dirpath, _dirs, names in os.walk(folder):
        for name in names:
            if name.endswith(".qml"):
                p = os.path.join(dirpath, name)
                with open(p, encoding="utf-8") as f:
                    files[os.path.relpath(p, ROOT)] = f.read()
    return Tree(files)


def counts(found):
    c = {}
    for path, *_ in found:
        c[path] = c.get(path, 0) + 1
    return dict(sorted(c.items()))


def compare(current, baseline):
    """(failures, notices): a line per file above its baseline count (those
    fail), and one per file below it (the baseline can drop; those pass)."""
    over, under = [], []
    for path in sorted(set(current) | set(baseline)):
        now, was = current.get(path, 0), baseline.get(path, 0)
        if now > was:
            over.append(f"{path}: {now} pointer-only buttons, the baseline allows {was}")
        elif now < was:
            under.append(f"{path}: {now} pointer-only buttons, the baseline can drop to {now} (it has {was})")
    return "\n".join(over), "\n".join(under)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--report", action="store_true", help="list every finding and the count by file")
    ap.add_argument("--update", action="store_true", help="write the baseline from the tree")
    args = ap.parse_args(argv)
    found = findings(load_tree())
    current = counts(found)
    if args.report:
        for path, line, _kind, detail in found:
            print(f"{path}:{line}: {detail}")
        for path, n in sorted(current.items(), key=lambda x: -x[1]):
            print(f"{n:5d} {path}")
        print(f"{len(found)} in {len(current)} files")
        return 0
    if args.update:
        with open(BASELINE, "w", encoding="utf-8") as f:
            json.dump(current, f, indent=1)
            f.write("\n")
        print(f"qml_keyboard: baseline written, {len(found)} in {len(current)} files")
        return 0
    with open(BASELINE, encoding="utf-8") as f:
        baseline = json.load(f)
    over, under = compare(current, baseline)
    if under:
        print(under)
        print("qml_keyboard: notice: the baseline can drop for these files (tools/lint/qml_keyboard.py --update)")
    if over:
        print(over)
        print("qml_keyboard: pointer-only buttons need focus, Enter/Space and an accessible role and name (TASK-0857)")
        return 1
    print(f"qml_keyboard: {len(found)} pointer-only buttons, none above the baseline")
    return 0


if __name__ == "__main__":
    sys.exit(main())
