// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Shapes

// One of Teams' video effect tiles (the Backgrounds grids of Camera ▾, the
// pre-join picker and the Video effects pane; measured on winpc,
// 2026-11-14): a #E6E6E6 tile (radius 2) — 77 x 48 in the flyout, 74 x 42
// in the pre-join picker, 88 x 50 in the pane. A picture fills it (an
// animated one carries the 20 px video-clip mark 3 px in from the bottom
// left); None, Standard blur and Show all show a 16 px glyph over a
// 10 px/600 label, the pair centred. Standard blur's glyph sits left of a
// 16 px chevron that opens the blur menu. The chosen tile has a 2 px brand
// ring outside it (hovering shows the same ring) and Teams' Checkmark12 at
// its top right. Add new shows the ArrowUpload glyph; your own uploads get
// a ··· menu with Remove, which a right click on the tile (Teams 26334's
// menu for a background Style my room made, 2026-12-24) or the keyboard's
// menu key or Shift+F10 opens too. Decorate (Teams 26334.1708, testpc2, 2026-12-22)
// lies under a 135° gradient #E7F2DA, #F3D6D8, #C5CBFA (at half strength
// over the dark tile; none in high contrast). In high contrast every tile
// but a picture has a 1 px white ring.
Item {
    id: tile
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// "none", "blur", "add", "decorate" (Teams' Style my room entry,
    /// TASK-0778: its ImageEdit glyph over "Decorate"), "showall" or
    /// "image".
    property string kind: "image"
    property string label: ""
    property string thumb: ""
    property bool animated: false
    property bool selected: false
    /// The name read out (Teams' aria-label).
    property string accessibleName: label
    /// One of your own backgrounds: hovering shows Teams' ··· button with
    /// Remove (also a right click, the menu key or Shift+F10).
    property bool removable: false
    signal removeRequested()
    /// The blur tile's kind: "standard" or "portrait".
    property string blurKind: "standard"
    signal picked()
    /// A blur was chosen in the blur tile's menu.
    signal blurPicked(string kind)
    width: 88; height: 50

    // Glyph (16) + 5 + label (12), centred, a pixel low as Teams draws it.
    readonly property real glyphY: Math.round((height - 33) / 2 + 1)

    // The ring: the chosen tile's, and Teams' hover outline.
    Rectangle {
        visible: tile.selected || hover.hovered
        x: -2; y: -2; width: tile.width + 4; height: tile.height + 4; radius: 4
        color: "transparent"
        border.color: tile.th.brand; border.width: 2
    }
    Rectangle {
        anchors.fill: parent; radius: 2
        color: tile.th.effectTile
    }
    // Decorate's gradient: CSS linear-gradient(135deg, ...) across the
    // tile, its line through the centre (length (w + h) / sqrt 2).
    Shape {
        id: decorateFill
        visible: tile.kind === "decorate" && !tile.th.highContrast
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        readonly property real half: (tile.width + tile.height) / 4
        readonly property real a: tile.th.dark ? 0.5 : 1
        ShapePath {
            strokeWidth: -1
            fillGradient: LinearGradient {
                x1: tile.width / 2 - decorateFill.half; y1: tile.height / 2 - decorateFill.half
                x2: tile.width / 2 + decorateFill.half; y2: tile.height / 2 + decorateFill.half
                GradientStop { position: 0; color: Qt.rgba(231 / 255, 242 / 255, 218 / 255, decorateFill.a) }
                GradientStop { position: 0.5; color: Qt.rgba(243 / 255, 214 / 255, 216 / 255, decorateFill.a) }
                GradientStop { position: 1; color: Qt.rgba(197 / 255, 203 / 255, 250 / 255, decorateFill.a) }
            }
            PathRectangle { width: tile.width; height: tile.height; radius: 2 }
        }
    }
    // High contrast: Teams' 1 px white ring (a box-shadow outside the tile).
    Rectangle {
        visible: tile.th.highContrast && tile.kind !== "image" && !tile.selected && !hover.hovered
        x: -1; y: -1; width: tile.width + 2; height: tile.height + 2; radius: 3
        color: "transparent"
        border.color: "#FFFFFF"; border.width: 1
    }
    Image {
        visible: tile.kind === "image"
        anchors.fill: parent
        source: { backend.emoticonsVersion; return backend.picture(tile.kind === "image" ? tile.thumb : "") }
        sourceSize: Qt.size(tile.width * 2, tile.height * 2)
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        smooth: true
    }
    FluentIcon {
        visible: tile.kind === "image" && tile.animated
        x: 3; y: tile.height - 22.4
        name: "video-clip-20"; size: 20; color: "white"
    }
    FluentIcon {
        visible: tile.kind === "none" || tile.kind === "showall" || tile.kind === "add" || tile.kind === "decorate"
        x: (tile.width - 16) / 2; y: tile.glyphY
        name: tile.kind === "none" ? "prohibited-20" : tile.kind === "add" ? "arrow-upload-20"
            : tile.kind === "decorate" ? "image-edit-20" : "more-horizontal-20-filled"
        size: 16; color: tile.th.text
    }
    FluentIcon {
        visible: tile.kind === "blur"
        x: tile.width / 2 + 4 - 20; y: tile.glyphY
        name: "video-background-effect-20"; size: 16; color: tile.th.text
    }
    Rectangle {
        id: chev
        visible: tile.kind === "blur"
        x: tile.width / 2 + 4; y: tile.glyphY; width: 16; height: 16; radius: 4
        color: chevHover.hovered ? tile.th.menuHover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: "chevron-down-16"; size: 14; color: tile.th.onFill(chev, tile.th.textStrong) }
        HoverHandler { id: chevHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: blurMenu.opened ? blurMenu.close() : blurMenu.open() }
        Accessible.role: Accessible.ButtonMenu
        Accessible.name: qsTr("Blur options")
    }
    Text {
        visible: tile.kind !== "image"
        x: (tile.width - 74) / 2; y: tile.glyphY + 21; width: 74; height: 12
        horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
        textFormat: Text.PlainText
        text: tile.label
        font.family: tile.th.font; font.pixelSize: 10; font.weight: Font.DemiBold
        color: tile.th.text
    }
    // Teams' Checkmark12: its filled part under its outline.
    Item {
        visible: tile.selected
        x: tile.width - 17.7; y: 1; width: 16; height: 16
        // Measured: the filled part #8A8A8A, the outline white.
        FluentIcon { anchors.fill: parent; name: "tile-check-filled"; size: 16; color: tile.th.hc("#8A8A8A", "#FFFFFF") }
        FluentIcon { anchors.fill: parent; name: "tile-check-outline"; size: 16; color: "white" }
    }

    // An upload's ··· (16 px, 3.5 from the top right), shown on hover or
    // while its menu is open.
    Rectangle {
        id: more
        visible: tile.removable && (hover.hovered || removeMenu.opened)
        x: tile.width - 19.8; y: 3.5; width: 16; height: 16; radius: 4
        color: moreHover.hovered ? tile.th.menuHover : tile.th.surface
        FluentIcon { anchors.centerIn: parent; name: "more-horizontal-16"; size: 16; color: tile.th.onFill(more, tile.th.textStrong) }
        HoverHandler { id: moreHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: removeMenu.opened ? removeMenu.close() : removeMenu.open() }
        Accessible.role: Accessible.ButtonMenu
        Accessible.name: qsTr("More options")
    }

    HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
    TapHandler { onTapped: if (!chevHover.hovered && !moreHover.hovered) tile.picked() }
    // Your own background's menu at the pointer.
    TapHandler {
        enabled: tile.removable
        acceptedButtons: Qt.RightButton
        onTapped: (ev, button) => tile.openMenu(tile.mapToItem(Overlay.overlay, ev.position.x, ev.position.y))
    }
    /// Open the Remove menu: at `at` (the overlay's point), else under the
    /// ··· button.
    function openMenu(at) {
        if (!tile.removable) return
        removeMenu.at = at || null
        removeMenu.open()
    }
    activeFocusOnTab: true
    Keys.onReturnPressed: tile.picked()
    Keys.onEnterPressed: tile.picked()
    Keys.onSpacePressed: tile.picked()
    Keys.onPressed: ev => {
        if (tile.removable && (ev.key === Qt.Key_Menu || (ev.key === Qt.Key_F10 && (ev.modifiers & Qt.ShiftModifier)))) {
            tile.openMenu(null)
            ev.accepted = true
        }
    }
    Rectangle {
        visible: tile.activeFocus
        x: -3; y: -3; width: tile.width + 6; height: tile.height + 6; radius: 5
        color: "transparent"
        border.color: tile.th.text; border.width: 2
    }

    // The upload's menu (measured: 128.7 x 32 plus Fluent's 4 px padding,
    // 4.9 right of the ··· and 4.5 below it): Remove, a 20 px delete glyph
    // 6 in and 14 px text 30 in.
    Popup {
        id: removeMenu
        objectName: "effectTileMenu"
        /// Where a right click opened it (else under the ···).
        property var at: null
        parent: Overlay.overlay
        width: 136.67; height: 40; padding: 4
        focus: true
        background: FluentSurface { depth: 16; radius: 4; color: tile.th.menu }
        onAboutToShow: {
            if (at) { x = at.x; y = at.y; return }
            const p = more.mapToItem(Overlay.overlay, 0, 0)
            x = p.x + 4.9 - 4; y = p.y + more.height + 4.5 - 4
        }
        // (Closing gives the focus back to the tile: Popup's own.)
        onOpened: hcFill1.forceActiveFocus()
        Rectangle {
            id: hcFill1
            objectName: "effectTileRemove"
            width: 128.67; height: 32; radius: 4
            color: rmHover.hovered || hcFill1.activeFocus ? tile.th.menuHover : "transparent"
            FluentIcon { x: 6; y: 6; name: "delete-20"; size: 20; color: tile.th.onFill(hcFill1, tile.th.textStrong) }
            Text {
                x: 30; anchors.verticalCenter: parent.verticalCenter
                text: qsTr("Remove")
                font.family: tile.th.font; font.pixelSize: 14
                color: tile.th.onFill(hcFill1, tile.th.textStrong)
            }
            HoverHandler { id: rmHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { removeMenu.close(); tile.removeRequested() } }
            Keys.onReturnPressed: { removeMenu.close(); tile.removeRequested() }
            Keys.onEnterPressed: { removeMenu.close(); tile.removeRequested() }
            Keys.onSpacePressed: { removeMenu.close(); tile.removeRequested() }
            Accessible.role: Accessible.MenuItem
            Accessible.name: qsTr("Remove")
            Accessible.onPressAction: { removeMenu.close(); tile.removeRequested() }
        }
    }

    // The blur menu (measured: 128.7 x 66, padding 4; 32 px radio items
    // with a 16 px checkmark 6 in and 14 px text 26 in), 4.8 below the
    // chevron and 4.9 right of it.
    Popup {
        id: blurMenu
        parent: Overlay.overlay
        width: 128.67; height: 74; padding: 4
        background: FluentSurface { depth: 16; radius: 4; color: tile.th.menu }
        onAboutToShow: {
            const p = chev.mapToItem(Overlay.overlay, 0, 0)
            x = p.x + 4.9; y = p.y + chev.height + 4.8 - 4
        }
        Column {
            Repeater {
                model: [{ k: "standard", t: qsTr("Standard blur") }, { k: "portrait", t: qsTr("Portrait blur") }]
                Rectangle {
                    id: bm
                    required property var modelData
                    width: 120.67; height: 32; radius: 4
                    color: bmHover.hovered ? tile.th.menuHover : "transparent"
                    FluentIcon { x: 6; y: 8; visible: tile.blurKind === bm.modelData.k; name: "checkmark-16"; size: 16; color: tile.th.onFill(bm, tile.th.textStrong) }
                    Text {
                        x: 26; anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.PlainText
                        text: bm.modelData.t
                        font.family: tile.th.font; font.pixelSize: 14
                        color: tile.th.onFill(bm, tile.th.textStrong)
                    }
                    HoverHandler { id: bmHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { blurMenu.close(); tile.blurPicked(bm.modelData.k) } }
                    Accessible.role: Accessible.RadioButton
                    Accessible.name: bm.modelData.t
                    Accessible.checked: tile.blurKind === bm.modelData.k
                }
            }
        }
    }
    ToolTip.visible: hover.hovered && tile.kind === "image" && tile.label.length > 0
    ToolTip.delay: 500
    ToolTip.text: tile.label
    Accessible.role: tile.kind === "showall" || tile.kind === "add" ? Accessible.MenuItem : Accessible.CheckBox
    Accessible.name: tile.accessibleName
    Accessible.checked: tile.selected
}
