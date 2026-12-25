// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Window
import com.ost.desktop

// Teams' Meeting options dialog (Controls ▸ View more options; calling
// meeting options form), measured on winpc 2026-11-10 (CSS px):
// - 780.7 x 538.7, white, radius 8, padding 0 24; "Meeting options"
//   20/600 at 24, 24; Close (20.8) 24 in from the right, 28.9 down;
// - a vertical tab list at 24, 78.5 (215 wide): 28 px tabs every 32,
//   padding 4 8, the icon (20, filled when chosen) at 8 and the label at 34
//   (14, 600 when chosen), a 3 px brand bar at the chosen tab's left;
// - the sections scroll at 244, 78.5 (512.7 x 413.8), one after another:
//   the section's icon (20) and title (16/700, line 22), its fields 48.5
//   under it, sections 57 apart with a divider; a field: its label 14/600
//   #616161, the description 12/16 #616161 (450.7 wide beside a switch,
//   498.7 otherwise), then its dropdown (497.3 x 30, 8.7 under) or the
//   switch (40 x 20) on the label's row at the right; fields 21.7 apart;
// - Apply (71 x 31.3) at the bottom right, 24 in; disabled until
//   something changes. Apply saves every option (Teams' POST of all of
//   them) and the dialog stays open.
// The labels and value names are Teams' (read from the live dialog).
Popup {
    id: root
    // (No meeting's people: the meeting's options, the organizer's (an organizer's masking never tightens); what is typed in it stays when a
    // meeting's masking tightens. TASK-0642.)
    property bool keepOnMasking: true
    /// The window's theme, typed (one context lookup for the whole file).
    readonly property Theme th: theme
    parent: Overlay.overlay
    modal: true; focus: true
    padding: 0
    width: 780.7; height: 538.7
    anchors.centerIn: Overlay.overlay
    // Escape and Close ask first when something's changed (tryClose).
    closePolicy: Popup.NoAutoClose
    background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
    Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.4) }

    /// The meeting's options as the API lists them ({name: option}).
    property var options: ({})
    /// For the people pickers: {invitees: [{mri, upn, objectId, tenantId}],
    /// people: {mri: name}, organizer: {mri, objectId, upn, tenantId},
    /// tenantId}.
    property var people: ({})
    /// Teams' dialog strings from the same reply (translations), in the
    /// app language (asked with Accept-Language). Teams' dialog shows them
    /// as they are: a section's title `meetingsOptions_<SECTION>`, an
    /// option's label `meetingsOptions_<option>`, its description
    /// `…_<option>_Info`, a value's name `…_<option>_<value>`. OST's own
    /// text below is only for a key the reply lacks (marked
    /// "reply:meetingsOptions" where Teams has it nowhere else).
    readonly property var strings: people.translations || ({})
    function fromReply(key, fallback) { return strings["meetingsOptions_" + key] || fallback }
    // (A List can name its values itself: AppliedMeetingTheme's valuesMap,
    // a theme's id to its name.)
    function valueName(option, v) { return fromReply(option + "_" + v, (labels[option] || {})[v] || ((options[option] || {}).valuesMap || {})[v] || String(v)) }
    /// What's been changed and not applied yet ({name: value}).
    property var changes: ({})
    signal apply(var changes)
    /// Teams for personal use's Upgrade (the banner and the premium marks).
    signal upgrade()
    /// A personal account's dialog (Teams for personal use, teams.live.com
    /// 2026-11-29): only the sections it has options in, its Participation
    /// in Teams free's order (Meeting chat, mic, camera, reactions), and,
    /// while some option needs Microsoft 365 (`isPremium`), the "Unlock all
    /// meeting options" banner over the sections and a diamond after each
    /// such option's label; those options are disabled (`isDisabled`).
    readonly property bool freePlan: Backends.core.personalAccount
    /// A link from the dialog's notes and alerts, in the system browser.
    function openLink(url) { Backends.core.openExternal(url) }
    readonly property bool premiumBanner: freePlan && Object.keys(options).some(k => !!options[k].isPremium && !!options[k].isDisabled)
    onAboutToShow: changes = ({})
    function isPeople(o) { return !!o && (o.type === "PeopleSelection" || o.type === "PresenterSelection") }
    function value(n) {
        if (changes[n] !== undefined) return changes[n]
        const o = options[n]
        return !o ? undefined : isPeople(o) ? (o.selectedPeople || []) : o.currentValue
    }
    function change(n, v) {
        const c = Object.assign({}, changes)
        const o = options[n]
        const same = isPeople(o)
            ? (o.selectedPeople || []).map(p => p.mri).join() === v.map(p => p.mri).join()
            : !!o && o.currentValue === v
        if (same) delete c[n]; else c[n] = v
        changes = c
        // Turning on an option that locks others sets them as Teams does.
        if (v === true) Object.keys(lockRules).forEach(k => lockRules[k].forEach(r => {
            if (r[0] === n && r[1] !== undefined && options[k] && value(k) !== r[1]) change(k, r[1])
        }))
    }
    function tryClose() { if (dirty) unsaved.open(); else close() }
    // Teams' pickers (PeopleSelection `Xn`, PeoplePicker `da`): the
    // meeting's invitees; co-organizers also those picked and never the
    // organizer, nor anyone from another org; specific producers also the
    // organizer; nobody already picked in the same section.
    function samePerson(a, b) {
        const eq = (x, y) => !!x && !!y && String(x).toLowerCase() === String(y).toLowerCase()
        return eq(a.objectId, b.objectId) || eq(a.mri, b.mri) || eq(a.upn, b.upn)
    }
    function candidates(n) {
        const org = people.organizer
        let list = (people.invitees || []).filter(p => p.mri && p.upn && p.objectId)
        const add = p => { if (!list.some(x => samePerson(x, p))) list.push(p) }
        if (n === "CoOrganizers") {
            value(n).forEach(add)
            if (org) list = list.filter(p => !samePerson(p, org))
            list = list.filter(p => !p.tenantId || !people.tenantId || p.tenantId === people.tenantId)
        }
        if (n === "SpecifiedProducers" && org && org.upn) add(org)
        const cat = options[n] ? options[n].category : ""
        const taken = Object.keys(options).filter(k => k !== n && isPeople(options[k]) && options[k].category === cat)
            .reduce((all, k) => all.concat(value(k).map(p => p.mri)), [])
        return list.filter(p => taken.indexOf(p.mri) < 0)
    }
    // A picker that must name someone: specific presenters or producers
    // while "Specific people" is chosen (Teams' isValid).
    function invalid(n) {
        if (n === "SpecifiedPresenters") return value("PresenterOption") === "SpecifiedPeople" && value(n).length === 0
        if (n === "SpecifiedProducers") return value("ProducerOption") === "SpecifiedPeople" && value(n).length === 0
        return false
    }
    // Teams' planning-group note over Who can present: shown once there
    // are co-organizers, or only some people present.
    readonly property bool planningNote: (value("CoOrganizers") || []).length > 0
        || ["SpecifiedPeople", "OrganizerOnly"].indexOf(value("PresenterOption")) >= 0
    // Apply checks the pickers first, as Teams does: an empty required
    // one is shown instead of saving.
    function tryApply() {
        for (let i = 0; i < sections.length; i++) {
            if (sections[i].fields.some(f => f.kind === "people" && shown(f) && invalid(f.name))) { scrollTo(i); return }
        }
        const out = {}
        Object.keys(changes).forEach(k => {
            out[k] = isPeople(options[k]) ? changes[k].map(p => ({ mri: p.mri, upn: p.upn, objectId: p.objectId, tenantId: p.tenantId })) : changes[k]
        })
        apply(out)
        changes = ({})
    }
    // Escape closes an open picker list first, then the dialog.
    Shortcut {
        sequence: "Escape"
        enabled: root.opened && !unsaved.opened
        onActivated: {
            const f = root.contentItem.Window.activeFocusItem
            if (f && typeof f.closeDropForEscape === "function" && f.closeDropForEscape()) return
            root.tryClose()
        }
    }
    readonly property bool dirty: Object.keys(changes).length > 0

    // Teams' value names per option.
    readonly property var labels: ({
        AutoAdmittedUsers: { Everyone: qsTr("Everyone"), EveryoneInSameAndFederatedCompany: qsTr("People in my org, trusted orgs, and guests"), EveryoneInCompany: qsTr("People in my org and guests"), EveryoneInCompanyExcludingGuests: qsTr("People in my org"), InvitedUsers: qsTr("People who were invited"), OrganizerOnly: qsTr("Only organizers and co-organizers") },
        UsersCanAdmitFromLobby: { OrganizersAndPresentersOnly: qsTr("Organizers, co-organizers, and presenters"), OrganizerAndCoOrganizersOnly: qsTr("Organizers and co-organizers") },
        AllowedUsersForMeetingDetails: { UsersAllowedToByPassTheLobby: qsTr("Users allowed to bypass the lobby", "reply:meetingsOptions"), Everyone: qsTr("Everyone") },
        PresenterOption: { Everyone: qsTr("Everyone"), EveryoneInCompany: qsTr("People in my org and guests"), SpecifiedPeople: qsTr("Specific people"), OrganizerOnly: qsTr("Only organizers and co-organizers") },
        ManagedMode: { Default: qsTr("Off"), HostMode: qsTr("On", "calling:kar4y63pl"), AdvancedHostMode: qsTr("On with preview") },
        ProducerOption: { OrganizerAndCoOrganizersOnly: qsTr("Organizer and co-organizers", "reply:meetingsOptions"), OrganizersAndPresentersOnly: qsTr("Organizer, co-organizers, and presenters", "reply:meetingsOptions"), SpecifiedPeople: qsTr("Specific people") },
        AllowMeetingChat: { Enabled: qsTr("On", "calling:kar4y63pl"), Disabled: qsTr("Off"), InMeeting: qsTr("In meeting only") },
        WhoCanStartAnnotations: { ActiveSharer: qsTr("Active sharer", "reply:meetingsOptions"), Everyone: qsTr("Everyone") },
        AutoRecordAndTranscribeMode: { AutoRecordingAndTranscription: qsTr("Record and transcribe"), AutoTranscriptionOnly: qsTr("Transcribe only", "reply:meetingsOptions"), Off: qsTr("Off") },
        WhoCanManageQna: { OrganizersAndCoorganizers: qsTr("Only organizers and co-organizers"), OrganizersAndPresenters: qsTr("Organizers, co-organizers, and presenters") },
        RecorderOption: { OrganizersAndPresentersOnly: qsTr("Organizers, co-organizers, and presenters"), OrganizerAndCoOrganizersOnly: qsTr("Organizers and co-organizers") },
        WhoCanAccessTranscriptAndRecording: { Default: qsTr("Everyone") },
        CopilotMode: { EnabledWithTranscript: qsTr("During and after the meeting", "reply:meetingsOptions"), Enabled: qsTr("Only during the meeting", "reply:meetingsOptions"), Disabled: qsTr("Off") },
        WatermarkForScreenSharingPattern: { tiled: qsTr("Repeated", "reply:meetingsOptions"), single: qsTr("Single", "reply:meetingsOptions") },
        WatermarkForCameraVideoPattern: { tiled: qsTr("Repeated", "reply:meetingsOptions"), single: qsTr("Single", "reply:meetingsOptions") }
    })
    // The sections and their fields, in Teams' order. kind: "list",
    // "switch", "people", "audio"/"video" (AttendeeRestrictions' bits).
    readonly property var sections: (freePlan ? freeSections : baseSections).filter(sec => sec.fields.some(f => !!options[f.name])).map(sec => Object.assign({}, sec, {
        // (The reply names a section meetingsOptions_Categories_<KEY>; Teams
        // 26334, read 2026-12-20.)
        title: fromReply("Categories_" + sec.key, fromReply(sec.key, sec.title)),
        fields: sec.fields.map(f => Object.assign({}, f, {
            label: f.label && f.kind !== "audio" && f.kind !== "video" ? fromReply(f.name, f.label) : f.label,
            desc: f.desc && f.kind !== "audio" && f.kind !== "video" ? fromReply(f.name + "_Info", f.desc) : f.desc
        }))
    }))
    readonly property var baseSections: [
        { key: "MEETING_ACCESS", title: qsTr("Meeting access", "reply:meetingsOptions"), icon: "mo-access", fields: [
            { name: "AutoAdmittedUsers", kind: "list", label: qsTr("Who can bypass the lobby?"), desc: qsTr("Even if Everyone is selected, your org policy may require certain participants wait in the lobby until a member of your org or a trusted org joins. This could include people joining without an account, people from untrusted orgs, and people dialing in.", "reply:meetingsOptions") },
            { name: "AllowPstnUsersToBypassLobby", kind: "switch", label: qsTr("People dialing in can bypass the lobby") },
            { name: "UsersCanAdmitFromLobby", kind: "list", label: qsTr("Who can admit from the lobby") },
            { name: "AllowedUsersForMeetingDetails", kind: "list", label: qsTr("Show meeting info on join screen"), desc: qsTr("Display details about the meeting like title and start time, number of others joined, and presence of the organizer.", "reply:meetingsOptions") },
            // (Teams 26334 shows it here when the reply carries it, s45.)
            { name: "DisableLobby", kind: "switch", label: qsTr("Reject anyone who can't bypass the lobby", "reply:meetingsOptions") },
            { name: "EntryExitAnnouncementsEnabled", kind: "switch", label: qsTr("Announce when people dialing in join or leave") },
            { name: "AllowAnonymousUsersToJoinMeeting", kind: "switch", label: qsTr("Require unverified participants to verify their info before joining", "reply:meetingsOptions"), desc: qsTr("When this is on, unverified participants will need to sign in or verify their emails with a code before joining the meeting. Your license and admin policy also determine how they’ll join.", "reply:meetingsOptions") }] },
        // Teams Premium's protection (Teams 26334's form: the section after
        // Meeting access, the Security lock icon; its rows in the reply's
        // order, s44 2026-12-20). A Meet now carries only the first.
        { key: "ADVANCED_PROTECTION", title: qsTr("Advanced protection", "reply:meetingsOptions"), icon: "lock-closed-20", fields: [
            { name: "IsCopyRestrictionEnforced", kind: "switch", label: qsTr("Restrict copying or forwarding of meeting content", "reply:meetingsOptions"), desc: qsTr("Copying or sharing meeting chat messages, live captions, live transcripts, and AI-generated content will be disabled. This also restricts forwarding and sharing messages to Outlook.", "reply:meetingsOptions") },
            { name: "MeetingEndToEndEncryption", kind: "switch", label: qsTr("End-to-end encryption", "reply:meetingsOptions") },
            { name: "WatermarkVbssEnabled", kind: "switch", label: qsTr("Apply a watermark to shared content", "reply:meetingsOptions") },
            { name: "WatermarkForScreenSharingPattern", kind: "pattern", label: qsTr("Pattern", "reply:meetingsOptions"), showWhen: ["WatermarkVbssEnabled", true] },
            { name: "WatermarkForScreenSharingOpacity", kind: "range", label: qsTr("Transparency level", "reply:meetingsOptions"), showWhen: ["WatermarkVbssEnabled", true] },
            { name: "WatermarkVideoEnabled", kind: "switch", label: qsTr("Apply a watermark to everyone's video feed", "reply:meetingsOptions") },
            { name: "WatermarkForCameraVideoPattern", kind: "pattern", label: qsTr("Pattern", "reply:meetingsOptions"), showWhen: ["WatermarkVideoEnabled", true] },
            { name: "WatermarkForCameraVideoOpacity", kind: "range", label: qsTr("Transparency level", "reply:meetingsOptions"), showWhen: ["WatermarkVideoEnabled", true] },
            { name: "PreventScreenCapture", kind: "switch", label: qsTr("Prevent screen captures", "reply:meetingsOptions") },
            { name: "DetectSensitiveContentDuringScreenSharing", kind: "switch", label: qsTr("Detect sensitive content during screen sharing", "reply:meetingsOptions"), desc: qsTr("Organizers and presenters will get a notification when someone is sharing content that contains personal or other sensitive info. One notification will be sent for each piece of sensitive data.", "reply:meetingsOptions") }] },
        { key: "ROLES", title: qsTr("Roles"), icon: "mo-roles", fields: [
            { name: "CoOrganizers", kind: "people", label: qsTr("Choose co-organizers:", "reply:meetingsOptions"), desc: qsTr("In Teams meeting, co-organizer has the same capabilities as the organizer.", "reply:meetingsOptions") },
            { name: "PresenterOption", kind: "list", label: qsTr("Who can present") },
            { name: "SpecifiedPresenters", kind: "people", label: "", showWhen: ["PresenterOption", "SpecifiedPeople"] },
            { name: "Interpretation", kind: "switch", label: qsTr("Enable language interpretation"), desc: qsTr("Add interpreters who can interpret one language into another in real-time. To assign interpreters, send the meeting invite then refresh this page and choose them.", "reply:meetingsOptions") }] },
        { key: "PRODUCTION_TOOLS", title: qsTr("Production tools"), icon: "mo-production", fields: [
            { name: "ProducerOption", kind: "list", label: qsTr("Who has control of production tools"), desc: qsTr("To give people in the meeting control over what is shown on screen for attendees, add them as co-organizers or presenters.", "reply:meetingsOptions") },
            { name: "SpecifiedProducers", kind: "people", label: "", showWhen: ["ProducerOption", "SpecifiedPeople"] },
            { name: "ManagedMode", kind: "radio", label: qsTr("Manage what attendees see"), desc: qsTr("Choose if you'd like organizers and presenters to manage the content and people attendees see on their screens. Only people you've selected in the setting above can manage the screen.", "reply:meetingsOptions") },
            { name: "StagingRoomEnabled", kind: "switch", label: qsTr("Enable green room"), desc: qsTr("Lets organizers and presenters check their audio, video, and content sharing before attendees are admitted. To use this feature, make someone a presenter and turn it on before the meeting starts.") },
            // Teams Premium's meeting theme (its reply puts both here; the
            // theme's row only while the theme is on: its predicate).
            { name: "EnableMeetingBranding", kind: "switch", label: qsTr("Meeting Theme", "reply:meetingsOptions"), desc: qsTr("Adds logos, company color schemes, and other branded visuals on meeting screens and surfaces.", "reply:meetingsOptions") },
            { name: "AppliedMeetingTheme", kind: "list", label: qsTr("Applied meeting theme", "reply:meetingsOptions") }] },
        { key: "PARTICIPATION", title: qsTr("Participation"), icon: "mo-participation", fields: [
            { name: "AttendeeRestrictions", kind: "audio", label: qsTr("Allow mic for attendees"), desc: qsTr("Turn this off to prevent attendees from unmuting. You can allow them to unmute individually as needed.", "reply:meetingsOptions") },
            { name: "AttendeeRestrictions", kind: "video", label: qsTr("Allow camera for attendees"), desc: qsTr("Turn this off to prevent attendees from sharing video. You can allow them to share video individually as needed.", "reply:meetingsOptions") },
            { name: "AllowMeetingChat", kind: "list", label: qsTr("Meeting chat") },
            { name: "YammerQNAEnabled", kind: "switch", label: qsTr("Q&A"), desc: qsTr("Organizers can customize Q&A to allow anonymous posts, review questions before publishing, and more.") },
            { name: "WhoCanManageQna", kind: "list", label: qsTr("Who can manage Q&A") },
            { name: "AllowTeamsMeetingReactions", kind: "switch", label: qsTr("Allow reactions") },
            { name: "AttendanceReportEnabled", kind: "switch", label: qsTr("Allow attendance report") },
            { name: "WhoCanStartAnnotations", kind: "list", label: qsTr("Who can start annotations?", "reply:meetingsOptions") }] },
        { key: "RECORDING_AND_TRANSCRIPTION", title: qsTr("Recording & transcription", "reply:meetingsOptions"), icon: "mo-recording", fields: [
            { name: "AutoRecordAndTranscribeMode", kind: "list", label: qsTr("Record and transcribe automatically"), desc: qsTr("Recording and transcription will start automatically when the meeting begins. Your license and admin policy also determine how they turn on.", "reply:meetingsOptions") },
            { name: "MeetingSpokenLanguage", kind: "list", label: qsTr("Spoken language in this meeting"), desc: qsTr("Language that everyone is speaking in this meeting. This setting affects recording, transcription, captions, and Copilot.", "reply:meetingsOptions") },
            { name: "RecorderOption", kind: "list", label: qsTr("Who can record and transcribe"), desc: qsTr("Your meeting role, your org’s license, and admin policy also determine who can record and transcribe.", "reply:meetingsOptions") },
            { name: "EnableMultiLingualMeeting", kind: "switch", label: qsTr("Enable multilingual speech recognition"), desc: qsTr("This allows everyone to be understood in their spoken languages. This also affects recording, transcription, captions, and Copilot.", "reply:meetingsOptions") },
            { name: "WhoCanAccessTranscriptAndRecording", kind: "list", label: qsTr("Who has access to the recording or transcript"), desc: qsTr("Copilot and recap access might be affected by this option.", "reply:meetingsOptions") }] },
        { key: "COPILOT", title: qsTr("Copilot and other AI", "reply:meetingsOptions"), icon: "mo-copilot", fields: [
            { name: "CopilotMode", kind: "list", label: qsTr("Allow Copilot") },
            { name: "IsRecapEnabled", kind: "switch", label: qsTr("Start Intelligent Recap when Copilot is turned on"), desc: qsTr("Turn this off if you don’t want a recap with AI-generated content.", "reply:meetingsOptions") }] },
        { key: "ACCESSIBILITY", title: qsTr("Accessibility"), icon: "mo-accessibility", fields: [
            { name: "CARTExternalFeed", kind: "switch", label: qsTr("Provide CART Captions", "reply:meetingsOptions") }] }
    ]
    readonly property var freeSections: baseSections
        .map(sec => sec.key !== "PARTICIPATION" ? sec : Object.assign({}, sec, {
            fields: ["AllowMeetingChat", "audio", "video", "AllowTeamsMeetingReactions"]
                .map(k => sec.fields.find(f => f.name === k || f.kind === k))
                .concat(sec.fields.filter(f => ["AllowMeetingChat", "AllowTeamsMeetingReactions"].indexOf(f.name) < 0 && f.kind !== "audio" && f.kind !== "video"))
        }))
        .filter(sec => sec.fields.some(f => !!options[f.name]))
    // AttendeeRestrictions as two switches (Teams' invertToggleFlags "011":
    // on while that bit isn't set).
    function bitOn(kind) {
        const v = String(value("AttendeeRestrictions") || "UnRestricted")
        return v.indexOf(kind === "audio" ? "DisableAudio" : "DisableVideo") < 0
    }
    function setBit(kind, on) {
        const parts = String(value("AttendeeRestrictions") || "UnRestricted").split(",").map(s => s.trim()).filter(s => s && s !== "UnRestricted")
        const bit = kind === "audio" ? "DisableAudio" : "DisableVideo"
        const next = parts.filter(p => p !== bit).concat(on ? [] : [bit])
        change("AttendeeRestrictions", next.length ? ["DisableAudio", "DisableVideo"].filter(b => next.indexOf(b) >= 0).join(",") : "UnRestricted")
    }
    function shown(f) {
        const o = options[f.name]
        if (!o) return false
        // The reply's own condition (AppliedMeetingTheme only while
        // EnableMeetingBranding is "true"), as Teams' form applies it.
        const p = o.predicate
        if (p && p.operator === "eq" && p.propertyName && String(value(p.propertyName)) !== String(p.value)) return false
        return !f.showWhen || value(f.showWhen[0]) === f.showWhen[1]
    }
    // Teams' form locks some options while another is on, and sets them
    // (Teams 26334's dependency rules, read from its code 2026-12-20):
    // end-to-end encryption turns off and locks Detect sensitive content,
    // interpretation, automatic recording and transcription and CART
    // captions, and locks Who can record. {option: [by, value it takes]}.
    readonly property var lockRules: ({
        DetectSensitiveContentDuringScreenSharing: [["MeetingEndToEndEncryption", false]],
        Interpretation: [["MeetingEndToEndEncryption", false]],
        AutoRecordAndTranscribeMode: [["MeetingEndToEndEncryption", "Off"]],
        CARTExternalFeed: [["MeetingEndToEndEncryption", false]],
        RecorderOption: [["MeetingEndToEndEncryption", undefined]]
    })
    /// The option that locks `n` now (its rule's option is on), or "".
    function lockedBy(n) {
        const rules = lockRules[n] || []
        for (let i = 0; i < rules.length; i++) if (value(rules[i][0]) === true) return rules[i][0]
        return ""
    }
    /// Teams' tooltip on a row locked by another option
    /// (meetingsOptions_<option>_LockedBy_<by>), when the reply has one.
    function lockedByTip(n) {
        const by = lockedBy(n)
        return by ? (strings["meetingsOptions_" + n + "_LockedBy_" + by] || "") : ""
    }
    property int currentSection: 0
    function scrollTo(i) {
        currentSection = i
        const item = sectionRepeater.itemAt(i)
        // The section's title at the top, 8.5 down, as Teams scrolls it.
        if (item) flick.contentY = Math.min(item.y + (i > 0 ? 0.67 + 56.3 - 8.5 : 0), Math.max(0, flick.contentHeight - flick.height))
    }

    Text {
        x: 24; y: 24; height: 28; verticalAlignment: Text.AlignVCenter
        text: qsTr("Meeting options")
        font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold
        color: root.th.text
        Accessible.role: Accessible.Heading
        Accessible.name: text
    }
    Rectangle {
        id: hcFill1
        x: root.width - 24 - 20.8; y: 28.9; width: 20.8; height: 20.8; radius: 4
        color: closeH.hovered ? root.th.menuHover : "transparent"
        FluentIcon { anchors.centerIn: parent; name: "dismiss-20"; size: 20; color: root.th.onFill(hcFill1, root.th.textStrong) }
        HoverHandler { id: closeH; cursorShape: Qt.PointingHandCursor }
        TapHandler { onTapped: root.tryClose() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Close")
    }

    // The tab list.
    Column {
        x: 24; y: 78.5; width: 215
        spacing: 4
        Repeater {
            model: root.sections
            Rectangle {
                id: tab
                required property var modelData
                required property int index
                readonly property bool chosen: root.currentSection === index
                x: 2; width: tabRow.implicitWidth + 16; height: 28; radius: 4
                color: tabH.hovered && !chosen ? root.th.menuHover : "transparent"
                Rectangle { visible: tab.chosen; x: 0; anchors.verticalCenter: parent.verticalCenter; width: 3; height: 16; radius: 1.5; color: root.th.brand }
                Row {
                    id: tabRow
                    x: 8; anchors.verticalCenter: parent.verticalCenter
                    spacing: 6
                    FluentIcon { name: tab.modelData.icon + (tab.chosen ? "-filled" : ""); size: 20; color: root.th.onFill(tab, tab.chosen ? root.th.brand : root.th.textStrong); anchors.verticalCenter: parent.verticalCenter }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        textFormat: Text.PlainText
                        text: tab.modelData.title
                        font.family: root.th.font; font.pixelSize: 14; font.weight: tab.chosen ? Font.DemiBold : Font.Normal
                        color: root.th.onFill(tab, tab.chosen ? root.th.text : root.th.textStrong)
                    }
                }
                HoverHandler { id: tabH; cursorShape: Qt.PointingHandCursor }
                TapHandler { onTapped: root.scrollTo(tab.index) }
                Accessible.role: Accessible.PageTab
                Accessible.name: tab.modelData.title
                Accessible.selected: tab.chosen
            }
        }
    }

    // Teams free's banner (a 1 px #E0E0E0 card, radius 4: the premium
    // glyph (28), "Unlock all meeting options" 14/600 and "Upgrade your
    // Microsoft 365 plan to access" 12, an outlined brand Upgrade button).
    Rectangle {
        id: freeBanner
        visible: root.premiumBanner
        x: 244; y: 74; width: 472; height: 54; radius: 4
        color: root.th.surface; border.color: root.th.stroke; border.width: 1
        FluentIcon { x: 10; anchors.verticalCenter: parent.verticalCenter; name: "premium-24"; size: 28; color: root.th.textStrong }
        Column {
            x: 56; anchors.verticalCenter: parent.verticalCenter
            Text { text: qsTr("Unlock all meeting options"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.text }
            Text { text: qsTr("Upgrade your Microsoft 365 plan to access"); font.family: root.th.font; font.pixelSize: 12; color: root.th.text }
        }
        Rectangle {
            id: upgradeButton
            anchors.right: parent.right; anchors.rightMargin: 27; anchors.verticalCenter: parent.verticalCenter
            width: upLabel.implicitWidth + 18; height: 24; radius: 4
            color: upH.hovered ? root.th.rowHover : root.th.surface
            border.color: root.th.brand; border.width: 1
            Text { id: upLabel; anchors.centerIn: parent; text: qsTr("Upgrade"); font.family: root.th.font; font.pixelSize: 12; font.weight: Font.DemiBold; color: root.th.text }
            HoverHandler { id: upH; cursorShape: Qt.PointingHandCursor }
            TapHandler { onTapped: root.upgrade() }
            Accessible.role: Accessible.Button
            Accessible.name: qsTr("Upgrade")
            Accessible.onPressAction: root.upgrade()
        }
    }
    // The sections.
    Flickable {
        id: flick
        x: 244; y: root.premiumBanner ? 136 : 78.5; width: 512.7; height: root.premiumBanner ? 356.3 : 413.8
        contentHeight: sectionsCol.implicitHeight + 24
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
        // The tab follows the section at the top as the list scrolls.
        onContentYChanged: if (moving || dragging) {
            for (let i = root.sections.length - 1; i >= 0; i--) {
                const it = sectionRepeater.itemAt(i)
                if (it && it.y <= contentY + 8) { root.currentSection = i; break }
            }
        }
        Column {
            id: sectionsCol
            width: 499.4
            spacing: 0
            Repeater {
                id: sectionRepeater
                model: root.sections
                Column {
                    id: sec
                    required property var modelData
                    required property int index
                    visible: modelData.fields.some(f => root.shown(f))
                    width: parent.width
                    spacing: 0
                    Rectangle { visible: sec.index > 0; width: parent.width; height: Math.max(0.67, 1 / Screen.devicePixelRatio); color: root.th.divider }
                    Item { width: 1; height: sec.index > 0 ? 56.3 : 8.5 }
                    Row {
                        spacing: 5
                        FluentIcon { name: sec.modelData.icon; size: 20; color: root.th.textStrong; anchors.verticalCenter: parent.verticalCenter }
                        Text {
                            textFormat: Text.PlainText
                            text: sec.modelData.title
                            font.family: root.th.font; font.pixelSize: 16; font.weight: Font.Bold
                            lineHeight: 22; lineHeightMode: Text.FixedHeight
                            color: root.th.text
                            Accessible.role: Accessible.Heading
                            Accessible.name: text
                        }
                    }
                    Item { width: 1; height: 26.5 }
                    // The section's fields as a fixed model, each row hiding
                    // itself (a hidden row takes no room in the Column). A
                    // filtered model is a new array after a change, and a new
                    // model rebuilds every row: a switch would lose keyboard
                    // focus as its watermark rows appear, and the slider
                    // its grab mid-drag.
                    Repeater {
                        model: sec.modelData.fields
                        Item {
                            id: field
                            required property var modelData
                            required property int index
                            objectName: "row_" + modelData.name
                            visible: root.shown(modelData)
                            readonly property var opt: root.options[modelData.name] || ({})
                            // Locked by the admin (isLocked) or unavailable (isDisabled).
                            readonly property bool locked: !!opt.isDisabled || !!opt.isLocked || root.lockedBy(modelData.name) !== ""
                            readonly property bool isSwitch: ["switch", "audio", "video"].indexOf(modelData.kind) >= 0
                            width: sec.width
                            height: fieldCol.implicitHeight + 21.7
                            Column {
                                id: fieldCol
                                width: parent.width
                                spacing: 0
                                // Teams' planning-group note over Who can present
                                // (a #F5F5F5 alert, radius 5, padding 5: the
                                // filled info glyph (16), the text 12/16 20 after
                                // it with Learn more; 12 above the label).
                                Item { visible: note.visible; width: 1; height: 2 }
                                Rectangle {
                                    id: note
                                    visible: field.modelData.name === "PresenterOption" && root.planningNote
                                    width: 498.7; height: noteText.implicitHeight + 10; radius: 5
                                    color: root.th.pick("#F5F5F5", "#2E2E2E", "#000000")
                                    FluentIcon { x: 5; y: 5.5; name: "info-16"; size: 16; color: root.th.text }
                                    Text {
                                        id: noteText
                                        x: 25; y: 5; width: 468.7
                                        wrapMode: Text.Wrap
                                        textFormat: Text.StyledText
                                        text: qsTr("You'll be able to chat separately with the co-organizers and presenters in the planning group. Once saved access it from chat list or Calendar") + "&nbsp;<a href=\"https://support.microsoft.com/teams/meetings/chat-with-event-group-microsoft-teams\">" + qsTr("Learn more") + "</a>"
                                        linkColor: root.th.brandForeground1
                                        font.family: root.th.font; font.pixelSize: 12
                                        lineHeight: 16; lineHeightMode: Text.FixedHeight
                                        color: root.th.text
                                        onLinkActivated: url => root.openLink(url)
                                        HoverHandler { cursorShape: noteText.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
                                    }
                                    Accessible.role: Accessible.AlertMessage
                                    Accessible.name: qsTr("You'll be able to chat separately with the co-organizers and presenters in the planning group. Once saved access it from chat list or Calendar")
                                }
                                Item { visible: note.visible; width: 1; height: 12 }
                                // The label, then Teams' lock (locked by the admin)
                                // and info (the chosen value's _Info string)
                                // buttons: 24 x 23.3, transparent, the 16 px glyph
                                // filled in brand on hover, Fluent's tooltip above.
                                Row {
                                    visible: field.modelData.label !== ""
                                    readonly property string valueInfo: field.modelData.kind === "list"
                                        ? (root.strings["meetingsOptions_" + field.modelData.name + "_" + root.value(field.modelData.name) + "_Info"] || "") : ""
                                    Text {
                                        anchors.verticalCenter: parent.verticalCenter
                                        width: Math.min(implicitWidth, (field.isSwitch ? 450.7 : fieldCol.width) - (lockBtn.visible ? 24 : 0) - (infoBtn.visible ? 24 : 0))
                                        textFormat: Text.PlainText
                                        text: field.modelData.label
                                        wrapMode: Text.Wrap
                                        // (Bold in Teams 26334: 14/20 700, s45 2026-12-20.)
                                        font.family: root.th.font; font.pixelSize: 14; font.weight: Font.Bold
                                        lineHeight: 20; lineHeightMode: Text.FixedHeight
                                        color: root.th.textSecondary
                                    }
                                    LabelButton { id: lockBtn; visible: !!field.opt.isLocked || root.lockedByTip(field.modelData.name) !== ""; glyph: "lock-closed-16"; tip: root.lockedByTip(field.modelData.name) || qsTr("This option is locked by admin."); label: field.modelData.label }
                                    // Teams free: a diamond after an option a
                                    // free plan can't change ("Upgrade to access").
                                    LabelButton {
                                        visible: root.freePlan && !!field.opt.isPremium && !!field.opt.isDisabled
                                        glyph: "premium-24-filled"; regular: "premium-16"; tip: qsTr("Upgrade to access"); label: field.modelData.label
                                        TapHandler { onTapped: root.upgrade() }
                                    }
                                    LabelButton { id: infoBtn; visible: parent.valueInfo !== ""; glyph: "info-16"; regular: "info-16-regular"; tip: parent.valueInfo; label: field.modelData.label }
                                }
                                Text {
                                    visible: !!field.modelData.desc
                                    width: field.isSwitch ? 450.7 : 498.7
                                    textFormat: Text.PlainText
                                    text: field.modelData.desc || ""
                                    wrapMode: Text.Wrap
                                    font.family: root.th.font; font.pixelSize: 12
                                    lineHeight: 16; lineHeightMode: Text.FixedHeight
                                    color: root.th.textSecondary
                                }
                                // (Under the label: a dropdown 8.7, Pattern's
                                // cards 8, the Transparency level's slider row
                                // at once; Teams 26334, s45.)
                                Item { visible: !field.isSwitch; width: 1; height: field.modelData.kind === "pattern" ? 8 : field.modelData.kind === "range" ? 0.5 : 8.7 }  // hairline: a spacer: Teams' gap before the slider row
                                Dropdown {
                                    visible: field.modelData.kind === "list"
                                    x: 0.67; width: 497.3
                                    enabled: !field.locked
                                    opacity: field.locked ? 0.5 : 1
                                    readonly property var names: root.labels[field.modelData.name] || ({})
                                    // Teams' own value names from the reply's strings.
                                    function nameOf(v) { return root.valueName(field.modelData.name, v) }
                                    label: nameOf(root.value(field.modelData.name) || "")
                                    options: (field.opt.values || []).map(v => [v, nameOf(v)])
                                    accessibleName: field.modelData.label
                                    onPicked: code => root.change(field.modelData.name, code)
                                }
                                // Manage what attendees see: Teams' radio group
                                // (Off, On, On with preview; 145 apart).
                                Row {
                                    visible: field.modelData.kind === "radio"
                                    enabled: !field.locked
                                    opacity: field.locked ? 0.5 : 1
                                    Repeater {
                                        model: field.modelData.kind === "radio" ? (field.opt.values && field.opt.values.length ? field.opt.values : Object.keys(root.labels[field.modelData.name] || {})) : []
                                        Item {
                                            id: radioItem
                                            required property var modelData
                                            readonly property bool chosen: root.value(field.modelData.name) === modelData
                                            width: 145; height: 32
                                            Rectangle {
                                                x: 8; anchors.verticalCenter: parent.verticalCenter; width: 16; height: 16; radius: 8
                                                color: "transparent"; border.width: 1
                                                border.color: radioItem.chosen ? root.th.brand : radioHover.hovered ? root.th.text : root.th.textSecondary
                                                Rectangle { visible: radioItem.chosen; anchors.centerIn: parent; width: 10; height: 10; radius: 5; color: root.th.brand }
                                            }
                                            Text {
                                                x: 32; anchors.verticalCenter: parent.verticalCenter
                                                textFormat: Text.PlainText
                                                text: root.valueName(field.modelData.name, radioItem.modelData)
                                                font.family: root.th.font; font.pixelSize: 14; color: root.th.text
                                            }
                                            HoverHandler { id: radioHover; cursorShape: Qt.PointingHandCursor }
                                            TapHandler { onTapped: root.change(field.modelData.name, radioItem.modelData) }
                                            Accessible.role: Accessible.RadioButton; Accessible.checked: radioItem.chosen
                                            Accessible.name: root.valueName(field.modelData.name, radioItem.modelData)
                                        }
                                    }
                                }
                                // A watermark's Pattern: Teams' two picture cards
                                // (217 x 158, 17 apart, 8 under the label): a
                                // preview over a white strip with the radio and
                                // the value's name, the chosen card edged in
                                // brand, the other NeutralStroke1 (Teams 26334,
                                // read live in s45 2026-12-20). OST draws its
                                // own previews (Teams' pictures are its own).
                                Row {
                                    visible: field.modelData.kind === "pattern"
                                    spacing: 17
                                    enabled: !field.locked
                                    opacity: field.locked ? 0.5 : 1
                                    Repeater {
                                        model: field.modelData.kind === "pattern" ? (field.opt.values && field.opt.values.length ? field.opt.values : ["tiled", "single"]) : []
                                        Rectangle {
                                            id: card
                                            required property var modelData
                                            readonly property bool chosen: root.value(field.modelData.name) === modelData
                                            width: 217; height: 158; radius: 4
                                            color: root.th.surface
                                            border.width: 1; border.color: chosen ? root.th.brand : root.th.stroke
                                            // The preview: a dark slide under the
                                            // viewer's address as a watermark,
                                            // repeated or once.
                                            Rectangle {
                                                x: 1; y: 1; width: parent.width - 2; height: 118.6; topLeftRadius: 3; topRightRadius: 3
                                                color: "#141414"; clip: true
                                                Column {
                                                    x: 14; y: 14; spacing: 4
                                                    Rectangle { width: 70; height: 8; radius: 2; color: "#5C5C5C" }
                                                    Rectangle { width: 46; height: 8; radius: 2; color: "#5C5C5C" }
                                                }
                                                Repeater {
                                                    model: card.modelData === "single" ? 1 : 9
                                                    Text {
                                                        required property int index
                                                        readonly property bool single: card.modelData === "single"
                                                        x: single ? 18 : -30 + (index % 3) * 82
                                                        y: single ? 50 : 12 + Math.floor(index / 3) * 38
                                                        rotation: -24
                                                        textFormat: Text.PlainText
                                                        text: "name@example.com"
                                                        font.family: root.th.font; font.pixelSize: single ? 20 : 10
                                                        color: Qt.rgba(1, 1, 1, 0.55)
                                                    }
                                                }
                                            }
                                            Rectangle {
                                                x: 8; y: 119.6 + (38.4 - 16) / 2; width: 16; height: 16; radius: 8
                                                color: "transparent"; border.width: 1
                                                border.color: card.chosen ? root.th.brand : root.th.textSecondary
                                                Rectangle { visible: card.chosen; anchors.centerIn: parent; width: 10; height: 10; radius: 5; color: root.th.brand }
                                            }
                                            Text {
                                                x: 33; y: 119.6; height: 38.4; verticalAlignment: Text.AlignVCenter
                                                textFormat: Text.PlainText
                                                text: root.valueName(field.modelData.name, card.modelData)
                                                font.family: root.th.font; font.pixelSize: 14
                                                color: card.chosen ? root.th.text : root.th.textSecondary
                                            }
                                            HoverHandler { cursorShape: Qt.PointingHandCursor }
                                            TapHandler { onTapped: root.change(field.modelData.name, card.modelData) }
                                            // By keyboard too: a Tab stop, Space or
                                            // Enter picks it, Fluent's 2 px ring.
                                            activeFocusOnTab: true
                                            Keys.onSpacePressed: root.change(field.modelData.name, card.modelData)
                                            Keys.onReturnPressed: root.change(field.modelData.name, card.modelData)
                                            Keys.onEnterPressed: root.change(field.modelData.name, card.modelData)
                                            Rectangle {
                                                visible: card.activeFocus
                                                anchors.fill: parent; radius: 4
                                                color: "transparent"; border.width: 2
                                                border.color: root.th.pick("#000000", "#FFFFFF", "#FFFFFF")
                                            }
                                            Accessible.role: Accessible.RadioButton; Accessible.checked: card.chosen
                                            Accessible.name: root.valueName(field.modelData.name, card.modelData)
                                        }
                                    }
                                }
                                // A Range (the watermarks' Transparency level):
                                // Teams' Fluent Slider (medium: 32 tall, a
                                // 4 px rail, a 20 px thumb) and the value as
                                // "30%", 10 apart in a row (Teams 26334's
                                // RangeOption, read from its code 2026-12-20).
                                Row {
                                    id: rangeRow
                                    visible: field.modelData.kind === "range"
                                    spacing: 10
                                    enabled: !field.locked
                                    opacity: field.locked ? 0.5 : 1
                                    readonly property real minV: field.opt.minAllowedValue !== undefined ? field.opt.minAllowedValue : 0
                                    readonly property real maxV: field.opt.maxAllowedValue !== undefined ? field.opt.maxAllowedValue : 100
                                    readonly property real cur: Number(root.value(field.modelData.name) || minV)
                                    Item {
                                        id: slider
                                        objectName: "slider_" + field.modelData.name
                                        // (Fluent's slider at its own width, 129;
                                        // the value in a NeutralBackground3 box
                                        // 47 x 31 beside it; Teams 26334, s45.)
                                        width: 129; height: 31
                                        readonly property real span: width - 20
                                        readonly property real frac: rangeRow.maxV > rangeRow.minV ? (rangeRow.cur - rangeRow.minV) / (rangeRow.maxV - rangeRow.minV) : 0
                                        Rectangle { x: 10; anchors.verticalCenter: parent.verticalCenter; width: slider.span; height: 4; radius: 2; color: root.th.pick("#616161", "#ADADAD", "#FFFFFF") }
                                        Rectangle { x: 10; anchors.verticalCenter: parent.verticalCenter; width: slider.span * slider.frac; height: 4; radius: 2; color: root.th.checkedFill }
                                        // The thumb: the brand dot in a 4 px ring of
                                        // the surface, edged NeutralStroke1.
                                        Rectangle {
                                            x: slider.span * slider.frac; anchors.verticalCenter: parent.verticalCenter
                                            width: 20; height: 20; radius: 10
                                            color: root.th.surface; border.width: 1; border.color: root.th.stroke
                                            Rectangle { anchors.centerIn: parent; width: 12; height: 12; radius: 6; color: root.th.checkedFill }
                                        }
                                        MouseArea {
                                            id: sliderArea
                                            anchors.fill: parent
                                            cursorShape: Qt.PointingHandCursor
                                            function setFrom(mx: real) {
                                                const f = Math.max(0, Math.min(1, (mx - 10) / slider.span))
                                                root.change(field.modelData.name, Math.round(rangeRow.minV + f * (rangeRow.maxV - rangeRow.minV)))
                                            }
                                            onPressed: m => sliderArea.setFrom(m.x)
                                            onPositionChanged: m => { if (sliderArea.pressed) sliderArea.setFrom(m.x) }
                                        }
                                        activeFocusOnTab: true
                                        Keys.onLeftPressed: root.change(field.modelData.name, Math.max(rangeRow.minV, rangeRow.cur - 1))
                                        Keys.onRightPressed: root.change(field.modelData.name, Math.min(rangeRow.maxV, rangeRow.cur + 1))
                                        Accessible.role: Accessible.Slider
                                        Accessible.name: field.modelData.label
                                    }
                                    Rectangle {
                                        width: Math.max(47, pct.implicitWidth + 16); height: 31; radius: 4
                                        color: root.th.pick("#F5F5F5", "#141414", "#000000")
                                        border.width: root.th.highContrast ? 1 : 0; border.color: root.th.stroke
                                        Text {
                                            id: pct
                                            x: 8; anchors.verticalCenter: parent.verticalCenter
                                            textFormat: Text.PlainText
                                            text: Math.round(rangeRow.cur) + "%"
                                            font.family: root.th.font; font.pixelSize: 14
                                            color: root.th.textStrong
                                        }
                                    }
                                }
                                // Teams' AlertMessage under an option that's on
                                // and has one (end-to-end encryption, the
                                // watermarks, Prevent screen captures): a
                                // NeutralBackground3 alert 3.2 under the label,
                                // as wide as the description (450 beside a
                                // switch), radius 8, padding 8, the info glyph,
                                // 6.4 to the 12/16 text and Learn more (Teams
                                // 26334, read live in s45 2026-12-20).
                                Item { visible: alert.visible; width: 1; height: 3.2 }
                                Rectangle {
                                    id: alert
                                    readonly property string msg: field.isSwitch && root.value(field.modelData.name) === true ? (root.strings["meetingsOptions_" + field.modelData.name + "_True_AlertMessage"] || root.strings["meetingsOptions_" + field.modelData.name + "_AlertMessage"] || "") : ""
                                    readonly property string more: root.strings["meetingsOptions_" + field.modelData.name + "_LearnMore"] || ""
                                    visible: msg !== ""
                                    width: field.isSwitch ? 450 : 498.7; height: alertText.implicitHeight + 16; radius: 8
                                    color: root.th.pick("#F5F5F5", "#141414", "#000000")
                                    border.width: root.th.highContrast ? 1 : 0; border.color: root.th.stroke
                                    FluentIcon { x: 8; y: 8.8; name: "info-16"; size: 16; color: root.th.text }
                                    Text {
                                        id: alertText
                                        x: 30.4; y: 8; width: parent.width - 30.4 - 8
                                        wrapMode: Text.Wrap
                                        textFormat: Text.StyledText
                                        text: root.th.esc(alert.msg) + (alert.more ? "&nbsp;<a href=\"https://" + root.th.esc(alert.more) + "\">" + qsTr("Learn more") + "</a>" : "")
                                        linkColor: root.th.brandForeground1
                                        font.family: root.th.font; font.pixelSize: 12
                                        lineHeight: 16; lineHeightMode: Text.FixedHeight
                                        color: root.th.text
                                        onLinkActivated: url => root.openLink(url)
                                        HoverHandler { cursorShape: alertText.hoveredLink ? Qt.PointingHandCursor : Qt.ArrowCursor }
                                    }
                                    Accessible.role: Accessible.AlertMessage
                                    Accessible.name: alert.msg
                                }
                                // People pickers (Teams' TagPicker).
                                MeetingPeoplePicker {
                                    readonly property string fieldName: field.modelData.name
                                    visible: field.modelData.kind === "people"
                                    picked: visible ? root.value(field.modelData.name) : []
                                    candidates: visible ? root.candidates(field.modelData.name) : []
                                    names: root.people.people || ({})
                                    max: field.opt.maxPeopleSelectionAllowed || 0
                                    // Teams' picker is off while there's nobody to offer.
                                    disabled: field.locked || (candidates.length === 0 && picked.length === 0)
                                    hasError: root.invalid(field.modelData.name)
                                    placeholder: qsTr("Search for participants")
                                    onChanged: list => root.change(field.modelData.name, list)
                                }
                            }
                            // Fluent's switch, 40 x 20, on the label's row.
                            Rectangle {
                                id: sw
                                visible: field.isSwitch
                                readonly property bool on: field.modelData.kind === "audio" || field.modelData.kind === "video"
                                    ? root.bitOn(field.modelData.kind) : root.value(field.modelData.name) === true
                                readonly property bool usable: !field.locked
                                x: parent.width - 40 - 10; y: 0
                                width: 40; height: 20; radius: 10
                                color: !on ? "transparent" : !usable ? root.th.bgDisabled : swH.hovered ? root.th.brandHover : root.th.checkedFill
                                border.width: on ? 0 : 1
                                border.color: !usable ? root.th.pick("#E0E0E0", "#424242", "#FFFFFF") : swH.hovered ? root.th.text : root.th.textSecondary
                                Rectangle {
                                    width: 14; height: 14; radius: 7
                                    anchors.verticalCenter: parent.verticalCenter
                                    x: sw.on ? parent.width - width - 3 : 3
                                    color: sw.on ? (sw.usable ? root.th.hc("white", "#000000") : root.th.disabled) : (!sw.usable ? root.th.disabled : swH.hovered ? root.th.text : root.th.textSecondary)
                                }
                                HoverHandler { id: swH; cursorShape: sw.usable ? Qt.PointingHandCursor : Qt.ArrowCursor }
                                TapHandler {
                                    enabled: sw.usable
                                    onTapped: {
                                        if (field.modelData.kind === "audio" || field.modelData.kind === "video") root.setBit(field.modelData.kind, !sw.on)
                                        else root.change(field.modelData.name, !sw.on)
                                    }
                                }
                                Accessible.role: Accessible.CheckBox
                                Accessible.name: field.modelData.label
                                Accessible.checked: on
                            }
                        }
                    }
                }
            }
        }
    }

    // Apply.
    Rectangle {
        id: hcFill2
        x: root.width - 24 - width; y: 497.4
        width: 71; height: 31.3; radius: 4
        color: !root.dirty ? root.th.bgDisabled : applyH.hovered ? root.th.brandHover : root.th.brandFill
        Text {
            anchors.centerIn: parent
            text: qsTr("Apply")
            font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold
            color: root.th.onFill(hcFill2, root.dirty ? root.th.textOnBrand : root.th.disabled)
        }
        HoverHandler { id: applyH; enabled: root.dirty; cursorShape: Qt.PointingHandCursor }
        TapHandler { enabled: root.dirty; onTapped: root.tryApply() }
        Accessible.role: Accessible.Button
        Accessible.name: qsTr("Apply")
    }

    // Teams' "Unsaved changes" (Close or Escape with changes not
    // applied), measured on winpc 2026-11-11: 600 wide, radius 8, padding
    // 24, the dialog shadow; the title 20/600 (line 28), the question 14/20
    // 6 under it, the buttons 6 under that at the right, 8 apart:
    // Continue editing (primary) and Discard.
    Popup {
        id: unsaved
        parent: Overlay.overlay
        anchors.centerIn: Overlay.overlay
        modal: true; focus: true
        width: 600; padding: 24
        closePolicy: Popup.CloseOnEscape
        background: FluentSurface { depth: 64; radius: 8; color: root.th.surface }
        Overlay.modal: Rectangle { color: "transparent" }
        Column {
            width: parent.width
            spacing: 6
            Text {
                text: qsTr("Unsaved changes")
                font.family: root.th.font; font.pixelSize: 20; font.weight: Font.DemiBold
                lineHeight: 28; lineHeightMode: Text.FixedHeight
                color: root.th.text
                Accessible.role: Accessible.Heading
                Accessible.name: text
            }
            Text {
                text: qsTr("Do you want to discard edits or continue editing?")
                font.family: root.th.font; font.pixelSize: 14
                lineHeight: 20; lineHeightMode: Text.FixedHeight
                topPadding: 2; bottomPadding: 2
                color: root.th.text
            }
            Row {
                anchors.right: parent.right
                spacing: 8
                Rectangle {
                    id: hcFill3
                    width: contLabel.implicitWidth + 24; height: 31.3; radius: 4
                    color: contH.hovered ? root.th.brandHover : root.th.brandFill
                    Text { id: contLabel; anchors.centerIn: parent; text: qsTr("Continue editing"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill3, root.th.textOnBrand) }
                    HoverHandler { id: contH; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: unsaved.close() }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Continue editing")
                }
                Rectangle {
                    id: hcFill4
                    width: Math.max(96, discLabel.implicitWidth + 24); height: 31.3; radius: 4
                    color: discH.hovered ? root.th.menuHover : root.th.surface
                    border.color: root.th.stroke; border.width: 0.67
                    Text { id: discLabel; anchors.centerIn: parent; text: qsTr("Discard"); font.family: root.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; color: root.th.onFill(hcFill4, root.th.text) }
                    HoverHandler { id: discH; cursorShape: Qt.PointingHandCursor }
                    TapHandler { onTapped: { unsaved.close(); root.changes = ({}); root.close() } }
                    Accessible.role: Accessible.Button
                    Accessible.name: qsTr("Discard")
                }
            }
        }
    }
    function pickerForTest(n) {
        for (let i = 0; i < sectionRepeater.count; i++) {
            const sec = sectionRepeater.itemAt(i)
            const found = sec ? findPicker(sec, n) : null
            if (found) return found
        }
        return null
    }
    function findPicker(item, n) {
        for (let i = 0; i < item.children.length; i++) {
            const c = item.children[i]
            if (c.candidates !== undefined && c.visible && c.fieldName === n) return c
            const deeper = findPicker(c, n)
            if (deeper) return deeper
        }
        return null
    }

    component LabelButton: Rectangle {
        id: lb
        property string glyph
        property string regular: glyph
        property string tip
        property string label
        width: 24; height: 23.3; radius: 4
        color: "transparent"
        FluentIcon {
            anchors.centerIn: parent
            name: lbH.hovered ? (lb.glyph === lb.regular ? lb.glyph + "-filled" : lb.glyph) : lb.regular
            size: 16
            color: lbH.hovered ? root.th.brand : root.th.textStrong
        }
        HoverHandler { id: lbH }
        ArrowTip { visible: lbH.hovered; tipText: lb.tip }
        Accessible.role: Accessible.Button
        Accessible.name: lb.label + " " + lb.tip
    }
}
