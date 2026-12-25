// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// A synthetic GitHub-style review card (TASK-0813, issue #611) in both card
// renderers: the app's "[sample[bot]](url)" is one link with that text,
// backslash escapes show the character alone, and nothing runs past the
// card. As an Adaptive Card: the author line in an auto column beside the
// avatar, a pull request title too long for one line without wrap (it ends
// in an ellipsis) and a wrapped comment. As an Office 365 connector card:
// the same lines as a section's activity. Offscreen (tools/ci/qml-tests.sh).
Item {
    // The views read their backends through the Backends registry
    // (TASK-0846): its members are these stand-ins.
    Component.onCompleted: { Backends.core = backend }

    id: root
    width: 700
    height: 900

    // What the cards read from Main.qml's context.
    Ost.Theme { id: theme }
    QtObject {
        id: backend
        property int emoticonsVersion: 0
        function linkHref(url) { return /^https?:\/\//.test(url) ? url : "" }
        function openExternal(url) {}
        function cardImage(url) { return "" }
        function safeCardHtml(h) { return h }
    }

    readonly property string bot: "[sample[bot]](https://github.com/apps/sample)"
    readonly property string title: "[#611 GitHub review cards show raw bot links and cut off long lines, which is what a long pull request title does](https://github.com/octo-org/octo-repo/pull/611)"

    Ost.AdaptiveCard {
        id: adaptive
        cardWidth: 448
        content: ({
            type: "AdaptiveCard", version: "1.4",
            body: [
                { type: "ColumnSet", columns: [
                    { type: "Column", width: "auto", items: [{ type: "Image", url: "https://avatars.example.test/u/1", size: "small", style: "person" }] },
                    { type: "Column", width: "auto", items: [{ type: "TextBlock", wrap: true, text: "**" + root.bot + "** commented on this pull request in [octo-org/a-repository-with-a-rather-long-name](https://github.com/octo-org/a-repository-with-a-rather-long-name)" }] }
                ] },
                { type: "TextBlock", size: "medium", weight: "bolder", text: root.title },
                { type: "TextBlock", wrap: true, text: "Review on \\_private\\_ helpers: \\[nit\\] keep \\*one\\* blank line" },
                // (Codex on #647: explicit breaks in a block without wrap.)
                { type: "TextBlock", text: "First line\nsecond line" },
                // (Codex on #647: stretch columns shrink under a small image.)
                { type: "ColumnSet", columns: [
                    { type: "Column", width: "350px", items: [{ type: "TextBlock", text: "fixed" }] },
                    { type: "Column", width: "stretch", items: [{ type: "Image", url: "https://avatars.example.test/u/2", size: "small" }] },
                    { type: "Column", width: "stretch", items: [{ type: "TextBlock", wrap: true, text: "after" }] }
                ] }
            ]
        })
    }

    Ost.ConnectorCard {
        id: connector
        y: 400
        cardWidth: 452
        content: ({
            title: "Review submitted",
            sections: [{ activityTitle: "**" + root.bot + "** reviewed", activitySubtitle: root.title, activityText: "Review on \\_private\\_ helpers: \\[nit\\]" }]
        })
    }

    TestCase {
        name: "CardMarkdown"
        when: windowShown

        function texts(item, out) {
            out = out || []
            if (item.text !== undefined && item.font !== undefined && item.visible && String(item.text).length)
                out.push(item)
            for (let i = 0; i < item.children.length; i++)
                texts(item.children[i], out)
            return out
        }
        function shown(card, part) {
            return texts(card).filter(t => String(t.text).indexOf(part) >= 0)
        }

        function test_botLinkIsOneLink() {
            for (const card of [adaptive, connector]) {
                const t = shown(card, "sample[bot]")
                verify(t.length === 1, card + ": the bot's line")
                verify(/<a href="https:\/\/github.com\/apps\/sample"[^>]*>sample\[bot\]<\/a>/.test(t[0].text), "a link with sample[bot] as its text: " + t[0].text)
                verify(String(t[0].text).indexOf("](") < 0, "no raw Markdown left: " + t[0].text)
            }
        }

        function test_escapesShowTheCharacter() {
            for (const card of [adaptive, connector]) {
                const t = shown(card, "private")
                verify(t.length === 1, card + ": the review line")
                verify(String(t[0].text).indexOf("\\") < 0, "no backslashes: " + t[0].text)
                verify(String(t[0].text).indexOf("_private_") >= 0 && String(t[0].text).indexOf("[nit]") >= 0, "the escaped characters themselves: " + t[0].text)
                verify(String(t[0].text).indexOf("<i>") < 0, "an escaped _ makes no italics: " + t[0].text)
            }
        }

        function test_nothingRunsPastTheCard() {
            for (const card of [adaptive, connector]) {
                tryVerify(() => card.height > 0)
                for (const t of texts(card)) {
                    const p = t.mapToItem(card, 0, 0)
                    const right = p.x + Math.min(t.width, t.contentWidth)
                    verify(p.x >= 0 && right <= card.width - 16 + 0.5, card + ": " + String(t.text).slice(-60) + " ends at " + right + " in a card " + card.width + " wide")
                }
            }
            // The long title without wrap ends in an ellipsis, as Teams',
            // still rich text with its link at 400 in the bolder line.
            const title = shown(adaptive, "#611")[0]
            verify(title.cutShort, "the one-line title is cut")
            verify(String(title.text).indexOf("\u2026") > 0, "with an ellipsis: " + String(title.text).slice(-80))
            verify(title.contentWidth <= title.width + 0.5, "and fits: " + title.contentWidth + " in " + title.width)
            compare(title.textFormat, Text.RichText)
            // The author line in its auto column wraps within the card.
            const author = shown(adaptive, "commented")[0]
            // (Rich text counts its lines as one: its height shows them,
            // 20 a line, the last one a little less on some fonts.)
            verify(author.height > 30, "the author line wraps: " + author.height)
            // ...beside the avatar's column, shrunk as Teams' flex shrinks it
            // (Teams 26304: text at +51.27; the avatar keeps 36 and hangs
            // into the gap), never over the text.
            const ax = author.mapToItem(adaptive, 0, 0).x
            verify(ax > 16 + 12 && ax < 16 + 36 + 12 - 1, "the author line starts where Teams' does: " + ax)
            let pic = null
            ;(function find(it) { if (!it || pic) return; if (String(it).indexOf("QQuickImage") === 0 && it.width === 36) { pic = it; return } for (let i = 0; i < it.children.length; i++) find(it.children[i]) })(adaptive)
            verify(pic, "the avatar")
            let box = pic.parent
            while (box && !box.clip) box = box.parent
            verify(box, "the avatar's column clips what hangs over")
            verify(box.mapToItem(adaptive, 0, 0).x + box.width <= ax + 0.5, "the avatar never reaches the text: " + (box.mapToItem(adaptive, 0, 0).x + box.width) + " / " + ax)
        }

        function test_oneLineBlocksShowOneLine() {
            const t = shown(adaptive, "First line")[0]
            verify(t, "the two-line block without wrap")
            verify(String(t.text).indexOf("second") < 0 && String(t.text).indexOf("<br") < 0, "only its first line: " + t.text)
            verify(t.cutShort && String(t.text).indexOf("\u2026") > 0, "the ellipsis after it: " + t.text)
            verify(t.height <= 20.5, "one line tall: " + t.height)
        }

        function test_shrunkStretchColumnsDontLetAnImageCoverTheNext() {
            const after = shown(adaptive, "after")[0]
            verify(after, "the third column's text")
            const x = after.mapToItem(adaptive, 0, 0).x
            let pic = null
            ;(function find(it) { if (!it || pic) return; if (String(it).indexOf("QQuickImage") === 0 && it.width === 36 && it.mapToItem(adaptive, 0, 0).x > 300) { pic = it; return } for (let i = 0; i < it.children.length; i++) find(it.children[i]) })(adaptive)
            verify(pic, "the small image in the stretch column")
            let box = pic.parent
            while (box && !box.clip) box = box.parent
            verify(box, "its column clips")
            verify(box.mapToItem(adaptive, 0, 0).x + box.width <= x + 0.5, "it stops at the next column: " + (box.mapToItem(adaptive, 0, 0).x + box.width) + " / " + x)
        }

        function test_linksAre400() {
            // Teams draws card links at 400, in bold text too.
            for (const card of [adaptive, connector]) {
                for (const t of texts(card)) {
                    const links = String(t.text).match(/<a [^>]*>/g) || []
                    for (const l of links)
                        verify(/font-weight:400/.test(l), card + ": " + l)
                }
            }
        }

        function test_connectorLinesDontOverlap() {
            // A wrapped line pushes the next one down (rich text reports one
            // line for a wrapped paragraph: its height decides).
            const ts = texts(connector).map(t => ({ t: t, y: t.mapToItem(connector, 0, 0).y })).sort((p, q) => p.y - q.y)
            const sub = shown(connector, "#611")[0]
            verify(sub.implicitHeight > 30, "the subtitle wraps: " + sub.implicitHeight)
            for (let i = 1; i < ts.length; i++)
                verify(ts[i].y >= ts[i - 1].y + ts[i - 1].t.implicitHeight - 0.5, String(ts[i].t.text).slice(-40) + " at " + ts[i].y + " under " + String(ts[i - 1].t.text).slice(-40) + " ending " + (ts[i - 1].y + ts[i - 1].t.implicitHeight))
        }
    }
}
