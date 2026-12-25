// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Teams' chat list section dialogs (strings from its simpleCollab
// namespace; laid out as Teams desktop 26304 draws them, measured
// 2026-12-11): a 600 px Fluent dialog (padding 24, radius 8), the title
// 20/28 semibold, 8 down to the row, 10 down to the buttons (Remove: 16
// from the title to the buttons, 600 x 126).
// - Create: "Create a new section". The row: the section icon button
//   (32 x 32, white, a #D1D1D1 edge, radius 4) and, 10 after it, the name
//   field ("Enter a section name", 32 tall, with a 24 px Clear button 11
//   in from its end while it has text). Create / Cancel. A name in use:
//   "This section name already exists."
// - Rename: "Rename section" and the same row; Save once the name or the
//   icon changed.
// - Remove: "Remove {name}?", Cancel / Remove.
// The icon button is "Add icon" (emoji-add-20) and opens Teams' emoji
// picker (318 x 427: the search across, Recent, the categories and Your
// org's emoji), centred under it and kept in the window; a pick shows the
// emoticon (20 px) on it, "Section icon {id}", and the focus comes back to
// it. Then it opens the "Section icon" menu: Change (the picker again) /
// Remove. The icon is saved with the section as Teams' emojiMetadataId.
Popup {
    id: root
    // (No meeting's people: a section; what is typed in it stays when a
    // meeting's masking tightens. TASK-0642.)
    property bool keepOnMasking: true
    /// Section titles in use.
    property var existing: []
    /// "create", "rename" or "remove".
    property string mode: "create"
    property var section: null
    /// Create: the conversation to move into the new section, and where
    /// it was.
    property string item: ""
    property string from: ""
    /// The section's icon as the dialog has it: a Teams emoticon key
    /// ("heart"), "" none.
    property string emoji: ""
    // (Qualified through the root for qmllint.)
    readonly property var ui: theme
    readonly property var backendRef: Backends.chat
    readonly property string savedEmoji: root.mode === "rename" && root.section ? (root.section.emoji || "") : ""
    modal: true; focus: true
    width: Math.min(600, Overlay.overlay ? Overlay.overlay.width - 32 : 600)
    padding: 24
    anchors.centerIn: Overlay.overlay
    closePolicy: Popup.CloseOnEscape
    background: FluentSurface { depth: 64; radius: 8; color: root.ui.surface }
    Overlay.modal: Rectangle { color: root.ui.hc("#66000000", "#80000000") }

    // The focus starts where Fluent's dialog puts it (Teams desktop 26304,
    // 2026-12-11): on the first control, the icon button, in Create and
    // Rename; on Cancel in Remove.
    function create(item_, from_) { mode = "create"; section = null; emoji = ""; item = item_ || ""; from = from_ || ""; field.text = ""; open(); iconButton.forceActiveFocus() }
    function rename(s) { mode = "rename"; section = s; emoji = s ? (s.emoji || "") : ""; field.text = s ? s.title : ""; open(); iconButton.forceActiveFocus() }
    function remove(s) { mode = "remove"; section = s; open(); hcFill1.forceActiveFocus() }

    readonly property string name: field.text.trim()
    readonly property bool taken: mode !== "remove" && name.length > 0
        && existing.some(t => t.toLowerCase() === name.toLowerCase())
        && !(mode === "rename" && section && section.title.toLowerCase() === name.toLowerCase())
    readonly property bool canConfirm: mode === "remove" || (name.length > 0 && !taken
        && !(mode === "rename" && section && section.title === name && root.emoji === root.savedEmoji))
    function confirm() {
        if (!canConfirm) return
        if (mode === "create") root.backendRef.folderAction("create", JSON.stringify({ name: root.name, item: root.item, from: root.from, emoji: root.emoji }))
        else if (mode === "rename") {
            const a = { id: root.section.id, name: root.name }
            // (The icon only when it changed: "" takes it off.)
            if (root.emoji !== root.savedEmoji) a.emoji = root.emoji
            root.backendRef.folderAction("rename", JSON.stringify(a))
        } else root.backendRef.folderAction("delete", JSON.stringify({ id: root.section.id }))
        close()
    }
    /// The icon button: the picker, or with an icon the Section icon menu.
    function iconPressed() {
        if (root.emoji) iconMenu.openFor(iconButton)
        else iconPicker.open()
    }
    // Test hooks.
    function setNameForTest(t) { field.text = t }
    readonly property var iconPickerForTest: iconPicker
    readonly property var iconMenuForTest: iconMenu
    readonly property var iconButtonForTest: iconButton

    contentItem: Column {
        spacing: 0
        Text {
            width: parent.width
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
            text: root.mode === "create" ? qsTr("Create a new section") : root.mode === "rename" ? qsTr("Rename section") : qsTr("Remove %1?").arg(root.section ? root.section.title : "")
            font.family: root.ui.font; font.pixelSize: 20; font.weight: Font.DemiBold; color: root.ui.text
            lineHeight: 28; lineHeightMode: Text.FixedHeight
            Accessible.role: Accessible.Heading; Accessible.name: text
        }
        Item { width: 1; height: root.mode === "remove" ? 0 : 8 }
        Item {
            visible: root.mode !== "remove"
            width: parent.width; height: 32
            Rectangle {
                id: iconButton
                width: 32; height: 32; radius: 4
                color: iconHover.hovered ? root.ui.menuHover : root.ui.surface
                border.width: 1; border.color: root.ui.stroke
                activeFocusOnTab: true
                FluentIcon { visible: !root.emoji; anchors.centerIn: parent; name: "emoji-add-20"; size: 20; color: root.ui.onFill(iconButton, root.ui.text) }
                Emoticon { visible: !!root.emoji; anchors.centerIn: parent; key: root.emoji; size: 20 }
                Rectangle {
                    anchors.fill: parent; anchors.margins: -2; radius: 6; color: "transparent"
                    visible: iconButton.activeFocus; border.width: 2; border.color: root.ui.text
                }
                HoverHandler { id: iconHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.iconPressed() }
                Keys.onReturnPressed: root.iconPressed()
                Keys.onEnterPressed: root.iconPressed()
                Keys.onSpacePressed: root.iconPressed()
                Accessible.role: Accessible.Button
                Accessible.name: root.emoji ? qsTr("Section icon %1").arg(root.emoji) : qsTr("Add icon")
                Accessible.onPressAction: root.iconPressed()
            }
            Rectangle {
                x: 42; width: parent.width - 42; height: 32; radius: 4
                color: root.ui.inputFilled; border.color: root.ui.transparentStroke
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: field.activeFocus ? 2 : root.ui.tableBorder; color: field.activeFocus ? root.ui.brand : root.ui.textSecondary }
                TextField {
                    id: field
                    anchors.fill: parent; leftPadding: 10
                    rightPadding: clearButton.visible ? 11 + 24 + 4 : 10
                    maximumLength: 50
                    placeholderText: qsTr("Enter a section name")
                    placeholderTextColor: root.ui.textTertiary
                    background: null
                    font.family: root.ui.font; font.pixelSize: 14; color: root.ui.text
                    Keys.onReturnPressed: root.confirm()
                    Accessible.name: qsTr("Enter a section name")
                }
                // Teams' Clear (dismiss-20, NeutralForeground2), while the
                // field has text.
                Rectangle {
                    id: clearButton
                    visible: field.text.length > 0
                    x: parent.width - 11 - 24; y: 4; width: 24; height: 24; radius: 4
                    color: clearHover.hovered ? root.ui.menuHover : "transparent"
                    activeFocusOnTab: true
                    FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.ui.onFill(clearButton, root.ui.textStrong) }
                    Rectangle {
                        anchors.fill: parent; radius: 4; color: "transparent"
                        visible: clearButton.activeFocus; border.width: 2; border.color: root.ui.text
                    }
                    HoverHandler { id: clearHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { field.clear(); field.forceActiveFocus() } }
                    Keys.onReturnPressed: { field.clear(); field.forceActiveFocus() }
                    Keys.onSpacePressed: { field.clear(); field.forceActiveFocus() }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Clear")
                    Accessible.onPressAction: { field.clear(); field.forceActiveFocus() }
                }
            }
        }
        Text {
            visible: root.taken
            topPadding: 4
            text: qsTr("This section name already exists.")
            font.family: root.ui.font; font.pixelSize: 12; color: root.ui.redForeground1
        }
        Item { width: 1; height: root.mode === "remove" ? 16 : 10 }
        Row {
            anchors.right: parent.right
            spacing: 8
            Rectangle {
                id: hcFill1
                width: 96; height: 32; radius: 4
                color: cancelHover.hovered ? root.ui.menuHover : root.ui.surface
                border.width: activeFocus ? 2 : 0.67; border.color: activeFocus ? root.ui.text : root.ui.stroke
                activeFocusOnTab: true
                Keys.onReturnPressed: root.close()
                Keys.onSpacePressed: root.close()
                Text { anchors.centerIn: parent; text: qsTr("Cancel"); font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.ui.onFill(hcFill1, root.ui.text) }
                HoverHandler { id: cancelHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.close() }
                Accessible.role: Accessible.Button; Accessible.name: qsTr("Cancel")
            }
            Rectangle {
                id: hcFill2
                width: 96; height: 32; radius: 4
                color: !root.canConfirm ? root.ui.bgDisabled : okHover.hovered ? root.ui.brandHover : root.ui.brandFill
                Text {
                    anchors.centerIn: parent
                    text: root.mode === "create" ? qsTr("Create") : root.mode === "rename" ? qsTr("Save") : qsTr("Remove")
                    font.family: root.ui.font; font.pixelSize: 14; font.weight: Font.DemiBold
                    color: root.ui.onFill(hcFill2, root.canConfirm ? root.ui.textOnBrand : root.ui.disabled)
                }
                HoverHandler { id: okHover; cursorShape: root.canConfirm ? Qt.PointingHandCursor : Qt.ArrowCursor }
                TapHandler { onTapped: root.confirm() }
                activeFocusOnTab: root.canConfirm
                Keys.onReturnPressed: root.confirm()
                Keys.onSpacePressed: root.confirm()
                Rectangle {
                    anchors.fill: parent; anchors.margins: -2; radius: 6; color: "transparent"
                    visible: hcFill2.activeFocus; border.width: 2; border.color: root.ui.text
                }
                Accessible.role: Accessible.Button
                Accessible.name: root.mode === "create" ? qsTr("Create") : root.mode === "rename" ? qsTr("Save") : qsTr("Remove")
            }
        }
    }

    // Teams' "Section icon" menu (128 x 96 under the button).
    MenuPopup {
        id: iconMenu
        // (Fluent's 128 at the least.)
        minRowWidth: 128 - 2 * padding
        items: [{ heading: qsTr("Section icon") },
                { key: "change", label: qsTr("Change"), icon: "edit-20" },
                { key: "remove", label: qsTr("Remove"), icon: "delete-20" }]
        onPicked: i => {
            if (iconMenu.items[i].key === "change") Qt.callLater(() => iconPicker.open())
            else { root.emoji = ""; iconButton.forceActiveFocus() }
        }
    }

    // Teams' emoji picker for the icon: centred under the button, pushed
    // back into the window when it would leave it.
    Popup {
        id: iconPicker
        parent: iconButton
        x: (iconButton.width - width) / 2; y: iconButton.height
        margins: 0
        width: 318; height: 427; padding: 0
        modal: false; focus: true
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        background: FluentSurface { depth: 16; radius: 4; color: root.ui.surface }
        // Its emoji panel: made 150 ms after the dialog first opens, so
        // the dialog's own open doesn't make it and the picker's first open
        // finds it made; or at once if the picker opens first (TASK-0492:
        // made at start, each dialog's panel held 120-odd objects).
        onAboutToShow: pickerInside.active = true
        onOpened: if (root.iconPanelRef) root.iconPanelRef.reset()
        onClosed: if (root.opened) iconButton.forceActiveFocus()
        contentItem: Loader {
            id: pickerInside
            active: false
            sourceComponent: Component {
                EmojiPanel {
                    id: iconPanel
                    Component.onCompleted: root.iconPanelRef = iconPanel
                    active: iconPicker.visible
                    iconPick: true
                    customSection: true
                    onPicked: (key, on) => root.emoji = key
                    onAddCustomEmoji: { iconPicker.close(); root.customEmojiAddNow().start() }
                    onDone: iconPicker.close()
                }
            }
        }
    }
    property var iconPanelRef: null
    Timer { interval: 150; running: root.opened && !pickerInside.active; onTriggered: pickerInside.active = true }
    Component { id: customEmojiAddC; CustomEmojiAdd { } }
    property var customEmojiAddObj: null
    function customEmojiAddNow() { if (!customEmojiAddObj) customEmojiAddObj = customEmojiAddC.createObject(root.Overlay.overlay); return customEmojiAddObj }
}
