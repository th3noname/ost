// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick

import com.ost.desktop
// A message's text, as the chat draws it (the engine's safe HTML).
Text {
    id: root
    /// The window's theme, typed: read it as root.th.<token> (TASK-0666).
    readonly property Theme th: theme
    property var message
    /// Right to left, a message keeps its own direction (Teams' dir="auto").
    readonly property bool ostAutoDirection: true
    /// Find's terms to mark in it.
    property var mark: []
    lineHeight: 20; lineHeightMode: Text.FixedHeight
    text: !message ? "" : message.deleted ? qsTr("This message has been deleted.")
        : "<style>a { color: " + root.th.link + "; text-decoration: none; } .mention { color: " + root.th.brandForeground1
          + "; } .mention-me { color: " + root.th.mentionMe + "; font-weight: 700; }"
          // Paragraphs with no space between them, as in the chat (a Channel
          // Agent's welcome in a posts channel, measured 2026-11-22: <p>s 20
          // apart).
          + " p { margin-top: 0px; margin-bottom: 0px; }</style>" + (mark && mark.length ? root.th.markTerms(message.html ? root.th.messageHtml(message.html) : root.th.esc(message.text), mark) : message.html ? root.th.messageHtml(message.html) : root.th.esc(message.text))
    textFormat: message && message.deleted ? Text.PlainText : Text.RichText
    wrapMode: Text.Wrap
    font.family: root.th.font; font.pixelSize: root.th.base
    font.italic: !!message && message.deleted === true
    // (Teams' tombstone is italic in the normal text colour: a channel
    // reply's on Discover, measured 2026-11-28, as a chat's.)
    color: root.th.text
    linkColor: root.th.link
    onLinkActivated: link => Backends.core.openExternal(link)
    HoverHandler { cursorShape: parent && parent.hoveredLink ? Qt.PointingHandCursor : Qt.IBeamCursor }
    Accessible.name: message ? message.text : ""
}
