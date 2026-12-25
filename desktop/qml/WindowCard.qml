// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import "window_cards.mjs" as WindowCards

// Settings ▸ General: one of Teams 26334's separate window cards
// (settings-app's wp, wb and wv; TASK-0675), for the content, pages or new
// chats: its title and subtitle, and two image radio tiles (Main window, New
// window) as its ImageRadioGroup. The choice is read from and saved to where
// Teams keeps it (window_cards.mjs' STORES): the content's on this device,
// pages' and new chats' synced.
SettingsParts.Card {
    id: wc
    /// "content", "pages" or "chats".
    required property string key
    /// The window's theme, typed, and Settings' backend (given by Settings).
    required property Theme th
    required property SettingsBackend settings
    /// Saves made here: this device's settings don't notify, so the choice
    /// is read again after each.
    property int saves: 0
    readonly property var texts: ({
        content: [qsTr("Opening content in OST windows"), qsTr("Open incoming notifications and links in the main window or a new window. This will only apply to this account.", "framework:ka7c1h4gy")],
        pages: [qsTr("Open pages in OST window", "framework:k7y3zljnh"), qsTr("Open in the main window or a new window. This will only apply to this account.", "framework:k5vizseqm")],
        chats: [qsTr("Starting chats", "framework:krw77gjc"), qsTr("Create new chats in the main window or a new window. This will only apply to this account.", "framework:ka78dnu2")]
    })
    readonly property bool popout: {
        void wc.saves
        const sj = wc.settings.settingsJson
        let props = {}
        try { props = sj ? (JSON.parse(sj).props || {}) : {} } catch (e) { props = {} }
        return WindowCards.windowPopout(wc.key, n => wc.settings.setting(n), props)
    }
    readonly property string variant: wc.th.classic ? "classic" : wc.th.pick("default", "dark", "contrast")
    /// Choose the main window (false) or a new one (true), and save it.
    function choose(p) {
        const c = WindowCards.windowSave(wc.key, p)
        if (c[0] === "setSetting") wc.settings.setSetting(c[1], c[2])
        else wc.settings.changeSetting(c[1], c[2], c[3])
        wc.saves++
    }
    /// The tests' view: [main tile, new-window tile].
    function tilesForTest() { return [mainTile, newTile] }
    icon: "chat-multiple-20"; title: texts[key][0]
    subtitle: texts[key][1]
    // (Fluent's RadioGroup, native radios: Tab reaches the chosen tile;
    // Right/Down and Left/Up choose the next or previous one and move to it,
    // wrapping, so with two tiles any arrow goes to the other. As Teams
    // 26334's accessibility tree has them, read on testpc2 2026-12-22: the
    // group a radiogroup with no name, each radio named Main window or New
    // window with no description; the card's title and subtitle are read
    // as its text.)
    Row {
        spacing: 12.7
        Accessible.role: Accessible.Grouping
        SettingsParts.ImageRadio {
            id: mainTile
            imageHeight: 80; label: qsTr("Main window")
            image: "../assets/settings/new-chat-mainwindow-" + wc.variant + ".svg"
            checked: !wc.popout; onPicked: wc.choose(false)
            activeFocusOnTab: checked
            function other() { newTile.forceActiveFocus(); newTile.picked() }
            Keys.onRightPressed: other(); Keys.onDownPressed: other()
            Keys.onLeftPressed: other(); Keys.onUpPressed: other()
        }
        SettingsParts.ImageRadio {
            id: newTile
            imageHeight: 80; label: qsTr("New window")
            image: "../assets/settings/new-chat-popout-" + wc.variant + ".svg"
            checked: wc.popout; onPicked: wc.choose(true)
            activeFocusOnTab: checked
            function other() { mainTile.forceActiveFocus(); mainTile.picked() }
            Keys.onRightPressed: other(); Keys.onDownPressed: other()
            Keys.onLeftPressed: other(); Keys.onUpPressed: other()
        }
    }
}
