// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop

// Teams' reaction summary (diverse-reaction-summary, measured): pills 26
// tall and 2 apart, each up to three emoticons (20 px "small") and the count
// when over one, ours with a brand border; Teams' overflow "+N" with its
// list; then the add-reaction button. The host is the Conversation (its
// pickers, menus and reaction rules).
Row {
    id: summary
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    property var host
    property string messageId
    property var reactions: []
    // Channel posts show the add button even with no reactions.
    property bool addWhenEmpty: false
    spacing: 2
    readonly property var split: summary.host.splitReactions(summary.reactions)
    readonly property bool atLimit: summary.reactions.filter(r => r.mine).length >= summary.host.reactionLimit
    // Teams' canReact (false in an archived team, TASK-0645).
    readonly property bool canReact: !summary.host || summary.host.canReact !== false
    /// Why a pill can't be clicked: 0 it can, 1 your reaction limit, 2 no
    /// reacting here.
    function refusal(mine) { return !summary.canReact ? 2 : summary.atLimit && !mine ? 1 : 0 }
    Repeater {
        model: summary.split.main
        Rectangle {
            id: pillBox
            required property var modelData
            required property int index
            readonly property bool forcedWho: summary.host.forceWhoId === summary.messageId && index === 0
            onForcedWhoChanged: if (forcedWho) summary.host.openWhoReacted(pillBox, summary.messageId, modelData, false)
            readonly property var variants: modelData.variants && modelData.variants.length ? modelData.variants : [modelData.key]
            width: 7 + variants.length * 20 + (modelData.count > 1 ? 4 + countText.implicitWidth : 0) + 7
            height: 26; radius: 13
            color: summary.th.surface
            border.color: modelData.mine ? summary.th.brand : summary.th.divider
            border.width: modelData.mine ? 1.33 : 1
            Row {
                x: 7; y: 3
                Repeater {
                    model: pillBox.variants
                    Emoticon { required property string modelData; key: modelData; named: "small"; size: 20 }
                }
            }
            Text {
                id: countText
                visible: pillBox.modelData.count > 1
                x: 7 + pillBox.variants.length * 20 + 4; anchors.verticalCenter: parent.verticalCenter
                textFormat: Text.PlainText
                text: pillBox.modelData.count
                font.family: summary.th.font; font.pixelSize: summary.th.small
                font.weight: pillBox.modelData.mine ? Font.DemiBold : Font.Normal
                color: summary.th.text
            }
            HoverHandler {
                id: pillHover
                cursorShape: Qt.PointingHandCursor
                onHoveredChanged: hovered ? summary.host.hoverWhoReacted(pillBox, summary.messageId, pillBox.modelData) : summary.host.leaveWhoReacted()
            }
            // Click toggles: removes our exact reaction, else adds
            // it in our skin tone (Teams); refused at the limit.
            readonly property int refusal: summary.refusal(modelData.mine)
            readonly property bool refused: refusal > 0
            TapHandler { onTapped: if (!pillBox.refused) summary.host.react(summary.messageId, pillBox.modelData.mine ? pillBox.modelData.my_key : Backends.core.emoticonToned(pillBox.modelData.key), !pillBox.modelData.mine) }
            LimitTip { visible: pillBox.refusal === 1 && pillHover.hovered }
            TapHandler { acceptedButtons: Qt.RightButton; onTapped: summary.host.openWhoReacted(pillBox, summary.messageId, pillBox.modelData, true) }
            Accessible.role: Accessible.Button
            Accessible.checked: modelData.mine
            Accessible.name: summary.host.pillLabel(modelData)
        }
    }
    // Hidden pills: "+N", N the people behind them; hovering lists
    // them with their emoji ("More reactions").
    Rectangle {
        id: overflowBtn
        visible: summary.split.overflow.length > 0
        readonly property bool forcedWho: visible && summary.host.forceWhoOverflowId === summary.messageId
        onForcedWhoChanged: if (forcedWho) summary.host.openWhoReacted(overflowBtn, summary.messageId, null, false, summary.split.overflow)
        readonly property int people: summary.split.overflow.reduce((n, r) => n + r.count, 0)
        // Measured: padding 0 6, at least 26 wide.
        width: Math.max(26, overflowText.implicitWidth + 12); height: 26; radius: 13
        color: summary.th.surface
        border.color: summary.th.divider
        Text { id: overflowText; anchors.centerIn: parent; textFormat: Text.PlainText; text: "+" + overflowBtn.people; font.family: summary.th.font; font.pixelSize: summary.th.small; color: summary.th.text }
        HoverHandler {
            id: overflowHover
            cursorShape: Qt.PointingHandCursor
            onHoveredChanged: hovered ? summary.host.hoverWhoReacted(overflowBtn, summary.messageId, null, summary.split.overflow) : summary.host.leaveWhoReacted()
        }
        TapHandler { onTapped: summary.host.openWhoReacted(overflowBtn, summary.messageId, null, true, summary.split.overflow) }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("%n overflow reactions.", "", people)
    }
    Rectangle {
        visible: summary.canReact
        width: 34; height: 26; radius: 13
        color: summary.th.surface
        border.color: summary.th.divider
        FluentIcon { x: 9; y: 5; size: 16; name: addHover.hovered ? "emoji-add-16-filled" : "emoji-add-16"; color: addHover.hovered ? summary.th.brand : summary.th.textStrong }
        HoverHandler { id: addHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: summary.host.openReactionPicker(summary.messageId, parent) }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("More reactions")
    }
}
