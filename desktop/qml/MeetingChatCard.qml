// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

pragma ComponentBehavior: Bound
import QtQuick
import com.ost.desktop
import "settings_rows.mjs" as SettingsRows

// Settings ▸ Notifications and activity ▸ Meetings: the meeting-chat
// notification controls (chatSettings; TASK-0931), as Teams 26334's Settings
// shows them for your RSVP flags (api::meeting_chat_card): the two RSVP
// dropdowns (accepted, tentative or no response), the one
// (meetingChatNotification: Teams free, and an org without RSVP dropdowns),
// or the RSVP v2 checkboxes (settings-app's rM). Each shows your value as
// Teams reads it (its merge); a change asks Settings to save all eight values
// with it, as Teams does (save).
Column {
    id: mc
    /// The window's theme, typed, and Settings' backend (given by Settings).
    required property Theme th
    required property SettingsBackend settings
    /// Settings' rows stacked (its narrow layout).
    property bool stacked: false
    /// Settings shows the Notifications page: the Follow fallback's sync
    /// runs only then, as Teams' card does while it's shown.
    property bool pageShown: false
    /// The harness: flags and values over yours, and saves handed to it
    /// (saveForTest) instead of Settings.
    property var flagsForTest: null
    property var valuesForTest: null
    property bool savesToTest: false
    /// Your chatSettings to save (the eight values with a change).
    signal save(var chatSettings)
    signal saveForTest(var chatSettings)

    /// {layout: "none" | "one" | "two" | "checkboxes", declined,
    /// followFallback, values}: for your RSVP flags (rsvpFlagsJson, set
    /// again as ECS loads: Codex on #839) and your settings.
    readonly property var card: {
        void mc.settings.settingsJson
        void mc.settings.rsvpFlagsJson
        let c = null
        try { c = JSON.parse(mc.settings.meetingChatCardJson(mc.flagsForTest ? JSON.stringify(mc.flagsForTest) : "")) }
        catch (e) { c = null }
        if (!c || typeof c !== "object") c = ({ layout: "two", values: {} })
        if (mc.valuesForTest) c.values = Object.assign({}, c.values, mc.valuesForTest)
        return c
    }
    /// The layout apart from the values, so the rows stay as they are while
    /// your values change (a toggled checkbox keeps its focus: Codex on #839).
    readonly property string layout: mc.card.layout || "two"
    readonly property bool declined: mc.card.declined === true
    readonly property bool followFallback: mc.card.followFallback === true
    readonly property var dropValues: ["MeetingsManuallyUnmuted", "MeetingsUserIsInvitedTo", "MeetingsUserParticipatesIn"]

    function saveChange(change) {
        const cs = Object.assign({}, mc.card.values || {}, change)
        if (mc.savesToTest) { mc.saveForTest(cs); return }
        mc.save(cs)
    }
    function pick(key, i) {
        const change = {}
        change[key] = mc.dropValues[i]
        mc.saveChange(change)
    }
    function toggle(keys, on) {
        const change = {}
        for (const k of keys) change[k] = on
        mc.saveChange(change)
    }
    function checkedFor(keys) { return keys.every(k => (mc.card.values || {})[k] === true) }

    /// Teams' Follow fallback (settings-app's rM): while the card shows
    /// Tentative and Follow as one checkbox (only under the fallback flag),
    /// a Follow that differs from Tentative is saved as Tentative's, once
    /// for each pair of values while the card lives, and logged. (A pair
    /// once tried isn't tried again: a failed save puts the values back,
    /// and retrying would loop: Codex on #839.)
    property var fallbackTried: Object.create(null)
    function syncFollow() {
        const v = mc.card.values || {}
        // (The card's own fields: its change comes before the layout's.)
        if (!mc.pageShown || mc.card.layout !== "checkboxes" || mc.card.followFallback !== true) return
        const t = v.meetingChatNotificationRSVPv2Tentative, f = v.meetingChatNotificationRSVPv2Follow
        if (typeof t !== "boolean" || t === f) return
        const pair = t + ":" + f
        if (mc.fallbackTried[pair] === true) return
        mc.fallbackTried[pair] = true
        console.info("Settings: meeting chat notifications for Follow saved as Tentative's (" + t + "), as Teams' Follow fallback does")
        // (After this change settles: the save shows at once, which changes
        // the card again.)
        Qt.callLater(mc.saveFollowAs, t)
    }
    function saveFollowAs(t) { mc.saveChange({ meetingChatNotificationRSVPv2Follow: t }) }
    onCardChanged: syncFollow()
    onPageShownChanged: syncFollow()

    /// The controls shown (the rows' model, and as many rows as that):
    /// [{kind: "dropdown", label, value} | {kind: "checkbox", label, checked}].
    function controlsForTest() {
        const v = mc.card.values || {}
        const out = []
        if (drops.count !== mc.dropRows.length) out.push({ kind: "error", label: "dropdown rows " + drops.count + " of " + mc.dropRows.length })
        for (const d of mc.dropRows) out.push({ kind: "dropdown", label: d.label, value: v[d.key] || "" })
        if (checks.visible) {
            if (checkRep.count !== checks.rows.length) out.push({ kind: "error", label: "checkbox rows " + checkRep.count + " of " + checks.rows.length })
            for (const c of checks.rows) out.push({ kind: "checkbox", label: c.label, checked: mc.checkedFor(c.keys) })
        }
        return out
    }
    function rowForTest(i) { return checkRep.itemAt(i) }
    function checkRowsForTest() { return checks.rows }
    function pickForTest(i, j) { mc.pick(mc.dropRows[i].key, j) }
    function toggleForTest(i, on) { mc.toggle(checks.rows[i].keys, on) }
    function firstRowForTest() { return drops.count > 0 ? drops.itemAt(0) : checks }

    readonly property var dropRows: mc.layout === "two"
        ? [{ key: "meetingChatNotificationForAcceptedMeetings", label: qsTr("Meeting chat notifications for meetings I've accepted") },
            { key: "meetingChatNotificationForTentativeMeetings", label: qsTr("Meeting chat notifications for meetings marked as tentative or no response") }]
        : mc.layout === "one"
        ? [{ key: "meetingChatNotification", label: qsTr("Meeting chat notifications", "settings:k8jcga9gc") }]
        : []

    Repeater {
        id: drops
        model: mc.dropRows
        Item {
            id: mcRow
            required property var modelData
            // Teams: the label 5 under the dropdown's top; rows 68.7 apart,
            // the two-line one 80.3 (its value wraps in the 249.3 dropdown).
            // Stacked: the label on the dropdown's line, the dropdown (one
            // line) 6 under it and 10 in from the card's edge.
            readonly property bool twoLine: !mc.stacked && modelData.key.indexOf("Tentative") > 0
            readonly property real stackedWidth: SettingsRows.bodyRowDropWidth(mc.width + 86, 57, 0)
            readonly property real labelBlock: mcLabel.height + SettingsRows.DROP_GAP
            width: mc.width; height: mc.stacked ? 68.7 + labelBlock : twoLine ? 80.3 : 68.7
            Text { id: mcLabel; y: mc.stacked ? 0 : 5; width: mc.stacked ? mcRow.stackedWidth : mc.width - 249.3 - 40; wrapMode: Text.Wrap; textFormat: Text.PlainText; text: mcRow.modelData.label; font.family: mc.th.font; font.pixelSize: 14; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: mc.th.text }
            OutlineDropdown {
                x: mc.stacked ? 0 : mc.width - 28 - width; y: mc.stacked ? mcRow.labelBlock : 0
                width: mc.stacked ? mcRow.stackedWidth : 249.3; height: mcRow.twoLine ? 50 : 30
                options: [{ label: qsTr("Mute") }, { label: qsTr("Unmute") }, { label: qsTr("Mute until I join or send a message") }]
                current: Math.max(0, mc.dropValues.indexOf((mc.card.values || {})[mcRow.modelData.key]))
                accessibleName: mcRow.modelData.label
                onPicked: i => mc.pick(mcRow.modelData.key, i)
            }
        }
    }
    // Teams 26334's RSVP v2 card (settings-app's rM): a title, a line under
    // it, and a checkbox per RSVP in Teams' order (Accepted, Tentative,
    // Follow, No response; Declined with its flag), each on when that RSVP's
    // meeting chats notify. With the Follow fallback, Tentative and Follow
    // are one checkbox ("Tentative/Follow", on when both are; a change sets
    // both).
    Column {
        id: checks
        visible: mc.layout === "checkboxes"
        width: mc.width
        readonly property var rows: {
            const fb = mc.followFallback
            const r = [{ keys: ["meetingChatNotificationRSVPv2Accepted"], label: qsTr("Accepted", "settings:k81f01e54") },
                       { keys: fb ? ["meetingChatNotificationRSVPv2Tentative", "meetingChatNotificationRSVPv2Follow"] : ["meetingChatNotificationRSVPv2Tentative"],
                         label: fb ? qsTr("Tentative/Follow", "settings:k5jfzb7pz") : qsTr("Tentative", "settings:kdqmx7jxd") }]
            if (!fb) r.push({ keys: ["meetingChatNotificationRSVPv2Follow"], label: qsTr("Follow", "settings:kddn5h82i") })
            r.push({ keys: ["meetingChatNotificationRSVPv2NoResponse"], label: qsTr("No response", "settings:k94fe2pom") })
            if (mc.declined) r.push({ keys: ["meetingChatNotificationRSVPv2Declined"], label: qsTr("Declined", "settings:k2qlegwvj") })
            return r
        }
        Text { width: checks.width; wrapMode: Text.Wrap; textFormat: Text.PlainText; text: qsTr("Show meeting chat notifications for", "settings:k9apygxw8"); font.family: mc.th.font; font.pixelSize: 14; font.weight: Font.DemiBold; lineHeight: 20; lineHeightMode: Text.FixedHeight; color: mc.th.text }
        Text { width: checks.width; wrapMode: Text.Wrap; textFormat: Text.PlainText; text: qsTr("Choose which meetings you want notifications for. All other meetings stay muted. Joining a meeting or sending a message will automatically unmute it.", "settings:kdumma0zk"); font.family: mc.th.font; font.pixelSize: 12; lineHeight: 16; lineHeightMode: Text.FixedHeight; color: mc.th.textSecondary; bottomPadding: 8 }
        Repeater {
            id: checkRep
            model: checks.rows
            SettingsParts.CheckRow {
                required property var modelData
                label: modelData.label
                checked: mc.checkedFor(modelData.keys)
                onToggled: on => mc.toggle(modelData.keys, on)
            }
        }
    }
}
