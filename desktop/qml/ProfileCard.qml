// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls.Basic
import "profile_card.mjs" as ProfileCardJs

// Teams' profile card (the live persona card), measured on winpc
// 2026-11-10 with a colleague's card: an 840-wide sheet under the title
// bar over a dimmed window:
// - the header (padding 24): the 100 px picture with presence, the name
//   (24/32 bold) at 144.7, 42.7 and 44 x 32 actions every 52 from 144.7,
//   74.7 (Start a chat, Navigate to org chart, Start a video call, Start
//   an audio call); Close (24) at 800, 16;
// - tabs at 148.7 (44 tall; 14, the open one semibold brand): Overview,
//   Profile, Organization;
// - Overview: "Send a quick message" (739 x 32) with Send; the
//   availability box (773 wide, #E0E0E0, radius 4): "Last seen … • Free
//   at …" (14/19 semibold) and "Work hours: …" (12/16), then their local
//   time; "Contact information" (14 bold) with Email, Chat and Work phone
//   (374.3 x 54 cells in two columns: 12 #424242 label over the 14 brand
//   value, remeasured 2026-11-30) and "Show more contact information"
//   (which opens Profile); "Organization" with their manager and the
//   people reporting to them (122 x 156 tiles: a 56 px picture, the name
//   14 semibold, the job title 12 #424242) and "Show organization".
Popup {
    id: root
    // (Closed when a meeting's masking tightens: it shows a person. TASK-0642.)
    property bool keepOnMasking: false
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    /// "8:orgid:<oid>" or the object id.
    property string who: ""
    property string tab: "overview"
    signal startChat(string mri, string name)
    signal startCall(string mri, string name, bool video)
    signal quickMessage(string mri, string name, string text)
    // Only the card loaded for `who` (profile_card.mjs, review H7a).
    readonly property var card: ProfileCardJs.cardFor(backend.profileCardJson, who)
    /// Someone on Teams free (8:live:…): Teams for personal use's card
    /// (measured on teams.live.com 2026-11-28): the header's Chat, Video
    /// call, Audio call, LinkedIn and More options (Block contact, for a
    /// personal account); Overview, Contact and LinkedIn; the availability
    /// box, then "Contact information" with what they share, or "<name>'s
    /// contact details are hidden in Teams.".
    /// (A personal account sees everyone, work users too, on this card:
    /// Teams free reads them from its short profiles, not Graph.)
    readonly property bool tfl: Mri.isConsumer(who) || backend.personalAccount || !!card.tfl
    readonly property string mri: tfl ? (card.mri || who) : card.id ? Mri.work(card.id) : who
    /// What the opener already knew about `who` (TASK-0853): their name and
    /// presence (the picture they were clicked on, the hover card, an org
    /// chart row), so the card's first frame names them, with their picture
    /// and presence, while it loads; the loaded card then refines it with no
    /// placeholder between. {who, name, presence}.
    property var seed: ({})
    readonly property bool seeded: !!seed && seed.who === who
    /// The person's name: the loaded card's, else what the opener knew,
    /// else what the session knows.
    readonly property string displayName: card.displayName || (seeded ? seed.name || "" : "")
    readonly property var p: card.presence || (seeded && seed.presence ? { availability: seed.presence } : ({}))
    function seedFor(id, opener) {
        const s = opener && opener.who === id ? opener : { who: id }
        // Yourself: your own name, as your loaded card has it (your notes
        // chat's header passes "<you> (You)", which the card never shows).
        // (One lookup of the backend: qmllint's unqualified count.)
        const be = backend
        const own = String(id).toLowerCase() === String(be.userMri || "").toLowerCase() && String(be.userName || "").length > 0
        return { who: id, name: own ? be.userName : (s.name || be.knownPersonName(id)), presence: s.presence || "" }
    }
    /// Open `mri`'s card from a picture or name clicked anywhere
    /// (backend.requestProfile): what the opener knew names it at once.
    function request(mri, name, presence) { show(mri, { who: mri, name: name, presence: presence }) }
    // `who` becomes `id`, named from what's known, and its card loads.
    function load(id, opener) { seed = seedFor(id, opener); who = id; backend.loadProfileCard(id) }
    function show(id, opener) { tab = "overview"; quick.text = ""; history = [id]; historyAt = 0; load(id, opener); open() }
    // The quick messages to this person that didn't send (Main.qml's
    // QuickMessageSender, TASK-0951): each kept here until sent again or
    // deleted.
    property var quickSender: null
    // The org chart's people: Home, Back to previous profile and Next
    // profile walk this list (Teams' org chart navigation).
    property var history: []
    property int historyAt: -1
    function visit(id, opener) {
        history = history.slice(0, historyAt + 1).concat([id]); historyAt = history.length - 1
        load(id, opener)
    }
    function stepTo(i) { if (i < 0 || i >= history.length) return; historyAt = i; load(history[i], null) }
    parent: Overlay.overlay
    modal: true; focus: true
    x: (parent.width - width) / 2; y: 47.5
    width: 840; height: Math.min(618, parent.height - y - 14)
    padding: 0
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
    background: Rectangle { color: root.th.surface; radius: 4; FluentSurface { anchors.fill: parent; z: -1; depth: 64; radius: 4; color: root.th.surface } }
    Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }

    // Teams' "Last seen" time (its LPC host, `Me`): under an hour "{n} m
    // ago" / "{n} minutes ago" (the compact card's short units, the full
    // card's long ones; "minute" for 1), under a day "{n} h ago" / "{n}
    // hours ago", "Yesterday" from 24 to 48 hours, then the date; whole
    // units, rounded down; "Just now" under a minute.
    function lastSeenAgo(iso, longForm) {
        const t = Date.parse(iso || ""); if (!t) return ""
        const s = Math.floor((Date.now() - t) / 1000)
        const h = Math.floor(s / 3600), m = Math.floor((s - h * 3600) / 60)
        const ago = (n, u) => qsTr("%d %u ago", "livePersonaCard:k36g9nwlf").replace(/%d %u/i, n + " " + u)
        if (h > 48) return root.th.dateMaybeYear(t)
        if (h >= 24) return qsTr("Yesterday", "livePersonaCard:kax87tkxj")
        if (h > 0) return ago(h, longForm ? (h === 1 ? qsTr("hour", "livePersonaCard:k2blo0vph") : qsTr("hours", "livePersonaCard:k9kk9oeiq")) : qsTr("h", "livePersonaCard:k8ch74srv"))
        if (m > 0) return ago(m, longForm ? (m === 1 ? qsTr("minute", "livePersonaCard:k7ivqbc85") : qsTr("minutes", "livePersonaCard:k3juwu86a")) : qsTr("m", "livePersonaCard:k5r9cziff"))
        return qsTr("Just now", "livePersonaCard:k5ly2dogc")
    }
    // Their presence as Teams' cards word it (its host's `zt`, the rich
    // availability panel on): Away, Be right back and Offline (and out of
    // office while offline) say "Last seen {ago}" once they've been seen
    // within a year, else the status ("Out of office" for the last).
    function presenceLine(pr, longForm) {
        const a = pr.availability || ""
        const offline = !a || a === "Offline" || a === "OffWork" || a === "PresenceUnknown"
        const seen = Date.parse(pr.lastActive || "")
        if ((offline || a === "Away" || a === "BeRightBack") && seen && Date.now() - seen <= 365 * 24 * 3600 * 1000)
            return qsTr("Last seen %1").arg(lastSeenAgo(pr.lastActive, longForm))
        if (offline && pr.outOfOffice) return qsTr("Out of office")
        return Presence.label(a) || (offline ? qsTr("Offline") : a)
    }
    // When they're next free (Rust's next_availability, Loki's schedule):
    // the moment as a time when it's today, else as a date.
    function nextLine(sch) {
        const n = (sch || {}).next
        if (!n || !n.kind) return ""
        const at = n.at ? new Date(n.at) : null
        const when = !at ? "" : at.toDateString() === new Date().toDateString() ? root.th.time(at) : root.th.dateNoYear(at)
        switch (n.kind) {
        case "freeAt": return qsTr("Free at %1").arg(when)
        case "freeOn": return qsTr("Free on %1").arg(when)
        case "freeUntil": return qsTr("Free until %1").arg(when)
        case "freeAllDay": return qsTr("Free all day")
        case "outOfOffice": return qsTr("Out of office")
        case "outOfOfficeUntil": return qsTr("Out of office until %1").arg(when)
        }
        return ""
    }
    /// The availability box's first line: "{presence} • {next free}".
    function availabilityLine(pr, sch, longForm) {
        const a = presenceLine(pr, longForm), n = nextLine(sch)
        return a && n ? a + " • " + n : a || n
    }
    /// Someone whose presence Teams can't read (UPS's PresenceUnknown: a
    /// work user seen from a personal account): Teams for personal use's
    /// card says "Status unknown" with the unknown (open ring) badge.
    readonly property bool presenceUnknown: tfl && (p.availability || "") === "PresenceUnknown"
    /// A work user on a personal account's card: Teams free marks them
    /// External and says they use an account managed by an organization.
    readonly property bool workUser: tfl && backend.personalAccount && !Mri.isConsumer(mri) && mri.indexOf("8:orgid:") === 0
    readonly property string availability: presenceUnknown ? qsTr("Status unknown") : availabilityLine(p, card.schedule, true)
    readonly property string workHours: workHoursOf(card.schedule)
    function workHoursOf(sch) {
        const wh = (sch || {}).workingHours || {}
        if (!wh.startTime) return ""
        const t = s => { var [h, m] = s.split(":").map(Number); return root.th.time(new Date(2000, 0, 1, h, m)) }
        return qsTr("Work hours: %1 - %2").arg(t(wh.startTime)).arg(t(wh.endTime || "17:00"))
    }
    readonly property string localTime: localTimeOf(card.schedule)
    // Their local time and how their zone compares with yours: Loki's
    // offset when it answered (Teams' "Same time zone as you" when it's
    // yours), else Graph's zone name against yours.
    function localTimeOf(sch) {
        sch = sch || {}
        if (typeof sch.offset === "number" && typeof sch.myOffset === "number") {
            const theirs = new Date(Date.now() + (sch.offset - sch.myOffset) * 3600000)
            const zone = ((sch.workingHours || {}).timeZone || {}).name || ""
            return root.th.time(theirs) + " - " + (sch.offset === sch.myOffset ? qsTr("Same time zone as you") : zone)
        }
        const theirs = ((sch.workingHours || {}).timeZone || {}).name || ""
        if (!theirs) return ""
        return root.th.time(new Date()) + (theirs === sch.myTimeZone ? " - " + qsTr("Same time zone as you") : " - " + theirs)
    }

    contentItem: Item {
        clip: true
        // Header.
        Avatar {
            x: 24.7; y: 24.7; size: 100
            name: root.displayName
            photoId: root.mri
            presence: root.p.availability || ""
        }
        Text {
            x: 144.7; y: root.workUser ? 34 : 42.7; width: 600; elide: Text.ElideRight
            textFormat: Text.PlainText
            text: root.displayName
            font.family: root.th.font; font.pixelSize: 24; font.weight: Font.Bold; lineHeight: 32; lineHeightMode: Text.FixedHeight
            color: root.th.text
            Accessible.role: Accessible.Heading
            Accessible.name: text
        }
        // Teams free's External tag under a work user's name (10/600
        // #616161 on #F5F5F5, 16 tall; teams.live.com 2026-11-29).
        Rectangle {
            visible: root.workUser
            x: 144.7; y: 67; width: extTag.implicitWidth + 8; height: 16; radius: 2
            color: root.th.pick("#F5F5F5", "#2E2E2E", "#000000")
            border.width: root.th.highContrast ? 1 : 0; border.color: "#FFFFFF"
            Text { id: extTag; anchors.centerIn: parent; text: qsTr("External"); font.family: root.th.font; font.pixelSize: 10; font.weight: Font.DemiBold; color: root.th.textSecondary }
        }
        Row {
            x: 144.7; y: root.workUser ? 86 : 74.7; spacing: 8
            Repeater {
                model: root.tfl ? [
                    { icon: "chat-20", label: qsTr("Start a chat with %1"), act: "chat" },
                    { icon: "video-20", label: qsTr("Start a video call with %1"), act: "video" },
                    { icon: "call-20", label: qsTr("Start an audio call with %1"), act: "call" },
                    { icon: "linkedin-logo", label: qsTr("Find LinkedIn profile for %1"), act: "linkedin" }
                ].concat(backend.personalAccount ? [{ icon: "more-horizontal-20", label: qsTr("More options"), act: "more" }] : []) : [
                    { icon: "chat-20", label: qsTr("Start a chat with %1"), act: "chat" },
                    { icon: "org-20", label: qsTr("Navigate to %1's org chart"), act: "org" },
                    { icon: "video-20", label: qsTr("Start a video call with %1"), act: "video" },
                    { icon: "call-20", label: qsTr("Start an audio call with %1"), act: "call" },
                    // LinkedIn's logo (16 px, #1177B3): its people search for the name.
                    { icon: "linkedin-logo", label: qsTr("Find LinkedIn profile for %1"), act: "linkedin" }
                ]
                Rectangle {
                    id: hcFill1
                    required property var modelData
                    width: modelData.act === "more" ? 32 : 44; height: 32; radius: 4
                    color: ah.hovered || (modelData.act === "more" && tflMenu.opened) ? root.th.menuHover : "transparent"
                    FluentIcon {
                        anchors.centerIn: parent; name: hcFill1.modelData.icon
                        size: hcFill1.modelData.act === "linkedin" ? 16 : 20
                        color: root.th.onFill(hcFill1, hcFill1.modelData.act === "linkedin" ? root.th.hc("#1177B3", "#FFFF00") : ah.hovered ? root.th.brand : root.th.textStrong)
                    }
                    HoverHandler { id: ah; cursorShape: Qt.PointingHandCursor }
                    TapHandler {
                        onTapped: {
                            const n = root.displayName
                            if (hcFill1.modelData.act === "chat") { root.close(); root.startChat(root.mri, n) }
                            else if (hcFill1.modelData.act === "org") root.tab = "organization"
                            else if (hcFill1.modelData.act === "more") { tflMenu.parent = hcFill1; tflMenu.x = 0; tflMenu.y = hcFill1.height; tflMenu.open() }
                            else if (hcFill1.modelData.act === "linkedin") backend.openExternal("https://www.linkedin.com/search/results/people/?keywords=" + encodeURIComponent(n))
                            else { root.close(); root.startCall(root.mri, n, hcFill1.modelData.act === "video") }
                        }
                    }
                    ToolTip.visible: ah.hovered; ToolTip.delay: 500; ToolTip.text: modelData.label.arg(root.displayName)
                    Accessible.role: Accessible.Button
                    Accessible.name: modelData.label.arg(root.displayName)
                }
            }
        }
        Rectangle {
            id: hcFill2
            x: 800; y: 16; width: 24; height: 24; radius: 4
            color: closeHover.hovered ? root.th.menuHover : "transparent"
            FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(hcFill2, root.th.textStrong) }
            HoverHandler { id: closeHover; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.close() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Close")
        }
        // Tabs.
        Row {
            x: 20.7; y: 148.7
            Repeater {
                model: root.tfl ? [{ key: "overview", label: qsTr("Overview") }, { key: "contact", label: qsTr("Contact") }, { key: "linkedin", label: qsTr("LinkedIn") }]
                    : [{ key: "overview", label: qsTr("Overview") }, { key: "profile", label: qsTr("Profile") }, { key: "organization", label: qsTr("Organization") }, { key: "linkedin", label: qsTr("LinkedIn") }]
                Item {
                    id: tabItem
                    required property var modelData
                    readonly property bool on: root.tab === modelData.key
                    width: tabLabel.implicitWidth + 20; height: 44
                    Text { id: tabLabel; x: 10; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: tabItem.modelData.label; font.family: root.th.font; font.pixelSize: 14; font.weight: parent.on ? Font.DemiBold : Font.Normal; color: parent.on ? root.th.brand : root.th.text }
                    Rectangle { visible: parent.on; x: 10; width: tabLabel.implicitWidth; height: 3; radius: 1.5; anchors.bottom: parent.bottom; anchors.bottomMargin: 4; color: root.th.brand }
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: root.tab = tabItem.modelData.key }
                    Accessible.role: Accessible.PageTab
                    Accessible.name: modelData.label
                    Accessible.selected: on
                }
            }
        }
        Rectangle { y: 192.7; width: parent.width; height: 1; color: root.th.dividerSoft }

        Flickable {
            id: body
            y: 194; width: parent.width; height: parent.height - y
            contentHeight: (root.tfl && root.tab !== "linkedin" ? tflOverview.height : root.tab === "overview" || root.tab === "profile" ? overview.height : root.tab === "linkedin" ? linkedInTab.height : (orgChart.visible ? orgChart.y + orgChart.height : orgTab.y + orgTab.height)) + 32
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

            // ---- Overview ----
            // ---- Overview and Contact (someone on Teams free) ----
            Column {
                id: tflOverview
                objectName: "tflOverview"
                visible: root.tfl && root.tab !== "linkedin"
                x: 29.3; y: root.workUser ? 12 : 16; width: 773
                spacing: 0
                // Quick messages that didn't send (TASK-0951): a personal
                // account's and a Teams free person's card has no quick
                // message box, but a send from elsewhere (a call's Details)
                // can fail, and this card is where it's kept.
                UnsentQuickMessages { id: tflUnsent; th: root.th; sender: root.quickSender; mri: root.mri }
                Item { visible: tflUnsent.messages.length > 0; width: 1; height: 16 }
                // A work user: "<name> is using Teams with an account
                // managed by an organization. Learn more" (12), 29 above
                // the availability box.
                Text {
                    visible: root.workUser
                    x: -3; width: 773; wrapMode: Text.Wrap
                    text: qsTr("%1 is using Teams with an account managed by an organization.").arg(root.th.esc(root.displayName))
                        + " <a href=\"https://support.microsoft.com/teams/personal/chat/can-i-chat-with-people-who-use-microsoft-teams-work-or-school-in-microsoft-teams-personal\">" + qsTr("Learn more") + "</a>"
                    textFormat: Text.StyledText; linkColor: root.th.brandForeground1
                    onLinkActivated: l => backend.openExternal(l)
                    font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.text
                    HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
                }
                Item { visible: root.workUser; width: 1; height: 29 }
                Rectangle {
                    width: 773; height: tflAvail.height + 20; radius: 4
                    color: "transparent"; border.color: root.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF"); border.width: 0.67
                    Column {
                        id: tflAvail
                        y: 10; width: parent.width
                        Item {
                            width: parent.width; height: 20
                            PresenceBadge { x: 12; total: 20; presence: root.p.availability || "Offline" }
                            Text { x: 43; anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: root.availability; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text }
                        }
                        Item {
                            visible: !!root.p.note
                            width: parent.width; height: tflNote.height + 10
                            FluentIcon { x: 12; y: 8; name: "status-20"; size: 20; color: root.th.textStrong }
                            Text { id: tflNote; x: 43; y: 10; width: parent.width - 60; wrapMode: Text.Wrap; textFormat: Text.PlainText; text: root.p.note || ""; font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.text }
                        }
                    }
                }
                Item { width: 1; height: 20 }
                Heading { text: qsTr("Contact information") }
                Item { width: 1; height: 14 }
                readonly property var items: {
                    const c = root.card, out = []
                    if (c.mail) out.push({ icon: "mail-20", label: qsTr("Email"), value: c.mail, url: "mailto:" + c.mail })
                    if (c.phone) out.push({ icon: "call-20", label: qsTr("Phone"), value: c.phone, url: "tel:" + c.phone })
                    return out
                }
                Text {
                    visible: !root.card.loading && tflOverview.items.length === 0
                    textFormat: Text.PlainText
                    text: qsTr("%1's contact details are hidden in Teams.").arg(root.displayName)
                    font.family: root.th.font; font.pixelSize: 12; color: root.th.text
                }
                Flow {
                    visible: tflOverview.items.length > 0
                    width: 773; spacing: 20
                    Repeater {
                        model: tflOverview.items
                        Item {
                            id: infoRow
                            required property var modelData
                            width: 237.3; height: 36
                            FluentIcon { x: 0; y: 6; name: infoRow.modelData.icon; size: 20; color: root.th.textStrong }
                            Text { x: 35; textFormat: Text.PlainText; text: infoRow.modelData.label; font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.textStrong }
                            Text {
                                x: 35; y: 16; width: parent.width - 35; elide: Text.ElideRight
                                text: infoRow.modelData.value; textFormat: Text.PlainText
                                font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                                color: root.th.brandForeground1
                                HoverHandler { cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: backend.openExternal(infoRow.modelData.url) }
                            }
                            Accessible.role: Accessible.Button
                            Accessible.name: modelData.label + ": " + modelData.value
                        }
                    }
                }
                Item { visible: root.workUser && root.tab === "overview" && tflOverview.items.length > 0; width: 1; height: 18 }
                LinkButton {
                    visible: root.workUser && root.tab === "overview" && tflOverview.items.length > 0
                    height: 20
                    text: qsTr("Show more contact information")
                    onClicked: root.tab = "contact"
                }
            }

            // ---- Overview and Profile (measured on winpc 2026-11-30, OST
            // Test 2's card) ----
            // Both: "Send a quick message" (739.3 x 32 at 24.7, 16) with
            // Send at 768.7, the availability box (772.7 wide at 28, 64),
            // then "Contact information" (14 bold) 20 under it and 12 under
            // that the contact entries, 374.3 x 54 cells in two columns 12
            // apart: a 20 px #424242 glyph at 7, 17, the label (12 #424242)
            // at 39, 9 over the value (14/20 brand) at 39, 25, and Copy (32
            // wide) at the cell's right while it's hovered. Overview shows
            // Email, Chat and Work phone, then "Show more contact
            // information" (which opens Profile) and Organization; Profile
            // shows every entry.
            Column {
                id: overview
                objectName: "overview"
                visible: (root.tab === "overview" || root.tab === "profile") && !root.tfl
                x: 24.7; y: 16; width: 776
                spacing: 0
                Row {
                    spacing: 5
                    Rectangle {
                        width: 739.3; height: 32; radius: 4
                        color: root.th.pick("#F5F5F5", "#292929", "#000000")
                        TextInput {
                            id: quick
                            x: 12; width: parent.width - 24; anchors.verticalCenter: parent.verticalCenter
                            font.family: root.th.font; font.pixelSize: 14; color: root.th.text; clip: true
                            onAccepted: send.go()
                            Text { visible: !quick.text; text: qsTr("Send a quick message"); font: quick.font; color: root.th.textSecondary }
                            Accessible.name: qsTr("Send a quick message")
                        }
                    }
                    Rectangle {
                        id: send
                        function go() { if (!quick.text.trim()) return; root.quickMessage(root.mri, root.displayName, quick.text.trim()); quick.text = "" }
                        width: 44; height: 32; radius: 4
                        color: sendHover.hovered ? root.th.menuHover : "transparent"
                        FluentIcon { anchors.centerIn: parent; name: "send-20"; size: 20; color: root.th.onFill(send, quick.text.trim() ? root.th.brand : root.th.textStrong) }
                        HoverHandler { id: sendHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: send.go() }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("Send")
                    }
                }
                // Quick messages that didn't send (TASK-0951).
                UnsentQuickMessages { th: root.th; sender: root.quickSender; mri: root.mri }
                Item { width: 1; height: 16 }
                AvailabilityBox {
                    id: availBox
                    x: 3.3; width: 772.7
                    large: true
                    presence: root.p.availability || ""
                    line: root.availability
                    workHours: root.workHours
                    localTime: root.localTime
                    note: root.p.note || ""
                    noteHtml: root.p.noteHtml || ""
                    workLocation: root.p.workLocation || ""
                }
                Item { width: 1; height: 20 }
                Heading { x: 3.3; text: qsTr("Contact information") }
                Item { width: 1; height: 12 }
                Grid {
                    id: contactGrid
                    x: 3.3; columns: 2; columnSpacing: 12
                    readonly property var items: {
                        const c = root.card, out = []
                        if (c.mail) out.push({ icon: "mail-20", label: qsTr("Email"), value: c.mail, url: "mailto:" + c.mail })
                        const im = (c.imAddresses || [])[0] || c.userPrincipalName
                        if (im) out.push({ icon: "chat-20", label: qsTr("Chat"), value: im, chat: true })
                        if ((c.businessPhones || []).length) out.push({ icon: "call-20", label: qsTr("Work phone"), value: c.businessPhones[0], url: "tel:" + c.businessPhones[0] })
                        if (root.tab === "profile") {
                            if (c.mobilePhone) out.push({ icon: "phone-20", label: qsTr("Mobile"), value: c.mobilePhone, url: "tel:" + c.mobilePhone })
                            if (c.jobTitle) out.push({ icon: "contact-card-20", label: qsTr("Job title"), value: c.jobTitle })
                            if (c.department) out.push({ icon: "people-team-20", label: qsTr("Department"), value: c.department })
                            if (c.companyName) out.push({ icon: "building-multiple-20", label: qsTr("Company"), value: c.companyName })
                            if (c.officeLocation) out.push({ icon: "building-20", label: qsTr("Office location"), value: c.officeLocation })
                            const addr = [c.streetAddress, c.city, c.state, c.postalCode, c.country].filter(x => x).join(", ")
                            if (addr) out.push({ icon: "location-20", label: qsTr("Business address"), value: addr })
                        }
                        return out
                    }
                    Repeater {
                        model: contactGrid.items
                        Item {
                            id: cell
                            required property var modelData
                            width: 374.3; height: 54
                            readonly property bool link: !!(modelData.url || modelData.chat)
                            HoverHandler { id: cellHover }
                            Rectangle {
                                id: cellFill
                                x: 4; y: 9; width: 366.3; height: 36; radius: 4
                                color: cellTap.hovered && cell.link ? root.th.menuHover : "transparent"
                                HoverHandler { id: cellTap; cursorShape: cell.link ? Qt.PointingHandCursor : Qt.ArrowCursor }
                                TapHandler { onTapped: { if (cell.modelData.chat) { root.close(); root.startChat(root.mri, root.displayName) } else if (cell.modelData.url) backend.openExternal(cell.modelData.url) } }
                            }
                            FluentIcon { x: 7; y: 17; name: cell.modelData.icon; size: 20; color: root.th.textStrong }
                            Text { x: 39; y: 9; textFormat: Text.PlainText; text: cell.modelData.label; font.family: root.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: root.th.textStrong }
                            Text {
                                x: 39; y: 25; width: parent.width - 39 - 36; elide: Text.ElideRight
                                text: cell.modelData.value; textFormat: Text.PlainText
                                font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                                color: cell.link ? root.th.brandForeground1 : root.th.text
                            }
                            Rectangle {
                                id: copyBtn
                                visible: cellHover.hovered
                                x: parent.width - 32; width: 32; height: 54; radius: 4
                                color: copyHover.hovered ? root.th.menuHover : "transparent"
                                FluentIcon { anchors.centerIn: parent; name: "copy-20"; size: 20; color: root.th.onFill(copyBtn, root.th.textSecondary) }
                                HoverHandler { id: copyHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: backend.copyText(cell.modelData.value) }
                                Accessible.role: Accessible.Button
                                Accessible.name: qsTr("Copy %1").arg(cell.modelData.label)
                            }
                            Accessible.role: cell.link ? Accessible.Link : Accessible.StaticText
                            Accessible.name: modelData.label + ": " + modelData.value
                        }
                    }
                }
                Item { visible: root.tab === "overview"; width: 1; height: 12 }
                LinkButton { visible: root.tab === "overview"; x: 3.3; text: qsTr("Show more contact information"); onClicked: root.tab = "profile" }
                Item { visible: root.tab === "overview"; width: 1; height: 44 }
                Heading { visible: root.tab === "overview" && (orgPreview.count > 0 || !!root.card.manager); x: 3.3; text: qsTr("Organization") }
                Item { visible: root.tab === "overview"; width: 1; height: 20 }
                Text {
                    visible: root.tab === "overview" && ((root.card.reports || []).length > 0 || !!root.card.manager)
                    x: 3.3
                    textFormat: Text.PlainText
                    text: (root.card.reports || []).length ? qsTr("People reporting to %1 (%2)").arg(root.displayName).arg(root.card.reports.length) : qsTr("Reports to")
                    font.family: root.th.font; font.pixelSize: 12; color: root.th.textStrong
                }
                Item { visible: root.tab === "overview"; width: 1; height: 8 }
                Row {
                    visible: root.tab === "overview"
                    x: 3.3; spacing: 8
                    Repeater {
                        id: orgPreview
                        model: ((root.card.reports || []).length ? root.card.reports : (root.card.manager ? [root.card.manager] : [])).slice(0, 5)
                        PersonTile { required property var modelData; person: modelData }
                    }
                }
                Item { visible: root.tab === "overview" && orgPreview.count > 0; width: 1; height: 12 }
                LinkButton { visible: root.tab === "overview" && orgPreview.count > 0; x: 3.3; text: qsTr("Show organization"); onClicked: root.tab = "organization" }
            }

            // ---- Organization (measured on winpc 2026-11-13, OST Test 2) ----
            // #FAFAFA under the tabs; Home (40), Back to previous profile
            // (80) and Next profile (112): 32 px buttons 8 down, 20 px glyphs,
            // #BDBDBD while there's nowhere to go. Without a manager or
            // reports Teams says so in a #F5F5F5 bar (0.67 #E0E0E0, radius 4,
            // padding 12 16, 758.67 wide) 42 down: a 24 px glyph, then the
            // text at 48 (14/20 #424242).
            Rectangle {
                visible: root.tab === "organization"
                y: -1.3; width: body.width; height: Math.max(body.height, (orgChart.visible ? orgChart.y + orgChart.height : orgTab.y + orgTab.height) + 32) + 1.3
                color: root.th.pick("#FAFAFA", "#1F1F1F", "#000000")
            }
            Row {
                visible: root.tab === "organization"
                x: 40; y: 6.6
                component NavButton: Rectangle {
                    id: nbtn
                    property string icon
                    property string label
                    property bool can: false
                    signal go()
                    width: 32; height: 32; radius: 4
                    color: can && nbh.hovered ? root.th.menuHover : "transparent"
                    FluentIcon { anchors.centerIn: parent; size: 20; name: nbtn.icon; color: root.th.onFill(nbtn, nbtn.can ? root.th.textStrong : root.th.pick("#BDBDBD", "#5C5C5C", "#3FF23F")) }
                    HoverHandler { id: nbh; enabled: nbtn.can; cursorShape: Qt.PointingHandCursor }
                    TapHandler { enabled: nbtn.can; onTapped: nbtn.go() }
                    Accessible.role: Accessible.Button
                    Accessible.name: label
                }
                NavButton { icon: "home-20"; label: qsTr("Home"); can: root.historyAt > 0; onGo: root.stepTo(0) }
                Item { width: 8; height: 1 }
                NavButton { icon: "chevron-left-20"; label: qsTr("Back to previous profile"); can: root.historyAt > 0; onGo: root.stepTo(root.historyAt - 1) }
                NavButton { icon: "chevron-right-20"; label: qsTr("Next profile"); can: root.historyAt < root.history.length - 1; onGo: root.stepTo(root.historyAt + 1) }
            }
            // Teams' org chart (Loki OrgExplorer; measured on winpc
            // 2026-11-20, OST Test 2 with one report), in the 750.67 wide
            // area 40 in, under the navigation (42 down):
            // - the manager chain, top first, then the person in focus: a
            //   495.4 x 156.7 card 127.6 in (0.67 #E0E0E0, radius 4): the 64
            //   px picture with presence at 16.7, the name (16/22 semibold) at
            //   92.7, their job title under it; under a #F0F0F0 line (100
            //   down) "View profile" (127 x 31.3, 0.67 #D1D1D1, a 16 px
            //   contact-card glyph, 14/20 semibold) and at the right "{n}
            //   report(s)" / "{n} direct" (10/14 semibold);
            // - "People reporting to **{name}**" (14/20 #424242) centred
            //   between rules, 16 under the card; their cards 369.3 x 85.3 in
            //   two columns 56 under it (the 48 px picture at 12, the name 14
            //   semibold, job title and location at 72; a 24 px View profile
            //   glyph at the top right);
            // - "**{name}** also works with" (i), 16 under: 128.6 x 140 tiles
            //   (the 48 px picture 16.7 down, the name centred under it).
            // A person's card makes them the person in focus.
            Item {
                id: orgChart
                readonly property var org: root.card.org || null
                visible: root.tab === "organization" && !!org && !!org.focus && !!org.focus.name
                x: 40; y: 42; width: 750.67
                height: worksCol.y + worksCol.height + 24
                component OrgRule: Item {
                    id: rule
                    property string lead
                    property string bold
                    property string tail
                    property bool info: false
                    width: orgChart.width; height: 20
                    Rectangle { anchors.verticalCenter: parent.verticalCenter; x: 0; width: ruleText.x - 16; height: 1; color: root.th.divider }
                    Rectangle { anchors.verticalCenter: parent.verticalCenter; x: ruleText.x + ruleText.width + (rule.info ? 28 : 0) + 16; width: parent.width - x; height: 1; color: root.th.divider }
                    Text {
                        id: ruleText
                        x: (parent.width - width - (rule.info ? 28 : 0)) / 2
                        textFormat: Text.StyledText
                        text: root.th.esc(rule.lead) + "<b>" + root.th.esc(rule.bold) + "</b>" + root.th.esc(rule.tail)
                        font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                        color: root.th.textStrong
                    }
                    FluentIcon { visible: rule.info; x: ruleText.x + ruleText.width + 8; anchors.verticalCenter: parent.verticalCenter; size: 16; name: "info-20"; color: root.th.textStrong }
                }
                component PersonCard: Rectangle {
                    id: pc
                    property var person: ({})
                    property bool inFocus: false
                    width: 495.4; height: inFocus ? 156.7 : 84
                    radius: 4; color: root.th.surface
                    border.width: 0.67; border.color: root.th.stroke
                    Avatar { x: pc.inFocus ? 16.7 : 12.7; y: pc.inFocus ? 16.7 : 18; size: pc.inFocus ? 64 : 48; name: pc.person.name || ""; photoId: pc.person.mri || ""; presence: pc.person.availability || "" }
                    Column {
                        x: pc.inFocus ? 92.7 : 72.7; y: pc.inFocus ? 16.7 : (pc.height - height) / 2; width: parent.width - x - (pc.inFocus ? 16 : 60)
                        Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: pc.person.name || ""; font.family: root.th.font; font.pixelSize: pc.inFocus ? 16 : 14; font.weight: Font.DemiBold; lineHeight: pc.inFocus ? 22 : 20; lineHeightMode: Text.FixedHeight; color: root.th.text }
                        Text { visible: !!pc.person.jobTitle; width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: pc.person.jobTitle || ""; font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.textStrong }
                        Text { visible: !!pc.person.location; width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: pc.person.location || ""; font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.textStrong }
                    }
                    // A manager's card: their reports count with a people glyph.
                    Row {
                        visible: !pc.inFocus && (pc.person.reports || 0) > 0
                        x: 454.3; y: 45.8; spacing: 2
                        FluentIcon { size: 16; name: "people-20"; color: root.th.textStrong }
                        Text { anchors.verticalCenter: parent.verticalCenter; textFormat: Text.PlainText; text: String(pc.person.reports || 0); font.family: root.th.font; font.pixelSize: 12; color: root.th.textStrong }
                    }
                    Rectangle { visible: pc.inFocus; x: 0.67; y: 100; width: parent.width - 1.33; height: root.th.tableBorder; color: root.th.pick("#F0F0F0", "#2E2E2E", "#FFFFFF") }
                    Rectangle {
                        id: viewProfile
                        visible: pc.inFocus
                        x: 16.7; y: 112.7; width: 127.1; height: 31.3; radius: 4
                        color: vph.hovered ? root.th.menuHover : root.th.surface
                        border.width: 0.67; border.color: root.th.pick("#D1D1D1", "#666666", "#FFFFFF")
                        Row {
                            anchors.centerIn: parent; spacing: 8
                            FluentIcon { anchors.verticalCenter: parent.verticalCenter; size: 16; name: "contact-card-20"; color: root.th.onFill(viewProfile, root.th.text) }
                            Text { anchors.verticalCenter: parent.verticalCenter; text: qsTr("View profile"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(viewProfile, root.th.text) }
                        }
                        HoverHandler { id: vph; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: root.tab = "overview" }
                        Accessible.role: Accessible.Button
                        Accessible.name: qsTr("View profile")
                    }
                    Column {
                        visible: pc.inFocus && (pc.person.reports || 0) > 0
                        anchors.right: parent.right; anchors.rightMargin: 16; y: 114.3
                        Text { anchors.right: parent.right; textFormat: Text.PlainText; text: (pc.person.reports === 1 ? qsTr("1 report") : qsTr("%1 reports").arg(pc.person.reports || 0)); font.family: root.th.font; font.pixelSize: 10; font.weight: Font.DemiBold; lineHeight: 14; lineHeightMode: Text.FixedHeight; color: root.th.text }
                        Text { anchors.right: parent.right; textFormat: Text.PlainText; text: qsTr("%1 direct").arg(pc.person.directs || 0); font.family: root.th.font; font.pixelSize: 10; font.weight: Font.DemiBold; lineHeight: 14; lineHeightMode: Text.FixedHeight; color: root.th.text }
                    }
                    HoverHandler { enabled: !pc.inFocus; cursorShape: Qt.PointingHandCursor }
                    TapHandler { enabled: !pc.inFocus; onTapped: if (pc.person.mri) root.visit(pc.person.mri, { who: pc.person.mri, name: pc.person.name || "", presence: pc.person.availability || "" }) }
                    Accessible.role: Accessible.Button
                    Accessible.name: (pc.person.name || "") + (pc.person.reports ? ", " + (pc.person.reports === 1 ? qsTr("1 report") : qsTr("%1 reports").arg(pc.person.reports)) : "")
                }
                Column {
                    id: chainCol
                    width: parent.width
                    // The manager chain, top first, each linked down to the next.
                    Repeater {
                        model: orgChart.org ? orgChart.org.managers || [] : []
                        Item {
                            id: managerRow
                            required property var modelData
                            width: chainCol.width; height: 84 + 16
                            PersonCard { x: 127.6; person: managerRow.modelData }
                            Rectangle { x: chainCol.width / 2; y: 84; width: 1; height: 16; color: root.th.stroke }
                        }
                    }
                    PersonCard { x: 127.6; inFocus: true; person: orgChart.org ? orgChart.org.focus : ({}) }
                }
                Rectangle {
                    visible: reportsCol.visible
                    x: parent.width / 2; y: chainCol.height; width: 1; height: 16 + 10; color: root.th.stroke
                }
                Column {
                    id: reportsCol
                    readonly property var people: orgChart.org ? orgChart.org.directs || [] : []
                    visible: people.length > 0
                    y: chainCol.height + 16
                    width: parent.width
                    height: visible ? implicitHeight : 0
                    spacing: 32
                    // The card's "People reporting to {0}" (the name bold
                    // where the language puts it), "People reporting to you".
                    OrgRule {
                        readonly property var who: orgChart.org ? orgChart.org.focus || ({}) : ({})
                        readonly property var parts: qsTr("People reporting to %1").split("%1")
                        lead: who.isMe ? qsTr("People reporting to you") : parts[0]
                        bold: who.isMe ? "" : who.name || ""
                        tail: who.isMe ? "" : parts[1] || ""
                    }
                    Grid {
                        columns: 2; columnSpacing: 12; rowSpacing: 12
                        Repeater {
                            model: reportsCol.people
                            Rectangle {
                                id: rc
                                required property var modelData
                                width: 369.3; height: 85.3; radius: 4
                                color: rch.hovered ? root.th.menuHover : root.th.surface
                                border.width: 0.67; border.color: root.th.stroke
                                Avatar { x: 12; anchors.verticalCenter: parent.verticalCenter; size: 48; name: rc.modelData.name || ""; photoId: rc.modelData.mri || ""; presence: rc.modelData.availability || "" }
                                Column {
                                    x: 72; anchors.verticalCenter: parent.verticalCenter; width: parent.width - 72 - 44
                                    Text { width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: rc.modelData.name || ""; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.onFill(rc, root.th.text) }
                                    Text { visible: !!rc.modelData.jobTitle; width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: rc.modelData.jobTitle || ""; font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.onFill(rc, root.th.textStrong) }
                                    Text { visible: !!rc.modelData.location; width: parent.width; elide: Text.ElideRight; textFormat: Text.PlainText; text: rc.modelData.location || ""; font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.onFill(rc, root.th.textStrong) }
                                }
                                FluentIcon { x: parent.width - 12 - 20; y: 16; size: 16; name: "contact-card-20"; color: root.th.onFill(rc, root.th.textStrong) }
                                HoverHandler { id: rch; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: if (rc.modelData.mri) root.visit(rc.modelData.mri, { who: rc.modelData.mri, name: rc.modelData.name || "", presence: rc.modelData.availability || "" }) }
                                Accessible.role: Accessible.Button
                                Accessible.name: qsTr("%1, currently: %2").arg(rc.modelData.name || "").arg(Presence.label(rc.modelData.availability) || rc.modelData.availability || "")
                            }
                        }
                    }
                }
                Column {
                    id: worksCol
                    readonly property var people: orgChart.org ? orgChart.org.worksWith || [] : []
                    visible: people.length > 0
                    y: (reportsCol.visible ? reportsCol.y + reportsCol.height : chainCol.height) + 16
                    width: parent.width
                    height: visible ? implicitHeight : 0
                    spacing: 30
                    OrgRule { lead: ""; bold: orgChart.org && orgChart.org.focus.isMe ? qsTr("You") : orgChart.org ? orgChart.org.focus.name || "" : ""; tail: " " + (orgChart.org && orgChart.org.focus.isMe ? qsTr("work with") : qsTr("also works with")); info: true }
                    Flow {
                        x: 2; width: parent.width - 4; spacing: 12
                        Repeater {
                            model: worksCol.people
                            Rectangle {
                                id: wc
                                required property var modelData
                                width: 128.6; height: 140; radius: 4
                                color: wch.hovered ? root.th.menuHover : root.th.surface
                                border.width: 0.67; border.color: root.th.stroke
                                Avatar { anchors.horizontalCenter: parent.horizontalCenter; y: 16.7; size: 48; name: wc.modelData.name || ""; photoId: wc.modelData.mri || ""; presence: wc.modelData.availability || "" }
                                Text { x: 8; y: 72.7; width: parent.width - 16; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight; textFormat: Text.PlainText; text: wc.modelData.name || ""; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: root.th.onFill(wc, root.th.text) }
                                HoverHandler { id: wch; cursorShape: Qt.PointingHandCursor }
                                TapHandler { onTapped: if (wc.modelData.mri) root.visit(wc.modelData.mri, { who: wc.modelData.mri, name: wc.modelData.name || "", presence: wc.modelData.availability || "" }) }
                                Accessible.role: Accessible.Button
                                Accessible.name: qsTr("%1, currently: %2").arg(wc.modelData.name || "").arg(Presence.label(wc.modelData.availability) || wc.modelData.availability || "")
                            }
                        }
                    }
                }
            }
            Column {
                id: orgTab
                visible: root.tab === "organization" && !orgChart.visible
                readonly property bool noOrg: !root.card.loading && !root.card.manager && !(root.card.reports || []).length
                x: 40; y: 40.6; width: 758.67; spacing: 12
                Rectangle {
                    visible: orgTab.noOrg
                    width: parent.width; height: noOrgText.height + 24
                    radius: 4
                    color: root.th.pick("#F5F5F5", "#292929", "#000000")
                    border.width: 0.67; border.color: root.th.pick("#E0E0E0", "#3D3D3D", "#FFFFFF")
                    FluentIcon { x: 16; anchors.verticalCenter: parent.verticalCenter; size: 24; name: "error-circle-24"; color: root.th.textStrong }
                    Text {
                        id: noOrgText
                        x: 48; y: 12; width: parent.width - 48 - 16
                        wrapMode: Text.Wrap
                        textFormat: Text.PlainText
                        text: qsTr("We don't have the necessary details to show the organization chart for %1. Organization details are provided by your admin or human resources department.").arg(root.displayName)
                        font.family: root.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight
                        color: root.th.textStrong
                    }
                }
                Heading { visible: !!root.card.manager; text: qsTr("Reports to") }
                PersonTile { visible: !!root.card.manager; person: root.card.manager || ({}) }
                Heading { visible: !orgTab.noOrg; textFormat: Text.PlainText; text: root.displayName }
                Heading { visible: (root.card.reports || []).length > 0; textFormat: Text.PlainText; text: qsTr("People reporting to %1 (%2)").arg(root.displayName).arg((root.card.reports || []).length) }
                Flow {
                    width: parent.width; spacing: 8
                    Repeater { model: root.card.reports || []; PersonTile { required property var modelData; person: modelData } }
                }
            }

            // ---- LinkedIn (measured on winpc 2026-11-13, OST Test 2, who
            // shares no LinkedIn profile) ----
            // Centred, ~400 wide: LinkedIn's logo (64) 100 down; "Learn more
            // on LinkedIn" (24 semibold) 24 under it; the two paragraphs
            // (14, line 18.67) 24 and 16 under that, the second with its
            // "privacy setting" and "Learn more" links; "Check your own
            // settings" (a brand button, 32 tall, radius 4, 14 semibold
            // white) and "Connect your account" (14 brand) with its info
            // glyph. The links open LinkedIn's settings and Microsoft's help
            // as the card's code names them.
            Column {
                id: linkedInTab
                visible: root.tab === "linkedin"
                width: body.width
                topPadding: 98.7
                spacing: 0
                FluentIcon { anchors.horizontalCenter: parent.horizontalCenter; size: 64; name: "linkedin-logo"; color: root.th.hc("#1177B3", "#FFFF00") }
                Item { width: 1; height: 24 }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    text: qsTr("Learn more on LinkedIn")
                    font.family: root.th.font; font.pixelSize: 24; font.weight: Font.DemiBold; lineHeight: 32; lineHeightMode: Text.FixedHeight
                    color: root.th.text
                    Accessible.role: Accessible.Heading
                    Accessible.name: text
                }
                Item { width: 1; height: 24 }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: 400; wrapMode: Text.Wrap; horizontalAlignment: Text.AlignHCenter
                    textFormat: Text.PlainText
                    text: qsTr("%1 isn't sharing LinkedIn profile information here or doesn't have a LinkedIn profile.").arg(root.displayName)
                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 18.67; lineHeightMode: Text.FixedHeight
                    color: root.th.text
                }
                Item { width: 1; height: 16 }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: 360; wrapMode: Text.Wrap; horizontalAlignment: Text.AlignHCenter
                    textFormat: Text.RichText
                    readonly property string link: String(root.th.brandForeground1)
                    text: qsTr("If your contact is based in the European Economic Area or Switzerland, they may need to change the LinkedIn Digital Markets Act %1 for you and others to see their LinkedIn profile here.").arg("<a href=\"https://aka.ms/LinkedInDMAVisibility\" style=\"color:" + link + ";text-decoration:none\">" + qsTr("privacy setting") + "</a>") + " <a href=\"https://aka.ms/LinkedInPrivacyHelp\" style=\"color:" + link + ";text-decoration:none\">" + qsTr("Learn more") + "</a>"
                    font.family: root.th.font; font.pixelSize: 14; lineHeight: 18.67; lineHeightMode: Text.FixedHeight
                    color: root.th.text
                    onLinkActivated: l => backend.openExternal(l)
                    HoverHandler { cursorShape: parent.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
                }
                Item { width: 1; height: 34.7 }
                Rectangle {
                    id: hcFill3
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: settingsLabel.implicitWidth + 41.33; height: 32; radius: 4
                    color: setTap.pressed ? root.th.brandPressed : setHover.hovered ? root.th.brandHover : root.th.brandFill
                    Text { id: settingsLabel; anchors.centerIn: parent; text: qsTr("Check your own settings"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill3, "#FFFFFF") }
                    HoverHandler { id: setHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { id: setTap; onTapped: backend.openExternal("https://aka.ms/LinkedInVisibility") }
                    Accessible.role: Accessible.Button
                    Accessible.name: settingsLabel.text
                }
                Item { width: 1; height: 17.3 }
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    spacing: 4
                    Text {
                        text: qsTr("Connect your account")
                        font.family: root.th.font; font.pixelSize: 14
                        font.underline: connectHover.hovered
                        color: root.th.brandForeground1
                        HoverHandler { id: connectHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler { onTapped: backend.openExternal("https://www.linkedin.com/psettings/microsoft-accounts") }
                        Accessible.role: Accessible.Link
                        Accessible.name: text
                    }
                    FluentIcon {
                        anchors.verticalCenter: parent.verticalCenter; size: 12; name: "info-16"; color: root.th.textStrong
                        HoverHandler { id: infoHover }
                        ToolTip.visible: infoHover.hovered
                        ToolTip.text: qsTr("Securely connect your LinkedIn account to bring your professional network into Microsoft apps.")
                    }
                }
            }
        }
        Text {
            visible: !!root.card.loading || !!root.card.error
            anchors.centerIn: parent
            text: root.card.error ? qsTr("Couldn't load this profile.") : ""
            font.family: root.th.font; font.pixelSize: 14; color: root.th.textSecondary
        }
    }

    // More options (a personal account looking at someone): Report a
    // concern (someone on Teams free; Teams free offers no report for a
    // work user) and Block contact, or Unblock contact once they're
    // blocked (teams.live.com, 2026-11-29: warning and person-prohibited
    // glyphs).
    MenuPopup {
        id: tflMenu
        minRowWidth: 178
        items: (Mri.isConsumer(root.mri) ? [{ label: qsTr("Report a concern"), icon: "warning-20", k: "report" }] : [])
            .concat([{ label: root.card.blocked ? qsTr("Unblock contact") : qsTr("Block contact"), icon: "person-prohibited-20", k: "block" }])
        onPicked: i => {
            if (items[i].k === "report") { reportDialog.show(root.mri); return }
            if (root.card.blocked) { chatBackend.contactsOp("tflBlock", JSON.stringify({ mri: root.mri, on: false })); reloadSoon.restart() }
            else blockConfirm.open()
        }
    }
    ReportUserDialog { id: reportDialog }
    function reportDialogForTest() { return reportDialog }
    function moreItemsForTest() { return tflMenu.items.map(x => x.label) }
    Timer { id: reloadSoon; interval: 1500; onTriggered: if (root.opened && root.who) backend.loadProfileCard(root.who) }
    // Teams free's "Block this person?" (its contacts strings).
    ConfirmDialog {
        id: blockConfirm
        dialogWidth: 600
        title: qsTr("Block this person?")
        body: qsTr("When you block someone, they can't see your status and you won't receive any Teams communications from them. They'll still be able to see your messages in group chats.") + "\n\n" + qsTr("To delete this person, go to Settings > People > Blocked users.")
        confirmText: qsTr("Block")
        onConfirmed: { chatBackend.contactsOp("tflBlock", JSON.stringify({ mri: root.mri, on: true })); reloadSoon.restart() }
    }

    component Heading: Text {
        font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Bold
        color: root.th.text
        Accessible.role: Accessible.Heading
        Accessible.name: text
    }
    component LinkButton: Text {
        id: lb
        signal clicked()
        height: 44; verticalAlignment: Text.AlignVCenter
        font.family: root.th.font; font.pixelSize: 14
        color: lbh.hovered ? root.th.brandHover : root.th.brandForeground1
        HoverHandler { id: lbh; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: lb.clicked() }
        Accessible.role: Accessible.Button
        Accessible.name: text
    }
    component PersonTile: Rectangle {
        id: pt
        property var person
        width: 122; height: 156; radius: 4
        color: pth.hovered ? root.th.menuHover : "transparent"
        Avatar { anchors.horizontalCenter: parent.horizontalCenter; y: 12; size: 56; name: pt.person.name || ""; photoId: pt.person.mri || "" }
        Text { x: 8; y: 68; width: parent.width - 16; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight; textFormat: Text.PlainText; text: pt.person.name || ""; font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(pt, root.th.text) }
        Text { x: 8; y: 112; width: parent.width - 16; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight; textFormat: Text.PlainText; text: pt.person.jobTitle || ""; font.family: root.th.font; font.pixelSize: 12; color: root.th.onFill(pt, root.th.textStrong) }
        HoverHandler { id: pth; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: if (pt.person.mri) root.visit(pt.person.mri, { who: pt.person.mri, name: pt.person.name || "", presence: pt.person.availability || "" }) }
        Accessible.role: Accessible.Button
        Accessible.name: (pt.person.name || "") + (pt.person.jobTitle ? ", " + pt.person.jobTitle : "")
    }
}
