// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import com.ost.desktop
import QtQuick.Window

// A channel post's or reply's files, as Teams' posts list and post view
// draw them under the text (file-attachment-grid; measured on winpc
// 2026-12-01, TASK-0421, "OST TEST 421" in OST Test Team > OST test
// channel 2, a 1280 wide window):
// - the grid starts 8 under the text, at its left; each card keeps a
//   1 px margin, so a lone card sits 1 in and 9 down;
// - one file: a 320 wide card (FileCard, `post`) with its 16:9 preview,
//   242 wide in a window under 1024 (Teams' richFilePreviewSingleFile and
//   its Compact form, by isMinWidthBreakpointAtLeast1024; measured in its
//   pop-outs at 588-1280 wide, winpc 2026-12-01, TASK-0433), no wider
//   than the text and, by the window's width (Teams' container queries on
//   its experience layout), at most 190 under 480, 266 under 640, 190
//   under 720 and 266 under 947;
// - several: columns of 240 (190 for a window 360-480 or 640-720 wide),
//   8 apart, two across from a 1280 wide window and one below it; each
//   card the column's width with a 1 px margin on top, rows 8 apart;
// - the reactions follow 17 under the grid (the caller's body).
// A card opens the file (Teams' viewer, `openFileRequested`), Share opens
// Share this file, and ··· opens Teams' menu: Open in Browser, Download,
// Share, Copy link, Favorite / Unfavorite.
Item {
    id: root
    /// The message's files (parse_files' entries).
    property var files: []
    /// Open a file in Teams' viewer; without a handler the browser opens it.
    signal openFileRequested(var file)
    property bool canOpenInViewer: false
    // Tab links (deeplink) aren't files.
    readonly property var cards: (files || []).filter(f => String(f.file_type || "").toLowerCase() !== "deeplink")
    readonly property bool several: cards.length > 1
    // The window's width: Teams' container queries.
    readonly property real ww: Window.width > 0 ? Window.width : 1280
    readonly property real colW: (ww >= 360 && ww < 480) || (ww >= 640 && ww < 720) ? 190 : 240
    readonly property real singleMax: ww < 480 ? 190 : ww < 640 ? 266 : ww < 720 ? 190 : ww < 947 ? 266 : 320
    readonly property int columns: several ? Math.max(1, Math.min(cards.length, ww >= 1280 ? 2 : 1, Math.floor((width + 8) / (colW + 8)))) : 1
    readonly property real singleW: ww >= 1024 ? 320 : 242
    readonly property real cardW: several ? colW : Math.max(120, Math.min(singleW, singleMax, width - 2))
    visible: cards.length > 0
    implicitHeight: cards.length ? 8 + grid.height + (several ? 0 : 1) : 0
    height: implicitHeight
    property int thumbsRev: 0
    Connections {
        target: Backends.core
        function onThumbnailReady(url) { root.thumbsRev++ }
    }

    Grid {
        id: grid
        y: 8
        columns: root.columns
        columnSpacing: 8
        rowSpacing: 8
        Repeater {
            model: root.cards
            Item {
                id: cell
                required property var modelData
                width: root.several ? root.colW : root.cardW + 2
                height: card.height + 1
                FileCard {
                    id: card
                    x: 1; y: 1
                    post: true
                    width: root.cardW
                    file: cell.modelData
                    thumbnail: {
                        root.thumbsRev
                        return Backends.core.fileThumbnail(cell.modelData.object_url || "")
                    }
                    onOpenRequested: root.open(cell.modelData)
                    onShareRequested: menu.act(cell.modelData, "Share")
                    onMenuRequested: anchor => menu.openFor(cell.modelData, anchor)
                }
            }
        }
    }

    function open(file) {
        if (root.canOpenInViewer) root.openFileRequested(file)
        else Backends.core.openExternal(file.share_url || file.object_url)
    }
    FileCardMenu { id: menu }

    /// Harness: each card's place and size in this grid.
    function cardsForTest() {
        const out = []
        for (let i = 0; i < grid.children.length; i++) {
            const c = grid.children[i]
            if (!c.modelData) continue
            const p = c.mapToItem(root, 1, 1)
            const fc = c.children[0]
            out.push({ name: c.modelData.name, x: p.x, y: p.y, width: root.cardW, height: c.height - 1, hasPreview: !!fc && fc.hasPreview, previewArea: !!fc && fc.previewArea, thumbnail: fc ? fc.thumbnail : "" })
        }
        return out
    }
}
