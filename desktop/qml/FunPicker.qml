// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Teams' unified fun picker (sendMessageCommands-UnifiedFunPicker-content,
// measured on winpc; Teams 26304 on testpc2 2026-12-12, TASK-0700):
// 316 x 485 in a 1 px border, NeutralBackground (#FAFAFA; Dark #242424) with tabs
// All | Emoji | GIFs | Stickers (14 px, the open one semibold, 50 tall, from
// 2 down), over a white body (radius 6 6 0 0) from 53.
// - Search: 286 x 32 at (15, 68), #F5F5F5 (Dark #1F1F1F), radius 4, "Find
//   something fun" (NeutralForeground4); focused (it is, on opening), a 2 px
//   underline (#5B5FC7; Dark #7579EB; High contrast #1AEBFF with a 1 px
//   border). The body is #FFFFFF (Dark #292929).
// - Placed by MessageHost: its right edge on its Emoji button's right edge
//   and its bottom on the button's top, the button pressed meanwhile.
// - All: "Emoji", "GIFs" and "Stickers" headings (14 medium) with "See all"
//   (opens that tab); six recent emoticons (46 px cells), three trending
//   GIFs (89.3 x 86.3), four recent stickers (69 px tiles).
// - Emoji: Teams' emoji panel, 432.3 tall, with the org's Custom section.
// - GIFs: eight categories (139.5 x 76, the picture under 30 % black and a
//   14 px semibold white name); a category or a search shows results in two
//   140 px columns, 6 apart, with a back button before the search.
// - Stickers: Recent (eight 69 px tiles, 3 apart, #F5F5F5, radius 6), then
//   "Sticker Packs" (138 x 46 tiles) and a pack's own grid.
// - All and GIFs end with "GIFs powered by GIPHY" and "View Terms" (12 px).
// Picks: an emoticon id, a GIF {url, preview, width, height, title} or a
// sticker {id, url, preview, title}; editable stickers ask to be captioned.
Popup {
    id: root
    // (No meeting's people: GIFs and stickers; what is typed in it stays when a
    // meeting's masking tightens. TASK-0642.)
    property bool keepOnMasking: true
    /// The window's theme (Main.qml's), read once.
    readonly property Theme th: theme
    signal pickedEmoji(string id)
    signal pickedGif(var item)
    signal pickedSticker(var item)
    // A captioned sticker drawn here: {kind: "image", src, path, title, width, height}.
    signal pickedCaptioned(var item)
    signal customize()
    signal addCustomEmoji()
    property string tab: "all"
    /// Settings ▸ Privacy ▸ Optional connected experiences (the user
    /// property controllerConnectedServicesEnabled, on unless "false"). Off,
    /// Teams drops GIPHY: no GIFs tab or section and no credit; All then
    /// shows two rows of emoji and 84 px stickers (measured on winpc
    /// 2026-11-14).
    readonly property bool gifsOn: { const s = Backends.settings.settingsJson ? JSON.parse(Backends.settings.settingsJson) : {}; return (s.props || {}).controllerConnectedServicesEnabled !== "false" }
    onGifsOnChanged: if (!gifsOn && tab === "gifs") tab = "all"
    width: 316; height: 485; padding: 0
    modal: false; focus: true
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
    // Teams' dialog is 1 px bigger all round: a ring of the body's colour
    // (its transparent border over its background), white in High
    // contrast.
    leftInset: -1; rightInset: -1; topInset: -1; bottomInset: -1
    background: FluentSurface {
        depth: 16; radius: 4; color: root.th.pick("#FAFAFA", "#242424", "#000000")
        borderColor: root.th.highContrast ? "#FFFFFF" : root.th.menu
    }

    // Teams' sticker catalogue (shipped with OST; pictures from Teams' CDN).
    property var catalog: ({ statics: "", cdnVersion: 5, categories: [], stickers: [], popular: [], defaultRecent: [] })
    readonly property var stickerById: { const m = {}; for (const s of catalog.stickers) m[s.id] = s; return m }
    property var recentIds: []
    readonly property var recentStickers: (recentIds.length ? recentIds : catalog.defaultRecent).map(id => stickerById[id]).filter(s => !!s).slice(0, 8)
    Component.onCompleted: {
        const xhr = new XMLHttpRequest()
        xhr.onreadystatechange = function() {
            if (xhr.readyState === XMLHttpRequest.DONE && xhr.responseText) root.catalog = JSON.parse(xhr.responseText)
        }
        xhr.open("GET", Qt.resolvedUrl("../assets/funstuff/stickers.json")); xhr.send()
    }
    function v() { return "?v=" + catalog.cdnVersion }
    function isMeme(s) { return s.category === "Meme" }
    function stickerPreview(s) {
        return isMeme(s) ? catalog.statics + "/evergreen-assets/funstuff/meme/assets/Preview/" + (s.preview || s.link) + v()
            : catalog.statics + "/evergreen-assets/funstuff/stickers/en-us/assets/" + s.category + "/Preview/" + (s.preview || s.link) + v()
    }
    function packOf(s) { return catalog.categories.find(c => c.id === s.category) }
    function stickerSendUrl(s) {
        const pack = packOf(s)
        return catalog.statics + "/evergreen-assets/stickerassets/" + s.category.toLowerCase() + (isMeme(s) ? "-500x500" : "-250x250")
            + (pack && pack.localized ? "/en-us" : "") + "/" + s.link + v()
    }
    function packIcon(c) {
        return c.id === "Meme" ? catalog.statics + "/evergreen-assets/funstuff/meme/assets/Preview/" + c.header + v()
            : catalog.statics + "/evergreen-assets/funstuff/stickers/en-us/assets/" + c.id + "/Preview/" + c.header + v()
    }
    function editable(s) { return !!s.template || isMeme(s) }
    function chooseSticker(s) {
        const ids = [s.id].concat((recentIds.length ? recentIds : catalog.defaultRecent).filter(i => i !== s.id)).slice(0, 8)
        recentIds = ids
        Backends.settings.setSetting("recent_stickers", JSON.stringify(ids))
        // Editable stickers (the pencil) open Teams' caption editor first.
        if (editable(s)) { root.tab = "stickers"; editor.start(s); return }
        root.pickedSticker({ id: s.id, url: stickerSendUrl(s), preview: stickerPreview(s), title: s.title })
        root.close()
    }
    function templateUrl(s) {
        const pack = packOf(s)
        return catalog.statics + "/evergreen-assets/stickerassets/" + s.category.toLowerCase() + (isMeme(s) ? "-500x500" : "-250x250")
            + (pack && pack.localized ? "/en-us" : "") + "/" + s.template + v()
    }
    function chooseGif(g) { root.pickedGif(g); root.close() }
    // Test hooks.
    function gifCategoryForTest(i) { const c = gifCategories[i]; gifQuery = c[1]; gifResultsOpen = true; Backends.chat.searchGifs(c[1]) }
    function editForTest(id, caption) { tab = "stickers"; editor.start(stickerById[id]); cap1.text = caption }
    function finishEditForTest() { editor.finish() }

    // GIFs: categories, the open one, and the newest results.
    readonly property var gifCategories: [
        [qsTr("Trending"), "", "trending"], [qsTr("Reactions"), "reactions", "reactions"], [qsTr("Greetings"), "greetings", "greetings"],
        [qsTr("Perfect"), "perfect", "perfect"], [qsTr("Welcome"), "welcome", "welcome"], [qsTr("Congratulations"), "congratulations", "congratulations"],
        [qsTr("Thank you"), "thank you", "thankyou"], [qsTr("Excited"), "excited", "excited"]
    ]
    property string gifQuery: ""
    property bool gifResultsOpen: false
    readonly property var gifResults: { const j = Backends.chat.funResultsJson; const r = j ? JSON.parse(j) : null; return r && r.query === gifQuery ? r.items : [] }
    property var trending: []
    Connections {
        target: Backends.chat
        function onFunResultsJsonChanged() {
            const r = Backends.chat.funResultsJson ? JSON.parse(Backends.chat.funResultsJson) : null
            if (r && r.query === "" && r.items.length) root.trending = r.items
        }
    }
    property string query: ""
    onQueryChanged: if (gifsOn && (tab === "gifs" || tab === "all")) searchTimer.restart()
    Timer { id: searchTimer; interval: 300; onTriggered: { root.gifQuery = root.query.trim(); root.gifResultsOpen = root.gifQuery.length > 0 || root.gifResultsOpen; Backends.chat.searchGifs(root.gifQuery) } }
    property string openPack: ""

    onOpened: {
        tab = "all"; query = ""; search.text = ""; gifResultsOpen = false; openPack = ""; editor.sticker = null
        const saved = Backends.settings.setting("recent_stickers")
        recentIds = saved ? JSON.parse(saved) : []
        gifQuery = ""; if (gifsOn) Backends.chat.searchGifs("")
        search.forceActiveFocus()
    }
    onTabChanged: { if (tab === "emoji") emojiPanel.reset(); else search.forceActiveFocus() }

    // Tabs.
    Repeater {
        model: root.gifsOn
            ? [["all", qsTr("All"), 19.1, 40.7], ["emoji", qsTr("Emoji"), 78, 59.3], ["gifs", qsTr("GIFs"), 155.5, 50.9], ["stickers", qsTr("Stickers"), 224.6, 72.4]]
            : [["all", qsTr("All"), 31.3, 40.7], ["emoji", qsTr("Emoji"), 115.3, 59.3], ["stickers", qsTr("Stickers"), 215.3, 72.4]]
        Item {
            id: tabItem
            required property var modelData
            readonly property bool sel: root.tab === modelData[0]
            x: modelData[2]; y: 2; width: modelData[3]; height: 50
            Text {
                id: tabLabel
                x: 10; y: 12; height: 20; verticalAlignment: Text.AlignVCenter
                textFormat: Text.PlainText
                text: tabItem.modelData[1]
                font.family: root.th.font; font.pixelSize: 14; font.weight: tabItem.sel ? Font.DemiBold : Font.Normal
                color: tabItem.sel ? root.th.text : root.th.textStrong
            }
            Rectangle { visible: tabItem.sel; x: 10; y: 45; width: tabLabel.implicitWidth; height: 3; radius: 1.5; color: root.th.brand }
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: { root.tab = tabItem.modelData[0]; root.openPack = ""; root.gifResultsOpen = root.query.trim().length > 0 } }
            Accessible.role: Accessible.PageTab
            Accessible.name: modelData[1]
            Accessible.selected: sel
        }
    }

    // The white body.
    Rectangle {
        y: 53; width: root.width; height: root.height - 53; radius: 6
        color: root.th.menu
        Rectangle { y: 6; width: parent.width; height: parent.height - 6; color: root.th.menu }
    }

    // Back (GIF results, a sticker pack) and search.
    readonly property bool showBack: (tab === "gifs" && gifResultsOpen) || (tab === "stickers" && (openPack !== "" || !!editor.sticker))
    Rectangle {
        id: hcFill1
        visible: root.tab !== "emoji" && root.showBack
        x: 15; y: 68; width: 32; height: 32; radius: 4
        color: backHover.hovered ? root.th.hover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: "arrow-left-20"; size: 20; color: root.th.onFill(hcFill1, root.th.textStrong) }
        HoverHandler { id: backHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: { if (root.tab === "gifs") { root.gifResultsOpen = false; search.text = "" } else if (editor.sticker) editor.sticker = null; else root.openPack = "" } }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Back")
    }
    Rectangle {
        visible: root.tab !== "emoji"
        id: searchBox
        x: root.showBack ? 59 : 15; y: 68; width: root.showBack ? 242 : 286; height: 32; radius: 4
        color: root.th.pick("#F5F5F5", "#1F1F1F", "#000000")
        // Focused: Teams' 2 px underline along the rounded bottom (its
        // ::after), and in High contrast a 1 px border round the field.
        border.width: root.th.highContrast && search.activeFocus ? 1 : 0
        border.color: "#1AEBFF"
        Rectangle {
            visible: search.activeFocus
            y: parent.height - 4; width: parent.width; height: 4; radius: 4
            color: root.th.pick("#5B5FC7", "#7579EB", "#1AEBFF")
            Rectangle { width: parent.width; height: 2; color: searchBox.color }
        }
        TextInput {
            id: search
            x: 10; width: parent.width - 10 - 34; anchors.verticalCenter: parent.verticalCenter
            font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text
            clip: true
            onTextChanged: root.query = text
            Text { visible: !search.text; text: qsTr("Find something fun"); font: search.font; color: root.th.textTertiary }
            Accessible.role: Accessible.EditableText
            Accessible.name: qsTr("Search for emoji, GIFs or stickers")
        }
        FluentIcon { anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter; name: "search-20"; size: 20; color: root.th.textSecondary }
    }

    // Section heading with "See all ›" (titlerow-end-button 83.2 x 31.3).
    component Heading: Item {
        id: hd
        property string text
        property bool seeAll: true
        signal seeAllClicked()
        width: 316; height: 31.3
        Text { x: 15; y: 5.7; height: 20; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: hd.text; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Medium; color: root.th.text; Accessible.role: Accessible.Heading }
        Rectangle {
            id: hcFill2
            visible: hd.seeAll
            x: 224.8; width: 83.2; height: 31.3; radius: 4
            color: seeHover.hovered ? root.th.hover : "transparent"
            Text { x: 12.7; y: 5.7; height: 20; verticalAlignment: Text.AlignVCenter; text: qsTr("See all"); font.family: root.th.font; font.pixelSize: 14; color: root.th.onFill(hcFill2, root.th.textStrong) }
            FluentIcon { x: 59; anchors.verticalCenter: parent.verticalCenter; name: "chevron-right-20"; size: 16; color: root.th.onFill(hcFill2, root.th.textStrong) }
            HoverHandler { id: seeHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: hd.seeAllClicked() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("See all %1").arg(hd.text)
        }
    }

    // A sticker tile: #F5F5F5, radius 6, the picture inset 4.7; editable ones
    // carry an 18 px #575757 pencil badge.
    component StickerTile: Rectangle {
        id: st
        property var sticker
        property real size: 69
        width: size; height: size; radius: 6
        color: stHover.hovered ? root.th.pick("#EBEBEB", "#333333", "#1AEBFF") : root.th.pick("#F5F5F5", "#292929", "#000000")
        Image {
            x: 4.7; y: 4.7; width: st.size - 9.4; height: st.size - 9.4
            source: { Backends.core.emoticonsVersion; return Backends.core.picture(st.sticker ? root.stickerPreview(st.sticker) : "") }
            fillMode: Image.PreserveAspectFit; asynchronous: true; smooth: true
        }
        Rectangle {
            id: hcFill3
            visible: !!st.sticker && root.editable(st.sticker)
            x: st.size - 25.4; y: st.size - 25.4; width: 18; height: 18; radius: 9
            color: root.th.hc("#575757", "#000000")
            FluentIcon { anchors.centerIn: parent; name: "edit-20-filled"; size: 12; color: root.th.onFill(hcFill3, "white") }
        }
        HoverHandler { id: stHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.chooseSticker(st.sticker) }
        ToolTip {
            visible: stHover.hovered; delay: 500
            y: st.height + 4; padding: 8
            background: FluentSurface { depth: 16; radius: 4 }
            contentItem: Text { textFormat: Text.PlainText; text: st.sticker ? st.sticker.title : ""; font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text }
        }
        Accessible.role: Accessible.Button
        Accessible.name: sticker ? sticker.title : ""
    }

    // A GIF result, cropped to its tile, radius 6, the title as tooltip.
    component GifTile: Item {
        id: gt
        property var gif
        clip: true
        FunAnimation {
            anchors.fill: parent; anchors.margins: 0.7
            url: gt.gif ? gt.gif.preview || "" : ""
            fillMode: Image.PreserveAspectCrop; cache: true
            playing: root.opened
        }
        RoundedCorners { anchors.fill: parent; radius: 6; background: root.th.surface }
        HoverHandler { id: gtHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.chooseGif(gt.gif) }
        ToolTip {
            visible: gtHover.hovered; delay: 500
            x: (gt.width - width) / 2; y: gt.height / 2 - height / 2; padding: 8
            background: FluentSurface { depth: 16; radius: 4 }
            contentItem: Text { textFormat: Text.PlainText; text: gt.gif ? gt.gif.title : ""; font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text }
        }
        Accessible.role: Accessible.Button
        Accessible.name: gif ? gif.title : ""
    }

    // All.
    Item {
        id: allPage
        visible: root.tab === "all"
        y: 115; width: root.width; height: 334
        clip: true
        readonly property string q: root.query.trim().toLowerCase()
        Heading { y: 2; text: qsTr("Emoji"); onSeeAllClicked: root.tab = "emoji" }
        Grid {
            x: 15; y: 35.3; columns: 6
            Repeater {
                model: {
                    const ids = Backends.core.recentReactionsJson ? JSON.parse(Backends.core.recentReactionsJson) : []
                    return ids.slice(0, root.gifsOn ? 6 : 12)
                }
                Rectangle {
                    required property string modelData
                    width: 46; height: 46; radius: 4
                    color: emHover.hovered ? root.th.menuHover : "transparent"
                    Emoticon { x: 8; y: 8; key: parent.modelData; named: "medium"; size: 30 }
                    HoverHandler { id: emHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { root.pickedEmoji(parent.modelData); root.close() } }
                    Accessible.role: Accessible.Button
                    Accessible.name: Backends.core.emoticonName(modelData)
                }
            }
        }
        Heading { visible: root.gifsOn; y: 96.7; text: qsTr("GIFs"); onSeeAllClicked: root.tab = "gifs" }
        Repeater {
            model: root.gifsOn ? (parent.q ? root.gifResults : root.trending).slice(0, 3) : []
            GifTile {
                required property var modelData
                required property int index
                gif: modelData
                x: [17.5, 113.3, 209.2][index]; y: 130; width: 89.3; height: 86.3
            }
        }
        Heading { y: root.gifsOn ? 231.7 : 145.3; text: qsTr("Stickers"); onSeeAllClicked: root.tab = "stickers" }
        Grid {
            x: root.gifsOn ? 15 : 16; y: root.gifsOn ? 265 : 180.3
            columns: root.gifsOn ? 4 : 3; spacing: root.gifsOn ? 3 : 2.7
            Repeater {
                model: {
                    const q = allPage.q
                    const list = q ? root.catalog.stickers.filter(s => (s.title + " " + s.keywords).toLowerCase().indexOf(q) >= 0) : root.recentStickers
                    return list.slice(0, root.gifsOn ? 4 : 6)
                }
                StickerTile { required property var modelData; sticker: modelData; size: root.gifsOn ? 69 : 84 }
            }
        }
    }

    // Emoji.
    EmojiPanel {
        id: emojiPanel
        visible: root.tab === "emoji"
        active: root.visible
        compose: true
        customSection: true
        y: 52.7; width: root.width; height: 432.3
        onPicked: (key, on) => root.pickedEmoji(key)
        onCustomize: root.customize()
        onAddCustomEmoji: { root.close(); root.addCustomEmoji() }
        onDone: root.close()
    }

    // GIFs.
    Item {
        visible: root.tab === "gifs"
        y: 115; width: root.width; height: 334
        clip: true
        Grid {
            visible: !root.gifResultsOpen
            x: 15; columns: 2; columnSpacing: 6; rowSpacing: 5
            Repeater {
                model: root.gifCategories
                Item {
                    id: cat
                    required property var modelData
                    width: 139.5; height: 76
                    FunAnimation {
                        x: 0.7; y: 0.7; width: 138.2; height: 74.7
                        url: "https://teams.public.onecdn.static.microsoft/evergreen-assets/funstuff/giphy/assets/categories_bg/" + cat.modelData[2] + ".gif"
                        fillMode: Image.PreserveAspectCrop; cache: true
                        playing: root.opened && root.tab === "gifs"
                    }
                    Rectangle { x: 0.7; y: 0.7; width: 138.2; height: 74.7; color: root.th.hc("#4D000000", "#000000") }
                    RoundedCorners { anchors.fill: parent; radius: 6; background: root.th.surface }
                    Text { x: 15.7; y: 28; height: 20; verticalAlignment: Text.AlignVCenter; textFormat: Text.PlainText; text: cat.modelData[0]; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: "white" }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { root.gifQuery = cat.modelData[1]; root.gifResultsOpen = true; Backends.chat.searchGifs(cat.modelData[1]) } }
                    Accessible.role: Accessible.Button
                    Accessible.name: modelData[0]
                }
            }
        }
        // Results: two 140 px columns, each item as tall as its picture.
        Flickable {
            id: gifFlick
            visible: root.gifResultsOpen
            anchors.fill: parent
            contentHeight: Math.max(colA.height, colB.height) + 8
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
            readonly property var cols: {
                const a = [], b = []; let ha = 0, hb = 0
                for (const g of root.gifResults) {
                    const h = g.width > 0 ? 140 * g.height / g.width : 140
                    if (ha <= hb) { a.push(g); ha += h + 6 } else { b.push(g); hb += h + 6 }
                }
                return [a, b]
            }
            Column {
                id: colA
                x: 15; spacing: 6
                Repeater { model: gifFlick.cols[0]; GifTile { required property var modelData; gif: modelData; width: 140; height: modelData.width > 0 ? 140 * modelData.height / modelData.width : 140 } }
            }
            Column {
                id: colB
                x: 161; spacing: 6
                Repeater { model: gifFlick.cols[1]; GifTile { required property var modelData; gif: modelData; width: 140; height: modelData.width > 0 ? 140 * modelData.height / modelData.width : 140 } }
            }
        }
        Text {
            visible: root.gifResultsOpen && root.gifResults.length === 0 && Backends.chat.funResultsJson.indexOf("\"query\":" + JSON.stringify(root.gifQuery)) >= 0
            anchors.centerIn: parent
            text: qsTr("We didn't find any matches.")
            font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.textSecondary
        }
    }

    // Stickers.
    Flickable {
        id: stickFlick
        visible: root.tab === "stickers" && !editor.sticker
        y: 115; width: root.width; height: 370
        clip: true
        contentHeight: stickersCol.height + 12
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        readonly property string q: root.query.trim().toLowerCase()
        readonly property var packStickers: root.openPack === "Popular" ? root.catalog.popular.map(id => root.stickerById[id]).filter(s => !!s)
            : root.catalog.stickers.filter(s => s.category === root.openPack)
        Column {
            id: stickersCol
            width: root.width
            // A search, or an open pack: one grid.
            Heading { visible: stickFlick.q.length === 0 && root.openPack === ""; y: 0; text: qsTr("Recent"); seeAll: false; height: 22 }
            Grid {
                visible: stickFlick.q.length === 0 && root.openPack === ""
                x: 15; columns: 4; spacing: 3
                Repeater { model: root.recentStickers; StickerTile { required property var modelData; sticker: modelData } }
            }
            Item { visible: stickFlick.q.length === 0 && root.openPack === ""; width: 1; height: 45 }
            Heading { visible: stickFlick.q.length === 0 && root.openPack === ""; text: qsTr("Sticker Packs"); onSeeAllClicked: packsAll.visible = !packsAll.visible }
            Item { visible: stickFlick.q.length === 0 && root.openPack === ""; width: 1; height: 2 }
            Grid {
                id: packGrid
                visible: stickFlick.q.length === 0 && root.openPack === ""
                x: 15; columns: 2; columnSpacing: 6; rowSpacing: 6
                Repeater {
                    model: packsAll.visible ? root.catalog.categories : root.catalog.categories.slice(0, 4)
                    Rectangle {
                        id: pack
                        required property var modelData
                        width: 138; height: 46; radius: 6
                        color: packHover.hovered ? root.th.pick("#EBEBEB", "#333333", "#1AEBFF") : root.th.pick("#F5F5F5", "#292929", "#000000")
                        Text { x: 10; y: 13; width: 88; height: 20; verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight; textFormat: Text.PlainText; text: pack.modelData.title; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(pack, root.th.text) }
                        Image { x: 102; y: 10; width: 26; height: 26; source: { Backends.core.emoticonsVersion; return Backends.core.picture(root.packIcon(pack.modelData)) }
                            fillMode: Image.PreserveAspectFit; asynchronous: true }
                        FluentIcon { visible: pack.modelData.customizable; x: 116; y: 24; name: "edit-20-filled"; size: 12; color: root.th.onFill(pack, root.th.textStrong) }
                        HoverHandler { id: packHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.openPack = pack.modelData.id }
                        Accessible.role: Accessible.Button
                        Accessible.name: modelData.title
                    }
                }
            }
            QtObject { id: packsAll; property bool visible: false }
            Heading {
                visible: stickFlick.q.length > 0 || root.openPack !== ""
                seeAll: false; height: 22
                text: root.openPack !== "" ? (root.openPack === "Popular" ? qsTr("Popular stickers and memes") : ((root.catalog.categories.find(c => c.id === root.openPack) || {}).title || "")) : ""
            }
            Grid {
                visible: stickFlick.q.length > 0 || root.openPack !== ""
                x: 15; columns: 4; spacing: 3
                Repeater {
                    model: stickFlick.q.length > 0
                        ? root.catalog.stickers.filter(s => (s.title + " " + s.keywords).toLowerCase().indexOf(stickFlick.q) >= 0)
                        : stickFlick.packStickers
                    StickerTile { required property var modelData; sticker: modelData }
                }
            }
        }
    }

    // Teams' sticker caption editor ("Edit sticker", measured in Teams): the
    // captioned template centred at 130 (scaled to 195.3 wide), the caption
    // box (286 x 94.7, #F5F5F5) at 288, Cancel and Done (138 x 31.3) at 395.3.
    // Memes take a top and a bottom caption (Impact, white with a black
    // outline); other stickers one caption in their region and font. Done
    // draws it at the template's size and hands it on for upload.
    Item {
        id: editor
        property var sticker: null
        readonly property bool meme: !!sticker && root.isMeme(sticker)
        visible: root.tab === "stickers" && !!sticker
        width: root.width; height: root.height
        function start(s) {
            sticker = s
            cap1.text = s.caption && s.caption.placeholderText ? s.caption.placeholderText : ""
            cap2.text = ""
            cap1.forceActiveFocus(); cap1.selectAll()
        }
        readonly property real nativeW: tpl.implicitWidth > 0 ? tpl.implicitWidth : 320
        readonly property real nativeH: tpl.implicitHeight > 0 ? tpl.implicitHeight : 240
        // Caption regions, in template pixels (memes: Teams' top and bottom bands).
        readonly property var region1: meme ? { "startX": 20, "startY": 20, "endX": nativeW - 20, "endY": 70 }
            : (sticker && sticker.caption && sticker.caption.region ? sticker.caption.region : { "startX": 20, "startY": 20, "endX": nativeW - 20, "endY": 70 })
        readonly property var region2: { "startX": 20, "startY": nativeH - 70, "endX": nativeW - 20, "endY": nativeH - 20 }
        readonly property var font: sticker && sticker.caption && sticker.caption.font ? sticker.caption.font : { "family": "Arial", "color": "#000000" }
        // The drawing, at the template's own size, shown scaled.
        Item {
            id: drawing
            x: (root.width - 195.3) / 2; y: 130
            width: editor.nativeW; height: editor.nativeH
            scale: 195.3 / editor.nativeW; transformOrigin: Item.TopLeft
            Image { id: tpl; source: { Backends.core.emoticonsVersion; return Backends.core.picture(editor.sticker ? root.templateUrl(editor.sticker) : "") }
                asynchronous: true; cache: true }
            component Caption: Text {
                property var region
                x: region.startX; y: region.startY; width: region.endX - region.startX; height: region.endY - region.startY
                horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
                wrapMode: Text.WordWrap; fontSizeMode: Text.Fit; minimumPixelSize: 8
                font.family: editor.font.family; font.pixelSize: 200
                color: editor.font.color
                style: editor.font.border ? Text.Outline : Text.Normal; styleColor: editor.font.border || "transparent"
            }
            Caption { region: editor.region1; textFormat: Text.PlainText; text: cap1.text }
            Caption { visible: editor.meme; region: editor.region2; textFormat: Text.PlainText; text: cap2.text }
        }
        Rectangle {
            x: 15.3; y: 288; width: 286; height: 94.7; radius: 4
            color: root.th.pick("#F5F5F5", "#292929", "#000000")
            Column {
                x: 12; y: 10; width: parent.width - 24; spacing: 6
                TextInput {
                    id: cap1
                    width: parent.width
                    font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text
                    maximumLength: 100; clip: true
                    Text { visible: !cap1.text; text: editor.meme ? qsTr("Top Caption") : qsTr("Caption"); font: cap1.font; color: root.th.textSecondary }
                    Accessible.role: Accessible.EditableText
                    Accessible.name: editor.meme ? qsTr("Top Caption") : qsTr("Caption")
                }
                TextInput {
                    id: cap2
                    visible: editor.meme
                    width: parent.width
                    font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text
                    maximumLength: 100; clip: true
                    Text { visible: !cap2.text; text: qsTr("Bottom caption"); font: cap2.font; color: root.th.textSecondary }
                    Accessible.role: Accessible.EditableText
                    Accessible.name: qsTr("Bottom caption")
                }
            }
        }
        Rectangle {
            id: hcFill4
            x: 15.3; y: 395.3; width: 138; height: 31.3; radius: 4
            color: cancelHover.hovered ? root.th.menuHover : root.th.surface; border.color: root.th.stroke
            Text { anchors.centerIn: parent; text: qsTr("Cancel"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.onFill(hcFill4, root.th.text) }
            HoverHandler { id: cancelHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: editor.sticker = null }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Cancel")
        }
        Rectangle {
            id: hcFill5
            readonly property bool can: tpl.status === Image.Ready && (cap1.text.trim().length > 0 || cap2.text.trim().length > 0)
            x: 163.3; y: 395.3; width: 138; height: 31.3; radius: 4
            color: !can ? root.th.bgDisabled : doneHover.hovered ? root.th.brandHover : root.th.brandFill
            Text { anchors.centerIn: parent; text: qsTr("Done"); font.family: root.th.font; font.pixelSize: root.th.base; font.weight: Font.DemiBold; color: root.th.onFill(hcFill5, parent.can ? "white" : root.th.disabledStrong) }
            HoverHandler { id: doneHover; cursorShape: parent.can ? Qt.PointingHandCursor : Qt.ArrowCursor }
            TapHandler { enabled: parent.can; onTapped: editor.finish() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Done")
        }
        function finish() {
            const caption = [cap1.text.trim(), editor.meme ? cap2.text.trim() : ""].filter(t => t).join(" ")
            // (In this profile's own folder, owner-only: the shared cache
            // is cleaned at another profile's sign-out.)
            const path = Backends.chat.newPicturePath()
            if (!path) { console.warn("sticker not saved"); return }
            const w = editor.nativeW, h = editor.nativeH
            drawing.grabToImage(r => {
                if (!r.saveToFile(path)) { console.warn("sticker not saved", path); return }
                root.pickedCaptioned({ kind: "image", src: "file://" + path, path: path, title: qsTr("Sticker image, %1").arg(caption), width: w, height: h })
                editor.sticker = null
                root.close()
            }, Qt.size(w, h))
        }
    }

    // GIPHY's credit (All and GIFs), and its terms.
    Item {
        visible: root.gifsOn && (root.tab === "all" || root.tab === "gifs")
        y: 449; width: root.width; height: 36
        Text { x: 111.5; y: 10; height: 16; verticalAlignment: Text.AlignVCenter; text: qsTr("GIFs powered by GIPHY"); font.family: root.th.font; font.pixelSize: 12; color: root.th.text }
        Text {
            id: viewTerms
            x: 241.4; y: 10; height: 16; verticalAlignment: Text.AlignVCenter
            text: qsTr("View Terms"); font.family: root.th.font; font.pixelSize: 12; color: root.th.brand
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: termsPopup.open() }
            Accessible.role: Accessible.Link
            Accessible.name: text
        }
        Popup {
            id: termsPopup
            x: 16; y: -height - 6; width: 284; padding: 12
            background: FluentSurface { depth: 16; radius: 4; color: root.th.surface }
            contentItem: Text {
                wrapMode: Text.Wrap; textFormat: Text.StyledText
                text: qsTr("When you search for images, your search terms are sent to GIPHY. To learn more, see GIPHY's <0>Privacy Policy</0> and <1>Terms of Service</1>.").replace("<0>", "<a href=\"https://support.giphy.com/hc/en-us/articles/360032872931-GIPHY-Privacy-Policy\">").replace("<1>", "<a href=\"https://support.giphy.com/hc/en-us/articles/360020027752-GIPHY-User-Terms-of-Service\">").replace(/<\/[01]>/g, "</a>")
                linkColor: root.th.link
                font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text
                onLinkActivated: link => Backends.core.openExternal(link)
            }
        }
    }
}
