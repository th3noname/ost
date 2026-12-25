// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic
import QtQuick.Window

// Teams' flyout menu (Fluent Menu), as measured in the client:
// - surface: padding 4, radius 4, shadow 16, sized to its widest item;
// - items: 32 tall with a gap of 2, padding 6, radius 4; a 20 px icon,
//   then a 4 px gap, then the label (14/20, NeutralForeground2);
//   hover NeutralBackground1Hover; disabled items #BDBDBD and inert;
// - dividers: 1 px, 4 above and below.
// items: [{ label, icon?, iconColor?, chevron?, dot?, keys?, checked?, endCheck?, separator?,
// heading?, enabled?, submenu?, danger? }] (danger: a red row, colorPaletteRedForeground1 on
// colorPaletteRedBackground1 when hovered, as the recap templates' Delete) (heading: a group's title row, not pickable) (endCheck: Teams' 16 px check at the row's end, 6 in,
// as on More ▸ Record and transcribe ▸ Hide transcript; toggle: a Fluent
// switch row, 36 tall, its 40 x 20 track 8 in and the label at 60, as the
// RTT captions menu's "Live Captions": picking it leaves the menu open);
// picking an enabled row emits picked(index) and closes. A row
// with a submenu (a list of items) opens it beside the list on hover;
// picking there emits subPicked(index, subIndex). A `split` row with a
// submenu is Fluent's MenuSplitGroup (Teams' Mark all as read): the label
// part picks the row, and a 32 px chevron part after a 1 x 20 divider
// opens the submenu on hover or click.
// A `zoom` row is Teams' Zoom row in Settings and more (the main window's
// and every pop-out's, measured on winpc 2026-11-29): 27.33 tall, "Zoom"
// 8 in, and at the right, 8 apart and 8 from the edge, Zoom out, the
// level ("(100)%", the row's `percent`), Zoom in and Reset zoom (24 x
// 23.33 buttons, each its own keyboard stop); a button emits
// zoomPicked("out" | "in" | "reset") and the menu stays open, as Teams'.
// Teams' calendar menus add: `persist` rows that keep the menu open when
// picked (the Filter menu's checkboxes); `group` label rows (14/400, 8 in:
// "I'm the organizer"); `secondary` text at the row's end (Time scale's
// "30 minutes", 12 px #616161); `tag` {fill, stroke} for a category's tag
// glyph at 30 with the label at 56; `outlined` rows (a 0.67 #BDBDBD edge:
// "Filter applied"); and `radioColumn` menus (the view menu: a 16 px
// check 6 in, icons at 26, labels at 52).
// The keyboard, as Teams' Fluent menus take it (measured in Teams,
// 2026-11-27): the menu takes the focus when it opens, on its first row
// (no outline after a click). Down / Up move and wrap; Home / PageUp and
// End / PageDown go to the first and last row; a letter goes to the next
// row whose label starts with it (a row is picked by its own `keys`: the
// message menu's Q, E, F, S, Del, the text menu's Ctrl+C). Enter / Space pick (or open a row's
// submenu); Right opens a submenu on its first row (on a split row it
// first moves to the chevron part) and Left or Esc closes it again. Esc
// closes the menu and Tab / Shift+Tab close it too: Esc and Shift+Tab put
// the focus on the button that opened it (Teams desktop, 2026-11-27: the
// chat list's ··· More list options, a message's ··· More options) and Tab
// goes on past it; a pick, or a menu not opened from a button, gives the
// focus back to where it was.
// A header's buttons come first in the Down / Up order (Teams' right-click
// message menu, measured on Teams desktop 2026-11-27: it opens on Like;
// Down goes Like, Heart, Laugh, Surprised, More reactions, Reply with
// quote...; Up from Like wraps to More actions; Home / End are Like and
// More actions; Left / Right don't move). Hovering a row moves the keyboard there as well. The
// outline (2 px strokeFocus2, 2 px outside the row) shows once a key was
// used. Separators, headings and group labels are skipped; disabled rows
// are stops but can't be picked (Fluent's disabledFocusable).
Popup {
    id: root
    /// The window's theme, typed (one context lookup for the whole file). Not
    /// `th`: views built on this one (or making one) keep their own `th`.
    readonly property Theme fluentTheme: theme
    property var items: []
    signal picked(int index)
    signal subPicked(int index, int subIndex)
    /// A pick in a submenu's own submenu (the new controls' More ▸ View ▸
    /// Gallery size ▸).
    signal subSubPicked(int index, int subIndex, int subSubIndex)
    /// A zoom row's button: "out", "in" or "reset" (the menu stays open).
    signal zoomPicked(string action)
    /// A row with `flyout: true` (a chevron) opens its owner's own popup
    /// beside it on hover, as a submenu would (Teams' Manage notifications):
    /// row is the row item, to place it by; -1 when another row is hovered.
    signal flyoutRequested(int index, Item row)
    /// Teams' View menu style: padding 16, the check mark at the row's end
    /// (16 px, 6 from the right), labels of rows without an icon at 10, and
    /// dividers spanning the surface with 10 px either side.
    property bool viewStyle: false
    /// Teams' new meeting controls' menus (More's list, its submenus and
    /// the controls' right-click menu): View's style with padding 12.67
    /// and 20.67 px dividers; a submenu that would leave the window ends
    /// level with its row's bottom instead.
    property bool newStyle: false
    /// OneDrive's (Fabric) context menu, as Teams' Files apps draw it: no
    /// padding, rows 36 tall with no gap, a 16 px icon 8 in, the label at
    /// 32, a 12 px chevron 8 from the right, 1 px dividers with 4 above and
    /// below; a fixed width (`fabricWidth`).
    property bool fabric: false
    property real fabricWidth: 216.67
    readonly property bool hasIcons: items.some(i => !!i.icon || !!i.image || i.checked !== undefined)
    // Per-menu metrics (defaults: Teams' tab and status menus). The message
    // menu uses label 32, dividers 8.6, a 20 px chevron 5.6 from the right
    // and shortcut letters 8 from the right.
    property real labelInset: -1
    property real separatorHeight: newStyle ? 20.67 : viewStyle ? 16.67 : fabric ? 9 : 5
    property int chevronSize: viewStyle ? 16 : 12
    /// A split row's chevron (16; the message menu's Forward has 20).
    property int splitChevronSize: 16
    property real chevronMargin: viewStyle ? 6 : 8
    property real keysMargin: 6
    // An optional strip above the items (the right-click reactions), with a
    // divider under it. Its `keyItems` (a list of Items, if it has one) are
    // the keyboard's first stops: each takes the focus in turn, shows its
    // outline while `focusRing` is set, and Enter / Space call its
    // activate() (or emit its clicked()).
    property Component header: null
    /// The button that opened the menu: Esc and Shift+Tab put the focus on
    /// it, and Tab goes on from it (Teams' Fluent menus: clicking a trigger
    /// focuses it). Unset, it is the menu's parent when
    /// that is a button (an item with a `clicked` signal, as BarButton or
    /// ChatList's HeaderButton), so a menu inside its button needs nothing.
    property Item opener: null
    /// Closing, until the focus is back (aboutToHide to closed): a host
    /// that shows the opener only while the menu is open (the message
    /// hover bar's ···) keeps it up meanwhile, so the focus can land on it.
    property bool closing: false
    readonly property real labelX: labelInset >= 0 ? labelInset : fabric ? 32 : hasIcons ? 30 : 6
    /// Fluent menus without hasIcons: only rows with an icon leave room
    /// for it (Teams' Pause notifications: "10 minutes" at 6,
    /// "Notifications settings" at 30).
    property bool perItemIcons: false
    /// Item rows this tall (Teams' Write with Copilot Adjust menu: 38);
    /// 0 keeps the default.
    property real rowHeight: 0
    /// A radio column's label (52 after icons; 28 in Teams' post composer
    /// menus, which have none) and the rows' gap (none in those menus).
    property real radioLabelX: 52
    property real rowSpacing: fabric ? 0 : 2
    /// Rows' `tip` under the row, centred, its arrow on top (Teams' title
    /// bar history menus) instead of after it.
    property bool tipBelow: false
    function rowLabelX(i) { var ic = !!i.icon || !!i.image; return radioColumn ? radioLabelX : i.tag ? 56 : checkColumn ? (ic ? 54 : 30) : perItemIcons ? (ic ? 30 : 6) : labelX }
    /// OneDrive's viewer menus (Preview's Share ▾ and ···): a dark Fabric
    /// callout, #1B1A19, padding 4, rows 36 tall with radius 2, #F3F2F1.
    property bool darkCallout: false
    padding: darkCallout ? 4 : newStyle ? 12.67 : viewStyle ? 16.67 : fabric ? 0 : 4
    // Never past the window's edges (Fluent's shift): a menu that doesn't
    // fit where its host put it is pushed inside, so every row can be
    // reached (Qt's default, -1, let it run off the window).
    margins: 0
    /// Rows at least this wide (Teams' More menu and its submenus: 230).
    property real minRowWidth: 0
    /// Labels too long for the widest menu wrap (Fluent's MenuItem, as
    /// Teams desktop's New items ▸ "New message in new window"): the row
    /// grows by a line, its icon and keys stay with the first line.
    property bool wrapLabels: false
    /// Fluent's hasCheckmarks (Teams' tab dropdown): every row keeps a
    /// check column (the 16 px check 8 in), so icons sit at 30 and their
    /// labels at 54, and rows without an icon have their label at 30.
    property bool checkColumn: false
    /// Teams' calendar view menu: the check 6 in, icons at 26, labels at 52.
    property bool radioColumn: false
    /// Submenus' minimum row width; -1: as wide as this menu (Teams' More
    /// menu), 0: their own width (a split row's submenu, Teams' Mark all
    /// as read options).
    property real submenuMinWidth: -1
    // (At most 290 wide, unless the menu asks for more: Teams' More list
    // options is 24rem while it shows "Try it".)
    implicitWidth: fabric ? fabricWidth : Math.min(Math.max(290, minRowWidth), Math.max(widest.value, minRowWidth)) + 2 * padding
    // The rows are made the first time the menu opens (TASK-0484): the
    // app has ~1,400 menus and making all their rows, icons and tooltips
    // took most of start-up. Until then the menu's height comes from its
    // items (as the rows would be), so a host can place it before it
    // opens. Menus with a header are made at once. Rows whose height
    // depends on their text (wrapped labels) are made as the menu is
    // about to show too, and it takes their height then (TASK-0492: the
    // chat list's New items menu held 840 objects at idle).
    property bool built: false
    readonly property bool rowsMade: built || !!header
    function rowHeightOf(m, labelHeight) {
        return m.separator ? separatorHeight : m.zoom ? 27.33 : m.outlined ? 33.33 : rowHeight > 0 && !m.heading ? rowHeight : m.toggle || fabric ? 36
            : wrapLabels && labelHeight !== undefined ? Math.max(32, labelHeight + 12) : 32
    }
    contentHeight: rowsMade ? contentItem.implicitHeight
        : (items || []).reduce((h, m, i) => h + rowHeightOf(m) + (i > 0 ? rowSpacing : 0), 0)
    /// The pointer is over the menu (for menus that open on hover).
    readonly property bool hovered: surfaceHover.hovered
    background: FluentSurface { depth: 16; radius: 4; color: root.darkCallout ? root.fluentTheme.hc("#1B1A19", "#000000") : root.fluentTheme.menu; HoverHandler { id: surfaceHover } }
    // advanceWidth() is a call, not a property: a menu measured before
    // OST Sans finished loading kept the fallback font's narrower widths and
    // elided its labels. Measure again each time the menu opens.
    property int measureRev: 0
    QtObject {
        id: widest
        readonly property real value: {
            root.measureRev
            let w = 0
            for (const i of root.items) {
                if (i.separator) continue
                // A zoom row: "Zoom", then its buttons and level.
                if (i.zoom) { w = Math.max(w, Math.ceil(8 + metrics.advanceWidth(i.label || "") + 16 + 3 * 24 + 4 * 8 + metrics.advanceWidth("(" + (i.percent || 100) + ")%") + 8)); continue }
                let row = (i.toggle ? 60 : root.rowLabelX(i)) + metrics.advanceWidth(i.label || "") + (i.toggle ? 8 : 6)
                // A split row (Teams' Mark all as read): the keys 8.7 after
                // the label, then 8.6 to the 31 px chevron part.
                if (i.split) row += -6 + (i.keys ? 8.7 + keyMetrics.advanceWidth(i.keys) : 0) + 8.6 + 31
                else if (i.keys) row += 24 + keyMetrics.advanceWidth(i.keys)
                if (!i.split && (i.chevron || i.submenu || i.flyout)) row += root.chevronSize + root.chevronMargin
                if (i.endCheck !== undefined) row += 16 + 6
                if (i.endIcon) row += 4 + 20 + 8 - 6
                if (i.secondary) row += 6 + keyMetrics.advanceWidth(i.secondary) + 2
                if (i.pill) row += 8 + pillMetrics.advanceWidth(i.pill) + 12
                w = Math.max(w, row)
            }
            return Math.ceil(w)
        }
    }
    FontMetrics { id: metrics; font.family: root.fluentTheme.font; font.pixelSize: root.fluentTheme.base }
    FontMetrics { id: keyMetrics; font.family: root.fluentTheme.font; font.pixelSize: root.fluentTheme.small }
    FontMetrics { id: pillMetrics; font.family: root.fluentTheme.font; font.pixelSize: 12; font.weight: Font.DemiBold }
    // The open submenu: beside the list (overlapping our padding), its
    // list's top level with the row's top, as Teams' View menu opens them.
    property int subIndex: -1
    /// Take the keyboard while open (see above); false leaves the keys
    /// (and the focus) where they are.
    property bool keyboardNavigation: true
    // keyboard-group: the menu keeps the keyboard for its rows and its header's
    // keyItems: the arrows, Home and End move the current row (keyPressed), and
    // Enter or Space activate it (activate); no row is a Tab stop of its own.
    focus: keyboardNavigation
    /// The keyboard's row (the pointer's too), and on a split row its part
    /// ("chevron": the submenu part).
    property int current: -1
    property string currentPart: ""
    /// Draw the focus outline (a key was used; or opened from the keyboard,
    /// as an owner's Enter on its trigger sets it after open()).
    property bool focusRing: false
    /// The menu a submenu belongs to (null for a menu of its own).
    property var ownerMenu: null
    // The item that had the focus before the menu took it, and the opener
    // (see `opener`) as the menu opened; toOpener: Esc or Shift+Tab closed it.
    property var restoreFocusItem: null
    property var openerFocusItem: null
    property bool toOpener: false
    function isStop(it) { return !!it && !it.separator && !it.heading && !it.group }
    /// The header's keyboard stops (see `header`).
    function headerKeys() {
        const h = headerLoader.item
        return h && h.keyItems ? Array.from(h.keyItems).filter(x => !!x) : []
    }
    // The opener: `opener`, or the parent when it is a button.
    function openerItem() {
        if (opener) return opener
        const p = root.parent
        return p && typeof p.clicked === "function" && p.visible ? p : null
    }
    /// The keyboard's stops in order: [{ i, part }] (part "header": the
    /// header's i-th key item).
    function stops() {
        const s = []
        const hk = headerKeys()
        for (let k = 0; k < hk.length; k++) s.push({ i: k, part: "header" })
        for (let i = 0; i < items.length; i++) {
            const it = items[i]
            if (!isStop(it)) continue
            if (it.zoom) { s.push({ i: i, part: "out" }, { i: i, part: "in" }, { i: i, part: "reset" }); continue }
            s.push({ i: i, part: "" })
            if (it.split && it.submenu) s.push({ i: i, part: "chevron" })
        }
        return s
    }
    function rowAt(i) { built = true; return rowsRepeater.itemAt(i) }
    // Whether the item is inside this menu itself, or in it or its open
    // submenu.
    function ownsDirectly(item) {
        const box = contentItem ? contentItem.parent : null
        for (let p = item; p; p = p.parent) if (p === box) return true
        return false
    }
    function owns(item) { return ownsDirectly(item) || (!!subMenu && subMenu.owns(item)) }
    // The keys are in this menu (not in its submenu): only then its row
    // shows the outline.
    readonly property bool keysHere: opened && !!contentItem && ownsDirectly(contentItem.Window.activeFocusItem)
    // The keyboard's row has the real focus (a screen reader follows it),
    // while the menu has the keyboard; the menu's Keys get the keys from it.
    function focusCurrent() {
        if (!opened || !keyboardNavigation || !contentItem) return
        const w = contentItem.Window.window
        const a = w ? w.activeFocusItem : null
        if (!a || !ownsDirectly(a)) return
        if (currentPart === "header") {
            const h = headerKeys()[current]
            const ht = h || contentItem
            if (ht !== a) ht.forceActiveFocus()
            return
        }
        const r = rowAt(current)
        const target = !r ? contentItem : currentPart === "chevron" && r.chevronItem ? r.chevronItem : r.zoomPart(currentPart) || r.focusItem
        if (target !== a) target.forceActiveFocus()
    }
    // Take the keyboard back (from a submenu, or as a row is hovered).
    function takeKeys() {
        if (!opened || !keyboardNavigation) return
        const w = contentItem.Window.window
        if (!(w && w.activeFocusItem && ownsDirectly(w.activeFocusItem))) contentItem.forceActiveFocus()
        focusCurrent()
    }
    onCurrentChanged: focusCurrent()
    onCurrentPartChanged: focusCurrent()
    onOpened: focusCurrent()
    function goTo(stop) {
        if (!stop) return
        if (subMenu && subMenu.opened && (stop.part === "header" || stop.i !== subIndex)) { subMenu.close(); subIndex = -1 }
        if (hasFlyout) root.flyoutRequested(-1, null)
        current = stop.i
        currentPart = stop.part
    }
    // Enter / Space (and Right on a submenu row): the row's tap.
    function activate(i, part) {
        if (part === "header") {
            const h = headerKeys()[i]
            if (!h || h.enabled === false) return
            if (typeof h.activate === "function") h.activate()
            else if (typeof h.clicked === "function") h.clicked()
            return
        }
        const it = items[i]
        if (!isStop(it) || it.enabled === false) return
        if (it.zoom) { if (part) zoomPicked(part); return }
        if (it.split && part === "chevron") { if (it.submenu) hoverRow(i, rowAt(i), "chevron", true); return }
        if ((it.submenu || it.flyout) && !it.split) { hoverRow(i, rowAt(i), "", true); return }
        if (it.toggle || it.persist) { picked(i); return }
        close(); picked(i)
    }
    // A key press, and a row's `keys` text, as "ctrl+shift+c".
    function chordOf(e) {
        const m = []
        if (e.modifiers & Qt.ControlModifier) m.push("ctrl")
        if (e.modifiers & Qt.AltModifier) m.push("alt")
        if (e.modifiers & Qt.ShiftModifier) m.push("shift")
        if (e.modifiers & Qt.MetaModifier) m.push("meta")
        const k = (e.key >= Qt.Key_A && e.key <= Qt.Key_Z) || (e.key >= Qt.Key_0 && e.key <= Qt.Key_9) ? String.fromCharCode(e.key).toLowerCase()
            : e.key >= Qt.Key_F1 && e.key <= Qt.Key_F35 ? "f" + (e.key - Qt.Key_F1 + 1)
            : e.key === Qt.Key_Delete ? "del" : (e.text || "").toLowerCase()
        return m.sort().concat([k]).join("+")
    }
    function chordOfKeys(text) {
        const p = text.toLowerCase().split("+").map(x => x.trim())
        const k = p.pop()
        return p.map(x => x === "control" ? "ctrl" : x).sort().concat([k === "delete" ? "del" : k]).join("+")
    }
    function ownRow(e) {
        const c = chordOf(e)
        return items.findIndex(t => isStop(t) && t.enabled !== false && typeof t.keys === "string" && t.keys.length > 0 && chordOfKeys(t.keys) === c)
    }
    function handlesKey(e) {
        if (e.key !== Qt.Key_Escape && ownRow(e) >= 0) return true
        if (e.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) return false
        switch (e.key) {
        case Qt.Key_Escape:
            return !(e.modifiers & Qt.ShiftModifier)
        case Qt.Key_Up: case Qt.Key_Down: case Qt.Key_Left: case Qt.Key_Right:
        case Qt.Key_Home: case Qt.Key_End: case Qt.Key_PageUp: case Qt.Key_PageDown:
        case Qt.Key_Return: case Qt.Key_Enter: case Qt.Key_Space: case Qt.Key_Tab: case Qt.Key_Backtab:
            return true
        }
        return e.text.length === 1 && e.text.trim().length === 1
    }
    function keyPressed(e) {
        const rtl = Qt.application.layoutDirection === Qt.RightToLeft
        const forward = rtl ? Qt.Key_Left : Qt.Key_Right, back = rtl ? Qt.Key_Right : Qt.Key_Left
        if (e.key === Qt.Key_Escape) { toOpener = true; close(); return }
        // A row's own key (the message menu's Q, E, F, S, P, U and Del, the
        // text menu's Ctrl+C): that row is picked.
        const own = ownRow(e)
        if (own >= 0) { current = own; currentPart = ""; activate(own, ""); return }
        if (e.key === Qt.Key_Tab || e.key === Qt.Key_Backtab) {
            let top = root
            while (top.ownerMenu) top = top.ownerMenu
            const backwards = e.key === Qt.Key_Backtab || (e.modifiers & Qt.ShiftModifier)
            const prev = top.openerFocusItem || top.restoreFocusItem
            // Shift+Tab: on the opener (or back where the focus was).
            top.toOpener = backwards
            top.close()
            // Teams: Tab goes on to what follows the trigger.
            if (!backwards && prev && prev.Window.window) {
                const next = prev.nextItemInFocusChain(true)
                if (next && next !== prev) next.forceActiveFocus(Qt.TabFocusReason)
            }
            return
        }
        focusRing = true
        const s = stops()
        if (!s.length) return
        const k = s.findIndex(t => t.i === current && t.part === currentPart)
        const it = currentPart === "header" ? null : items[current]
        switch (e.key) {
        case Qt.Key_Down: goTo(s[k < 0 ? 0 : (k + 1) % s.length]); return
        case Qt.Key_Up: goTo(s[k < 0 ? s.length - 1 : (k - 1 + s.length) % s.length]); return
        case Qt.Key_Home: case Qt.Key_PageUp: goTo(s[0]); return
        case Qt.Key_End: case Qt.Key_PageDown: goTo(s[s.length - 1]); return
        case Qt.Key_Return: case Qt.Key_Enter: case Qt.Key_Space: if (k >= 0) activate(current, currentPart); return
        }
        if (e.key === forward) {
            if (!it || it.enabled === false) return
            if (it.split) { if (currentPart !== "chevron") { if (it.submenu) currentPart = "chevron" } else activate(current, "chevron") }
            else if (it.submenu || it.flyout || it.chevron) activate(current, "")
            return
        }
        if (e.key === back) {
            if (it && it.split && currentPart === "chevron") currentPart = ""
            else if (ownerMenu) close()
            return
        }
        // Typeahead: the next row (after this one, wrapping) whose label
        // starts with the letter.
        const ch = e.text.toLowerCase()
        const rows = s.filter(t => t.part === "")
        const from = currentPart === "header" ? -1 : rows.findIndex(t => t.i === current)
        for (let n = 1; n <= rows.length; n++) {
            const t = rows[(from + n) % rows.length]
            if ((items[t.i].label || "").charAt(0).toLowerCase() === ch) { goTo(t); return }
        }
    }
    function restoreFocus() {
        const back = toOpener && !!openerFocusItem
        const p = back ? openerFocusItem : restoreFocusItem
        restoreFocusItem = null
        openerFocusItem = null
        toOpener = false
        if (!p || !keyboardNavigation) return
        const w = p.Window.window
        if (!w) return
        // A pick that moved the focus on purpose keeps it (Esc and
        // Shift+Tab pick nothing: Qt's own Popup may have put the focus
        // back on the item that had it, which isn't the opener).
        const a = w.activeFocusItem
        if (!back && a && a !== w.contentItem && a.visible && !owns(a)) return
        if (p.visible && p.enabled) p.forceActiveFocus()
    }
    function toFirstStop() {
        const s = stops()
        current = s.length ? s[0].i : -1
        currentPart = s.length ? s[0].part : ""
    }
    onAboutToShow: {
        built = true
        measureRev++
        toFirstStop()
        focusRing = false
        if (!ownerMenu) {
            const pw = root.parent ? root.parent.Window.window : null
            const w = pw || (contentItem ? contentItem.Window.window : null)
            const a = w ? w.activeFocusItem : null
            restoreFocusItem = a && !owns(a) ? a : null
            openerFocusItem = openerItem()
            toOpener = false
        }
    }
    /// Open submenus to the left of the list (Teams' More menu).
    property bool submenuLeft: false
    // A submenu is this same menu, made on first use (QML won't nest a
    // type inside itself).
    property var subMenu: null
    function submenu() {
        if (!subMenu) {
            // At least as wide as this menu (Teams' submenus match More's
            // 230), wider when a row needs it.
            subMenu = Qt.createComponent("MenuPopup.qml").createObject(root.contentItem, {
                ownerMenu: root,
                viewStyle: Qt.binding(() => root.viewStyle),
                newStyle: Qt.binding(() => root.newStyle),
                fabric: Qt.binding(() => root.fabric),
                darkCallout: Qt.binding(() => root.darkCallout),
                fabricWidth: Qt.binding(() => root.darkCallout ? root.fabricWidth : 232),
                minRowWidth: Qt.binding(() => root.submenuMinWidth >= 0 ? root.submenuMinWidth : root.width - 2 * root.padding) })
            subMenu.picked.connect(i => {
                var s = root.subIndex, it = subMenu.items[i]
                if (!(it && it.persist)) root.close()
                root.subPicked(s, i)
            })
            // Left or Esc in the submenu: the keyboard is back on its row.
            subMenu.closed.connect(() => root.takeKeys())
            subMenu.subPicked.connect((i, j) => {
                var s = root.subIndex, it = subMenu.items[i] && subMenu.items[i].submenu ? subMenu.items[i].submenu[j] : null
                if (!(it && it.persist)) root.close()
                root.subSubPicked(s, i, j)
            })
        }
        return subMenu
    }
    readonly property bool hasFlyout: items.some(i => i && i.flyout === true)
    function hoverRow(i, rowItem, part, viaKeys) {
        const it0 = items[i]
        // Fluent: the hovered row takes the focus (back from a submenu).
        if (isStop(it0)) { current = i; currentPart = part === "chevron" && it0.split ? "chevron" : it0.zoom ? (part || currentPart || "out") : "" }
        if (!viaKeys) takeKeys()
        // A split row's label part never opens its submenu.
        if (it0 && it0.split && part !== "chevron") {
            if (subMenu) subMenu.close()
            subIndex = -1
            return
        }
        if (it0 && it0.flyout === true && it0.enabled !== false) {
            if (subMenu) subMenu.close()
            subIndex = -1
            root.flyoutRequested(i, rowItem)
            return
        }
        if (hasFlyout) root.flyoutRequested(-1, null)
        if (!subMenu && !(it0 && it0.submenu)) return
        const sub = submenu()
        const it = items[i]
        if (!it || !it.submenu || it.enabled === false) { sub.close(); subIndex = -1; return }
        // The submenu is already open: moving to another submenu row shows
        // that row's list, and Right / Enter on its own row (the pointer
        // back on it) go into it; either way the keys go to its first row,
        // as Teams does.
        const reuse = sub.opened && (subIndex !== i || viaKeys)
        subIndex = i
        const p = rowItem.mapToItem(root.contentItem, 0, 0)
        sub.items = it.submenu
        // Beside the list, or to its left (More, at the window's right).
        // OneDrive's submenus sit 4 px off the list, 4 below the row's top.
        sub.x = root.submenuLeft ? -sub.width : root.contentItem.width + (root.fabric ? 4 : 0)
        // Fluent flips a submenu that would leave the window to the left.
        if (!root.submenuLeft) {
            const ww = root.contentItem.Window.width
            const right = root.contentItem.mapToItem(null, sub.x, 0).x + sub.implicitWidth
            if (ww > 0 && right > ww) sub.x = -sub.implicitWidth - root.padding
        }
        sub.y = p.y + (root.fabric ? 4 : 0)
        if (root.newStyle) {
            // Fluent flips a submenu that won't fit below: its bottom level
            // with the row's bottom (Teams' More ▸ View, ▸ Settings).
            const win = root.contentItem.Window.window
            const top = root.contentItem.mapToItem(null, 0, p.y).y
            if (win && top + sub.implicitHeight > win.height)
                sub.y = p.y + rowItem.height - sub.implicitHeight
        }
        sub.open()
        if (reuse) { sub.toFirstStop(); sub.takeKeys() }
        // Opened from the keyboard: the outline on its first row.
        if (viaKeys || root.focusRing) sub.focusRing = true
        // Once laid out with its rows (its size can lag the new items),
        // keep it on screen: flipped left past the window's right, lifted
        // to end above the window's bottom.
        Qt.callLater(() => {
            if (!sub.opened) return
            var win = root.contentItem.Window.window
            if (!win) return
            if (!root.submenuLeft) {
                var right = root.contentItem.mapToItem(null, sub.x, 0).x + sub.width
                if (right > win.width) sub.x = -sub.width - root.padding
            }
            var top = root.contentItem.mapToItem(null, 0, sub.y).y
            if (top + sub.height > win.height) sub.y = Math.max(-top + sub.y + 8, sub.y - (top + sub.height - win.height) - 8)
        })
    }
    // Fluent's placement, as Teams' ··· menus use it (measured in Teams on
    // the web, 2026-11-29: a chat row's More chat options, a channel row's
    // More channel options, a message's More options): `below-start`, the
    // surface's left edge at its button's left and its top at the button's
    // bottom; `top-start` (its bottom at the button's top) when it doesn't
    // fit below but does above; its end at the button's end when it would
    // leave the window's right; neither fitting, it's kept in the window
    // (Teams' message menu then ends at the window's bottom). Opened at a
    // point (a right-click), the point is the anchor.
    /// The anchor of the last openFor / openAt, in the overlay's
    /// coordinates (null: the host placed the menu itself).
    property var anchorBox: null
    /// Fluent's `below-end`: end-aligned with the button (the quick views'
    /// card More options, measured on Teams web 2026-11-30).
    property bool alignEnd: false
    function overlayOf(item) { return item ? item.Overlay.overlay : null }
    /// Open under (or above) `item`, start-aligned.
    function openFor(item) { openBy(item, 0, 0, item ? item.width : 0, item ? item.height : 0) }
    /// Open at the point (x, y) of `item` (a right-click).
    function openAt(item, x, y) { openBy(item, x, y, 0, 0) }
    function openBy(item, x, y, w, h) {
        built = true
        // (Rows just made are laid out now, so placing counts them.)
        rowsColumn.forceLayout()
        const ov = overlayOf(item)
        if (!ov) { anchorBox = null; open(); return }
        const p = item.mapToItem(ov, x, y)
        anchorBox = { x: p.x, y: p.y, w: w, h: h }
        place()
        open()
        // Once laid out with its rows (its size can lag new items).
        Qt.callLater(place)
    }
    /// Where Fluent puts a surface of w x h by an anchor box (all in the
    /// overlay's coordinates, the overlay ow x oh): { x, y, above }.
    function fluentPlace(b, w, h, ow, oh) {
        let y = b.y + b.h, above = false
        if (y + h > oh) {
            if (b.y - h >= 0) { y = b.y - h; above = true }
            else y = Math.max(0, oh - h)
        }
        let x = b.x
        // `below-end` (alignEnd): the surface's end at the button's end,
        // start-aligned only when that would leave the window's left.
        if (root.alignEnd && b.x + b.w - w >= 0) x = b.x + b.w - w
        else if (x + w > ow) x = b.x + b.w - w >= 0 ? b.x + b.w - w : Math.max(0, ow - w)
        return { x: x, y: y, above: above }
    }
    function place() {
        const ov = overlayOf(root.parent)
        if (!anchorBox || !ov || !root.parent) return
        const w = root.opened && root.width > 0 ? root.width : root.implicitWidth
        const h = root.opened && root.height > 0 ? root.height : root.implicitHeight
        const f = fluentPlace(anchorBox, w, h, ov.width, ov.height)
        const q = root.parent.mapFromItem(ov, f.x, f.y)
        root.x = q.x; root.y = q.y
    }
    // A menu whose view goes away (switching apps hides the chat list)
    // closes, as Teams' menus go with their trigger. Only when something
    // its button is in was hidden (an item still in the window): a button
    // that shows on hover may hide itself as the pointer moves onto its
    // menu.
    Connections {
        target: root.opened && !root.ownerMenu ? root.parent : null
        ignoreUnknownSignals: true
        function onVisibleChanged() {
            const p = root.parent
            if (!p || p.visible) return
            let top = p
            while (top.parent && !top.parent.visible) top = top.parent
            // (A list's row taken out to be made again isn't hidden: the
            // menu stays, as it did.)
            if (top !== p && top.parent) root.close()
        }
    }
    onAboutToHide: closing = true
    onClosed: {
        if (subMenu) subMenu.close()
        if (!ownerMenu) restoreFocus()
        closing = false
    }
    // A persistent pick changes the rows (a checkbox): an open submenu
    // shows its row's new list.
    onItemsChanged: {
        if (subMenu && subMenu.opened && subIndex >= 0) {
            const it = items[subIndex]
            if (it && it.submenu) subMenu.items = it.submenu
            else { subMenu.close(); subIndex = -1 }
        }
        // The rows are made again: the keyboard's row gets the focus back.
        if (opened) Qt.callLater(focusCurrent)
    }
    /// Open row `i`'s submenu as hovering it would (tests).
    function openSubmenuForTest(i) {
        const rows = contentItem.children.filter(c => c.index === i)
        if (rows.length) hoverRow(i, rows[0], "chevron")
    }
    // A zoom row's button (Zoom out, Zoom in, Reset zoom).
    component ZoomPartButton: Rectangle {
        id: zpb
        property string part
        property string icon
        property string label
        property string keys
        /// The zoom row (its index and item).
        property int rowIndex: -1
        property Item rowItem: null
        width: 24; height: 23.33; radius: 4
        color: zph.hovered ? root.fluentTheme.menuHover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: zpb.icon; size: 20; color: root.fluentTheme.onFill(zpb, zph.hovered ? root.fluentTheme.text : root.fluentTheme.textStrong) }
        HoverHandler { id: zph; cursorShape: Qt.PointingHandCursor; onHoveredChanged: if (hovered) root.hoverRow(zpb.rowIndex, zpb.rowItem, zpb.part) }
        TapHandler { onTapped: { root.current = zpb.rowIndex; root.currentPart = zpb.part; root.zoomPicked(zpb.part) } }
        // The keyboard's outline around the button.
        Rectangle {
            visible: root.focusRing && root.keysHere && root.current === zpb.rowIndex && root.currentPart === zpb.part
            x: -2; y: -2; width: parent.width + 4; height: parent.height + 4
            radius: 4; color: "transparent"
            border.width: 2; border.color: root.fluentTheme.dark || root.fluentTheme.highContrast ? "#FFFFFF" : "#000000"
        }
        ToolTip.visible: zph.hovered; ToolTip.delay: 500; ToolTip.text: zpb.label
        activeFocusOnTab: false
        Accessible.role: Accessible.MenuItem
        Accessible.name: zpb.label
        Accessible.description: zpb.keys
        Accessible.onPressAction: root.zoomPicked(zpb.part)
    }
    contentItem: Column {
        id: rowsColumn
        spacing: root.rowSpacing
        focus: true
        // The menu's keys come first: a window's Shortcut (Escape) doesn't
        // take them while it is open.
        // Escape with a modifier closes the menu and still runs its shortcut
        // (Teams: Shift+Esc's Mark all as read asks with the menu open).
        Keys.onShortcutOverride: e => {
            if (!root.keyboardNavigation) return
            if (e.key === Qt.Key_Escape && (e.modifiers & (Qt.ShiftModifier | Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier))) { root.close(); return }
            if (root.handlesKey(e)) e.accepted = true
        }
        Keys.onPressed: e => { if (root.keyboardNavigation && root.handlesKey(e)) { e.accepted = true; root.keyPressed(e) } }
        Loader {
            id: headerLoader
            active: !!root.header
            visible: active
            width: root.width - 2 * root.padding
            sourceComponent: root.header
        }
        Item {
            visible: !!root.header
            width: root.width - 2 * root.padding; height: root.separatorHeight
            Rectangle { anchors.verticalCenter: parent.verticalCenter; x: -root.padding; width: root.width; height: 1; color: root.fluentTheme.divider }
        }
        Repeater {
            id: rowsRepeater
            model: root.rowsMade ? root.items : []
            Item {
                id: row
                required property var modelData
                required property int index
                /// The menu, for the row's parts.
                readonly property var menu: root
                // What the keyboard focuses: the row's accessible item, or
                // a split row's chevron part. A disabled row can't take the
                // focus there, so the row itself does, named for it.
                readonly property Item chevronItem: splitPart
                /// A zoom row's button for a keyboard part.
                function zoomPart(part) { return !row.modelData.zoom ? null : part === "out" ? zoomOutButton : part === "in" ? zoomInButton : part === "reset" ? zoomResetButton : null }
                readonly property Item focusItem: row.on ? hcFill1 : row
                Accessible.role: Accessible.MenuItem
                // (A row's `aria` names it, as Teams' aria-label: "Copy
                // message link" for Copy link; its `title` describes it.)
                Accessible.name: row.modelData.aria || ((row.modelData.label || "") + (row.modelData.pill ? " " + row.modelData.pill : ""))
                Accessible.ignored: row.on || !root.isStop(row.modelData)
                // A row's `title` (Teams' title attribute: "Copy message
                // link", a disabled item's reason): the tooltip at the
                // pointer, on a disabled row too, and the screen reader's
                // description.
                Accessible.description: row.modelData.title || ""
                HoverHandler { id: titleHover; enabled: !!row.modelData.title }
                ToolTip.visible: !!row.modelData.title && titleHover.hovered
                ToolTip.delay: 1000
                ToolTip.text: row.modelData.title || ""
                readonly property bool on: modelData.enabled !== false && !modelData.heading && !modelData.group
                readonly property color ink: !on ? root.fluentTheme.disabled : modelData.danger ? root.fluentTheme.redForeground1 : root.darkCallout ? root.fluentTheme.hc("#F3F2F1", "#FFFFFF") : mh.hovered ? root.fluentTheme.text : root.fluentTheme.textStrong
                width: root.width - 2 * root.padding
                // A divider takes 1 px plus 4 above and below (the column's
                // 2 px gaps count towards those).
                height: root.rowHeightOf(modelData, root.wrapLabels ? rowLabel.implicitHeight : undefined)
                readonly property bool wrapped: height > 32 && root.wrapLabels
                Rectangle {
                    visible: !!row.modelData.separator
                    anchors.verticalCenter: parent.verticalCenter
                    // One physical pixel (Teams' 0.67 CSS px at 150 %); thinner
                    // vanishes at a fractional y on a 100 % display.
                    x: -root.padding; width: root.width; height: root.viewStyle ? Math.max(0.67, 1 / Screen.devicePixelRatio) : 1; color: root.fluentTheme.divider
                }
                // A group's heading (Teams' Controls: "Allow all
                // participants to:", 12/600 #616161, 32 tall, 8 px in).
                Text {
                    visible: !!row.modelData.heading
                    x: 8; anchors.verticalCenter: parent.verticalCenter
                    textFormat: Text.PlainText
                    text: row.modelData.heading || ""
                    font.family: root.fluentTheme.font; font.pixelSize: 12; font.weight: Font.DemiBold
                    color: root.fluentTheme.textSecondary
                    Accessible.role: Accessible.Heading
                    Accessible.name: text
                }
                // A group's label (Teams' calendar Filter > Meetings: "I'm the
                // organizer", 14/400 #242424, 8 px in).
                Text {
                    visible: !!row.modelData.group
                    x: 8; anchors.verticalCenter: parent.verticalCenter
                    textFormat: Text.PlainText
                    text: row.modelData.group || ""
                    font.family: root.fluentTheme.font; font.pixelSize: root.fluentTheme.base
                    color: root.fluentTheme.text
                    Accessible.role: Accessible.Heading
                    Accessible.name: text
                }
                Rectangle {
                    id: hcFill1
                    visible: !row.modelData.separator && !row.modelData.heading && !row.modelData.group
                    anchors.fill: parent; radius: root.darkCallout ? 2 : root.fabric ? 0 : 4
                    color: (mh.hovered || (root.subIndex === row.index && (row.modelData.outlined || (!!row.modelData.submenu && !!root.subMenu && root.subMenu.visible)))) && row.on && !row.modelData.toggle && !row.modelData.split && !row.modelData.zoom ? (root.darkCallout ? root.fluentTheme.hc("#323130", "#1AEBFF") : row.modelData.danger ? root.fluentTheme.redBackground1 : root.fluentTheme.menuHover) : "transparent"
                    border.width: row.modelData.outlined ? 0.67 : 0
                    border.color: root.fluentTheme.hc("#BDBDBD", "#FFFFFF")
                    // A split row: the label part and the chevron part
                    // highlight on their own (Fluent's MenuSplitGroup).
                    Rectangle {
                        visible: !!row.modelData.split
                        width: parent.width - 31; height: parent.height; radius: 4
                        color: mh.hovered && !splitHover.hovered && row.on ? root.fluentTheme.menuHover : "transparent"
                    }
                    Rectangle {
                        id: splitPart
                        visible: !!row.modelData.split
                        anchors.right: parent.right
                        width: 31; height: parent.height; radius: 4
                        color: (splitHover.hovered || root.subIndex === row.index) && row.on ? root.fluentTheme.menuHover : "transparent"
                        Rectangle { width: 1; height: 20; anchors.verticalCenter: parent.verticalCenter; color: root.fluentTheme.divider }
                        FluentIcon {
                            anchors.centerIn: parent; anchors.horizontalCenterOffset: 0.5
                            name: "chevron-right-" + root.splitChevronSize; size: root.splitChevronSize; color: root.fluentTheme.onFill(hcFill1, row.ink)
                        }
                        HoverHandler {
                            id: splitHover; cursorShape: row.on ? Qt.PointingHandCursor : Qt.ArrowCursor
                            onHoveredChanged: if (hovered) root.hoverRow(row.index, row, "chevron")
                        }
                        TapHandler { enabled: row.on; onTapped: root.hoverRow(row.index, row, "chevron") }
                        Accessible.role: Accessible.MenuItem
                        Accessible.name: row.modelData.splitLabel || ""
                    }
                    // The keyboard's outline (Fluent's focus stroke: 2 px
                    // strokeFocus2, 2 px outside the row or the split part).
                    Rectangle {
                        readonly property bool chevronPart: !!row.modelData.split && root.currentPart === "chevron"
                        visible: root.focusRing && root.keysHere && root.current === row.index && root.currentPart !== "header" && !row.modelData.zoom
                        x: (chevronPart ? parent.width - 31 : 0) - 2; y: -2
                        width: (chevronPart ? 31 : row.modelData.split ? parent.width - 31 : parent.width) + 4
                        height: parent.height + 4
                        radius: 4; color: "transparent"
                        border.width: 2; border.color: root.fluentTheme.dark || root.fluentTheme.highContrast ? "#FFFFFF" : "#000000"
                    }
                    // A switch row's track and knob.
                    Rectangle {
                        visible: !!row.modelData.toggle
                        x: 8; y: 8; width: 40; height: 20; radius: 10
                        color: row.modelData.checked ? (mh.hovered ? root.fluentTheme.brandHover : root.fluentTheme.checkedFill) : "transparent"
                        border.color: row.modelData.checked ? "transparent" : (mh.hovered ? root.fluentTheme.text : root.fluentTheme.textStrong)
                        border.width: 0.67
                        Rectangle {
                            width: 14; height: 14; radius: 7
                            anchors.verticalCenter: parent.verticalCenter
                            x: row.modelData.checked ? parent.width - width - 3 : 3
                            color: row.modelData.checked ? root.fluentTheme.hc("white", "#1AEBFF") : (mh.hovered ? root.fluentTheme.text : root.fluentTheme.textStrong)
                        }
                    }
                    // A picture in the icon's place: a person's, a chat's or a
                    // team's (`avatar`: {name, photo, square}), or an app's
                    // (`image`), 20 px (Teams' history menus).
                    Avatar {
                        visible: !!row.modelData.avatar
                        x: 6; anchors.verticalCenter: parent.verticalCenter; size: 20
                        name: row.modelData.avatar ? row.modelData.avatar.name || "" : ""
                        photoId: row.modelData.avatar ? row.modelData.avatar.photo || "" : ""
                        square: !!row.modelData.avatar && !!row.modelData.avatar.square; squareRadius: 4
                    }
                    Image {
                        visible: !!row.modelData.image
                        x: 6; anchors.verticalCenter: parent.verticalCenter; width: 20; height: 20
                        sourceSize: Qt.size(40, 40); asynchronous: true; smooth: true
                        source: row.modelData.image ? Backends.core.appPicture(row.modelData.image) : ""
                    }
                    FluentIcon {
                        visible: !!row.modelData.icon
                        x: row.menu.radioColumn ? 26 : row.menu.checkColumn ? 30 : row.menu.fabric ? 8 : 6; y: row.wrapped ? 6 : (parent.height - height) / 2; size: row.menu.fabric ? 16 : 20
                        name: row.modelData.icon || ""
                        // Teams' new-controls menus turn a hovered row's
                        // glyph brand (Fluent's MenuItem icon hover).
                        color: root.fluentTheme.onFill(hcFill1, row.modelData.iconColor ? row.modelData.iconColor
                                            : row.modelData.checked || (root.newStyle && mh.hovered && row.on) ? root.fluentTheme.brand : row.ink)
                    }
                    // An app's row: its icon (Teams' More actions ▸ app
                    // actions), fetched and kept by the backend.
                    Image {
                        visible: !!row.modelData.image
                        x: 6; y: (parent.height - 20) / 2; width: 20; height: 20
                        sourceSize: Qt.size(40, 40)
                        source: { Backends.core.emoticonsVersion; return row.modelData.image ? Backends.core.appPicture(row.modelData.image) : "" }
                    }
                    FluentIcon {
                        visible: !root.viewStyle && (!row.modelData.icon || root.checkColumn || root.radioColumn) && !row.modelData.toggle && row.modelData.checked === true
                        x: root.radioColumn ? 6 : 8; anchors.verticalCenter: parent.verticalCenter; size: 16
                        name: "checkmark-12"; color: root.fluentTheme.onFill(hcFill1, row.ink)
                    }
                    // An icon at the row's end (Teams' Start reordering
                    // carries the accessibility figure, 8 from the edge).
                    FluentIcon {
                        visible: !!row.modelData.endIcon
                        anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter; size: 20
                        name: row.modelData.endIcon || ""; color: root.fluentTheme.onFill(hcFill1, row.ink)
                    }
                    FluentIcon {
                        visible: row.modelData.endCheck === true
                        anchors.right: parent.right; anchors.rightMargin: 6; y: 8.67; size: 16
                        name: "view-check-16"; color: root.fluentTheme.onFill(hcFill1, row.ink)
                    }
                    FluentIcon {
                        visible: root.viewStyle && !row.modelData.toggle && row.modelData.checked === true
                        anchors.right: parent.right; anchors.rightMargin: 6; y: 8; size: 16
                        name: "view-check-16"; color: root.fluentTheme.onFill(hcFill1, row.ink)
                    }
                    // A category's tag: its fill and outline glyphs at 30.
                    Item {
                        visible: !!row.modelData.tag
                        x: 30; anchors.verticalCenter: parent.verticalCenter; width: 20; height: 20
                        FluentIcon { anchors.fill: parent; name: "tag-20-filled"; size: 20; color: row.modelData.tag ? row.modelData.tag.fill : "transparent" }
                        FluentIcon { anchors.fill: parent; name: "tag-20"; size: 20; color: row.modelData.tag ? row.modelData.tag.stroke : "transparent" }
                    }
                    Text {
                        id: secondaryText
                        visible: !!row.modelData.secondary
                        anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.PlainText
                        text: row.modelData.secondary || ""
                        font.family: root.fluentTheme.font; font.pixelSize: root.fluentTheme.small
                        color: root.fluentTheme.onFill(hcFill1, row.on ? root.fluentTheme.textSecondary : root.fluentTheme.disabled)
                    }
                    // A zoom row's buttons and level (see the top).
                    Row {
                        visible: !!row.modelData.zoom
                        anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter
                        spacing: 8
                        ZoomPartButton { id: zoomOutButton; rowIndex: row.index; rowItem: row; part: "out"; icon: "subtract-20"; label: qsTr("Zoom out"); keys: "Ctrl+-" }
                        Text {
                            anchors.verticalCenter: parent.verticalCenter
                            textFormat: Text.PlainText
                            text: "(" + (row.modelData.percent || 100) + ")%"
                            font.family: root.fluentTheme.font; font.pixelSize: root.fluentTheme.base; lineHeight: 20; lineHeightMode: Text.FixedHeight
                            color: root.fluentTheme.onFill(hcFill1, root.fluentTheme.textStrong)
                            Accessible.role: Accessible.StaticText
                            Accessible.name: qsTr("Zoom %1%").arg(row.modelData.percent || 100)
                        }
                        ZoomPartButton { id: zoomInButton; rowIndex: row.index; rowItem: row; part: "in"; icon: "add-20"; label: qsTr("Zoom in"); keys: "Ctrl+=" }
                        ZoomPartButton { id: zoomResetButton; rowIndex: row.index; rowItem: row; part: "reset"; icon: "page-fit-20"; label: qsTr("Reset zoom"); keys: "Ctrl+0" }
                    }
                    Text {
                        id: rowLabel
                        x: row.modelData.toggle ? 60 : row.modelData.zoom ? 8 : root.viewStyle && !row.modelData.icon && !row.modelData.image ? 10 : root.rowLabelX(row.modelData); y: row.wrapped ? 6 : (parent.height - height) / 2
                        width: parent.width - x - 6 - (secondaryText.visible ? secondaryText.implicitWidth + 8 : 0)
                            - (root.wrapLabels && row.modelData.keys ? 24 + keysText.implicitWidth : 0)
                            - (row.modelData.pill ? pillBadge.width + root.keysMargin + 8 : 0)
                        elide: root.wrapLabels ? Text.ElideNone : Text.ElideRight
                        wrapMode: root.wrapLabels ? Text.Wrap : Text.NoWrap
                        lineHeight: root.wrapLabels ? 20 : 1; lineHeightMode: root.wrapLabels ? Text.FixedHeight : Text.ProportionalHeight
                        textFormat: Text.PlainText
                        text: row.modelData.label || ""
                        font.family: root.fluentTheme.font; font.pixelSize: root.fluentTheme.base
                        color: root.fluentTheme.onFill(hcFill1, row.modelData.toggle ? root.fluentTheme.text : row.ink)
                    }
                    // A colour dot before the chevron (OneDrive's Folder color).
                    Rectangle {
                        visible: !!row.modelData.dot
                        anchors.right: parent.right; anchors.rightMargin: root.chevronMargin + root.chevronSize + 8
                        anchors.verticalCenter: parent.verticalCenter
                        width: 12; height: 12; radius: 6
                        color: row.modelData.dot || "transparent"
                    }
                    FluentIcon {
                        visible: (!!row.modelData.chevron || !!row.modelData.submenu || !!row.modelData.flyout) && row.modelData.chevron !== false && !row.modelData.split
                        anchors.right: parent.right; anchors.rightMargin: root.chevronMargin; anchors.verticalCenter: parent.verticalCenter
                        name: root.viewStyle ? "view-chevron-16" : "chevron-right-" + root.chevronSize; size: root.chevronSize; color: root.fluentTheme.onFill(hcFill1, row.ink)
                    }
                    // An item's badge at the row's end (`pill`: Teams' "Try it"
                    // on Customize view, a Fluent medium Badge: 20 tall,
                    // round, 12/16 semibold white on the brand, 6 in).
                    Rectangle {
                        id: pillBadge
                        visible: !!row.modelData.pill
                        anchors.right: parent.right; anchors.rightMargin: root.keysMargin
                        anchors.verticalCenter: parent.verticalCenter
                        width: pillText.implicitWidth + 12; height: 20; radius: 10
                        color: root.fluentTheme.brandFill
                        Text { id: pillText; anchors.centerIn: parent; textFormat: Text.PlainText; text: row.modelData.pill || ""; font.family: root.fluentTheme.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.fluentTheme.onFill(pillBadge, "white") }
                    }
                    Text {
                        id: keysText
                        // Before a check row's 16 px check (6 either side).
                        anchors.right: parent.right; y: row.wrapped ? 6 + (20 - height) / 2 : (parent.height - height) / 2
                        anchors.rightMargin: row.modelData.split ? 31 + 8.6 : root.keysMargin + (row.modelData.endCheck !== undefined ? 22 : 0)
                        textFormat: Text.PlainText
                        text: row.modelData.keys || ""
                        font.family: root.fluentTheme.font; font.pixelSize: root.fluentTheme.small
                        color: root.fluentTheme.onFill(hcFill1, row.on ? root.fluentTheme.textSecondary : root.fluentTheme.disabled)
                    }
                    HoverHandler {
                        id: mh; cursorShape: row.on ? Qt.PointingHandCursor : Qt.ArrowCursor
                        onHoveredChanged: if (hovered && !splitHover.hovered) root.hoverRow(row.index, row)
                    }
                    // A row's tooltip (`tip`), 10 px after the row, centred
                    // on it, as Teams' Record and transcribe items show it.
                    ToolTip {
                        id: rowTip
                        visible: !!row.modelData.tip && mh.hovered
                        delay: 250
                        topPadding: 4; bottomPadding: 6; leftPadding: 11; rightPadding: 11
                        x: row.menu.tipBelow ? (row.width - implicitWidth) / 2 : row.width + 10
                        y: row.menu.tipBelow ? row.height + 8 : (row.height - implicitHeight) / 2
                        contentItem: Text {
                            textFormat: Text.PlainText
                            text: row.modelData.tip || ""
                            font.family: root.fluentTheme.font; font.pixelSize: 12
                            lineHeight: 16; lineHeightMode: Text.FixedHeight
                            color: root.fluentTheme.text
                        }
                        background: Item {
                            FluentSurface { anchors.fill: parent; depth: 8; radius: 4; color: root.fluentTheme.surface }
                            Rectangle {
                                width: 8.48; height: 8.48; rotation: 45
                                color: root.fluentTheme.surface
                                x: row.menu.tipBelow ? rowTip.implicitWidth / 2 - width / 2 : -width / 2
                                y: row.menu.tipBelow ? -height / 2 : rowTip.implicitHeight / 2 - height / 2
                            }
                        }
                    }
                    TapHandler {
                        enabled: row.on && !row.modelData.zoom
                        onTapped: (ev) => {
                            // A split row's chevron part has its own tap.
                            if (row.modelData.split && ev.position.x > hcFill1.width - 31) return
                            if ((row.modelData.submenu || row.modelData.flyout) && !row.modelData.split) { root.hoverRow(row.index, row); return }
                            if (row.modelData.toggle || row.modelData.persist) { root.picked(row.index); return }
                            root.close(); root.picked(row.index)
                        }
                    }
                    Accessible.role: row.modelData.toggle ? Accessible.CheckBox : row.modelData.zoom ? Accessible.StaticText : Accessible.MenuItem
                    Accessible.checkable: !!row.modelData.toggle
                    Accessible.checked: !!row.modelData.toggle && row.modelData.checked === true
                    // (A row's `aria` names it, as Teams' aria-label: "Copy
                    // message link" for Copy link; its `title` describes it.)
                    Accessible.name: row.modelData.aria || ((row.modelData.label || "") + (row.modelData.pill ? " " + row.modelData.pill : ""))
                    Accessible.description: row.modelData.title || ""
                    enabled: row.on
                }
            }
        }
    }
}
