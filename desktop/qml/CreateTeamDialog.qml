// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import QtQuick.Controls.Basic

// Teams' Create a team dialog (measured on winpc 2026-11-09): 600 x 600,
// padding 24, radius 8. Three kinds:
// - scratch (Create team): "Create a team" (18/28 bold); "You're creating
//   a team from scratch." and the "More create team options" link at 37.3;
//   Team name * (12/16) at 71.7 over a filled 550.7 x 32 field ("Give your
//   team a name", a check at its end while the name is good); Description
//   at 142.7 over a 78 tall field ("Let people know what this team is all
//   about"); Team type at 259.7 over a 102.9 x 31.3 button (lock or globe
//   and Private / Public) that opens the team type page; First channel
//   name * with an info button (Teams' tooltip) at 334 over a field with
//   "More naming options" ··· (Set name to General); "What's a team?" (13,
//   brand) at 492; Cancel / Create (96 x 31.3) at 520. Create needs a name
//   and a first channel name.
// - template (Use this template): "Create a team" with a Close button
//   (32 x 31.3); Team name at 40, Description at 111, Team type at 228 and
//   "Customize channels >" (brand, 170.9 x 31.3) at 302.3, which opens the
//   rename page (General fixed, the others editable lines 47 apart; Cancel
//   customizing / Done).
// - clone (From another team): 'You are using "{team}" as a template for a
//   new team' with Close; Team name ("{team} [copy]"), Description,
//   Privacy (14/20) over a dropdown, "Choose what you'd like to include from
//   the original team" (21 bold), Teams' line, and the checkboxes Channels
//   and Apps (always), Tabs, Team settings (on) and Member(s) (off); only
//   Create at the bottom.
// The team type page: "What kind of team will this be?", Privacy, two
// 550.7 x 75 cards (Teams' 48 px tiles; Private "People need permission to
// join", Public "Anyone in your org can join"; the chosen one #F5F5F5) 77
// apart from 86.7, and Back at the bottom left.
// Closing a template or clone asks "Do you want to stop creating this team
// and discard it?" (No, go back / Yes, discard).
Popup {
    id: dlg
    // (No meeting's people: a new team; what is typed in it stays when a
    // meeting's masking tightens. TASK-0642.)
    property bool keepOnMasking: true
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    property string kind: "scratch"
    property string page: "form"
    property bool isPublic: false
    property bool creating: false
    /// Opened from the Create team page (Teams adds Close there and asks
    /// before discarding, as for templates).
    property bool fromPage: false
    /// The name was left empty after being visited: Teams' "Required".
    property bool nameTouched: false
    readonly property bool nameError: nameTouched && nameField.text.trim().length === 0
    // template: {id, name, locale, channels: [{id, displayName}], appIds}
    property var template: null
    property var channelNames: []
    // clone: the team {id, name, people}
    property var source: null
    property bool pickTabs: true
    property bool pickSettings: true
    property bool pickMembers: false
    signal moreOptions()
    signal created(string groupId, string threadId)
    /// "Add Channel Agent" was ticked: add it to the new team's first
    /// channel (ChannelAgentToast).
    signal addChannelAgent(string channel, string thread, string group, string team)
    /// Teams' "Add Channel Agent" (785683, measured on winpc 2026-11-20):
    /// under First channel name, unticked, for a Copilot licence when ECS
    /// offers the Channel Agent (api::project_agent::offered).
    property bool agentOffered: false
    property bool addAgent: false
    /// The first channel to add the Channel Agent to once the team is made.
    property string pendingAgent: ""
    /// The name of the team last asked for (to find it once listed).
    property string lastName: ""

    readonly property bool nameOk: nameField.text.trim().length > 0 && nameField.text.trim().length <= 256
    readonly property bool canCreate: nameOk && !creating && (kind !== "scratch" || firstField.text.trim().length > 0)

    function reset() {
        page = "form"; isPublic = false; creating = false; nameTouched = false
        nameField.text = ""; descField.text = ""; firstField.text = ""
        pickTabs = true; pickSettings = true; pickMembers = false
        addAgent = false
    }
    function startScratch(fromPage) {
        kind = "scratch"; fromPage = !!fromPage; template = null; source = null; reset(); open(); nameField.forceActiveFocus()
        Backends.chat.channelAction("channel-agent-offered", "", "", "")
    }
    function startTemplate(t) {
        kind = "template"; source = null; reset()
        template = t
        isPublic = (t.visibility || "Private") === "Public"
        channelNames = (t.channels || []).map(c => c.displayName)
        open(); nameField.forceActiveFocus()
    }
    function startClone(team) {
        kind = "clone"; template = null; reset()
        source = team
        isPublic = !!team["public"]
        nameField.text = qsTr("%1 [copy]").arg(team.name || "")
        open(); nameField.forceActiveFocus()
    }
    function tryClose() {
        if (kind === "scratch" && !fromPage) close()
        else discard.open()
    }
    function create() {
        if (!canCreate) return
        const a = { mode: kind, name: nameField.text.trim(), description: descField.text, "public": isPublic }
        if (kind === "scratch") a.firstChannel = firstField.text.trim()
        else if (kind === "template") a.template = {
            id: template.id, locale: template.locale || "en-US", appIds: template.app_ids || [],
            channels: (template.channels || []).map((c, i) => ({ id: c.id, displayName: dlg.channelNames[i] || c.displayName }))
        }
        else if (kind === "clone") { a.groupId = source.id; a.pick = { tabs: pickTabs, settings: pickSettings, members: pickMembers } }
        dlg.pendingAgent = kind === "scratch" && agentOffered && addAgent ? a.firstChannel : ""
        creating = true
        lastName = a.name
        Backends.chat.channelAction("create-team", "", "", JSON.stringify(a))
    }
    Connections {
        target: Backends.chat
        function onChannelActionResultChanged() {
            const r = JSON.parse(Backends.chat.channelActionResult || "{}")
            if (r.op === "channel-agent-offered") { dlg.agentOffered = !!(r.ok && r.data.offered); return }
            if (r.op !== "create-team" || !dlg.creating) return
            dlg.creating = false
            if (r.ok) {
                dlg.close(); dlg.created(r.data.group_id || "", r.data.thread_id || "")
                if (dlg.pendingAgent) dlg.addChannelAgent(dlg.pendingAgent, r.data.thread_id || "", r.data.group_id || "", dlg.lastName)
                dlg.pendingAgent = ""
            }
            else Backends.core.showToast(qsTr("We couldn't create your team. Please try again."), "error")
        }
    }

    parent: Overlay.overlay
    anchors.centerIn: Overlay.overlay
    modal: true; width: 600; height: 600; padding: 24
    closePolicy: Popup.CloseOnEscape
    onAboutToHide: { discard.close(); namingMenu.close() }
    background: FluentSurface { depth: 64; radius: 8; color: dlg.th.surface }
    Overlay.modal: Rectangle { color: dlg.th.pick(Qt.rgba(0, 0, 0, 0.4), Qt.rgba(0, 0, 0, 0.5)) }

    component Label: Row {
        property string text
        property bool required: false
        spacing: 4
        Text { textFormat: Text.PlainText; text: parent.text; font.family: dlg.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: dlg.th.text }
        Text { visible: parent.required; text: "*"; font.family: dlg.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: dlg.th.redForeground3 }
    }
    component Btn: Rectangle {
        id: btn
        property string text
        property bool primary: false
        signal clicked()
        width: Math.max(96, btnText.implicitWidth + 24.67); height: 31.3; radius: 4
        color: !enabled ? dlg.th.bgDisabled : primary ? (btnHover.hovered ? dlg.th.brandHover : dlg.th.brandFill) : (btnHover.hovered ? dlg.th.menuHover : dlg.th.surface)
        border.color: primary || !enabled ? "transparent" : dlg.th.stroke; border.width: 0.67
        Text { id: btnText; anchors.centerIn: parent; textFormat: Text.PlainText; text: btn.text; font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: dlg.th.onFill(btn, !btn.enabled ? dlg.th.disabled : btn.primary ? dlg.th.textOnBrand : dlg.th.text) }
        HoverHandler { id: btnHover; enabled: btn.enabled; cursorShape: Qt.PointingHandCursor }
        TapHandler { enabled: btn.enabled; onTapped: btn.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: text
    }
    component CloseButton: Rectangle {
        id: hcFill1
        signal clicked()
        x: 518.7; y: 0; width: 32; height: 31.3; radius: 4
        color: closeHover.hovered ? dlg.th.menuHover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: dlg.th.onFill(hcFill1, dlg.th.textStrong) }
        HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: parent.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Close")
    }
    component Title: Text {
        width: 510.7; wrapMode: Text.Wrap
        font.family: dlg.th.font; font.pixelSize: 18; font.weight: Font.Bold
        lineHeight: 28; lineHeightMode: Text.FixedHeight
        color: dlg.th.text
        Accessible.role: Accessible.Heading
        Accessible.name: text
    }
    component Link: Text {
        id: link
        property string url
        font.family: dlg.th.font; font.pixelSize: 13; lineHeight: 20; lineHeightMode: Text.FixedHeight
        color: dlg.th.brandForeground1
        HoverHandler { id: linkHover; cursorShape: Qt.PointingHandCursor }
        font.underline: linkHover.hovered
        TapHandler { onTapped: Backends.core.openExternal(link.url) }
        Accessible.role: Accessible.Link
        Accessible.name: text
    }

    // ---- The form ----
    Item {
        id: form
        visible: dlg.page === "form"
        anchors.fill: parent
        readonly property bool scratch: dlg.kind === "scratch"
        readonly property bool clone: dlg.kind === "clone"
        Title {
            y: 0.7
            // One line, as Teams fits it (OST Sans runs a little wider).
            wrapMode: Text.NoWrap
            fontSizeMode: Text.HorizontalFit; minimumPixelSize: 15
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: dlg.kind === "clone" ? qsTr("You are using \"%1\" as a template for a new team").arg(dlg.source ? dlg.source.name : "") : qsTr("Create a team")
        }
        CloseButton { visible: !form.scratch || dlg.fromPage; onClicked: dlg.tryClose() }
        Row {
            visible: form.scratch
            y: dlg.fromPage ? 40 : 37.3
            Text { text: qsTr("You're creating a team from scratch.") + " "; font.family: dlg.th.font; font.pixelSize: 14; color: dlg.th.text }
            Text {
                text: qsTr("More create team options")
                font.family: dlg.th.font; font.pixelSize: 14; font.underline: true
                color: dlg.th.brandForeground1
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { dlg.close(); dlg.moreOptions() } }
                Accessible.role: Accessible.Link
                Accessible.name: text
            }
        }
        // Scrolls in the clone kind (its checkboxes run past the bottom).
        Flickable {
            id: fields
            y: form.scratch ? (dlg.fromPage ? 75 : 71.7) : 40
            width: form.clone ? 536.7 : 550.7
            height: form.clone ? 520 - 8 - y : 480 - y
            contentHeight: fieldCol.height
            interactive: form.clone
            clip: form.clone
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: form.clone ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff; x: 540 }
            Item {
                id: fieldCol
                // Below the name, everything moves down while "Required" shows.
                readonly property real shift: dlg.nameError ? 18 : 0
                width: fields.width
                height: form.clone ? 500 : 420
                Label { text: qsTr("Team name"); required: true }
                Rectangle {
                    y: 20; width: parent.width; height: 32; radius: 4
                    color: dlg.th.inputFilled
                    // Teams' Required: a #D13438 outline, its error glyph and
                    // the message (12/16 #BC2F32) 2 under the field; what
                    // follows moves down 18.
                    border.color: dlg.nameError ? dlg.th.pick("#D13438", "#DC626D", "#FFFFFF") : "transparent"; border.width: 0.67
                    FluentIcon { visible: dlg.nameError; x: parent.width - 30; anchors.verticalCenter: parent.verticalCenter; name: "error-circle-20-filled"; size: 16; color: dlg.th.pick("#D13438", "#DC626D", "#FFFFFF") }
                    Text { visible: dlg.nameError; y: 34; text: qsTr("Required"); font.family: dlg.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: dlg.th.pick("#BC2F32", "#DC626D", "#FFFFFF") }
                    TextInput {
                        id: nameField
                        onActiveFocusChanged: if (!activeFocus) dlg.nameTouched = true
                        x: 12; width: parent.width - 52; anchors.verticalCenter: parent.verticalCenter
                        maximumLength: 256
                        font.family: dlg.th.font; font.pixelSize: 14; color: dlg.th.text
                        clip: true; selectByMouse: true
                        Text { visible: !nameField.text; anchors.verticalCenter: parent.verticalCenter; text: qsTr("Give your team a name"); font: nameField.font; color: dlg.th.textSecondary }
                        Accessible.role: Accessible.EditableText
                        Accessible.name: qsTr("Team name")
                    }
                    FluentIcon { visible: dlg.nameOk && !dlg.nameError; x: parent.width - 32; anchors.verticalCenter: parent.verticalCenter; name: "checkmark-circle-20"; size: 20; color: dlg.th.textSecondary }
                    Rectangle { visible: nameField.activeFocus; anchors.bottom: parent.bottom; width: parent.width; height: 2; radius: 1; color: dlg.th.brand }
                }
                Label { y: (form.scratch ? 71 : form.clone ? 66 : 71) + fieldCol.shift; text: qsTr("Description") }
                Rectangle {
                    y: (form.scratch ? 71 : form.clone ? 66 : 71) + 20 + fieldCol.shift
                    width: parent.width; height: 78; radius: 4
                    color: dlg.th.inputFilled; border.color: dlg.th.transparentStroke
                    TextEdit {
                        id: descField
                        x: 12; y: 6; width: parent.width - 24; height: parent.height - 12
                        wrapMode: TextEdit.Wrap
                        font.family: dlg.th.font; font.pixelSize: 14; color: dlg.th.text
                        clip: true; selectByMouse: true
                        Text { visible: !descField.text; text: qsTr("Let people know what this team is all about"); font: descField.font; color: dlg.th.textSecondary }
                        Accessible.role: Accessible.EditableText
                        Accessible.name: qsTr("Description")
                    }
                    Rectangle { visible: descField.activeFocus; anchors.bottom: parent.bottom; width: parent.width; height: 2; radius: 1; color: dlg.th.brand }
                }
                // Team type (scratch, template): a button to the type page.
                Label { visible: !form.clone; y: 188 + fieldCol.shift; text: qsTr("Team type") }
                Rectangle {
                    id: typeButton
                    visible: !form.clone
                    y: 216 + fieldCol.shift; width: 102.9; height: 31.3; radius: 4
                    color: typeHover.hovered ? dlg.th.menuHover : dlg.th.surface
                    border.color: dlg.th.stroke; border.width: 0.67
                    Row {
                        anchors.centerIn: parent; spacing: 6
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: dlg.isPublic ? "globe-20" : "lock-closed-20"; size: 20; color: dlg.th.onFill(typeButton, dlg.th.text) }
                        Text { anchors.verticalCenter: parent.verticalCenter; text: dlg.isPublic ? qsTr("Public") : qsTr("Private"); font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: dlg.th.onFill(typeButton, dlg.th.text) }
                    }
                    HoverHandler { id: typeHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: dlg.page = "type" }
                    ToolTip.visible: typeHover.hovered
                    ToolTip.delay: 600
                    ToolTip.text: qsTr("Select the button to change the team type and sensitivity label") + "\n" + qsTr("Your current team type is:") + " " + (dlg.isPublic ? qsTr("Public") + "\n" + qsTr("Anyone in your org can join") : qsTr("Private") + "\n" + qsTr("People need permission to join"))
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Select the button to change the team type and sensitivity label") + ". " + qsTr("Your current team type is:") + " " + (dlg.isPublic ? qsTr("Public") : qsTr("Private"))
                }
                // First channel name (scratch).
                Row {
                    visible: form.scratch
                    y: 262.3 + fieldCol.shift; spacing: 0
                    Label { anchors.verticalCenter: parent.verticalCenter; text: qsTr("First channel name"); required: true }
                    Rectangle {
                        width: 20; height: 20; radius: 4
                        color: "transparent"
                        FluentIcon { anchors.centerIn: parent; name: "info-12"; size: 12; color: dlg.th.textStrong }
                        HoverHandler { id: infoHover }
                        ToolTip.visible: infoHover.hovered
                        ToolTip.text: qsTr("We create the first channel for you. It'll have basic controls and use the team description, if you added one.")
                        Accessible.role: Accessible.Button
                        Accessible.name: "information"
                    }
                }
                Rectangle {
                    visible: form.scratch
                    y: 286.3 + fieldCol.shift; width: parent.width; height: 32; radius: 4
                    color: dlg.th.inputFilled; border.color: dlg.th.transparentStroke
                    TextInput {
                        id: firstField
                        x: 12; width: 501.3; anchors.verticalCenter: parent.verticalCenter
                        maximumLength: 50
                        font.family: dlg.th.font; font.pixelSize: 14; color: dlg.th.text
                        clip: true; selectByMouse: true
                        Accessible.role: Accessible.EditableText
                        Accessible.name: qsTr("First channel name")
                    }
                    Rectangle {
                        id: namingButton
                        x: 516; y: 4.3; width: 24; height: 23.3; radius: 4
                        color: namingHover.hovered || namingMenu.opened ? dlg.th.menuHover : "transparent"
                        FluentIcon { anchors.centerIn: parent; name: "more-horizontal-20"; size: 16; color: dlg.th.onFill(namingButton, dlg.th.textStrong) }
                        HoverHandler { id: namingHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: namingMenu.open() }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("More naming options")
                        MenuPopup {
                            id: namingMenu
                            y: parent.height + 4
                            items: [{ key: "general", label: qsTr("Set name to General") }]
                            onPicked: firstField.text = "General"
                        }
                    }
                    Rectangle { visible: firstField.activeFocus; anchors.bottom: parent.bottom; width: parent.width; height: 2; radius: 1; color: dlg.th.brand }
                }
                // Add Channel Agent (scratch, when offered): Fluent's
                // checkbox (16 px box 8.7 in, the label 14/20 at 36.7) with
                // an info button whose tooltip is Teams'; the row's middle
                // 36 under the first channel field.
                Item {
                    id: agentRow
                    visible: form.scratch && dlg.agentOffered
                    y: 338.3 + fieldCol.shift; width: parent.width; height: 32
                    Rectangle {
                        id: agentBox
                        x: 8.7; anchors.verticalCenter: parent.verticalCenter; width: 16; height: 16; radius: 2
                        color: dlg.addAgent ? dlg.th.hc(dlg.th.brand, dlg.th.hcHighlight) : "transparent"
                        border.width: dlg.addAgent ? 0 : 1
                        border.color: dlg.th.pick("#616161", "#D6D6D6", "#FFFFFF")
                        FluentIcon { visible: dlg.addAgent; anchors.centerIn: parent; name: "checkmark-12"; size: 12; color: dlg.th.onFill(agentBox, "white") }
                    }
                    Text {
                        id: agentLabel
                        x: 36.7; anchors.verticalCenter: parent.verticalCenter
                        text: qsTr("Add Channel Agent")
                        font.family: dlg.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                        color: dlg.th.text
                    }
                    MouseArea {
                        width: agentLabel.x + agentLabel.implicitWidth; height: parent.height
                        cursorShape: Qt.PointingHandCursor
                        onClicked: dlg.addAgent = !dlg.addAgent
                    }
                    Rectangle {
                        id: agentInfo
                        x: agentLabel.x + agentLabel.implicitWidth + 8; anchors.verticalCenter: parent.verticalCenter
                        width: 24; height: 24; radius: 4
                        color: agentInfoHover.hovered ? dlg.th.menuHover : "transparent"
                        FluentIcon { anchors.centerIn: parent; name: "info-16"; size: 16; color: dlg.th.onFill(agentInfo, dlg.th.textStrong) }
                        HoverHandler { id: agentInfoHover }
                        ToolTip.visible: agentInfoHover.hovered
                        ToolTip.text: qsTr("Keeps your plans on track and gets your team the answers it needs. It creates status reports, schedules meetings, and more.")
                        Accessible.role: Accessible.Button
                        Accessible.name: "information"
                    }
                    Accessible.role: Accessible.CheckBox
                    Accessible.name: qsTr("Add Channel Agent")
                    Accessible.checked: dlg.addAgent
                }
                // Customize channels > (template).
                Rectangle {
                    id: hcFill2
                    visible: dlg.kind === "template"
                    y: 262.3 + fieldCol.shift; width: 170.9; height: 31.3; radius: 4
                    color: customHover.hovered ? dlg.th.menuHover : "transparent"
                    Row {
                        anchors.centerIn: parent; spacing: 6
                        Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Customize channels"); font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: dlg.th.onFill(hcFill2, dlg.th.brand) }
                        FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "chevron-right-16"; size: 16; color: dlg.th.onFill(hcFill2, dlg.th.brand) }
                    }
                    HoverHandler { id: customHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { customRepeater.model = dlg.channelNames.slice(); dlg.page = "customize" } }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Customize channels")
                }
                // Clone: privacy and what to copy.
                Text { visible: form.clone; y: 178 + fieldCol.shift; text: qsTr("Privacy"); font.family: dlg.th.font; font.pixelSize: 14; lineHeight: 24; lineHeightMode: Text.FixedHeight; color: dlg.th.text }
                Dropdown {
                    visible: form.clone
                    y: 204.7 + fieldCol.shift; width: 536.7; height: 30
                    options: [["private", qsTr("Private") + " - " + qsTr("People need permission to join")], ["public", qsTr("Public") + " - " + qsTr("Anyone in your org can join")]]
                    label: dlg.isPublic ? qsTr("Public") + " - " + qsTr("Anyone in your org can join") : qsTr("Private") + " - " + qsTr("People need permission to join")
                    accessibleName: qsTr("Privacy")
                    onPicked: code => dlg.isPublic = code === "public"
                }
                Text {
                    visible: form.clone
                    y: 262.8 + fieldCol.shift; width: parent.width; wrapMode: Text.Wrap
                    text: qsTr("Choose what you'd like to include from the original team")
                    font.family: dlg.th.font; font.pixelSize: 21; font.weight: Font.Bold
                    lineHeight: 20; lineHeightMode: Text.FixedHeight
                    color: dlg.th.text
                }
                Text {
                    visible: form.clone
                    y: 330.2 + fieldCol.shift; width: parent.width; wrapMode: Text.Wrap
                    text: qsTr("Copy apps, settings, and channels over to your new team. Your existing team won't be changed.")
                    font.family: dlg.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                    color: dlg.th.text
                }
                Repeater {
                    model: form.clone ? [
                        { label: qsTr("Channels"), x: 0, y: 380.2, fixed: true },
                        { label: qsTr("Tabs"), x: 0, y: 412.2, key: "tabs" },
                        { label: qsTr("Team settings"), x: 0, y: 444.2, key: "settings" },
                        { label: qsTr("Apps"), x: 268.3, y: 380.2, fixed: true },
                        { label: dlg.source && (dlg.source.people || 0) === 1 ? qsTr("Member (%1 person)").arg(1) : qsTr("Members (%1 people)").arg(dlg.source ? dlg.source.people || 0 : 0), x: 268.3, y: 412.2, key: "members" }
                    ] : []
                    Item {
                        id: cb
                        required property var modelData
                        readonly property bool on: modelData.fixed || (modelData.key === "tabs" ? dlg.pickTabs : modelData.key === "settings" ? dlg.pickSettings : dlg.pickMembers)
                        x: modelData.x; y: modelData.y + fieldCol.shift; width: 32 + cbText.implicitWidth + 12; height: 36
                        Rectangle {
                            id: hcFill3
                            x: 8; y: 10; width: 16; height: 16; radius: 2
                            color: cb.on && !cb.modelData.fixed ? dlg.th.brand : "transparent"
                            border.color: cb.modelData.fixed ? dlg.th.disabled : cb.on ? dlg.th.brand : dlg.th.textSecondary; border.width: 0.67
                            FluentIcon { visible: cb.on; anchors.centerIn: parent; size: 12; name: "checkmark-12"; color: dlg.th.onFill(hcFill3, cb.modelData.fixed ? dlg.th.disabled : "white") }
                        }
                        Text { id: cbText; x: 36; y: 8; textFormat: Text.PlainText; text: cb.modelData.label; font.family: dlg.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: cb.modelData.fixed ? dlg.th.disabled : dlg.th.text }
                        HoverHandler { enabled: !cb.modelData.fixed; cursorShape: Qt.PointingHandCursor }
                        TapHandler {
                            enabled: !cb.modelData.fixed
                            onTapped: {
                                if (cb.modelData.key === "tabs") dlg.pickTabs = !dlg.pickTabs
                                else if (cb.modelData.key === "settings") dlg.pickSettings = !dlg.pickSettings
                                else dlg.pickMembers = !dlg.pickMembers
                            }
                        }
                        Accessible.role: Accessible.CheckBox
                        Accessible.checked: cb.on
                        Accessible.name: cb.modelData.label
                    }
                }
            }
        }
        Link { visible: !form.clone; y: 492; text: qsTr("What's a team?"); url: "https://go.microsoft.com/fwlink/?linkid=2275168" }
        Row {
            anchors.right: parent.right; y: 520
            anchors.rightMargin: form.clone ? 10 : 0
            spacing: 8
            Btn { visible: !form.clone; text: qsTr("Cancel"); onClicked: dlg.tryClose() }
            Btn { text: qsTr("Create"); primary: true; enabled: dlg.canCreate; onClicked: dlg.create() }
        }
    }

    // ---- The team type page ----
    Item {
        visible: dlg.page === "type"
        anchors.fill: parent
        Title { y: 0.7; text: qsTr("What kind of team will this be?") }
        Text { y: 36.7; text: qsTr("Privacy"); font.family: dlg.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: dlg.th.text }
        Repeater {
            model: [[false, qsTr("Private"), qsTr("People need permission to join"), "team-type-private.svg"], [true, qsTr("Public"), qsTr("Anyone in your org can join"), "team-type-public.svg"]]
            Rectangle {
                id: card
                required property var modelData
                required property int index
                readonly property bool chosen: dlg.isPublic === modelData[0]
                y: 62.7 + index * 77; width: 550.7; height: 75; radius: 4
                color: chosen || cardHover.hovered ? dlg.th.pick("#F5F5F5", "#2E2E2E", "#1AEBFF") : dlg.th.surface
                border.color: dlg.th.stroke; border.width: 0.67
                Image { x: 12.7; y: 12.7; width: 48; height: 48; source: "../assets/illustrations/" + card.modelData[3]; sourceSize: Qt.size(96, 96) }
                Text { x: 72.7; y: 18.1; textFormat: Text.PlainText; text: card.modelData[1]; font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.Bold; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: dlg.th.onFill(card, dlg.th.text) }
                Text { x: 72.7; y: 39.1; textFormat: Text.PlainText; text: card.modelData[2]; font.family: dlg.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: dlg.th.onFill(card, dlg.th.text) }
                HoverHandler { id: cardHover; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: { dlg.isPublic = card.modelData[0]; dlg.page = "form" } }
                Accessible.role: Accessible.Button
                Accessible.name: card.modelData[1] + ", " + card.modelData[2]
                Accessible.checked: chosen
            }
        }
        Rectangle {
            id: hcFill4
            y: 520; width: 96; height: 31.3; radius: 4
            color: backHover.hovered ? dlg.th.menuHover : "transparent"
            Row {
                anchors.centerIn: parent; spacing: 6
                FluentIcon { anchors.verticalCenter: parent.verticalCenter; name: "chevron-left-20"; size: 20; color: dlg.th.onFill(hcFill4, dlg.th.textStrong) }
                Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("Back"); font.family: dlg.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: dlg.th.onFill(hcFill4, dlg.th.textStrong) }
            }
            HoverHandler { id: backHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: dlg.page = "form" }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Back")
        }
    }

    // ---- Customize channels (template) ----
    Item {
        visible: dlg.page === "customize"
        anchors.fill: parent
        Title { y: 0.7; text: qsTr("Customize channels") }
        CloseButton { onClicked: dlg.tryClose() }
        Text { y: 40; text: qsTr("Rename a channel to customize it for your team."); font.family: dlg.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: dlg.th.text }
        Repeater {
            id: customRepeater
            model: []
            Item {
                id: chRow
                required property var modelData
                required property int index
                readonly property bool general: index === 0 && (dlg.template && dlg.template.channels && dlg.template.channels[0] && dlg.template.channels[0].id === "General")
                y: 80 + index * 47; width: 550.7; height: 31.3
                TextInput {
                    id: chInput
                    x: 12; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter
                    text: chRow.modelData
                    readOnly: chRow.general
                    font.family: dlg.th.font; font.pixelSize: 14
                    color: chRow.general ? dlg.th.disabled : dlg.th.text
                    clip: true; selectByMouse: true
                    onTextEdited: { const n = customRepeater.model.slice(); n[chRow.index] = text; customRepeater.model = n; chInput.forceActiveFocus(); chInput.cursorPosition = text.length }
                    Accessible.role: Accessible.EditableText
                    Accessible.name: chRow.modelData
                }
                Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: chInput.activeFocus ? 2 : dlg.th.tableBorder; color: chInput.activeFocus ? dlg.th.brand : chRow.general ? dlg.th.divider : dlg.th.textSecondary }
            }
        }
        Row {
            anchors.right: parent.right; y: 520; spacing: 8
            Btn { text: qsTr("Cancel customizing"); width: 148; onClicked: dlg.page = "form" }
            Btn { text: qsTr("Done"); primary: true; enabled: true; onClicked: { dlg.channelNames = customRepeater.model.slice(); dlg.page = "form" } }
        }
    }

    // Teams' discard question (400 x 154).
    Popup {
        id: discard
        parent: Overlay.overlay
        anchors.centerIn: Overlay.overlay
        modal: true; width: 400; padding: 24
        height: 154
        closePolicy: Popup.CloseOnEscape
        background: FluentSurface { depth: 64; radius: 8; color: dlg.th.surface }
        Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.2) }
        Text {
            y: 0.7; width: 350.7; wrapMode: Text.Wrap
            text: qsTr("Do you want to stop creating this team and discard it?")
            font.family: dlg.th.font; font.pixelSize: 18; font.weight: Font.Bold
            lineHeight: 28; lineHeightMode: Text.FixedHeight
            color: dlg.th.text
        }
        Row {
            anchors.right: parent.right; y: 74; spacing: 8
            Btn { text: qsTr("No, go back"); width: 101.8; onClicked: discard.close() }
            Btn { text: qsTr("Yes, discard"); primary: true; width: 98.4; onClicked: { discard.close(); dlg.close() } }
        }
    }

    // Test hooks.
    function setNameForTest(n) { nameField.text = n }
    function setFirstChannelForTest(n) { firstField.text = n }
    function setAgentForTest(on) { addAgent = !!on; return { offered: agentOffered, checked: addAgent, visible: agentRow.visible } }
    function openNamingForTest() { namingMenu.open() }
    function customizeForTest() { customRepeater.model = dlg.channelNames.slice(); dlg.page = "customize" }
    function discardForTest() { discard.open() }
    function bodyForTest() {
        return { mode: kind, name: nameField.text.trim(), description: descField.text, "public": isPublic, firstChannel: firstField.text.trim(), channels: channelNames, pick: { tabs: pickTabs, settings: pickSettings, members: pickMembers } }
    }
}
