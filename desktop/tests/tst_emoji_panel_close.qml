// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import QtTest
import com.ost.desktop
import "../qml" as Ost

// The emoji panel's category icons load after the panel opens: each tab
// asks for its icon's SVG and colours it when it comes. Closing the picker
// before then drops the tabs (the panel makes nothing while closed), and
// the late answer found no tab: "EmojiPanel.qml:391: TypeError: Value is null
// and could not be converted to an object", 33 times in test-infra's overlap
// sweep of 2026-12-17. Offscreen (tools/ci/qml-tests.sh).
Item {
    id: root
    width: 400
    height: 420

    // What the panel reads: the backends through the Backends registry
    // (TASK-0846), whose members are these.
    // (Plain stand-ins: the generated mocks record each call in a property,
    // which loops in a binding.)
    Ost.Theme { id: theme }
    QtObject {
        id: backend
        property int emoticonsVersion: 0
        property string recentReactionsJson: ""
        property int skinTone: 0
        // The icons asked for (pushed: no binding depends on it).
        readonly property var asked: []
        function emoticonCatalogJson() { return root.catalog }
        function emoticonCategoryIcon(id) {
            asked.push(id)
            return "data:image/svg+xml;utf8," + encodeURIComponent(root.iconSvg)
        }
        function emoticonName(key) { return key }
        function emoticonToned(key) { return key }
        function emoticonUrl(key, size) { return "" }
        function emoticonSize(named, hidpi) { return 20 }
        function appPicture(url) { return "" }
    }
    QtObject {
        id: chatBackend
        property string customEmojiJson: ""
        property bool customEmojiCanAdd: false
        property bool customEmojiCanDelete: false
        function loadCustomEmoji() {}
        function deleteCustomEmoji(id) {}
    }
    Component.onCompleted: {
        Backends.core = backend
        Backends.chat = chatBackend
    }

    // One category besides Recent, its icon a tiny SVG (Teams' sprites are
    // 20 x 40: the top half is the icon).
    readonly property string iconSvg: '<svg xmlns="http://www.w3.org/2000/svg" width="20" height="40"><rect width="20" height="20" fill="black"/></svg>'
    readonly property string catalog: JSON.stringify([{
        id: "people", title: "People", tip: "People",
        emoticons: [{ id: "smile", description: "Smile", diverse: false, keywords: [], shortcuts: [] }]
    }])

    Ost.ReactionPicker { id: picker }

    Component {
        id: panelMaker
        Ost.EmojiPanel {}
    }

    // Every category icon now in the picker.
    function icons(item, found) {
        found = found || []
        for (const c of item.children) {
            if (c.categoryId !== undefined && c.svg !== undefined) found.push(c)
            icons(c, found)
        }
        return found
    }
    function iconAsks() { return backend.asked.length }

    TestCase {
        name: "EmojiPanelClose"
        when: windowShown

        function init() {
            backend.asked.length = 0
            // (A late answer with no tab to take it was a TypeError.)
            failOnWarning(/TypeError|ReferenceError/)
        }

        function cleanup() {
            picker.close()
            tryVerify(() => !picker.visible)
        }

        // The control: left open, the tabs (Recent, People, the org's
        // Custom) get their icons.
        function test_an_open_picker_colours_its_category_icons() {
            picker.open()
            tryVerify(() => icons(picker.contentItem).length === 3, 2000, "Recent, People and Custom tabs")
            tryVerify(() => icons(picker.contentItem).every(i => i.svg.indexOf("<svg") === 0 && i.request === null), 2000,
                      "each icon's SVG came")
        }

        // Closed at once, before any icon came: the tabs go, and their
        // requests with them (aborted, unanswered).
        function test_closing_the_picker_at_once_leaves_no_late_answer() {
            picker.open()
            const tabs = icons(picker.contentItem)
            compare(tabs.length, 3, "the tabs are made as the picker opens")
            const requests = tabs.map(i => i.request)
            verify(requests.every(r => r && r.readyState === XMLHttpRequest.OPENED), "each tab's icon is on its way")
            picker.close()
            tryVerify(() => !picker.visible)
            compare(icons(picker.contentItem).length, 0, "closed, the panel has no tabs")
            verify(requests.every(r => r.readyState === XMLHttpRequest.UNSENT && r.onreadystatechange === null),
                   "the gone tabs' requests were dropped")
            // (Long enough for any answer to come.)
            wait(300)
        }

        function test_opening_and_closing_again_and_again() {
            for (let i = 0; i < 5; i++) {
                picker.open()
                picker.close()
            }
            tryVerify(() => !picker.visible)
            wait(300)
            picker.open()
            tryVerify(() => icons(picker.contentItem).length === 3 && icons(picker.contentItem).every(i => i.svg.length > 0), 2000,
                      "opened again, the icons still come")
        }

        // The panel itself gone before its icons came.
        function test_a_panel_gone_before_its_icons_came() {
            const panel = createTemporaryObject(panelMaker, root, { active: true })
            verify(panel)
            const requests = icons(panel).map(i => i.request)
            compare(requests.length, 2, "Recent and People tabs")
            verify(requests.every(r => r && r.readyState === XMLHttpRequest.OPENED), "each tab's icon is on its way")
            panel.destroy()
            wait(300)
        }
    }
}
