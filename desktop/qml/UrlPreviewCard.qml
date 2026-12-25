// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import com.ost.desktop
import QtQuick.Effects

// Teams' link preview card (url-preview, measured on winpc 2026-11-15 in
// compose and in a sent message): 460 x 96, radius 6 with Fluent's shadow 2.
// - The picture (120 x 96, cropped to fill) on NeutralBackground4. With no
//   picture, or one not behind Teams' URL proxy, Teams' grey placeholder
//   with the link glyph.
// - The body (340, NeutralBackground2, padding 8 / 12):
//   - the title (14/600, one line) with Remove URL Preview (Dismiss, 20)
//     at its end for the sender;
//   - the description (12/16, two lines);
//   - the link's host name (12/16, NeutralForeground3) at the bottom.
// In a message the whole card opens the link. A bubble narrower than the
// card narrows it to fit (Teams shrinks the body; its picture stays 120).
Item {
    id: card
    /// The window's theme, typed: read it as card.th.<token> (TASK-0666).
    readonly property Theme th: theme
    /// {url, title, description, thumbnail, enabled}
    property var preview: null
    /// Shows Remove URL Preview (compose, and your own messages).
    property bool removable: false
    /// The card opens its link when clicked (messages).
    property bool clickable: false
    /// A collapsed app link card in compose: Expand preview (ArrowMaximize,
    /// 20) 12 left of the X (measured on winpc 2026-11-16).
    property bool expandable: false
    signal removeRequested()
    signal expandRequested()
    width: 460; height: 96

    readonly property string title: preview ? String(preview.title || "").trim() : ""
    readonly property string description: preview ? String(preview.description || "") : ""
    readonly property string url: preview ? String(preview.url || "") : ""
    readonly property string host: { const m = url.match(/^[a-z]+:\/\/([^\/?#:]+)/i); return m ? m[1] : "" }
    // Teams shows only pictures from its URL proxy and media hosts (every
    // preview that reaches this card: received, unfurled in compose, an
    // app's collapsed card), checked by the engine's parsed-URL rule.
    readonly property string thumbnail: {
        const t = preview ? String(preview.thumbnail || "") : ""
        return t && Backends.core.previewPictureAllowed(t) ? t : ""
    }

    RectangularShadow { anchors.fill: surface; radius: 6; blur: 2; color: Qt.rgba(0, 0, 0, 0.12) }
    RectangularShadow { anchors.fill: surface; radius: 6; offset.y: 1; blur: 2; color: Qt.rgba(0, 0, 0, 0.14) }
    Rectangle {
        id: surface
        anchors.fill: parent
        radius: 6
        color: card.th.pick("#F0F0F0", "#0A0A0A", "#000000")
        clip: true
        Item {
            width: 120; height: 96
            // Teams' placeholder: #ccc with the link glyph in #525252.
            Rectangle {
                anchors.fill: parent
                visible: picture.status !== Image.Ready
                color: card.th.hc("#CCCCCC", "#000000")
                FluentIcon { anchors.centerIn: parent; name: "link-20"; size: 48; color: card.th.hc("#525252", "#FFFFFF") }
            }
            Image {
                id: picture
                anchors.fill: parent
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
                source: { Backends.core.emoticonsVersion; return card.thumbnail ? Backends.core.cardImage(card.thumbnail) : "" }
                Accessible.role: Accessible.Graphic
                Accessible.name: qsTr("Url Preview for %1").arg(card.title)
            }
        }
        Rectangle {
            id: cardBody
            x: 120; width: card.width - 120; height: 96
            color: card.th.pick("#FAFAFA", "#1F1F1F", "#000000")
            Text {
                visible: !!card.title
                x: 12; y: 8; width: cardBody.width - 24 - (card.removable ? (card.expandable ? 64 : 32) : 0); height: 20
                verticalAlignment: Text.AlignVCenter
                textFormat: Text.PlainText
                text: card.title
                elide: Text.ElideRight; maximumLineCount: 1
                font.family: card.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                color: card.th.text
            }
            Item {
                visible: card.expandable && !!card.title
                x: cardBody.width - 64; y: 8; width: 20; height: 20
                FluentIcon { anchors.centerIn: parent; name: "arrow-maximize-20"; size: 20; color: card.th.pick("#424242", "#D6D6D6", "#FFFFFF") }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: card.expandRequested() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Expand preview")
            }
            Item {
                visible: card.removable && !!card.title
                x: cardBody.width - 32; y: 8; width: 20; height: 20
                FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: card.th.pick("#424242", "#D6D6D6", "#FFFFFF") }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: card.removeRequested() }
                Accessible.role: Accessible.Button
                Accessible.name: qsTr("Remove URL Preview")
            }
            Text {
                visible: !!card.description
                x: 12; y: card.title ? 28 : 8; width: cardBody.width - 24
                textFormat: Text.PlainText
                text: card.description
                wrapMode: Text.Wrap; elide: Text.ElideRight; maximumLineCount: 2
                font.family: card.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
                color: card.th.text
            }
            Text {
                x: 12; y: 96 - 8 - 16; width: cardBody.width - 24; height: 16
                textFormat: Text.PlainText
                text: card.host
                elide: Text.ElideRight
                font.family: card.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight
                color: card.th.textSecondary
            }
        }
    }
    HoverHandler { enabled: card.clickable; cursorShape: Qt.PointingHandCursor }
    // (Remove URL Preview's corner doesn't open the link.)
    TapHandler {
        enabled: card.clickable
        // (Not where Remove URL Preview sits: 40 from the right, which
        // moves with the card's width.)
        onTapped: ev => { if (!(card.removable && ev.position.x >= card.width - 40 && ev.position.y <= 32)) Backends.core.openExternal(card.url) }
    }
    Accessible.role: card.clickable ? Accessible.Link : Accessible.Grouping
    Accessible.name: card.title || card.url
}
