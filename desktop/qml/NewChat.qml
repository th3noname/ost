// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic
import QtQuick.Dialogs

// Teams' new chat form (measured on Teams web, 2026-11-16; the spec is
// docs/spec/chat-list-and-header.md §2.4):
// - the "To:" row in the header's place (61 tall): "To:" 32 in, the
//   people picker ("Enter name, chat, channel, email or tag") from 64, each
//   person picked a 32 px chip from 73, and the group name chevron ("Add
//   group name and create a new group chat" / "Collapse group name") 35.5
//   from the right; its bottom line turns brand while the picker has focus;
// - the chevron opens "Group name:" above it, with a 2 px underline 20 in
//   from each side;
// - while the picker has focus its suggestions drop 2 below the row (your
//   recent one-on-one chats, then you, until you type; then the search);
// - with nobody picked, or a new conversation, the note "You're starting a
//   new conversation" / "Type your first message below." and the compose
//   box, always shown;
// - one person you already have a chat with: that chat's messages and its
//   compose box under the To row (the form only keeps its rows: the chat is
//   opened behind it, `previewChat`).
// Sending with one person and no group name opens (or starts) your 1:1 chat
// with them; with more people, or a name, it starts a group chat. The
// message goes from that chat's own compose box as written (formatting,
// emoji and GIFs, files, cloud files, a clip, its delivery option; see
// `message()`), as Teams makes the chat as the first message goes.
Rectangle {
    id: root
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// The chat backend and the theme, held once (qmllint: one unqualified
    /// access each).
    readonly property var backendRef: Backends.chat
    /// The directory search (fallback while Teams' picker answers nothing).
    property var people: []
    /// Teams' people picker for this form (root.backendRef.newChatPeopleJson):
    /// {query, items: [{id, name, sub, guest, upn}]}.
    property var suggested: ({ query: "", items: [] })
    /// The chat list (suggestions, and the chat you already have with a
    /// person).
    property var chats: []
    /// You, for the suggestions ("<name> (You)").
    property string myMri: ""
    property string myName: ""
    /// The chat behind the form can show (the main window; not the pop-out).
    property bool allowHistory: true
    /// Picked so far: [{ id, name }].
    property var picked: []
    property bool naming: false
    property alias nameText: nameField.text
    signal search(string query)
    /// One person, no name: open your 1:1 chat and send `message` (JSON,
    /// `message()`; "" when nothing was written).
    signal chosen(string oid, string name, string message)
    /// Several people, or a name: start a group chat and send `message`.
    signal group(string oids, string topic, string message)
    /// "+" ▸ Schedule meeting: a meeting with the people picked (emails).
    signal scheduleMeetingWith(string attendees)
    signal cancelled()
    /// A chat from the typed suggestions (Teams lists group chats too):
    /// open it.
    signal openChat(string chatId, string name)
    /// Show this chat behind the form ("" when the form shows its own note).
    signal previewChat(string chatId, string name)
    signal emojiRequested(Item box)
    function setMessage(t) { compose.setPlain(t) }
    function composeBox() { return compose }

    function chatWith(oid) {
        // (Someone on Teams free is picked by their MRI.)
        // (A personal account's picker gives everyone by MRI.)
        const mri = Mri.isConsumer(oid) || String(oid).indexOf("8:") === 0 ? oid : Mri.work(oid)
        // You (Teams free lists "{you} (You)"): your notes chat.
        if (root.myMri && mri.toLowerCase() === String(root.myMri).toLowerCase()) {
            const self = root.chats.find(c => c.isSelf)
            return self ? self.id : "48:notes"
        }
        const c = root.chats.find(c => c.peerMri === mri && !c.isGroup && !c.isSelf && !c.meeting)
        return c ? c.id : ""
    }
    readonly property string existingChat: allowHistory && picked.length === 1 && !nameField.text.trim() ? chatWith(picked[0].id) : ""
    readonly property bool history: existingChat.length > 0 && !refused
    onExistingChatChanged: if (visible) root.previewChat(existingChat, existingChat ? picked[0].name : "")
    color: history ? "transparent" : root.th.surface

    onVisibleChanged: if (visible) reset()
    /// Teams free refused to make the chat (its groups service's 403,
    /// api::ChatRefused): as on teams.live.com (2026-11-29), the
    /// conversation stays with the person's header, Teams free's start
    /// ("Now chatting with …"), the time, and your messages in red bubbles
    /// under "Failed to send." with Retry and Delete at their left and the
    /// red warning at their right. {messages: [the message() sent, …],
    /// time}; a message written after it goes with them on the next try.
    property var refused: null
    /// Show the refusal for `people` ([{id, name, mail}]) and `topic`;
    /// `message`: one message() or a JSON list of them.
    function showRefused(people, topic, message) {
        picked = people; nameField.text = topic || ""; naming = !!topic
        field.text = ""; suggestOpen = false
        let m = []
        try { m = message ? JSON.parse(message) : [] } catch (e) { m = [] }
        refused = { messages: Array.isArray(m) ? m : [m], time: new Date() }
    }
    /// Ask for the chat again with the refused messages and `more` (a
    /// message() just written, or "").
    function askAgain(more) {
        const list = (refused ? refused.messages : []).concat(more ? [JSON.parse(more)] : [])
        refused = null
        if (picked.length === 0 || list.length === 0) return
        const m = JSON.stringify(list.length === 1 ? list[0] : list)
        if (picked.length === 1 && !nameField.text.trim()) root.chosen(picked[0].id, picked[0].name, m)
        else root.group(picked.map(p => p.id).join(","), nameField.text.trim(), m)
    }
    /// Retry: what you've written since goes too (after them), so none of
    /// it is left behind in a form that closes.
    function retryRefused() {
        if (!refused || root.clipKept()) return
        const m = root.message()
        askAgain(m)
        if (m) { compose.clear(); compose.importance = ""; compose.videoClip = null; root.clearAttachments() }
    }
    /// Delete one refused message (the form is empty again with none left).
    function deleteRefused(i) {
        if (!refused) return
        const list = refused.messages.filter((_, k) => k !== i)
        refused = list.length ? { messages: list, time: refused.time } : null
    }
    /// An empty form (shown afresh, or filled by a new-chat link).
    function reset() {
        refused = null
        picked = []; naming = false; field.text = ""; nameField.text = ""; compose.clear(); clearAttachments()
        highlight = -1; suggestOpen = true; field.forceActiveFocus()
        root.search("")
    }

    function pick(p) {
        if (p.chat) { root.openChat(p.id, p.name); return }
        // A distribution list or group: its people join the To: line
        // (Teams' chat with a group, allowChatWithGroup).
        if (p.kind === "dl") { root.backendRef.channelAction("group-people", "", "", p.id); field.text = ""; root.search(""); highlight = -1; field.forceActiveFocus(); return }
        // A tag: its people join the To: line (Teams' teamTagResults; OST
        // Test 2 picking "OST test tag (OST Test Team)" got OST Test 1).
        if (p.kind === "tag") {
            const t = JSON.parse(root.backendRef.teamsJson || "[]").find(x => x.thread_id === p.team)
            if (t) { root.pendingTag = p.id; root.backendRef.channelAction("tag-members", t.id, t.thread_id, p.id) }
            field.text = ""; root.search(""); highlight = -1; field.forceActiveFocus(); return
        }
        if (!picked.some(x => x.id === p.id)) picked = picked.concat([{ id: p.id, name: (p.plain_name || p.name), mail: p.guest || p.external ? (p.sub || "") : (p.upn || p.mail || ""), external: p.external === true }])
        field.text = ""
        root.search("")
        highlight = -1
        field.forceActiveFocus()
    }
    // Teams bolds what was typed where a word starts with it, in the name
    // and the second line ("OST Test 2", "OST-TEST2",
    // "ostguest02@osttestlab2611…").
    function marked(t) {
        const esc = t => root.th.esc(t)
        const terms = field.text.trim().toLowerCase().split(/\s+/).filter(x => x.length > 0)
        if (!t || terms.length === 0) return esc(t || "")
        let out = "", i = 0
        while (i < t.length) {
            const start = i === 0 || !/[A-Za-z0-9\u00C0-\uFFFF]/.test(t[i - 1])
            const hit = start ? terms.filter(x => t.substr(i, x.length).toLowerCase() === x).sort((a, b) => b.length - a.length)[0] : undefined
            if (hit) { out += "<b>" + esc(t.substr(i, hit.length)) + "</b>"; i += hit.length }
            else { out += esc(t[i]); i++ }
        }
        return out
    }
    Connections {
        target: root.backendRef
        function onChannelActionResultChanged() {
            if (!root.visible) return
            const r = JSON.parse(root.backendRef.channelActionResult || "{}")
            const tag = r.op === "tag-members" && r.ok && root.pendingTag !== "" && r.data.tag === root.pendingTag
            if (tag) root.pendingTag = ""
            if (!tag && (r.op !== "group-people" || !r.ok)) return
            const me = (root.chats.find(c => c.isSelf) || {}).peerMri || ""
            const add = (r.data.people || []).filter(x => x.mri && x.mri !== me).map(x => ({ id: x.mri.replace(/^8:orgid:/, ""), name: x.name, mail: x.mail || "" }))
                .filter(x => !root.picked.some(y => y.id === x.id))
            root.picked = root.picked.concat(add)
        }
    }
    /// The tag picked, its people on their way (tag-members).
    property string pendingTag: ""
    function unpick(id) { picked = picked.filter(x => x.id !== id) }
    /// What the compose box holds, for the chat's own box to send
    /// (Conversation.adoptAndSend): {text, html, media, importance, files,
    /// cloud, clip}; "" when there is nothing to send.
    function message() {
        const d = compose.draftState()
        const text = compose.plainText()
        const m = {
            text: text, html: text.trim() ? compose.formattedText() : "", media: compose.mediaInUse(),
            importance: compose.importance, files: root.externalPicked ? [] : root.pendingFiles, cloud: root.externalPicked ? [] : cloudAttach.pending, clip: root.externalPicked ? null : compose.videoClip
        }
        const empty = !text.trim() && m.media.length === 0 && m.files.length === 0 && m.cloud.length === 0 && !m.clip
        return empty ? "" : JSON.stringify(m)
    }
    function submit() {
        if (picked.length === 0 || root.clipKept()) return
        const m = root.message()
        // (The refused messages go first, so none is lost.)
        if (refused) root.askAgain(m)
        else if (picked.length === 1 && !nameField.text.trim()) root.chosen(picked[0].id, picked[0].name, m)
        else root.group(picked.map(p => p.id).join(","), nameField.text.trim(), m)
        compose.clear(); compose.importance = ""; compose.videoClip = null; root.clearAttachments()
    }

    // ---- Attach and "+" (the conversation's own, before there is a chat) ----
    property var pendingFiles: []
    function clearAttachments() { pendingFiles = []; cloudAttach.clear() }
    function addFiles(urls) {
        const paths = urls.map(u => decodeURIComponent(String(u).replace(/^file:\/\//, "")))
        pendingFiles = pendingFiles.concat(paths.filter(p => pendingFiles.indexOf(p) < 0))
    }
    CloudAttach {
        id: cloudAttach
        onUploadRequested: filePicker.open()
        onFailed: text => compose.showBanner(text, false, 3000)
    }
    FileDialog {
        id: filePicker
        title: qsTr("Upload from this device")
        fileMode: FileDialog.OpenFiles
        onAccepted: root.addFiles(selectedFiles)
    }
    // Teams' recorder; the clip is stored once the chat is made.
    // (Made the first time it is used: TASK-0484.)
    Loader {
        id: clipRecorderLoader
        active: false
        sourceComponent: VideoClipRecorder {
            onFinished: clip => compose.videoClip = Object.assign({}, clip, { uploading: false, id: "", url: "" })
        }
    }
    function attachForTest(paths) { root.pendingFiles = paths }
    function cloudForTest() { return cloudAttach }
    function plusForTest() { compose.plusForTest() }
    function composeForTest() { return compose }
    function pickFirstForTest() { if (suggestions.length > 0) pick(suggestions[0]) }
    function setFieldForTest(t) { field.text = t; root.suggestOpen = true; field.forceActiveFocus(); root.search(t) }

    // ---- Suggestions ----
    // Teams' people picker: before typing its top-N people (the people you
    // work with most, you among them as "(You)", then the rest of its
    // ranking: guests too); then its search. People only. (Teams keeps the
    // top-N list from earlier; OST shows it once the service answers.)
    property var zeroItems: []
    onSuggestedChanged: if (suggested && suggested.query === "" && suggested.items.length > 0) zeroItems = suggested.items
    readonly property var typedItems: suggested && suggested.query !== "" && suggested.query === field.text.trim() ? suggested.items : null
    readonly property var suggestions: (field.text.length > 0
        ? (typedItems !== null ? typedItems : root.people.map(p => ({ id: p.id, name: p.name, sub: p.mail || "" })))
        : zeroItems).filter(p => !root.picked.some(x => x.id === p.id))
    /// The row Up / Down reached (-1: none; Return then takes the first).
    property int highlight: -1
    /// Esc closes the suggestions first; typing or a click shows them again.
    property bool suggestOpen: true
    readonly property bool suggesting: field.activeFocus && suggestOpen && suggestions.length > 0

    // ---- The header rows ----
    Column {
        id: rows
        width: parent.width
        // Group name (the chevron).
        Rectangle {
            id: nameRow
            visible: root.naming
            width: parent.width; height: visible ? 61 : 0
            color: root.th.surface
            Text {
                id: nameLabel
                x: 32; anchors.verticalCenter: parent.verticalCenter
                text: qsTr("Group name:")
                font.family: root.th.font; font.pixelSize: root.th.base
                color: root.th.text
            }
            TextField {
                id: nameField
                anchors { left: nameLabel.right; leftMargin: 8; right: parent.right; rightMargin: 20; verticalCenter: parent.verticalCenter }
                leftPadding: 0
                font.family: root.th.font; font.pixelSize: root.th.base
                color: root.th.text
                background: Item {}
                Keys.onEscapePressed: root.cancelled()
                Accessible.name: qsTr("Group name")
            }
            Rectangle {
                anchors.bottom: parent.bottom; x: 20; width: parent.width - 40
                height: nameField.activeFocus ? 2 : 1
                color: nameField.activeFocus ? root.th.brand : root.th.divider
            }
        }
        Rectangle {
            id: toRow
            width: parent.width; height: Math.max(61, chips.height + 29)
            color: root.th.surface
            Text {
                id: toLabel
                x: 32; y: (61 - height) / 2
                text: qsTr("To:")
                font.family: root.th.font; font.pixelSize: root.th.base
                color: root.th.text
            }
            Flow {
                id: chips
                anchors.left: parent.left; anchors.leftMargin: root.picked.length ? 73 : 64
                anchors.right: chevron.left; anchors.rightMargin: 8
                y: 14.5
                spacing: 9
                Repeater {
                    model: root.picked
                    // Teams' recipient chip (fui-Tag): 32 tall, a pill on
                    // NeutralBackground4, the 32 px picture, the name 8
                    // after it and a 20 px dismiss.
                    Rectangle {
                        id: chip
                        required property var modelData
                        height: 32; radius: 16
                        width: 41 + chipName.implicitWidth + 20
                        color: root.th.pick("#F0F0F0", "#0A0A0A", "#000000")
                        border.width: root.th.highContrast ? 1 : 0; border.color: root.th.text
                        Avatar { x: 1; anchors.verticalCenter: parent.verticalCenter; size: 32; name: chip.modelData.name; photoId: chip.modelData.id }
                        Text {
                            id: chipName
                            x: 41; anchors.verticalCenter: parent.verticalCenter
                            textFormat: Text.PlainText
                            text: chip.modelData.name
                            font.family: root.th.font; font.pixelSize: root.th.base; color: root.th.text
                        }
                        Rectangle {
                            id: chipX
                            x: chipName.x + chipName.implicitWidth; anchors.verticalCenter: parent.verticalCenter
                            width: 20; height: 20; radius: 10
                            color: xh.hovered ? root.th.rowHover : "transparent"
                            FluentIcon { anchors.centerIn: parent; name: "dismiss-12"; size: 12; color: root.th.onFill(chipX, root.th.textStrong) }
                            HoverHandler { id: xh; cursorShape: Qt.PointingHandCursor }
                            TapHandler { onTapped: root.unpick(chip.modelData.id) }
                            Accessible.role: Accessible.Button
                            Accessible.name: qsTr("Remove %1").arg(chip.modelData.name)
                        }
                    }
                }
                TextField {
                    id: field
                    width: root.picked.length ? Math.max(120, chips.width - root.chipsWidth - 9) : chips.width
                    height: 32
                    leftPadding: 0
                    placeholderText: root.picked.length ? "" : qsTr("Enter name, chat, channel, email or tag")
                    placeholderTextColor: root.th.textSecondary
                    font.family: root.th.font; font.pixelSize: root.th.base
                    color: root.th.text
                    background: Item {}
                    focus: true
                    onTextEdited: { root.suggestOpen = true; root.highlight = -1; debounce.restart() }
                    onActiveFocusChanged: if (activeFocus) root.suggestOpen = true
                    Keys.onEscapePressed: { if (root.suggesting) root.suggestOpen = false; else root.cancelled() }
                    Keys.onDownPressed: if (root.suggesting) root.highlight = Math.min(root.suggestions.length - 1, root.highlight + 1)
                    Keys.onUpPressed: if (root.suggesting) root.highlight = Math.max(0, root.highlight - 1)
                    Keys.onReturnPressed: {
                        if (root.suggesting) root.pick(root.suggestions[Math.max(0, Math.min(root.highlight, root.suggestions.length - 1))])
                        else if (root.picked.length > 0) compose.focusEditor()
                    }
                    Keys.onPressed: e => {
                        if (e.key === Qt.Key_Backspace && field.text.length === 0 && root.picked.length > 0) {
                            root.unpick(root.picked[root.picked.length - 1].id); e.accepted = true
                        }
                    }
                    TapHandler { onTapped: { root.suggestOpen = true; field.forceActiveFocus() } }
                    Component.onCompleted: forceActiveFocus()
                    Accessible.name: qsTr("To")
                    Accessible.description: qsTr("Enter name, chat, channel, email or tag")
                }
            }
            Rectangle {
                id: chevron
                x: parent.width - 35.5 - width / 2
                y: (61 - height) / 2
                width: 32; height: 32; radius: root.th.radius
                color: cvh.hovered ? root.th.rowHover : "transparent"
                FluentIcon { anchors.centerIn: parent; name: root.naming ? "chevron-up-20" : "chevron-down-20"; size: 20; color: root.th.onFill(chevron, root.th.textStrong) }
                HoverHandler { id: cvh; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { root.naming = !root.naming; if (root.naming) nameField.forceActiveFocus(); else { nameField.text = ""; field.forceActiveFocus() } } }
                Accessible.role: Accessible.Button
                Accessible.name: root.naming ? qsTr("Collapse group name") : qsTr("Add group name and create a new group chat")
            }
            Timer { id: debounce; interval: 300; onTriggered: root.search(field.text) }
            Rectangle {
                anchors.bottom: parent.bottom; width: parent.width
                height: 1
                color: field.activeFocus ? root.th.brand : root.th.divider
            }
        }
    }
    // The chips' width on the picker's last line (the field takes the rest).
    FontMetrics { id: chipFont; font.family: root.th.font; font.pixelSize: root.th.base }
    readonly property real chipsWidth: {
        let line = 0
        for (const p of root.picked) {
            const w = 61 + chipFont.advanceWidth(p.name)
            line = line > 0 && line + 9 + w > chips.width ? w : line + (line > 0 ? 9 : 0) + w
        }
        return line
    }

    // ---- A refused chat (`refused`) ----
    readonly property bool refusedOne: !!refused && picked.length === 1 && !nameField.text.trim()
    // The person's header in the To row's place (teams.live.com: the 32 px
    // picture 20 in, the name 20/28 bold at 64 and the address 12/16 under
    // it).
    Rectangle {
        visible: root.refusedOne
        z: 4
        width: parent.width; height: rows.height
        color: root.th.surface
        Avatar {
            x: 20; anchors.verticalCenter: parent.verticalCenter; size: 32
            name: root.refusedOne ? root.picked[0].name : ""
            photoId: root.refusedOne ? (String(root.picked[0].id).indexOf("8:") === 0 ? root.picked[0].id : Mri.work(root.picked[0].id)) : ""
        }
        Column {
            x: 64; anchors.verticalCenter: parent.verticalCenter
            Text { textFormat: Text.PlainText; text: root.refusedOne ? root.picked[0].name : ""; font.family: root.th.font; font.pixelSize: 20; font.weight: Font.Bold; lineHeight: 26; lineHeightMode: Text.FixedHeight; color: root.th.text; Accessible.role: Accessible.Heading; Accessible.name: text }
            Text { visible: text.length > 0; textFormat: Text.PlainText; text: root.refusedOne ? (root.picked[0].mail || "") : ""; font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.text }
        }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: root.th.divider }
    }
    // Over the compose box: Teams free's start (their 96 px picture, "Now
    // chatting with {name}" 20/28 bold, "{name} is in your contacts"
    // 14/20), the time (12/16, NeutralForeground3) and the failed message.
    // (In a scrolling area between the header and the compose box, kept at
    // its end, so a long message or many keep their Retry and Delete in
    // reach; 24 to the right for the warning glyph.)
    Flickable {
        id: refusedFlick
        visible: !!root.refused
        anchors { left: compose.left; right: compose.right; rightMargin: -24; top: rows.bottom; bottom: compose.top; bottomMargin: 34 }
        contentWidth: width; contentHeight: refusedCol.height
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentHeight > height
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        onContentHeightChanged: contentY = Math.max(0, contentHeight - height)
        onHeightChanged: contentY = Math.max(0, contentHeight - height)
    Column {
        id: refusedCol
        width: refusedFlick.width - 24
        y: Math.max(0, refusedFlick.height - height)
        spacing: 0
        Avatar {
            visible: root.refusedOne
            anchors.horizontalCenter: parent.horizontalCenter
            size: 96
            name: root.refusedOne ? root.picked[0].name : ""
            photoId: root.refusedOne ? (String(root.picked[0].id).indexOf("8:") === 0 ? root.picked[0].id : Mri.work(root.picked[0].id)) : ""
        }
        Item { visible: root.refusedOne; width: 1; height: 20 }
        Text {
            visible: root.refusedOne
            anchors.horizontalCenter: parent.horizontalCenter
            textFormat: Text.PlainText
            text: root.refusedOne ? qsTr("Now chatting with %1").arg(root.picked[0].name) : ""
            font.family: root.th.font; font.pixelSize: 20; font.weight: Font.Bold
            lineHeight: 28; lineHeightMode: Text.FixedHeight
            color: root.th.text
        }
        Item { visible: root.refusedOne; width: 1; height: 8 }
        Text {
            visible: root.refusedOne
            anchors.horizontalCenter: parent.horizontalCenter
            textFormat: Text.PlainText
            text: root.refusedOne ? qsTr("%1 is in your contacts").arg(root.picked[0].name) : ""
            font.family: root.th.font; font.pixelSize: 14
            lineHeight: 20; lineHeightMode: Text.FixedHeight
            color: root.th.text
        }
        // (148 as measured, less in a short window.)
        Item { visible: root.refusedOne; width: 1; height: Math.max(24, Math.min(148, refusedFlick.height - 264 - 60 * Math.max(0, (root.refused ? root.refused.messages.length : 1) - 1))) }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            textFormat: Text.PlainText
            text: root.refused ? qsTr("Today %1").arg(root.th.time(root.refused.time)) : ""
            font.family: root.th.font; font.pixelSize: 12
            lineHeight: 16; lineHeightMode: Text.FixedHeight
            color: root.th.textSecondary
        }
        Item { width: 1; height: 16 }
        Repeater {
            model: root.refused ? root.refused.messages : []
            Column {
                id: failedMsg
                required property var modelData
                required property int index
                width: refusedCol.width
                Item { width: 1; height: 4 }
                Text {
                    anchors.right: parent.right; anchors.rightMargin: 14
                    text: qsTr("Failed to send.", "messaging:kmkig6iv")
                    font.family: root.th.font; font.pixelSize: 12
                    lineHeight: 16; lineHeightMode: Text.FixedHeight
                    color: root.th.redForeground1
                    Accessible.role: Accessible.StaticText; Accessible.name: text
                }
                Item { width: 1; height: 4 }
                Item {
                    width: parent.width; height: failedBubble.height
                    Rectangle {
                        id: failedBubble
                        x: parent.width - width
                        width: Math.min(failedText.implicitWidth + 24, parent.width * 0.75); height: failedText.height + 16
                        radius: 4
                        color: root.th.redBackground1; border.color: root.th.redBorder1; border.width: 1
                        Text {
                            id: failedText
                            x: 12; y: 8; width: parent.width - 24
                            wrapMode: Text.Wrap
                            textFormat: Text.PlainText
                            text: failedMsg.modelData ? (failedMsg.modelData.text || "") : ""
                            font.family: root.th.font; font.pixelSize: 14
                            lineHeight: 20; lineHeightMode: Text.FixedHeight
                            color: root.th.text
                        }
                    }
                    FluentIcon {
                        x: parent.width + 8; y: failedBubble.height - 14
                        name: "warning-12-filled"; size: 12; color: root.th.redForeground1
                        Accessible.name: qsTr("Failed")
                    }
                    // Retry and Delete (icon only, transparent; Delete in red).
                    Row {
                        spacing: 4
                        x: failedBubble.x - 8 - width
                        y: Math.max(0, (Math.min(failedBubble.height, 36) - 24) / 2)
                        Repeater {
                            model: [{ key: "retry", icon: "arrow-clockwise-16", tip: qsTr("Retry"), name: qsTr("Retry") },
                                    { key: "delete", icon: "delete-16", tip: qsTr("Delete"), name: qsTr("Delete this message") }]
                            Rectangle {
                                id: refusedBtn
                                required property var modelData
                                width: 24; height: 24; radius: 4
                                color: refusedHover.hovered ? root.th.menuHover : "transparent"
                                FluentIcon {
                                    anchors.centerIn: parent; size: 16; name: refusedBtn.modelData.icon
                                    color: root.th.onFill(refusedBtn, refusedBtn.modelData.key === "delete" ? root.th.redForeground1 : root.th.textStrong)
                                }
                                HoverHandler { id: refusedHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: refusedBtn.modelData.key === "retry" ? root.retryRefused() : root.deleteRefused(failedMsg.index) }
                                ToolTip {
                                    visible: refusedHover.hovered; delay: 500
                                    y: parent.height + 4
                                    padding: 8
                                    background: FluentSurface { depth: 16; radius: 4 }
                                    contentItem: Text { textFormat: Text.PlainText; text: refusedBtn.modelData.tip; font.family: root.th.font; font.pixelSize: root.th.small; color: root.th.text }
                                }
                                Accessible.role: Accessible.Button
                                Accessible.name: modelData.name
                            }
                        }
                    }
                }
            }
        }
    }
    }

    // The note, with nobody picked or for a new conversation (measured on
    // winpc 2026-11-16): Teams' chat-pencil illustration (256), the heading
    // 23.3 under it and the line 23.2 under that, centred between the To
    // row and the compose box; the picture only where it fits.
    Column {
        id: note
        visible: !root.history && !root.refused
        anchors.horizontalCenter: parent.horizontalCenter
        readonly property real room: compose.y - rows.height
        readonly property bool art: room >= 344.5 + 32
        y: rows.height + (room - height) / 2
        spacing: 23.3
        Image {
            asynchronous: true
            visible: note.art
            anchors.horizontalCenter: parent.horizontalCenter
            width: 256; height: 256
            source: "../assets/illustrations/chat-pencil-l-standard.svg"
            sourceSize: Qt.size(512, 512)
        }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: qsTr("You're starting a new conversation")
            font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold
            lineHeight: 22; lineHeightMode: Text.FixedHeight
            color: root.th.text
            Accessible.role: Accessible.Heading
            Accessible.name: text
        }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: qsTr("Type your first message below.")
            font.family: root.th.font; font.pixelSize: root.th.base
            lineHeight: 20; lineHeightMode: Text.FixedHeight
            color: root.th.text
        }
    }

    // The compose box, as the conversation's (Teams always shows it).
    /// Someone on Teams free is among the people picked: Teams turns files
    /// off in chats with them (no Attach; attachments already added aren't
    /// sent). Pictures stay: in a chat you start, photos are allowed.
    // (For a personal account, Teams free people are its own kind, and a
    // chat it starts with a work user can carry files.)
    readonly property bool externalPicked: !Backends.core.personalAccount && picked.some(p => p.external === true || Mri.isConsumer(p.id))
    onExternalPickedChanged: if (externalPicked) { clearAttachments(); root.clipKept() }
    /// A clip recorded before someone external or on Teams free was
    /// picked: Teams turns clips off in a chat with them, so it can't go.
    /// Said in the box (Teams' own sentence for such a chat) before
    /// anything goes, and the clip stays there to remove; true then.
    /// (Before, the message went without it, or nothing went when it had
    /// no text, and the clip was dropped without a word.)
    function clipKept() {
        if (!root.externalPicked || !compose.videoClip) return false
        const ext = root.picked.filter(p => p.external === true || Mri.isConsumer(p.id))
        compose.showBanner(root.picked.length > 1
            ? qsTr("Some people in this group are outside your org. Some Teams features aren't available in this chat.", "messaging:k1ovrh47z")
            : qsTr("%1 is outside your org. Some Teams features aren't available in this chat.", "messaging:kdeds7kgh").arg(ext.length ? ext[0].name : ""), true, 8000)
        return true
    }
    ComposeBox {
        id: compose
        visible: !root.history
        filesAllowed: !root.externalPicked
        readonly property real gut: root.width < 480 ? 14 : root.width < 720 ? 32 : 72
        anchors { left: parent.left; right: parent.right; leftMargin: gut; rightMargin: gut }
        y: root.height - height - 6
        compact: root.width < 480
        tierWidth: root.width
        previewsAllowed: false
        scheduleAllowed: false
        placeholder: qsTr("Type a message")
        newConversation: true
        // Teams' new-chat checks (its noRecipient, notEnoughGroupParticipants
        // and exceedsMaxChatRosterSize evaluators; the limit is Teams'
        // maxRosterSizeInGroupChat, 250).
        recipientCheck: stage => {
            const n = root.picked.length
            if (stage === "before-size") {
                if (n === 0) return qsTr("The contact info doesn't look right. Enter the info again, then select from the list.")
                if (nameField.text.trim() && n < 2) return qsTr("You need to add at least 2 people to start group chat.")
                return ""
            }
            const max = Number(Backends.core.ecsSetting("messaging", "maxRosterSizeInGroupChat")) || 250
            if (n < max) return ""
            return n === max ? qsTr("You've hit the %1-person limit for group chats. You'll need to remove someone before you send your message.").arg(max)
                : qsTr("There's a %1-person limit in group chats. You'll need to remove some people before you send your message.").arg(max)
        }
        files: root.pendingFiles
        cloudFiles: cloudAttach.pending
        onFileRemoved: path => root.pendingFiles = root.pendingFiles.filter(p => p !== path)
        // Teams free's Attach media: the pictures go as files.
        onMediaPicked: urls => root.addFiles(urls)
        onCloudRemoved: key => cloudAttach.remove(key)
        onCloudLinkRequested: key => cloudAttach.openLink(key)
        onAttachRequested: a => cloudAttach.openMenu(a || compose)
        canRecordClip: !root.externalPicked
        onRecordClipRequested: { clipRecorderLoader.active = true; (clipRecorderLoader.item as VideoClipRecorder).openFor("") }
        onClipRemoved: {
            if (compose.videoClip) {
                if (compose.videoClip.path) Backends.core.removeRecorderFile(compose.videoClip.path)
                if (compose.videoClip.spec) for (const sg of compose.videoClip.spec.segments) Backends.core.removeRecorderFile(sg.path)
            }
            compose.videoClip = null
        }
        onScheduleMeetingRequested: root.scheduleMeetingWith(root.picked.map(p => p.mail).filter(m => m).join(", "))
        onSubmit: root.submit()
        onEmojiRequested: a => root.emojiRequested(compose)
        onCancelled: { compose.clear(); root.clearAttachments() }
    }

    // The suggestions (Teams' people-picker-list): 2 below the To row, as
    // wide as the picker, white, radius 4, shadow 16, padding 4; rows 50
    // tall (2 apart), the 32 px picture 16 in, the name (14/20) and the
    // second line (12/16, #616161) at 64.
    FluentSurface {
        id: suggestBox
        visible: root.suggesting
        z: 5
        x: 52.67; y: rows.height + 2
        width: root.width - 52.67 - 71.33
        height: Math.min(225, suggestCol.height + 8)
        depth: 16; radius: 4; color: root.th.surface
        clip: true
        Flickable {
            id: suggestFlick
            x: 4; y: 4; width: parent.width - 8; height: parent.height - 8
            contentHeight: suggestCol.height
            boundsBehavior: Flickable.StopAtBounds
            interactive: contentHeight > height
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        Column {
            id: suggestCol
            width: parent.width
            spacing: 2
            Repeater {
                model: root.suggesting ? root.suggestions : []
                // Teams' people-picker-entry (measured on winpc 2026-11-16):
                // 50 tall (52 for a guest), padding 6 / 8; the 32 px picture
                // 12 in; the name 14/20 NeutralForeground2 at 60, 6.5 down
                // (8 for a guest); the second line 12/16 NeutralForeground3
                // 21 under it: the sign-in name before "@" in capitals,
                // "(ALIAS) job title" with a job title, a guest's email.
                // A guest's name has Teams' "Guest" tag 4 after it: 24 tall,
                // radius 4, NeutralBackground5-ish #EBEBEB, padding 0 6, the
                // guest icon (16, filled) and "Guest" 12 semibold #616161.
                Rectangle {
                    id: person
                    required property var modelData
                    required property int index
                    readonly property bool guest: person.modelData.guest === true || person.modelData.external === true
                    // A tag: how many people it adds (Teams' people namespace).
                    readonly property string second: person.modelData.kind === "tag"
                        ? (person.modelData.count === 1 ? qsTr("1 person will be added") : qsTr("%1 people will be added").arg(person.modelData.count || 0))
                        : person.modelData.sub || ""
                    width: suggestCol.width; height: guest ? 52 : 50; radius: 4
                    color: hover.hovered || root.highlight === index ? root.th.hc(root.th.menuHover, root.th.hcHighlight) : "transparent"
                    // A chat's merged picture; a channel's or team's team
                    // picture; a list's or group's own.
                    readonly property string kind: person.modelData.kind || (person.modelData.chat ? "chat" : "person")
                    // A tag (Teams desktop 26304 on testpc2, 2026-12-09): a 32 px
                    // circle in #C5CBFA with the tag icon (20) in #444791 (the
                    // light theme's, measured; OST uses them in every theme).
                    Rectangle {
                        id: tagCircle
                        visible: person.kind === "tag"
                        x: 12; anchors.verticalCenter: parent.verticalCenter
                        width: 32; height: 32; radius: 16
                        color: "#C5CBFA"
                        FluentIcon { anchors.centerIn: parent; size: 20; name: hover.hovered ? "tag-20-filled" : "tag-20"; color: "#444791" }
                    }
                    Avatar {
                        visible: person.kind !== "tag"
                        x: 12; anchors.verticalCenter: parent.verticalCenter; size: 32
                        name: (person.modelData.plain_name || person.modelData.name)
                        group: person.kind === "chat"
                        square: person.kind === "channel" || person.kind === "team"
                        photoId: person.kind === "chat" ? "chat:" + person.modelData.id
                            : (person.kind === "channel" || person.kind === "team") ? (person.modelData.group ? "team:" + person.modelData.group : "")
                            : person.kind === "dl" ? (person.modelData.unified ? "team:" + person.modelData.id : "")
                            : (person.modelData.id || "")
                    }
                    Text {
                        id: personName
                        x: 60; y: !person.second ? 15 : person.guest ? 8 : 6.5
                        textFormat: Text.StyledText
                        text: root.marked(person.modelData.name)
                        font.family: root.th.font; font.pixelSize: root.th.base; lineHeight: 20; lineHeightMode: Text.FixedHeight
                        color: root.th.onFill(person, root.th.textStrong)
                    }
                    Rectangle {
                        id: guestTag
                        visible: person.modelData.guest === true
                        x: personName.x + personName.implicitWidth + 4; y: 6
                        width: 12 + 16 + 2 + guestText.implicitWidth; height: 24; radius: 4
                        color: root.th.pick("#EBEBEB", "#3D3D3D", "transparent")
                        border.width: root.th.highContrast ? 1 : 0; border.color: root.th.text
                        FluentIcon { x: 6; anchors.verticalCenter: parent.verticalCenter; name: "guest-16-filled"; size: 16; color: root.th.onFill(guestTag, root.th.textSecondary) }
                        Text {
                            id: guestText
                            x: 24; anchors.verticalCenter: parent.verticalCenter
                            text: qsTr("Guest")
                            font.family: root.th.font; font.pixelSize: root.th.small; font.weight: Font.DemiBold
                            color: root.th.onFill(guestTag, root.th.textSecondary)
                        }
                    }
                    // Someone on Teams free found by their address: Teams'
                    // External tag 4 after the name, as the guest tag sits.
                    ExternalBadge {
                        visible: person.modelData.external === true && !Backends.core.personalAccount
                        x: personName.x + personName.implicitWidth + 4; y: 6
                    }
                    Text {
                        visible: person.second.length > 0
                        x: 60; y: personName.y + 21; width: person.width - 60 - 8
                        elide: Text.ElideRight
                        textFormat: Text.StyledText
                        text: root.marked(person.second)
                        font.family: root.th.font; font.pixelSize: root.th.small; lineHeight: 16; lineHeightMode: Text.FixedHeight
                        color: root.th.onFill(person, root.th.textSecondary)
                    }
                    HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.pick(person.modelData) }
                    Accessible.role: Accessible.ListItem
                    Accessible.name: person.modelData.name + (person.modelData.external === true ? " " + qsTr("External") : person.guest ? " " + qsTr("Guest") : "") + (person.second ? ", " + person.second : "")
                }
            }
        }
        }
    }
    Text {
        visible: field.activeFocus && field.text.length >= 2 && root.typedItems !== null && root.typedItems.length === 0 && !debounce.running
        x: 52.67 + 16; y: rows.height + 18
        text: qsTr("No people found")
        font.family: root.th.font; font.pixelSize: root.th.base
        color: root.th.textSecondary
    }
}
