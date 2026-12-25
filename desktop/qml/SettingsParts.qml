// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import com.ost.desktop
import "settings_rows.mjs" as SettingsRows

// (Not `pragma ComponentBehavior: Bound`: other files make these inline
// components, which Qt refuses for a bound one, TASK-0782.)
// The pieces Teams' Settings pages are built from (measured on winpc
// 2026-11-10, Settings ▸ General / Chats and channels):
// - Card: 0.67 #D1D1D1 border, radius 8, padding 20 x 12; its icon (20)
//   at 18.7, 26.7, its title (14/20) at 57, 27 and subtitle (12/16
//   #616161) under it; a single-setting card puts its control on the
//   title's row at the right. Its rows start 42 under the title (16 under
//   a subtitle), at x 57.
// - SwitchRow: 51 tall; the label (14/20) 8 down; "On"/"Off" (14) and a
//   40 x 20 Fluent switch whose right edge is 45 in from the card's.
// - CheckRow: 47 tall; a 16 px Fluent checkbox 8 down and the label 28 in.
// - RadioRow: 32 tall (48 with a second line, 12/16 #616161); a 16 px
//   Fluent radio and the label 28 in.
// - ImageRadio: a 169.3 x 130.3 (or 132) card, radius 4, #E0E0E0 border
//   and shadow2; its picture (140 wide) at 12.7, 14.7; the label (14,
//   #616161 unless chosen) and the radio glyph (20) along its bottom.
Item {
    id: parts

    component Card: Rectangle {
        id: card
        /// The window's theme, typed: read it as card.th.<token> (TASK-0666).
        readonly property Theme th: theme
        property string icon
        property string image: ""
        property string title
        property string subtitle
        /// A control on the title's row (single-setting cards).
        property Component trailing: null
        /// Its top, when it isn't centred on the header row (NaN: centred,
        /// as Teams does).
        property real trailingY: NaN
        /// The control's right margin (57; Teams' Add people box sits 12 in).
        property real trailingRight: 57
        /// The control under the title instead of beside it, from the
        /// title's x less 1 to 9 in from the card's edge, 6 under the
        /// title's line (Teams' Notifications and activity dropdown rows in
        /// a narrow window, settings_rows.mjs, TASK-0670).
        property bool stackTrailing: false
        readonly property var stackedDrop: SettingsRows.cardRowDrop(width, titleX)
        /// The control's top: under the title when stacked, else trailingY.
        readonly property real trailingTop: stackTrailing ? pad + textHeight + SettingsRows.DROP_GAP : trailingY
        default property alias body: bodyCol.data
        // Teams' layout (measured on winpc 2026-11-14): 20.7 padding top
        // and bottom; a header row at least 32 tall holding the title (and
        // subtitle) and the control, both centred on it (a switch counts as
        // its 36 px hit area); the body 16 under the header.
        property real pad: 20.7
        property real bottomPad: 20.6
        /// The header row's least height (Teams' Notifications cards have
        /// none, and their own insets).
        property real minHeader: 32
        property real iconX: 18.7
        property real titleX: 57
        /// The space between the title and the control.
        property real trailingGapX: 24
        /// The title's width, where Teams' wraps it at a set width (NaN:
        /// up to the control).
        property real textWidth: NaN
        /// The subtitle's size: 12 on a 16 px line, or 14 on 20 (Presence).
        property real subtitleSize: 12
        /// Its line height (Teams' work location card uses 17.14).
        property real subtitleLineHeight: subtitleSize > 12 ? 20 : 16
        /// The subtitle's format (RichText where Teams' links aren't
        /// underlined: style them with text-decoration:none).
        property int subtitleFormat: Text.StyledText
        readonly property real textHeight: titleText.height + (subtitle ? subText.height : 0)
        readonly property real controlHeight: trailingLoader.item ? (trailingLoader.item.height <= 20 ? 36 : trailingLoader.item.height) : 0
        readonly property real headerHeight: Math.max(minHeader, textHeight, isNaN(trailingTop) ? controlHeight : 0)
        /// The gap from the header to the body: 16, Teams' usual; 28 over a
        /// row of picture choices, 10.6 over a lone dropdown.
        property real bodyGap: 16
        readonly property real bodyTop: pad + headerHeight + bodyGap
        // The body without its last row's gap (Teams pads 20.6 under the
        // last control itself).
        readonly property real bodyHeight: {
            let h = bodyCol.height
            for (let i = bodyCol.children.length - 1; i >= 0; i--) {
                const c = bodyCol.children[i]
                if (!c.visible || c.height <= 0) continue
                if (c.trailingGap !== undefined) h -= c.trailingGap
                break
            }
            return h
        }
        width: parent ? parent.width : 0
        height: Math.max(bodyCol.visibleChildren.length ? bodyTop + bodyHeight : pad + headerHeight,
                         trailingLoader.item && !isNaN(trailingTop) ? trailingTop + trailingLoader.height : 0) + bottomPad
        radius: 8
        color: "transparent"
        border.color: card.th.pick("#D1D1D1", "#3D3D3D", "#FFFFFF"); border.width: 0.67
        FluentIcon { visible: !card.image; x: card.iconX; y: card.pad + (card.headerHeight - 20) / 2; name: card.icon; size: 20; color: card.th.text }
        // A 32 px picture in the icon's place (Teams' Intelligent call
        // delegation card: 12.7 in, centred on the header row).
        Image { visible: !!card.image; x: 12.7; y: card.pad + (card.headerHeight - 32) / 2; width: 32; height: 32; source: { Backends.core.emoticonsVersion; return Backends.core.picture(String(card.image)) }
            sourceSize: Qt.size(64, 64) }
        Text {
            id: titleText
            x: card.titleX; y: card.pad + (card.headerHeight - card.textHeight) / 2
            // (A set wrap width, measured on a 790 card, moves with the
            // card's width and never reaches past the control or the card's
            // edge: Teams' cards fill the page, TASK-0669.)
            readonly property real room: card.width - card.titleX - (trailingLoader.item && !card.stackTrailing ? trailingLoader.width + card.trailingRight + card.trailingGapX : 29)
            width: !isNaN(card.textWidth) ? Math.min(card.textWidth + card.width - 790, room) : room
            textFormat: Text.PlainText
            text: card.title
            wrapMode: Text.Wrap
            font.family: card.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
            color: card.th.text
        }
        Text {
            id: subText
            visible: !!card.subtitle
            x: card.titleX; y: titleText.y + titleText.height; width: titleText.width
            text: card.subtitle
            wrapMode: Text.Wrap
            font.family: card.th.font; font.pixelSize: card.subtitleSize; lineHeight: card.subtitleLineHeight; lineHeightMode: Text.FixedHeight
            color: card.th.textSecondary
            textFormat: card.subtitleFormat
            linkColor: card.th.brandForeground1
            onLinkActivated: l => card.linkActivated(l)
            HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
        }
        signal linkActivated(string link)
        Loader {
            id: trailingLoader
            x: card.stackTrailing ? card.stackedDrop.x : card.width - card.trailingRight - width
            // (Centred by the control's own height, which is the Loader's:
            // reading the Loader's height here re-entered this binding as
            // setting y resized the Loader, "Binding loop detected for
            // property y", TASK-0443.)
            y: isNaN(card.trailingTop) ? card.pad + (card.headerHeight - (item ? item.height : 0)) / 2 : card.trailingTop
            sourceComponent: card.trailing
        }
        // Stacked, the control stretches to the card's end (its own width
        // comes back when the window widens again).
        Binding {
            target: trailingLoader.item; property: "width"
            value: card.stackedDrop.width
            when: card.stackTrailing && trailingLoader.item !== null
        }
        Column {
            id: bodyCol
            x: 57; y: card.bodyTop
            width: card.width - 57 - 29
        }
        Accessible.role: Accessible.Grouping
        Accessible.name: title
    }

    // A setting the organization's policy locks (TASK-0501): the lock and
    // "Managed by your organization" under its control, which is disabled
    // (Teams' Settings grey the control and say the administrator manages
    // it: settings-app location_settings_managed_by_admin; its meeting
    // options mark locked options "This content is managed by your
    // organization.").
    component Managed: Item {
        id: mg
        /// The window's theme, typed: read it as mg.th.<token> (TASK-0666).
        readonly property Theme th: theme
        property real trailingGap: 0
        /// Under a check box or radio, in line with its label (28).
        property real indent: 0
        width: parent ? parent.width : 0
        height: visible ? 24 : 0
        FluentIcon { id: mgLock; x: mg.indent; y: 4; name: "lock-closed-16"; size: 16; color: mg.th.textSecondary }
        Text {
            x: mgLock.x + mgLock.width + 6; y: 4; width: mg.width - x
            text: qsTr("Managed by your organization")
            wrapMode: Text.Wrap
            font.family: mg.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
            color: mg.th.textSecondary
        }
        Accessible.role: Accessible.StaticText
        Accessible.name: qsTr("This setting is managed by your organization.")
    }

    component SubHeading: Text {
        id: subHeading
        /// The window's theme, typed: read it as subHeading.th.<token> (TASK-0666).
        readonly property Theme th: theme
        property real gapAbove: 0
        width: parent ? parent.width : 0
        topPadding: gapAbove
        wrapMode: Text.Wrap
        font.family: subHeading.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
        color: subHeading.th.text
    }

    // Fluent's Switch with Teams' "On"/"Off" before it.
    component Toggle: Item {
        id: tg
        /// The window's theme, typed: read it as tg.th.<token> (TASK-0666).
        readonly property Theme th: theme
        property bool on
        property bool usable: true
        property string accessibleName
        /// "On" / "Off" before the switch (App permissions' switches have none).
        property bool stateLabel: true
        signal toggled(bool on)
        width: 40 + (stateLabel ? 12 + stateText.implicitWidth : 0); height: 20
        activeFocusOnTab: usable
        Keys.onSpacePressed: if (usable) toggled(!on)
        // Teams' focus outline (a 2 px strokeFocus2 edge 9 px around the
        // state text and the switch, radius 4), as Customize app bar shows
        // it on Show app names.
        Rectangle {
            visible: tg.activeFocus
            anchors.fill: parent; anchors.margins: -9
            radius: 4; color: "transparent"
            border.width: 2; border.color: tg.th.dark || tg.th.highContrast ? "#FFFFFF" : "#000000"
        }
        Text {
            id: stateText
            visible: tg.stateLabel
            anchors.verticalCenter: parent.verticalCenter
            text: tg.on ? qsTr("On", "settings:kbps2mjy6") : qsTr("Off", "settings:k5gb53hl4")
            font.family: tg.th.font; font.pixelSize: 14
            color: tg.usable ? tg.th.text : tg.th.disabled
        }
        Rectangle {
            anchors.right: parent.right
            width: 40; height: 20; radius: 10
            color: !tg.on ? "transparent" : !tg.usable ? tg.th.bgDisabled : th.hovered ? tg.th.brandHover : tg.th.checkedFill
            border.width: tg.on && !tg.th.highContrast ? 0 : 1
            border.color: !tg.usable ? tg.th.disabled : th.hovered ? tg.th.text : tg.th.textSecondary
            Rectangle {
                width: 14; height: 14; radius: 7
                anchors.verticalCenter: parent.verticalCenter
                x: tg.on ? parent.width - width - 3 : 3
                color: tg.on ? (tg.usable ? tg.th.hc("white", "#000000") : tg.th.disabled) : (!tg.usable ? tg.th.disabled : th.hovered ? tg.th.text : tg.th.textSecondary)
                Behavior on x { NumberAnimation { duration: 100 } }
            }
            HoverHandler { id: th; cursorShape: tg.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
            TapHandler { enabled: tg.usable; onTapped: tg.toggled(!tg.on) }
        }
        Accessible.role: Accessible.CheckBox
        Accessible.name: accessibleName
        Accessible.checked: on
        Accessible.onToggleAction: if (usable) toggled(!on)
    }

    component SwitchRow: Item {
        id: sr
        /// The window's theme, typed: read it as sr.th.<token> (TASK-0666).
        readonly property Theme th: theme
        property string label
        property string sublabel
        property bool on
        property bool usable: true
        /// The row's height: the 36 px switch and the gap under it.
        property real rowHeight: 51
        /// The gap under the row's 36 px switch; a card's last row drops it.
        readonly property real trailingGap: rowHeight - 36
        /// A link at the end of the sublabel ("Learn More"), or "".
        property string link
        /// The switch centred on the text (Teams' Connected devices row).
        property bool centred: false
        signal toggled(bool on)
        signal linkActivated()
        width: parent ? parent.width : 0
        height: Math.max(rowHeight, labelCol.height + 15)
        Column {
            id: labelCol
            // Teams' text column stops 10 short of the On/Off label.
            y: 8; width: parent.width - toggle.width - toggle.anchors.rightMargin - 15
            Text { width: parent.width; textFormat: Text.PlainText; text: sr.label; wrapMode: Text.Wrap; font.family: sr.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: sr.usable ? sr.th.text : sr.th.disabled }
            Text {
                visible: !!sr.sublabel; width: parent.width
                textFormat: sr.link ? Text.StyledText : Text.PlainText
                text: sr.link ? sr.sublabel + " <a href=\"link\">" + sr.link + "</a>" : sr.sublabel
                linkColor: sr.th.brandForeground1
                wrapMode: Text.Wrap; font.family: sr.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: sr.th.textSecondary
                onLinkActivated: sr.linkActivated()
                HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
            }
        }
        Toggle {
            id: toggle
            anchors.right: parent.right; anchors.rightMargin: 28
            y: sr.centred ? labelCol.y + (labelCol.height - 36) / 2 + 8 : 8
            on: sr.on; usable: sr.usable; accessibleName: sr.label
            onToggled: v => sr.toggled(v)
        }
        function focusSwitch() { toggle.forceActiveFocus(Qt.TabFocusReason) }
    }

    // Fluent's Checkbox, 16 px.
    component Box: Rectangle {
        id: bx
        /// The window's theme, typed: read it as bx.th.<token> (TASK-0666).
        readonly property Theme th: theme
        property bool checked
        property bool usable: true
        property bool hovered: false
        width: 16; height: 16; radius: 2
        color: !checked ? "transparent" : !usable ? bx.th.bgDisabled : hovered ? bx.th.brandHover : bx.th.checkedFill
        border.width: checked ? 0 : 1
        border.color: !usable ? bx.th.disabled : hovered ? bx.th.text : bx.th.textSecondary
        FluentIcon { visible: bx.checked; anchors.centerIn: parent; name: "checkmark-12"; size: 12; color: bx.th.onFill(bx, bx.usable ? "white" : bx.th.disabled) }
    }

    component CheckRow: Item {
        id: cr
        /// The window's theme, typed: read it as cr.th.<token> (TASK-0666).
        readonly property Theme th: theme
        property string label
        /// A second line under the label (12 px NeutralForeground2).
        property string sublabel
        property bool checked
        property bool usable: true
        property real rowHeight: 47
        /// Where the label wraps (Teams' 332.3 beside a dropdown), else the
        /// row's width.
        property real labelWidth: NaN
        /// The label's theme colour (Fluent's Checkbox, see below).
        readonly property string labelTone: !usable ? "disabled" : checked || ctap.pressed ? "text" : ch.hovered ? "textStrong" : "textSecondary"
        /// The gap under the 32 px checkbox; a card's last row drops it.
        readonly property real trailingGap: Math.max(0, rowHeight - 32)
        signal toggled(bool on)
        width: parent ? parent.width : 0
        height: Math.max(rowHeight, labelText.height + (subText.visible ? subText.height : 0) + 12 + trailingGap)
        Box { y: 8; checked: cr.checked; usable: cr.usable; hovered: ch.hovered }
        // Fluent's Checkbox label (Teams 26304, testpc1 2026-12-11,
        // TASK-0676): NeutralForeground3 unchecked, Foreground2 under the
        // pointer, Foreground1 pressed or checked.
        Text { id: labelText; x: 28; y: 6; width: isNaN(cr.labelWidth) ? parent.width - 28 : cr.labelWidth; textFormat: Text.PlainText; text: cr.label; wrapMode: Text.Wrap; font.family: cr.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
            color: theme[cr.labelTone] }
        Text { id: subText; visible: !!cr.sublabel; x: 28; y: labelText.y + labelText.height; width: parent.width - 28; textFormat: Text.PlainText; text: cr.sublabel; wrapMode: Text.Wrap; font.family: cr.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: cr.th.textSecondary }
        HoverHandler { id: ch; cursorShape: cr.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
        TapHandler { id: ctap; enabled: cr.usable; onTapped: cr.toggled(!cr.checked) }
        // Keyboard: Tab reaches it, Space toggles; Fluent's 2 px focus
        // outline around the box and its label.
        activeFocusOnTab: usable
        Keys.onSpacePressed: if (usable) toggled(!checked)
        Rectangle {
            visible: cr.activeFocus
            x: -4; y: 2; width: Math.min(cr.width + 4, 28 + labelText.contentWidth + 8); height: labelText.y + labelText.height + (subText.visible ? subText.height : 0) + 2
            radius: 4; color: "transparent"
            border.width: 2; border.color: cr.th.dark || cr.th.highContrast ? "#FFFFFF" : "#000000"
        }
        Accessible.role: Accessible.CheckBox
        Accessible.name: label
        Accessible.checked: checked
    }

    // Fluent's Radio, 16 px.
    component Dot: Rectangle {
        id: dot
        /// The window's theme, typed: read it as dot.th.<token> (TASK-0666).
        readonly property Theme th: theme
        property bool checked
        property bool hovered: false
        width: 16; height: 16; radius: 8
        color: "transparent"
        border.width: 1
        border.color: checked ? dot.th.checkedFill : hovered ? dot.th.text : dot.th.textSecondary
        Rectangle { visible: parent.checked; anchors.centerIn: parent; width: 10; height: 10; radius: 5; color: dot.th.brandFill }
    }

    component RadioRow: Item {
        id: rr
        /// The window's theme, typed: read it as rr.th.<token> (TASK-0666).
        readonly property Theme th: theme
        property string label
        property string sublabel
        property bool checked
        /// Off: Teams' disabled radio (#BDBDBD).
        property bool usable: true
        signal picked()
        width: parent ? parent.width : 0
        height: sublabel ? 48 : 32
        Dot { y: 8; checked: rr.checked; hovered: rh.hovered; opacity: rr.usable ? 1 : 0.4 }
        Column {
            x: 28; y: 6; width: parent.width - 28
            Text { id: rrLabel; width: parent.width; textFormat: Text.PlainText; text: rr.label; font.family: rr.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: theme[!rr.usable ? "disabled" : rr.checked || rtap.pressed ? "text" : rh.hovered ? "textStrong" : "textSecondary"] }
            Text { visible: !!rr.sublabel; width: parent.width; textFormat: Text.PlainText; text: rr.sublabel; wrapMode: Text.Wrap; font.family: rr.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: rr.usable ? rr.th.textSecondary : rr.th.disabled }
        }
        HoverHandler { id: rh; enabled: rr.usable; cursorShape: Qt.PointingHandCursor }
        // (Fluent's Radio label: Foreground3, Foreground2 under the pointer,
        // Foreground1 pressed or checked.)
        TapHandler { id: rtap; enabled: rr.usable; onTapped: rr.picked() }
        // Keyboard: Tab reaches it, Space picks; Fluent's 2 px focus outline
        // around the radio and its label.
        activeFocusOnTab: usable
        Keys.onSpacePressed: if (usable) picked()
        Rectangle {
            visible: rr.activeFocus
            x: -4; y: 2; width: Math.min(rr.width + 4, 28 + rrLabel.contentWidth + 8); height: rr.height - 4
            radius: 4; color: "transparent"
            border.width: 2; border.color: rr.th.dark || rr.th.highContrast ? "#FFFFFF" : "#000000"
        }
        Accessible.role: Accessible.RadioButton
        Accessible.name: label
        Accessible.checked: checked
    }

    component ImageRadio: Rectangle {
        id: ir
        /// The window's theme, typed: read it as ir.th.<token> (TASK-0666).
        readonly property Theme th: theme
        property string label
        property string image
        property bool checked
        property real imageHeight: 77
        signal picked()
        width: 169.3; height: imageHeight + 53.3
        radius: 4
        color: ir.th.surface
        border.color: ih.hovered ? ir.th.pick("#C7C7C7", "#5C5C5C", "#1AEBFF") : ir.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF"); border.width: 0.67
        FluentSurface { anchors.fill: parent; z: -1; depth: 2; radius: 4; color: ir.th.surface }
        Image {
            asynchronous: true
            x: 12.7; y: 14.7; width: 140; height: ir.imageHeight
            source: { Backends.core.emoticonsVersion; return Backends.core.picture(String(ir.image)) }
            sourceSize: Qt.size(280, ir.imageHeight * 2)
            fillMode: Image.PreserveAspectFit
        }
        Text { x: 12.7; y: ir.imageHeight + 18.7; textFormat: Text.PlainText; text: ir.label; font.family: ir.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: ir.checked ? ir.th.text : ir.th.textSecondary }
        // (The chosen radio: Theme.radioChosen, white in High contrast as
        // Teams 26334's General tiles; TASK-0675.)
        FluentIcon { x: 132.7; y: ir.imageHeight + 18.7; name: ir.checked ? "radio-button-20-filled" : "circle-20"; size: 20; color: ir.checked ? ir.th.radioChosen : ir.th.textSecondary }
        HoverHandler { id: ih; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: ir.picked() }
        // Keyboard: Tab reaches it, Space picks; Fluent's 2 px focus outline
        // on the tile.
        activeFocusOnTab: true
        Keys.onSpacePressed: picked()
        Rectangle {
            visible: ir.activeFocus
            anchors.fill: parent; anchors.margins: -2
            radius: 6; color: "transparent"
            border.width: 2; border.color: ir.th.dark || ir.th.highContrast ? "#FFFFFF" : "#000000"
        }
        Accessible.role: Accessible.RadioButton
        Accessible.name: label
        Accessible.checked: checked
    }

    // Fluent's secondary Button (96 x 31.3 at least).
    component Button: Rectangle {
        id: bt
        /// The window's theme, typed: read it as bt.th.<token> (TASK-0666).
        readonly property Theme th: theme
        property string label
        /// Fluent's primary button (brand fill, white text).
        property bool primary: false
        /// A 20 px glyph before the label (Fluent's icon button: 12.7 in,
        /// 6 before the text), e.g. Devices' "Make a test call".
        property string icon: ""
        signal clicked()
        width: Math.max(96, btText.implicitWidth + 24 + (icon ? 26 : 0)); height: 31.3; radius: 4
        FluentIcon { visible: !!bt.icon; x: 12.7; anchors.verticalCenter: parent.verticalCenter; name: bt.icon; size: 20; color: bt.th.onFill(bt, !bt.enabled ? bt.th.disabled : bt.th.text) }
        color: primary && !enabled ? bt.th.pick("#F0F0F0", "#141414", "#000000") : primary ? (bh.pressed ? bt.th.brandPressed : bh2.hovered ? bt.th.brandHover : bt.th.brandFill)
            : bh.pressed ? bt.th.menuHover : bh2.hovered ? bt.th.pick("#F5F5F5", "#3D3D3D", "#1AEBFF") : bt.th.surface
        border.color: primary ? "transparent" : bt.th.pick("#D1D1D1", "#5C5C5C", "#FFFFFF"); border.width: 0.67
        Text { id: btText; anchors.centerIn: parent; anchors.horizontalCenterOffset: bt.icon ? 13 : 0; textFormat: Text.PlainText; text: bt.label; font.family: bt.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: bt.th.onFill(bt, !bt.enabled ? bt.th.disabled : bt.primary ? "#FFFFFF" : bt.th.text) }
        HoverHandler { id: bh2; cursorShape: Qt.PointingHandCursor }
        TapHandler { id: bh; onTapped: bt.clicked() }
        // Keyboard: Tab reaches it, Space or Enter presses it; Fluent's 2 px
        // focus outline.
        activeFocusOnTab: enabled
        Keys.onSpacePressed: bt.clicked()
        Keys.onReturnPressed: bt.clicked()
        Keys.onEnterPressed: bt.clicked()
        Rectangle {
            visible: bt.activeFocus
            anchors.fill: parent; radius: 4
            color: "transparent"
            border.width: 2; border.color: bt.th.dark || bt.th.highContrast ? "#FFFFFF" : "#000000"
        }
        Accessible.role: Accessible.Button
        Accessible.name: label
        Accessible.onPressAction: bt.clicked()
    }

    // A link-styled button (brand, 12 or 14 px).
    component Link: Text {
        id: lk
        /// The window's theme, typed: read it as lk.th.<token> (TASK-0666).
        readonly property Theme th: theme
        signal clicked()
        font.family: lk.th.font; font.pixelSize: 14
        color: lh.hovered ? lk.th.brandHover : lk.th.brandForeground1
        font.underline: lh.hovered
        HoverHandler { id: lh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: lk.clicked() }
        Accessible.role: Accessible.Link
        Accessible.name: text
    }

    component Gap: Item { property real size: 0; width: 1; height: size }

    /// Fluent's Divider between a card's rows (NeutralStroke2), as wide as
    /// Teams' (the card less 56.7 each side).
    component Divider: Item {
        id: divider
        /// The window's theme, typed: read it as divider.th.<token> (TASK-0666).
        readonly property Theme th: theme
        width: parent ? parent.width : 0; height: divider.th.tableBorder
        Rectangle { width: parent.width - 27.3; height: divider.th.tableBorder; color: divider.th.pick("#E0E0E0", "#3D3D3D", "#000000") }
    }

    /// A row with a title (14/20), an optional subtitle (12/16) and a
    /// button at its end, centred on the text (Teams' button widget).
    component ButtonRow: Item {
        id: brw
        /// The window's theme, typed: read it as brw.th.<token> (TASK-0666).
        readonly property Theme th: theme
        property string label
        property string sublabel
        property string buttonText
        signal clicked()
        width: parent ? parent.width : 0
        height: Math.max(brCol.height, brBtn.height)
        Column {
            id: brCol
            anchors.verticalCenter: parent.verticalCenter
            width: parent.width - brBtn.width - 27.3 - 24
            Text { width: parent.width; textFormat: Text.PlainText; text: brw.label; wrapMode: Text.Wrap; font.family: brw.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: brw.th.text }
            Text { visible: !!brw.sublabel; width: parent.width; textFormat: Text.PlainText; text: brw.sublabel; wrapMode: Text.Wrap; font.family: brw.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: brw.th.textSecondary }
        }
        Button {
            id: brBtn
            anchors.right: parent.right; anchors.rightMargin: 27.3
            anchors.verticalCenter: parent.verticalCenter
            label: brw.buttonText
            onClicked: brw.clicked()
        }
    }
}
