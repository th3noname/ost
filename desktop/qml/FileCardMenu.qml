// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

import QtQuick
import com.ost.desktop
import QtQuick.Window

// A file card's actions outside a chat (a channel post's files): Teams' ···
// menu (Open in Browser, Download, Share, Copy link, Favorite /
// Unfavorite), Share this file, Copy link's "Link copied" and the
// favorites toasts, as the chat's cards have them (Conversation). The
// file is looked up as a Files item when its menu opens (card_item: its
// SharePoint address and whether it is a favorite).
Item {
    id: root
    property var items: ({})
    property var file: null
    property var pending: null
    /// The file last favorited or unfavorited (Undo puts it back).
    property var favFile: null
    readonly property string tag: "post-card-" + Math.floor(Math.random() * 1e9) + ":"

    function toast(d) {
        const w = Window.window
        if (w && typeof w.showToast === "function") w.showToast(d)
    }
    function menuItems(file) {
        const known = root.items[file.object_url]
        const fav = !!known && known.favorite
        return [{ act: "Open in Browser", label: qsTr("Open in Browser"), icon: "globe-20" }, { act: "Download", label: qsTr("Download"), icon: "arrow-download-20" },
                { act: "Share", label: qsTr("Share"), icon: "share-20" }, { act: "Copy link", label: qsTr("Copy link"), icon: "link-20" },
                fav ? { act: "Unfavorite", label: qsTr("Unfavorite"), icon: "star-20-filled" } : { act: "Favorite", label: qsTr("Favorite"), icon: "star-20" }]
    }
    function lookUp(file) {
        if (file.object_url) Backends.files.driveAction(root.tag + "card_item", "{}", JSON.stringify({ url: file.object_url }))
    }
    /// Teams' menu, its top-right under the ··· button.
    function openFor(file, anchor) {
        root.file = file
        menu.items = root.menuItems(file)
        const host = menu.parent
        const p = anchor.mapToItem(host, anchor.width, anchor.height)
        menu.x = Math.max(0, p.x - menu.implicitWidth)
        menu.y = p.y + menu.implicitHeight > host.height ? Math.max(0, p.y - anchor.height - menu.implicitHeight) : p.y
        menu.open()
        root.lookUp(file)
    }
    function setFavorite(file, on) {
        const known = root.items[file.object_url]
        const site = file.site_url || (known && known.item ? known.item.sp_site : "")
        root.favFile = file
        Backends.files.driveAction(root.tag + "card_favorite", "{}", JSON.stringify({ url: file.object_url, site: site, name: file.name, on: on }))
    }
    function act(file, label) {
        if (label === "Open in Browser") { Backends.core.openExternal(file.share_url || file.object_url); return }
        if (label === "Download") { Backends.files.downloadFile(JSON.stringify(file)); return }
        if (label === "Favorite" || label === "Unfavorite") { root.setFavorite(file, label === "Favorite"); return }
        // Share and Copy link need the file's SharePoint address.
        const known = root.items[file.object_url]
        if (!known || !known.item) { root.pending = { file: file, label: label }; root.lookUp(file); return }
        const it = known.item
        if (label === "Share") { share.active = true; share.item.openFor({ site: it.sp_site, list: it.sp_list, item: it.sp_item }, file.name, file.file_type, file.object_url) }
        else if (label === "Copy link") { actions.active = true; actions.item.copyLinkNow(it) }
    }
    Connections {
        target: Backends.files
        function onDriveActionDone(op, result, error) {
            if (!op.startsWith(root.tag)) return
            const kind = op.slice(root.tag.length)
            const v = result ? JSON.parse(result) : null
            if (kind === "card_item") {
                if (error || !v) {
                    if (root.pending) root.toast({ text: qsTr("Something went wrong. Try again."), intent: "error" })
                    root.pending = null
                    return
                }
                const m = Object.assign({}, root.items); m[v.url] = { item: v.item, favorite: v.favorite }; root.items = m
                if (menu.opened && root.file && root.file.object_url === v.url) menu.items = root.menuItems(root.file)
                const p = root.pending
                if (p && p.file.object_url === v.url) { root.pending = null; root.act(p.file, p.label) }
            } else if (kind === "card_favorite") {
                if (error || !v) { root.toast({ text: qsTr("Something went wrong. Try again."), intent: "error" }); return }
                const m = Object.assign({}, root.items)
                m[v.url] = Object.assign({ item: null }, m[v.url], { favorite: v.on }); root.items = m
                const f = root.favFile && root.favFile.object_url === v.url ? root.favFile : root.file && root.file.object_url === v.url ? root.file : null
                root.toast(v.on ? { text: qsTr("Added \"%1\" to OneDrive Favorites").arg(v.name), intent: "success" }
                    : { text: qsTr("Removed from OneDrive Favorites"), intent: "success", action: qsTr("Undo"),
                        onAction: () => { if (f) root.setFavorite(f, true) } })
            }
        }
    }
    // The menu and dialogs open over the window's content.
    MenuPopup {
        id: menu
        parent: root.Window.contentItem || root
        minRowWidth: 172
        onPicked: i => { if (root.file) root.act(root.file, items[i].act) }
    }
    // (Made when first used: a channel shows many cards.)
    Loader { id: share; active: false; sourceComponent: ShareFileDialog {} }
    Loader { id: actions; active: false; parent: root.Window.contentItem || root; anchors.fill: parent; z: -1; sourceComponent: FileActions {} }
    function menuForTest() { return { open: menu.opened, items: menu.items.map(i => i.label) } }
    function closeMenuForTest() { menu.close() }
}
