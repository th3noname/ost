// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic
import "card_markdown.mjs" as CardMd

// A native Adaptive Cards renderer with Teams' host config (824631) and the
// frame Teams draws for cards in messages (944311), measured against cards
// rendered by the desktop client:
// - the card: NeutralCardBackground (#FAFAFA), radius 6, shadow2; content
//   16 in at the sides and bottom, 26 from the top; 448 wide in a chat at
//   least 720 wide, else 360;
// - spacing none 0 / small 8 / default 12 / medium 16 / large 20 /
//   extraLarge 24 / padding 16; a separator is a NeutralStroke1 line in the
//   middle of the spacing;
// - text sizes 12/14/14/18/24 on lines 16/20/20/24/32; weights 300/400/600;
//   colours default #242424, subtle #616161, accent BrandForeground1, good,
//   warning, attention; links BrandForeground1, bold 700;
// - containers with another style get its background and 16 padding;
// - FactSet: titles bold, 16 to the values, rows 6 apart;
// - actions: Fluent buttons (31.3 tall, padding 5 12, NeutralStroke1 border,
//   radius 4, 14/20 semibold), 8 apart, 12 under the body; a ShowCard opens
//   16 under the actions as a full-width emphasis card and its button turns
//   brand-filled.
Item {
    id: card
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    property var content: ({})
    property real cardWidth: 448
    /// Body from the top (Teams: 26; a shared app's card: 16).
    property real topInset: 26
    /// Teams' card frame (background, radius, shadow); off where a host
    /// draws the box itself (the Share form's preview).
    property bool framed: true
    /// What Teams adds under some cards inside the frame (a shared app's
    /// links and buttons).
    property Component footer: null
    /// Room at the frame's bottom for a host's bar (a bot card's response
    /// bar): the card's 16 px bottom padding gives way to it (Teams leaves
    /// 10.67 above the bar).
    property real bottomExtra: 0
    /// Links the host opens itself (openLink) instead of the browser
    /// (Teams opens its own app links in place).
    property bool hostsLinks: false
    signal openLink(string url)
    // The card's ids: shown/hidden state (Action.ToggleVisibility) and the
    // inputs' values.
    property var hidden: ({})
    property var values: ({})
    property string openShowCard: ""
    signal action(var action, var inputs)
    width: cardWidth
    height: frame.height

    readonly property var spacingPx: ({ none: 0, extrasmall: 4, small: 8, default: 12, medium: 16, large: 20, extralarge: 24, padding: 16 })
    readonly property var sizePx: ({ small: 12, default: 14, medium: 14, large: 18, extralarge: 24 })
    readonly property var lineH: ({ small: 16, default: 20, medium: 20, large: 24, extralarge: 32 })
    readonly property var imagePx: ({ small: 36, medium: 54, large: 108 })
    function lc(v, d) { return v === undefined || v === null ? d : String(v).toLowerCase() }
    function spacingOf(e) { const s = lc(e.spacing, "default"); return spacingPx[s] !== undefined ? spacingPx[s] : 12 }
    function styleBg(style) {
        switch (lc(style, "default")) {
        case "emphasis": return card.th.pick("#F5F5F5", "#141414")
        case "accent": return card.th.pick("#F2F4FC", "#00061D")
        case "good": return card.th.pick("#E9F9E8", "#052505")
        case "warning": return card.th.pick("#FFF9F5", "#331C00")
        case "attention": return card.th.pick("#FDF3F4", "#3B1418")
        default: return card.th.pick("#FAFAFA", "#1F1F1F")
        }
    }
    function colorOf(c, subtle) {
        switch (lc(c, "default")) {
        case "accent": return card.th.brandForeground1
        case "good": return card.th.successFg
        case "warning": return card.th.pick("#8A3707", "#F9E2AE")
        case "attention": return card.th.pick("#B10E1C", "#DC626D")
        case "light": return card.th.pick("#FFFFFF", "#FFFFFF")
        case "dark": return card.th.pick("#242424", "#242424")
        default: return subtle ? card.th.textSecondary : card.th.text
        }
    }
    function weightOf(w) { const v = lc(w, "default"); return v === "bolder" ? Font.DemiBold : v === "lighter" ? Font.Light : Font.Normal }
    function shown(e) {
        if (!e) return false
        if (e.id && hidden[e.id] !== undefined) return !hidden[e.id]
        return e.isVisible !== false
    }
    function toggle(targets) {
        const h = Object.assign({}, hidden)
        for (const t of targets || []) {
            const id = typeof t === "string" ? t : t.elementId
            if (!id) continue
            const now = h[id] !== undefined ? !h[id] : false
            let vis = typeof t === "string" || t.isVisible === undefined ? !now : t.isVisible
            h[id] = !vis
        }
        hidden = h
    }
    function setValue(id, v) { if (!id) return; const o = Object.assign({}, values); o[id] = v; values = o }
    function run(a) {
        const t = lc(a.type, "")
        if (t === "action.openurl") { if (card.hostsLinks) card.openLink(a.url); else Backends.core.openExternal(a.url) }
        else if (t === "action.showcard") openShowCard = openShowCard === (a.id || a.title) ? "" : (a.id || a.title)
        else if (t === "action.togglevisibility") toggle(a.targetElements)
        else card.action(a, values)
    }
    /// A card link's href, or "" for a link Teams wouldn't open (file:,
    /// smb:, other apps' schemes: shown as plain text, as Teams' sanitizer
    /// leaves them).
    function href(url) { return url ? Backends.core.linkHref(String(url)) : "" }
    // Markdown as Teams' cards support it: **bold**, _italic_ / *italic*,
    // [links](url) (their text may hold brackets: "[sample[bot]](url)"),
    // backslash escapes, "- " and "1. " lists, line breaks.
    function markdown(t) {
        if (t === undefined || t === null) return ""
        // Escaped characters wait as stand-ins no rule reads (TASK-0813).
        // Links become markers first, so the other rules never reach into
        // an href; refused links keep only their text.
        const links = []
        let s = CardMd.replaceLinks(CardMd.protectEscapes(String(t).replace(/[\u0001-\u0003]/g, "")),
            (label, url) => { var h = card.href(url); if (!h) return label; links.push(h); return "\u0001" + (links.length - 1) + "\u0002" + label + "\u0003" })
        s = card.th.esc(s)
        s = s.replace(/\*\*([^*]+)\*\*/g, '<b style="font-weight:700">$1</b>')
        s = s.replace(/(^|[^\w*])\*([^*\n]+)\*(?!\*)/g, '$1<i>$2</i>')
        s = s.replace(/(^|[^\w])_([^_\n]+)_(?!\w)/g, '$1<i>$2</i>')
        s = s.replace(/\u0001(\d+)\u0002/g, (m, i) => '<a href="' + links[Number(i)] + '" style="color:' + card.th.brandForeground1 + ';font-weight:400">').replace(/\u0003/g, "</a>")
        const lines = s.split(/\r?\n/)
        let out = "", list = ""
        for (const line of lines) {
            const ul = /^\s*[-*]\s+(.*)$/.exec(line), ol = /^\s*\d+\.\s+(.*)$/.exec(line)
            if (ul || ol) {
                const tag = ul ? "ul" : "ol"
                if (list !== tag) { if (list) out += "</" + list + ">"; out += "<" + tag + ">"; list = tag }
                out += "<li>" + (ul || ol)[1] + "</li>"
            } else {
                if (list) { out += "</" + list + ">"; list = "" }
                out += (out && !out.endsWith(">") ? "<br>" : "") + line
            }
        }
        if (list) out += "</" + list + ">"
        return CardMd.restoreEscapes(out, card.th.esc)
    }

    FluentSurface {
        id: frame
        width: card.cardWidth
        height: body.y + body.height + (actions.visible ? 12 + actions.height : 0)
            + (showCardHost.visible ? 16 + showCardHost.height : 16)
            + (footerSlot.item ? (footerSlot.item as Item).height : 0)
            + (card.bottomExtra > 0 ? card.bottomExtra - 5.33 : 0)
        depth: card.framed ? 2 : 0; radius: 6
        color: card.framed ? card.styleBg("default") : "transparent"
        ElementList {
            id: body
            x: 16; y: card.topInset; width: card.cardWidth - 32
            items: card.content && card.content.body ? card.content.body : []
            parentStyle: "default"
            // The card's own selectAction: its body is the button.
            TapHandler {
                enabled: !!(card.content && card.content.selectAction)
                onTapped: card.run(card.content.selectAction)
            }
            HoverHandler { enabled: !!(card.content && card.content.selectAction); cursorShape: Qt.PointingHandCursor }
        }
        ActionRow {
            id: actions
            visible: !!(card.content && card.content.actions && card.content.actions.length)
            x: 16; y: body.y + body.height + 12; width: card.cardWidth - 32
            actions: card.content && card.content.actions ? card.content.actions.slice(0, 6) : []
        }
        Loader {
            id: footerSlot
            x: 16; width: card.cardWidth - 32
            y: body.y + body.height + (actions.visible ? 12 + actions.height : 0)
            sourceComponent: card.footer
        }
        // The open ShowCard, edge to edge.
        Rectangle {
            id: showCardHost
            readonly property var shownAction: (card.content && card.content.actions || []).find(a => card.lc(a.type, "") === "action.showcard" && (a.id || a.title) === card.openShowCard)
            visible: !!shownAction
            x: 0; y: actions.y + actions.height + 16
            width: card.cardWidth; height: visible ? sub.y + sub.height + 16 : 0
            color: card.styleBg("emphasis")
            radius: 6
            Rectangle { width: parent.width; height: 6; color: parent.color }
            ElementList {
                id: sub
                x: 16; y: 16; width: card.cardWidth - 32
                items: showCardHost.shownAction && showCardHost.shownAction.card ? (showCardHost.shownAction.card.body || []) : []
                parentStyle: "emphasis"
            }
        }
    }

    // A vertical list of elements with Teams' spacing and separators.
    component ElementList: Column {
        id: list
        property var items: []
        property string parentStyle: "default"
        Repeater {
            model: list.items
            Column {
                id: slot
                required property var modelData
                required property int index
                readonly property bool visibleNow: card.shown(modelData)
                readonly property bool firstShown: { for (let i = 0; i < index; i++) if (card.shown(list.items[i])) return false; return true }
                visible: visibleNow
                width: list.width
                Item {
                    visible: !slot.firstShown
                    width: list.width
                    height: card.spacingOf(slot.modelData) + (slot.modelData.separator === true ? card.th.tableBorder : 0)
                    Rectangle {
                        visible: slot.modelData.separator === true
                        y: card.spacingOf(slot.modelData) / 2; width: parent.width; height: card.th.tableBorder
                        color: card.th.stroke
                    }
                }
                Loader {
                    width: list.width
                    sourceComponent: card.componentFor(slot.modelData.type)
                    onLoaded: { item.e = slot.modelData; item.parentStyle = list.parentStyle }
                }
            }
        }
    }
    // The natural width of a column's elements (Teams' "auto" columns).
    FontMetrics { id: fmNormal; font.family: card.th.font; font.pixelSize: 14 }
    FontMetrics { id: fmBold; font.family: card.th.font; font.pixelSize: 14; font.weight: Font.DemiBold }
    FontMetrics { id: fmLight; font.family: card.th.font; font.pixelSize: 14; font.weight: Font.Light }
    function naturalWidth(items) {
        let w = 0
        for (const i of items) {
            const t = lc(i.type, "")
            if (t === "textblock") {
                // Metrics at 14 px, scaled to the block's size.
                const fm = lc(i.weight, "default") === "bolder" ? fmBold : lc(i.weight, "default") === "lighter" ? fmLight : fmNormal
                const k = (sizePx[lc(i.size, "default")] || 14) / 14
                for (const line of CardMd.plainText(i.text).split("\n")) w = Math.max(w, fm.advanceWidth(line) * k)
            } else if (t === "image") {
                w = Math.max(w, i.width && /px$/.test(String(i.width)) ? parseFloat(i.width) : (imagePx[lc(i.size, "")] || 54))
            } else if (t === "icon") {
                w = Math.max(w, ({ xxsmall: 16, xsmall: 20, small: 24, standard: 32, medium: 48, large: 56, xlarge: 72, xxlarge: 96 })[lc(i.size, "standard")] || 32)
            } else if (t === "container") {
                w = Math.max(w, naturalWidth(i.items || []))
            } else if (t === "actionset") {
                w = Math.max(w, 120)
            }
        }
        return Math.ceil(w)
    }
    function componentFor(type) {
        switch (lc(type, "")) {
        case "textblock": return textBlock
        case "richtextblock": return richTextBlock
        case "image": return imageEl
        case "icon": return iconEl
        case "imageset": return imageSet
        case "container": return container
        case "carousel": return carousel
        case "columnset": return columnSet
        case "factset": return factSet
        case "actionset": return actionSet
        case "table": return table
        case "input.text": case "input.number": case "input.date": case "input.time": return textInput
        case "input.toggle": return toggleInput
        case "input.choiceset": return choiceInput
        default: return null
        }
    }

    Component {
        id: textBlock
        Text {
            property var e: ({})
            property string parentStyle
            readonly property string sz: card.lc(e.size, "default")
            width: parent ? parent.width : 0
            // One that may be cut ends in an ellipsis as Teams' (TASK-0813).
            // Qt elides no rich text: one without wrap stays rich text (its
            // links at 400 in bold text, as Teams') cut to what fits with
            // the ellipsis (fit); one with maxLines is styled text, elided.
            readonly property bool clamp: e.wrap === true && e.maxLines > 0
            readonly property bool oneLine: e.wrap !== true
            // One line only: its first line of text, the ellipsis after it
            // when more lines follow (rich text has no maximumLineCount;
            // Codex on #647).
            readonly property var lines: String(e.text === undefined || e.text === null ? "" : e.text).split(/\r?\n/).filter(l => l.trim() !== "")
            readonly property bool more: oneLine && lines.length > 1
            readonly property string html: card.markdown(oneLine ? (lines[0] || "") : e.text)
            /// The characters that fit with the ellipsis (-1: all fit).
            property int fitCount: -1
            /// Cut short to fit (one line).
            readonly property bool cutShort: oneLine && fitCount >= 0
            text: (clamp ? "" : card.th.linkCss(linkColor)) + (cutShort ? CardMd.truncateHtml(html, fitCount) : html)
            textFormat: clamp ? Text.StyledText : Text.RichText
            wrapMode: e.wrap === true ? Text.Wrap : Text.NoWrap
            elide: clamp ? Text.ElideRight : Text.ElideNone
            function fit() {
                if (!oneLine) return
                const css = card.th.linkCss(linkColor)
                const fits = h => { fitMeasure.text = css + h; return fitMeasure.implicitWidth <= width + 0.5 }
                if (!more && (width <= 0 || fits(html))) { fitCount = -1; return }
                let lo = 0, hi = CardMd.visibleLength(html)
                while (lo < hi) { const mid = Math.ceil((lo + hi) / 2); if (fits(CardMd.truncateHtml(html, mid))) lo = mid; else hi = mid - 1 }
                fitCount = lo
            }
            onWidthChanged: fit()
            onHtmlChanged: fit()
            onMoreChanged: fit()
            Component.onCompleted: fit()
            Text {
                id: fitMeasure
                visible: false
                textFormat: Text.RichText; wrapMode: Text.NoWrap
                font: parent.font
            }
            maximumLineCount: e.maxLines > 0 ? e.maxLines : (e.wrap === true ? 100000 : 1)
            lineHeight: card.lineH[sz] || 20; lineHeightMode: Text.FixedHeight
            font.family: card.lc(e.fontType, "") === "monospace" ? "monospace" : card.th.font
            font.pixelSize: card.sizePx[sz] || 14
            font.weight: card.weightOf(e.weight)
            color: card.colorOf(e.color, e.isSubtle === true)
            linkColor: card.th.brandForeground1
            horizontalAlignment: card.lc(e.horizontalAlignment, "left") === "center" ? Text.AlignHCenter : card.lc(e.horizontalAlignment, "left") === "right" ? Text.AlignRight : Text.AlignLeft
            onLinkActivated: link => Backends.core.openExternal(link)
            HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
        }
    }
    Component {
        id: richTextBlock
        Text {
            property var e: ({})
            property string parentStyle
            width: parent ? parent.width : 0
            textFormat: Text.RichText
            wrapMode: Text.Wrap
            lineHeight: 20; lineHeightMode: Text.FixedHeight
            font.family: card.th.font; font.pixelSize: 14
            color: card.th.text
            linkColor: card.th.brandForeground1
            horizontalAlignment: card.lc(e.horizontalAlignment, "left") === "center" ? Text.AlignHCenter : card.lc(e.horizontalAlignment, "left") === "right" ? Text.AlignRight : Text.AlignLeft
            text: card.th.linkCss(linkColor) + (e.inlines || []).map(r => {
                if (typeof r === "string") return card.markdown(r)
                var t = card.th.esc(r.text || "")
                var st = []
                st.push("font-size:" + (card.sizePx[card.lc(r.size, "default")] || 14) + "px")
                st.push("color:" + card.colorOf(r.color, r.isSubtle === true))
                if (card.lc(r.weight, "") === "bolder") st.push("font-weight:600")
                if (r.italic) st.push("font-style:italic")
                if (r.strikethrough) st.push("text-decoration:line-through")
                if (r.underline) st.push("text-decoration:underline")
                if (r.highlight) st.push("background-color:" + card.th.pick("#FFEDD6", "#4D2A00"))
                if (card.lc(r.fontType, "") === "monospace") st.push("font-family:monospace")
                t = '<span style="' + st.join(";") + '">' + t + "</span>"
                var link = r.selectAction && card.lc(r.selectAction.type, "") === "action.openurl" ? card.href(r.selectAction.url) : ""
                if (link) t = '<a href="' + link + '">' + t + "</a>"
                return t
            }).join("")
            onLinkActivated: link => Backends.core.openExternal(link)
        }
    }
    Component {
        id: imageEl
        Item {
            id: img
            property var e: ({})
            property string parentStyle
            readonly property string sz: card.lc(e.size, "auto")
            readonly property real fixedW: e.width && /px$/.test(String(e.width)) ? parseFloat(e.width) : (card.imagePx[sz] || 0)
            readonly property real fixedH: e.height && /px$/.test(String(e.height)) ? parseFloat(e.height) : 0
            readonly property real boxW: fixedW > 0 ? fixedW : sz === "stretch" ? width : Math.min(width, pic.implicitWidth)
            readonly property real boxH: fixedH > 0 ? fixedH : (pic.implicitWidth > 0 ? boxW * pic.implicitHeight / pic.implicitWidth : boxW)
            width: parent ? parent.width : 0
            height: boxH
            Item {
                id: picBox
                width: img.boxW; height: img.boxH
                x: card.lc(img.e.horizontalAlignment, "left") === "center" ? (img.width - width) / 2 : card.lc(img.e.horizontalAlignment, "left") === "right" ? img.width - width : 0
                readonly property real corner: card.lc(img.e.style, "") === "person" ? width / 2 : card.lc(img.e.style, "") === "roundedcorners" ? 6 : 0
                Rectangle { anchors.fill: parent; visible: !!img.e.backgroundColor; color: img.e.backgroundColor || "transparent"; radius: picBox.corner }
                Image {
                    id: pic
                    anchors.fill: parent
                    source: { Backends.core.emoticonsVersion; return Backends.core.cardImage(img.e.url || "") }
                    fillMode: picBox.corner > 0 ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                    asynchronous: true
                    smooth: true
                }
                // Person images are round; "roundedCorners" ones have 6 px
                // corners (Teams' renderer).
                RoundedCorners {
                    visible: picBox.corner > 0
                    anchors.fill: parent
                    radius: picBox.corner
                    background: card.styleBg(img.parentStyle)
                }
                TapHandler {
                    enabled: !!img.e.selectAction
                    onTapped: card.run(img.e.selectAction)
                }
                Accessible.role: Accessible.Graphic
                Accessible.name: img.e.altText || ""
            }
        }
    }
    // Teams' Icon element: a Fluent icon by name, fetched as Teams fetches
    // it (its Fluent icon CDN, {Name}/{Name}.json: SVG paths per style and
    // size). Sizes as Teams': xxSmall 16 … xxLarge 96; the nearest drawn
    // size is scaled.
    Component {
        id: iconEl
        Item {
            id: ic
            property var e: ({})
            property string parentStyle
            readonly property int px: ({ xxsmall: 16, xsmall: 20, small: 24, standard: 32, medium: 48, large: 56, xlarge: 72, xxlarge: 96 })[card.lc(e.size, "standard")] || 32
            readonly property bool filled: card.lc(e.style, "regular") === "filled"
            readonly property color tint: card.colorOf(e.color, false)
            property string svg: ""
            width: parent ? parent.width : 0
            height: px
            function load() {
                const name = String(e.name || "").replace(/[^A-Za-z0-9_]/g, "")
                if (!name) return
                const url = "https://res-1.cdn.office.net/assets/fluentui-react-icons/2.0.226/" + name + "/" + name + ".json"
                const draw = json => {
                    var set = json[ic.filled ? "filled" : "regular"] || json.regular || json.filled
                    if (!set) return
                    // Teams' choice: the nearest size, the smaller on a tie.
                    var sizes = Object.keys(set).map(Number).sort((a, b) => a - b)
                    var pick = sizes[sizes.length - 1]
                    for (var i = 0; i < sizes.length; i++) if (ic.px <= sizes[i]) {
                        pick = i > 0 && ic.px - sizes[i - 1] < sizes[i] - ic.px ? sizes[i - 1] : sizes[i]
                        break
                    }
                    var paths = set[String(pick)].map(d => '<path d="' + d + '" fill="' + ic.tint + '"/>').join("")
                    ic.svg = "data:image/svg+xml;utf8," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="' + pick + '" height="' + pick + '" viewBox="0 0 ' + pick + " " + pick + '">' + paths + "</svg>")
                }
                const cached = IconCache.get(url)
                if (cached !== undefined) { draw(cached); return }
                const xhr = new XMLHttpRequest()
                xhr.onreadystatechange = function() {
                    if (xhr.readyState !== XMLHttpRequest.DONE || xhr.status !== 200) return
                    try { var j = JSON.parse(xhr.responseText); IconCache.put(url, j); draw(j) } catch (err) {}
                }
                xhr.open("GET", url)
                xhr.send()
            }
            onEChanged: load()
            onTintChanged: load()
            Image {
                width: ic.px; height: ic.px
                x: card.lc(ic.e.horizontalAlignment, "left") === "center" ? (ic.width - width) / 2 : card.lc(ic.e.horizontalAlignment, "left") === "right" ? ic.width - width : 0
                source: ic.svg
                sourceSize: Qt.size(ic.px * 2, ic.px * 2)
                TapHandler { enabled: !!ic.e.selectAction; onTapped: card.run(ic.e.selectAction) }
            }
            Accessible.role: Accessible.Graphic
            Accessible.name: String(e.name || "")
        }
    }
    Component {
        id: imageSet
        Flow {
            id: imageFlow
            property var e: ({})
            property string parentStyle
            width: parent ? parent.width : 0
            spacing: 10
            Repeater {
                model: imageFlow.e.images || []
                Image {
                    required property var modelData
                    readonly property real side: card.imagePx[card.lc(imageFlow.e.imageSize, "medium")] || 54
                    width: side; height: side
                    source: { Backends.core.emoticonsVersion; return Backends.core.cardImage(modelData.url || "") }
                    fillMode: Image.PreserveAspectFit
                    asynchronous: true
                }
            }
        }
    }
    Component {
        id: container
        Rectangle {
            id: cont
            property var e: ({})
            property string parentStyle
            readonly property string myStyle: card.lc(e.style, parentStyle)
            readonly property bool styled: !!e.style && myStyle !== parentStyle
            readonly property real pad: styled ? 16 : 0
            width: parent ? parent.width : 0
            height: Math.max(inner.height + 2 * pad, e.minHeight ? parseFloat(e.minHeight) : 0)
            color: styled ? card.styleBg(myStyle) : "transparent"
            Image {
                visible: !!cont.e.backgroundImage
                anchors.fill: parent
                source: { Backends.core.emoticonsVersion; return cont.e.backgroundImage ? Backends.core.cardImage(typeof cont.e.backgroundImage === "string" ? cont.e.backgroundImage : cont.e.backgroundImage.url) : "" }
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
            }
            ElementList {
                id: inner
                x: cont.pad; width: cont.width - 2 * cont.pad
                y: card.lc(cont.e.verticalContentAlignment, "top") === "center" ? (cont.height - height) / 2 : card.lc(cont.e.verticalContentAlignment, "top") === "bottom" ? cont.height - height - cont.pad : cont.pad
                items: cont.e.items || []
                parentStyle: cont.myStyle
            }
            TapHandler { enabled: !!cont.e.selectAction; onTapped: card.run(cont.e.selectAction) }
        }
    }
    // Carousel (Adaptive Cards 1.6; Teams' enableAdaptiveCardCarousel),
    // measured on winpc 2026-11-13 ("OST TEST 125"): one page at a time (the
    // tallest page's height), then 12 lower a 24 px row centred: Previous
    // (‹, #424242), the dots (24 x 24 each: the current a 16 x 8 pill, the
    // others 8 x 8 at 65%, #242424) and Next (›), 6 apart; 16 under it.
    // Previous and Next wrap around; "timer" (ms) turns the pages itself.
    Component {
        id: carousel
        Item {
            id: car
            property var e: ({})
            property string parentStyle
            property int page: 0
            readonly property var pages: (e.pages || []).filter(p => card.shown(p))
            property real pageH: 0
            function measure() { let h = 0; for (let i = 0; i < pageRep.count; i++) { const it = pageRep.itemAt(i); if (it) h = Math.max(h, it.height) } pageH = h }
            width: parent ? parent.width : 0
            height: pageH + 12 + 24 + 16
            function step(d) { if (pages.length) page = (page + d + pages.length) % pages.length }
            Repeater {
                id: pageRep
                model: car.pages
                ElementList {
                    required property var modelData
                    required property int index
                    // Every page stays laid out (the tallest sets the height);
                    // only the current one shows and takes input.
                    opacity: index === car.page ? 1 : 0
                    enabled: index === car.page
                    width: car.width
                    items: modelData.items || []
                    parentStyle: car.parentStyle
                    onHeightChanged: car.measure()
                    Component.onCompleted: car.measure()
                    TapHandler { enabled: !!parent.modelData.selectAction; onTapped: card.run(parent.modelData.selectAction) }
                }
            }
            Timer {
                running: car.pages.length > 1 && Number(car.e.timer) > 0 && car.visible
                interval: Math.max(1000, Number(car.e.timer) || 5000); repeat: true
                onTriggered: car.step(1)
            }
            Row {
                visible: car.pages.length > 1
                anchors.horizontalCenter: parent.horizontalCenter
                y: car.pageH + 12
                spacing: 6
                component NavButton: Rectangle {
                    id: nb
                    property bool next: false
                    width: 24; height: 24; radius: 4
                    color: nbh.hovered ? card.th.menuHover : "transparent"
                    FluentIcon { anchors.centerIn: parent; size: 20; name: nb.next ? "chevron-right-20" : "chevron-left-20"; color: card.th.onFill(nb, card.th.textStrong) }
                    HoverHandler { id: nbh; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: car.step(nb.next ? 1 : -1) }
                    Accessible.role: Accessible.Button
                    Accessible.name: next ? qsTr("Next page") : qsTr("Previous page")
                }
                NavButton {}
                Row {
                    Repeater {
                        model: car.pages.length
                        Item {
                            required property int index
                            width: 24; height: 24
                            Rectangle {
                                anchors.centerIn: parent
                                width: parent.index === car.page ? 16 : 8; height: 8; radius: 4
                                color: card.th.text
                                opacity: parent.index === car.page ? 1 : 0.65
                            }
                            HoverHandler { cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: car.page = parent.index }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Page %1 of %2").arg(index + 1).arg(car.pages.length)
                        }
                    }
                }
                NavButton { next: true }
            }
        }
    }
    Component {
        id: columnSet
        Rectangle {
            id: cs
            property var e: ({})
            property string parentStyle
            readonly property string myStyle: card.lc(e.style, parentStyle)
            readonly property bool styled: !!e.style && myStyle !== parentStyle
            readonly property real pad: styled ? 16 : 0
            readonly property var cols: (e.columns || []).filter(c => card.shown(c))
            // Widths: px, auto (its content), weighted / stretch share the
            // rest; columns that don't fit shrink as Teams' flex layout does,
            // never past the set (card_markdown.mjs columnWidths, TASK-0813).
            readonly property real inner: width - 2 * pad
            readonly property real gaps: { let g = 0; for (let i = 1; i < cols.length; i++) g += card.spacingOf(cols[i]); return g }
            property var autoWidths: ({})
            readonly property var widths: CardMd.columnWidths(cols.map(c => c.width), cols.map((c, i) => autoWidths[i] || 0), inner, gaps)
            // The gap after each column (none after the last): a column's
            // content draws only up to the next column (columnClip).
            readonly property var gapsAfter: cols.map((c, i) => i + 1 < cols.length ? card.spacingOf(cols[i + 1]) : 0)
            width: parent ? parent.width : 0
            height: row.height + 2 * pad
            color: styled ? card.styleBg(myStyle) : "transparent"
            Row {
                id: row
                x: cs.pad; y: cs.pad
                Repeater {
                    model: cs.cols
                    Row {
                        id: colSlot
                        required property var modelData
                        required property int index
                        Item {
                            visible: colSlot.index > 0
                            width: card.spacingOf(colSlot.modelData); height: colBox.height
                            Rectangle { visible: colSlot.modelData.separator === true; x: parent.width / 2; width: card.th.tableBorder; height: parent.height; color: card.th.stroke }
                        }
                        Rectangle {
                            id: colBox
                            readonly property string colStyle: card.lc(colSlot.modelData.style, cs.myStyle)
                            readonly property bool colStyled: !!colSlot.modelData.style && colStyle !== cs.myStyle
                            readonly property real cpad: colStyled ? 16 : 0
                            width: cs.widths[colSlot.index] || 0
                            height: colItems.height + 2 * cpad
                            color: colStyled ? card.styleBg(colStyle) : "transparent"
                            // A fixed-size image keeps its size in a column
                            // shrunk under it and hangs into the gap after it, as
                            // Teams' (26304: a 36 px avatar in a 23.27 px
                            // column), but never over the next column, whatever
                            // the column's kind (Codex on #647: stretch columns
                            // shrink too).
                            Item {
                                width: CardMd.columnClip(cs.widths, cs.gapsAfter, colSlot.index)
                                height: colBox.height
                                clip: true
                                ElementList {
                                    id: colItems
                                    x: colBox.cpad; width: Math.max(0, colBox.width - 2 * colBox.cpad)
                                    y: card.lc(colSlot.modelData.verticalContentAlignment, "top") === "center" ? (colBox.height - height) / 2 : card.lc(colSlot.modelData.verticalContentAlignment, "top") === "bottom" ? colBox.height - height - colBox.cpad : colBox.cpad
                                    items: colSlot.modelData.items || []
                                    parentStyle: colBox.colStyle
                                }
                            }
                            // Auto columns take their content's natural width.
                            readonly property real natural: card.naturalWidth(colSlot.modelData.items || [])
                            Component.onCompleted: cs.noteAuto(colSlot.index, natural)
                            onNaturalChanged: cs.noteAuto(colSlot.index, natural)
                            TapHandler { enabled: !!colSlot.modelData.selectAction; onTapped: card.run(colSlot.modelData.selectAction) }
                        }
                    }
                }
            }
            function noteAuto(i, w) { if (autoWidths[i] === w) return; const o = Object.assign({}, autoWidths); o[i] = w; autoWidths = o }
            TapHandler { enabled: !!cs.e.selectAction; onTapped: card.run(cs.e.selectAction) }
        }
    }
    Component {
        id: factSet
        Item {
            id: fs
            property var e: ({})
            property string parentStyle
            readonly property var facts: e.facts || []
            // Titles take their widest one (Teams' fact table), at most half.
            readonly property real titleW: Math.min(Math.ceil(facts.reduce((w, f) => Math.max(w, fmBold.advanceWidth(String(f.title || ""))), 0)) + 2, fs.width * 0.5)
            width: parent ? parent.width : 0
            height: col.height
            Column {
                id: col
                spacing: 6
                Repeater {
                    model: fs.facts
                    Row {
                        id: factRow
                        required property var modelData
                        spacing: 16
                        Text {
                            width: fs.titleW; wrapMode: Text.Wrap
                            text: card.markdown(factRow.modelData.title); textFormat: Text.RichText
                            lineHeight: 20; lineHeightMode: Text.FixedHeight
                            font.family: card.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: card.th.text
                        }
                        Text {
                            width: fs.width - fs.titleW - 16; wrapMode: Text.Wrap
                            text: card.th.linkCss(linkColor) + card.markdown(factRow.modelData.value); textFormat: Text.RichText
                            lineHeight: 20; lineHeightMode: Text.FixedHeight
                            font.family: card.th.font; font.pixelSize: 14; color: card.th.text
                            linkColor: card.th.brandForeground1
                            onLinkActivated: link => Backends.core.openExternal(link)
                        }
                    }
                }
            }
        }
    }
    Component {
        id: actionSet
        ActionRow {
            property var e: ({})
            property string parentStyle
            width: parent ? parent.width : 0
            actions: e.actions || []
        }
    }
    // Tables (measured): a 0.67 px NeutralStroke2 frame, rows split by the
    // same line, cells padded 8; the header row bold.
    Component {
        id: table
        Rectangle {
            id: tbl
            property var e: ({})
            property string parentStyle
            readonly property var cols: e.columns || []
            readonly property bool grid: e.showGridLines !== false
            readonly property real inner: width - 1.33
            readonly property real total: cols.reduce((n, c) => n + (c.width && /px$/.test(String(c.width)) ? 0 : (parseFloat(c.width) || 1)), 0)
            readonly property real fixedPx: cols.reduce((n, c) => n + (c.width && /px$/.test(String(c.width)) ? parseFloat(c.width) : 0), 0)
            function colW(i) { const c = cols[i] || {}; if (c.width && /px$/.test(String(c.width))) return parseFloat(c.width); return (inner - fixedPx) * (parseFloat(c.width) || 1) / Math.max(total, 1) }
            width: parent ? parent.width : 0
            height: rowsCol.height + 1.33
            color: "transparent"
            border.color: grid ? card.th.divider : "transparent"; border.width: 0.67
            Column {
                id: rowsCol
                x: 0.67; y: 0.67
                Repeater {
                    model: tbl.e.rows || []
                    Item {
                        id: trow
                        required property var modelData
                        required property int index
                        readonly property bool header: tbl.e.firstRowAsHeader !== false && index === 0
                        width: tbl.inner; height: cellsRow.height + (index > 0 && tbl.grid ? card.th.tableBorder : 0)
                        Rectangle { visible: trow.index > 0 && tbl.grid; width: parent.width; height: card.th.tableBorder; color: card.th.divider }
                        Row {
                            id: cellsRow
                            y: trow.index > 0 && tbl.grid ? card.th.tableBorder : 0
                            Repeater {
                                model: trow.modelData.cells || []
                                Item {
                                    required property var modelData
                                    required property int index
                                    width: tbl.colW(index); height: Math.max(cellItems.height + 16, 36)
                                    ElementList {
                                        id: cellItems
                                        x: 8; y: 8; width: parent.width - 16
                                        items: (parent.modelData.items || []).map(i => trow.header && card.lc(i.type, "") === "textblock" && !i.weight ? Object.assign({}, i, { weight: "Bolder" }) : i)
                                        parentStyle: tbl.parentStyle
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    // Fluent inputs as Teams' card host draws them (measured): the label
    // 14/20 then 4; 32 tall (90 multiline), a 0.67 px NeutralStroke1 border
    // with a NeutralStrokeAccessible bottom, radius 4, text 12 in.
    Component {
        id: textInput
        Column {
            id: ti
            property var e: ({})
            property string parentStyle
            readonly property string kind: card.lc(e.type, "")
            width: parent ? parent.width : 0
            spacing: 4
            Text { visible: !!ti.e.label; textFormat: Text.PlainText; text: (ti.e.label || "") + (ti.e.isRequired ? " *" : ""); lineHeight: 20; lineHeightMode: Text.FixedHeight; font.family: card.th.font; font.pixelSize: 14; color: card.th.text }
            Rectangle {
                width: ti.width; height: ti.e.isMultiline ? 90 : 32; radius: 4
                color: card.th.surface
                border.color: field.activeFocus ? card.th.brand : card.th.stroke; border.width: 0.67
                Rectangle { anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: field.activeFocus ? 2 : card.th.tableBorder; color: field.activeFocus ? card.th.brand : card.th.textSecondary }
                TextEdit {
                    id: field
                    x: 12; y: ti.e.isMultiline ? 6.7 : (parent.height - contentHeight) / 2
                    width: parent.width - 24 - (ti.kind === "input.date" || ti.kind === "input.time" ? 28 : 0)
                    height: ti.e.isMultiline ? parent.height - 14 : contentHeight
                    wrapMode: ti.e.isMultiline ? TextEdit.Wrap : TextEdit.NoWrap
                    clip: true
                    text: ti.e.value !== undefined ? String(ti.e.value) : ""
                    font.family: card.th.font; font.pixelSize: 14; color: card.th.text
                    onTextChanged: card.setValue(ti.e.id, text)
                    Text {
                        visible: !field.text
                        textFormat: Text.PlainText
                        text: ti.e.placeholder || (ti.kind === "input.date" ? qsTr("Select a date...") : ti.kind === "input.time" ? qsTr("Select a time...") : "")
                        font: field.font; color: card.th.textSecondary
                    }
                    Accessible.role: Accessible.EditableText
                    Accessible.name: ti.e.label || ti.e.placeholder || ""
                }
                FluentIcon {
                    visible: ti.kind === "input.date" || ti.kind === "input.time"
                    anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter
                    name: ti.kind === "input.date" ? "calendar-ltr-20" : "clock-20"; size: 20; color: card.th.textStrong
                }
            }
        }
    }
    // Fluent checkbox / radio rows: 32 tall, the 16 px indicator 8 in, the
    // label at 36 in NeutralForeground3 (measured).
    Component {
        id: toggleInput
        Item {
            id: tg
            property var e: ({})
            property string parentStyle
            property bool on: e.value !== undefined ? String(e.value) === String(e.valueOn === undefined ? "true" : e.valueOn) : false
            width: parent ? parent.width : 0
            height: 32
            Rectangle {
                id: hcFill1
                x: 8; y: 8; width: 16; height: 16; radius: 2
                color: tg.on ? card.th.brand : card.th.surface
                border.color: tg.on ? card.th.brand : card.th.textSecondary; border.width: 0.67
                FluentIcon { visible: tg.on; anchors.centerIn: parent; name: "checkmark-12-filled"; size: 12; color: card.th.onFill(hcFill1, "white") }
            }
            Text { x: 36; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 44; textFormat: Text.PlainText; text: tg.e.title || ""; font.family: card.th.font; font.pixelSize: 14; color: tg.on ? card.th.text : card.th.textSecondary; wrapMode: Text.Wrap }
            TapHandler { onTapped: { tg.on = !tg.on; card.setValue(tg.e.id, tg.on ? (tg.e.valueOn === undefined ? "true" : tg.e.valueOn) : (tg.e.valueOff === undefined ? "false" : tg.e.valueOff)) } }
            Accessible.role: Accessible.CheckBox
            Accessible.checked: on
            Accessible.name: e.title || ""
        }
    }
    Component {
        id: choiceInput
        Column {
            id: ch
            property var e: ({})
            property string parentStyle
            property var picked: e.value !== undefined ? String(e.value).split(",").filter(v => v) : []
            width: parent ? parent.width : 0
            spacing: 6
            readonly property bool compact: card.lc(ch.e.style, "compact") !== "expanded" && !ch.e.isMultiSelect
            Text { visible: !!ch.e.label; textFormat: Text.PlainText; text: ch.e.label || ""; font.family: card.th.font; font.pixelSize: 14; color: card.th.text }
            // Compact: a Fluent dropdown.
            Rectangle {
                id: drop
                visible: ch.compact
                width: ch.width; height: 32; radius: 4
                color: card.th.surface
                border.color: card.th.stroke; border.width: 0.67
                Rectangle { anchors.bottom: parent.bottom; x: 1; width: parent.width - 2; height: card.th.tableBorder; color: card.th.textSecondary }
                readonly property var current: (ch.e.choices || []).find(c => String(c.value) === ch.picked[0])
                Text {
                    x: 12; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 44; elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: drop.current ? drop.current.title : (ch.e.placeholder || "")
                    font.family: card.th.font; font.pixelSize: 14; color: drop.current ? card.th.text : card.th.textSecondary
                }
                FluentIcon { anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; name: "chevron-down-20"; size: 20; color: card.th.textStrong }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { choiceMenu.width = drop.width; choiceMenu.open() } }
                MenuPopup {
                    id: choiceMenu
                    y: drop.height + 2
                    items: (ch.e.choices || []).map(c => ({ label: c.title || "" }))
                    onPicked: i => { const v = String(ch.e.choices[i].value); ch.picked = [v]; card.setValue(ch.e.id, v) }
                }
                Accessible.role: Accessible.ComboBox
                Accessible.name: ch.e.label || ch.e.placeholder || ""
            }
            Column {
                spacing: 8
                Repeater {
                    model: ch.compact ? [] : (ch.e.choices || [])
                    Item {
                        id: opt
                        required property var modelData
                        readonly property bool on: ch.picked.indexOf(String(modelData.value)) >= 0
                        width: ch.width; height: 32
                        Rectangle {
                            id: hcFill3
                            x: 8; y: 8; width: 16; height: 16
                            radius: ch.e.isMultiSelect ? 2 : 8
                            color: opt.on && ch.e.isMultiSelect ? card.th.brand : card.th.surface
                            border.color: opt.on ? card.th.brand : card.th.textSecondary; border.width: 0.67
                            Rectangle { id: hcFill2; visible: opt.on && !ch.e.isMultiSelect; anchors.centerIn: parent; width: 10; height: 10; radius: 5; color: card.th.brand }
                            FluentIcon { visible: opt.on && !!ch.e.isMultiSelect; anchors.centerIn: parent; name: "checkmark-12-filled"; size: 12; color: card.th.onFill([hcFill2, hcFill3], "white") }
                        }
                        Text { x: 36; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: opt.modelData.title || ""; font.family: card.th.font; font.pixelSize: 14; color: opt.on ? card.th.text : card.th.textSecondary }
                        TapHandler {
                            onTapped: {
                                const v = String(opt.modelData.value)
                                let p = ch.picked.slice()
                                if (ch.e.isMultiSelect) p = p.indexOf(v) >= 0 ? p.filter(x => x !== v) : p.concat([v])
                                else p = [v]
                                ch.picked = p
                                card.setValue(ch.e.id, p.join(","))
                            }
                        }
                        Accessible.role: ch.e.isMultiSelect ? Accessible.CheckBox : Accessible.RadioButton
                        Accessible.checked: on
                        Accessible.name: modelData.title || ""
                    }
                }
            }
        }
    }

    // A row of action buttons (Fluent secondary buttons, 8 apart).
    component ActionRow: Flow {
        id: ar
        property var actions: []
        spacing: 8
        Repeater {
            model: ar.actions
            Rectangle {
                id: btn
                required property var modelData
                readonly property bool expanded: card.lc(modelData.type, "") === "action.showcard" && card.openShowCard === (modelData.id || modelData.title)
                width: Math.min(ar.width, label.implicitWidth + 24 + 1.33); height: 31.3; radius: 4
                color: expanded ? (btnHover.hovered ? card.th.brandHover : card.th.brandFill) : btnHover.hovered ? card.th.menuHover : card.th.surface
                border.color: expanded ? "transparent" : card.th.stroke; border.width: 0.67
                Text {
                    id: label
                    anchors.centerIn: parent
                    width: Math.min(implicitWidth, ar.width - 24)
                    elide: Text.ElideRight
                    textFormat: Text.PlainText
                    text: btn.modelData.title || ""
                    font.family: card.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
                    color: card.th.onFill(btn, btn.expanded ? "white" : card.th.text)
                }
                HoverHandler { id: btnHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: card.run(btn.modelData) }
                ToolTip {
                    visible: btnHover.hovered && card.lc(btn.modelData.type, "") === "action.openurl"; delay: 500
                    y: -height - 4; padding: 8
                    background: FluentSurface { depth: 16; radius: 4 }
                    contentItem: Text { textFormat: Text.PlainText; text: (btn.modelData.title || "") + "\n" + qsTr("This is a card action with a link"); font.family: card.th.font; font.pixelSize: card.th.small; color: card.th.text }
                }
                Accessible.role: Accessible.Button
                Accessible.name: modelData.title || ""
                Accessible.description: card.lc(modelData.type, "") === "action.openurl" ? qsTr("This is a card action with a link") : ""
            }
        }
    }
}
