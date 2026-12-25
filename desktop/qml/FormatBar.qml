pragma ComponentBehavior: Bound
// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtQuick.Controls.Basic

// Teams' formatting bar (simplified-formatting-toolbar, measured on winpc):
// 43 tall; 32 px buttons from x 6, y 9; groups split by a divider in a
// 9 px gap (Teams desktop 26304/26334; 8.7 on winpc's web client); what doesn't fit goes into More options (newMessageCommands-
// more-options), taken from the end, with no divider before the button;
// Discard (or Cancel when editing) at the end. Highlight, font colour and
// font size open Teams' popups above their button; Insert link its link
// popover; Rich style its Heading 1-3 / Paragraph menu.
Item {
    id: root
    /// The window's theme, typed: read it as root.th.<token> (TASK-0666).
    readonly property Theme th: theme
    height: 43
    /// What applies at the cursor (RichText.state).
    property var st: ({})
    property bool editing: false
    /// The channel post composer's bar (measured): Announcement after Code
    /// block, no Discard, the whole 490 for the buttons.
    property bool post: false
    /// (A post's edit has no Announcement, measured 2026-11-24.)
    property bool announcementButton: true
    /// Discard at the end (not in Teams' share dialog's bar, which keeps
    /// the same 458 for its buttons).
    property bool discard: true
    /// The selected text (Insert link's Text to display).
    property string selectedText: ""
    signal command(string op, string arg)
    signal announcementToggled()
    signal discardRequested()
    signal undoRequested()
    signal redoRequested()

    readonly property string styleName: st.heading === 1 ? qsTr("Heading 1") : st.heading === 2 ? qsTr("Heading 2") : st.heading === 3 ? qsTr("Heading 3") : qsTr("Paragraph")
    /// Another bar's groups (the Events form's description: Bold, Italic,
    /// Underline | highlight, colour, size, clear | indents, lists | link).
    property var custom: null
    readonly property var groups: {
        if (custom) return custom
        const g = baseGroups.slice()
        if (post && announcementButton) g.splice(4, 0, [{ k: "announcement", icon: "fmt-announcement", label: qsTr("Announcement") }])
        return g
    }
    readonly property var baseGroups: [
        [{ k: "bold", icon: "fmt-bold", label: qsTr("Bold"), on: !!st.bold }, { k: "italic", icon: "fmt-italic", label: qsTr("Italic"), on: !!st.italic },
         { k: "underline", icon: "fmt-underline", label: qsTr("Underline"), on: !!st.underline }, { k: "strike", icon: "fmt-strike", label: qsTr("Strikethrough"), on: !!st.strike }],
        [{ k: "ul", icon: "fmt-bullets", label: qsTr("Bulleted list"), on: st.list === "ul" }, { k: "ol", icon: "fmt-numbers", label: qsTr("Numbered list"), on: st.list === "ol" }],
        [{ k: "highlight", icon: "fmt-highlight", label: qsTr("Text highlight color"), popup: true }, { k: "color", icon: "fmt-font-color", label: qsTr("Font color"), popup: true },
         { k: "size", icon: "fmt-font-size", label: qsTr("Font size"), popup: true }],
        [{ k: "quote", icon: "fmt-quote", label: qsTr("Quote"), on: !!st.quote }, { k: "link", icon: "fmt-link", label: qsTr("Insert link"), popup: true },
         { k: "codeblock", icon: "fmt-code-block", label: qsTr("Code block"), on: !!st.codeBlock }],
        [{ k: "rich", icon: "fmt-rich-style", label: root.styleName, wide: true, popup: true, menuLabel: root.styleName },
         { k: "code", icon: "fmt-inline-code", label: qsTr("Code"), menuLabel: qsTr("%1 (%2)").arg(qsTr("Code")).arg("Ctrl+Shift+C"), on: !!st.code },
         { k: "clear", icon: "fmt-clear-format", label: qsTr("Clear all formatting") }],
        [{ k: "outdent", icon: "fmt-outdent", label: qsTr("Decrease indent") }, { k: "indent", icon: "fmt-indent", label: qsTr("Increase indent") }],
        [{ k: "hr", icon: "fmt-rule", label: qsTr("Insert horizontal rule") }],
        [{ k: "table", icon: "fmt-table", label: qsTr("Insert table"), popup: true },
         { k: "tableInsert", icon: "fmt-table-insert", label: qsTr("Insert column or row"), popup: true },
         { k: "tableDelete", icon: "fmt-table-delete", label: qsTr("Delete column, row, or table"), popup: true }],
        [{ k: "undo", icon: "fmt-undo", label: qsTr("Undo typing") }, { k: "redo", icon: "fmt-redo", label: qsTr("Repeat typing") }]
    ]
    // Teams' toolbar slot: the bar is a flex row whose column gap is
    // calc(100% − 49rem) from 640 wide (38.5rem from 480, 28rem from 240;
    // rem = 10 px), so the buttons get 490 − 32 (Discard) = 458 at 640 and
    // up (measured on winpc: 458 at 746.7).
    // The tiers follow the conversation's width, not the box's (at 1280
    // with the threads pane open Teams' 468 px box in a 532 px
    // conversation keeps Highlight, Font color and Font size).
    property real tierWidth: width
    readonly property real slot: Math.min(tierWidth >= 640 ? 490 : tierWidth >= 480 ? 385 : 280, width) - (post ? 0 : 32)
    // [{item, group, x, divider, glyph}] shown, and the groups (lists of items) that go to
    // More options.
    readonly property var layout: {
        const shown = [], over = []
        let x = 6, full = false
        for (let g = 0; g < groups.length; g++) {
            const left = []
            for (let i = 0; i < groups[g].length; i++) {
                const it = groups[g][i]
                const w = it.wide ? 100 : 32
                const gap = i === 0 && g > 0 && !full ? 9 : 0
                const more = g < groups.length - 1 || i < groups[g].length - 1 ? 32 : 0
                if (!full && x + gap + w + more <= 6 + slot) {
                    shown.push({ item: it, group: g, x: x + gap, divider: gap > 0, glyph: it.wide ? 20 : root.glyphSize(it.icon) })
                    x += gap + w
                } else {
                    full = true
                    left.push(it)
                }
            }
            if (left.length) over.push(left)
        }
        return { shown: shown, over: over, moreX: x }
    }

    /// A button's glyph size, as Teams desktop draws them (TASK-0703;
    /// measured on 26304 and 26334): the fmt- icons cut to the 16 px middle
    /// of Fluent's 20 px grid (viewBox 2 2 16 16) at 16, Text highlight
    /// color's whole 20 px grid at 18, and the other whole-grid icons (Code
    /// block, Announcement, the table ones) at 20, so every glyph is drawn
    /// at Teams' own scale.
    function glyphSize(icon) {
        if (icon === "fmt-highlight") return 18
        return ["fmt-code-block", "fmt-announcement", "fmt-announcement-filled", "fmt-rich-style", "fmt-table-insert", "fmt-table-delete"].indexOf(icon) >= 0 ? 20 : 16
    }
    /// Insert link from a shortcut (Teams + Slack's Ctrl+E): under the
    /// bar's own button when it shows, else under the compose box.
    function showLink(anchor) { link.show(anchor) }
    /// Ctrl+K (Teams web 2026-12-09): over the bar's Insert link button
    /// when the bar shows it (false when it doesn't).
    function showLinkOnBar() {
        if (!visible) return false
        const i = layout.shown.findIndex(s => s.item.k === "link")
        if (i < 0) return false
        const it = barRepeater.itemAt(i)
        if (!it) return false
        link.showAt(it, it.width - 16, 0)
        return true
    }
    /// The link popover centred on (cx, top) of `item`, its bottom there.
    function showLinkAt(item, cx, top) { link.showAt(item, cx, top) }
    function act(it, button) {
        if (it.popup) {
            if (it.k === "highlight") colors.show(button, true)
            else if (it.k === "color") colors.show(button, false)
            else if (it.k === "size") sizes.show(button)
            else if (it.k === "link") link.show(button)
            else if (it.k === "rich") styles.show(button, false)
            else if (it.k.startsWith("table")) root.tableAt(it.k, button)
            return
        }
        if (it.k === "announcement") root.announcementToggled()
        else if (it.k === "undo") root.undoRequested()
        else if (it.k === "redo") root.redoRequested()
        else root.command(it.k === "quote" ? "quote" : it.k, "")
    }

    Repeater {
        id: barRepeater
        model: root.layout.shown
        Item {
            id: slotItem
            required property var modelData
            x: modelData.x - (modelData.divider ? 9 : 0); y: 9
            width: (modelData.divider ? 9 : 0) + (modelData.item.wide ? 100 : 32); height: 32
            Rectangle { visible: slotItem.modelData.divider; x: 4; y: 6; width: 1; height: 20; color: root.th.stroke }
            Rectangle {
                id: btn
                x: slotItem.modelData.divider ? 9 : 0
                width: slotItem.modelData.item.wide ? 100 : 32; height: 32; radius: 4
                readonly property bool on: !!slotItem.modelData.item.on
                color: "transparent"
                FluentIcon {
                    x: slotItem.modelData.item.wide ? 6 : (32 - size) / 2; anchors.verticalCenter: parent.verticalCenter; size: slotItem.modelData.glyph
                    name: slotItem.modelData.item.icon
                    color: hover.hovered || btn.on ? root.th.brand : root.th.textStrong
                }
                Text {
                    visible: !!slotItem.modelData.item.wide
                    x: 30; anchors.verticalCenter: parent.verticalCenter
                    textFormat: Text.PlainText
                    text: slotItem.modelData.item.label
                    font.family: root.th.font; font.pixelSize: 14; color: root.th.text
                }
                HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.act(slotItem.modelData.item, btn) }
                ToolTip {
                    visible: hover.hovered && !slotItem.modelData.item.wide; delay: 500
                    y: -height - 4; padding: 8
                    background: FluentSurface { depth: 16; radius: 4 }
                    contentItem: Text { textFormat: Text.PlainText; text: slotItem.modelData.item.label; font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text }
                }
                Accessible.role: Accessible.Button
                Accessible.name: slotItem.modelData.item.label
                Accessible.checked: on
            }
        }
    }
    // More options.
    Rectangle {
        id: moreBtn
        visible: root.layout.over.length > 0
        x: root.layout.moreX; y: 9; width: 32; height: 32; radius: 4
        color: "transparent"
        FluentIcon { anchors.centerIn: parent; size: 16; name: "fmt-more"; color: moreHover.hovered || overflow.opened ? root.th.brand : root.th.textStrong }
        HoverHandler { id: moreHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: overflow.show() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("More options")
    }
    // Discard draft (Cancel when editing).
    Rectangle {
        visible: !root.post && root.discard
        x: root.width - 6 - 32; y: 9; width: 32; height: 32; radius: 4
        color: "transparent"
        FluentIcon { anchors.centerIn: parent; size: root.editing ? 20 : 16; name: root.editing ? "dismiss-20" : "fmt-discard"; color: discardHover.hovered ? root.th.brand : root.th.textStrong }
        HoverHandler { id: discardHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.discardRequested() }
        Accessible.role: Accessible.Button
        Accessible.name: root.editing ? qsTr("Cancel") : qsTr("Discard")
    }

    // The overflow menu: 247 wide, 8 above and below; 32 px rows (Rich
    // style 34.3), a 16 px icon at 15.7 and the label at 41.7 (14/20);
    // groups split by dividers (16.7).
    Popup {
        id: overflow
        parent: Overlay.overlay
        width: 247; padding: 0
        height: Math.min(306, menuCol.height + 16)
        // (Its rows are made the first time it shows: TASK-0484.)
        property bool built: false
        // Measured: its left at the button's, its bottom at the button's top.
        function show() {
            built = true
            const p = moreBtn.mapToItem(Overlay.overlay, 0, 0)
            x = Math.max(8, Math.min(Overlay.overlay.width - width - 8, p.x))
            y = Math.max(8, p.y - height)
            open()
        }
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        Flickable {
            anchors.fill: parent; anchors.topMargin: 8; anchors.bottomMargin: 8
            contentHeight: menuCol.height; clip: true
            Column {
                id: menuCol
                width: 247
                Repeater {
                    model: overflow.built ? root.layout.over : []
                    Column {
                        id: grp
                        required property var modelData
                        required property int index
                        Item {
                            visible: grp.index > 0
                            width: 247; height: 16.7
                            Rectangle { x: 0; y: 8; width: 247; height: 1; color: root.th.stroke }
                        }
                        Repeater {
                            model: grp.modelData
                            Rectangle {
                                id: row
                                required property var modelData
                                width: 245.3; x: 0.7
                                height: modelData.wide ? 34.3 : 32
                                color: rowHover.hovered ? root.th.menuHover : "transparent"
                                FluentIcon {
                                    x: 15.7; anchors.verticalCenter: parent.verticalCenter
                                    size: row.modelData.wide ? 20 : 16
                                    name: row.modelData.icon
                                    color: root.th.onFill(row, row.modelData.on ? root.th.brand : root.th.textStrong)
                                }
                                Text {
                                    x: row.modelData.wide ? 45.7 : 41.7; anchors.verticalCenter: parent.verticalCenter
                                    textFormat: Text.PlainText
                                    text: row.modelData.menuLabel || row.modelData.label
                                    font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(row, root.th.text)
                                }
                                HoverHandler { id: rowHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler {
                                    onTapped: {
                                        if (row.modelData.k === "rich") { styles.show(row, true); return }
                                        // The table items open beside their row, the menu
                                        // staying open as in Teams.
                                        if (row.modelData.k.startsWith("table")) { root.tableAt(row.modelData.k, row); return }
                                        overflow.close()
                                        root.act(row.modelData, moreBtn)
                                    }
                                }
                                Accessible.role: Accessible.MenuItem
                                Accessible.name: row.modelData.menuLabel || row.modelData.label
                            }
                        }
                    }
                }
            }
        }
    }

    // Insert table opens the grid under its item (15.33 in); Insert column
    // or row and Delete column, row, or table open their menus centred on
    // the item, 9 above it (measured on winpc 2026-11-12).
    function tableAt(k, anchor) {
        const p = anchor.mapToItem(Overlay.overlay, 0, 0)
        if (k === "table") { tableGrid.showAt(p.x + 15.33, p.y + anchor.height); return }
        const insert = k === "tableInsert"
        tableMenu.op = insert ? ["table-col-right", "table-col-left", "table-row-above", "table-row-below"] : ["table-del-col", "table-del-row", "table-del"]
        tableMenu.items = insert
            ? [{ label: qsTr("Insert column to the right") }, { label: qsTr("Insert column to the left") }, { label: qsTr("Insert row above") }, { label: qsTr("Insert row below") }]
            : [{ label: qsTr("Delete column") }, { label: qsTr("Delete row") }, { label: qsTr("Delete table") }]
        tableMenu.open()
        tableMenu.x = p.x + anchor.width / 2 - tableMenu.width / 2
        tableMenu.y = Math.max(8, p.y - 9 - tableMenu.height)
    }
    // Fluent menus (32 px rows, 2 apart, padding 4, no icons; Teams'
    // measured 174 and 106 wide from their labels).
    MenuPopup {
        id: tableMenu
        parent: Overlay.overlay
        property var op: []
        onPicked: i => { overflow.close(); root.command(op[i], "") }
    }
    // Insert table's grid (Teams': 201.33 wide, padding 16, white, radius 4):
    // "Insert {columns}x{rows} table" (14 px #242424), then 7 x 5 cells of
    // 24 px from 16.67, 36.67; those up to the pointer #5B5FC7 with a white
    // hairline, the rest white with a #424242 one. Teams' "Allow edits" (a
    // Loop table) is left out until Loop components exist (TASK-0085).
    Popup {
        id: tableGrid
        parent: Overlay.overlay
        width: 201.33; height: 36.67 + 5 * 24 + 16; padding: 0
        property int cols: 1
        property int rows: 1
        function showAt(px, py) {
            cols = 1; rows = 1
            x = Math.max(8, Math.min(Overlay.overlay.width - width - 8, px))
            y = Math.max(8, Math.min(Overlay.overlay.height - height - 8, py))
            open()
        }
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        Text {
            x: 31.67; y: 16.67 - 2
            textFormat: Text.PlainText
            text: qsTr("Insert %1x%2 table").arg(tableGrid.cols).arg(tableGrid.rows)
            font.family: root.th.font; font.pixelSize: 14; color: root.th.text
        }
        Grid {
            x: 16.67; y: 36.67; columns: 7
            Repeater {
                model: tableGrid.visible ? 35 : 0
                Rectangle {
                    required property int index
                    readonly property int c: index % 7 + 1
                    readonly property int r: Math.floor(index / 7) + 1
                    readonly property bool on: c <= tableGrid.cols && r <= tableGrid.rows
                    width: 24; height: 24
                    color: on ? root.th.brand : root.th.surface
                    border.width: 0.67; border.color: on ? "white" : root.th.pick("#424242", "#ADADAD", "#FFFFFF")
                    HoverHandler { cursorShape: Qt.PointingHandCursor; onHoveredChanged: if (hovered) { tableGrid.cols = parent.c; tableGrid.rows = parent.r } }
                    TapHandler { onTapped: { tableGrid.close(); overflow.close(); root.command("table", parent.c + "x" + parent.r) } }
                    Accessible.role: Accessible.MenuItem
                    Accessible.name: qsTr("Insert %1 by %2 table").arg(c).arg(r)
                }
            }
        }
    }

    // Highlight / Font color: 125.3 x 101.7 over the button; "No highlight"
    // or "Automatic" (100 x 24.3), then eight 16 px swatches, 28 apart.
    Popup {
        id: colors
        parent: Overlay.overlay
        property bool highlight: true
        width: 125.3; height: 101.7; padding: 0
        readonly property var swatches: highlight
            ? [["#DF9299", qsTr("Kobi red")], ["#F4A593", qsTr("Rose bud")], ["#FDD472", qsTr("Goldenrod")], ["#E5F18F", qsTr("Primrose")],
               ["#82CDA8", qsTr("Mantis")], ["#9DD9DB", qsTr("Regent St. blue")], ["#C7D4E8", qsTr("Periwinkle gray")], ["#EBD3E1", qsTr("Pale rose")]]
            : [["#B6424C", qsTr("Red")], ["#CD5937", qsTr("Tuscan orange")], ["#FDC030", qsTr("Sunglow")], ["#BDCB4C", qsTr("Pear")],
               ["#2B9B62", qsTr("Eucalyptus")], ["#37797B", qsTr("Faded jade")], ["#1E53A3", qsTr("Fun blue")], ["#A5397A", qsTr("Tyrian purple")]]
        function show(button, hl) {
            highlight = hl
            const p = button.mapToItem(Overlay.overlay, button.width / 2, 0)
            x = p.x - width / 2; y = p.y - height
            open()
        }
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        Rectangle {
            id: hcFill1
            x: 12.7; y: 8.7; width: 100; height: 24.3; radius: 4
            color: noneHover.hovered ? root.th.menuHover : root.th.surface
            border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF"); border.width: 0.67
            Text { anchors.centerIn: parent; text: colors.highlight ? qsTr("No highlight") : qsTr("Automatic"); font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFill1, root.th.text) }
            HoverHandler { id: noneHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { colors.close(); root.command(colors.highlight ? "bg" : "fg", "") } }
            Accessible.role: Accessible.Button
            Accessible.name: colors.highlight ? qsTr("No highlight") : qsTr("Automatic")
        }
        Repeater {
            model: colors.visible ? colors.swatches : []
            Rectangle {
                required property var modelData
                required property int index
                x: 12.7 + (index % 4) * 28; y: 45 + Math.floor(index / 4) * 28
                width: 16; height: 16; radius: 4
                color: modelData[0]
                border.color: "#33252424"; border.width: 0.67
                HoverHandler { id: swHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { colors.close(); root.command(colors.highlight ? "bg" : "fg", parent.modelData[0]) } }
                ToolTip.visible: swHover.hovered
                ToolTip.text: modelData[1]
                Accessible.role: Accessible.CheckBox
                Accessible.name: modelData[1]
            }
        }
    }

    // Font size (compose-font-size): 104.8 wide, 8/4 in; Large, Medium,
    // Small rows 91.5 x 28, 32 apart, the label at 12.
    Popup {
        id: sizes
        parent: Overlay.overlay
        width: 104.8; height: 113.3; padding: 0
        function show(button) {
            const p = button.mapToItem(Overlay.overlay, button.width / 2, 0)
            x = p.x - width / 2; y = p.y - height
            open()
        }
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        Repeater {
            model: !sizes.visible ? [] : [[qsTr("Large"), "24"], [qsTr("Medium"), ""], [qsTr("Small"), "13"]]
            Rectangle {
                id: hcFill2
                required property var modelData
                required property int index
                x: 6.7; y: 10.7 + index * 32; width: 91.5; height: 28; radius: 4
                color: szHover.hovered ? root.th.menuHover : "transparent"
                Text { x: 12; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: parent.modelData[0]; font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFill2, root.th.text) }
                HoverHandler { id: szHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { sizes.close(); root.command("size", parent.modelData[1]) } }
                Accessible.role: Accessible.RadioButton
                Accessible.name: modelData[0]
            }
        }
    }

    // Rich style: Heading 1 (18 light), Heading 2 (14 bold), Heading 3 (12
    // bold), Paragraph; 130.4 wide, rows 117 wide from 6.7, #424242.
    Popup {
        id: styles
        parent: Overlay.overlay
        width: 130.4; height: 150.3; padding: 0
        function show(item, beside) {
            const p = item.mapToItem(Overlay.overlay, 0, 0)
            // Measured beside the More menu: 1 right of the row, 58 above it.
            if (beside) { x = p.x + item.width + 1; y = p.y - 58.1 }
            else { x = p.x; y = p.y - height - 4 }
            x = Math.min(Overlay.overlay.width - width - 8, x)
            open()
        }
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        Repeater {
            model: !styles.visible ? [] : [{ t: qsTr("Heading 1"), l: 1, s: 18, w: Font.Light, y: 10.7, h: 33 }, { t: qsTr("Heading 2"), l: 2, s: 14, w: Font.Bold, y: 47.7, h: 28 },
                    { t: qsTr("Heading 3"), l: 3, s: 12, w: Font.Bold, y: 79.7, h: 28 }, { t: qsTr("Paragraph"), l: 0, s: 14, w: Font.Normal, y: 111.7, h: 28 }]
            Rectangle {
                id: hcFill3
                required property var modelData
                x: 6.7; y: modelData.y; width: 117; height: modelData.h; radius: 4
                color: stHover.hovered ? root.th.menuHover : "transparent"
                Text {
                    x: 12; anchors.verticalCenter: parent.verticalCenter
                    textFormat: Text.PlainText
                    text: parent.modelData.t
                    font.family: root.th.font; font.pixelSize: parent.modelData.s; font.weight: parent.modelData.w
                    color: root.th.onFill(hcFill3, root.th.pick("#424242", "#D6D6D6", "#FFFFFF"))
                }
                HoverHandler { id: stHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { styles.close(); overflow.close(); root.command("heading", String(parent.modelData.l)) } }
                Accessible.role: Accessible.MenuItem
                Accessible.name: modelData.t
            }
        }
    }

    // Insert link (newMessageCommands-popup-InsertHyperlink-content):
    // 303.3 x 262.7 over the button; Text to display and Address (270 x 32,
    // #F5F5F5, rounded 4); Cancel and Insert (96 x 31.3).
    Popup {
        id: link
        // (No meeting's people: a link; what is typed in it stays when a
        // meeting's masking tightens. TASK-0642.)
        property bool keepOnMasking: true
        parent: Overlay.overlay
        width: 303.3; height: 262.7; padding: 0
        modal: false; focus: true
        function show(button) { showAt(button, button.width / 2, 0) }
        function showAt(item, cx, top) {
            const p = item.mapToItem(Overlay.overlay, cx, top)
            x = Math.max(8, p.x - width / 2); y = Math.max(8, p.y - height)
            shown.text = root.selectedText
            address.text = ""
            open();
            const target = shown.text ? address : shown
            target.forceActiveFocus()
        }
        background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
        Text { x: 16.7; y: 17.3; text: qsTr("Insert link"); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
        Text { x: 16.7; y: 44.7; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Text to display"); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
        Rectangle {
            x: 16.7; y: 68.7; width: 270; height: 32; radius: 4
            color: root.th.pick("#F5F5F5", "#1F1F1F", "#000000")
            TextInput {
                id: shown
                x: 10; width: parent.width - 20; anchors.verticalCenter: parent.verticalCenter
                font.family: root.th.font; font.pixelSize: 14; color: root.th.text; clip: true; selectByMouse: true
                Text { visible: !shown.text; text: qsTr("Text to display"); font: shown.font; color: root.th.textSecondary }
            }
            Rectangle { visible: shown.activeFocus; anchors.bottom: parent.bottom; width: parent.width; height: 2; color: root.th.brand }
        }
        Text { x: 16.7; y: 120.7; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("Address"); font.family: root.th.font; font.pixelSize: 14; color: root.th.text }
        Rectangle {
            x: 16.7; y: 144.7; width: 270; height: 32; radius: 4
            color: root.th.pick("#F5F5F5", "#1F1F1F", "#000000")
            TextInput {
                id: address
                x: 10; width: parent.width - 20; anchors.verticalCenter: parent.verticalCenter
                font.family: root.th.font; font.pixelSize: 14; color: root.th.text; clip: true; selectByMouse: true
                Text { visible: !address.text; text: qsTr("Link to an existing file or web page"); font: address.font; color: root.th.textSecondary }
                Keys.onReturnPressed: link.insert()
            }
            Rectangle { visible: address.activeFocus; anchors.bottom: parent.bottom; width: parent.width; height: 2; color: root.th.brand }
        }
        // Teams accepts web addresses; one without a scheme gets https://.
        readonly property string href: {
            const a = address.text.trim()
            if (!a) return ""
            return /^https?:\/\//i.test(a) ? a : "https://" + a
        }
        function insert() {
            if (!href) return
            close()
            root.command("link", href + "\t" + shown.text.trim())
        }
        Row {
            x: 86.7; y: 208.7; spacing: 8
            Rectangle {
                id: hcFill4
                width: 96; height: 31.3; radius: 4
                color: lcHover.hovered ? root.th.menuHover : root.th.surface; border.color: root.th.stroke
                Text { anchors.centerIn: parent; text: qsTr("Cancel"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill4, root.th.text) }
                HoverHandler { id: lcHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: link.close() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Cancel")
            }
            Rectangle {
                id: hcFill5
                readonly property bool can: link.href !== ""
                width: 96; height: 31.3; radius: 4
                color: !can ? root.th.pick("#F0F0F0", "#141414", "#000000") : liHover.hovered ? root.th.brandHover : root.th.brandFill
                Text { anchors.centerIn: parent; text: qsTr("Insert"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill5, parent.can ? "white" : root.th.pick("#BDBDBD", "#5C5C5C", "#3FF23F")) }
                HoverHandler { id: liHover; cursorShape: parent.can ? Qt.PointingHandCursor : Qt.ArrowCursor }
                TapHandler { enabled: parent.can; onTapped: link.insert() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Insert")
            }
        }
    }
    // Test hooks.
    function openOverflowForTest() { overflow.show() }
    function tableGridForTest(c, r) { tableAt("table", moreBtn); tableGrid.cols = c; tableGrid.rows = r }
    function tableMenuForTest(insert) { tableGrid.close(); tableAt(insert ? "tableInsert" : "tableDelete", moreBtn) }
    function closeTablePopupsForTest() { tableGrid.close(); tableMenu.close(); overflow.close() }
    function openColorsForTest(hl) { colors.show(moreBtn, hl) }
}
