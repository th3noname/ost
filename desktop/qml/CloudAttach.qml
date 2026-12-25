// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick

import com.ost.desktop
// Teams' Attach for a compose box: the Attach popover, the cloud file
// picker, the files picked for the next message (each read for its card
// first) and their cards' Link settings. Used by a conversation's compose
// box and a post's thread view (Teams offers the same popover in both,
// measured on winpc 2026-11-16: a thread in a channel also lists Browse
// Teams and Channels).
// - Picked files: [{key, name, kind, loading, file, thumbnail, linking}].
// - Link settings (the card's link description): OneDrive's Link settings
//   with "People currently in this chat"; Apply makes the link at once
//   (ShareLink; for this chat with its members in peoplePickerInput) and
//   the card's line follows. The message then carries that link instead
//   of Teams' default one, and no invite is sent (OST TEST 172).
Item {
    id: ca
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// Where the files go: the chat, or the channel (and its team).
    property string chatId: ""
    property bool channel: false
    property string teamName: ""
    property string teamId: ""
    /// The conversation's last messages ({id, text, sender, time}) for the
    /// popover's suggestions.
    property var context: []
    /// Upload from this device.
    signal uploadRequested()
    /// Something went wrong (a short sentence for the compose banner).
    signal failed(string text)

    property var pending: []
    readonly property bool hasFiles: pending.some(c => !!c.file)
    readonly property bool busy: pending.some(c => c.loading || c.linking)
    /// What the backend sends: "cloud:" and each read cloud file.
    function lines() { return pending.filter(c => !!c.file).map(c => "cloud:" + JSON.stringify(c.file)) }
    function clear() { pending = [] }
    function remove(key) { pending = pending.filter(c => c.key !== key) }
    /// Each chat's cards while another chat is open here (TASK-0978): they
    /// stay with the chat they were picked in, never go with the box into
    /// the next one, and one still being read when you leave is finished
    /// there (`failed` if its read failed meanwhile, `linkFailed` if its
    /// link settings couldn't be changed).
    property var kept: ({})
    function leave(chat) {
        const had = pending.length > 0
        const k = Object.assign({}, kept)
        if (had) k[chat] = pending; else delete k[chat]
        kept = k
        pending = []
        return had
    }
    /// `chat`'s and its threads' kept cards gone ("" for all chats').
    function forget(chat) {
        const k = {}
        for (const key in kept) if (chat && key !== chat && !key.startsWith(chat + ";messageid=")) k[key] = kept[key]
        kept = k
    }
    /// Back in `chat`: its cards in the box again; one that couldn't be
    /// read meanwhile is said, as it would have been there.
    function arrive(chat) {
        const mine = kept[chat] || []
        if (!mine.length) return
        const k = Object.assign({}, kept); delete k[chat]; kept = k
        pending = pending.concat(mine.filter(c => !c.failed && !pending.some(x => x.key === c.key)).map(c => c.linkFailed ? Object.assign({}, c, { linkFailed: false }) : c))
        if (mine.some(c => c.failed)) ca.failed(qsTr("Couldn't attach the file. Please try again."))
        else if (mine.some(c => c.linkFailed)) ca.failed(qsTr("Couldn't update the link settings. Please try again."))
    }
    /// Where the card `key` (numbered `seq` in its `field`, "seq" or
    /// "linkSeq", if given) is: "" in the box, else the chat it's kept for;
    /// null when it's gone.
    function placeOf(key, seq, field) {
        const is = c => c.key === key && (seq === undefined || c[field || "seq"] === seq)
        if (pending.some(is)) return ""
        for (const chat in kept) if (kept[chat].some(is)) return chat
        return null
    }
    function cardsIn(place) { return place === "" ? pending : kept[place] }
    function changeIn(place, key, changes) {
        const list = cardsIn(place).map(c => c.key === key ? Object.assign({}, c, changes) : c)
        if (place === "") { pending = list; return }
        const k = Object.assign({}, kept); k[place] = list; kept = k
    }
    readonly property string tag: "cloud-attach-" + Math.floor(Math.random() * 1e9) + ":"
    property int seq: 0

    /// Files from the Attach popover or the cloud file picker into the
    /// compose box (Teams reads each for its card).
    function attach(list, checkChat) {
        for (const f of list) {
            const key = f.web_url
            if (!key || pending.some(c => c.key === key)) continue
            // (Its number: a late answer for an earlier card of the same
            // file, say in another chat, is told apart.)
            const seq = ++ca.seq
            pending = pending.concat([{ key: key, name: f.name, kind: f.kind || "", loading: true, seq: seq }])
            Backends.files.driveAction(tag + seq + "|" + encodeURIComponent(key) + ":attach_prepare",
                JSON.stringify({ name: f.name, web_url: f.web_url, drive_id: f.drive_id || "", id: f.id || "", kind: f.kind || "" }),
                JSON.stringify({ check_chat: checkChat || "" }))
        }
    }
    /// A file linked in the message (a pasted address), as Teams takes it:
    /// a card, and whether the chat's people can open it (accessChecked).
    function attachLink(url, chat) {
        const name = decodeURIComponent(String(url).split(/[?#]/)[0].split("/").pop() || "")
        attach([{ web_url: url, name: /^:[a-z]:$/i.test(name) ? "" : name }], chat)
        // A pasted link keeps working for whoever can already open the
        // file (Teams' card: "People with existing access can use the
        // link"); Manage access changes that.
        update(url, { linked: true })
    }
    /// The chat's people were checked for a linked file: some can't open
    /// it (`group`: a chat of more than two).
    signal accessChecked(string key, bool noAccess, bool group)
    function update(key, changes) { pending = pending.map(c => c.key === key ? Object.assign({}, c, changes) : c) }
    Connections {
        target: Backends.files
        function onDriveActionDone(op, result, error) {
            if (!op.startsWith(ca.tag)) return
            const rest = op.slice(ca.tag.length)
            const cut = rest.lastIndexOf(":")
            const kind = rest.slice(cut + 1)
            let head = rest.slice(0, cut)
            const bar = kind === "attach_prepare" || kind === "attach_link" ? head.indexOf("|") : -1
            const seq = bar >= 0 ? Number(head.slice(0, bar)) : -1
            if (bar >= 0) head = head.slice(bar + 1)
            const key = decodeURIComponent(head)
            if (kind === "attach_prepare") {
                // (The card was removed, or the box sent or cleared, or it's
                // an earlier card's answer, meanwhile.)
                // (Its chat's, kept while another is open: it's finished there.)
                const place = ca.placeOf(key, seq)
                if (place === null) return
                const was = ca.cardsIn(place).find(x => x.key === key && x.seq === seq)
                if (error && place !== "") { ca.changeIn(place, key, { loading: false, failed: true }); return }
                if (error) { ca.remove(key); ca.failed(qsTr("Couldn't attach the file. Please try again.")); return }
                const v = JSON.parse(result)
                let file = v.file
                if (was.linked && file) file = Object.assign({}, file, { share_url: file.object_url, share_id: "", scope: "existingAccess", link_description: ca.lineFor(3, false) })
                ca.changeIn(place, key, { loading: false, file: file, thumbnail: v.thumbnail, name: file && file.name ? file.name : was.name, kind: file && file.kind ? file.kind : was.kind,
                                 link: was.linked ? { scope: 3, edit: !!file && file.role === "write" } : was.link })
                if (v.access && place === "") ca.accessChecked(key, !!v.access.no_access, !!v.access.group)
            } else if (kind === "attach_link") {
                // (Its own card's, by the number its request was given: the
                // same file may be in another chat's box by now.)
                const place = ca.placeOf(key, seq, "linkSeq")
                if (place === null) return
                const c = ca.cardsIn(place).find(x => x.key === key && x.linkSeq === seq)
                if (error) { ca.changeIn(place, key, { linking: false, linkFailed: place !== "" }); if (place === "") ca.failed(qsTr("Couldn't update the link settings. Please try again.")); return }
                const v = JSON.parse(result)
                ca.changeIn(place, key, { linking: false, file: Object.assign({}, c.file, { share_url: v.url, share_id: v.share_id, scope: v.scope, link_description: c.wantLine }) })
            }
        }
    }

    /// Teams' Attach popover over `anchor` (alignEnd: a suggested reply's
    /// Share a file).
    function openMenu(anchor, alignEnd) {
        attachMenuNow().anchorItem = anchor
        attachMenuNow().channel = ca.channel
        attachMenuNow().chatId = ca.chatId
        attachMenuNow().context = ca.context
        attachMenuNow().alignEnd = !!alignEnd
        attachMenuNow().open()
    }
    function closeMenu() { if (attachMenuObj) attachMenuObj.close() }
    // (The popups are made on first use, TASK-0505: these are null until
    // then; <name>Now() makes one.)
    readonly property var menu: attachMenuObj
    readonly property var picker: cloudPickerObj
    Component {
        id: attachMenuC
        AttachMenu {
            id: attachMenu
            onAttachCloud: { if (Backends.core.personalAccount) { ca.personalPickerNow().open(); return } ca.cloudPickerNow().entry = "home"; ca.cloudPickerNow().open() }
            onBrowseChannels: { ca.cloudPickerNow().entry = { team: ca.teamName, team_id: ca.teamId, channel_id: ca.chatId }; ca.cloudPickerNow().open() }
            onUpload: ca.uploadRequested()
            onPicked: f => ca.attach([f])
        }
    }
    property var attachMenuObj: null
    function attachMenuNow() { if (!attachMenuObj) attachMenuObj = attachMenuC.createObject(ca); return attachMenuObj }
    Component {
        id: cloudPickerC
        CloudPicker {
            id: cloudPicker
            onAttached: files => ca.attach(files)
        }
    }
    property var cloudPickerObj: null
    function cloudPickerNow() { if (!cloudPickerObj) cloudPickerObj = cloudPickerC.createObject(ca); return cloudPickerObj }
    // A personal account's OneDrive (Teams free's picker).
    Component {
        id: personalPickerC
        PersonalCloudPicker {
            id: personalPicker
            onAttached: files => ca.attach(files)
        }
    }
    property var personalPickerObj: null
    function personalPickerNow() { if (!personalPickerObj) personalPickerObj = personalPickerC.createObject(ca); return personalPickerObj }
    readonly property var personalPickerView: personalPickerObj

    // Link settings.
    property string linkKey: ""
    /// The starting choice from the card's line (Teams' default link).
    function choiceFrom(c) {
        const d = String(c.file ? c.file.link_description : "")
        const write = !c.file || c.file.role === "write" || /can edit$/.test(d)
        if (c.link) return c.link
        if (d.startsWith("Anyone with the link")) return { scope: 0, edit: write }
        if (d.startsWith("People in ") && !d.startsWith("People in this chat")) return { scope: 1, edit: write }
        if (d.startsWith("People currently in this chat")) return { scope: 4, edit: write }
        if (d.startsWith("Specific people") || d.startsWith("Only the people")) return { scope: 2, edit: write }
        return { scope: 3, edit: write }
    }
    /// A compose box's Loop component whose Link settings are open.
    property var loopBox: null
    function openLoopLink(box, fileRef, name, scope, edit) {
        loopBox = box
        linkKey = ""
        linkDialogNow().openLinkSettings(fileRef, name, "loop", scope, edit, "", "", [0, 2])
    }
    function openLink(key) {
        loopBox = null
        const c = pending.find(x => x.key === key)
        if (!c || !c.file) return
        linkKey = key
        const ch = choiceFrom(c)
        linkDialogNow().openLinkSettings({ site: c.file.site_url, list: c.file.list_id, item: c.file.unique_id }, c.name, c.kind, ch.scope, ch.edit, ch.expiration || "", ch.password || "")
    }
    /// The card's line for a choice, as Teams words it.
    function lineFor(scope, edit) {
        const can = edit ? "edit" : "view"
        if (scope === 3) return "People with existing access can use the link"
        if (scope === 0) return "Anyone with the link can " + can
        if (scope === 1) return "People in " + (linkDialogNow().info ? linkDialogNow().info.tenant : "your organization") + " with the link can " + can
        if (scope === 4) return "People currently in this chat with the link can " + can
        return "Specific people with the link can " + can
    }
    Component {
        id: linkDialogC
        OneDriveShare {
            id: linkDialog
            onLinkChosen: (scope, edit, expiration, password) => {
                if (ca.loopBox) {
                    const box = ca.loopBox
                    ca.loopBox = null
                    box.applyLoopLink(scope, edit, expiration, password, ca.lineFor(scope, edit))
                    return
                }
                ca.applyLink(ca.linkKey, scope, edit, expiration, password)
            }
        }
    }
    /// The Link settings chosen for the card `key` in the box.
    function applyLink(key, scope, edit, expiration, password) {
        const c = ca.pending.find(x => x.key === key)
        if (!c || !c.file) return
        const line = ca.lineFor(scope, edit)
        if (scope === 3) {
            // Existing access: no link; the file's own address goes.
            ca.update(key, { link: { scope: scope, edit: edit }, file: Object.assign({}, c.file, { share_url: c.file.object_url, share_id: "", scope: "existingAccess", link_description: line }) })
            return
        }
        // (Numbered as its read is, TASK-0978: its answer is this card's.)
        const seq = ++ca.seq
        ca.update(key, { linking: true, linkSeq: seq, wantLine: line, link: { scope: scope, edit: edit, expiration: expiration, password: password } })
        Backends.files.driveAction(ca.tag + seq + "|" + encodeURIComponent(key) + ":attach_link", "{}", JSON.stringify({ site: c.file.site_url, list: c.file.list_id, item: c.file.unique_id,
            scope: scope, edit: edit, expiration: expiration, password: password, chat_id: ca.chatId }))
    }
    property var linkDialogObj: null
    function linkDialogNow() { if (!linkDialogObj) linkDialogObj = linkDialogC.createObject(ca); return linkDialogObj }
    function linkDialogForTest() { return linkDialogNow() }
    /// Tests: the picked files.
    function stateForTest() {
        return pending.map(c => ({ name: c.name, loading: !!c.loading, linking: !!c.linking, link: c.file ? c.file.link_description : "", thumb: !!c.thumbnail,
                                   share: c.file ? c.file.share_url || "" : "", scope: c.file ? c.file.scope : "" }))
    }
}
